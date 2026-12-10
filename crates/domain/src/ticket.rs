//! El ticket neutral: un issue de GitHub, un ticket de Jira…

use crate::common::{ItemRef, Person, Timestamp};

/// Estado neutral de un ticket (0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TicketStatus {
    Pending,
    InProgress,
    Done,
    Discarded,
}

impl TicketStatus {
    /// Hecho y descartado cuentan como cerrados para el % y la barra (0012).
    pub fn is_closed(self) -> bool {
        matches!(self, Self::Done | Self::Discarded)
    }
}

/// El estado neutral y el nombre original del servicio, para mostrarlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketState {
    pub status: TicketStatus,
    pub original: String,
}

impl TicketState {
    pub fn new(status: TicketStatus, original: impl Into<String>) -> Self {
        Self {
            status,
            original: original.into(),
        }
    }
}

/// Un ticket. Los campos salen de `docs/fuentes/matriz.md` §2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub id: ItemRef,
    /// El proyecto del ticket: `github` + `owner/repo` o `jira` + `CLAVE`,
    /// como en `View::projects`.
    pub project: ItemRef,
    /// La clave visible: `#12` o `PRB-12`. Una que empieza con `#` es
    /// relativa a su proyecto; `PRB-12` ya lo nombra.
    pub key: String,
    pub title: String,
    pub url: String,
    pub state: TicketState,
    pub assignees: Vec<Person>,
    pub labels: Vec<String>,
    pub updated_at: Timestamp,
    /// Puede faltar aunque esté cerrado: Jira no siempre la manda.
    pub closed_at: Option<Timestamp>,
    /// El ticket padre de una subtask o sub-issue. Un epic padre va en `groupings`.
    pub parent: Option<ItemRef>,
    /// Las agrupaciones del ticket: 0 a n.
    pub groupings: Vec<ItemRef>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn done_is_closed() {
        assert!(TicketStatus::Done.is_closed());
    }

    #[test]
    fn discarded_is_closed() {
        assert!(TicketStatus::Discarded.is_closed());
    }

    #[test]
    fn pending_and_in_progress_are_not_closed() {
        assert!(!TicketStatus::Pending.is_closed());
        assert!(!TicketStatus::InProgress.is_closed());
    }
}
