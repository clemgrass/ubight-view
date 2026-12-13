//! Config, caché y estado en disco.
//!
//! La config es un TOML en `$XDG_CONFIG_HOME/ubight-view/config.toml` (0006),
//! con `version` y migración hacia adelante. Nunca lleva una credencial.
//! Spec: `docs/superpowers/specs/2026-12-10-config-store-design.md`.
//! La app guarda con `update`, que sigue un `config.toml` que es un enlace
//! (#34): `docs/superpowers/specs/2026-12-11-guardar-config-design.md`.
//!
//! La caché y el estado son JSON versionados en
//! `$XDG_STATE_HOME/ubight-view/` (0006, 0015). Son desechables: uno que no
//! calza se descarta sin error.
//! Spec: `docs/superpowers/specs/2026-12-11-cache-estado-design.md`.

pub mod cache;
mod config;
mod error;
mod file;
mod local;
mod state;
mod version;

pub use cache::Cache;
pub use config::{Config, ModName, Mode, ProjectRef, TabName, Theme, ViewConfig};
pub use error::Error;
pub use file::{CONFIG_FILE, config_path, load, save, update};
pub use local::{
    CACHE_FILE, CACHE_VERSION, Discard, Loaded, STATE_FILE, STATE_VERSION, load_cache, load_state,
    save_cache, save_state, state_dir, update_state,
};
pub use state::{Archived, Item, Order, State};
pub use version::CURRENT;
