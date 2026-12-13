//! Dónde viven la caché y el estado, y cómo se leen y se guardan.
//!
//! Los dos son JSON compacto con la misma envoltura:
//! `{"version":N,"data":{…}}`. Leer nunca falla ni escribe: lo que no sirve
//! se descarta y el próximo guardado lo reemplaza (0006).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use crate::cache::Cache;
use crate::error::Error;
use crate::file::{Lock, lock_dir, parts, replace, write_atomic};
use crate::state::State;

/// El nombre de la caché dentro de la carpeta del estado.
pub const CACHE_FILE: &str = "cache.json";
/// El nombre del estado dentro de la carpeta del estado.
pub const STATE_FILE: &str = "state.json";
/// La versión de la caché que escribe este binario. Un cambio de forma la
/// sube; un campo opcional nuevo, no.
pub const CACHE_VERSION: u32 = 1;
/// La versión del estado que escribe este binario.
pub const STATE_VERSION: u32 = 1;

/// La carpeta de la app dentro de `$XDG_STATE_HOME`.
const APP: &str = "ubight-view";

/// `$XDG_STATE_HOME/ubight-view`, o `$HOME/.local/state/…` si la variable
/// falta o no es absoluta (0006). `None` si no hay HOME. Solo arma la ruta.
pub fn state_dir() -> Option<PathBuf> {
    ProjectDirs::from("", "", APP).and_then(|dirs| dirs.state_dir().map(Path::to_path_buf))
}

/// Lo que se encontró al leer una caché o un estado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded<T> {
    Found(T),
    /// No hay archivo.
    Missing,
    /// Hay archivo, pero no sirve: se usa como si no estuviera.
    Discarded(Discard),
}

/// Por qué se descartó un archivo. No lleva nada del archivo ni el mensaje
/// de `serde_json`, que cita el valor que falló.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discard {
    /// Es de otra versión, más nueva o más vieja.
    Version,
    /// No es JSON, no es UTF-8, le falta la versión o su forma no calza.
    Corrupt,
    /// No se pudo leer: sin permiso, o es una carpeta.
    Unreadable,
}

impl fmt::Display for Discard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Version => "es de otra versión",
            Self::Corrupt => "está dañado",
            Self::Unreadable => "no se pudo leer",
        })
    }
}

/// Lee la caché de `path`. Sin archivo, `Missing`; no crea nada.
pub fn load_cache(path: &Path) -> Loaded<Cache> {
    load(path, CACHE_VERSION)
}

/// Guarda la caché en `path` de una vez, como la config: carpeta 0700 si
/// falta, archivo 0600, lock de la carpeta y rename.
pub fn save_cache(path: &Path, cache: &Cache) -> Result<(), Error> {
    save(path, CACHE_VERSION, cache).map_err(Error::WriteCache)
}

/// Lee el estado de `path`. Sin archivo, `Missing`; no crea nada.
pub fn load_state(path: &Path) -> Loaded<State> {
    load(path, STATE_VERSION)
}

/// Guarda el estado en `path`, como `save_cache`.
pub fn save_state(path: &Path, state: &State) -> Result<(), Error> {
    save(path, STATE_VERSION, state).map_err(Error::WriteState)
}

/// Lee el estado de `path`, le aplica `change` y lo guarda si cambió: lo
/// que usa la app cuando el usuario mueve o archiva algo (#35). Devuelve si
/// escribió.
///
/// El lock de la carpeta cubre la lectura y la escritura, como `update` de
/// la config: con el lock tomado lee de nuevo y aplica `change` otra vez, por
/// si otra instancia escribió entre medio. Un estado que falta o que se
/// descarta (otra versión, dañado) cuenta como vacío y se reemplaza: es
/// desechable (0015). Sin cambio no crea ni la carpeta.
pub fn update_state(path: &Path, change: impl Fn(&mut State)) -> Result<bool, Error> {
    if changed(path, &change).is_none() {
        return Ok(false);
    }
    write_state(path, &change).map_err(Error::WriteState)
}

/// El estado de `path` con `change` aplicado, o `None` si queda igual.
fn changed(path: &Path, change: &impl Fn(&mut State)) -> Option<State> {
    let before = match load(path, STATE_VERSION) {
        Loaded::Found(state) => state,
        Loaded::Missing | Loaded::Discarded(_) => State::default(),
    };
    let mut after = before.clone();
    change(&mut after);
    (after != before).then_some(after)
}

/// `update_state` con el lock tomado.
fn write_state(path: &Path, change: &impl Fn(&mut State)) -> io::Result<bool> {
    let (dir, tmp) = parts(path)?;
    let folder = lock_dir(dir, Lock::Wait)?;
    let Some(state) = changed(path, change) else {
        return Ok(false);
    };
    let bytes = serialize(STATE_VERSION, &state)?;
    replace(path, &tmp, &bytes, &folder, &mut || {})?;
    Ok(true)
}

/// Lo que se escribe: la versión primero.
#[derive(Serialize)]
struct Envelope<'a, T> {
    version: u32,
    data: &'a T,
}

/// La primera pasada: solo la versión. `data` se recorre sin guardarlo.
#[derive(Deserialize)]
struct Header {
    version: u64,
    #[serde(rename = "data")]
    _data: IgnoredAny,
}

/// La segunda pasada, con la versión ya revisada.
#[derive(Deserialize)]
struct Body<T> {
    data: T,
}

fn load<T: DeserializeOwned>(path: &Path, current: u32) -> Loaded<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
        Err(_) => return Loaded::Discarded(Discard::Unreadable),
    };
    // Primero la versión: una de otra versión con otra forma dice "otra
    // versión" y no "dañado".
    let Ok(header) = serde_json::from_slice::<Header>(&bytes) else {
        return Loaded::Discarded(Discard::Corrupt);
    };
    if header.version != u64::from(current) {
        return Loaded::Discarded(Discard::Version);
    }
    match serde_json::from_slice::<Body<T>>(&bytes) {
        Ok(body) => Loaded::Found(body.data),
        Err(_) => Loaded::Discarded(Discard::Corrupt),
    }
}

fn save<T: Serialize>(path: &Path, version: u32, data: &T) -> io::Result<()> {
    let bytes = serialize(version, data)?;
    write_atomic(path, &bytes, Lock::Wait, &mut || {})
}

fn serialize<T: Serialize>(version: u32, data: &T) -> io::Result<Vec<u8>> {
    // Serializar estos tipos no falla; si fallara, el mensaje no sale.
    serde_json::to_vec(&Envelope { version, data })
        .map_err(|_| io::Error::other("no se pudo serializar"))
}
