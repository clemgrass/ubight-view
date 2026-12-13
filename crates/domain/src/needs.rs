//! "Te necesita" (requisitos, "La bandeja"): lo que pide algo de mí. Reglas
//! puras, sin IO. Reemplaza a las notificaciones de los servicios.

use crate::check::CheckStatus;
use crate::common::{ItemRef, Person, ServiceId};
use crate::pull_request::{PullRequest, PullRequestState, ReviewDecision};
use crate::security::{AlertStatus, SecurityAlert};
use crate::ticket::{Ticket, TicketStatus};

/// Quién soy yo en cada servicio: el id de mi persona (`Person::id`).
///
/// Lo entrega cada fuente al cargar: en GitHub, el login del token; en Jira,
/// el `accountId`. Sin cuenta en un servicio, nada de ese servicio es mío.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Me {
    accounts: Vec<(ServiceId, String)>,
}

impl Me {
    /// Suma mi id en `service`.
    pub fn with(mut self, service: ServiceId, id: impl Into<String>) -> Self {
        self.accounts.push((service, id.into()));
        self
    }

    /// Mis cuentas, en el orden en que se sumaron: el servicio y mi id. Lo
    /// usa la caché (#33).
    pub fn accounts(&self) -> impl Iterator<Item = (&ServiceId, &str)> {
        self.accounts
            .iter()
            .map(|(service, id)| (service, id.as_str()))
    }

    /// Si `person`, de `service`, soy yo. Compara el id exacto: viene del
    /// mismo servicio que la pieza.
    pub fn is(&self, service: &ServiceId, person: &Person) -> bool {
        self.accounts
            .iter()
            .any(|(s, id)| s == service && *id == person.id)
    }
}

/// Por qué una pieza está en "Te necesita".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Need {
    /// Me pidieron revisión en un PR.
    ReviewRequested,
    /// Mi PR tiene la CI fallida.
    ChecksFailed,
    /// Mi PR tiene cambios pedidos.
    ChangesRequested,
    /// Un ticket asignado a mí está en curso.
    TicketInProgress,
    /// Una alerta de seguridad abierta y nueva.
    NewAlert,
}

/// Los motivos de un PR, en el orden de `Need`. Solo un PR abierto, también
/// borrador, puede tenerlos.
pub fn pull_request_needs(pr: &PullRequest, me: &Me) -> Vec<Need> {
    if pr.state != PullRequestState::Open {
        return Vec::new();
    }
    let service = &pr.id.service;
    let mine = pr
        .author
        .as_ref()
        .is_some_and(|a| me.is(service, &a.person));
    let mut needs = Vec::new();
    if pr.requested_reviewers.iter().any(|r| me.is(service, r)) {
        needs.push(Need::ReviewRequested);
    }
    if mine && pr.checks == Some(CheckStatus::Failure) {
        needs.push(Need::ChecksFailed);
    }
    if mine && pr.review == Some(ReviewDecision::ChangesRequested) {
        needs.push(Need::ChangesRequested);
    }
    needs
}

/// `TicketInProgress` si estoy entre los asignados y el ticket está en curso.
pub fn ticket_needs(ticket: &Ticket, me: &Me) -> Option<Need> {
    let mine = ticket
        .assignees
        .iter()
        .any(|a| me.is(&ticket.id.service, a));
    (mine && ticket.state.status == TicketStatus::InProgress).then_some(Need::TicketInProgress)
}

