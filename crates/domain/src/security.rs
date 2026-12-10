//! La alerta de seguridad neutral.

use crate::common::{ItemRef, Timestamp};

/// Si un secreto filtrado todavía sirve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretValidity {
    Active,
    Inactive,
    Unknown,
}

/// Tipo de alerta. La validez solo existe en los secretos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertKind {
    Dependency,
    Code,
    Secret { validity: SecretValidity },
}

/// Estado neutral de una alerta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertStatus {
    Open,
    Closed,
}

/// El estado neutral y el nombre original del servicio (`fixed`, `dismissed`…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertState {
    pub status: AlertStatus,
    pub original: String,
}

impl AlertState {
    pub fn new(status: AlertStatus, original: impl Into<String>) -> Self {
        Self {
            status,
            original: original.into(),
        }
    }
}

/// Severidad neutral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

/// Una alerta de seguridad. Los campos salen de `docs/fuentes/matriz.md` §2.
///
/// No tiene campo para el valor de un secreto: nunca se guarda (0014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityAlert {
    pub id: ItemRef,
    /// El repo de la alerta, como en `View::projects`.
    pub project: ItemRef,
    pub kind: AlertKind,
    pub state: AlertState,
    /// Un secreto no tiene severidad.
    pub severity: Option<Severity>,
    pub title: String,
    pub url: String,
    pub created_at: Timestamp,
}
