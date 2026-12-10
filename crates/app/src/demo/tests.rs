use std::collections::HashSet;

use domain::{
    AlertKind, AlertStatus, Author, Block, GroupingKind, GroupingStatus, ItemRef, Mergeable, Need,
    Person, Progress, PullRequestState, ReviewDecision, ServiceId, Severity, TicketStatus, View,
    alert_needs, blocks, pull_request_needs, ticket_needs,
};

use super::{context, now, snapshot, views};
use crate::{Capability, Reason, Snapshot, Unavailable};

// --- Chequeos que usan los tests ---

/// Vínculos que apuntan a algo que no está en el snapshot.
fn dangling_refs(s: &Snapshot) -> Vec<ItemRef> {
    let tickets: HashSet<&ItemRef> = s.tickets.iter().map(|t| &t.id).collect();
    let groupings: HashSet<&ItemRef> = s.groupings.iter().map(|g| &g.id).collect();
    let mut dangling = Vec::new();
    for t in &s.tickets {
        dangling.extend(t.groupings.iter().filter(|g| !groupings.contains(g)));
        dangling.extend(t.parent.iter().filter(|p| !tickets.contains(p)));
    }
    for pr in &s.pull_requests {
        dangling.extend(pr.groupings.iter().filter(|g| !groupings.contains(g)));
        dangling.extend(pr.tickets.iter().filter(|t| !tickets.contains(t)));
    }
    dangling.into_iter().cloned().collect()
}

/// Ids repetidos entre todas las piezas del snapshot.
fn duplicate_ids(s: &Snapshot) -> Vec<ItemRef> {
    let ids = s
        .tickets
        .iter()
        .map(|t| &t.id)
        .chain(s.groupings.iter().map(|g| &g.id))
        .chain(s.pull_requests.iter().map(|p| &p.id))
        .chain(s.checks.iter().map(|c| &c.id))
        .chain(s.alerts.iter().map(|a| &a.id));
    let mut seen = HashSet::new();
    ids.filter(|id| !seen.insert(*id)).cloned().collect()
}

/// URLs, personas e ids que no se ven inventados.
fn real_looking_names(s: &Snapshot) -> Vec<String> {
    let mut urls: Vec<&str> = Vec::new();
    urls.extend(s.tickets.iter().map(|t| t.url.as_str()));
    urls.extend(s.groupings.iter().filter_map(|g| g.url.as_deref()));
    urls.extend(s.pull_requests.iter().map(|p| p.url.as_str()));
    urls.extend(s.checks.iter().map(|c| c.url.as_str()));
    urls.extend(s.alerts.iter().map(|a| a.url.as_str()));

    let mut people: Vec<&Person> = Vec::new();
    for t in &s.tickets {
        people.extend(&t.assignees);
    }
    for pr in &s.pull_requests {
        people.extend(&pr.requested_reviewers);
        people.extend(pr.author.iter().map(|a| &a.person));
    }
    people.extend(s.checks.iter().filter_map(|c| c.actor.as_ref()));

    let ids = s
        .tickets
        .iter()
        .map(|t| &t.id)
        .chain(s.groupings.iter().map(|g| &g.id))
        .chain(s.pull_requests.iter().map(|p| &p.id))
        .chain(s.checks.iter().map(|c| &c.id))
        .chain(s.alerts.iter().map(|a| &a.id));

    let mut bad = Vec::new();
    for url in urls {
        let host = url
            .strip_prefix("https://")
            .and_then(|r| r.split('/').next());
        if !host.is_some_and(|h| h.ends_with(".example")) {
            bad.push(url.to_owned());
        }
    }
    for p in people {
        if !p.id.contains("demo") || !p.name.to_lowercase().contains("demo") {
            bad.push(p.id.clone());
        }
    }
    for id in ids {
        let ok = match id.service.as_str() {
            "github" => id.id.starts_with("demo/"),
            "jira" => !id.id.is_empty(),
            _ => false,
        };
        if !ok {
            bad.push(format!("{}:{}", id.service.as_str(), id.id));
        }
    }
    for t in s.tickets.iter().filter(|t| t.id.service.as_str() == "jira") {
        if !t.key.starts_with("DEMO-") {
            bad.push(t.key.clone());
        }
    }
    bad
}

