//! El estado: lo que cambia solo o lo que hace el usuario y no es config
//! (0006, 0015). Spec: `docs/superpowers/specs/2026-12-11-cache-estado-design.md`.

use serde::{Deserialize, Serialize};

/// El estado de la v1. Todavía vacío: el orden manual y el archivado (#35),
/// la salud de cada credencial (0015) y las alertas vistas llegan con sus
/// issues. Un campo nuevo con `#[serde(default)]` no pide versión nueva.
///
/// Nunca lleva una credencial: ningún campo es para un secreto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {}
