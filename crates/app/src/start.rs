//! Con qué abre la bandeja: el demo, o la config, la caché y el estado del
//! usuario (#32, #33, #35).
//!
//! `--demo` no pide ni las rutas: no lee ni escribe la config, la caché ni
//! el estado del usuario. Sin `--demo`, la caché se muestra antes de
//! cualquier refresco (0006). Abrir nunca escribe.

use std::path::PathBuf;

use domain::{Timestamp, View};

use crate::arrange::{self, Arrangement, StateFile};
use crate::cache::{self, Discard, Loaded};
use crate::config::{self, Settings};
use crate::tabs::Tabs;
use crate::{Context, Snapshot, demo};

/// Las rutas del usuario: la config y la carpeta del estado. `None` si no hay
/// HOME.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config: Option<PathBuf>,
    pub state: Option<PathBuf>,
}

impl Paths {
    /// Las de XDG (0006). Solo las arma: no lee nada.
    pub fn user() -> Self {
        Self {
            config: config::user_path(),
            state: cache::user_dir(),
        }
    }
}

/// Con qué abre la bandeja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub snapshot: Snapshot,
    pub views: Vec<View>,
    pub tabs: Tabs,
    pub context: Context,
    /// El modo de la config. `None` sigue al sistema.
    pub dark: Option<bool>,
    /// El aviso si la config no se pudo usar (#32).
    pub notice: Option<String>,
    /// Cuándo se guardó la caché que se muestra. `None` sin caché.
    pub cached_at: Option<Timestamp>,
    /// Por qué se descartó la caché. No avisa: es desechable (0006). Queda
    /// para la pantalla de salud (0015).
    pub discarded: Option<Discard>,
    /// Si los cambios del usuario se guardan en la config, y dónde (#34).
    pub settings: Settings,
    /// El orden manual y lo archivado (#35), sin las marcas de lo que ya
    /// volvió, y las alertas vistas (#74).
    pub arrangement: Arrangement,
    /// Dónde se guardan el orden, lo archivado y lo visto.
    pub state: StateFile,
}

/// Arma el arranque. Con `demo`, los datos sintéticos y `paths` no se
/// llama. Sin `demo`, la config y la caché de `paths()`, con `now` de reloj.
pub fn open(demo: bool, paths: impl FnOnce() -> Paths, now: Timestamp) -> Start {
    if demo {
        return Start {
            snapshot: demo::snapshot(),
            views: demo::views(),
            tabs: Tabs::default(),
            context: demo::context(),
            dark: None,
            notice: None,
            cached_at: None,
            discarded: None,
            settings: Settings::memory(None),
            arrangement: Arrangement::default(),
            state: StateFile::memory(),
        };
    }
    let paths = paths();
    let start = config::startup(paths.config);
    let (snapshot, cached_at, discarded) = match paths.state.as_deref().map(cache::load) {
        Some(Loaded::Found(cached)) => (cached.snapshot, Some(cached.saved_at), None),
        Some(Loaded::Discarded(why)) => (Snapshot::default(), None, Some(why)),
        Some(Loaded::Missing) | None => (Snapshot::default(), None, None),
    };
    // Lo que volvió con actividad nueva se borra en memoria. El archivo se
    // corrige en el próximo guardado: abrir nunca escribe.
    let (mut arrangement, state) = match paths.state.as_deref() {
        Some(dir) => (
            arrange::load(dir),
            StateFile::file(dir.join(store::STATE_FILE)),
        ),
        None => (Arrangement::default(), StateFile::memory()),
    };
    arrangement.expire(&snapshot);
    // Solo una config que se leyó bien (o que no existe) recibe cambios. Sin
    // ella, los cambios quedan en memoria y el aviso de arranque lo dice.
    let settings = match &start.config {
        Some(config) => Settings::file(config.path().to_owned()),
        None => Settings::memory(start.notice.clone()),
    };
    Start {
        snapshot,
        views: start.views,
        tabs: start.tabs,
        context: Context {
            bots: start.bots,
            ..Context::new(now)
        },
        dark: start.dark,
        notice: start.notice,
        cached_at,
        discarded,
        settings,
        arrangement,
        state,
    }
}
