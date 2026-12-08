//! Avance de una agrupación: el % y la barra de bloques. Reglas puras (0003, 0012, 0017).

use crate::common::ItemRef;
use crate::ticket::Ticket;

/// Tickets cerrados y total de una agrupación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    closed: usize,
    total: usize,
}

impl Progress {
    /// Cuenta los tickets que están en `grouping`. Un ticket en varias
    /// agrupaciones cuenta en cada una.
    pub fn of(grouping: &ItemRef, tickets: &[Ticket]) -> Self {
        let mut progress = Self {
            closed: 0,
            total: 0,
        };
        for ticket in tickets.iter().filter(|t| t.groupings.contains(grouping)) {
            progress.total += 1;
            if ticket.state.status.is_closed() {
                progress.closed += 1;
            }
        }
        progress
    }

    pub fn closed(&self) -> usize {
        self.closed
    }

    pub fn total(&self) -> usize {
        self.total
    }

    /// El % de tickets cerrados, redondeado al entero más cercano.
    ///
    /// Sin tickets no hay %: devuelve `None`. Nunca da 100 si falta uno, ni 0 si
    /// hay uno cerrado.
    pub fn percent(&self) -> Option<u8> {
        if self.total == 0 {
            return None;
        }
        if self.closed == self.total {
            return Some(100);
        }
        if self.closed == 0 {
            return Some(0);
        }
        // Redondeo al más cercano, con la mitad hacia arriba, sin flotantes.
        let rounded = (self.closed * 200 + self.total) / (self.total * 2);
        // Acá queda entre 1 y 99, así que cabe en un u8.
        Some(rounded.clamp(1, 99) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{ServiceId, Timestamp};
    use crate::ticket::{TicketState, TicketStatus};

    fn grouping(service: &str, id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new(service), id)
    }

    fn ticket(id: &str, status: TicketStatus, groupings: &[&ItemRef]) -> Ticket {
        Ticket {
            id: ItemRef::new(ServiceId::new("svc"), id),
            key: id.to_owned(),
            title: format!("ticket {id}"),
            url: format!("https://example.test/{id}"),
            state: TicketState::new(status, "original"),
            assignees: Vec::new(),
            labels: Vec::new(),
            updated_at: Timestamp::from_unix_seconds(0),
            closed_at: None,
            parent: None,
            groupings: groupings.iter().map(|g| (*g).clone()).collect(),
        }
    }

    #[test]
    fn done_and_discarded_count_as_closed() {
        let g = grouping("svc", "m1");
        let tickets = [
            ticket("1", TicketStatus::Done, &[&g]),
            ticket("2", TicketStatus::Discarded, &[&g]),
            ticket("3", TicketStatus::Pending, &[&g]),
            ticket("4", TicketStatus::InProgress, &[&g]),
        ];

        let progress = Progress::of(&g, &tickets);

        assert_eq!((progress.closed(), progress.total()), (2, 4));
        assert_eq!(progress.percent(), Some(50));
    }

    #[test]
    fn empty_grouping_has_no_percent() {
        let g = grouping("svc", "m1");

        let progress = Progress::of(&g, &[]);

        assert_eq!((progress.closed(), progress.total()), (0, 0));
        assert_eq!(progress.percent(), None);
    }

    #[test]
    fn tickets_of_other_groupings_do_not_count() {
        let g = grouping("svc", "m1");
        let other = grouping("svc", "m2");
        let same_id_other_service = grouping("otro", "m1");
        let tickets = [
            ticket("1", TicketStatus::Done, &[&g]),
            ticket("2", TicketStatus::Done, &[&other]),
            ticket("3", TicketStatus::Done, &[&same_id_other_service]),
            ticket("4", TicketStatus::Pending, &[]),
        ];

        let progress = Progress::of(&g, &tickets);

        assert_eq!((progress.closed(), progress.total()), (1, 1));
    }

    #[test]
    fn ticket_in_two_groupings_counts_in_both() {
        let sprint = grouping("svc", "sprint:1");
        let version = grouping("svc", "version:1");
        let tickets = [
            ticket("1", TicketStatus::Done, &[&sprint, &version]),
            ticket("2", TicketStatus::Pending, &[&sprint]),
        ];

        let in_sprint = Progress::of(&sprint, &tickets);
        let in_version = Progress::of(&version, &tickets);

        assert_eq!((in_sprint.closed(), in_sprint.total()), (1, 2));
        assert_eq!((in_version.closed(), in_version.total()), (1, 1));
    }

    #[test]
    fn percent_rounds_to_nearest() {
        assert_eq!(
            Progress {
                closed: 3,
                total: 7
            }
            .percent(),
            Some(43)
        );
        assert_eq!(
            Progress {
                closed: 1,
                total: 3
            }
            .percent(),
            Some(33)
        );
        assert_eq!(
            Progress {
                closed: 2,
                total: 3
            }
            .percent(),
            Some(67)
        );
        assert_eq!(
            Progress {
                closed: 1,
                total: 8
            }
            .percent(),
            Some(13)
        );
    }

    #[test]
    fn percent_is_100_only_when_all_closed() {
        assert_eq!(
            Progress {
                closed: 199,
                total: 200
            }
            .percent(),
            Some(99)
        );
        assert_eq!(
            Progress {
                closed: 4,
                total: 4
            }
            .percent(),
            Some(100)
        );
    }

    #[test]
    fn percent_is_0_only_when_none_closed() {
        assert_eq!(
            Progress {
                closed: 1,
                total: 300
            }
            .percent(),
            Some(1)
        );
        assert_eq!(
            Progress {
                closed: 0,
                total: 4
            }
            .percent(),
            Some(0)
        );
    }
}
