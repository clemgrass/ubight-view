//! Avance de una agrupación: el % y la barra de bloques. Reglas puras (0003, 0012, 0017).

use crate::common::ItemRef;
use crate::pull_request::{PullRequest, PullRequestState};
use crate::ticket::Ticket;

/// Un bloque de la barra: uno por ticket (0017).
///
/// El orden de las variantes es el de la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Block {
    /// Ticket hecho o descartado. Se dibuja lleno.
    Closed,
    /// Ticket abierto con al menos un PR abierto. Se dibuja solo con borde.
    OpenWithPr,
    /// Ticket abierto sin PR abierto. Se dibuja como una línea fina abajo.
    Open,
}

/// La barra de bloques de `grouping`: cerrados, con PR y abiertos, en ese orden.
///
/// Un PR cuenta si está abierto, aunque sea borrador, y lista el ticket en
/// `tickets`. Un ticket cerrado es `Closed` aunque tenga un PR abierto.
pub fn blocks(grouping: &ItemRef, tickets: &[Ticket], prs: &[PullRequest]) -> Vec<Block> {
    let mut bar: Vec<Block> = tickets
        .iter()
        .filter(|t| t.groupings.contains(grouping))
        .map(|t| block(t, prs))
        .collect();
    bar.sort_unstable();
    bar
}

/// El bloque de un ticket, con las reglas de `blocks`.
pub fn block(ticket: &Ticket, prs: &[PullRequest]) -> Block {
    let has_open_pr = prs
        .iter()
        .any(|pr| pr.state == PullRequestState::Open && pr.tickets.contains(&ticket.id));
    if ticket.state.status.is_closed() {
        Block::Closed
    } else if has_open_pr {
        Block::OpenWithPr
    } else {
        Block::Open
    }
}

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

/// Cuánto sube una agrupación si se cierran unos tickets: el avance antes y
/// después.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rise {
    pub before: Progress,
    pub after: Progress,
}

