//! La lista de una pestaña del centro: qué filas entran, en qué orden, con
//! qué chips, y los avisos de capacidad no disponible (0012). Con el filtro
//! "Te necesita" entra solo lo que cumple sus reglas, con su motivo (#31).
//! Con una vista o un proyecto entra solo lo de sus proyectos, y si hay más
//! de uno cada fila dice de cuál es (#63).
//!
//! Todo lo que viene de un servicio llega como texto: la UI lo dibuja tal
//! cual, sin HTML (AGENTS.md, "Token").

use std::collections::HashMap;

use domain::{
    AlertKind, AlertStatus, Block, Check, CheckStatus, Grouping, GroupingKind, GroupingStatus,
    ItemRef, Mergeable, Progress, PullRequest, PullRequestState, ReviewDecision, SecretValidity,
    SecurityAlert, ServiceId, Severity, Ticket, TicketStatus, Timestamp, blocks,
};

use crate::arrange::{self, Arrangement, Shift};
use crate::tabs::Tab;
use crate::{Context, Filter, Reason, Snapshot, dates, needs};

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
    /// Si está archivada: solo sale con la línea de archivados abierta, al
    /// final y atenuada (#35).
    pub archived: bool,
}

/// Lo que muestra una pestaña.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub rows: Vec<Row>,
    /// Un aviso por proyecto donde la capacidad no está disponible.
    pub notices: Vec<String>,
    /// El texto de lista vacía. Solo sin filas, sin avisos y sin
    /// archivados.
    pub empty: Option<&'static str>,
    /// Cuántas filas de esta lista están archivadas: la línea "N
    /// archivados" (#35). Salen en `rows` solo con la línea abierta.
    pub archived: usize,
}

impl List {
    /// La lista de `tab` con `filter`, sin estado: nada movido, archivado ni
    /// visto. El reloj de `cx` fija el año de las fechas.
    pub fn of(tab: Tab, snapshot: &Snapshot, cx: &Context, filter: &Filter) -> Self {
        Self::build(tab, snapshot, cx, filter, &Arrangement::default(), None)
    }

