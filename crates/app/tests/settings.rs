//! Guardar la config cuando el usuario cambia algo (#34). Cada test usa su
//! carpeta bajo `CARGO_TARGET_TMPDIR`: nunca la config real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use app::config::{Saved, Settings};
use app::sidebar::Sidebar;
use app::start::{Paths, open};
use app::tabs::Tabs;
use app::{Timestamp, demo};
use domain::{ItemRef, ServiceId, View};
use store::{CONFIG_FILE, Mode, ProjectRef, TabName};

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("app-settings")
        .join(name);
    if dir.exists() {
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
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

fn now() -> Timestamp {
    demo::now()
}

fn paths(config: PathBuf) -> Paths {
    Paths {
        config: Some(config),
        state: None,
    }
}

fn github(id: &str) -> ItemRef {
    ItemRef::new(ServiceId::new("github"), id)
}

const SAVE_FAILED: &str = "No se pudo guardar la config. El cambio dura hasta que cierres la app.";

// --- Modo ---

#[test]
fn the_mode_button_saves_the_mode() {
    let dir = fresh("mode");
    let path = dir.join("ubight-view").join(CONFIG_FILE);
    let mut settings = Settings::file(path.clone());

    assert_eq!(settings.save_mode(true), Saved::Written);
    assert_eq!(store::load(&path).unwrap().theme.mode, Mode::Dark);

    assert_eq!(settings.save_mode(false), Saved::Written);
    assert_eq!(store::load(&path).unwrap().theme.mode, Mode::Light);
    assert_eq!(settings.notice(), None);
    assert_eq!(names(&dir.join("ubight-view")), [CONFIG_FILE]);
}

#[test]
fn the_same_mode_does_not_write() {
    let dir = fresh("same_mode");
    let path = dir.join(CONFIG_FILE);
    let text = "bots = [\"deps-demo\"]  # a mano\n[theme]\nmode = \"dark\"\n";
    fs::write(&path, text).unwrap();
    let mut settings = Settings::file(path.clone());

    assert_eq!(settings.save_mode(true), Saved::Unchanged);

    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn saving_the_mode_keeps_what_was_edited_by_hand() {
    let dir = fresh("mode_keeps");
    let path = dir.join(CONFIG_FILE);
    let mut settings = Settings::file(path.clone());
    // Con la app abierta, el usuario suma un bot a mano.
    fs::write(&path, "bots = [\"deps-demo\"]\n").unwrap();

    settings.save_mode(true);

    let config = store::load(&path).unwrap();
    assert_eq!(config.bots, ["deps-demo"]);
    assert_eq!(config.theme.mode, Mode::Dark);
}

// --- Pestañas ---

#[test]
fn closing_and_adding_a_tab_saves_the_open_ones_in_the_fixed_order() {
    let dir = fresh("tabs");
    let path = dir.join(CONFIG_FILE);
    let mut settings = Settings::file(path.clone());
    let mut tabs = Tabs::default();

    tabs.close(3);
    tabs.close(0);
    assert_eq!(settings.save_tabs(&tabs), Saved::Written);
    assert_eq!(
        store::load(&path).unwrap().tabs,
        [TabName::PullRequests, TabName::Groupings, TabName::Security]
    );

    tabs.add(0);
    assert_eq!(settings.save_tabs(&tabs), Saved::Written);
    assert_eq!(
        store::load(&path).unwrap().tabs,
        [
            TabName::Tickets,
            TabName::PullRequests,
            TabName::Groupings,
            TabName::Security
        ]
    );
}

#[test]
fn saved_tabs_open_the_same_next_time() {
    let dir = fresh("tabs_again");
    let path = dir.join(CONFIG_FILE);
    let mut tabs = Tabs::default();
    tabs.close(4);
    tabs.close(1);
    Settings::file(path.clone()).save_tabs(&tabs);

    let start = open(false, || paths(path), now());

    assert_eq!(start.tabs.open(), tabs.open());
}

// --- Vistas ---

#[test]
fn saving_the_views_writes_names_and_projects() {
    let dir = fresh("views");
    let path = dir.join(CONFIG_FILE);
    fs::write(&path, "bots = [\"deps-demo\"]\n").unwrap();
    let mut settings = Settings::file(path.clone());
    let views = vec![
        View {
            name: "Producto".to_owned(),
            projects: vec![
                github("demo/bandeja"),
                ItemRef::new(ServiceId::new("jira"), "DEMO"),
            ],
        },
        View {
            name: "Ideas".to_owned(),
            projects: Vec::new(),
        },
    ];

    assert_eq!(settings.save_views(&views), Saved::Written);

    let config = store::load(&path).unwrap();
    assert_eq!(config.bots, ["deps-demo"]);
    assert_eq!(config.views.len(), 2);
    assert_eq!(config.views[0].name, "Producto");
    assert_eq!(
        config.views[0].projects[1],
        ProjectRef {
            service: "jira".to_owned(),
            id: "DEMO".to_owned()
        }
    );
    assert!(config.views[1].projects.is_empty());
    let start = open(false, || paths(path), now());
    assert_eq!(start.views, views);
}

// --- Cuándo no se guarda ---

#[test]
fn demo_never_saves() {
    let mut start = open(true, || panic!("--demo pidió las rutas"), now());

    assert!(!start.settings.saves());
    assert_eq!(start.settings.save_mode(true), Saved::InMemory);
    assert_eq!(start.settings.save_tabs(&Tabs::default()), Saved::InMemory);
    assert_eq!(start.settings.save_views(&[]), Saved::InMemory);
    assert_eq!(start.settings.notice(), None);
}

#[test]
fn without_a_path_nothing_is_saved_nor_said() {
    let mut start = open(
        false,
        || Paths {
            config: None,
            state: None,
        },
        now(),
    );

    assert!(!start.settings.saves());
    assert_eq!(start.settings.save_mode(true), Saved::InMemory);
    assert_eq!(start.settings.notice(), None);
}

#[test]
fn a_config_without_file_saves_once_something_changes() {
    let dir = fresh("no_file_yet");
    let path = dir.join("ubight-view").join(CONFIG_FILE);

    let mut start = open(false, || paths(path.clone()), now());
    assert!(start.settings.saves());
    assert!(names(&dir).is_empty(), "abrir no crea nada");

    assert_eq!(start.settings.save_mode(true), Saved::Written);
    assert!(path.exists());
}

#[test]
fn an_invalid_config_is_never_written_over() {
    let dir = fresh("invalid");
    let path = dir.join(CONFIG_FILE);
    let text = "version = 1\nbots = [\n";
    fs::write(&path, text).unwrap();

    let mut start = open(false, || paths(path.clone()), now());

    assert!(!start.settings.saves());
    assert_eq!(start.settings.save_mode(true), Saved::InMemory);
    assert_eq!(start.settings.save_tabs(&Tabs::default()), Saved::InMemory);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(&dir), [CONFIG_FILE]);
    assert_eq!(
        start.settings.notice(),
        Some(
            "No se usa la config: la config no es válida en la línea 2. \
             Se abre con los valores por defecto y los cambios no se guardan."
        )
    );
}

#[test]
fn a_newer_config_is_never_written_over() {
    let dir = fresh("newer");
    let path = dir.join(CONFIG_FILE);
    let text = "version = 2\nfuturo = true\n";
    fs::write(&path, text).unwrap();

    let mut start = open(false, || paths(path.clone()), now());

    assert!(!start.settings.saves());
    assert_eq!(start.settings.save_mode(false), Saved::InMemory);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert!(
        start
            .settings
            .notice()
            .unwrap()
            .ends_with("los cambios no se guardan.")
    );
}

// --- Error al guardar ---

#[test]
fn a_failed_save_gives_a_short_notice_and_a_later_save_writes_everything() {
    let dir = fresh("failed");
    let folder = dir.join("solo-lectura");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let path = folder.join(CONFIG_FILE);
    let mut settings = Settings::file(path.clone());

    let first = settings.save_mode(true);
    let notice = settings.notice().map(str::to_owned);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();

    assert_eq!(first, Saved::Failed);
    assert_eq!(notice.as_deref(), Some(SAVE_FAILED));
    assert!(!notice.unwrap().contains("solo-lectura"), "sin la ruta");
    assert!(names(&folder).is_empty());

    // La carpeta se arregla: el próximo cambio guarda también el modo.
    let mut tabs = Tabs::default();
    tabs.close(0);
    assert_eq!(settings.save_tabs(&tabs), Saved::Written);
    assert_eq!(settings.notice(), None);
    let config = store::load(&path).unwrap();
    assert_eq!(config.theme.mode, Mode::Dark);
    assert_eq!(config.tabs.len(), 4);
}

#[test]
fn a_config_broken_after_opening_is_not_written_over() {
    let dir = fresh("broken_later");
    let path = dir.join(CONFIG_FILE);
    let mut start = open(false, || paths(path.clone()), now());
    let text = "version = 1\ntoken = \"valor-inventado-0000\"\n";
    fs::write(&path, text).unwrap();

    assert_eq!(start.settings.save_mode(true), Saved::Failed);

    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    let notice = start.settings.notice().unwrap();
    assert_eq!(
        notice,
        "No se pudo guardar la config: la config no es válida en la línea 2. \
         El cambio dura hasta que cierres la app."
    );
    assert!(!notice.contains("valor-inventado"));
}

#[test]
fn a_broken_link_says_so() {
    let dir = fresh("broken_link");
    let path = dir.join(CONFIG_FILE);
    symlink("no-existe/config.toml", &path).unwrap();
    let mut settings = Settings::file(path);

    assert_eq!(settings.save_mode(true), Saved::Failed);
    assert_eq!(
        settings.notice(),
        Some(
            "No se pudo guardar la config: el enlace de la config no lleva a un archivo. \
             El cambio dura hasta que cierres la app."
        )
    );
    assert_eq!(names(&dir), [CONFIG_FILE]);
}

#[test]
fn saving_through_a_link_keeps_the_link() {
    let dir = fresh("link");
    let real = dir.join("dotfiles").join(CONFIG_FILE);
    fs::create_dir_all(real.parent().unwrap()).unwrap();
    fs::write(&real, "bots = [\"deps-demo\"]\n").unwrap();
    let path = dir.join("app").join(CONFIG_FILE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink("../dotfiles/config.toml", &path).unwrap();
    let mut settings = Settings::file(path.clone());

    assert_eq!(settings.save_mode(true), Saved::Written);

    assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(store::load(&real).unwrap().theme.mode, Mode::Dark);
}

#[test]
fn views_changed_in_the_sidebar_open_the_same_next_time() {
    let dir = fresh("sidebar_views");
    let path = dir.join(CONFIG_FILE);
    let mut start = open(false, || paths(path.clone()), now());
    let mut sidebar = Sidebar::new(start.views);

    sidebar.create_view("Producto").unwrap();
    sidebar.create_view("Ideas").unwrap();
    sidebar.add_project(0, github("demo/bandeja")).unwrap();
    sidebar.add_project(1, github("demo/bandeja")).unwrap();
    sidebar.rename_view(1, "Más ideas").unwrap();
    sidebar.create_view("Borrar").unwrap();
    sidebar.delete_view(2).unwrap();
    assert_eq!(start.settings.save_views(sidebar.views()), Saved::Written);

    let again = open(false, || paths(path), now());
    assert_eq!(again.views, sidebar.views());
    assert_eq!(again.views[1].name, "Más ideas");
}
