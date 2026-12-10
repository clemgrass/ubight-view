//! Dónde vive la config y cómo se lee y se guarda.

use std::fs::{self, DirBuilder, File, OpenOptions};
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
/// temporal y `path` queda como estaba.
pub fn save(path: &Path, config: &Config) -> Result<(), Error> {
    let text = config.to_toml()?;
    let Some(name) = path.file_name() else {
        return Err(Error::Write(io::Error::from(io::ErrorKind::InvalidInput)));
    };
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(".tmp");
    let tmp = dir.join(tmp_name);

    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(Error::Write)?;
    // Un temporal viejo es de un guardado cortado: se descarta.
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(Error::Write(error)),
    }
    let result = write_new(&tmp, text.as_bytes())
        .and_then(|()| fs::rename(&tmp, path))
        .and_then(|()| File::open(dir)?.sync_all());
    if result.is_err() {
        // Si el rename ya pasó, no hay temporal y esto no hace nada.
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(Error::Write)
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
