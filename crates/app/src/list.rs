//! La lista de una pestaña del centro: qué filas entran, en qué orden, con
//! qué chips, y los avisos de capacidad no disponible (0012).
//!
//! Todo lo que viene de un servicio llega como texto: la UI lo dibuja tal
//! cual, sin HTML (AGENTS.md, "Token").

use domain::{
    AlertKind, AlertStatus, Block, Check, CheckStatus, Grouping, GroupingKind, GroupingStatus,
    ItemRef, Mergeable, Progress, PullRequest, PullRequestState, ReviewDecision, SecretValidity,
    SecurityAlert, ServiceId, Severity, Ticket, TicketStatus, Timestamp, blocks,
};

use crate::tabs::Tab;
use crate::{Reason, Snapshot, dates};

/// El color de un chip. El texto dice lo mismo: el color nunca va solo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Warn,
    Good,
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    pub text: String,
    pub tone: Tone,
}

/// El avance de una agrupación con tickets: el % y un bloque por ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    pub percent: u8,
    pub blocks: Vec<Block>,
}

/// Una fila, lista para dibujar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// La pieza de la fila: la que se elige para el detalle.
    pub id: ItemRef,
    pub title: String,
    pub subtitle: String,
    pub chips: Vec<Chip>,
    /// Solo en Agrupaciones, y solo si la agrupación tiene tickets.
    pub bar: Option<Bar>,
    /// Si es la elegida de la pestaña.
    pub selected: bool,
}

/// Lo que muestra una pestaña.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub rows: Vec<Row>,
    /// Un aviso por proyecto donde la capacidad no está disponible.
    pub notices: Vec<String>,
    /// El texto de lista vacía. Solo sin filas y sin avisos.
    pub empty: Option<&'static str>,
}

impl List {
    /// La lista de `tab`. `now` fija el año de las fechas.
    pub fn of(tab: Tab, snapshot: &Snapshot, now: Timestamp) -> Self {
        let rows = match tab {
            Tab::Tickets => ticket_rows(snapshot),
            Tab::PullRequests => pull_request_rows(snapshot),
            Tab::Groupings => grouping_rows(snapshot, now),
            Tab::Checks => check_rows(snapshot, now),
            Tab::Security => alert_rows(snapshot, now),
        };
        let notices: Vec<String> = snapshot
            .unavailable
            .iter()
            .filter(|u| u.capability == tab.capability())
            .map(|u| {
                let why = match u.reason {
                    Reason::NoPermission => "sin permiso",
                    Reason::NotEnabled => "no está activado",
                };
                format!("No disponible en {}: {why}.", u.project.id)
            })
            .collect();
        let empty = (rows.is_empty() && notices.is_empty()).then_some(match tab {
            Tab::Tickets => "No hay tickets abiertos.",
            Tab::PullRequests => "No hay PRs abiertos.",
            Tab::Groupings => "No hay agrupaciones abiertas.",
            Tab::Checks => "No hay ejecuciones de CI.",
            Tab::Security => "No hay alertas abiertas.",
        });
        Self {
            rows,
            notices,
            empty,
        }
    }
}

impl List {
    /// Marca la fila de `chosen`. Si no está, ninguna queda marcada.
    pub fn with_chosen(mut self, chosen: Option<&ItemRef>) -> Self {
        for row in &mut self.rows {
            row.selected = chosen == Some(&row.id);
        }
        self
    }
}

/// Cuántas filas tiene `tab`, sin armar los textos.
pub fn count(tab: Tab, snapshot: &Snapshot) -> usize {
    match tab {
        Tab::Tickets => open_tickets(snapshot).count(),
        Tab::PullRequests => open_pull_requests(snapshot).count(),
        Tab::Groupings => open_groupings(snapshot).count(),
        Tab::Checks => snapshot.checks.len(),
        Tab::Security => open_alerts(snapshot).count(),
    }
}

// --- Qué entra: lo mismo para las filas, el número y el detalle ---

pub(crate) fn open_tickets(s: &Snapshot) -> impl Iterator<Item = &Ticket> {
    s.tickets.iter().filter(|t| !t.state.status.is_closed())
}

