//! Con qué abre la bandeja (#33). Cada test usa su carpeta bajo
//! `CARGO_TARGET_TMPDIR`: nunca la config ni el estado reales del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::fs;
use std::path::{Path, PathBuf};

use app::arrange::{Arrangement, StateFile};
use app::cache::{Discard, save};
use app::start::{Paths, open};
use app::tabs::Tabs;
use app::{Snapshot, Timestamp, demo};
use domain::Bots;

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("app-start")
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

/// La config y el estado en carpetas separadas, como con XDG.
fn paths(dir: &Path) -> Paths {
    Paths {
        config: Some(dir.join("config").join("config.toml")),
        state: Some(dir.join("state")),
    }
}

/// El reloj al abrir: un día después del demo.
fn now() -> Timestamp {
    Timestamp::from_unix_seconds(demo::now().unix_seconds() + 86_400)
}

#[test]
fn demo_does_not_even_ask_for_the_paths() {
    let start = open(
        true,
        || panic!("--demo pidió las rutas de la config y el estado"),
        now(),
    );

    assert_eq!(start.snapshot, demo::snapshot());
    assert_eq!(start.views, demo::views());
    assert_eq!(start.context, demo::context());
    assert_eq!(start.tabs, Tabs::default());
    assert_eq!(start.cached_at, None);
    assert_eq!(start.discarded, None);
    assert_eq!(start.notice, None);
    assert!(!start.settings.saves());
    assert_eq!(start.arrangement, Arrangement::default());
    assert!(!start.state.saves());
}

#[test]
fn without_demo_it_opens_with_the_cache() {
    let dir = fresh("with_cache");
    let paths = paths(&dir);
    fs::create_dir_all(dir.join("config")).unwrap();
    fs::write(
        paths.config.as_ref().unwrap(),
        "bots = [\"deps-demo\"]\n[theme]\nmode = \"dark\"\n",
    )
    .unwrap();
    save(
        paths.state.as_ref().unwrap(),
        &demo::snapshot(),
        demo::now(),
    )
    .unwrap();

    let start = open(false, || paths, now());

    assert_eq!(start.snapshot, demo::snapshot());
    assert_eq!(start.cached_at, Some(demo::now()));
    assert_eq!(start.discarded, None);
    assert_eq!(start.context.now, now());
    assert_eq!(start.context.bots, Bots::new(["deps-demo"]));
    assert_eq!(start.dark, Some(true));
    assert!(start.settings.saves());
}

#[test]
fn without_cache_it_opens_empty_and_creates_nothing() {
    let dir = fresh("without_cache");

    let start = open(false, || paths(&dir), now());

    assert_eq!(start.snapshot, Snapshot::default());
    assert_eq!(start.cached_at, None);
    assert_eq!(start.discarded, None);
    assert!(names(&dir).is_empty(), "abrir no crea nada");
}

#[test]
fn without_paths_it_opens_empty() {
    let start = open(
        false,
        || Paths {
            config: None,
            state: None,
        },
        now(),
    );

    assert_eq!(start.snapshot, Snapshot::default());
    assert_eq!(start.cached_at, None);
    assert_eq!(start.discarded, None);
    assert_eq!(start.context.now, now());
    assert!(!start.state.saves());
}