    /// Las filas de `tab` con `filter`, en el orden por defecto. Con "Te
    /// necesita", las alertas que entran salen de lo visto en `arrangement`
    /// y de `chosen`, la elegida (#74).
    fn build(
        tab: Tab,
        snapshot: &Snapshot,
        cx: &Context,
        filter: &Filter,
        arrangement: &Arrangement,
        chosen: Option<&ItemRef>,
    ) -> Self {
        let now = cx.now;
        let rows = match tab {
            Tab::Tickets => ticket_rows(snapshot, filter),
            Tab::PullRequests => pull_request_rows(snapshot, cx, filter),
            Tab::Groupings => grouping_rows(snapshot, now, filter),
            Tab::Checks => check_rows(snapshot, now, filter),
            Tab::Security => alert_rows(snapshot, now, filter, arrangement, chosen),
        };
        // Una pestaña que "Te necesita" no usa no avisa nada. Un proyecto
        // fuera del alcance tampoco.
        let notices: Vec<String> = snapshot
            .unavailable
            .iter()
            .filter(|u| {
                u.capability == tab.capability()
                    && applies(tab, filter)
                    && filter.includes(Some(&u.project))
            })
            .map(|u| {
                let why = match u.reason {
                    Reason::NoPermission => "sin permiso",
                    Reason::NotEnabled => "no está activado",
                };
                format!("No disponible en {}: {why}.", u.project.id)
            })
            .collect();
        let empty =
            (rows.is_empty() && notices.is_empty()).then_some(match (filter.needs_you(), tab) {
                (false, Tab::Tickets) => "No hay tickets abiertos.",
                (false, Tab::PullRequests) => "No hay PRs abiertos.",
                (false, Tab::Groupings) => "No hay agrupaciones abiertas.",
                (false, Tab::Checks) => "No hay ejecuciones de CI.",
                (false, Tab::Security) => "No hay alertas abiertas.",
                (true, Tab::Tickets) => "Ningún ticket te necesita.",
                (true, Tab::PullRequests) => "Ningún PR te necesita.",
                (true, Tab::Groupings) => "Las agrupaciones no entran en Te necesita.",
                (true, Tab::Checks) => {
                    "La CI no entra en Te necesita: tu PR con CI fallido sale en PRs."
                }
                (true, Tab::Security) => "No hay alertas nuevas.",
            });
        Self {
            rows,
            notices,
            empty,
            archived: 0,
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

    /// El lugar de la fila marcada, si hay una. La UI desplaza la lista
    /// hasta ella (#66).
    pub fn chosen_index(&self) -> Option<usize> {
        self.rows.iter().position(|row| row.selected)
    }
}

impl List {
    /// La lista de `tab` con `filter`, en el orden de `arrangement` y sin lo
    /// archivado (#35). Lo archivado se cuenta en `archived` y, con
    /// `show_archived`, va al final de `rows`, marcado. La fila de `chosen`
    /// queda marcada, como con `with_chosen`. Con "Te necesita", las alertas
    /// vistas no entran, salvo la retenida mientras sea `chosen` (#74).
    pub fn arranged(
        tab: Tab,
        snapshot: &Snapshot,
        cx: &Context,
        filter: &Filter,
        arrangement: &Arrangement,
        show_archived: bool,
        chosen: Option<&ItemRef>,
    ) -> Self {
        let mut list = Self::build(tab, snapshot, cx, filter, arrangement, chosen);
        let order = arrangement.order(tab, &default_ids(tab, snapshot));
        let rank: HashMap<&ItemRef, usize> =
            order.iter().enumerate().map(|(i, id)| (id, i)).collect();
        // Estable: lo que no tiene lugar (no pasa) queda al final, en su
        // orden por defecto.
        list.rows
            .sort_by_key(|row| rank.get(&row.id).copied().unwrap_or(usize::MAX));
        let (mut archived, active): (Vec<Row>, Vec<Row>) = list
            .rows
            .into_iter()
            .partition(|row| hidden(tab, snapshot, arrangement, &row.id));
        list.archived = archived.len();
        list.rows = active;
        if show_archived {
            for row in &mut archived {
                row.archived = true;
            }
            list.rows.extend(archived);
        }
        // `of` ya no da el texto de vacío si había filas, archivadas o no.
        list.with_chosen(chosen)
    }

    /// "3 archivados" o "1 archivado": el texto de la línea. `None` sin
    /// archivados.
    pub fn archived_text(&self) -> Option<String> {
        match self.archived {
            0 => None,
            1 => Some("1 archivado".to_owned()),
            n => Some(format!("{n} archivados")),
        }
    }
}

/// Si la fila `id` de `tab` está escondida por el archivado.
fn hidden(tab: Tab, s: &Snapshot, arrangement: &Arrangement, id: &ItemRef) -> bool {
    arrange::archives(tab)
        && arrange::activity(s, id).is_some_and(|activity| arrangement.hides(id, activity))
}

/// Los ids de `tab` en "Todo", en el orden por defecto: la lista completa
/// sobre la que se arma el orden manual (#35).
fn default_ids(tab: Tab, s: &Snapshot) -> Vec<ItemRef> {
    let all = Filter::All;
    match tab {
        Tab::Tickets => sorted_tickets(s, &all)
            .iter()
            .map(|t| t.id.clone())
            .collect(),
        Tab::PullRequests => sorted_pull_requests(s, &all)
            .iter()
            .map(|p| p.id.clone())
            .collect(),
        Tab::Groupings => sorted_groupings(s, &all)
            .iter()
            .map(|g| g.id.clone())
            .collect(),
        Tab::Checks => sorted_checks(s, &all)
            .iter()
            .map(|(c, _)| c.id.clone())
            .collect(),
        Tab::Security => sorted_alerts(s, &all, &Arrangement::default(), None)
            .iter()
            .map(|a| a.id.clone())
            .collect(),
    }
}

/// Los ids de las filas activas de la lista de `tab` con `filter`, con
/// `chosen` elegida.
fn active_ids(
    tab: Tab,
    s: &Snapshot,
    cx: &Context,
    filter: &Filter,
    arrangement: &Arrangement,
    chosen: &ItemRef,
) -> Vec<ItemRef> {
    List::arranged(tab, s, cx, filter, arrangement, false, Some(chosen))
        .rows
        .into_iter()
        .map(|row| row.id)
        .collect()
}

/// Mueve la fila `id` de la lista de `tab` con `filter` (#35). `false` si
/// no se movió: no está entre las filas activas o ya está en el borde.
pub fn shift(
    tab: Tab,
    snapshot: &Snapshot,
    cx: &Context,
    filter: &Filter,
    arrangement: &mut Arrangement,
    id: &ItemRef,
    shift: Shift,
) -> bool {
    let visible = active_ids(tab, snapshot, cx, filter, arrangement, id);
    let default = default_ids(tab, snapshot);
    arrangement.shift(tab, &default, &visible, id, shift)
}

/// Elegir la fila `id` de `tab`, con clic o con las flechas (#74). En
/// Seguridad, abrir el detalle de una alerta la marca como vista y la
/// retiene en la lista; cualquier otra fila suelta la retenida. `true` si
/// marcó una alerta: hay que guardarla.
pub fn choose(tab: Tab, snapshot: &Snapshot, arrangement: &mut Arrangement, id: &ItemRef) -> bool {
    let alert = tab == Tab::Security && snapshot.alerts.iter().any(|a| &a.id == id);
    arrangement.choose(id, alert)
}

/// El botón Archivar o Desarchivar del detalle: archiva `id` con `now`, el
/// reloj al momento de archivar (no el de abrir), o lo desarchiva si está
/// escondido. `false` si `tab` no archiva o `id` no está en los datos.
pub fn toggle_archive(
    tab: Tab,
    snapshot: &Snapshot,
    now: Timestamp,
    arrangement: &mut Arrangement,
    id: &ItemRef,
) -> bool {
    if !arrange::archives(tab) {
        return false;
    }
    let Some(activity) = arrange::activity(snapshot, id) else {
        return false;
    };
    if arrangement.hides(id, activity) {
        arrangement.unarchive(id)
    } else {
        arrangement.archive(id, now, activity)
    }
}

/// El estado del botón de archivar del detalle (#35). Subir y Bajar no
/// dependen de la fila: están siempre, y en una archivada no hacen nada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Archive {
    /// Se ve en la lista: el botón dice Archivar.
    Visible,
    /// Está escondida: el botón dice Desarchivar y `note` dice desde cuándo.
    Hidden { note: String },
}

/// El botón de archivar del detalle de `id` en `tab`. `now` es el reloj de
/// ahora: la fecha de la nota suma el año si no es el de `now`. `None` si la
/// pestaña no archiva o `id` no está en los datos.
pub fn archive_button(
    tab: Tab,
    id: &ItemRef,
    snapshot: &Snapshot,
    now: Timestamp,
    arrangement: &Arrangement,
) -> Option<Archive> {
    arrange::archives(tab)
        .then(|| arrange::activity(snapshot, id))
        .flatten()
        .map(|activity| match arrangement.archived_at(id) {
            Some(at) if arrangement.hides(id, activity) => Archive::Hidden {
                note: format!(
                    "Archivado el {}. Vuelve si tiene actividad nueva.",
                    dates::short(at, now)
                ),
            },
            _ => Archive::Visible,
        })
}

/// Cuántas filas tiene `tab` con `filter`, sin armar los textos. Lo
/// archivado no cuenta (#35). Con "Te necesita", la alerta retenida tampoco:
/// ya está vista (#74). Por eso se cuenta sin elegida.
pub fn count(tab: Tab, snapshot: &Snapshot, filter: &Filter, arrangement: &Arrangement) -> usize {
    let shown = |id: &ItemRef, activity: Timestamp| !arrangement.hides(id, activity);
    match tab {
        Tab::Tickets => tickets(snapshot, filter)
            .filter(|t| shown(&t.id, t.updated_at))
            .count(),
        Tab::PullRequests => pull_requests(snapshot, filter)
            .filter(|p| shown(&p.id, p.updated_at))
            .count(),
        // Sin fecha de actividad: no archivan.
        Tab::Groupings => groupings(snapshot, filter).count(),
        Tab::Checks => checks(snapshot, filter)
            .filter(|c| shown(&c.id, c.updated_at))
            .count(),
        Tab::Security => alerts(snapshot, arrangement, filter, None).count(),
    }
}

// --- Qué entra: lo mismo para las filas, el número y el detalle ---
//
// Cada pieza entra solo si su proyecto está en el alcance
// (`Filter::includes`).

/// Si `tab` tiene filas con `filter`. "Te necesita" no junta agrupaciones ni
/// ejecuciones de CI: el CI fallido de mi PR sale en PRs.
fn applies(tab: Tab, filter: &Filter) -> bool {
    !filter.needs_you() || !matches!(tab, Tab::Groupings | Tab::Checks)
}

/// Los tickets abiertos; con "Te necesita", solo los míos en curso.
pub(crate) fn tickets<'a>(s: &'a Snapshot, filter: &'a Filter) -> impl Iterator<Item = &'a Ticket> {
    s.tickets.iter().filter(move |t| {
        filter.includes(Some(&t.project))
            && !t.state.status.is_closed()
            && (!filter.needs_you() || !needs::of_ticket(s, t).is_empty())
    })
}

/// Los PRs abiertos; con "Te necesita", solo los que tienen un motivo.
pub(crate) fn pull_requests<'a>(
    s: &'a Snapshot,
    filter: &'a Filter,
) -> impl Iterator<Item = &'a PullRequest> {
    s.pull_requests.iter().filter(move |p| {
        filter.includes(Some(&p.project))
            && p.state == PullRequestState::Open
            && (!filter.needs_you() || !needs::of_pull_request(s, p).is_empty())
    })
}

/// Las agrupaciones abiertas; con "Te necesita", ninguna. Una sin proyecto,
/// como un sprint, no entra en una vista ni en un proyecto.
pub(crate) fn groupings<'a>(
    s: &'a Snapshot,
    filter: &'a Filter,
) -> impl Iterator<Item = &'a Grouping> {
    s.groupings.iter().filter(move |g| {
        applies(Tab::Groupings, filter)
            && filter.includes(g.project.as_ref())
            && g.status != GroupingStatus::Closed
    })
}

/// Todas las ejecuciones de CI; con "Te necesita", ninguna.
pub(crate) fn checks<'a>(s: &'a Snapshot, filter: &'a Filter) -> impl Iterator<Item = &'a Check> {
    s.checks
        .iter()
        .filter(move |c| applies(Tab::Checks, filter) && filter.includes(Some(&c.project)))
}

