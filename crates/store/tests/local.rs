//! Leer y guardar la caché y el estado (#33). Cada test usa su carpeta bajo
//! `CARGO_TARGET_TMPDIR`: nunca el estado real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use store::cache::{
    Account, Alert, AlertKind, AlertState, AlertStatus, Author, Capability, Check, CheckStatus,
    Grouping, GroupingKind, GroupingStatus, Mergeable, Person, PullRequest, PullRequestState,
    Reason, Ref, ReviewDecision, SecretValidity, Severity, Ticket, TicketState, TicketStatus,
    Unavailable,
};
use store::{
    CACHE_FILE, CONFIG_FILE, Cache, Discard, Loaded, STATE_FILE, State, load_cache, load_state,
    save_cache, save_state,
};

/// Una carpeta vacía para el test `name`.
fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("store-local")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn r(service: &str, id: &str) -> Ref {
    Ref {
        service: service.to_owned(),
        id: id.to_owned(),
    }
}

fn person(id: &str) -> Person {
    Person {
        id: id.to_owned(),
        name: format!("{id} nombre"),
    }
}

/// Una caché con todos los campos llenos y cada opcional presente, con datos
/// inventados.
fn full() -> Cache {
    Cache {
        saved_at: 1_796_731_200,
        tickets: vec![Ticket {
            id: r("github", "demo/bandeja#4"),
            project: r("github", "demo/bandeja"),
            key: "#4".to_owned(),
            title: "Barra de bloques".to_owned(),
            url: "https://github.example/demo/bandeja/issues/4".to_owned(),
            state: TicketState {
                status: TicketStatus::InProgress,
                original: "OPEN".to_owned(),
            },
            assignees: vec![person("ana-demo")],
            labels: vec!["ui".to_owned()],
            updated_at: 1_796_720_400,
            closed_at: Some(1_796_720_500),
            parent: Some(r("github", "demo/bandeja#3")),
            groupings: vec![r("github", "demo/bandeja/milestone/1")],
        }],
        groupings: vec![Grouping {
            id: r("github", "demo/bandeja/milestone/1"),
            project: Some(r("github", "demo/bandeja")),
            kind: GroupingKind::Milestone,
            name: "Bandeja jugable".to_owned(),
            status: GroupingStatus::Active,
            start: Some(1),
            due: Some(2),
            closed_at: Some(3),
            url: Some("https://github.example/demo/bandeja/milestone/1".to_owned()),
        }],
        pull_requests: vec![PullRequest {
            id: r("github", "demo/bandeja#9"),
            project: r("github", "demo/bandeja"),
            key: "#9".to_owned(),
            title: "Pintar la barra".to_owned(),
            url: "https://github.example/demo/bandeja/pull/9".to_owned(),
            state: PullRequestState::Open,
            is_draft: true,
            mergeable: Mergeable::Conflicting,
            review: Some(ReviewDecision::ChangesRequested),
            requested_reviewers: vec![person("beto-demo")],
            author: Some(Author {
                person: person("ana-demo"),
                is_bot: false,
            }),
            branch: "barra".to_owned(),
            checks: Some(CheckStatus::Failure),
            updated_at: 4,
            groupings: vec![r("github", "demo/bandeja/milestone/1")],
            labels: vec!["ui".to_owned()],
            tickets: vec![r("github", "demo/bandeja#4")],
        }],
        checks: vec![Check {
            id: r("github", "demo/bandeja/run/77"),
            project: r("github", "demo/bandeja"),
            name: "ci".to_owned(),
            status: CheckStatus::Pending,
            branch: "barra".to_owned(),
            commit: "abc1234".to_owned(),
            trigger: "push".to_owned(),
            attempt: 2,
            url: "https://github.example/demo/bandeja/actions/runs/77".to_owned(),
            updated_at: 5,
            actor: Some(person("ana-demo")),
        }],
        alerts: vec![Alert {
            id: r("github", "demo/bandeja/secret/1"),
            project: r("github", "demo/bandeja"),
            kind: AlertKind::Secret {
                validity: SecretValidity::Active,
            },
            state: AlertState {
                status: AlertStatus::Open,
                original: "open".to_owned(),
            },
            severity: Some(Severity::Critical),
            title: "Clave inventada expuesta".to_owned(),
            url: "https://github.example/demo/bandeja/security/secret-scanning/1".to_owned(),
            created_at: 6,
        }],
        unavailable: vec![Unavailable {
            capability: Capability::Security,
            project: r("github", "demo/motor"),
            reason: Reason::NoPermission,
        }],
        me: vec![Account {
            service: "github".to_owned(),
            id: "ana-demo".to_owned(),
        }],
    }
}

