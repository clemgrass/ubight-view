//! La agrupación neutral: milestone, sprint, epic, versión, cycle o module.

use crate::common::{ItemRef, Timestamp};

/// Tipo de agrupación (0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupingKind {
    Milestone,
    Sprint,
    Epic,
    Version,
    Cycle,
    Module,
}

/// Estado neutral de una agrupación.
///
/// Un sprint futuro es `Upcoming`. Lo que sigue abierto es `Active`. Lo cerrado,
/// hecho, liberado o archivado es `Closed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupingStatus {
    Upcoming,
    Active,
    Closed,
}

/// Una agrupación. Los campos salen de `docs/fuentes/matriz.md` §2.
///
/// No lista sus tickets: la relación vive en `Ticket::groupings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grouping {
    pub id: ItemRef,
    /// El proyecto, como en `View::projects`: el repo de un milestone, el
    /// proyecto de Jira de un epic o una versión. Un sprint de Jira cuelga de
    /// un board y no tiene.
    pub project: Option<ItemRef>,
    pub kind: GroupingKind,
    pub name: String,
    pub status: GroupingStatus,
    pub start: Option<Timestamp>,
    /// El plazo: `dueOn`, `endDate` o `releaseDate`.
    pub due: Option<Timestamp>,
    pub closed_at: Option<Timestamp>,
    /// Algunos servicios no la mandan.
    pub url: Option<String>,
}
