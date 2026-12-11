//! La caché de la bandeja (#33): el último `Snapshot` en
//! `$XDG_STATE_HOME/ubight-view/cache.json`, para mostrarlo al abrir antes de
//! cualquier refresco (0006).
//!
//! `store` define la forma del archivo y aquí se convierte en las dos
//! direcciones. Cada `match` es exhaustivo: un estado nuevo en `domain` no
//! compila hasta tener su forma en el archivo.
//!
//! Solo sin `--demo`. Guardar es de quien trae datos (#39): no recibe la
//! config, así que no tiene con qué escribirla (0015).
//! Spec: `docs/superpowers/specs/2026-12-11-cache-estado-design.md`.

use std::path::{Path, PathBuf};

use domain::{
    AlertKind, AlertState, AlertStatus, Author, Check, CheckStatus, Grouping, GroupingKind,
    GroupingStatus, ItemRef, Me, Mergeable, Person, PullRequest, PullRequestState, ReviewDecision,
    SecretValidity, SecurityAlert, ServiceId, Severity, Ticket, TicketState, TicketStatus,
    Timestamp,
};
use store::cache as file;

use crate::{Capability, Reason, Snapshot, Unavailable};

pub use store::Error as CacheError;
pub use store::{Discard, Loaded};

/// Una caché leída: lo que se mostró la última vez y cuándo se guardó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cached {
    pub snapshot: Snapshot,
    pub saved_at: Timestamp,
}

/// La carpeta del estado del usuario (0006). Solo la arma: no lee nada.
pub fn user_dir() -> Option<PathBuf> {
    store::state_dir()
}

/// Lee la caché de la carpeta `dir`. Sin archivo, `Missing`, y no crea
/// nada. Una que no sirve se descarta con su motivo, sin error.
pub fn load(dir: &Path) -> Loaded<Cached> {
    match store::load_cache(&dir.join(store::CACHE_FILE)) {
        Loaded::Found(cache) => Loaded::Found(from_file(cache)),
        Loaded::Missing => Loaded::Missing,
        Loaded::Discarded(why) => Loaded::Discarded(why),
    }
}

/// Guarda `snapshot` como la caché de `dir`, con `now` como hora de
/// guardado. Es lo que llama el refresco tras traer datos (#39).
pub fn save(dir: &Path, snapshot: &Snapshot, now: Timestamp) -> Result<(), CacheError> {
    store::save_cache(&dir.join(store::CACHE_FILE), &to_file(snapshot, now))
}

// --- Del Snapshot al archivo ---

fn to_file(s: &Snapshot, saved_at: Timestamp) -> file::Cache {
    file::Cache {
        saved_at: saved_at.unix_seconds(),
        tickets: s.tickets.iter().map(ticket_to).collect(),
        groupings: s.groupings.iter().map(grouping_to).collect(),
        pull_requests: s.pull_requests.iter().map(pull_request_to).collect(),
        checks: s.checks.iter().map(check_to).collect(),
        alerts: s.alerts.iter().map(alert_to).collect(),
        unavailable: s.unavailable.iter().map(unavailable_to).collect(),
        me: s
            .me
            .accounts()
            .map(|(service, id)| file::Account {
                service: service.as_str().to_owned(),
                id: id.to_owned(),
            })
            .collect(),
    }
}

fn ref_to(r: &ItemRef) -> file::Ref {
    file::Ref {
        service: r.service.as_str().to_owned(),
        id: r.id.clone(),
    }
}

fn refs_to(refs: &[ItemRef]) -> Vec<file::Ref> {
    refs.iter().map(ref_to).collect()
}

fn person_to(p: &Person) -> file::Person {
    file::Person {
        id: p.id.clone(),
        name: p.name.clone(),
    }
}

