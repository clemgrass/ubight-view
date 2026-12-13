//! El estado: lo que cambia solo o lo que hace el usuario y no es config
//! (0006, 0015). Spec: `docs/superpowers/specs/2026-12-11-cache-estado-design.md`
//! y, para el orden y el archivado,
//! `docs/superpowers/specs/2026-12-13-orden-archivado-design.md`. Las alertas
//! vistas: `docs/superpowers/specs/2026-12-13-alerta-vista-design.md`.

use serde::{Deserialize, Serialize};

/// El estado de la v1: el orden manual y el archivado (#35) y las alertas
/// vistas (#74). La salud de cada credencial (0015) llega con su issue. Un
/// campo nuevo con `#[serde(default)]` no pide versión nueva.
///
/// Lo vacío no se escribe: un estado sin nada es `{}`.
///
/// Nunca lleva una credencial: ningún campo es para un secreto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct State {
    /// El orden manual de cada pestaña.
    #[serde(skip_serializing_if = "Order::is_empty")]
    pub order: Order,
    /// Lo archivado y desde cuándo.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub archived: Vec<Archived>,
    /// Las alertas de seguridad que ya abrí: dejan de ser nuevas en "Te
    /// necesita" (#74).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seen_alerts: Vec<Item>,
}

/// El orden manual de cada pestaña: la lista completa de ids, de arriba a
/// abajo. Vacía, la pestaña sigue su orden por defecto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Order {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pull_requests: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groupings: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<Item>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub security: Vec<Item>,
}

impl Order {
    /// Si ninguna pestaña tiene orden manual.
    pub fn is_empty(&self) -> bool {
        self.tickets.is_empty()
            && self.pull_requests.is_empty()
            && self.groupings.is_empty()
            && self.checks.is_empty()
            && self.security.is_empty()
    }
}

/// Una pieza archivada y la marca: vuelve si su actividad es posterior.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archived {
    pub item: Item,
    /// La marca, en segundos Unix.
    pub at: i64,
}

/// Una pieza: el servicio y su id, como texto. `store` no depende de
/// `domain`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub service: String,
    pub id: String,
}