/// Líneas del código que usan algo fuera de `domain` y `app`, o red, procesos
/// o archivos de `std`.
fn foreign_uses(source: &str) -> Vec<&str> {
    const ALLOWED: [&str; 3] = ["use domain::", "use crate::", "use super::"];
    const FORBIDDEN: [&str; 3] = ["std::net", "std::process", "std::fs"];
    source
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            let foreign_use =
                line.starts_with("use ") && !ALLOWED.iter().any(|a| line.starts_with(a));
            foreign_use || FORBIDDEN.iter().any(|f| line.contains(f))
        })
        .collect()
}

fn grouping_of(s: &Snapshot, name: &str) -> ItemRef {
    s.groupings
        .iter()
        .find(|g| g.name == name)
        .map(|g| g.id.clone())
        .expect("la agrupación existe en el demo")
}

// --- Coherencia ---

#[test]
fn demo_links_point_to_items_in_the_snapshot() {
    let s = snapshot();

    assert!(!s.tickets.is_empty() && !s.pull_requests.is_empty());
    assert_eq!(dangling_refs(&s), Vec::<ItemRef>::new());
}

#[test]
fn demo_ids_are_unique() {
    let s = snapshot();

    assert!(!s.checks.is_empty() && !s.alerts.is_empty());
    assert_eq!(duplicate_ids(&s), Vec::<ItemRef>::new());
}

#[test]
fn dangling_refs_finds_a_broken_link() {
    let mut s = snapshot();
    let missing = ItemRef::new(ServiceId::new("github"), "demo/bandeja/milestone/999");
    let ticket = s.tickets.first_mut().expect("el demo trae tickets");
    ticket.groupings.push(missing.clone());

    assert_eq!(dangling_refs(&s), vec![missing]);
}

#[test]
fn duplicate_ids_finds_a_repeated_id() {
    let mut s = snapshot();
    let first = s.tickets.first().cloned().expect("el demo trae tickets");
    s.tickets.push(first.clone());

    assert_eq!(duplicate_ids(&s), vec![first.id]);
}

// --- Cobertura: tickets ---

#[test]
fn demo_has_every_ticket_status() {
    let s = snapshot();
    let statuses: HashSet<TicketStatus> = s.tickets.iter().map(|t| t.state.status).collect();

    for status in [
        TicketStatus::Pending,
        TicketStatus::InProgress,
        TicketStatus::Done,
        TicketStatus::Discarded,
    ] {
        assert!(statuses.contains(&status), "falta {status:?}");
    }
}

#[test]
fn demo_tickets_come_from_two_services() {
    let s = snapshot();
    let services: HashSet<&str> = s.tickets.iter().map(|t| t.id.service.as_str()).collect();

    assert_eq!(services, HashSet::from(["github", "jira"]));
}

#[test]
fn demo_has_a_ticket_in_several_groupings_and_one_in_none() {
    let s = snapshot();

    assert!(s.tickets.iter().any(|t| t.groupings.len() >= 2));
    assert!(s.tickets.iter().any(|t| t.groupings.is_empty()));
}

#[test]
fn demo_has_a_subtask_with_its_parent() {
    let s = snapshot();

    assert!(s.tickets.iter().any(|t| t.parent.is_some()));
}

// --- Cobertura: agrupaciones ---

#[test]
fn demo_has_the_grouping_kinds_and_statuses() {
    let s = snapshot();
    let kinds: HashSet<GroupingKind> = s.groupings.iter().map(|g| g.kind).collect();
    let statuses: HashSet<GroupingStatus> = s.groupings.iter().map(|g| g.status).collect();

    for kind in [
        GroupingKind::Milestone,
        GroupingKind::Sprint,
        GroupingKind::Epic,
        GroupingKind::Version,
    ] {
        assert!(kinds.contains(&kind), "falta {kind:?}");
    }
    for status in [
        GroupingStatus::Upcoming,
        GroupingStatus::Active,
        GroupingStatus::Closed,
    ] {
        assert!(statuses.contains(&status), "falta {status:?}");
    }
}

#[test]
fn demo_has_an_empty_grouping_without_percent() {
    let s = snapshot();

    let empty: Vec<_> = s
        .groupings
        .iter()
        .filter(|g| Progress::of(&g.id, &s.tickets).total() == 0)
        .collect();

    assert!(!empty.is_empty());
    for g in empty {
        assert_eq!(Progress::of(&g.id, &s.tickets).percent(), None);
    }
}

// --- Cobertura: PRs ---