pub(crate) fn open_pull_requests(s: &Snapshot) -> impl Iterator<Item = &PullRequest> {
    s.pull_requests
        .iter()
        .filter(|p| p.state == PullRequestState::Open)
}

pub(crate) fn open_groupings(s: &Snapshot) -> impl Iterator<Item = &Grouping> {
    s.groupings
        .iter()
        .filter(|g| g.status != GroupingStatus::Closed)
}

pub(crate) fn open_alerts(s: &Snapshot) -> impl Iterator<Item = &SecurityAlert> {
    s.alerts
        .iter()
        .filter(|a| a.state.status == AlertStatus::Open)
}

// --- Filas de cada pestaña ---

pub(crate) fn chip(text: impl Into<String>, tone: Tone) -> Chip {
    Chip {
        text: text.into(),
        tone,
    }
}

/// Un chip de acento por cada agrupación que está en el snapshot. Un vínculo
/// a algo que no está no se muestra (0012).
fn grouping_chips(s: &Snapshot, ids: &[ItemRef]) -> Vec<Chip> {
    ids.iter()
        .filter_map(|id| s.groupings.iter().find(|g| &g.id == id))
        .map(|g| chip(g.name.clone(), Tone::Accent))
        .collect()
}

/// En curso primero; después el más reciente; a igual fecha, por clave.
fn ticket_rows(s: &Snapshot) -> Vec<Row> {
    let mut tickets: Vec<&Ticket> = open_tickets(s).collect();
    tickets.sort_by(|a, b| {
        let in_progress = |t: &Ticket| t.state.status == TicketStatus::InProgress;
        in_progress(b)
            .cmp(&in_progress(a))
            .then(b.updated_at.cmp(&a.updated_at))
            .then(a.key.cmp(&b.key))
    });
    tickets
        .into_iter()
        .map(|t| {
            let mut subtitle = vec![t.key.clone()];
            subtitle.push(if t.assignees.is_empty() {
                "sin asignar".to_owned()
            } else {
                names(t.assignees.iter().map(|p| p.name.as_str()))
            });
            if let Some(parent) = t
                .parent
                .as_ref()
                .and_then(|id| s.tickets.iter().find(|p| &p.id == id))
            {
                subtitle.push(format!("padre {}", parent.key));
            }
            match s
                .tickets
                .iter()
                .filter(|c| c.parent.as_ref() == Some(&t.id))
                .count()
            {
                0 => {}
                1 => subtitle.push("1 hijo".to_owned()),
                n => subtitle.push(format!("{n} hijos")),
            }

            let mut chips = vec![chip(service_name(&t.id.service), Tone::Neutral)];
            chips.push(chip(ticket_status(t.state.status), Tone::Neutral));
            chips.extend(t.labels.iter().map(|l| chip(l.clone(), Tone::Neutral)));
            chips.extend(grouping_chips(s, &t.groupings));
            Row {
                id: t.id.clone(),
                title: t.title.clone(),
                subtitle: subtitle.join(SEPARATOR),
                chips,
                bar: None,
                selected: false,
            }
        })
        .collect()
}

/// El más reciente primero; a igual fecha, por clave.
fn pull_request_rows(s: &Snapshot) -> Vec<Row> {
    let mut prs: Vec<&PullRequest> = open_pull_requests(s).collect();
    prs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.key.cmp(&b.key)));
    prs.into_iter()
        .map(|p| {
            let author = p
                .author
                .as_ref()
                .map_or("sin autor", |a| a.person.name.as_str());
            let mut chips = vec![chip(service_name(&p.id.service), Tone::Neutral)];
            chips.extend(pull_request_state_chips(p));
            chips.extend(p.labels.iter().map(|l| chip(l.clone(), Tone::Neutral)));
            chips.extend(grouping_chips(s, &p.groupings));
            Row {
                id: p.id.clone(),
                title: p.title.clone(),
                subtitle: [p.key.as_str(), author, p.branch.as_str()].join(SEPARATOR),
                chips,
                bar: None,
                selected: false,
            }
        })
        .collect()
}

