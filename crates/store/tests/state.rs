//! El orden manual y el archivado en el estado (#35). Cada test usa su
//! carpeta bajo `CARGO_TARGET_TMPDIR`: nunca el estado real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use store::{
    Archived, Item, Loaded, Order, STATE_FILE, State, load_state, save_state, update_state,
};

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("store-state")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn item(service: &str, id: &str) -> Item {
    Item {
        service: service.to_owned(),
        id: id.to_owned(),
    }
}

/// Un estado con algo en cada campo.
fn full() -> State {
    State {
        order: Order {
            tickets: vec![item("jira", "DEMO-11"), item("github", "demo/bandeja#15")],
            pull_requests: vec![item("github", "demo/bandeja#40")],
            groupings: vec![item("github", "demo/bandeja/milestone/1")],
            checks: vec![item("github", "demo/bandeja/run/7")],
            security: vec![item("github", "demo/motor/dependabot/3")],
        },
        archived: vec![Archived {
            item: item("github", "demo/bandeja#40"),
            at: 1_796_731_200,
        }],
        seen_alerts: vec![item("github", "demo/bandeja/dependabot/1")],
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_full_state_reads_back() {
    let dir = fresh("reads_back");
    let path = dir.join(STATE_FILE);

    save_state(&path, &full()).unwrap();

    assert_eq!(load_state(&path), Loaded::Found(full()));
}

#[test]
fn an_empty_state_still_writes_nothing_inside_data() {
    let dir = fresh("empty");
    let path = dir.join(STATE_FILE);

    save_state(&path, &State::default()).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"version\":1,\"data\":{}}"
    );
}

#[test]
fn a_state_without_the_new_fields_reads_as_empty() {
    let dir = fresh("old_v1");
    let path = dir.join(STATE_FILE);
    fs::write(&path, "{\"version\":1,\"data\":{}}").unwrap();

    assert_eq!(load_state(&path), Loaded::Found(State::default()));
}

#[test]
fn the_order_uses_kebab_case_and_skips_empty_tabs() {
    let dir = fresh("kebab");
    let path = dir.join(STATE_FILE);
    let state = State {
        order: Order {
            pull_requests: vec![item("github", "demo/bandeja#40")],
            ..Order::default()
        },
        ..State::default()
    };

    save_state(&path, &state).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"version\":1,\"data\":{\"order\":{\"pull-requests\":[{\"service\":\"github\",\"id\":\"demo/bandeja#40\"}]}}}"
    );
}

#[test]
fn seen_alerts_use_kebab_case_and_go_alone() {
    let dir = fresh("seen_alerts");
    let path = dir.join(STATE_FILE);
    let state = State {
        seen_alerts: vec![item("github", "demo/bandeja/dependabot/1")],
        ..State::default()
    };

    save_state(&path, &state).unwrap();

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\"version\":1,\"data\":{\"seen-alerts\":[{\"service\":\"github\",\"id\":\"demo/bandeja/dependabot/1\"}]}}"
    );
    assert_eq!(load_state(&path), Loaded::Found(state));
}

fn collect_keys(value: &serde_json::Value, out: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                out.insert(key.clone());
                collect_keys(value, out);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|v| collect_keys(v, out)),
        _ => {}
    }
}

/// Un campo nuevo obliga a tocar esta lista: quien revisa lo ve (#33).
#[test]
fn a_full_state_writes_exactly_the_known_keys() {
    let dir = fresh("known_keys");
    let path = dir.join(STATE_FILE);
    save_state(&path, &full()).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

    let mut keys = BTreeSet::new();
    collect_keys(&value, &mut keys);

    let known: BTreeSet<String> = [
        "archived",
        "at",
        "checks",
        "data",
        "groupings",
        "id",
        "item",
        "order",
        "pull-requests",
        "security",
        "seen-alerts",
        "service",
        "tickets",
        "version",
    ]
    .iter()
    .map(|k| (*k).to_owned())
    .collect();
    assert_eq!(keys, known);
}

// --- update_state ---

#[test]
fn update_writes_the_change_with_0700_and_0600() {
    let dir = fresh("update_writes");
    let folder = dir.join("ubight-view");
    let path = folder.join(STATE_FILE);

    let written = update_state(&path, |state| *state = full()).unwrap();

    assert!(written);
    assert_eq!(load_state(&path), Loaded::Found(full()));
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&path), 0o600);
}

#[test]
fn update_without_a_change_does_not_write() {
    let dir = fresh("update_same");
    let path = dir.join(STATE_FILE);
    save_state(&path, &full()).unwrap();
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    // Un mtime fijo en el pasado: así se ve si se escribió, sin esperar.
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(978_307_200);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert_ne!(before, old);

    let written = update_state(&path, |state| state.archived = full().archived).unwrap();

    assert!(!written);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), old);
}

#[test]
fn update_without_a_file_and_without_a_change_creates_nothing() {
    let dir = fresh("update_nothing");
    let folder = dir.join("ubight-view");

    let written = update_state(&folder.join(STATE_FILE), |_| {}).unwrap();

    assert!(!written);
    assert!(!folder.join(STATE_FILE).exists());
}

#[test]
fn update_keeps_what_it_does_not_change() {
    let dir = fresh("update_keeps");
    let path = dir.join(STATE_FILE);
    save_state(&path, &full()).unwrap();

    update_state(&path, |state| state.archived.clear()).unwrap();

    let Loaded::Found(state) = load_state(&path) else {
        panic!("el estado se lee");
    };
    assert_eq!(state.order, full().order);
    assert!(state.archived.is_empty());
}

#[test]
fn update_replaces_a_discarded_state() {
    let dir = fresh("update_discarded");
    let path = dir.join(STATE_FILE);
    for text in ["{\"version\":2,\"data\":{\"x\":1}}", "no es json"] {
        fs::write(&path, text).unwrap();

        let written = update_state(&path, |state| *state = full()).unwrap();

        assert!(written, "{text}");
        assert_eq!(load_state(&path), Loaded::Found(full()), "{text}");
    }
}

#[test]
fn a_failed_update_is_the_short_state_error() {
    let dir = fresh("update_failed");
    // Una carpeta donde va el archivo: leer la descarta y el rename falla.
    fs::create_dir(dir.join(STATE_FILE)).unwrap();

    let error = update_state(&dir.join(STATE_FILE), |state| *state = full()).unwrap_err();

    assert_eq!(error.to_string(), "no se pudo guardar el estado");
}
