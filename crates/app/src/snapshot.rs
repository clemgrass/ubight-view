//! Los datos neutrales de una carga.

use domain::{Check, Grouping, ItemRef, Me, PullRequest, SecurityAlert, Ticket};

/// Todo lo que entrega una carga, con los tipos neutrales de `domain`.
///
/// Los vínculos entre piezas son referencias (`ItemRef`). Si el destino no
/// está aquí, el vínculo no se muestra (0012).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub tickets: Vec<Ticket>,
    pub groupings: Vec<Grouping>,
    pub pull_requests: Vec<PullRequest>,
    pub checks: Vec<Check>,
    pub alerts: Vec<SecurityAlert>,
    /// Capacidades que un proyecto no entregó, como la seguridad sin permiso.
    /// No es un error de la app: la pestaña lo dice (0012).
    pub unavailable: Vec<Unavailable>,
    /// Quién soy yo en cada servicio. Lo usa "Te necesita".
    pub me: Me,
}

/// Una capacidad de un servicio (0012). Cada una es un mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    Tickets,
    PullRequests,
    Groupings,
    Checks,
    Security,
}

/// Por qué una capacidad no está disponible en un proyecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// La credencial no alcanza: secret scanning pide ser admin del repo.
    NoPermission,
    /// El servicio no la tiene activada: code scanning sin Advanced Security.
    NotEnabled,
}

/// Una capacidad que no está disponible en un proyecto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    pub capability: Capability,
    pub project: ItemRef,
    pub reason: Reason,
}