#[test]
fn demo_has_the_pull_request_cases() {
    let s = snapshot();
    let prs = &s.pull_requests;
    let open = |pr: &&domain::PullRequest| pr.state == PullRequestState::Open;

    assert!(prs.iter().filter(open).any(|p| p.is_draft), "borrador");
    assert!(
        prs.iter().any(|p| p.mergeable == Mergeable::Conflicting),
        "con conflicto"
    );
    assert!(
        prs.iter()
            .any(|p| p.review == Some(ReviewDecision::ReviewRequired)
                && !p.requested_reviewers.is_empty()),
        "revisión pedida"
    );
    assert!(
        prs.iter()
            .any(|p| p.review == Some(ReviewDecision::ChangesRequested)),
        "cambios pedidos"
    );
    assert!(
        prs.iter()
            .any(|p| p.author.as_ref().is_some_and(|a| a.is_bot)),
        "de bot"
    );
    assert!(
        prs.iter().any(|p| p.state == PullRequestState::Merged),
        "mergeado"
    );
}

#[test]
fn demo_has_an_open_pr_linked_to_an_open_ticket() {
    let s = snapshot();

    let linked = s
        .pull_requests
        .iter()
        .filter(|p| p.state == PullRequestState::Open)
        .flat_map(|p| &p.tickets)
        .any(|id| {
            s.tickets
                .iter()
                .any(|t| &t.id == id && !t.state.status.is_closed())
        });

    assert!(linked);
}

// --- Cobertura: checks y alertas ---

#[test]
fn demo_has_failed_and_running_checks() {
    let s = snapshot();
    let statuses: HashSet<_> = s.checks.iter().map(|c| c.status).collect();

    assert!(statuses.contains(&domain::CheckStatus::Failure));
    assert!(statuses.contains(&domain::CheckStatus::Pending));
}

#[test]
fn demo_has_every_alert_kind_and_several_severities() {
    let s = snapshot();

    assert!(s.alerts.iter().any(|a| a.kind == AlertKind::Dependency));
    assert!(s.alerts.iter().any(|a| a.kind == AlertKind::Code));
    assert!(
        s.alerts
            .iter()
            .any(|a| matches!(a.kind, AlertKind::Secret { .. }) && a.severity.is_none())
    );
    let severities: HashSet<Severity> = s.alerts.iter().filter_map(|a| a.severity).collect();
    assert!(severities.len() >= 3, "severidades: {severities:?}");
}

// --- Barra y % ---

#[test]
fn some_demo_grouping_has_all_three_blocks() {
    let s = snapshot();

    let complete = s.groupings.iter().any(|g| {
        let bar: HashSet<Block> = blocks(&g.id, &s.tickets, &s.pull_requests)
            .into_iter()
            .collect();
        bar.len() == 3
    });

    assert!(complete);
}

#[test]
fn the_prototype_milestone_is_three_of_seven() {
    let s = snapshot();
    let g = grouping_of(&s, "Bandeja jugable");

    let progress = Progress::of(&g, &s.tickets);

    assert_eq!((progress.closed(), progress.total()), (3, 7));
    assert_eq!(progress.percent(), Some(43));
}

#[test]
fn a_closed_demo_milestone_is_complete() {
    let s = snapshot();

    let complete = s
        .groupings
        .iter()
        .filter(|g| g.status == GroupingStatus::Closed)
        .any(|g| Progress::of(&g.id, &s.tickets).percent() == Some(100));

    assert!(complete);
}

// --- Determinismo y reloj ---

#[test]
fn demo_snapshot_is_deterministic() {
    assert_eq!(snapshot(), snapshot());
}

#[test]
fn demo_is_not_updated_after_now() {
    let s = snapshot();
    let times = s
        .tickets
        .iter()
        .map(|t| t.updated_at)
        .chain(s.pull_requests.iter().map(|p| p.updated_at))
        .chain(s.checks.iter().map(|c| c.updated_at))
        .chain(s.alerts.iter().map(|a| a.created_at));

    let future: Vec<_> = times.filter(|t| *t > now()).collect();

    assert!(!s.tickets.is_empty());
    assert_eq!(future, Vec::new());
}

// --- Nombres inventados ---

#[test]
fn demo_uses_only_invented_names() {
    let s = snapshot();

    assert!(!s.tickets.is_empty());
    assert_eq!(real_looking_names(&s), Vec::<String>::new());
}