/// Cuánto sube `grouping` si se cierran los tickets `closing` (requisitos,
/// "La bandeja"). Un ticket pasa su id; un PR, los tickets que cierra.
///
/// Cuenta solo los de `closing` que están en `tickets`, abiertos y en
/// `grouping`. Un id repetido cuenta una vez. Si ninguno cuenta, no sube nada:
/// devuelve `None`.
pub fn rise(grouping: &ItemRef, closing: &[ItemRef], tickets: &[Ticket]) -> Option<Rise> {
    let before = Progress::of(grouping, tickets);
    let closes = tickets
        .iter()
        .filter(|t| {
            t.groupings.contains(grouping) && !t.state.status.is_closed() && closing.contains(&t.id)
        })
        .count();
    (closes > 0).then_some(Rise {
        before,
        after: Progress {
            closed: before.closed + closes,
            total: before.total,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{ServiceId, Timestamp};
    use crate::pull_request::Mergeable;
    use crate::ticket::{TicketState, TicketStatus};

    fn grouping(service: &str, id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new(service), id)
    }

    fn ticket(id: &str, status: TicketStatus, groupings: &[&ItemRef]) -> Ticket {
        Ticket {
            id: ItemRef::new(ServiceId::new("svc"), id),
            project: ItemRef::new(ServiceId::new("svc"), "p"),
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

    fn percent(closed: usize, total: usize) -> Option<u8> {
        Progress { closed, total }.percent()
    }

    #[test]
    fn percent_rounds_to_nearest() {
        assert_eq!(percent(3, 7), Some(43));
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(2, 3), Some(67));
        assert_eq!(percent(1, 8), Some(13));
    }

    #[test]
    fn percent_is_100_only_when_all_closed() {
        assert_eq!(percent(199, 200), Some(99));
        assert_eq!(percent(4, 4), Some(100));
    }

    #[test]
    fn percent_is_0_only_when_none_closed() {
        assert_eq!(percent(1, 300), Some(1));
        assert_eq!(percent(0, 4), Some(0));
    }

    fn pr(id: &str, state: PullRequestState, is_draft: bool, tickets: &[&ItemRef]) -> PullRequest {
        PullRequest {
            id: ItemRef::new(ServiceId::new("svc"), format!("pr:{id}")),
            project: ItemRef::new(ServiceId::new("svc"), "p"),
            key: format!("#{id}"),
            title: format!("pr {id}"),
            url: format!("https://example.test/pr/{id}"),
            state,
            is_draft,
            mergeable: Mergeable::Unknown,
            review: None,
            requested_reviewers: Vec::new(),
            author: None,
            branch: format!("rama-{id}"),
            checks: None,
            updated_at: Timestamp::from_unix_seconds(0),
            groupings: Vec::new(),
            labels: Vec::new(),
            tickets: tickets.iter().map(|t| (*t).clone()).collect(),
        }
    }

    // --- Cuánto sube ---

    fn ids(tickets: &[&Ticket]) -> Vec<ItemRef> {
        tickets.iter().map(|t| t.id.clone()).collect()
    }

    type Tally = ((usize, usize), (usize, usize));

    fn tally(rise: Option<Rise>) -> Option<Tally> {
        rise.map(|r| {
            (
                (r.before.closed(), r.before.total()),
                (r.after.closed(), r.after.total()),
            )
        })
    }

    #[test]
    fn closing_an_open_ticket_raises_its_grouping() {
        let g = grouping("svc", "m1");
        let tickets = [
            ticket("1", TicketStatus::Done, &[&g]),
            ticket("2", TicketStatus::Done, &[&g]),
            ticket("3", TicketStatus::Discarded, &[&g]),
            ticket("4", TicketStatus::Pending, &[&g]),
            ticket("5", TicketStatus::InProgress, &[&g]),
            ticket("6", TicketStatus::Pending, &[&g]),
            ticket("7", TicketStatus::Pending, &[&g]),
        ];

        let up = rise(&g, &ids(&[&tickets[4]]), &tickets).expect("sube");

        assert_eq!(tally(Some(up)), Some(((3, 7), (4, 7))));
        assert_eq!(
            (up.before.percent(), up.after.percent()),
            (Some(43), Some(57))
        );
    }

    #[test]
    fn closing_an_already_closed_ticket_raises_nothing() {
        let g = grouping("svc", "m1");
        let tickets = [
            ticket("1", TicketStatus::Done, &[&g]),
            ticket("2", TicketStatus::Discarded, &[&g]),
            ticket("3", TicketStatus::Pending, &[&g]),
        ];

        assert_eq!(rise(&g, &ids(&[&tickets[0]]), &tickets), None);
        assert_eq!(rise(&g, &ids(&[&tickets[1]]), &tickets), None);
    }

    #[test]
    fn ticket_without_the_grouping_raises_nothing() {
        let g = grouping("svc", "m1");
        let other = grouping("svc", "m2");
        let tickets = [
            ticket("1", TicketStatus::Pending, &[]),
            ticket("2", TicketStatus::Pending, &[&other]),
            ticket("3", TicketStatus::Pending, &[&g]),
        ];

        assert_eq!(rise(&g, &ids(&[&tickets[0]]), &tickets), None);
        assert_eq!(rise(&g, &ids(&[&tickets[1]]), &tickets), None);
        assert_eq!(rise(&g, &[], &tickets), None);
    }

    #[test]
    fn ticket_that_is_not_loaded_raises_nothing() {
        let g = grouping("svc", "m1");
        let tickets = [ticket("1", TicketStatus::Pending, &[&g])];
        let missing = ItemRef::new(ServiceId::new("svc"), "9");
        let same_id_other_service = ItemRef::new(ServiceId::new("otro"), "1");

        assert_eq!(rise(&g, &[missing, same_id_other_service], &tickets), None);
    }

    #[test]
    fn pull_request_closing_two_tickets_raises_both_at_once() {
        let g = grouping("svc", "m1");
        let other = grouping("svc", "m2");
        let tickets = [
            ticket("1", TicketStatus::Done, &[&g]),
            ticket("2", TicketStatus::Pending, &[&g]),
            ticket("3", TicketStatus::Pending, &[&g, &other]),
            ticket("4", TicketStatus::Pending, &[&g]),
            ticket("5", TicketStatus::Done, &[&g]),
        ];
        // Cierra 2 y 3 de m1 y 5, que ya estaba cerrado. 3 también está en m2.
        let closing = ids(&[&tickets[1], &tickets[2], &tickets[4]]);

        assert_eq!(tally(rise(&g, &closing, &tickets)), Some(((2, 5), (4, 5))));
        assert_eq!(
            tally(rise(&other, &closing, &tickets)),
            Some(((0, 1), (1, 1)))
        );
    }

    #[test]
    fn repeated_ticket_counts_once() {
        let g = grouping("svc", "m1");
        let tickets = [
            ticket("1", TicketStatus::Pending, &[&g]),
            ticket("2", TicketStatus::Pending, &[&g]),
        ];
        let closing = ids(&[&tickets[0], &tickets[0]]);

        assert_eq!(tally(rise(&g, &closing, &tickets)), Some(((0, 2), (1, 2))));
    }

    /// El % antes y después de cerrar el primer abierto de una agrupación con
    /// `closed` cerrados de `total`.
    fn percents(closed: usize, total: usize) -> Option<(Option<u8>, Option<u8>)> {
        let g = grouping("svc", "m1");
        let tickets: Vec<Ticket> = (0..total)
            .map(|i| {
                let status = if i < closed {
                    TicketStatus::Done
                } else {
                    TicketStatus::Pending
                };
                ticket(&i.to_string(), status, &[&g])
            })
            .collect();
        let first_open = tickets[closed].id.clone();
        rise(&g, &[first_open], &tickets).map(|r| (r.before.percent(), r.after.percent()))
    }

    #[test]
    fn rise_keeps_the_rounding_edges() {
        // El último: a 100, y nunca antes.
        assert_eq!(percents(0, 1), Some((Some(0), Some(100))));
        assert_eq!(percents(198, 200), Some((Some(99), Some(99))));
        assert_eq!(percents(199, 200), Some((Some(99), Some(100))));
        // El primero: de 0 a 1, aunque 1 de 300 redondee a 0.
        assert_eq!(percents(0, 300), Some((Some(0), Some(1))));
        // Puede no moverse: 1 y 2 de 300 son 1%.
        assert_eq!(percents(1, 300), Some((Some(1), Some(1))));
    }

    #[test]
    fn each_ticket_gets_its_block_in_bar_order() {
        let g = grouping("svc", "m1");
        let other = grouping("svc", "m2");
        let tickets = [
            ticket("1", TicketStatus::Pending, &[&g]),
            ticket("2", TicketStatus::InProgress, &[&g]),
            ticket("3", TicketStatus::Done, &[&g]),
            ticket("4", TicketStatus::Discarded, &[&g]),
            ticket("5", TicketStatus::Done, &[&other]),
        ];
        let prs = [pr("9", PullRequestState::Open, false, &[&tickets[1].id])];

        let bar = blocks(&g, &tickets, &prs);

        assert_eq!(
            bar,
            [Block::Closed, Block::Closed, Block::OpenWithPr, Block::Open]
        );
    }

    #[test]
    fn closed_ticket_with_open_pr_stays_closed() {
        let g = grouping("svc", "m1");
        let tickets = [ticket("1", TicketStatus::Done, &[&g])];
        let prs = [pr("9", PullRequestState::Open, false, &[&tickets[0].id])];

        assert_eq!(blocks(&g, &tickets, &prs), [Block::Closed]);
    }

    #[test]
    fn draft_pr_counts_as_open_pr() {
        let g = grouping("svc", "m1");
        let tickets = [ticket("1", TicketStatus::Pending, &[&g])];
        let prs = [pr("9", PullRequestState::Open, true, &[&tickets[0].id])];

        assert_eq!(blocks(&g, &tickets, &prs), [Block::OpenWithPr]);
    }

    #[test]
    fn empty_grouping_has_empty_bar() {
        let g = grouping("svc", "m1");
        let tickets = [ticket("1", TicketStatus::Pending, &[])];

        assert_eq!(blocks(&g, &tickets, &[]), []);
    }

    #[test]
    fn merged_or_closed_pr_does_not_count() {
        let g = grouping("svc", "m1");
        let tickets = [
            ticket("1", TicketStatus::Pending, &[&g]),
            ticket("2", TicketStatus::Pending, &[&g]),
        ];
        let prs = [
            pr("8", PullRequestState::Merged, false, &[&tickets[0].id]),
            pr("9", PullRequestState::Closed, false, &[&tickets[1].id]),
        ];

        assert_eq!(blocks(&g, &tickets, &prs), [Block::Open, Block::Open]);
    }

    #[test]
    fn pr_of_another_ticket_does_not_count() {
        let g = grouping("svc", "m1");
        let tickets = [ticket("1", TicketStatus::Pending, &[&g])];
        let another = ItemRef::new(ServiceId::new("svc"), "2");
        let same_id_other_service = ItemRef::new(ServiceId::new("otro"), "1");
        let prs = [pr(
            "9",
            PullRequestState::Open,
            false,
            &[&another, &same_id_other_service],
        )];

        assert_eq!(blocks(&g, &tickets, &prs), [Block::Open]);
    }
}