fn ticket_to(t: &Ticket) -> file::Ticket {
    file::Ticket {
        id: ref_to(&t.id),
        project: ref_to(&t.project),
        key: t.key.clone(),
        title: t.title.clone(),
        url: t.url.clone(),
        state: file::TicketState {
            status: match t.state.status {
                TicketStatus::Pending => file::TicketStatus::Pending,
                TicketStatus::InProgress => file::TicketStatus::InProgress,
                TicketStatus::Done => file::TicketStatus::Done,
                TicketStatus::Discarded => file::TicketStatus::Discarded,
            },
            original: t.state.original.clone(),
        },
        assignees: t.assignees.iter().map(person_to).collect(),
        labels: t.labels.clone(),
        updated_at: t.updated_at.unix_seconds(),
        closed_at: t.closed_at.map(Timestamp::unix_seconds),
        parent: t.parent.as_ref().map(ref_to),
        groupings: refs_to(&t.groupings),
    }
}

fn grouping_to(g: &Grouping) -> file::Grouping {
    file::Grouping {
        id: ref_to(&g.id),
        project: g.project.as_ref().map(ref_to),
        kind: match g.kind {
            GroupingKind::Milestone => file::GroupingKind::Milestone,
            GroupingKind::Sprint => file::GroupingKind::Sprint,
            GroupingKind::Epic => file::GroupingKind::Epic,
            GroupingKind::Version => file::GroupingKind::Version,
            GroupingKind::Cycle => file::GroupingKind::Cycle,
            GroupingKind::Module => file::GroupingKind::Module,
        },
        name: g.name.clone(),
        status: match g.status {
            GroupingStatus::Upcoming => file::GroupingStatus::Upcoming,
            GroupingStatus::Active => file::GroupingStatus::Active,
            GroupingStatus::Closed => file::GroupingStatus::Closed,
        },
        start: g.start.map(Timestamp::unix_seconds),
        due: g.due.map(Timestamp::unix_seconds),
        closed_at: g.closed_at.map(Timestamp::unix_seconds),
        url: g.url.clone(),
    }
}

fn check_status_to(status: CheckStatus) -> file::CheckStatus {
    match status {
        CheckStatus::Success => file::CheckStatus::Success,
        CheckStatus::Failure => file::CheckStatus::Failure,
        CheckStatus::Pending => file::CheckStatus::Pending,
    }
}

fn pull_request_to(pr: &PullRequest) -> file::PullRequest {
    file::PullRequest {
        id: ref_to(&pr.id),
        project: ref_to(&pr.project),
        key: pr.key.clone(),
        title: pr.title.clone(),
        url: pr.url.clone(),
        state: match pr.state {
            PullRequestState::Open => file::PullRequestState::Open,
            PullRequestState::Closed => file::PullRequestState::Closed,
            PullRequestState::Merged => file::PullRequestState::Merged,
        },
        is_draft: pr.is_draft,
        mergeable: match pr.mergeable {
            Mergeable::Mergeable => file::Mergeable::Mergeable,
            Mergeable::Conflicting => file::Mergeable::Conflicting,
            Mergeable::Unknown => file::Mergeable::Unknown,
        },
        review: pr.review.map(|review| match review {
            ReviewDecision::Approved => file::ReviewDecision::Approved,
            ReviewDecision::ChangesRequested => file::ReviewDecision::ChangesRequested,
            ReviewDecision::ReviewRequired => file::ReviewDecision::ReviewRequired,
        }),
        requested_reviewers: pr.requested_reviewers.iter().map(person_to).collect(),
        author: pr.author.as_ref().map(|a| file::Author {
            person: person_to(&a.person),
            is_bot: a.is_bot,
        }),
        branch: pr.branch.clone(),
        checks: pr.checks.map(check_status_to),
        updated_at: pr.updated_at.unix_seconds(),
        groupings: refs_to(&pr.groupings),
        labels: pr.labels.clone(),
        tickets: refs_to(&pr.tickets),
    }
}

fn check_to(c: &Check) -> file::Check {
    file::Check {
        id: ref_to(&c.id),
        project: ref_to(&c.project),
        name: c.name.clone(),
        status: check_status_to(c.status),
        branch: c.branch.clone(),
        commit: c.commit.clone(),
        trigger: c.trigger.clone(),
        attempt: c.attempt,
        url: c.url.clone(),
        updated_at: c.updated_at.unix_seconds(),
        actor: c.actor.as_ref().map(person_to),
    }
}