/// Las alertas abiertas; con "Te necesita", solo las que no están vistas en
/// `arrangement`, más la retenida: la que se acaba de ver no se va de la
/// lista bajo el cursor (#74). La retenida entra solo si además es `chosen`,
/// la elegida de Seguridad: así no queda pegada si la pestaña olvida su
/// elegida por otro camino, como al cerrarla.
pub(crate) fn alerts<'a>(
    s: &'a Snapshot,
    arrangement: &'a Arrangement,
    filter: &'a Filter,
    chosen: Option<&'a ItemRef>,
) -> impl Iterator<Item = &'a SecurityAlert> {
    s.alerts.iter().filter(move |a| {
        filter.includes(Some(&a.project))
            && a.state.status == AlertStatus::Open
            && (!filter.needs_you()
                || (chosen == Some(&a.id) && arrangement.holds(&a.id))
                || !needs::of_alert(arrangement, a).is_empty())
    })
}

/// Los chips del motivo, solo con "Te necesita": en "Todo" o una vista la
/// fila no está ahí por un motivo.
fn reason_chips(filter: &Filter, needs: impl FnOnce() -> Vec<domain::Need>) -> Vec<Chip> {
    if filter.needs_you() {
        needs::chips(&needs())
    } else {
        Vec::new()
    }
}

// --- Filas de cada pestaña ---

pub(crate) fn chip(text: impl Into<String>, tone: Tone) -> Chip {
    Chip {
        text: text.into(),
        tone,
    }
}

/// La clave de un ticket o un PR. Si el alcance tiene más de un proyecto,
/// una clave relativa (`#15`) va con el suyo: `demo/bandeja#15`. Una como
/// `DEMO-11` ya lo nombra y queda igual.
fn key_in_scope(project: &ItemRef, key: &str, filter: &Filter) -> String {
    if filter.names_projects() && key.starts_with('#') {
        format!("{}{key}", project.id)
    } else {
        key.to_owned()
    }
}

/// El proyecto como primera parte de un subtítulo sin clave, si el alcance
/// tiene más de uno. Una agrupación sin proyecto no lleva nada.
fn project_part(project: Option<&ItemRef>, filter: &Filter) -> Option<String> {
    project
        .filter(|_| filter.names_projects())
        .map(|p| p.id.clone())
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
fn sorted_tickets<'a>(s: &'a Snapshot, filter: &'a Filter) -> Vec<&'a Ticket> {
    let mut tickets: Vec<&Ticket> = tickets(s, filter).collect();
    tickets.sort_by(|a, b| {
        let in_progress = |t: &Ticket| t.state.status == TicketStatus::InProgress;
        in_progress(b)
            .cmp(&in_progress(a))
            .then(b.updated_at.cmp(&a.updated_at))
            .then(a.key.cmp(&b.key))
    });
    tickets
}

fn ticket_rows(s: &Snapshot, filter: &Filter) -> Vec<Row> {
    sorted_tickets(s, filter)
        .into_iter()
        .map(|t| {
            let mut subtitle = vec![key_in_scope(&t.project, &t.key, filter)];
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

            let mut chips = reason_chips(filter, || needs::of_ticket(s, t));
            chips.push(chip(service_name(&t.id.service), Tone::Neutral));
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
                archived: false,
            }
        })
        .collect()
}

/// El más reciente primero; a igual fecha, por clave.
fn sorted_pull_requests<'a>(s: &'a Snapshot, filter: &'a Filter) -> Vec<&'a PullRequest> {
    let mut prs: Vec<&PullRequest> = pull_requests(s, filter).collect();
    prs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.key.cmp(&b.key)));
    prs
}

fn pull_request_rows(s: &Snapshot, cx: &Context, filter: &Filter) -> Vec<Row> {
    sorted_pull_requests(s, filter)
        .into_iter()
        .map(|p| {
            let author = p
                .author
                .as_ref()
                .map_or("sin autor", |a| a.person.name.as_str());
            let mut chips = reason_chips(filter, || needs::of_pull_request(s, p));
            chips.push(chip(service_name(&p.id.service), Tone::Neutral));
            chips.extend(pull_request_state_chips(p, cx));
            chips.extend(p.labels.iter().map(|l| chip(l.clone(), Tone::Neutral)));
            chips.extend(grouping_chips(s, &p.groupings));
            let key = key_in_scope(&p.project, &p.key, filter);
            Row {
                id: p.id.clone(),
                title: p.title.clone(),
                subtitle: [key.as_str(), author, p.branch.as_str()].join(SEPARATOR),
                chips,
                bar: None,
                selected: false,
                archived: false,
            }
        })
        .collect()
}

/// La que vence antes primero; sin fecha al final; después por nombre.
fn sorted_groupings<'a>(s: &'a Snapshot, filter: &'a Filter) -> Vec<&'a Grouping> {
    let mut groupings: Vec<&Grouping> = groupings(s, filter).collect();
    groupings.sort_by(|a, b| {
        a.due
            .is_none()
            .cmp(&b.due.is_none())
            .then(a.due.cmp(&b.due))
            .then(a.name.cmp(&b.name))
    });
    groupings
}

fn grouping_rows(s: &Snapshot, now: Timestamp, filter: &Filter) -> Vec<Row> {
    sorted_groupings(s, filter)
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
            let mut subtitle: Vec<String> = project_part(g.project.as_ref(), filter)
                .into_iter()
                .collect();
            subtitle.extend([kind.to_owned(), due, tally]);
            Row {
                id: g.id.clone(),
                title: g.name.clone(),
                subtitle: subtitle.join(SEPARATOR),
                chips,
                bar: progress.percent().map(|percent| Bar {
                    percent,
                    blocks: blocks(&g.id, &s.tickets, &s.pull_requests),
                }),
                selected: false,
                archived: false,
            }
        })
        .collect()
}

/// Fallidas, en curso y ok; después la más reciente; después por título.
/// Cada una va con su título.
fn sorted_checks<'a>(s: &'a Snapshot, filter: &'a Filter) -> Vec<(&'a Check, String)> {
    let rank = |c: &Check| match c.status {
        CheckStatus::Failure => 0,
        CheckStatus::Pending => 1,
        CheckStatus::Success => 2,
    };
    let mut rows: Vec<(&Check, String)> = checks(s, filter)
        .map(|c| (c, format!("{}{SEPARATOR}{}", c.name, c.branch)))
        .collect();
    rows.sort_by(|(a, ta), (b, tb)| {
        rank(a)
            .cmp(&rank(b))
            .then(b.updated_at.cmp(&a.updated_at))
            .then(ta.cmp(tb))
    });
    rows
}

fn check_rows(s: &Snapshot, now: Timestamp, filter: &Filter) -> Vec<Row> {
    sorted_checks(s, filter)
        .into_iter()
        .map(|(c, title)| {
            let actor = c.actor.as_ref().map_or("sin autor", |a| a.name.as_str());
            let mut subtitle: Vec<String> =
                project_part(Some(&c.project), filter).into_iter().collect();
            subtitle.extend([
                c.trigger.clone(),
                actor.to_owned(),
                dates::short(c.updated_at, now),
            ]);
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
                archived: false,
            }
        })
        .collect()
}

