//! El check neutral: una corrida de CI.

use crate::common::{ItemRef, Person, Timestamp};

/// Estado neutral de un check. Lo usa también el resumen de checks de un PR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckStatus {
    Success,
    Failure,
    Pending,
}

/// Una corrida de CI, como un workflow run. Los campos salen de
/// `docs/fuentes/matriz.md` §2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub id: ItemRef,
    /// El repo de la corrida, como en `View::projects`.
    pub project: ItemRef,
    pub name: String,
    pub status: CheckStatus,
    pub branch: String,
    /// El SHA del commit.
    pub commit: String,
    /// Lo que la disparó: `push`, `pull_request`…
    pub trigger: String,
    /// Número de intento: 1 la primera vez.
    pub attempt: u32,
    pub url: String,
    pub updated_at: Timestamp,
    pub actor: Option<Person>,
}