fn alert_to(a: &SecurityAlert) -> file::Alert {
    file::Alert {
        id: ref_to(&a.id),
        project: ref_to(&a.project),
        kind: match a.kind {
            AlertKind::Dependency => file::AlertKind::Dependency,
            AlertKind::Code => file::AlertKind::Code,
            AlertKind::Secret { validity } => file::AlertKind::Secret {
                validity: match validity {
                    SecretValidity::Active => file::SecretValidity::Active,
                    SecretValidity::Inactive => file::SecretValidity::Inactive,
                    SecretValidity::Unknown => file::SecretValidity::Unknown,
                },
            },
        },
        state: file::AlertState {
            status: match a.state.status {
                AlertStatus::Open => file::AlertStatus::Open,
                AlertStatus::Closed => file::AlertStatus::Closed,
            },
            original: a.state.original.clone(),
        },
        severity: a.severity.map(|severity| match severity {
            Severity::Low => file::Severity::Low,
            Severity::Medium => file::Severity::Medium,
            Severity::High => file::Severity::High,
            Severity::Critical => file::Severity::Critical,
        }),
        title: a.title.clone(),
        url: a.url.clone(),
        created_at: a.created_at.unix_seconds(),
    }
}

fn unavailable_to(u: &Unavailable) -> file::Unavailable {
    file::Unavailable {
        capability: match u.capability {
            Capability::Tickets => file::Capability::Tickets,
            Capability::PullRequests => file::Capability::PullRequests,
            Capability::Groupings => file::Capability::Groupings,
            Capability::Checks => file::Capability::Checks,
            Capability::Security => file::Capability::Security,
        },
        project: ref_to(&u.project),
        reason: match u.reason {
            Reason::NoPermission => file::Reason::NoPermission,
            Reason::NotEnabled => file::Reason::NotEnabled,
        },
    }
}

// --- Del archivo al Snapshot: mueve los textos, sin copiarlos ---

fn from_file(c: file::Cache) -> Cached {
    let me = c.me.into_iter().fold(Me::default(), |me, account| {
        me.with(ServiceId::new(account.service), account.id)
    });
    Cached {
        snapshot: Snapshot {
            tickets: c.tickets.into_iter().map(ticket_from).collect(),
            groupings: c.groupings.into_iter().map(grouping_from).collect(),
            pull_requests: c.pull_requests.into_iter().map(pull_request_from).collect(),
            checks: c.checks.into_iter().map(check_from).collect(),
            alerts: c.alerts.into_iter().map(alert_from).collect(),
            unavailable: c.unavailable.into_iter().map(unavailable_from).collect(),
            me,
        },
        saved_at: Timestamp::from_unix_seconds(c.saved_at),
    }
}

fn ref_from(r: file::Ref) -> ItemRef {
    ItemRef::new(ServiceId::new(r.service), r.id)
}

fn refs_from(refs: Vec<file::Ref>) -> Vec<ItemRef> {
    refs.into_iter().map(ref_from).collect()
}

fn person_from(p: file::Person) -> Person {
    Person {
        id: p.id,
        name: p.name,
    }
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_unix_seconds(seconds)
}

fn ticket_from(t: file::Ticket) -> Ticket {
    Ticket {
        id: ref_from(t.id),
        project: ref_from(t.project),
        key: t.key,
        title: t.title,
        url: t.url,
        state: TicketState::new(
            match t.state.status {
                file::TicketStatus::Pending => TicketStatus::Pending,
                file::TicketStatus::InProgress => TicketStatus::InProgress,
                file::TicketStatus::Done => TicketStatus::Done,
                file::TicketStatus::Discarded => TicketStatus::Discarded,
            },
            t.state.original,
        ),
        assignees: t.assignees.into_iter().map(person_from).collect(),
        labels: t.labels,
        updated_at: at(t.updated_at),
        closed_at: t.closed_at.map(at),
        parent: t.parent.map(ref_from),
        groupings: refs_from(t.groupings),
    }
}