/// La más grave primero, con un secreto activo como crítica; después la más
/// nueva; después por título.
fn sorted_alerts<'a>(
    s: &'a Snapshot,
    filter: &'a Filter,
    arrangement: &'a Arrangement,
    chosen: Option<&'a ItemRef>,
) -> Vec<&'a SecurityAlert> {
    let rank = |a: &SecurityAlert| match a.kind {
        AlertKind::Secret {
            validity: SecretValidity::Active,
        } => Some(Severity::Critical),
        _ => a.severity,
    };
    let mut alerts: Vec<&SecurityAlert> = alerts(s, arrangement, filter, chosen).collect();
    alerts.sort_by(|a, b| {
        rank(b)
            .cmp(&rank(a))
            .then(b.created_at.cmp(&a.created_at))
            .then(a.title.cmp(&b.title))
    });
    alerts
}

/// La retenida no lleva el chip de alerta nueva: ya está vista (#74).
fn alert_rows(
    s: &Snapshot,
    now: Timestamp,
    filter: &Filter,
    arrangement: &Arrangement,
    chosen: Option<&ItemRef>,
) -> Vec<Row> {
    sorted_alerts(s, filter, arrangement, chosen)
        .into_iter()
        .map(|a| {
            let kind = alert_kind_name(a.kind);
            let mut chips = reason_chips(filter, || needs::of_alert(arrangement, a));
            chips.push(chip(service_name(&a.id.service), Tone::Neutral));
            chips.extend(alert_chips(a));
            let mut subtitle: Vec<String> =
                project_part(Some(&a.project), filter).into_iter().collect();
            subtitle.extend([
                kind.to_owned(),
                format!("creada {}", dates::short(a.created_at, now)),
            ]);
            Row {
                id: a.id.clone(),
                title: a.title.clone(),
                subtitle: subtitle.join(SEPARATOR),
                chips,
                bar: None,
                selected: false,
                archived: false,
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
/// Bot sigue la regla completa: tipo `Bot` o login en la lista de `cx`.
pub(crate) fn pull_request_state_chips(p: &PullRequest, cx: &Context) -> Vec<Chip> {
    let mut chips = Vec::new();
    if p.is_draft {
        chips.push(chip("Borrador", Tone::Neutral));
    }
    if p.author.as_ref().is_some_and(|a| cx.bots.is_bot(a)) {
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
        List::of(tab, &demo::snapshot(), &demo::context(), &Filter::All)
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
        assert_eq!(barra.subtitle, "demo/bandeja#15 · beto-demo");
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

        let tickets = List::of(Tab::Tickets, &s, &demo::context(), &Filter::All);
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
        assert_eq!(cache.subtitle, "demo/motor#9 · ana-demo · feat/cache-disco");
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
            vec![
                "GitHub",
                "Bot",
                "Revisión pedida",
                "CI en curso",
                "dependencies"
            ]
        );
    }

    #[test]
    fn pull_request_without_author_or_checks_still_has_a_row() {
        let mut s = demo::snapshot();
        for pr in &mut s.pull_requests {
            pr.author = None;
            pr.checks = None;
        }

        let prs = List::of(Tab::PullRequests, &s, &demo::context(), &Filter::All);
        let draft = row(&prs, "Modo oscuro");
        assert_eq!(
            draft.subtitle,
            "demo/bandeja#41 · sin autor · feat/modo-oscuro"
        );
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
        assert_eq!(
            jugable.subtitle,
            "demo/bandeja · Milestone · vence 20 dic · 3 de 7"
        );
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
        assert_eq!(
            ideas.subtitle,
            "demo/motor · Milestone · sin fecha · sin tickets"
        );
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
        s.groupings[0].project = None;

        for (kind, name) in kinds {
            s.groupings[0].kind = kind;
            let groupings = List::of(Tab::Groupings, &s, &demo::context(), &Filter::All);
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
            "demo/motor · pull_request · ana-demo · 8 dic · intento 2"
        );
        assert_eq!(chips(failed), vec!["GitHub", "-Falló"]);

        let release = row(&checks, "Release · main");
        assert_eq!(
            release.subtitle,
            "demo/motor · workflow_dispatch · carla-demo · 4 dic"
        );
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

        let checks = List::of(Tab::Checks, &s, &demo::context(), &Filter::All);
        assert_eq!(
            checks.rows[0].subtitle,
            "demo/bandeja · pull_request · sin autor · 8 dic"
        );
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
        assert_eq!(secret.subtitle, "demo/bandeja · Secreto · creada 7 dic");
        assert_eq!(chips(secret), vec!["GitHub", "-Activo"]);

        let code = row(&alerts, "demo/ruta-sin-validar · CodeQL");
        assert_eq!(code.subtitle, "demo/bandeja · Código · creada 6 dic");
        assert_eq!(chips(code), vec!["GitHub", "-Crítica"]);

        let dependency = row(&alerts, "parser-demo · GHSA-d3m0-0001-0001");
        assert_eq!(
            dependency.subtitle,
            "demo/bandeja · Dependencia · creada 7 dic"
        );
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

        let alerts = List::of(Tab::Security, &s, &demo::context(), &Filter::All);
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

        let alerts = List::of(Tab::Security, &s, &demo::context(), &Filter::All);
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
            .map(|&tab| List::of(tab, &s, &demo::context(), &Filter::All).empty)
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
        let counts: Vec<usize> = Tab::ALL
            .iter()
            .map(|&tab| count(tab, &s, &Filter::All, &Arrangement::default()))
            .collect();

        assert_eq!(counts, vec![13, 6, 7, 5, 4]);
        for tab in Tab::ALL {
            assert_eq!(
                count(tab, &s, &Filter::All, &Arrangement::default()),
                list(tab).rows.len(),
                "{tab:?}"
            );
        }
        assert_eq!(
            count(
                Tab::Tickets,
                &Snapshot::default(),
                &Filter::All,
                &Arrangement::default()
            ),
            0
        );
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
    fn chosen_index_is_the_place_of_the_marked_row() {
        let prs = list(Tab::PullRequests);
        let last = prs.rows.len() - 1;
        let id = prs.rows[last].id.clone();

        assert_eq!(prs.with_chosen(Some(&id)).chosen_index(), Some(last));
    }

    #[test]
    fn chosen_index_is_none_without_a_marked_row() {
        let tickets = list(Tab::Tickets);
        let pr = row(&list(Tab::PullRequests), "Modo oscuro").id.clone();

        assert_eq!(tickets.clone().chosen_index(), None);
        assert_eq!(tickets.with_chosen(Some(&pr)).chosen_index(), None);
    }

    #[test]
    fn unknown_service_keeps_its_name() {
        assert_eq!(service_name(&ServiceId::new("plane")), "plane");
        assert_eq!(service_name(&ServiceId::new("github")), "GitHub");
        assert_eq!(service_name(&ServiceId::new("jira")), "Jira");
    }

    // --- Te necesita (#31) ---

    fn needs_you(tab: Tab) -> List {
        List::of(tab, &demo::snapshot(), &demo::context(), &Filter::NeedsYou)
    }

    #[test]
    fn needs_you_tickets_are_mine_in_progress_with_the_reason_first() {
        let tickets = needs_you(Tab::Tickets);

        assert_eq!(titles(&tickets), vec!["Exportar a CSV"]);
        assert_eq!(
            chips(&tickets.rows[0]),
            vec![
                "!Tuyo, en curso",
                "Jira",
                "En curso",
                "[Sprint 7]",
                "[Exportar reportes]",
                "[1.2]"
            ]
        );
        // Míos pero pendientes: no entran.
        assert!(!titles(&tickets).contains(&"Modo oscuro"));
        assert!(!titles(&tickets).contains(&"Caché en disco"));
    }

    #[test]
    fn needs_you_pull_requests_carry_each_reason() {
        let prs = needs_you(Tab::PullRequests);

        assert_eq!(
            titles(&prs),
            vec![
                "Actualizar las acciones de CI",
                "Barra de bloques en el detalle",
                "Caché en disco",
                "Atajos con Ctrl en las pestañas",
            ]
        );
        assert_eq!(
            chips(row(&prs, "Actualizar las acciones de CI")),
            vec![
                "!Te piden revisión",
                "GitHub",
                "Bot",
                "Revisión pedida",
                "CI en curso",
                "dependencies"
            ]
        );
        assert_eq!(
            chips(row(&prs, "Caché en disco"))[0],
            "!Tu CI falló",
            "mío con CI fallido, aunque la revisión se pidió a otra"
        );
        assert_eq!(
            chips(row(&prs, "Atajos con Ctrl en las pestañas"))[0],
            "!Te piden cambios"
        );
        // Mío, borrador con CI ok; y el bot por tipo, aprobado.
        assert!(!titles(&prs).contains(&"Modo oscuro"));
        assert!(!titles(&prs).contains(&"Actualizar parser-demo a 2.1.0"));
    }

    // --- Alertas nuevas y vistas (#74) ---

    #[test]
    fn needs_you_alerts_are_the_open_ones_not_seen() {
        // Sin nada visto, como el primer arranque: todas las abiertas, sin
        // importar cuándo se crearon.
        let alerts = needs_you(Tab::Security);

        assert_eq!(
            titles(&alerts),
            vec![
                "Token de prueba de demo",
                "demo/ruta-sin-validar · CodeQL",
                "parser-demo · GHSA-d3m0-0001-0001",
                "util-demo · GHSA-d3m0-0003-0003",
            ]
        );
        assert_eq!(
            chips(&alerts.rows[0]),
            vec!["!Alerta nueva", "GitHub", "-Activo"]
        );
        // La seguridad de demo/motor sigue sin permiso: el aviso queda.
        assert_eq!(
            alerts.notices,
            vec!["No disponible en demo/motor: sin permiso."]
        );
    }

    /// El id de la alerta del demo con `title`.
    fn alert_id(s: &Snapshot, title: &str) -> ItemRef {
        s.alerts
            .iter()
            .find(|a| a.title == title)
            .expect("la alerta existe")
            .id
            .clone()
    }

    /// La lista de Seguridad con `filter` y `arrangement`, con `chosen`
    /// elegida.
    fn security(
        s: &Snapshot,
        filter: &Filter,
        arrangement: &Arrangement,
        chosen: Option<&ItemRef>,
    ) -> List {
        List::arranged(
            Tab::Security,
            s,
            &demo::context(),
            filter,
            arrangement,
            false,
            chosen,
        )
    }

    #[test]
    fn the_alert_you_open_stays_chosen_without_its_chip_and_the_counts_drop() {
        let s = demo::snapshot();
        let token = alert_id(&s, "Token de prueba de demo");
        let mut arrangement = Arrangement::default();
        assert_eq!(needs::count(&s, &arrangement), 9);

        assert!(choose(Tab::Security, &s, &mut arrangement, &token));

        let list = security(&s, &Filter::NeedsYou, &arrangement, Some(&token));
        assert_eq!(list.rows.len(), 4, "no se va bajo el cursor");
        assert_eq!(list.chosen_index(), Some(0));
        assert_eq!(chips(&list.rows[0]), vec!["GitHub", "-Activo"]);
        assert_eq!(count(Tab::Security, &s, &Filter::NeedsYou, &arrangement), 3);
        assert_eq!(needs::count(&s, &arrangement), 8);
        // En "Todo" la retenida cuenta como cualquier abierta.
        assert_eq!(count(Tab::Security, &s, &Filter::All, &arrangement), 4);
    }

    #[test]
    fn choosing_another_alert_leaves_the_seen_one_out_of_needs_you() {
        let s = demo::snapshot();
        let token = alert_id(&s, "Token de prueba de demo");
        let codeql = alert_id(&s, "demo/ruta-sin-validar · CodeQL");
        let mut arrangement = Arrangement::default();
        choose(Tab::Security, &s, &mut arrangement, &token);

        // ↓ en "Te necesita": la siguiente, y la vista se va.
        assert!(choose(Tab::Security, &s, &mut arrangement, &codeql));

        let list = security(&s, &Filter::NeedsYou, &arrangement, Some(&codeql));
        assert_eq!(
            titles(&list),
            vec![
                "demo/ruta-sin-validar · CodeQL",
                "parser-demo · GHSA-d3m0-0001-0001",
                "util-demo · GHSA-d3m0-0003-0003",
            ]
        );
        assert_eq!(needs::count(&s, &arrangement), 7);
        // En "Todo" sigue, sin motivo: ahí ninguna fila lleva chip de motivo.
        let all = security(&s, &Filter::All, &arrangement, Some(&codeql));
        assert_eq!(all.rows.len(), 4);
        assert_eq!(
            chips(row(&all, "Token de prueba de demo")),
            vec!["GitHub", "-Activo"]
        );
    }

    #[test]
    fn the_held_alert_leaves_needs_you_once_it_is_not_the_chosen_one() {
        // Cerrar Seguridad olvida su elegida sin pasar por choose: la
        // retenida no puede quedar pegada (revisión de #74).
        let s = demo::snapshot();
        let token = alert_id(&s, "Token de prueba de demo");
        let mut arrangement = Arrangement::default();
        choose(Tab::Security, &s, &mut arrangement, &token);

        let list = security(&s, &Filter::NeedsYou, &arrangement, None);

        assert!(!titles(&list).contains(&"Token de prueba de demo"));
        assert_eq!(
            list.rows.len(),
            count(Tab::Security, &s, &Filter::NeedsYou, &arrangement)
        );
        assert!(list.chosen_index().is_none());
    }

    #[test]
    fn choosing_outside_security_marks_nothing() {
        let s = demo::snapshot();
        let token = alert_id(&s, "Token de prueba de demo");
        let mut arrangement = Arrangement::default();

        assert!(!choose(
            Tab::Tickets,
            &s,
            &mut arrangement,
            &s.tickets[0].id
        ));
        // Un id de alerta que llega con otra pestaña tampoco.
        assert!(!choose(Tab::Tickets, &s, &mut arrangement, &token));
        // Ni uno que no está en los datos.
        let gone = ItemRef::new(ServiceId::new("github"), "fuera/dependabot/9");
        assert!(!choose(Tab::Security, &s, &mut arrangement, &gone));

        assert!(arrangement.seen().is_empty());
        assert_eq!(needs::count(&s, &arrangement), 9);
    }

    #[test]
    fn needs_you_has_no_groupings_nor_checks_and_says_why() {
        let groupings = needs_you(Tab::Groupings);
        let checks = needs_you(Tab::Checks);

        assert!(groupings.rows.is_empty());
        assert_eq!(
            groupings.empty,
            Some("Las agrupaciones no entran en Te necesita.")
        );
        assert!(checks.rows.is_empty());
        assert_eq!(
            checks.empty,
            Some("La CI no entra en Te necesita: tu PR con CI fallido sale en PRs.")
        );
    }

    #[test]
    fn needs_you_hides_notices_of_tabs_it_does_not_use() {
        let mut s = demo::snapshot();
        s.unavailable.push(Unavailable {
            capability: Capability::Checks,
            project: ItemRef::new(ServiceId::new("github"), "demo/bandeja"),
            reason: Reason::NotEnabled,
        });

        let all = List::of(Tab::Checks, &s, &demo::context(), &Filter::All);
        let mine = List::of(Tab::Checks, &s, &demo::context(), &Filter::NeedsYou);
        assert_eq!(all.notices.len(), 1);
        assert!(mine.notices.is_empty());
        assert!(mine.empty.is_some());
    }

    #[test]
    fn needs_you_empty_tabs_say_so() {
        let s = Snapshot::default();
        let empty: Vec<Option<&str>> = Tab::ALL
            .iter()
            .map(|&tab| List::of(tab, &s, &demo::context(), &Filter::NeedsYou).empty)
            .collect();

        assert_eq!(
            empty,
            vec![
                Some("Ningún ticket te necesita."),
                Some("Ningún PR te necesita."),
                Some("Las agrupaciones no entran en Te necesita."),
                Some("La CI no entra en Te necesita: tu PR con CI fallido sale en PRs."),
                Some("No hay alertas nuevas."),
            ]
        );
    }

    #[test]
    fn needs_you_count_matches_its_rows() {
        let s = demo::snapshot();
        let counts: Vec<usize> = Tab::ALL
            .iter()
            .map(|&tab| count(tab, &s, &Filter::NeedsYou, &Arrangement::default()))
            .collect();

        assert_eq!(counts, vec![1, 4, 0, 0, 4]);
        for tab in Tab::ALL {
            assert_eq!(
                count(tab, &s, &Filter::NeedsYou, &Arrangement::default()),
                needs_you(tab).rows.len(),
                "{tab:?}"
            );
        }
    }

    #[test]
    fn all_has_no_reason_chips() {
        for tab in Tab::ALL {
            let any_warn_reason = list(tab).rows.iter().any(|r| {
                r.chips
                    .iter()
                    .any(|c| c.text == "Te piden revisión" || c.text == "Alerta nueva")
            });
            assert!(!any_warn_reason, "{tab:?}");
        }
    }

    // --- Alcance (#63) ---

    fn github(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("github"), id)
    }

    /// El filtro de la vista demo `name`.
    fn view(name: &str) -> Filter {
        let projects = demo::views()
            .into_iter()
            .find(|v| v.name == name)
            .expect("la vista existe en el demo")
            .projects;
        Filter::Projects(projects)
    }

    fn project(id: &str) -> Filter {
        Filter::Projects(vec![github(id)])
    }

    fn scoped(tab: Tab, filter: &Filter) -> List {
        List::of(tab, &demo::snapshot(), &demo::context(), filter)
    }

    fn counts(filter: &Filter) -> Vec<usize> {
        Tab::ALL
            .iter()
            .map(|&tab| count(tab, &demo::snapshot(), filter, &Arrangement::default()))
            .collect()
    }

    #[test]
    fn motor_view_shows_only_its_two_repos() {
        let motor = view("Motor");

        assert_eq!(
            titles(&scoped(Tab::Tickets, &motor)),
            vec![
                "Barra de bloques en el detalle",
                "Caché en disco",
                "Modo oscuro",
                "Plegar el panel de vistas",
                "Guardar el ancho de los paneles",
                "Medir la memoria en reposo",
                "Ícono en la bandeja del sistema",
                "Reintentos con espera",
            ]
        );
        assert_eq!(
            titles(&scoped(Tab::Groupings, &motor)),
            vec!["Bandeja jugable", "Ideas sueltas", "Primer motor"]
        );
        assert_eq!(counts(&motor), vec![8, 6, 3, 5, 4]);
    }

    #[test]
    fn producto_view_mixes_github_and_jira_without_motor() {
        let producto = view("Producto");

        assert_eq!(
            titles(&scoped(Tab::PullRequests, &producto)),
            vec![
                "Barra de bloques en el detalle",
                "Atajos con Ctrl en las pestañas",
                "Modo oscuro",
            ]
        );
        assert_eq!(counts(&producto), vec![10, 3, 3, 2, 4]);
    }

    #[test]
    fn one_project_shows_only_its_pieces() {
        let motor = project("demo/motor");

        assert_eq!(
            titles(&scoped(Tab::Tickets, &motor)),
            vec![
                "Caché en disco",
                "Medir la memoria en reposo",
                "Reintentos con espera"
            ]
        );
        assert_eq!(
            titles(&scoped(Tab::Checks, &motor)),
            vec![
                "CI · feat/cache-disco",
                "CI · deps/acciones-ci",
                "Release · main"
            ]
        );
        assert_eq!(counts(&motor), vec![3, 3, 2, 3, 0]);
    }

    #[test]
    fn grouping_without_project_shows_only_in_all() {
        // Producto tiene DEMO, pero los sprints cuelgan de un board.
        let producto = titles(&scoped(Tab::Groupings, &view("Producto")))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(
            producto,
            vec!["Bandeja jugable", "1.2", "Exportar reportes"]
        );
        assert!(titles(&list(Tab::Groupings)).contains(&"Sprint 7"));
        assert!(titles(&list(Tab::Groupings)).contains(&"Sprint 8"));
    }

    #[test]
    fn empty_view_shows_the_empty_text_not_every_row() {
        let ideas = view("Ideas");
        assert_eq!(ideas, Filter::Projects(Vec::new()));

        for tab in Tab::ALL {
            let list = scoped(tab, &ideas);
            assert!(list.rows.is_empty(), "{tab:?}");
            assert!(list.notices.is_empty(), "{tab:?}");
            assert_eq!(
                list.empty,
                List::of(tab, &Snapshot::default(), &demo::context(), &Filter::All).empty
            );
        }
        assert_eq!(counts(&ideas), vec![0, 0, 0, 0, 0]);
    }

    #[test]
    fn project_outside_the_snapshot_or_in_another_service_shows_nothing() {
        let other = project("demo/otro");
        let same_id_in_jira =
            Filter::Projects(vec![ItemRef::new(ServiceId::new("jira"), "demo/motor")]);

        assert_eq!(counts(&other), vec![0, 0, 0, 0, 0]);
        assert_eq!(counts(&same_id_in_jira), vec![0, 0, 0, 0, 0]);
        assert!(scoped(Tab::Security, &other).notices.is_empty());
    }

    #[test]
    fn counts_are_the_rows_in_every_scope() {
        let scopes = [
            Filter::All,
            Filter::NeedsYou,
            view("Producto"),
            view("Motor"),
            view("Ideas"),
            project("demo/bandeja"),
            project("demo/motor"),
        ];
        for filter in &scopes {
            for tab in Tab::ALL {
                assert_eq!(
                    count(tab, &demo::snapshot(), filter, &Arrangement::default()),
                    scoped(tab, filter).rows.len(),
                    "{filter:?} {tab:?}"
                );
            }
        }
    }

    #[test]
    fn notices_follow_the_scope() {
        let motor_notice = vec!["No disponible en demo/motor: sin permiso.".to_owned()];

        assert_eq!(scoped(Tab::Security, &view("Motor")).notices, motor_notice);
        assert_eq!(
            scoped(Tab::Security, &project("demo/motor")).notices,
            motor_notice
        );
        assert!(scoped(Tab::Security, &view("Producto")).notices.is_empty());
        assert!(
            scoped(Tab::Security, &project("demo/bandeja"))
                .notices
                .is_empty()
        );
    }

    #[test]
    fn project_with_only_a_notice_has_no_empty_text() {
        let security = scoped(Tab::Security, &project("demo/motor"));

        assert!(security.rows.is_empty());
        assert_eq!(security.empty, None);
    }

    // --- Subtítulos con proyecto (#63) ---

    fn subtitle(list: &List, title: &str) -> String {
        row(list, title).subtitle.clone()
    }

    #[test]
    fn view_with_two_projects_names_the_project_of_each_row() {
        let motor = view("Motor");

        assert_eq!(
            subtitle(&scoped(Tab::PullRequests, &motor), "Caché en disco"),
            "demo/motor#9 · ana-demo · feat/cache-disco"
        );
        assert_eq!(
            subtitle(&scoped(Tab::Tickets, &motor), "Modo oscuro"),
            "demo/bandeja#16 · ana-demo"
        );
        assert_eq!(
            subtitle(&scoped(Tab::Security, &motor), "Token de prueba de demo"),
            "demo/bandeja · Secreto · creada 7 dic"
        );
    }

    #[test]
    fn one_project_rows_do_not_name_it() {
        let motor = project("demo/motor");

        assert_eq!(
            subtitle(&scoped(Tab::Tickets, &motor), "Caché en disco"),
            "#4 · ana-demo"
        );
        assert_eq!(
            subtitle(&scoped(Tab::PullRequests, &motor), "Caché en disco"),
            "#9 · ana-demo · feat/cache-disco"
        );
        assert_eq!(
            subtitle(&scoped(Tab::Groupings, &motor), "Ideas sueltas"),
            "Milestone · sin fecha · sin tickets"
        );
        assert_eq!(
            subtitle(&scoped(Tab::Checks, &motor), "CI · feat/cache-disco"),
            "pull_request · ana-demo · 8 dic · intento 2"
        );
        let bandeja = project("demo/bandeja");
        assert_eq!(
            subtitle(&scoped(Tab::Security, &bandeja), "Token de prueba de demo"),
            "Secreto · creada 7 dic"
        );
    }

    #[test]
    fn needs_you_names_the_project_too() {
        assert_eq!(
            subtitle(&needs_you(Tab::PullRequests), "Caché en disco"),
            "demo/motor#9 · ana-demo · feat/cache-disco"
        );
    }

    #[test]
    fn jira_key_and_sprint_do_not_repeat_a_project() {
        // DEMO-11 ya nombra su proyecto; un sprint no tiene.
        let producto = view("Producto");

        assert_eq!(
            subtitle(&list(Tab::Tickets), "Exportar a CSV"),
            "DEMO-11 · Ana Demo · 1 hijo"
        );
        assert_eq!(
            subtitle(&scoped(Tab::Tickets, &producto), "Exportar a CSV"),
            "DEMO-11 · Ana Demo · 1 hijo"
        );
        assert_eq!(
            subtitle(&scoped(Tab::Groupings, &producto), "1.2"),
            "DEMO · Versión · vence 28 dic · 1 de 2"
        );
        assert_eq!(
            subtitle(&list(Tab::Groupings), "Sprint 7"),
            "Sprint · vence 17 dic · 1 de 3"
        );
    }

    // --- Bots ---

    #[test]
    fn bot_chip_follows_the_list() {
        let prs = list(Tab::PullRequests);
        assert!(chips(row(&prs, "Actualizar las acciones de CI")).contains(&"Bot".to_owned()));

        // Sin la lista, deps-demo es una persona; el bot por tipo sigue.
        let without = List::of(
            Tab::PullRequests,
            &demo::snapshot(),
            &Context::new(demo::now()),
            &Filter::All,
        );
        assert!(!chips(row(&without, "Actualizar las acciones de CI")).contains(&"Bot".to_owned()));
        assert!(chips(row(&without, "Actualizar parser-demo a 2.1.0")).contains(&"Bot".to_owned()));
        assert!(!chips(row(&without, "Caché en disco")).contains(&"Bot".to_owned()));
    }

    // --- Orden manual y archivado (#35) ---

    fn arranged(tab: Tab, filter: &Filter, arrangement: &Arrangement, show: bool) -> List {
        List::arranged(
            tab,
            &demo::snapshot(),
            &demo::context(),
            filter,
            arrangement,
            show,
            None,
        )
    }

    /// Archiva la fila `title` de Tickets con el reloj del demo.
    fn archive_ticket(arrangement: &mut Arrangement, title: &str) -> ItemRef {
        let id = row(&list(Tab::Tickets), title).id.clone();
        assert!(toggle_archive(
            Tab::Tickets,
            &demo::snapshot(),
            demo::now(),
            arrangement,
            &id
        ));
        id
    }

    #[test]
    fn arranged_without_anything_is_the_plain_list() {
        for tab in Tab::ALL {
            for filter in [Filter::All, Filter::NeedsYou, view("Motor")] {
                assert_eq!(
                    arranged(tab, &filter, &Arrangement::default(), true),
                    scoped(tab, &filter),
                    "{tab:?} {filter:?}"
                );
            }
        }
    }

    #[test]
    fn an_archived_ticket_leaves_the_rows_and_the_counts() {
        let mut arrangement = Arrangement::default();
        archive_ticket(&mut arrangement, "Caché en disco");
        let s = demo::snapshot();

        let tickets = arranged(Tab::Tickets, &Filter::All, &arrangement, false);

        assert!(!titles(&tickets).contains(&"Caché en disco"));
        assert_eq!(tickets.rows.len(), 12);
        assert_eq!(tickets.archived, 1);
        assert_eq!(count(Tab::Tickets, &s, &Filter::All, &arrangement), 12);
        // La vista Motor también lo esconde; Producto no lo tenía.
        assert_eq!(
            arranged(Tab::Tickets, &view("Motor"), &arrangement, false).archived,
            1
        );
        assert_eq!(
            arranged(Tab::Tickets, &view("Producto"), &arrangement, false).archived,
            0
        );
    }

    #[test]
    fn with_the_line_open_the_archived_go_last_and_marked() {
        let mut arrangement = Arrangement::default();
        archive_ticket(&mut arrangement, "Caché en disco");
        archive_ticket(&mut arrangement, "Exportar a CSV");

        let tickets = arranged(Tab::Tickets, &Filter::All, &arrangement, true);

        let last: Vec<(&str, bool)> = tickets.rows[11..]
            .iter()
            .map(|r| (r.title.as_str(), r.archived))
            .collect();
        assert_eq!(last, [("Exportar a CSV", true), ("Caché en disco", true)]);
        assert!(tickets.rows[..11].iter().all(|r| !r.archived));
        assert_eq!(tickets.archived, 2);
    }

    #[test]
    fn an_archived_piece_comes_back_with_later_activity_and_not_with_earlier() {
        let mut arrangement = Arrangement::default();
        let id = archive_ticket(&mut arrangement, "Caché en disco");
        let cx = demo::context();
        let mut s = demo::snapshot();
        let i = s.tickets.iter().position(|t| t.id == id).unwrap();

        // Actividad anterior al archivado: sigue escondido.
        s.tickets[i].updated_at = Timestamp::from_unix_seconds(cx.now.unix_seconds() - 60);
        let before = List::arranged(
            Tab::Tickets,
            &s,
            &cx,
            &Filter::All,
            &arrangement,
            false,
            None,
        );
        // Justo en la marca: sigue escondido.
        s.tickets[i].updated_at = cx.now;
        let same = List::arranged(
            Tab::Tickets,
            &s,
            &cx,
            &Filter::All,
            &arrangement,
            false,
            None,
        );
        // Un segundo después: vuelve.
        s.tickets[i].updated_at = Timestamp::from_unix_seconds(cx.now.unix_seconds() + 1);
        let after = List::arranged(
            Tab::Tickets,
            &s,
            &cx,
            &Filter::All,
            &arrangement,
            false,
            None,
        );

        assert!(!titles(&before).contains(&"Caché en disco"));
        assert!(!titles(&same).contains(&"Caché en disco"));
        assert!(titles(&after).contains(&"Caché en disco"));
        assert_eq!(after.archived, 0);
    }

    #[test]
    fn with_every_row_archived_the_line_shows_and_not_the_empty_text() {
        let mut arrangement = Arrangement::default();
        let jira = Filter::Projects(vec![ItemRef::new(ServiceId::new("jira"), "DEMO")]);
        let titles_of_jira = titles(&scoped(Tab::Tickets, &jira))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for title in &titles_of_jira {
            archive_ticket(&mut arrangement, title);
        }

        let tickets = arranged(Tab::Tickets, &jira, &arrangement, false);

        assert!(tickets.rows.is_empty());
        assert_eq!(tickets.archived, titles_of_jira.len());
        assert_eq!(tickets.empty, None);
    }

    #[test]
    fn the_line_text_counts_the_archived() {
        let mut arrangement = Arrangement::default();
        assert_eq!(
            arranged(Tab::Tickets, &Filter::All, &arrangement, false).archived_text(),
            None
        );

        archive_ticket(&mut arrangement, "Caché en disco");
        assert_eq!(
            arranged(Tab::Tickets, &Filter::All, &arrangement, false)
                .archived_text()
                .as_deref(),
            Some("1 archivado")
        );

        archive_ticket(&mut arrangement, "Modo oscuro");
        assert_eq!(
            arranged(Tab::Tickets, &Filter::All, &arrangement, true)
                .archived_text()
                .as_deref(),
            Some("2 archivados")
        );
    }

    #[test]
    fn groupings_and_security_do_not_archive() {
        let mut arrangement = Arrangement::default();
        let (s, cx) = (demo::snapshot(), demo::context());

        for tab in [Tab::Groupings, Tab::Security] {
            let id = list(tab).rows[0].id.clone();
            assert!(
                !toggle_archive(tab, &s, cx.now, &mut arrangement, &id),
                "{tab:?}"
            );
            assert_eq!(
                archive_button(tab, &id, &s, cx.now, &arrangement),
                None,
                "{tab:?}"
            );
        }
        assert_eq!(arrangement, Arrangement::default());
    }

    #[test]
    fn toggle_archive_archives_and_then_unarchives() {
        let mut arrangement = Arrangement::default();
        let id = archive_ticket(&mut arrangement, "Caché en disco");
        let (s, cx) = (demo::snapshot(), demo::context());

        assert!(toggle_archive(
            Tab::Tickets,
            &s,
            cx.now,
            &mut arrangement,
            &id
        ));

        assert_eq!(arrangement, Arrangement::default());
        let missing = ItemRef::new(ServiceId::new("github"), "demo/otro#1");
        assert!(!toggle_archive(
            Tab::Tickets,
            &s,
            cx.now,
            &mut arrangement,
            &missing
        ));
    }

    #[test]
    fn moving_in_a_view_moves_in_all() {
        // En Motor, "Plegar el panel de vistas" está debajo de "Modo oscuro".
        // En Todo, entre los dos está "Encabezados del CSV", que Motor no ve.
        let mut arrangement = Arrangement::default();
        let (s, cx) = (demo::snapshot(), demo::context());
        let plegar = row(&list(Tab::Tickets), "Plegar el panel de vistas")
            .id
            .clone();

        assert!(shift(
            Tab::Tickets,
            &s,
            &cx,
            &view("Motor"),
            &mut arrangement,
            &plegar,
            Shift::Up
        ));

        assert_eq!(
            titles(&arranged(Tab::Tickets, &view("Motor"), &arrangement, false))[2..4],
            ["Plegar el panel de vistas", "Modo oscuro"]
        );
        assert_eq!(
            titles(&arranged(Tab::Tickets, &Filter::All, &arrangement, false))[2..6],
            [
                "Caché en disco",
                "Plegar el panel de vistas",
                "Modo oscuro",
                "Encabezados del CSV"
            ]
        );
    }

    #[test]
    fn moving_down_and_the_order_shows_in_needs_you() {
        let mut arrangement = Arrangement::default();
        let (s, cx) = (demo::snapshot(), demo::context());
        let needs = arranged(Tab::PullRequests, &Filter::NeedsYou, &arrangement, false);
        let first = needs.rows[0].id.clone();
        let second_title = needs.rows[1].title.clone();

        assert!(shift(
            Tab::PullRequests,
            &s,
            &cx,
            &Filter::NeedsYou,
            &mut arrangement,
            &first,
            Shift::Down
        ));

        let needs = arranged(Tab::PullRequests, &Filter::NeedsYou, &arrangement, false);
        assert_eq!(needs.rows[0].title, second_title);
        assert_eq!(needs.rows[1].id, first);
    }

    #[test]
    fn shifting_at_the_edge_or_an_archived_row_does_nothing() {
        let mut arrangement = Arrangement::default();
        let (s, cx) = (demo::snapshot(), demo::context());
        let rows = list(Tab::Tickets).rows;
        let (first, last) = (rows[0].id.clone(), rows[12].id.clone());

        assert!(!shift(
            Tab::Tickets,
            &s,
            &cx,
            &Filter::All,
            &mut arrangement,
            &first,
            Shift::Up
        ));
        assert!(!shift(
            Tab::Tickets,
            &s,
            &cx,
            &Filter::All,
            &mut arrangement,
            &last,
            Shift::Down
        ));
        let archived = archive_ticket(&mut arrangement, "Caché en disco");
        let before = arrangement.clone();
        assert!(!shift(
            Tab::Tickets,
            &s,
            &cx,
            &Filter::All,
            &mut arrangement,
            &archived,
            Shift::Up
        ));
        assert_eq!(arrangement, before);
    }

    #[test]
    fn the_archive_button_says_archive_or_unarchive() {
        let mut arrangement = Arrangement::default();
        let (s, cx) = (demo::snapshot(), demo::context());
        let csv = row(&list(Tab::Tickets), "Exportar a CSV").id.clone();

        assert_eq!(
            archive_button(Tab::Tickets, &csv, &s, cx.now, &arrangement),
            Some(Archive::Visible)
        );

        archive_ticket(&mut arrangement, "Exportar a CSV");
        assert_eq!(
            archive_button(Tab::Tickets, &csv, &s, cx.now, &arrangement),
            Some(Archive::Hidden {
                note: "Archivado el 8 dic. Vuelve si tiene actividad nueva.".to_owned()
            })
        );

        // Una agrupación no se archiva, y un id que no está tampoco.
        let grouping = list(Tab::Groupings).rows[0].id.clone();
        assert_eq!(
            archive_button(Tab::Groupings, &grouping, &s, cx.now, &arrangement),
            None
        );
        let gone = ItemRef::new(ServiceId::new("github"), "fuera#1");
        assert_eq!(
            archive_button(Tab::Tickets, &gone, &s, cx.now, &arrangement),
            None
        );
    }
}
