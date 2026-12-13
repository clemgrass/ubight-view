//! Estado de la bandeja, ciclo de refresco y mods. Sin GUI.

pub mod appearance;
pub mod arrange;
pub mod browser;
pub mod cache;
pub mod config;
mod context;
pub mod dates;
pub mod demo;
pub mod detail;
pub mod list;
pub mod needs;
pub mod panes;
pub mod sidebar;
mod snapshot;
pub mod start;
pub mod tabs;
pub mod views;

pub use context::{Context, Filter, NEW_ALERT_DAYS};
pub use snapshot::{Capability, Reason, Snapshot, Unavailable};

// Lo que `ui` usa de `domain`. `ui` depende solo de `app` (AGENTS.md,
// "Arquitectura").
pub use domain::{Block, Timestamp, WebUrl};
