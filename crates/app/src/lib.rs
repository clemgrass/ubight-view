//! Estado de la bandeja, ciclo de refresco y mods. Sin GUI.

pub mod appearance;
pub mod dates;
pub mod demo;
pub mod list;
pub mod panes;
pub mod sidebar;
mod snapshot;
pub mod tabs;

pub use snapshot::{Capability, Reason, Snapshot, Unavailable};