// --- Ida y vuelta ---

#[test]
fn saved_cache_reads_back() {
    let dir = fresh("cache_reads_back");
    let path = dir.join(CACHE_FILE);

    save_cache(&path, &full()).unwrap();

    assert_eq!(load_cache(&path), Loaded::Found(full()));
}

#[test]
fn saved_state_reads_back() {
    let dir = fresh("state_reads_back");
    let path = dir.join(STATE_FILE);

    save_state(&path, &State::default()).unwrap();

    assert_eq!(load_state(&path), Loaded::Found(State::default()));
}

#[test]
fn an_empty_cache_reads_back() {
    let dir = fresh("empty_cache");
    let path = dir.join(CACHE_FILE);

    save_cache(&path, &Cache::default()).unwrap();

    assert_eq!(load_cache(&path), Loaded::Found(Cache::default()));
}

#[test]
fn files_are_compact_json_with_the_version_first() {
    let dir = fresh("version_first");
    save_cache(&dir.join(CACHE_FILE), &Cache::default()).unwrap();
    save_state(&dir.join(STATE_FILE), &State::default()).unwrap();

    let cache = fs::read_to_string(dir.join(CACHE_FILE)).unwrap();
    let state = fs::read_to_string(dir.join(STATE_FILE)).unwrap();

    assert!(cache.starts_with("{\"version\":1,\"data\":{"), "{cache}");
    assert!(!cache.contains('\n'), "{cache}");
    assert_eq!(state, "{\"version\":1,\"data\":{}}");
}

// --- Permisos y escritura ---

#[test]
fn saving_creates_the_folder_with_0700_and_the_files_with_0600() {
    let dir = fresh("permissions");
    let folder = dir.join("ubight-view");

    save_cache(&folder.join(CACHE_FILE), &full()).unwrap();
    save_state(&folder.join(STATE_FILE), &State::default()).unwrap();

    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&folder.join(CACHE_FILE)), 0o600);
    assert_eq!(mode(&folder.join(STATE_FILE)), 0o600);
}

#[test]
fn saving_over_an_open_file_leaves_it_0600_and_no_temporary() {
    let dir = fresh("over_open_file");
    let path = dir.join(CACHE_FILE);
    fs::write(&path, "basura").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

    save_cache(&path, &full()).unwrap();

    assert_eq!(mode(&path), 0o600);
    assert_eq!(names(&dir), [CACHE_FILE]);
}

#[test]
fn a_failed_save_is_a_short_error_and_leaves_no_temporary() {
    let dir = fresh("failed_save");
    // Una carpeta donde va el archivo: el rename falla.
    fs::create_dir(dir.join(CACHE_FILE)).unwrap();
    fs::create_dir(dir.join(STATE_FILE)).unwrap();

    let cache = save_cache(&dir.join(CACHE_FILE), &full()).unwrap_err();
    let state = save_state(&dir.join(STATE_FILE), &State::default()).unwrap_err();

    assert_eq!(cache.to_string(), "no se pudo guardar la caché");
    assert_eq!(state.to_string(), "no se pudo guardar el estado");
    assert_eq!(names(&dir), [CACHE_FILE, STATE_FILE]);
}

// --- Leer no crea ni cambia nada ---

#[test]
fn loading_without_files_is_missing_and_creates_nothing() {
    let dir = fresh("missing");
    let folder = dir.join("ubight-view");

    assert_eq!(load_cache(&folder.join(CACHE_FILE)), Loaded::Missing);
    assert_eq!(load_state(&folder.join(STATE_FILE)), Loaded::Missing);
    assert!(
        names(&dir).is_empty(),
        "leer no crea la carpeta ni el archivo"
    );
}

#[test]
fn loading_a_discarded_file_leaves_it_intact() {
    let dir = fresh("discarded_intact");
    let path = dir.join(CACHE_FILE);
    let text = "{\"version\":2,\"data\":{}}";
    fs::write(&path, text).unwrap();

    assert_eq!(load_cache(&path), Loaded::Discarded(Discard::Version));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(&dir), [CACHE_FILE]);
}

