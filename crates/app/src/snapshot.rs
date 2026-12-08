//! Los datos neutrales de una carga.

use domain::{Check, Grouping, PullRequest, SecurityAlert, Ticket};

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
}
