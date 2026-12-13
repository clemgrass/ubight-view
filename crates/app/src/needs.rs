//! "Te necesita" en la bandeja (requisitos, "La bandeja"): los motivos de
//! cada pieza, cómo se dicen y el número del panel izquierdo. Las reglas
//! viven en `domain`; aquí solo se aplican a un `Snapshot`.

use domain::{
    Need, PullRequest, SecurityAlert, Ticket, alert_needs, pull_request_needs, ticket_needs,
};

use crate::arrange::Arrangement;
use crate::list::{self, Chip, SEPARATOR, Tone, chip};
use crate::tabs::Tab;
use crate::{Filter, Snapshot};

pub(crate) fn of_ticket(s: &Snapshot, t: &Ticket) -> Vec<Need> {
    ticket_needs(t, &s.me).into_iter().collect()
}

pub(crate) fn of_pull_request(s: &Snapshot, p: &PullRequest) -> Vec<Need> {
    pull_request_needs(p, &s.me)
}

/// `NewAlert` si la alerta está abierta y no está entre las vistas de
/// `arrangement` (#74).
pub(crate) fn of_alert(arrangement: &Arrangement, a: &SecurityAlert) -> Vec<Need> {
    alert_needs(a, arrangement.seen()).into_iter().collect()
}

/// El motivo, corto y en español.
pub(crate) fn reason(need: Need) -> &'static str {
    match need {
        Need::ReviewRequested => "Te piden revisión",
        Need::ChecksFailed => "Tu CI falló",
        Need::ChangesRequested => "Te piden cambios",
        Need::TicketInProgress => "Tuyo, en curso",
        Need::NewAlert => "Alerta nueva",
    }
}

/// Un chip `warn` por motivo: el color de "Te necesita" en el panel.
pub(crate) fn chips(needs: &[Need]) -> Vec<Chip> {
    needs.iter().map(|&n| chip(reason(n), Tone::Warn)).collect()
}

/// Los motivos en una línea, para el detalle.
pub(crate) fn reasons(needs: &[Need]) -> String {
    needs
        .iter()
        .map(|&n| reason(n))
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}

/// El número de "Te necesita" en el panel izquierdo: la suma de las filas de
/// las cinco pestañas con ese filtro, estén o no abiertas. Sin lo archivado
/// ni lo visto.
pub fn count(snapshot: &Snapshot, arrangement: &Arrangement) -> usize {
    Tab::ALL
        .iter()
        .map(|&tab| list::count(tab, snapshot, &Filter::NeedsYou, arrangement))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::list::List;

    #[test]
    fn demo_needs_you_nine_times() {
        // Cinco piezas mías y las cuatro alertas abiertas: en el demo no hay
        // nada visto (#74).
        assert_eq!(count(&demo::snapshot(), &Arrangement::default()), 9);
    }

    #[test]
    fn count_is_the_rows_of_every_tab() {
        let (s, cx) = (demo::snapshot(), demo::context());
        let rows: usize = Tab::ALL
            .iter()
            .map(|&tab| List::of(tab, &s, &cx, &Filter::NeedsYou).rows.len())
            .sum();

        assert_eq!(count(&s, &Arrangement::default()), rows);
    }

    #[test]
    fn count_is_global_and_does_not_follow_a_view() {
        // "Te necesita" es una fila aparte del panel (#63): con "Producto"
        // elegido sigue diciendo 9, y cuenta los PRs de demo/motor, que no
        // están en la vista.
        let s = demo::snapshot();
        let producto = &demo::views()[0].projects;
        let outside = list::pull_requests(&s, &Filter::NeedsYou)
            .filter(|p| !producto.contains(&p.project))
            .count();

        assert_eq!(count(&s, &Arrangement::default()), 9);
        assert_eq!(outside, 2);
    }

    #[test]
    fn archived_pieces_do_not_count() {
        let (s, cx) = (demo::snapshot(), demo::context());
        let mut arrangement = Arrangement::default();
        let pr = list::pull_requests(&s, &Filter::NeedsYou)
            .next()
            .expect("el demo tiene PRs que te necesitan");
        arrangement.archive(&pr.id, cx.now, pr.updated_at);

        assert_eq!(count(&s, &arrangement), 8);
    }

    #[test]
    fn nobody_needs_you_without_me() {
        let mut s = demo::snapshot();
        s.me = domain::Me::default();
        // Sin "yo", solo quedan las alertas nuevas.
        assert_eq!(count(&s, &Arrangement::default()), 4);
        assert_eq!(count(&Snapshot::default(), &Arrangement::default()), 0);
    }

    #[test]
    fn seen_alerts_do_not_count() {
        let s = demo::snapshot();
        let mut arrangement = Arrangement::default();
        // Vista y suelta: eligió otra fila después.
        arrangement.choose(&s.alerts[0].id, true);
        arrangement.choose(&s.tickets[0].id, false);

        assert_eq!(count(&s, &arrangement), 8);
    }

    #[test]
    fn every_reason_has_a_short_text() {
        let all = [
            Need::ReviewRequested,
            Need::ChecksFailed,
            Need::ChangesRequested,
            Need::TicketInProgress,
            Need::NewAlert,
        ];

        assert_eq!(
            reasons(&all),
            "Te piden revisión · Tu CI falló · Te piden cambios · Tuyo, en curso · Alerta nueva"
        );
        assert!(chips(&all).iter().all(|c| c.tone == Tone::Warn));
        assert_eq!(reasons(&[]), "");
    }
}
