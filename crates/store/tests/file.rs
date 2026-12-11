//! Leer y guardar la config en disco. Cada test usa su carpeta bajo
//! `CARGO_TARGET_TMPDIR`: nunca la config real del usuario.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "archivo de tests: los helpers fuera de #[test] también pueden fallar en rojo"
)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use store::{CONFIG_FILE, Config, Error, Mode, load, save, update};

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

// --- Enlaces (#34): `save` sigue el enlace y escribe en su destino ---

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).unwrap().file_type().is_symlink()
}

/// Una config real en `dotfiles/` y la carpeta de la app vacía, como con un
/// gestor de dotfiles. Devuelve la carpeta del test, la ruta de la app y el
/// destino.
fn dotfiles(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = fresh(name);
    let real = dir.join("dotfiles").join(CONFIG_FILE);
    fs::create_dir_all(real.parent().unwrap()).unwrap();
    fs::write(&real, "bots = []\n").unwrap();
    let app = dir.join("app");
    fs::create_dir_all(&app).unwrap();
    (dir, app.join(CONFIG_FILE), real)
}

/// El enlace sigue siendo enlace, el destino tiene lo guardado con 0600 y
/// no quedan temporales en ninguna de las dos carpetas.
fn assert_saved_through(link: &Path, real: &Path) {
    assert!(is_link(link), "el enlace se reemplazó por un archivo");
    assert_eq!(load(real).unwrap(), sample());
    assert_eq!(load(link).unwrap(), sample());
    assert_eq!(mode(real), 0o600);
    assert_eq!(names(link.parent().unwrap()), [CONFIG_FILE]);
    assert_eq!(names(real.parent().unwrap()), [CONFIG_FILE]);
}

#[test]
fn save_follows_a_relative_link() {
    let (_dir, link, real) = dotfiles("link_relative");
    symlink("../dotfiles/config.toml", &link).unwrap();

    save(&link, &sample()).unwrap();

    assert_saved_through(&link, &real);
}

#[test]
fn save_follows_an_absolute_link() {
    let (_dir, link, real) = dotfiles("link_absolute");
    symlink(&real, &link).unwrap();

    save(&link, &sample()).unwrap();

    assert_saved_through(&link, &real);
}

#[test]
fn save_follows_a_chain_of_links() {
    let (dir, link, real) = dotfiles("link_chain");
    // app/config.toml -> ../medio/config.toml -> (absoluto) dotfiles/config.toml
    let middle = dir.join("medio").join(CONFIG_FILE);
    fs::create_dir_all(middle.parent().unwrap()).unwrap();
    symlink(&real, &middle).unwrap();
    symlink("../medio/config.toml", &link).unwrap();

    save(&link, &sample()).unwrap();

    assert_saved_through(&link, &real);
    assert!(is_link(&middle));
    assert_eq!(names(middle.parent().unwrap()), [CONFIG_FILE]);
}

#[test]
fn a_broken_link_is_a_short_error_and_creates_nothing() {
    let dir = fresh("link_broken");
    let link = dir.join(CONFIG_FILE);
    fs::create_dir(dir.join("dotfiles")).unwrap();
    // Un destino en una carpeta que existe y otro en una que no.
    for target in ["dotfiles/config.toml", "no-existe/config.toml"] {
        let _ = fs::remove_file(&link);
        symlink(target, &link).unwrap();

        let error = save(&link, &sample()).unwrap_err();

        assert!(matches!(error, Error::Link), "{target}: {error:?}");
        assert_eq!(
            error.to_string(),
            "el enlace de la config no lleva a un archivo"
        );
        assert!(is_link(&link));
        assert!(names(&dir.join("dotfiles")).is_empty(), "{target}");
        assert_eq!(names(&dir), [CONFIG_FILE, "dotfiles"], "{target}");
    }
}

#[test]
fn a_cycle_of_links_is_a_short_error() {
    let dir = fresh("link_cycle");
    let a = dir.join(CONFIG_FILE);
    symlink("otro.toml", &a).unwrap();
    symlink(CONFIG_FILE, dir.join("otro.toml")).unwrap();
    // Un enlace a sí mismo.
    let alone = dir.join("solo").join(CONFIG_FILE);
    fs::create_dir(alone.parent().unwrap()).unwrap();
    symlink(CONFIG_FILE, &alone).unwrap();

    for link in [&a, &alone] {
        let error = save(link, &sample()).unwrap_err();

        assert!(matches!(error, Error::Link), "{link:?}: {error:?}");
        assert!(is_link(link));
    }
    assert_eq!(names(&dir), [CONFIG_FILE, "otro.toml", "solo"]);
    assert_eq!(names(&dir.join("solo")), [CONFIG_FILE]);
}

