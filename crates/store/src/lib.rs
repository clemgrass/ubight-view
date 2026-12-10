//! Config, caché y estado en disco.
//!
//! La config es un TOML en `$XDG_CONFIG_HOME/ubight-view/config.toml` (0006),
//! con `version` y migración hacia adelante. Nunca lleva una credencial.
//! Spec: `docs/superpowers/specs/2026-12-10-config-store-design.md`.

mod config;
mod error;
mod file;
mod version;

pub use config::{Config, ModName, Mode, ProjectRef, TabName, Theme, ViewConfig};
pub use error::Error;
pub use file::{CONFIG_FILE, config_path, load, save};
pub use version::CURRENT;