/// La que vence antes primero; sin fecha al final; después por nombre.
fn grouping_rows(s: &Snapshot, now: Timestamp) -> Vec<Row> {
    let mut groupings: Vec<&Grouping> = open_groupings(s).collect();
    groupings.sort_by(|a, b| {
        a.due
            .is_none()
            .cmp(&b.due.is_none())
            .then(a.due.cmp(&b.due))
            .then(a.name.cmp(&b.name))
    });
    groupings
        .into_iter()
        .map(|g| {
            let progress = Progress::of(&g.id, &s.tickets);
            let kind = kind_name(g.kind);
            let due = g.due.map_or("sin fecha".to_owned(), |due| {
                format!("vence {}", dates::short(due, now))
            });
            let tally = match progress.total() {
                0 => "sin tickets".to_owned(),
                total => format!("{} de {total}", progress.closed()),
            };
            let mut chips = vec![chip(service_name(&g.id.service), Tone::Neutral)];
            if g.status == GroupingStatus::Upcoming {
                chips.push(chip("Próxima", Tone::Neutral));
            }
            Row {
                id: g.id.clone(),
                title: g.name.clone(),
                subtitle: [kind, due.as_str(), tally.as_str()].join(SEPARATOR),
                chips,
                bar: progress.percent().map(|percent| Bar {
                    percent,
                    blocks: blocks(&g.id, &s.tickets, &s.pull_requests),
                }),
                selected: false,
            }
        })
        .collect()
}

/// Fallidas, en curso y ok; después la más reciente; después por título.
fn check_rows(s: &Snapshot, now: Timestamp) -> Vec<Row> {
    let rank = |c: &Check| match c.status {
        CheckStatus::Failure => 0,
        CheckStatus::Pending => 1,
        CheckStatus::Success => 2,
    };
    let mut rows: Vec<(&Check, String)> = s
        .checks
        .iter()
        .map(|c| (c, format!("{}{SEPARATOR}{}", c.name, c.branch)))
        .collect();
    rows.sort_by(|(a, ta), (b, tb)| {
        rank(a)
            .cmp(&rank(b))
            .then(b.updated_at.cmp(&a.updated_at))
            .then(ta.cmp(tb))
    });
    rows.into_iter()
        .map(|(c, title)| {
            let actor = c.actor.as_ref().map_or("sin autor", |a| a.name.as_str());
            let mut subtitle = vec![
                c.trigger.clone(),
                actor.to_owned(),
                dates::short(c.updated_at, now),
            ];
            if c.attempt > 1 {
                subtitle.push(format!("intento {}", c.attempt));
            }
            let status = check_chip(c.status);
            Row {
                id: c.id.clone(),
                title,
                subtitle: subtitle.join(SEPARATOR),
                chips: vec![chip(service_name(&c.id.service), Tone::Neutral), status],
                bar: None,
                selected: false,
            }
        })
        .collect()
}

/// La más grave primero, con un secreto activo como crítica; después la más
/// nueva; después por título.
fn alert_rows(s: &Snapshot, now: Timestamp) -> Vec<Row> {
    let rank = |a: &SecurityAlert| match a.kind {
        AlertKind::Secret {
            validity: SecretValidity::Active,
        } => Some(Severity::Critical),
        _ => a.severity,
    };
    let mut alerts: Vec<&SecurityAlert> = open_alerts(s).collect();
    alerts.sort_by(|a, b| {
        rank(b)
            .cmp(&rank(a))
            .then(b.created_at.cmp(&a.created_at))
            .then(a.title.cmp(&b.title))
    });
    alerts
        .into_iter()
        .map(|a| {
            let kind = alert_kind_name(a.kind);
            let mut chips = vec![chip(service_name(&a.id.service), Tone::Neutral)];
            chips.extend(alert_chips(a));
            Row {
                id: a.id.clone(),
                title: a.title.clone(),
                subtitle: format!(
                    "{kind}{SEPARATOR}creada {}",
                    dates::short(a.created_at, now)
                ),
                chips,
                bar: None,
                selected: false,
            }
        })
        .collect()
}

// --- Textos que comparten la lista y el detalle ---

/// El estado neutral de un ticket.
pub(crate) fn ticket_status(status: TicketStatus) -> &'static str {
    match status {
        TicketStatus::Pending => "Pendiente",
        TicketStatus::InProgress => "En curso",
        TicketStatus::Done => "Hecho",
        TicketStatus::Discarded => "Descartado",
    }
}

