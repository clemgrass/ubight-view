//! La config del usuario en `app` (#32). Cada test usa su carpeta bajo
//! `CARGO_TARGET_TMPDIR`: nunca la config real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::fs;
use std::path::{Path, PathBuf};

use app::config::{ConfigError, Saved, Settings, Startup, UserConfig, startup};
use app::tabs::{Tab, Tabs};
use domain::{Bots, ItemRef, ServiceId, View};

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("app-config")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("config.toml");
    fs::write(&path, text).unwrap();
    path
}

const FULL: &str = "version = 1
bots = [\"deps-demo\"]
tabs = [\"security\", \"tickets\"]

[theme]
mode = \"dark\"

[[views]]
name = \"Producto\"
projects = [
  { service = \"github\", id = \"demo/bandeja\" },
  { service = \"jira\", id = \"DEMO\" },
]

[[views]]
name = \"Ideas\"
";

#[test]
fn startup_builds_the_tray_from_the_config() {
    let dir = fresh("builds_the_tray");
    let path = write(&dir, FULL);

    let start = startup(Some(path.clone()));

    assert_eq!(
        start.views,
        vec![
            View {
                name: "Producto".to_owned(),
                projects: vec![
                    ItemRef::new(ServiceId::new("github"), "demo/bandeja"),
                    ItemRef::new(ServiceId::new("jira"), "DEMO"),
                ],
            },
            View {
                name: "Ideas".to_owned(),
                projects: Vec::new(),
            },
        ]
    );
    assert_eq!(start.bots, Bots::new(["deps-demo"]));
    assert_eq!(start.tabs, Tabs::with_open([Tab::Tickets, Tab::Security]));
    assert_eq!(start.dark, Some(true));
    assert_eq!(start.notice, None);
    assert_eq!(start.config.map(|c| c.path().to_owned()), Some(path));
}

#[test]
fn light_mode_and_system_mode() {
    let dir = fresh("modes");
    let light = write(&dir, "[theme]\nmode = \"light\"\n");
    assert_eq!(startup(Some(light)).dark, Some(false));

    let system = write(&dir, "[theme]\nmode = \"system\"\n");
    assert_eq!(startup(Some(system)).dark, None);
}

#[test]
fn startup_without_file_uses_defaults_and_creates_nothing() {
    let dir = fresh("without_file");
    let path = dir.join("ubight-view").join("config.toml");

    let start = startup(Some(path.clone()));

    assert_eq!(start.notice, None);
    assert_eq!(start.tabs, Tabs::default());
    assert_eq!(start.dark, None);
    assert!(start.views.is_empty());
    // Se puede guardar más adelante, pero leer no creó nada.
    assert!(start.config.is_some());
    assert!(fs::read_dir(&dir).unwrap().next().is_none());
}

#[test]
fn startup_without_path_uses_defaults_without_notice() {
    assert_eq!(startup(None), Startup::default());
}

#[test]
fn invalid_config_gives_defaults_a_short_notice_and_no_way_to_save() {
    let dir = fresh("invalid");
    let secret = "valor-inventado-0000";
    let text = format!("version = 1\nbots = [\"deps-demo\"]\ntoken = \"{secret}\"\n");
    let path = write(&dir, &text);

    let start = startup(Some(path.clone()));

    assert_eq!(
        start.notice.as_deref(),
        Some(
            "No se usa la config: la config no es válida en la línea 3. \
             Se abre con los valores por defecto y los cambios no se guardan."
        )
    );
    assert!(!format!("{start:?}").contains(secret));
    assert_eq!(start.bots, Bots::default());
    assert!(start.config.is_none(), "no hay con qué escribir encima");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn newer_config_is_not_used_nor_touched() {
    let dir = fresh("newer");
    let text = "version = 2\nbots = [\"deps-demo\"]\n";
    let path = write(&dir, text);

    let start = startup(Some(path.clone()));

    assert_eq!(
        start.notice.as_deref(),
        Some(
            "No se usa la config: la config es de una versión más nueva de ubight-view. \
             Se abre con los valores por defecto y los cambios no se guardan."
        )
    );
    assert!(start.config.is_none());
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn saving_the_views_just_read_does_not_write() {
    let dir = fresh("save");
    let path = write(&dir, FULL);
    let config = UserConfig::load(path.clone()).unwrap();

    let saved = Settings::file(path.clone()).save_views(&config.views());

    assert_eq!(saved, Saved::Unchanged);
    assert_eq!(fs::read_to_string(&path).unwrap(), FULL);
    assert_eq!(UserConfig::load(path).unwrap(), config);
}

#[test]
fn load_error_is_the_store_error() {
    let dir = fresh("load_error");
    let path = write(&dir, "bots = [\n");

    let error = UserConfig::load(path).unwrap_err();

    assert!(
        matches!(error, ConfigError::Invalid { line: Some(1) }),
        "{error:?}"
    );
}