#[test]
fn invented_name_check_rejects_a_real_host() {
    let mut s = snapshot();
    let ticket = s.tickets.first_mut().expect("el demo trae tickets");
    ticket.url = "https://github.com/demo/bandeja/issues/1".to_owned();

    assert_eq!(
        real_looking_names(&s),
        vec!["https://github.com/demo/bandeja/issues/1".to_owned()]
    );
}

/// Las URLs del demo que no se abren con los hosts de `context()`.
fn unopenable_urls(s: &Snapshot) -> Vec<String> {
    let hosts = context().web_hosts;
    let mut pieces: Vec<(&ItemRef, &str)> = Vec::new();
    pieces.extend(s.tickets.iter().map(|t| (&t.id, t.url.as_str())));
    pieces.extend(
        s.groupings
            .iter()
            .filter_map(|g| Some((&g.id, g.url.as_deref()?))),
    );
    pieces.extend(s.pull_requests.iter().map(|p| (&p.id, p.url.as_str())));
    pieces.extend(s.checks.iter().map(|c| (&c.id, c.url.as_str())));
    pieces.extend(s.alerts.iter().map(|a| (&a.id, a.url.as_str())));
    pieces
        .into_iter()
        .filter(|(id, url)| hosts.url(&id.service, url).is_none())
        .map(|(_, url)| url.to_owned())
        .collect()
}

#[test]
fn every_demo_url_opens_with_the_demo_hosts_of_its_service() {
    assert_eq!(unopenable_urls(&snapshot()), Vec::<String>::new());
}

#[test]
fn a_demo_url_on_the_host_of_another_service_does_not_open() {
    let mut s = snapshot();
    let ticket = s.tickets.first_mut().expect("el demo trae tickets");
    // El primero es de GitHub: el host de Jira no le sirve.
    ticket.url = "https://jira.example/browse/DEMO-1".to_owned();

    assert_eq!(
        unopenable_urls(&s),
        vec!["https://jira.example/browse/DEMO-1".to_owned()]
    );
}

// --- Sin red ---

#[test]
fn demo_source_uses_only_domain_and_app() {
    let source = include_str!("../demo.rs");

    assert!(source.contains("use domain::"));
    assert_eq!(foreign_uses(source), Vec::<&str>::new());
}

#[test]
fn foreign_uses_rejects_network_and_other_crates() {
    let source = "use domain::Ticket;\nuse std::net::TcpStream;\nuse transport::Sender;\n";

    assert_eq!(
        foreign_uses(source),
        vec!["use std::net::TcpStream;", "use transport::Sender;"]
    );
}

// --- Vistas ---

/// Los proyectos de todas las piezas. Una agrupación sin proyecto no suma.
fn projects_of(s: &Snapshot) -> Vec<&ItemRef> {
    s.tickets
        .iter()
        .map(|t| &t.project)
        .chain(s.groupings.iter().filter_map(|g| g.project.as_ref()))
        .chain(s.pull_requests.iter().map(|p| &p.project))
        .chain(s.checks.iter().map(|c| &c.project))
        .chain(s.alerts.iter().map(|a| &a.project))
        .collect()
}

/// Proyectos de las vistas que no tienen ninguna pieza en el snapshot.
fn missing_projects(s: &Snapshot, views: &[View]) -> Vec<ItemRef> {
    let projects = projects_of(s);
    views
        .iter()
        .flat_map(|v| &v.projects)
        .filter(|p| !projects.contains(p))
        .cloned()
        .collect()
}

/// Si `project` calza con el id de la pieza. En GitHub el id empieza con
/// `repo#` o `repo/`. En Jira, la clave de un ticket empieza con `CLAVE-`, un
/// sprint va sin proyecto y las demás agrupaciones van con uno de Jira.
fn fits(id: &ItemRef, key: Option<&str>, project: Option<&ItemRef>) -> bool {
    let sprint = id.service.as_str() == "jira" && id.id.starts_with("sprint:");
    let Some(project) = project else {
        return sprint;
    };
    if sprint || project.service != id.service {
        return false;
    }
    match (id.service.as_str(), key) {
        ("github", _) => {
            id.id.starts_with(&format!("{}#", project.id))
                || id.id.starts_with(&format!("{}/", project.id))
        }
        ("jira", Some(key)) => key.starts_with(&format!("{}-", project.id)),
        ("jira", None) => true,
        _ => false,
    }
}