/// Los chips de estado de un PR: borrador, bot, revisión, conflicto y CI.
pub(crate) fn pull_request_state_chips(p: &PullRequest) -> Vec<Chip> {
    let mut chips = Vec::new();
    if p.is_draft {
        chips.push(chip("Borrador", Tone::Neutral));
    }
    if p.author.as_ref().is_some_and(|a| a.is_bot) {
        chips.push(chip("Bot", Tone::Neutral));
    }
    match p.review {
        Some(ReviewDecision::ReviewRequired) => {
            chips.push(chip("Revisión pedida", Tone::Neutral));
        }
        Some(ReviewDecision::ChangesRequested) => {
            chips.push(chip("Cambios pedidos", Tone::Warn));
        }
        Some(ReviewDecision::Approved) => chips.push(chip("Aprobado", Tone::Good)),
        None => {}
    }
    if p.mergeable == Mergeable::Conflicting {
        chips.push(chip("Conflicto", Tone::Warn));
    }
    match p.checks {
        Some(CheckStatus::Success) => chips.push(chip("CI ok", Tone::Good)),
        Some(CheckStatus::Failure) => chips.push(chip("CI falló", Tone::Bad)),
        Some(CheckStatus::Pending) => chips.push(chip("CI en curso", Tone::Neutral)),
        None => {}
    }
    chips
}

/// El tipo de una agrupación, en español.
pub(crate) fn kind_name(kind: GroupingKind) -> &'static str {
    match kind {
        GroupingKind::Milestone => "Milestone",
        GroupingKind::Sprint => "Sprint",
        GroupingKind::Epic => "Epic",
        GroupingKind::Version => "Versión",
        GroupingKind::Cycle => "Cycle",
        GroupingKind::Module => "Module",
    }
}

/// El chip del estado de una corrida de CI.
pub(crate) fn check_chip(status: CheckStatus) -> Chip {
    match status {
        CheckStatus::Failure => chip("Falló", Tone::Bad),
        CheckStatus::Pending => chip("En curso", Tone::Neutral),
        CheckStatus::Success => chip("Ok", Tone::Good),
    }
}

/// El tipo de una alerta, en español.
pub(crate) fn alert_kind_name(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Dependency => "Dependencia",
        AlertKind::Code => "Código",
        AlertKind::Secret { .. } => "Secreto",
    }
}

/// Los chips de una alerta: severidad y, en un secreto, validez.
pub(crate) fn alert_chips(a: &SecurityAlert) -> Vec<Chip> {
    let mut chips = Vec::new();
    match a.severity {
        Some(Severity::Critical) => chips.push(chip("Crítica", Tone::Bad)),
        Some(Severity::High) => chips.push(chip("Alta", Tone::Warn)),
        Some(Severity::Medium) => chips.push(chip("Media", Tone::Neutral)),
        Some(Severity::Low) => chips.push(chip("Baja", Tone::Neutral)),
        None => {}
    }
    if let AlertKind::Secret { validity } = a.kind {
        chips.push(match validity {
            SecretValidity::Active => chip("Activo", Tone::Bad),
            SecretValidity::Inactive => chip("Inactivo", Tone::Neutral),
            SecretValidity::Unknown => chip("Validez desconocida", Tone::Neutral),
        });
    }
    chips
}

/// Separa las partes de un subtítulo.
pub(crate) const SEPARATOR: &str = " · ";

pub(crate) fn names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