fn grouping_from(g: file::Grouping) -> Grouping {
    Grouping {
        id: ref_from(g.id),
        project: g.project.map(ref_from),
        kind: match g.kind {
            file::GroupingKind::Milestone => GroupingKind::Milestone,
            file::GroupingKind::Sprint => GroupingKind::Sprint,
            file::GroupingKind::Epic => GroupingKind::Epic,
            file::GroupingKind::Version => GroupingKind::Version,
            file::GroupingKind::Cycle => GroupingKind::Cycle,
            file::GroupingKind::Module => GroupingKind::Module,
        },
        name: g.name,
        status: match g.status {
            file::GroupingStatus::Upcoming => GroupingStatus::Upcoming,
            file::GroupingStatus::Active => GroupingStatus::Active,
            file::GroupingStatus::Closed => GroupingStatus::Closed,
        },
        start: g.start.map(at),
        due: g.due.map(at),
        closed_at: g.closed_at.map(at),
        url: g.url,
    }
}

fn check_status_from(status: file::CheckStatus) -> CheckStatus {
    match status {
        file::CheckStatus::Success => CheckStatus::Success,
        file::CheckStatus::Failure => CheckStatus::Failure,
        file::CheckStatus::Pending => CheckStatus::Pending,
    }
}

fn pull_request_from(pr: file::PullRequest) -> PullRequest {
    PullRequest {
        id: ref_from(pr.id),
        project: ref_from(pr.project),
        key: pr.key,
        title: pr.title,
        url: pr.url,
        state: match pr.state {
            file::PullRequestState::Open => PullRequestState::Open,
            file::PullRequestState::Closed => PullRequestState::Closed,
            file::PullRequestState::Merged => PullRequestState::Merged,
        },
        is_draft: pr.is_draft,
        mergeable: match pr.mergeable {
            file::Mergeable::Mergeable => Mergeable::Mergeable,
            file::Mergeable::Conflicting => Mergeable::Conflicting,
            file::Mergeable::Unknown => Mergeable::Unknown,
        },
        review: pr.review.map(|review| match review {
            file::ReviewDecision::Approved => ReviewDecision::Approved,
            file::ReviewDecision::ChangesRequested => ReviewDecision::ChangesRequested,
            file::ReviewDecision::ReviewRequired => ReviewDecision::ReviewRequired,
        }),
        requested_reviewers: pr
            .requested_reviewers
            .into_iter()
            .map(person_from)
            .collect(),
        author: pr.author.map(|a| Author {
            person: person_from(a.person),
            is_bot: a.is_bot,
        }),
        branch: pr.branch,
        checks: pr.checks.map(check_status_from),
        updated_at: at(pr.updated_at),
        groupings: refs_from(pr.groupings),
        labels: pr.labels,
        tickets: refs_from(pr.tickets),
    }
}

fn check_from(c: file::Check) -> Check {
    Check {
        id: ref_from(c.id),
        project: ref_from(c.project),
        name: c.name,
        status: check_status_from(c.status),
        branch: c.branch,
        commit: c.commit,
        trigger: c.trigger,
        attempt: c.attempt,
        url: c.url,
        updated_at: at(c.updated_at),
        actor: c.actor.map(person_from),
    }
}

fn alert_from(a: file::Alert) -> SecurityAlert {
    SecurityAlert {
        id: ref_from(a.id),
        project: ref_from(a.project),
        kind: match a.kind {
            file::AlertKind::Dependency => AlertKind::Dependency,
            file::AlertKind::Code => AlertKind::Code,
            file::AlertKind::Secret { validity } => AlertKind::Secret {
                validity: match validity {
                    file::SecretValidity::Active => SecretValidity::Active,
                    file::SecretValidity::Inactive => SecretValidity::Inactive,
                    file::SecretValidity::Unknown => SecretValidity::Unknown,
                },
            },
        },
        state: AlertState::new(
            match a.state.status {
                file::AlertStatus::Open => AlertStatus::Open,
                file::AlertStatus::Closed => AlertStatus::Closed,
            },
            a.state.original,
        ),
        severity: a.severity.map(|severity| match severity {
            file::Severity::Low => Severity::Low,
            file::Severity::Medium => Severity::Medium,
            file::Severity::High => Severity::High,
            file::Severity::Critical => Severity::Critical,
        }),
        title: a.title,
        url: a.url,
        created_at: at(a.created_at),
    }
}

