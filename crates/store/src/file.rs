//! Dónde vive la config y cómo se lee y se guarda.

use std::fs::{self, DirBuilder, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::config::Config;
use crate::error::Error;

/// El nombre del archivo dentro de la carpeta de la app.
pub const CONFIG_FILE: &str = "config.toml";

/// La carpeta de la app dentro de `$XDG_CONFIG_HOME`.
const APP: &str = "ubight-view";

/// `$XDG_CONFIG_HOME/ubight-view/config.toml`, o `$HOME/.config/…` si la
/// variable falta o no es absoluta (0006). `None` si no hay HOME.
pub fn config_path() -> Option<PathBuf> {
    ProjectDirs::from("", "", APP).map(|dirs| dirs.config_dir().join(CONFIG_FILE))
}

/// Lee la config de `path` y la migra en memoria. Sin archivo devuelve los
/// valores por defecto y no crea nada: leer nunca escribe (0015).
pub fn load(path: &Path) -> Result<Config, Error> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(error) => return Err(Error::Read(error)),
    };
    let text = String::from_utf8(bytes).map_err(|_| Error::NotText)?;
    Config::parse(&text)
}

/// Guarda `config` en `path` de una vez: escribe un temporal 0600 en la misma
/// carpeta, lo baja a disco y lo renombra sobre `path`. Si falta la carpeta,
/// la crea con 0700; una que ya existe no cambia. Si algo falla, borra el
/// temporal y `path` queda como estaba. Otro guardado en curso tiene el lock
/// de la carpeta: este espera a que termine.
pub fn save(path: &Path, config: &Config) -> Result<(), Error> {
    save_with(path, config, Lock::Wait, &mut || {})
}

/// Qué hace `save_with` si otro guardado tiene el lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lock {
    /// Espera a que termine: lo que usa `save`.
    Wait,
    /// Falla con `WouldBlock`. Solo para los tests: así "otra instancia"
    /// corre dentro de un guardado sin quedarse esperando.
    #[cfg_attr(not(test), allow(dead_code, reason = "solo lo usan los tests"))]
    Try,
}

/// `save` con el modo del lock y `before_rename`, que corre con el
/// temporal ya escrito y antes del rename: el punto donde los tests meten
/// otro guardado.
pub(crate) fn save_with(
    path: &Path,
    config: &Config,
    lock: Lock,
    before_rename: &mut dyn FnMut(),
) -> Result<(), Error> {
    let text = config.to_toml()?;
    write_atomic(path, text.as_bytes(), lock, before_rename).map_err(Error::Write)
}

/// Escribe `bytes` en `path` de una vez: lo que usan la config, la caché y
/// el estado. El temporal es `.<nombre>.tmp` en la misma carpeta, así que
/// dos archivos de una carpeta no chocan.
pub(crate) fn write_atomic(
    path: &Path,
    bytes: &[u8],
    lock: Lock,
    before_rename: &mut dyn FnMut(),
) -> io::Result<()> {
    let Some(name) = path.file_name() else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(".tmp");
    let tmp = dir.join(tmp_name);

    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    // Un lock exclusivo (flock) sobre la carpeta cubre todo lo que sigue:
    // dos instancias que guardan a la vez se turnan y ninguna toca el
    // temporal de la otra. Se suelta al cerrar `folder`, también si algo
    // falla.
    let folder = File::open(dir)?;
    match lock {
        Lock::Wait => folder.lock()?,
        Lock::Try => folder.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => io::Error::from(io::ErrorKind::WouldBlock),
            TryLockError::Error(error) => error,
        })?,
    }
    // Un temporal viejo es de un guardado cortado: se descarta.
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let result = write_new(&tmp, bytes)
        .map(|()| before_rename())
        .and_then(|()| fs::rename(&tmp, path))
        .and_then(|()| folder.sync_all());
    if result.is_err() {
        // Si el rename ya pasó, no hay temporal y esto no hace nada.
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Crea `path`, que no debe existir, con 0600 y `bytes`, y lo baja a disco.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una carpeta vacía para el test `name`, en el `target/` del workspace
    /// (los tests unitarios no tienen `CARGO_TARGET_TMPDIR`). Nunca la
    /// config real del usuario.
    fn fresh(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/store-unit")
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

    fn with_bots(bot: &str) -> Config {
        let mut config = Config::default();
        config.bots = vec![bot.to_owned()];
        config
    }

    /// Otra instancia guarda justo antes del rename de la primera. Sin lock,
    /// la segunda borraba el temporal de la primera, y la primera renombraba
    /// el de la segunda (a medio escribir) o fallaba.
    #[test]
    fn a_second_save_waits_for_the_lock_and_does_not_touch_the_temporary() {
        let dir = fresh("second_save_waits");
        let path = dir.join(CONFIG_FILE);
        let mut other = None;

        save_with(&path, &with_bots("a-demo"), Lock::Wait, &mut || {
            other = Some(save_with(
                &path,
                &with_bots("b-demo"),
                Lock::Try,
                &mut || {},
            ));
        })
        .unwrap();

        match other {
            Some(Err(Error::Write(error))) => {
                assert_eq!(error.kind(), io::ErrorKind::WouldBlock, "{error:?}");
            }
            other => panic!("el segundo guardado debía chocar con el lock: {other:?}"),
        }
        assert_eq!(load(&path).unwrap(), with_bots("a-demo"));
        assert_eq!(names(&dir), [CONFIG_FILE]);
    }

    #[test]
    fn the_lock_is_released_after_a_save() {
        let dir = fresh("lock_released");
        let path = dir.join(CONFIG_FILE);

        save(&path, &with_bots("a-demo")).unwrap();
        save_with(&path, &with_bots("b-demo"), Lock::Try, &mut || {}).unwrap();

        assert_eq!(load(&path).unwrap(), with_bots("b-demo"));
    }

    #[test]
    fn the_lock_is_released_after_a_failed_save() {
        let dir = fresh("lock_released_after_failure");
        let path = dir.join(CONFIG_FILE);
        // Una carpeta donde va el archivo: el rename falla.
        fs::create_dir(&path).unwrap();
        assert!(save(&path, &with_bots("a-demo")).is_err());
        fs::remove_dir(&path).unwrap();

        save_with(&path, &with_bots("b-demo"), Lock::Try, &mut || {}).unwrap();

        assert_eq!(load(&path).unwrap(), with_bots("b-demo"));
        assert_eq!(names(&dir), [CONFIG_FILE]);
    }
}
