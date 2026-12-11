//! Leer y guardar la config en disco. Cada test usa su carpeta bajo
//! `CARGO_TARGET_TMPDIR`: nunca la config real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use store::{CONFIG_FILE, Config, Error, Mode, load, save};

/// Una carpeta vacía para el test `name`.
fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("store-file")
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

fn sample() -> Config {
    let mut config = Config::default();
    config.bots = vec!["deps-demo".to_owned()];
    config.theme.mode = Mode::Dark;
    config
}

#[test]
fn saved_config_reads_back() {
    let dir = fresh("saved_config_reads_back");
    let path = dir.join(CONFIG_FILE);

    save(&path, &sample()).unwrap();

    assert_eq!(load(&path).unwrap(), sample());
}

#[test]
fn load_without_file_gives_defaults_and_creates_nothing() {
    let dir = fresh("load_without_file");
    let path = dir.join("ubight-view").join(CONFIG_FILE);

    assert_eq!(load(&path).unwrap(), Config::default());
    assert!(
        names(&dir).is_empty(),
        "leer no crea la carpeta ni el archivo"
    );
}

#[test]
fn load_does_not_touch_an_existing_file() {
    let dir = fresh("load_does_not_touch");
    let path = dir.join(CONFIG_FILE);
    // Sin `version` y con espacios raros: migrar no reescribe el archivo.
    let text = "bots   =   [\"deps-demo\"]   # a mano\n";
    fs::write(&path, text).unwrap();

    load(&path).unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(&dir), [CONFIG_FILE]);
}

#[test]
fn save_creates_the_folder_with_0700_and_the_file_with_0600() {
    let dir = fresh("save_creates_folder");
    let folder = dir.join("ubight-view");
    let path = folder.join(CONFIG_FILE);

    save(&path, &sample()).unwrap();

    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&path), 0o600);
}

#[test]
fn save_over_an_open_file_leaves_it_0600() {
    let dir = fresh("save_over_open_file");
    let path = dir.join(CONFIG_FILE);
    fs::write(&path, "bots = []\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

    save(&path, &sample()).unwrap();

    assert_eq!(mode(&path), 0o600);
    assert_eq!(load(&path).unwrap(), sample());
}

#[test]
fn save_does_not_change_an_existing_folder() {
    let dir = fresh("save_existing_folder");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();

    save(&dir.join(CONFIG_FILE), &sample()).unwrap();

    assert_eq!(mode(&dir), 0o755);
}

#[test]
fn save_leaves_no_temporary_file() {
    let dir = fresh("save_leaves_no_temporary");
    let path = dir.join(CONFIG_FILE);

    save(&path, &sample()).unwrap();
    save(&path, &Config::default()).unwrap();

    assert_eq!(names(&dir), [CONFIG_FILE]);
    assert_eq!(load(&path).unwrap(), Config::default());
}

#[test]
fn save_replaces_a_stale_temporary_file() {
    let dir = fresh("save_replaces_stale");
    let path = dir.join(CONFIG_FILE);
    // Lo que deja un corte de luz a mitad de un guardado.
    fs::write(dir.join(".config.toml.tmp"), "basura").unwrap();

    save(&path, &sample()).unwrap();

    assert_eq!(names(&dir), [CONFIG_FILE]);
    assert_eq!(load(&path).unwrap(), sample());
}

#[test]
fn failed_save_removes_its_temporary_file_and_keeps_the_target() {
    let dir = fresh("failed_save");
    // Una carpeta donde va el archivo: el rename falla.
    let path = dir.join(CONFIG_FILE);
    fs::create_dir(&path).unwrap();
    fs::write(path.join("adentro"), "x").unwrap();

    let error = save(&path, &sample()).unwrap_err();

    assert!(matches!(error, Error::Write(_)), "{error:?}");
    assert_eq!(error.to_string(), "no se pudo guardar la config");
    assert_eq!(names(&dir), [CONFIG_FILE]);
    assert_eq!(names(&path), ["adentro"]);
}

#[test]
fn invalid_file_is_an_error_and_stays_intact() {
    let dir = fresh("invalid_file");
    let path = dir.join(CONFIG_FILE);
    let text = "version = 1\nbots = [\n";
    fs::write(&path, text).unwrap();

    let error = load(&path).unwrap_err();

    assert!(
        matches!(error, Error::Invalid { line: Some(_) }),
        "{error:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn file_that_is_not_text_is_an_error() {
    let dir = fresh("not_text");
    let path = dir.join(CONFIG_FILE);
    fs::write(&path, [b'b', b'o', 0xff, b'\n']).unwrap();

    let error = load(&path).unwrap_err();

    assert!(matches!(error, Error::NotText), "{error:?}");
    assert_eq!(error.to_string(), "la config no es texto UTF-8");
}

#[test]
fn unreadable_path_is_a_read_error() {
    let dir = fresh("unreadable");
    // Leer una carpeta como archivo falla con algo distinto de NotFound.
    let error = load(&dir).unwrap_err();

    assert!(matches!(error, Error::Read(_)), "{error:?}");
    assert_eq!(error.to_string(), "no se pudo leer la config");
}

#[test]
fn config_path_ends_in_the_app_folder() {
    // Solo arma la ruta con el entorno (HOME o XDG_CONFIG_HOME): no lee ni
    // crea nada.
    let path = store::config_path().expect("el entorno de test tiene HOME");

    assert!(path.ends_with("ubight-view/config.toml"), "{path:?}");
    assert!(path.is_absolute(), "{path:?}");
}