fn unavailable_from(u: file::Unavailable) -> Unavailable {
    Unavailable {
        capability: match u.capability {
            file::Capability::Tickets => Capability::Tickets,
            file::Capability::PullRequests => Capability::PullRequests,
            file::Capability::Groupings => Capability::Groupings,
            file::Capability::Checks => Capability::Checks,
            file::Capability::Security => Capability::Security,
        },
        project: ref_from(u.project),
        reason: match u.reason {
            file::Reason::NoPermission => Reason::NoPermission,
            file::Reason::NotEnabled => Reason::NotEnabled,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada variante de cada enum vuelve igual del archivo: el demo no las
    /// trae todas.
    #[test]
    fn every_variant_round_trips() {
        let base = crate::demo::snapshot();
        let mut s = Snapshot::default();
        for status in [
            TicketStatus::Pending,
            TicketStatus::InProgress,
            TicketStatus::Done,
            TicketStatus::Discarded,
        ] {
            let mut t = base.tickets[0].clone();
            t.state.status = status;
            s.tickets.push(t);
        }
        for kind in [
            GroupingKind::Milestone,
            GroupingKind::Sprint,
            GroupingKind::Epic,
            GroupingKind::Version,
            GroupingKind::Cycle,
            GroupingKind::Module,
        ] {
            for status in [
                GroupingStatus::Upcoming,
                GroupingStatus::Active,
                GroupingStatus::Closed,
            ] {
                let mut g = base.groupings[0].clone();
                g.kind = kind;
                g.status = status;
                s.groupings.push(g);
            }
        }
        for state in [
            PullRequestState::Open,
            PullRequestState::Closed,
            PullRequestState::Merged,
        ] {
            for mergeable in [
                Mergeable::Mergeable,
                Mergeable::Conflicting,
                Mergeable::Unknown,
            ] {
                for review in [
                    None,
                    Some(ReviewDecision::Approved),
                    Some(ReviewDecision::ChangesRequested),
                    Some(ReviewDecision::ReviewRequired),
                ] {
                    for checks in [
                        None,
                        Some(CheckStatus::Success),
                        Some(CheckStatus::Failure),
                        Some(CheckStatus::Pending),
                    ] {
                        let mut pr = base.pull_requests[0].clone();
                        pr.state = state;
                        pr.mergeable = mergeable;
                        pr.review = review;
                        pr.checks = checks;
                        pr.author = None;
                        s.pull_requests.push(pr);
                    }
                }
            }
        }
        for status in [
            CheckStatus::Success,
            CheckStatus::Failure,
            CheckStatus::Pending,
        ] {
            let mut c = base.checks[0].clone();
            c.status = status;
            c.actor = None;
            s.checks.push(c);
        }
        for kind in [
            AlertKind::Dependency,
            AlertKind::Code,
            AlertKind::Secret {
                validity: SecretValidity::Active,
            },
            AlertKind::Secret {
                validity: SecretValidity::Inactive,
            },
            AlertKind::Secret {
                validity: SecretValidity::Unknown,
            },
        ] {
            for status in [AlertStatus::Open, AlertStatus::Closed] {
                for severity in [
                    None,
                    Some(Severity::Low),
                    Some(Severity::Medium),
                    Some(Severity::High),
                    Some(Severity::Critical),
                ] {
                    let mut a = base.alerts[0].clone();
                    a.kind = kind;
                    a.state.status = status;
                    a.severity = severity;
                    s.alerts.push(a);
                }
            }
        }
        for capability in [
            Capability::Tickets,
            Capability::PullRequests,
            Capability::Groupings,
            Capability::Checks,
            Capability::Security,
        ] {
            for reason in [Reason::NoPermission, Reason::NotEnabled] {
                s.unavailable.push(Unavailable {
                    capability,
                    project: base.unavailable[0].project.clone(),
                    reason,
                });
            }
        }
        s.me = base.me.clone();
        let at = Timestamp::from_unix_seconds(-1);

        let back = from_file(to_file(&s, at));

        assert_eq!(back.snapshot, s);
        assert_eq!(back.saved_at, at);
    }
}
