//! El PR neutral.

use crate::check::CheckStatus;
use crate::common::{ItemRef, Person, Timestamp};

/// Estado de un PR. Si es borrador va aparte, en `is_draft`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PullRequestState {
    Open,
    Closed,
    Merged,
}

/// Si el PR choca con su rama base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mergeable {
    Mergeable,
    Conflicting,
    /// El servicio todavía lo está calculando.
    Unknown,
}

/// La decisión de revisión del PR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
}

/// El autor de un PR y si el servicio lo marca como bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    pub person: Person,
    pub is_bot: bool,
}

/// Un PR. Los campos salen de `docs/fuentes/matriz.md` §2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub id: ItemRef,
    /// El repo del PR, como en `View::projects`.
    pub project: ItemRef,
    /// La clave visible: `#12`, relativa a su proyecto.
    pub key: String,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub is_draft: bool,
    pub mergeable: Mergeable,
    pub review: Option<ReviewDecision>,
    /// Personas a las que se les pidió revisión. Un equipo no cuenta en la V1.
    pub requested_reviewers: Vec<Person>,
    /// Falta si la cuenta del autor se borró.
    pub author: Option<Author>,
    pub branch: String,
    /// Resumen de los checks. Falta si el PR no tiene checks.
    pub checks: Option<CheckStatus>,
    pub updated_at: Timestamp,
    pub groupings: Vec<ItemRef>,
    pub labels: Vec<String>,
    /// Tickets vinculados, como los issues que el PR cierra.
    pub tickets: Vec<ItemRef>,
}