/// El nombre de un servicio para un chip. Uno que no se conoce va tal cual.
pub(crate) fn service_name(service: &ServiceId) -> String {
    match service.as_str() {
        "github" => "GitHub".to_owned(),
        "jira" => "Jira".to_owned(),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use domain::{
        AlertKind, AlertState, AlertStatus, CheckStatus, GroupingKind, GroupingStatus, ItemRef,
        SecretValidity, Severity,
    };

    use super::*;
    use crate::demo;
    use crate::{Capability, Reason, Unavailable};

    fn list(tab: Tab) -> List {
        List::of(tab, &demo::snapshot(), demo::now())
    }

    fn titles(list: &List) -> Vec<&str> {
        list.rows.iter().map(|r| r.title.as_str()).collect()
    }

    fn row<'a>(list: &'a List, title: &str) -> &'a Row {
        list.rows
            .iter()
            .find(|r| r.title == title)
            .expect("la fila existe")
    }

    /// Los chips como texto: `texto` neutro, `[texto]` acento, `!texto`
    /// aviso, `+texto` bien y `-texto` mal.
    fn chips(row: &Row) -> Vec<String> {
        row.chips
            .iter()
            .map(|c| match c.tone {
                Tone::Neutral => c.text.clone(),
                Tone::Accent => format!("[{}]", c.text),
                Tone::Warn => format!("!{}", c.text),
                Tone::Good => format!("+{}", c.text),
                Tone::Bad => format!("-{}", c.text),
            })
            .collect()
    }

    // --- Tickets ---

    #[test]
    fn tickets_are_the_open_ones_in_progress_first_then_newest() {
        assert_eq!(
            titles(&list(Tab::Tickets)),
            vec![
                "Exportar a CSV",
                "Barra de bloques en el detalle",
                "Caché en disco",
                "Modo oscuro",
                "Encabezados del CSV",
                "Plegar el panel de vistas",
                "Exportar a PDF",
                "Revisar los textos de la ayuda",
                "Guardar el ancho de los paneles",
                "Medir la memoria en reposo",
                "Ícono en la bandeja del sistema",
                "Reintentos con espera",
                "Migrar la configuración antigua",
            ]
        );
    }

    #[test]
    fn ticket_row_shows_key_assignees_family_and_chips() {
        let tickets = list(Tab::Tickets);

        let csv = row(&tickets, "Exportar a CSV");
        assert_eq!(csv.subtitle, "DEMO-11 · Ana Demo · 1 hijo");
        assert_eq!(
            chips(csv),
            vec![
                "Jira",
                "En curso",
                "[Sprint 7]",
                "[Exportar reportes]",
                "[1.2]"
            ]
        );
        assert_eq!(csv.bar, None);

        let child = row(&tickets, "Encabezados del CSV");
        assert_eq!(child.subtitle, "DEMO-14 · sin asignar · padre DEMO-11");

        let barra = row(&tickets, "Barra de bloques en el detalle");
        assert_eq!(barra.subtitle, "#15 · beto-demo");
        assert_eq!(
            chips(barra),
            vec!["GitHub", "Pendiente", "ui", "[Bandeja jugable]"]
        );
    }

    #[test]
    fn ticket_links_to_missing_pieces_are_not_shown() {
        let mut s = demo::snapshot();
        // Sin agrupaciones y sin el padre cargado.
        s.groupings.clear();
        s.tickets.retain(|t| t.key != "DEMO-11");

        let tickets = List::of(Tab::Tickets, &s, demo::now());
        let child = row(&tickets, "Encabezados del CSV");
        assert_eq!(child.subtitle, "DEMO-14 · sin asignar");
        let barra = row(&tickets, "Barra de bloques en el detalle");
        assert_eq!(chips(barra), vec!["GitHub", "Pendiente", "ui"]);
    }

    #[test]
    fn closed_tickets_do_not_enter() {
        let tickets = list(Tab::Tickets);

        assert!(!titles(&tickets).contains(&"Atajos de teclado"));
        assert!(!titles(&tickets).contains(&"Abrir con doble clic"));
        assert!(!titles(&tickets).contains(&"Filtro por fecha"));
    }

    // --- PRs ---

    #[test]
    fn pull_requests_are_the_open_ones_newest_first() {
        assert_eq!(
            titles(&list(Tab::PullRequests)),
            vec![
                "Actualizar las acciones de CI",
                "Barra de bloques en el detalle",
                "Caché en disco",
                "Atajos con Ctrl en las pestañas",
                "Actualizar parser-demo a 2.1.0",
                "Modo oscuro",
            ]
        );
    }

    #[test]
    fn pull_request_row_shows_author_branch_and_state_chips() {
        let prs = list(Tab::PullRequests);

        let cache = row(&prs, "Caché en disco");
        assert_eq!(cache.subtitle, "#9 · ana-demo · feat/cache-disco");
        assert_eq!(
            chips(cache),
            vec![
                "GitHub",
                "Revisión pedida",
                "!Conflicto",
                "-CI falló",
                "[Primer motor]"
            ]
        );
        assert_eq!(
            chips(row(&prs, "Actualizar parser-demo a 2.1.0")),
            vec!["GitHub", "Bot", "+Aprobado", "+CI ok", "dependencies"]
        );
        assert_eq!(
            chips(row(&prs, "Modo oscuro")),
            vec!["GitHub", "Borrador", "+CI ok", "[Bandeja jugable]"]
        );
        assert_eq!(
            chips(row(&prs, "Atajos con Ctrl en las pestañas")),
            vec!["GitHub", "!Cambios pedidos", "+CI ok"]
        );
        assert_eq!(
            chips(row(&prs, "Actualizar las acciones de CI")),
            vec!["GitHub", "Revisión pedida", "CI en curso", "dependencies"]
        );
    }

    #[test]
    fn pull_request_without_author_or_checks_still_has_a_row() {
        let mut s = demo::snapshot();
        for pr in &mut s.pull_requests {
            pr.author = None;
            pr.checks = None;
        }

        let prs = List::of(Tab::PullRequests, &s, demo::now());
        let draft = row(&prs, "Modo oscuro");
        assert_eq!(draft.subtitle, "#41 · sin autor · feat/modo-oscuro");
        assert_eq!(
            chips(draft),
            vec!["GitHub", "Borrador", "[Bandeja jugable]"]
        );
    }

    #[test]
    fn merged_and_closed_pull_requests_do_not_enter() {
        let prs = list(Tab::PullRequests);

        assert!(!titles(&prs).contains(&"Primer lienzo"));
        assert!(!titles(&prs).contains(&"Guardar anchos (primer intento)"));
    }

    // --- Agrupaciones ---

    #[test]
    fn groupings_are_the_open_ones_by_due_date_then_name() {
        assert_eq!(
            titles(&list(Tab::Groupings)),
            vec![
                "Sprint 7",
                "Bandeja jugable",
                "1.2",
                "Sprint 8",
                "Exportar reportes",
                "Ideas sueltas",
                "Primer motor",
            ]
        );
    }

    #[test]
    fn grouping_row_has_due_date_progress_and_bar() {
        let groupings = list(Tab::Groupings);

        let jugable = row(&groupings, "Bandeja jugable");
        assert_eq!(jugable.subtitle, "Milestone · vence 20 dic · 3 de 7");
        assert_eq!(chips(jugable), vec!["GitHub"]);
        assert_eq!(
            jugable.bar,
            Some(Bar {
                percent: 43,
                blocks: vec![
                    Block::Closed,
                    Block::Closed,
                    Block::Closed,
                    Block::OpenWithPr,
                    Block::OpenWithPr,
                    Block::Open,
                    Block::Open,
                ],
            })
        );

        let next = row(&groupings, "Sprint 8");
        assert_eq!(next.subtitle, "Sprint · vence 31 dic · 0 de 1");
        assert_eq!(chips(next), vec!["Jira", "Próxima"]);
        assert_eq!(next.bar.as_ref().map(|b| b.percent), Some(0));
    }

    #[test]
    fn empty_grouping_has_no_bar_and_says_so() {
        let groupings = list(Tab::Groupings);

        let ideas = row(&groupings, "Ideas sueltas");
        assert_eq!(ideas.subtitle, "Milestone · sin fecha · sin tickets");
        assert_eq!(ideas.bar, None);
    }

    #[test]
    fn closed_groupings_do_not_enter() {
        assert!(!titles(&list(Tab::Groupings)).contains(&"Prototipo"));
    }

    #[test]
    fn grouping_kinds_have_spanish_names() {
        let mut s = demo::snapshot();
        let kinds = [
            (GroupingKind::Epic, "Epic"),
            (GroupingKind::Version, "Versión"),
            (GroupingKind::Cycle, "Cycle"),
            (GroupingKind::Module, "Module"),
        ];
        s.groupings.truncate(1);
        s.groupings[0].status = GroupingStatus::Active;
        s.groupings[0].due = None;

        for (kind, name) in kinds {
            s.groupings[0].kind = kind;
            let groupings = List::of(Tab::Groupings, &s, demo::now());
            assert!(
                groupings.rows[0]
                    .subtitle
                    .starts_with(&format!("{name} · ")),
                "{kind:?}"
            );
        }
    }

    // --- CI ---

    #[test]
    fn checks_are_failed_then_running_then_ok_newest_first() {
        assert_eq!(
            titles(&list(Tab::Checks)),
            vec![
                "CI · feat/cache-disco",
                "CI · deps/acciones-ci",
                "CI · feat/barra-bloques",
                "CI · main",
                "Release · main",
            ]
        );
    }

    #[test]
    fn check_row_shows_trigger_actor_date_and_attempt() {
        let checks = list(Tab::Checks);

        let failed = row(&checks, "CI · feat/cache-disco");
        assert_eq!(
            failed.subtitle,
            "pull_request · ana-demo · 8 dic · intento 2"
        );
        assert_eq!(chips(failed), vec!["GitHub", "-Falló"]);

        let release = row(&checks, "Release · main");
        assert_eq!(release.subtitle, "workflow_dispatch · carla-demo · 4 dic");
        assert_eq!(chips(release), vec!["GitHub", "+Ok"]);

        assert_eq!(
            chips(row(&checks, "CI · deps/acciones-ci")),
            vec!["GitHub", "En curso"]
        );
    }

    #[test]
    fn check_without_actor_says_so() {
        let mut s = demo::snapshot();
        s.checks.truncate(1);
        s.checks[0].actor = None;
        s.checks[0].status = CheckStatus::Success;

        let checks = List::of(Tab::Checks, &s, demo::now());
        assert_eq!(checks.rows[0].subtitle, "pull_request · sin autor · 8 dic");
    }

    // --- Seguridad ---

    #[test]
    fn alerts_are_the_open_ones_most_severe_first() {
        assert_eq!(
            titles(&list(Tab::Security)),
            vec![
                "Token de prueba de demo",
                "demo/ruta-sin-validar · CodeQL",
                "parser-demo · GHSA-d3m0-0001-0001",
                "util-demo · GHSA-d3m0-0003-0003",
            ]
        );
    }

    #[test]
    fn alert_row_shows_kind_date_severity_and_validity() {
        let alerts = list(Tab::Security);

        let secret = row(&alerts, "Token de prueba de demo");
        assert_eq!(secret.subtitle, "Secreto · creada 7 dic");
        assert_eq!(chips(secret), vec!["GitHub", "-Activo"]);

        let code = row(&alerts, "demo/ruta-sin-validar · CodeQL");
        assert_eq!(code.subtitle, "Código · creada 6 dic");
        assert_eq!(chips(code), vec!["GitHub", "-Crítica"]);

        let dependency = row(&alerts, "parser-demo · GHSA-d3m0-0001-0001");
        assert_eq!(dependency.subtitle, "Dependencia · creada 7 dic");
        assert_eq!(chips(dependency), vec!["GitHub", "!Alta"]);
    }

    #[test]
    fn inactive_secret_and_low_severity_go_last() {
        let mut s = demo::snapshot();
        let template = s.alerts[0].clone();
        let alert = |title: &str, kind, severity| domain::SecurityAlert {
            id: ItemRef::new(ServiceId::new("otro"), title),
            kind,
            state: AlertState::new(AlertStatus::Open, "open"),
            severity,
            title: title.to_owned(),
            ..template.clone()
        };
        s.alerts = vec![
            alert(
                "inactivo",
                AlertKind::Secret {
                    validity: SecretValidity::Inactive,
                },
                None,
            ),
            alert("baja", AlertKind::Dependency, Some(Severity::Low)),
            alert("media", AlertKind::Code, Some(Severity::Medium)),
            alert(
                "dudoso",
                AlertKind::Secret {
                    validity: SecretValidity::Unknown,
                },
                None,
            ),
        ];

        let alerts = List::of(Tab::Security, &s, demo::now());
        assert_eq!(titles(&alerts), vec!["media", "baja", "dudoso", "inactivo"]);
        assert_eq!(chips(&alerts.rows[0]), vec!["otro", "Media"]);
        assert_eq!(chips(&alerts.rows[1]), vec!["otro", "Baja"]);
        assert_eq!(chips(&alerts.rows[2]), vec!["otro", "Validez desconocida"]);
        assert_eq!(chips(&alerts.rows[3]), vec!["otro", "Inactivo"]);
    }

    // --- Avisos, vacío y número ---

    #[test]
    fn unavailable_capability_shows_a_notice_and_keeps_other_rows() {
        let alerts = list(Tab::Security);

        assert_eq!(
            alerts.notices,
            vec!["No disponible en demo/motor: sin permiso."]
        );
        assert_eq!(alerts.rows.len(), 4);
        assert_eq!(alerts.empty, None);
        assert!(list(Tab::Tickets).notices.is_empty());
    }

    #[test]
    fn notice_without_rows_hides_the_empty_text() {
        let mut s = demo::snapshot();
        s.alerts.clear();
        s.unavailable.push(Unavailable {
            capability: Capability::Security,
            project: ItemRef::new(ServiceId::new("github"), "demo/bandeja"),
            reason: Reason::NotEnabled,
        });

        let alerts = List::of(Tab::Security, &s, demo::now());
        assert_eq!(
            alerts.notices,
            vec![
                "No disponible en demo/motor: sin permiso.",
                "No disponible en demo/bandeja: no está activado."
            ]
        );
        assert!(alerts.rows.is_empty());
        assert_eq!(alerts.empty, None);
    }

    #[test]
    fn empty_tabs_say_so() {
        let s = Snapshot::default();
        let empty: Vec<Option<&str>> = Tab::ALL
            .iter()
            .map(|&tab| List::of(tab, &s, demo::now()).empty)
            .collect();

        assert_eq!(
            empty,
            vec![
                Some("No hay tickets abiertos."),
                Some("No hay PRs abiertos."),
                Some("No hay agrupaciones abiertas."),
                Some("No hay ejecuciones de CI."),
                Some("No hay alertas abiertas."),
            ]
        );
        assert_eq!(list(Tab::Tickets).empty, None);
    }

    #[test]
    fn count_matches_the_rows_of_each_tab() {
        let s = demo::snapshot();
        let counts: Vec<usize> = Tab::ALL.iter().map(|&tab| count(tab, &s)).collect();

        assert_eq!(counts, vec![13, 6, 7, 5, 4]);
        for tab in Tab::ALL {
            assert_eq!(count(tab, &s), list(tab).rows.len(), "{tab:?}");
        }
        assert_eq!(count(Tab::Tickets, &Snapshot::default()), 0);
    }

    // --- Fila elegida ---

    fn selected(list: &List) -> Vec<&str> {
        list.rows
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.title.as_str())
            .collect()
    }

    #[test]
    fn chosen_row_is_marked() {
        let prs = list(Tab::PullRequests);
        let id = row(&prs, "Caché en disco").id.clone();

        let prs = prs.with_chosen(Some(&id));

        assert_eq!(selected(&prs), vec!["Caché en disco"]);
    }

    #[test]
    fn rows_carry_the_id_of_their_piece() {
        let s = demo::snapshot();
        let tickets = list(Tab::Tickets);
        let groupings = list(Tab::Groupings);

        let csv = row(&tickets, "Exportar a CSV");
        assert_eq!(
            s.tickets.iter().find(|t| t.id == csv.id).map(|t| &t.key),
            Some(&"DEMO-11".to_owned())
        );
        let sprint = row(&groupings, "Sprint 7");
        assert_eq!(sprint.id, ItemRef::new(ServiceId::new("jira"), "sprint:7"));
    }

    #[test]
    fn chosen_that_is_not_in_the_list_marks_nothing() {
        let tickets = list(Tab::Tickets);
        // Un PR no está en la lista de tickets, aunque exista.
        let pr = row(&list(Tab::PullRequests), "Modo oscuro").id.clone();

        assert!(selected(&tickets.clone().with_chosen(Some(&pr))).is_empty());
        assert!(selected(&tickets.with_chosen(None)).is_empty());
    }

    #[test]
    fn unknown_service_keeps_its_name() {
        assert_eq!(service_name(&ServiceId::new("plane")), "plane");
        assert_eq!(service_name(&ServiceId::new("github")), "GitHub");
        assert_eq!(service_name(&ServiceId::new("jira")), "Jira");
    }
}