// --- Versión ---

#[test]
fn a_cache_of_another_version_is_discarded() {
    let dir = fresh("cache_other_version");
    let path = dir.join(CACHE_FILE);
    // Otra versión puede tener otra forma: igual dice "otra versión".
    for text in [
        "{\"version\":2,\"data\":{\"piezas\":[1,2]}}",
        "{\"version\":0,\"data\":{}}",
        "{\"data\":{},\"version\":99999999999}",
    ] {
        fs::write(&path, text).unwrap();

        assert_eq!(
            load_cache(&path),
            Loaded::Discarded(Discard::Version),
            "{text}"
        );
    }
}

#[test]
fn a_state_of_another_version_is_discarded() {
    let dir = fresh("state_other_version");
    let path = dir.join(STATE_FILE);
    for text in [
        "{\"version\":2,\"data\":{\"orden\":[\"x\"]}}",
        "{\"version\":0,\"data\":{}}",
    ] {
        fs::write(&path, text).unwrap();

        assert_eq!(
            load_state(&path),
            Loaded::Discarded(Discard::Version),
            "{text}"
        );
    }
}

// --- Dañado o ilegible ---

#[test]
fn a_corrupt_file_is_discarded_without_panic() {
    let dir = fresh("corrupt");
    let cache = dir.join(CACHE_FILE);
    let state = dir.join(STATE_FILE);
    let texts: [&[u8]; 9] = [
        b"",
        b"no es json",
        b"{\"version\":1,\"data\":{}",
        &[b'{', 0xff, b'}'],
        b"{\"data\":{}}",
        b"{\"version\":\"1\",\"data\":{}}",
        b"{\"version\":-1,\"data\":{}}",
        b"[]",
        b"{\"version\":1}",
    ];
    for text in texts {
        fs::write(&cache, text).unwrap();
        fs::write(&state, text).unwrap();

        assert_eq!(
            load_cache(&cache),
            Loaded::Discarded(Discard::Corrupt),
            "{text:?}"
        );
        assert_eq!(
            load_state(&state),
            Loaded::Discarded(Discard::Corrupt),
            "{text:?}"
        );
    }
}

#[test]
fn a_cache_whose_shape_does_not_fit_is_corrupt_and_does_not_quote_the_value() {
    let dir = fresh("shape");
    let path = dir.join(CACHE_FILE);
    fs::write(
        &path,
        "{\"version\":1,\"data\":{\"saved_at\":1,\"tickets\":\"valor-inventado-0000\"}}",
    )
    .unwrap();

    let loaded = load_cache(&path);

    assert_eq!(loaded, Loaded::Discarded(Discard::Corrupt));
    assert!(!format!("{loaded:?}").contains("valor-inventado"));
}

#[test]
fn an_unreadable_file_is_discarded() {
    let dir = fresh("unreadable");
    // Leer una carpeta como archivo falla con algo distinto de NotFound.
    fs::create_dir(dir.join(CACHE_FILE)).unwrap();
    fs::create_dir(dir.join(STATE_FILE)).unwrap();

    assert_eq!(
        load_cache(&dir.join(CACHE_FILE)),
        Loaded::Discarded(Discard::Unreadable)
    );
    assert_eq!(
        load_state(&dir.join(STATE_FILE)),
        Loaded::Discarded(Discard::Unreadable)
    );
}

#[test]
fn discard_reasons_are_short_spanish() {
    assert_eq!(Discard::Version.to_string(), "es de otra versión");
    assert_eq!(Discard::Corrupt.to_string(), "está dañado");
    assert_eq!(Discard::Unreadable.to_string(), "no se pudo leer");
}

// --- Sin credenciales ---

/// Todas las claves que escribe una caché llena. Un campo nuevo obliga a
/// tocar esta lista, y quien revisa lo ve: nada de `token`, `password` ni
/// parecidos. `key` es la clave visible (`#12`) y `secret`, el tipo de
/// alerta.
const CACHE_KEYS: [&str; 46] = [
    "actor",
    "alerts",
    "assignees",
    "attempt",
    "author",
    "branch",
    "capability",
    "checks",
    "closed_at",
    "commit",
    "created_at",
    "data",
    "due",
    "groupings",
    "id",
    "is_bot",
    "is_draft",
    "key",
    "kind",
    "labels",
    "me",
    "mergeable",
    "name",
    "original",
    "parent",
    "person",
    "project",
    "pull_requests",
    "reason",
    "requested_reviewers",
    "review",
    "saved_at",
    "secret",
    "service",
    "severity",
    "start",
    "state",
    "status",
    "tickets",
    "title",
    "trigger",
    "unavailable",
    "updated_at",
    "url",
    "validity",
    "version",
];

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

