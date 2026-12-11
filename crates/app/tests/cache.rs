//! La caché de la bandeja en `app` (#33). Cada test usa su carpeta bajo
//! `CARGO_TARGET_TMPDIR`: nunca el estado real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use app::cache::{Cached, Discard, Loaded, load, save};
use app::config::UserConfig;
use app::{Snapshot, Timestamp, demo};

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("app-cache")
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

#[test]
fn the_demo_snapshot_reads_back_with_its_time() {
    let dir = fresh("demo_round_trip");

    save(&dir, &demo::snapshot(), demo::now()).unwrap();

    assert_eq!(
        load(&dir),
        Loaded::Found(Cached {
            snapshot: demo::snapshot(),
            saved_at: demo::now(),
        })
    );
    assert_eq!(names(&dir), ["cache.json"]);
}

#[test]
fn an_empty_snapshot_reads_back() {
    let dir = fresh("empty_round_trip");
    let at = Timestamp::from_unix_seconds(0);

    save(&dir, &Snapshot::default(), at).unwrap();

    assert_eq!(
        load(&dir),
        Loaded::Found(Cached {
            snapshot: Snapshot::default(),
            saved_at: at,
        })
    );
}

#[test]
fn without_cache_it_is_missing_and_creates_nothing() {
    let dir = fresh("missing");
    let state = dir.join("ubight-view");

    assert_eq!(load(&state), Loaded::Missing);
    assert!(names(&dir).is_empty());
}

#[test]
fn a_cache_of_another_version_is_discarded() {
    let dir = fresh("other_version");
    fs::write(dir.join("cache.json"), "{\"version\":2,\"data\":[]}").unwrap();

    assert_eq!(load(&dir), Loaded::Discarded(Discard::Version));
}

/// Lo que #39 va a llamar tras traer datos no toca la config, ni aunque viva
/// en la misma carpeta (`XDG_STATE_HOME` igual a `XDG_CONFIG_HOME`). El mtime
/// queda fijo en el pasado antes: no depende de la resolución del reloj.
#[test]
fn saving_after_a_refresh_does_not_touch_the_config() {
    let dir = fresh("config_untouched");
    let config = dir.join("config.toml");
    let text = "version = 1\nbots   = [\"deps-demo\"]  # a mano\n";
    fs::write(&config, text).unwrap();
    let past = SystemTime::UNIX_EPOCH + Duration::from_secs(978_307_200);
    File::options()
        .write(true)
        .open(&config)
        .unwrap()
        .set_modified(past)
        .unwrap();
    // La app abre con la config leída, como sin --demo.
    let user = UserConfig::load(config.clone()).unwrap();
    let before = fs::metadata(&config).unwrap();

    save(&dir, &demo::snapshot(), demo::now()).unwrap();

    let after = fs::metadata(&config).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    assert_eq!(after.modified().unwrap(), past);
    assert_eq!(after.ino(), before.ino());
    assert_eq!(after.mode(), before.mode());
    assert_eq!(user.path(), config);
    assert_eq!(names(&dir), ["cache.json", "config.toml"]);
}