/// Piezas cuyo proyecto no calza con su id (`fits`).
fn misplaced(s: &Snapshot) -> Vec<ItemRef> {
    let tickets = s
        .tickets
        .iter()
        .filter(|t| !fits(&t.id, Some(&t.key), Some(&t.project)))
        .map(|t| &t.id);
    let groupings = s
        .groupings
        .iter()
        .filter(|g| !fits(&g.id, None, g.project.as_ref()))
        .map(|g| &g.id);
    let prs = s
        .pull_requests
        .iter()
        .filter(|p| !fits(&p.id, None, Some(&p.project)))
        .map(|p| &p.id);
    let checks = s
        .checks
        .iter()
        .filter(|c| !fits(&c.id, None, Some(&c.project)))
        .map(|c| &c.id);
    let alerts = s
        .alerts
        .iter()
        .filter(|a| !fits(&a.id, None, Some(&a.project)))
        .map(|a| &a.id);
    tickets
        .chain(groupings)
        .chain(prs)
        .chain(checks)
        .chain(alerts)
        .cloned()
        .collect()
}

#[test]
fn demo_pieces_belong_to_the_project_of_their_id() {
    let s = snapshot();

    assert_eq!(misplaced(&s), Vec::<ItemRef>::new());
    // Los sprints cuelgan de un board: van sin proyecto.
    let without: Vec<&str> = s
        .groupings
        .iter()
        .filter(|g| g.project.is_none())
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(without, vec!["Sprint 7", "Sprint 8"]);
}

#[test]
fn misplaced_finds_a_piece_in_another_project_and_a_sprint_with_one() {
    let mut s = snapshot();
    let motor = ItemRef::new(ServiceId::new("github"), "demo/motor");
    let issue = ItemRef::new(ServiceId::new("github"), "demo/bandeja#15");
    let sprint = ItemRef::new(ServiceId::new("jira"), "sprint:7");
    for t in &mut s.tickets {
        if t.id == issue {
            t.project = motor.clone();
        }
    }
    for g in &mut s.groupings {
        if g.id == sprint {
            g.project = Some(ItemRef::new(ServiceId::new("jira"), "DEMO"));
        }
    }

    assert_eq!(misplaced(&s), vec![issue, sprint]);
}

#[test]
fn demo_views_point_to_projects_in_the_snapshot() {
    let views = views();

    assert_eq!(
        views.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
        vec!["Producto", "Motor", "Ideas"]
    );
    assert_eq!(missing_projects(&snapshot(), &views), Vec::new());
}

#[test]
fn demo_views_have_an_empty_view_and_a_shared_project() {
    let views = views();
    let bandeja = ItemRef::new(ServiceId::new("github"), "demo/bandeja");
    let jira = ItemRef::new(ServiceId::new("jira"), "DEMO");

    assert!(views.iter().any(|v| v.projects.is_empty()));
    assert_eq!(
        views
            .iter()
            .filter(|v| v.projects.contains(&bandeja))
            .count(),
        2
    );
    assert!(views.iter().any(|v| v.projects.contains(&jira)));
}

#[test]
fn missing_projects_rejects_unknown_repo_key_and_service() {
    let view = |service: &str, id: &str| View {
        name: "x".to_owned(),
        projects: vec![ItemRef::new(ServiceId::new(service), id)],
    };
    // "demo/band" es prefijo de "demo/bandeja", pero no es el repo.
    let unknown = [
        view("github", "demo/band"),
        view("github", "demo/otro"),
        view("jira", "DEM"),
        view("jira", "demo/bandeja"),
        view("plane", "demo/bandeja"),
    ];

    assert_eq!(missing_projects(&snapshot(), &unknown).len(), unknown.len());
}

// --- Capacidad no disponible ---

/// Piezas de `project` en la capacidad `capability`.
fn pieces_of(s: &Snapshot, capability: Capability, project: &ItemRef) -> usize {
    match capability {
        Capability::Tickets => s.tickets.iter().filter(|t| &t.project == project).count(),
        Capability::PullRequests => s
            .pull_requests
            .iter()
            .filter(|p| &p.project == project)
            .count(),
        Capability::Groupings => s
            .groupings
            .iter()
            .filter(|g| g.project.as_ref() == Some(project))
            .count(),
        Capability::Checks => s.checks.iter().filter(|c| &c.project == project).count(),
        Capability::Security => s.alerts.iter().filter(|a| &a.project == project).count(),
    }
}

