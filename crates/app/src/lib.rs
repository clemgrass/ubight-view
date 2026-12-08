//! Estado de la bandeja, ciclo de refresco y mods. Sin GUI.

pub mod appearance;
pub mod demo;
pub mod panes;
pub mod sidebar;
mod snapshot;

pub use snapshot::{Capability, Reason, Snapshot, Unavailable};