/// `NewAlert` si la alerta está abierta y no está en `seen`, las alertas que
/// ya vi (#74). Sin nada visto, toda alerta abierta es nueva.
///
/// `seen` lo arma quien llama con lo que guardó (`app`).
pub fn alert_needs(alert: &SecurityAlert, seen: &[ItemRef]) -> Option<Need> {
    (alert.state.status == AlertStatus::Open && !seen.contains(&alert.id)).then_some(Need::NewAlert)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::Timestamp;
    use crate::pull_request::{Author, Mergeable};
    use crate::security::{AlertKind, AlertState};
    use crate::ticket::TicketState;

    fn github() -> ServiceId {
        ServiceId::new("github")
    }

    fn person(id: &str) -> Person {
        Person {
            id: id.to_owned(),
            name: id.to_owned(),
        }
    }

    fn me() -> Me {
        Me::default()
            .with(github(), "yo-demo")
            .with(ServiceId::new("jira"), "cuenta-yo")
    }

    /// Un PR abierto de `author`, sin revisión pedida, con CI en verde.
    fn pr(author: &str) -> PullRequest {
        PullRequest {
            id: ItemRef::new(github(), "demo/repo#1"),
            project: ItemRef::new(github(), "demo/repo"),
            key: "#1".to_owned(),
            title: "pr".to_owned(),
            url: "https://github.example/demo/repo/pull/1".to_owned(),
            state: PullRequestState::Open,
            is_draft: false,
            mergeable: Mergeable::Mergeable,
            review: None,
            requested_reviewers: Vec::new(),
            author: Some(Author {
                person: person(author),
                is_bot: false,
            }),
            branch: "rama".to_owned(),
            checks: Some(CheckStatus::Success),
            updated_at: Timestamp::from_unix_seconds(0),
            groupings: Vec::new(),
            labels: Vec::new(),
            tickets: Vec::new(),
        }
    }

    // --- Quién soy yo ---

    #[test]
    fn me_matches_my_id_in_that_service() {
        assert!(me().is(&github(), &person("yo-demo")));
        assert!(me().is(&ServiceId::new("jira"), &person("cuenta-yo")));
    }

    #[test]
    fn me_does_not_match_my_id_in_another_service() {
        assert!(!me().is(&ServiceId::new("jira"), &person("yo-demo")));
        assert!(!me().is(&ServiceId::new("plane"), &person("yo-demo")));
    }

    #[test]
    fn accounts_list_mine_in_order() {
        let me = me();
        let accounts: Vec<(&str, &str)> = me
            .accounts()
            .map(|(service, id)| (service.as_str(), id))
            .collect();

        assert_eq!(accounts, [("github", "yo-demo"), ("jira", "cuenta-yo")]);
        assert_eq!(Me::default().accounts().count(), 0);
    }

    #[test]
    fn nobody_is_me_without_accounts() {
        assert!(!Me::default().is(&github(), &person("yo-demo")));
        assert!(!me().is(&github(), &person("otra-demo")));
    }

    // --- Revisión pedida a mí ---

    #[test]
    fn review_requested_to_me_needs_me() {
        let p = PullRequest {
            review: Some(ReviewDecision::ReviewRequired),
            requested_reviewers: vec![person("yo-demo")],
            ..pr("otra-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), vec![Need::ReviewRequested]);
    }

    #[test]
    fn review_requested_to_me_among_others_needs_me() {
        let p = PullRequest {
            requested_reviewers: vec![person("otra-demo"), person("yo-demo")],
            ..pr("tercera-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), vec![Need::ReviewRequested]);
    }

    #[test]
    fn review_requested_to_someone_else_does_not() {
        let p = PullRequest {
            review: Some(ReviewDecision::ReviewRequired),
            requested_reviewers: vec![person("otra-demo")],
            ..pr("tercera-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), Vec::new());
    }

    #[test]
    fn closed_or_merged_pull_requests_never_need_me() {
        for state in [PullRequestState::Closed, PullRequestState::Merged] {
            let p = PullRequest {
                state,
                review: Some(ReviewDecision::ChangesRequested),
                requested_reviewers: vec![person("yo-demo")],
                checks: Some(CheckStatus::Failure),
                ..pr("yo-demo")
            };

            assert_eq!(pull_request_needs(&p, &me()), Vec::new(), "{state:?}");
        }
    }

    // --- Mi PR con CI fallido ---

    #[test]
    fn my_pull_request_with_failed_checks_needs_me() {
        let p = PullRequest {
            checks: Some(CheckStatus::Failure),
            ..pr("yo-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), vec![Need::ChecksFailed]);
    }

    #[test]
    fn my_draft_with_failed_checks_needs_me() {
        let p = PullRequest {
            is_draft: true,
            checks: Some(CheckStatus::Failure),
            ..pr("yo-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), vec![Need::ChecksFailed]);
    }

    #[test]
    fn failed_checks_of_someone_else_or_mine_running_do_not() {
        let other = PullRequest {
            checks: Some(CheckStatus::Failure),
            ..pr("otra-demo")
        };
        let running = PullRequest {
            checks: Some(CheckStatus::Pending),
            ..pr("yo-demo")
        };
        let without_author = PullRequest {
            author: None,
            checks: Some(CheckStatus::Failure),
            ..pr("yo-demo")
        };

        assert_eq!(pull_request_needs(&other, &me()), Vec::new());
        assert_eq!(pull_request_needs(&running, &me()), Vec::new());
        assert_eq!(pull_request_needs(&without_author, &me()), Vec::new());
    }

    #[test]
    fn my_login_in_another_service_is_not_me() {
        let p = PullRequest {
            id: ItemRef::new(ServiceId::new("jira"), "1"),
            checks: Some(CheckStatus::Failure),
            requested_reviewers: vec![person("yo-demo")],
            ..pr("yo-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), Vec::new());
    }

    // --- Mi PR con cambios pedidos ---

    #[test]
    fn my_pull_request_with_changes_requested_needs_me() {
        let p = PullRequest {
            review: Some(ReviewDecision::ChangesRequested),
            ..pr("yo-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), vec![Need::ChangesRequested]);
    }

    #[test]
    fn my_pull_request_can_have_several_reasons() {
        let p = PullRequest {
            review: Some(ReviewDecision::ChangesRequested),
            checks: Some(CheckStatus::Failure),
            ..pr("yo-demo")
        };

        assert_eq!(
            pull_request_needs(&p, &me()),
            vec![Need::ChecksFailed, Need::ChangesRequested]
        );
    }

    #[test]
    fn changes_requested_on_someone_elses_pull_request_do_not() {
        let p = PullRequest {
            review: Some(ReviewDecision::ChangesRequested),
            ..pr("otra-demo")
        };
        let approved = PullRequest {
            review: Some(ReviewDecision::Approved),
            ..pr("yo-demo")
        };

        assert_eq!(pull_request_needs(&p, &me()), Vec::new());
        assert_eq!(pull_request_needs(&approved, &me()), Vec::new());
    }

    // --- Ticket mío en curso ---

    fn ticket(service: &str, status: TicketStatus, assignees: &[&str]) -> Ticket {
        Ticket {
            id: ItemRef::new(ServiceId::new(service), "1"),
            project: ItemRef::new(ServiceId::new(service), "T"),
            key: "T-1".to_owned(),
            title: "ticket".to_owned(),
            url: "https://jira.example/browse/T-1".to_owned(),
            state: TicketState::new(status, "original"),
            assignees: assignees.iter().map(|a| person(a)).collect(),
            labels: Vec::new(),
            updated_at: Timestamp::from_unix_seconds(0),
            closed_at: None,
            parent: None,
            groupings: Vec::new(),
        }
    }

    #[test]
    fn my_ticket_in_progress_needs_me() {
        let t = ticket("jira", TicketStatus::InProgress, &["cuenta-yo"]);

        assert_eq!(ticket_needs(&t, &me()), Some(Need::TicketInProgress));
    }

    #[test]
    fn my_ticket_in_progress_shared_with_someone_needs_me() {
        let t = ticket("jira", TicketStatus::InProgress, &["otra", "cuenta-yo"]);

        assert_eq!(ticket_needs(&t, &me()), Some(Need::TicketInProgress));
    }

    #[test]
    fn my_ticket_not_in_progress_does_not() {
        for status in [
            TicketStatus::Pending,
            TicketStatus::Done,
            TicketStatus::Discarded,
        ] {
            let t = ticket("jira", status, &["cuenta-yo"]);

            assert_eq!(ticket_needs(&t, &me()), None, "{status:?}");
        }
    }

    #[test]
    fn ticket_in_progress_of_someone_else_does_not() {
        let other = ticket("jira", TicketStatus::InProgress, &["otra"]);
        let nobody = ticket("jira", TicketStatus::InProgress, &[]);
        // Mi login de GitHub como asignado de Jira no soy yo.
        let wrong_service = ticket("jira", TicketStatus::InProgress, &["yo-demo"]);

        assert_eq!(ticket_needs(&other, &me()), None);
        assert_eq!(ticket_needs(&nobody, &me()), None);
        assert_eq!(ticket_needs(&wrong_service, &me()), None);
    }

    // --- Alerta nueva ---

    fn alert(status: AlertStatus, created_at: i64) -> SecurityAlert {
        SecurityAlert {
            id: ItemRef::new(github(), "demo/repo/dependabot/1"),
            project: ItemRef::new(github(), "demo/repo"),
            kind: AlertKind::Dependency,
            state: AlertState::new(status, "open"),
            severity: None,
            title: "alerta".to_owned(),
            url: "https://github.example/demo/repo/security/dependabot/1".to_owned(),
            created_at: Timestamp::from_unix_seconds(created_at),
        }
    }

    fn seen(ids: &[&str]) -> Vec<ItemRef> {
        ids.iter().map(|id| ItemRef::new(github(), *id)).collect()
    }

    #[test]
    fn open_alert_not_seen_is_new() {
        let others = seen(&["demo/repo/dependabot/2"]);

        assert_eq!(
            alert_needs(&alert(AlertStatus::Open, 2_000), &others),
            Some(Need::NewAlert)
        );
    }

    #[test]
    fn with_nothing_seen_every_open_alert_is_new() {
        // El primer arranque: no importa cuándo se creó.
        assert_eq!(
            alert_needs(&alert(AlertStatus::Open, 0), &[]),
            Some(Need::NewAlert)
        );
    }

    #[test]
    fn seen_alert_is_not_new() {
        let seen = seen(&["demo/repo/dependabot/2", "demo/repo/dependabot/1"]);

        assert_eq!(alert_needs(&alert(AlertStatus::Open, 2_000), &seen), None);
    }

    #[test]
    fn closed_alert_is_not_new() {
        assert_eq!(alert_needs(&alert(AlertStatus::Closed, 2_000), &[]), None);
    }

    #[test]
    fn the_same_id_seen_in_another_service_does_not_count() {
        let elsewhere = [ItemRef::new(
            ServiceId::new("jira"),
            "demo/repo/dependabot/1",
        )];

        assert_eq!(
            alert_needs(&alert(AlertStatus::Open, 2_000), &elsewhere),
            Some(Need::NewAlert)
        );
    }
}