#[test]
fn a_long_chain_ends_in_a_short_error() {
    // 41 enlaces seguidos hasta un archivo real: uno más que el límite.
    let dir = fresh("link_too_long");
    fs::write(dir.join("real.toml"), "bots = []\n").unwrap();
    let mut target = "real.toml".to_owned();
    for i in 0..41 {
        let name = format!("enlace-{i}.toml");
        symlink(&target, dir.join(&name)).unwrap();
        target = name;
    }

    let error = save(&dir.join(&target), &sample()).unwrap_err();

    assert!(matches!(error, Error::Link), "{error:?}");
    assert_eq!(
        fs::read_to_string(dir.join("real.toml")).unwrap(),
        "bots = []\n"
    );

    // Con 40, el límite justo, se guarda en el archivo real.
    save(&dir.join("enlace-39.toml"), &sample()).unwrap();

    assert_eq!(load(&dir.join("real.toml")).unwrap(), sample());
    assert!(is_link(&dir.join("enlace-39.toml")));
}

#[test]
fn a_read_only_target_is_a_write_error_and_stays_intact() {
    let (dir, link, real) = dotfiles("link_read_only");
    symlink(&real, &link).unwrap();
    let folder = real.parent().unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o500)).unwrap();

    let result = save(&link, &sample());

    // Antes de los assert: si uno falla, la carpeta igual se puede borrar.
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    let error = result.unwrap_err();
    assert!(matches!(error, Error::Write(_)), "{error:?}");
    assert_eq!(error.to_string(), "no se pudo guardar la config");
    assert!(!format!("{error:?}").contains(dir.to_str().unwrap()));
    assert_eq!(fs::read_to_string(&real).unwrap(), "bots = []\n");
    assert_eq!(names(folder), [CONFIG_FILE]);
    assert!(is_link(&link));
}

// --- `update` (#34): lee, aplica el cambio y escribe solo si cambió ---

fn dark(config: &mut Config) {
    config.theme.mode = Mode::Dark;
}

#[test]
fn update_applies_the_change_and_keeps_what_was_edited_by_hand() {
    let dir = fresh("update_applies");
    let path = dir.join(CONFIG_FILE);
    // Lo que el usuario escribió a mano con la app abierta.
    fs::write(&path, "bots = [\"deps-demo\"]\n").unwrap();

    assert!(update(&path, dark).unwrap());

    assert_eq!(load(&path).unwrap(), sample());
    assert_eq!(mode(&path), 0o600);
    assert_eq!(names(&dir), [CONFIG_FILE]);
}

#[test]
fn update_without_a_change_does_not_write() {
    let dir = fresh("update_unchanged");
    let path = dir.join(CONFIG_FILE);
    let text = "bots   =   [\"deps-demo\"]   # a mano\n[theme]\nmode = \"dark\"\n";
    fs::write(&path, text).unwrap();
    let before = fs::metadata(&path).unwrap().modified().unwrap();

    assert!(!update(&path, dark).unwrap());

    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
    assert_eq!(names(&dir), [CONFIG_FILE]);
}

#[test]
fn update_without_file_and_without_a_change_creates_no_file() {
    let dir = fresh("update_nothing");
    let path = dir.join(CONFIG_FILE);

    assert!(!update(&path, |_| {}).unwrap());

    assert!(names(&dir).is_empty());
}

#[test]
fn update_without_file_creates_the_folder_with_0700_and_the_file_with_0600() {
    let dir = fresh("update_creates");
    let folder = dir.join("ubight-view");
    let path = folder.join(CONFIG_FILE);

    assert!(update(&path, dark).unwrap());

    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&path), 0o600);
    assert_eq!(load(&path).unwrap().theme.mode, Mode::Dark);
}

#[test]
fn update_does_not_write_over_an_invalid_config() {
    let dir = fresh("update_invalid");
    let path = dir.join(CONFIG_FILE);
    let text = "version = 1\ntoken = \"valor-inventado-0000\"\n";
    fs::write(&path, text).unwrap();

    let error = update(&path, dark).unwrap_err();

    assert!(
        matches!(error, Error::Invalid { line: Some(2) }),
        "{error:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(&dir), [CONFIG_FILE]);
}

#[test]
fn update_does_not_write_over_a_newer_config() {
    let dir = fresh("update_newer");
    let path = dir.join(CONFIG_FILE);
    let text = "version = 2\nfuturo = true\n";
    fs::write(&path, text).unwrap();

    let error = update(&path, dark).unwrap_err();

    assert!(matches!(error, Error::Future), "{error:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert_eq!(names(&dir), [CONFIG_FILE]);
}

#[test]
fn update_follows_the_link() {
    let (_dir, link, real) = dotfiles("update_link");
    fs::write(&real, "bots = [\"deps-demo\"]\n").unwrap();
    symlink("../dotfiles/config.toml", &link).unwrap();

    assert!(update(&link, dark).unwrap());

    assert_saved_through(&link, &real);
}

#[test]
fn update_through_a_broken_link_is_a_short_error() {
    let dir = fresh("update_broken_link");
    let link = dir.join(CONFIG_FILE);
    symlink("no-existe/config.toml", &link).unwrap();

    let error = update(&link, dark).unwrap_err();

    assert!(matches!(error, Error::Link), "{error:?}");
    assert_eq!(names(&dir), [CONFIG_FILE]);
}