#[test]
fn a_full_cache_writes_exactly_the_known_keys() {
    let dir = fresh("known_keys");
    let path = dir.join(CACHE_FILE);
    save_cache(&path, &full()).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

    let mut keys = BTreeSet::new();
    collect_keys(&value, &mut keys);

    let known: BTreeSet<String> = CACHE_KEYS.iter().map(|k| (*k).to_owned()).collect();
    assert_eq!(keys, known);
}

#[test]
fn a_credential_in_the_cache_is_not_kept_nor_written_back() {
    let dir = fresh("cache_credential");
    let path = dir.join(CACHE_FILE);
    let value = "valor-inventado-0000";
    let text = format!(
        "{{\"version\":1,\"token\":\"{value}\",\"data\":{{\"saved_at\":7,\"password\":\"{value}\",\"tickets\":[],\"groupings\":[],\"pull_requests\":[],\"checks\":[],\"alerts\":[],\"unavailable\":[],\"me\":[{{\"service\":\"github\",\"id\":\"ana-demo\",\"token\":\"{value}\"}}]}}}}"
    );
    fs::write(&path, text).unwrap();

    let Loaded::Found(cache) = load_cache(&path) else {
        panic!("la caché con campos de más se lee");
    };
    assert!(!format!("{cache:?}").contains(value));
    save_cache(&path, &cache).unwrap();

    assert!(!fs::read_to_string(&path).unwrap().contains(value));
    assert_eq!(load_cache(&path), Loaded::Found(cache));
}

#[test]
fn a_credential_in_the_state_is_not_kept_nor_written_back() {
    let dir = fresh("state_credential");
    let path = dir.join(STATE_FILE);
    let value = "valor-inventado-0000";
    fs::write(
        &path,
        format!("{{\"version\":1,\"data\":{{\"token\":\"{value}\"}}}}"),
    )
    .unwrap();

    let Loaded::Found(state) = load_state(&path) else {
        panic!("el estado con campos de más se lee");
    };
    save_state(&path, &state).unwrap();

    assert!(!fs::read_to_string(&path).unwrap().contains(value));
}

// --- Un refresco no cambia la config (0015) ---

/// Peor caso: la config vive en la misma carpeta que la caché y el estado
/// (`XDG_STATE_HOME` igual a `XDG_CONFIG_HOME`). Su mtime queda fijo en el
/// pasado antes de guardar: así no depende de la resolución del reloj y no
/// hace falta esperar. El inode delata un rename.
#[test]
fn saving_cache_and_state_does_not_touch_the_config() {
    let dir = fresh("config_untouched");
    let config = dir.join(CONFIG_FILE);
    let text = "bots   =   [\"deps-demo\"]   # a mano\n";
    fs::write(&config, text).unwrap();
    let past = SystemTime::UNIX_EPOCH + Duration::from_secs(978_307_200);
    File::options()
        .write(true)
        .open(&config)
        .unwrap()
        .set_modified(past)
        .unwrap();
    let before = fs::metadata(&config).unwrap();

    save_cache(&dir.join(CACHE_FILE), &full()).unwrap();
    save_state(&dir.join(STATE_FILE), &State::default()).unwrap();

    let after = fs::metadata(&config).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    assert_eq!(after.modified().unwrap(), past);
    assert_eq!(after.ino(), before.ino());
    assert_eq!(after.mode(), before.mode());
    // La caché y el estado sí cambiaron.
    assert_eq!(names(&dir), [CACHE_FILE, CONFIG_FILE, STATE_FILE]);
    assert_eq!(load_cache(&dir.join(CACHE_FILE)), Loaded::Found(full()));
}

#[test]
fn state_dir_ends_in_the_app_folder() {
    // Solo arma la ruta con el entorno: no lee ni crea nada.
    let dir = store::state_dir().expect("el entorno de test tiene HOME");

    assert!(dir.ends_with("ubight-view"), "{dir:?}");
    assert!(dir.is_absolute(), "{dir:?}");
}
