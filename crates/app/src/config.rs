//! La config del usuario en la bandeja (#32): de `store` a vistas, bots,
//! pestañas y modo.
//!
//! Solo sin `--demo`: el demo no pide ni la ruta. Guardar es de quien cambia
//! algo (#34); aquí solo existe con qué hacerlo, y solo si la config se leyó
//! bien, para no escribir encima de una inválida o de una versión más nueva.

use std::path::{Path, PathBuf};

use domain::{Bots, ItemRef, ServiceId, View};
use store::{Config, Mode, TabName};

use crate::tabs::{Tab, Tabs};

pub use store::Error as ConfigError;

/// Una config que se leyó bien, con su ruta: la única que se puede guardar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserConfig {
    path: PathBuf,
    config: Config,
}

impl UserConfig {
    /// Lee la config de `path`. Sin archivo, los valores por defecto; no crea
    /// nada.
    pub fn load(path: PathBuf) -> Result<Self, ConfigError> {
        let config = store::load(&path)?;
        Ok(Self { path, config })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Las vistas del panel izquierdo. Validarlas (nombres, proyectos
    /// repetidos) es de #34.
    pub fn views(&self) -> Vec<View> {
        self.config
            .views
            .iter()
            .map(|view| View {
                name: view.name.clone(),
                projects: view
                    .projects
                    .iter()
                    .map(|p| ItemRef::new(ServiceId::new(p.service.clone()), p.id.clone()))
                    .collect(),
            })
            .collect()
    }

    /// Los logins que cuentan como bot.
    pub fn bots(&self) -> Bots {
        Bots::new(self.config.bots.iter().cloned())
    }

    /// Las pestañas del centro.
    pub fn tabs(&self) -> Tabs {
        Tabs::with_open(self.config.tabs.iter().map(|&name| tab(name)))
    }

    /// El modo pedido: `Some(true)` oscuro, `Some(false)` claro y `None`
    /// sigue al sistema.
    pub fn dark(&self) -> Option<bool> {
        match self.config.theme.mode {
            Mode::System => None,
            Mode::Light => Some(false),
            Mode::Dark => Some(true),
        }
    }

    /// Escribe la config en su ruta (0015: solo cuando el usuario guarda).
    pub fn save(&self) -> Result<(), ConfigError> {
        store::save(&self.path, &self.config)
    }
}

/// Con qué abre la bandeja sin `--demo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Startup {
    pub views: Vec<View>,
    pub bots: Bots,
    pub tabs: Tabs,
    pub dark: Option<bool>,
    /// El aviso si la config no se pudo usar. Corto y sin valores del
    /// archivo.
    pub notice: Option<String>,
    /// La config leída. `None` si no hay ruta o si falló: así nada la
    /// sobrescribe.
    pub config: Option<UserConfig>,
}

impl Default for Startup {
    /// Los valores por defecto: sin vistas ni bots, las cinco pestañas y el
    /// modo del sistema.
    fn default() -> Self {
        Self {
            views: Vec::new(),
            bots: Bots::default(),
            tabs: Tabs::default(),
            dark: None,
            notice: None,
            config: None,
        }
    }
}

/// Arma el arranque desde la config de `path`. Sin ruta (sin HOME), los
/// valores por defecto sin aviso. Con un error, los valores por defecto y el
/// aviso.
pub fn startup(path: Option<PathBuf>) -> Startup {
    let Some(path) = path else {
        return Startup::default();
    };
    match UserConfig::load(path) {
        Ok(config) => Startup {
            views: config.views(),
            bots: config.bots(),
            tabs: config.tabs(),
            dark: config.dark(),
            notice: None,
            config: Some(config),
        },
        Err(error) => Startup {
            notice: Some(notice(&error)),
            ..Startup::default()
        },
    }
}

/// La ruta de la config del usuario (0006). Solo la arma: no lee nada.
pub fn user_path() -> Option<PathBuf> {
    store::config_path()
}

/// El aviso de una config que no se usa. El error de `store` no cita valores
/// del archivo.
fn notice(error: &ConfigError) -> String {
    format!("No se usa la config: {error}. Se abre con los valores por defecto.")
}

/// La pestaña de un nombre del archivo.
fn tab(name: TabName) -> Tab {
    match name {
        TabName::Tickets => Tab::Tickets,
        TabName::PullRequests => Tab::PullRequests,
        TabName::Groupings => Tab::Groupings,
        TabName::Checks => Tab::Checks,
        TabName::Security => Tab::Security,
    }
}