/// El orden y lo archivado vuelven al abrir. Lo que tuvo actividad después
/// de su marca se borra en memoria, sin escribir: abrir nunca escribe (#33).
#[test]
fn without_demo_it_reads_the_state_and_forgets_in_memory_what_came_back() {
    let dir = fresh("with_state");
    let paths = paths(&dir);
    let state_dir = paths.state.clone().unwrap();
    let s = demo::snapshot();
    save(&state_dir, &s, demo::now()).unwrap();
    let (stays, back) = (&s.tickets[0], &s.pull_requests[0]);
    let mut saved = Arrangement::default();
    // Uno archivado después de su actividad; el otro, antes: volvió.
    saved.archive(&stays.id, demo::now(), stays.updated_at);
    let before = Timestamp::from_unix_seconds(back.updated_at.unix_seconds() - 60);
    saved.archive(&back.id, before, before);
    let state_file = state_dir.join("state.json");
    let mut file = StateFile::file(state_file.clone());
    file.save_mark(&stays.id, &saved, &s);
    file.save_mark(&back.id, &saved, &s);
    let bytes = fs::read(&state_file).unwrap();

    let start = open(false, || paths, now());

    assert_eq!(start.arrangement.archived_at(&stays.id), Some(demo::now()));
    assert_eq!(start.arrangement.archived_at(&back.id), None);
    assert!(start.state.saves());
    assert_eq!(fs::read(&state_file).unwrap(), bytes, "abrir no escribe");
}

/// Las alertas vistas vuelven al abrir, sin retenida y sin escribir (#74).
#[test]
fn without_demo_it_reads_the_seen_alerts_without_writing() {
    let dir = fresh("with_seen");
    let paths = paths(&dir);
    let state_dir = paths.state.clone().unwrap();
    let s = demo::snapshot();
    save(&state_dir, &s, demo::now()).unwrap();
    let alert = s.alerts[0].id.clone();
    let state_file = state_dir.join("state.json");
    StateFile::file(state_file.clone()).save_seen(&alert, &s);
    let bytes = fs::read(&state_file).unwrap();

    let start = open(false, || paths, now());

    assert_eq!(start.arrangement.seen(), std::slice::from_ref(&alert));
    assert!(
        !start.arrangement.holds(&alert),
        "la retenida es de la sesión"
    );
    assert_eq!(app::needs::count(&start.snapshot, &start.arrangement), 8);
    assert_eq!(fs::read(&state_file).unwrap(), bytes, "abrir no escribe");
}

/// Sin estado, nada visto: todas las alertas abiertas son nuevas (#74).
#[test]
fn without_a_state_every_open_alert_is_new() {
    let dir = fresh("first_start");
    let paths = paths(&dir);
    save(
        paths.state.as_ref().unwrap(),
        &demo::snapshot(),
        demo::now(),
    )
    .unwrap();

    let start = open(false, || paths, now());

    assert!(start.arrangement.seen().is_empty());
    assert_eq!(app::needs::count(&start.snapshot, &start.arrangement), 9);
}

#[test]
fn a_broken_state_opens_with_nothing_arranged_and_stays_intact() {
    let dir = fresh("broken_state");
    let state_dir = dir.join("state");
    fs::create_dir_all(&state_dir).unwrap();
    fs::write(state_dir.join("state.json"), "no es json").unwrap();

    let start = open(false, || paths(&dir), now());

    assert_eq!(start.arrangement, Arrangement::default());
    assert!(start.state.saves(), "el próximo guardado lo reemplaza");
    assert_eq!(
        fs::read_to_string(state_dir.join("state.json")).unwrap(),
        "no es json"
    );
}

#[test]
fn a_corrupt_cache_opens_empty_quietly_and_stays_intact() {
    let dir = fresh("corrupt_cache");
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("cache.json"), "{\"version\":1,\"data\":").unwrap();

    let start = open(false, || paths(&dir), now());

    assert_eq!(start.snapshot, Snapshot::default());
    assert_eq!(start.cached_at, None);
    assert_eq!(start.discarded, Some(Discard::Corrupt));
    // Sin ruido: la caché no avisa como la config.
    assert_eq!(start.notice, None);
    assert_eq!(
        fs::read_to_string(state.join("cache.json")).unwrap(),
        "{\"version\":1,\"data\":"
    );
}

#[test]
fn a_cache_of_another_version_opens_empty() {
    let dir = fresh("other_version");
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("cache.json"), "{\"version\":2,\"data\":{}}").unwrap();

    let start = open(false, || paths(&dir), now());

    assert_eq!(start.snapshot, Snapshot::default());
    assert_eq!(start.discarded, Some(Discard::Version));
}