#[test]
fn demo_marks_security_of_motor_without_permission() {
    let motor = ItemRef::new(ServiceId::new("github"), "demo/motor");

    assert_eq!(
        snapshot().unavailable,
        vec![Unavailable {
            capability: Capability::Security,
            project: motor,
            reason: Reason::NoPermission,
        }]
    );
}

#[test]
fn unavailable_capabilities_have_no_pieces_and_their_project_is_in_a_view() {
    let s = snapshot();
    let projects: Vec<ItemRef> = views().into_iter().flat_map(|v| v.projects).collect();

    assert!(!s.unavailable.is_empty());
    for u in &s.unavailable {
        assert_eq!(pieces_of(&s, u.capability, &u.project), 0, "{u:?}");
        assert!(projects.contains(&u.project), "{u:?}");
    }
}

#[test]
fn pieces_of_counts_only_the_project() {
    let s = snapshot();
    let bandeja = ItemRef::new(ServiceId::new("github"), "demo/bandeja");
    let band = ItemRef::new(ServiceId::new("github"), "demo/band");

    assert!(pieces_of(&s, Capability::Security, &bandeja) > 0);
    assert_eq!(pieces_of(&s, Capability::Security, &band), 0);
}

// --- Te necesita y bots ---

/// Los motivos de cada pieza abierta del demo, por título. Las que no tienen
/// motivo van con la lista vacía.
fn needs_by_title(s: &Snapshot) -> Vec<(String, Vec<Need>)> {
    let since = context().since();
    let mut out = Vec::new();
    for t in s.tickets.iter().filter(|t| !t.state.status.is_closed()) {
        out.push((
            t.title.clone(),
            ticket_needs(t, &s.me).into_iter().collect(),
        ));
    }
    for p in s
        .pull_requests
        .iter()
        .filter(|p| p.state == PullRequestState::Open)
    {
        out.push((p.title.clone(), pull_request_needs(p, &s.me)));
    }
    for a in s
        .alerts
        .iter()
        .filter(|a| a.state.status == AlertStatus::Open)
    {
        out.push((a.title.clone(), alert_needs(a, since).into_iter().collect()));
    }
    out
}

#[test]
fn demo_me_is_ana_in_both_services() {
    let s = snapshot();
    let person = |id: &str| Person {
        id: id.to_owned(),
        name: id.to_owned(),
    };

    assert!(s.me.is(&ServiceId::new("github"), &person("ana-demo")));
    assert!(s.me.is(&ServiceId::new("jira"), &person("demo-ana")));
    assert!(!s.me.is(&ServiceId::new("github"), &person("beto-demo")));
}

#[test]
fn demo_has_a_piece_for_each_need() {
    let found: HashSet<Need> = needs_by_title(&snapshot())
        .into_iter()
        .flat_map(|(_, needs)| needs)
        .collect();

    for need in [
        Need::ReviewRequested,
        Need::ChecksFailed,
        Need::ChangesRequested,
        Need::TicketInProgress,
        Need::NewAlert,
    ] {
        assert!(found.contains(&need), "{need:?}");
    }
}

#[test]
fn demo_has_open_pieces_that_do_not_need_me() {
    let without: Vec<String> = needs_by_title(&snapshot())
        .into_iter()
        .filter(|(_, needs)| needs.is_empty())
        .map(|(title, _)| title)
        .collect();

    // Mío, borrador con CI ok; mío y pendiente; una alerta abierta vieja.
    for title in [
        "Modo oscuro",
        "Caché en disco",
        "util-demo · GHSA-d3m0-0003-0003",
    ] {
        assert!(without.iter().any(|t| t == title), "{title}");
    }
}

#[test]
fn demo_has_a_bot_by_type_and_one_only_by_the_list() {
    let s = snapshot();
    let bots = context().bots;
    let authors: Vec<&Author> = s
        .pull_requests
        .iter()
        .filter_map(|p| p.author.as_ref())
        .collect();

    assert!(authors.iter().any(|a| a.is_bot));
    assert!(authors.iter().any(|a| !a.is_bot && bots.is_bot(a)));
    assert!(authors.iter().any(|a| !bots.is_bot(a)));
}

#[test]
fn a_bot_pull_request_needs_me() {
    let s = snapshot();
    let bots = context().bots;

    assert!(s.pull_requests.iter().any(|p| {
        p.author.as_ref().is_some_and(|a| bots.is_bot(a))
            && !pull_request_needs(p, &s.me).is_empty()
    }));
}
