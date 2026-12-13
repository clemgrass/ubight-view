//! El detalle de la fila elegida, en el panel derecho (requisitos, "La
//! bandeja"). En un ticket o un PR muestra cada agrupación con su barra y
//! cuánto sube su % si se cierra (#30).
//!
//! Todo llega como texto listo para dibujar: la UI no decide nada (0017) y lo
//! que viene de un servicio se muestra tal cual, sin HTML (AGENTS.md, "Token").

use domain::{
    Block, Check, Grouping, GroupingStatus, ItemRef, Progress, PullRequest, SecurityAlert,
    ServiceId, Ticket, Timestamp, WebUrl, block, blocks, rise,
};

use crate::arrange::Arrangement;
use crate::list::{
    Bar, Chip, SEPARATOR, Tone, alert_chips, alert_kind_name, alerts, check_chip, checks, chip,
    groupings, kind_name, names, pull_request_state_chips, pull_requests, service_name,
    ticket_status, tickets,
};
use crate::tabs::Tab;
use crate::{Context, Filter, Snapshot, dates, needs};

/// Un campo del detalle: etiqueta y valor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub label: String,
    pub value: String,
}

/// Una agrupación en el detalle: su barra y, en un ticket o un PR, cuánto
/// sube.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupingBox {
    /// El tipo y el nombre: "Milestone Bandeja jugable".
    pub label: String,
    pub bar: Bar,
    /// "3 de 7 tickets cerrados".
    pub tally: String,
    /// "Si se cierra, Bandeja jugable sube de 43% a 57%.". Falta si lo
    /// elegido no cierra ningún ticket abierto de la agrupación.
    pub rise: Option<String>,
}

/// Un ticket abierto de "Lo que falta", con su bloque de la barra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub title: String,
    pub key: String,
    pub block: Block,
}

/// El detalle de una pieza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    /// La línea de arriba: servicio, clave y algo más según la pieza.
    pub header: String,
    pub title: String,
    /// El % grande: solo en una agrupación con tickets.
    pub percent: Option<u8>,
    pub chips: Vec<Chip>,
    /// Una frase bajo los chips. Solo en una agrupación.
    pub note: Option<&'static str>,
    pub fields: Vec<Field>,
    pub groupings: Vec<GroupingBox>,
    /// "Lo que falta": solo en una agrupación.
    pub pending: Vec<Pending>,
    /// El botón para abrir la pieza en su servicio. Falta si la pieza no
    /// trae URL o si su URL no pasa `WebUrl::parse` con los hosts de su
    /// servicio (#65).
    pub link: Option<Link>,
}

/// El botón "Abrir en GitHub" y la URL que abre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// "Abrir en GitHub" o "Abrir en Jira".
    pub label: String,
    /// La URL del dato del servicio, validada. Nunca se arma con texto de la
    /// persona.
    pub url: WebUrl,
}

impl Detail {
    /// El detalle de `id`, buscado entre las piezas que muestra la lista de
    /// `tab` con `filter`. `None` si no está: por ejemplo, si un refresco lo
    /// sacó o lo cerró, o si no cumple "Te necesita". El reloj de `cx` fija
    /// el año de las fechas.
    ///
    /// Si la pieza te necesita, el primer campo dice por qué, con cualquier
    /// filtro.
    ///
    /// Es sin estado: ninguna alerta está vista.
    pub fn of(
        tab: Tab,
        id: &ItemRef,
        snapshot: &Snapshot,
        cx: &Context,
        filter: &Filter,
    ) -> Option<Self> {
        Self::arranged(tab, id, snapshot, cx, filter, &Arrangement::default())
    }

    /// Como `of`, con las alertas vistas y la retenida de `arrangement`
    /// (#74). Con el filtro "Te necesita", la retenida sigue con detalle,
    /// pero sin el campo "Te necesita": ya está vista.
    pub fn arranged(
        tab: Tab,
        id: &ItemRef,
        snapshot: &Snapshot,
        cx: &Context,
        filter: &Filter,
        arrangement: &Arrangement,
    ) -> Option<Self> {
        let s = snapshot;
        let now = cx.now;
        let (mut detail, needs, url) = match tab {
            Tab::Tickets => tickets(s, filter).find(|t| &t.id == id).map(|t| {
                (
                    ticket(s, t, now),
                    needs::of_ticket(s, t),
                    Some(t.url.as_str()),
                )
            })?,
            Tab::PullRequests => pull_requests(s, filter).find(|p| &p.id == id).map(|p| {
                (
                    pull_request(s, p, cx),
                    needs::of_pull_request(s, p),
                    Some(p.url.as_str()),
                )
            })?,
            Tab::Groupings => groupings(s, filter)
                .find(|g| &g.id == id)
                .map(|g| (grouping(s, g, now), Vec::new(), g.url.as_deref()))?,
            Tab::Checks => checks(s, filter)
                .find(|c| &c.id == id)
                .map(|c| (check(c, now), Vec::new(), Some(c.url.as_str())))?,
            // `id` es la elegida: la retenida tiene detalle.
            Tab::Security => alerts(s, arrangement, filter, Some(id))
                .find(|a| &a.id == id)
                .map(|a| {
                    (
                        alert(a, now),
                        needs::of_alert(arrangement, a),
                        Some(a.url.as_str()),
                    )
                })?,
        };
        if !needs.is_empty() {
            detail
                .fields
                .insert(0, field("Te necesita", needs::reasons(&needs)));
        }
        detail.link = url.and_then(|url| link(&id.service, url, cx));
        Some(detail)
    }

    /// Un detalle sin % grande, nota ni "Lo que falta".
    fn plain(header: String, title: String, chips: Vec<Chip>, fields: Vec<Field>) -> Self {
        Self {
            header,
            title,
            percent: None,
            chips,
            note: None,
            fields,
            groupings: Vec::new(),
            pending: Vec::new(),
            link: None,
        }
    }
}

/// El botón de una pieza de `service`, si su `url` pasa con los hosts de ese
/// servicio.
fn link(service: &ServiceId, url: &str, cx: &Context) -> Option<Link> {
    Some(Link {
        url: cx.web_hosts.url(service, url)?,
        label: format!("Abrir en {}", service_name(service)),
    })
}

fn field(label: impl Into<String>, value: impl Into<String>) -> Field {
    Field {
        label: label.into(),
        value: value.into(),
    }
}

/// "Estado en GitHub": el nombre original del estado en el servicio.
fn original_state(service: &ServiceId, original: &str) -> Field {
    field(format!("Estado en {}", service_name(service)), original)
}

/// Cómo se dice que algo se cierra, según la pieza.
#[derive(Clone, Copy)]
enum Closing {
    /// Un ticket se cierra.
    Ticket,
    /// Un PR cierra sus tickets con el merge.
    Merge,
}

/// Las cajas de `groupings` que están cargadas, sin repetir, con cuánto sube
/// cada una si se cierran los tickets `closing`. Una agrupación sin tickets
/// no tiene caja.
fn grouping_boxes(
    s: &Snapshot,
    groupings: &[&ItemRef],
    closing: &[ItemRef],
    how: Option<Closing>,
) -> Vec<GroupingBox> {
    let mut seen: Vec<&ItemRef> = Vec::new();
    let mut boxes = Vec::new();
    for &id in groupings {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Some(g) = s.groupings.iter().find(|g| &g.id == id) else {
            continue;
        };
        let progress = Progress::of(&g.id, &s.tickets);
        let Some(percent) = progress.percent() else {
            continue;
        };
        let rise = how.and_then(|how| {
            let up = rise(&g.id, closing, &s.tickets)?;
            Some(rise_text(
                how,
                &g.name,
                up.before.percent()?,
                up.after.percent()?,
            ))
        });
        boxes.push(GroupingBox {
            label: grouping_label(g),
            bar: Bar {
                percent,
                blocks: blocks(&g.id, &s.tickets, &s.pull_requests),
            },
            tally: tally(progress),
            rise,
        });
    }
    boxes
}

/// El tipo y el nombre: "Milestone Bandeja jugable". Si el nombre ya empieza
/// con el tipo, como "Sprint 7", va solo el nombre.
fn grouping_label(g: &Grouping) -> String {
    let kind = kind_name(g.kind);
    if g.name.to_lowercase().starts_with(&kind.to_lowercase()) {
        g.name.clone()
    } else {
        format!("{kind} {}", g.name)
    }
}

/// "Si se cierra, X sube de 43% a 57%." o, si el % no se mueve, "… sigue en
/// 1%.".
fn rise_text(how: Closing, name: &str, before: u8, after: u8) -> String {
    let when = match how {
        Closing::Ticket => "Si se cierra",
        Closing::Merge => "Con el merge",
    };
    if before == after {
        format!("{when}, {name} sigue en {before}%.")
    } else {
        format!("{when}, {name} sube de {before}% a {after}%.")
    }
}

/// "3 de 7 tickets cerrados".
fn tally(progress: Progress) -> String {
    let (closed, total) = (progress.closed(), progress.total());
    if total == 1 {
        format!("{closed} de 1 ticket cerrado")
    } else {
        format!("{closed} de {total} tickets cerrados")
    }
}

fn ticket(s: &Snapshot, t: &Ticket, now: Timestamp) -> Detail {
    let mut chips = vec![chip(ticket_status(t.state.status), Tone::Neutral)];
    chips.extend(t.labels.iter().map(|l| chip(l.clone(), Tone::Neutral)));

    let mut fields = vec![
        original_state(&t.id.service, &t.state.original),
        field(
            "Asignados",
            if t.assignees.is_empty() {
                "sin asignar".to_owned()
            } else {
                names(t.assignees.iter().map(|p| p.name.as_str()))
            },
        ),
    ];
    if let Some(parent) = t
        .parent
        .as_ref()
        .and_then(|id| s.tickets.iter().find(|p| &p.id == id))
    {
        fields.push(field(
            "Padre",
            format!("{}{SEPARATOR}{}", parent.key, parent.title),
        ));
    }
    let children: Vec<&str> = s
        .tickets
        .iter()
        .filter(|c| c.parent.as_ref() == Some(&t.id))
        .map(|c| c.key.as_str())
        .collect();
    if !children.is_empty() {
        fields.push(field("Hijos", children.join(", ")));
    }
    fields.push(field("Actualizado", dates::short(t.updated_at, now)));

    let groupings: Vec<&ItemRef> = t.groupings.iter().collect();
    Detail {
        groupings: grouping_boxes(
            s,
            &groupings,
            std::slice::from_ref(&t.id),
            Some(Closing::Ticket),
        ),
        ..Detail::plain(
            format!("{}{SEPARATOR}{}", service_name(&t.id.service), t.key),
            t.title.clone(),
            chips,
            fields,
        )
    }
}

fn pull_request(s: &Snapshot, p: &PullRequest, cx: &Context) -> Detail {
    let now = cx.now;
    let mut chips = pull_request_state_chips(p, cx);
    chips.extend(p.labels.iter().map(|l| chip(l.clone(), Tone::Neutral)));

    let linked: Vec<&Ticket> = p
        .tickets
        .iter()
        .filter_map(|id| s.tickets.iter().find(|t| &t.id == id))
        .collect();
    let mut fields = vec![field(
        "Autor",
        p.author
            .as_ref()
            .map_or("sin autor", |a| a.person.name.as_str()),
    )];
    if !p.requested_reviewers.is_empty() {
        fields.push(field(
            "Revisión pedida a",
            names(p.requested_reviewers.iter().map(|r| r.name.as_str())),
        ));
    }
    if !linked.is_empty() {
        fields.push(field(
            "Tickets",
            names(linked.iter().map(|t| t.key.as_str())),
        ));
    }
    fields.push(field("Actualizado", dates::short(p.updated_at, now)));

    // Las del PR y las de sus tickets: el % sube por los tickets.
    let groupings: Vec<&ItemRef> = p
        .groupings
        .iter()
        .chain(linked.iter().flat_map(|t| t.groupings.iter()))
        .collect();
    Detail {
        groupings: grouping_boxes(s, &groupings, &p.tickets, Some(Closing::Merge)),
        ..Detail::plain(
            [service_name(&p.id.service).as_str(), &p.key, &p.branch].join(SEPARATOR),
            p.title.clone(),
            chips,
            fields,
        )
    }
}

fn grouping(s: &Snapshot, g: &Grouping, now: Timestamp) -> Detail {
    let progress = Progress::of(&g.id, &s.tickets);
    let due = g.due.map_or("sin fecha".to_owned(), |due| {
        format!("vence {}", dates::short(due, now))
    });

    let mut chips = Vec::new();
    match progress.total() - progress.closed() {
        0 => {}
        1 => chips.push(chip("1 pendiente", Tone::Neutral)),
        n => chips.push(chip(format!("{n} pendientes"), Tone::Neutral)),
    }
    match g.status {
        GroupingStatus::Upcoming => chips.push(chip("Próxima", Tone::Neutral)),
        GroupingStatus::Closed => chips.push(chip("Cerrada", Tone::Neutral)),
        GroupingStatus::Active => {}
    }
    let fields = g
        .start
        .map(|start| vec![field("Empieza", dates::short(start, now))])
        .unwrap_or_default();

    // Lo que falta: los abiertos, primero los que tienen PR, como la barra.
    let mut pending: Vec<Pending> = s
        .tickets
        .iter()
        .filter(|t| t.groupings.contains(&g.id) && !t.state.status.is_closed())
        .map(|t| Pending {
            title: t.title.clone(),
            key: t.key.clone(),
            block: block(t, &s.pull_requests),
        })
        .collect();
    pending.sort_by_key(|p| p.block);

    Detail {
        percent: progress.percent(),
        note: Some(if progress.total() == 0 {
            "Todavía no tiene tickets."
        } else {
            "El % se calcula con los tickets cerrados sobre el total de la agrupación."
        }),
        groupings: grouping_boxes(s, &[&g.id], &[], None),
        pending,
        ..Detail::plain(
            [
                service_name(&g.id.service).as_str(),
                kind_name(g.kind),
                due.as_str(),
            ]
            .join(SEPARATOR),
            g.name.clone(),
            chips,
            fields,
        )
    }
}

fn check(c: &Check, now: Timestamp) -> Detail {
    let commit: String = c.commit.chars().take(SHORT_COMMIT).collect();
    Detail::plain(
        format!("{}{SEPARATOR}{}", service_name(&c.id.service), c.branch),
        c.name.clone(),
        vec![check_chip(c.status)],
        vec![
            field("Disparo", c.trigger.clone()),
            field(
                "Actor",
                c.actor.as_ref().map_or("sin autor", |a| a.name.as_str()),
            ),
            field("Commit", commit),
            field("Intento", c.attempt.to_string()),
            field("Actualizado", dates::short(c.updated_at, now)),
        ],
    )
}

/// Los caracteres de un SHA que se muestran, como en GitHub.
const SHORT_COMMIT: usize = 7;

fn alert(a: &SecurityAlert, now: Timestamp) -> Detail {
    Detail::plain(
        format!(
            "{}{SEPARATOR}{}",
            service_name(&a.id.service),
            alert_kind_name(a.kind)
        ),
        a.title.clone(),
        alert_chips(a),
        vec![
            original_state(&a.id.service, &a.state.original),
            field("Creada", dates::short(a.created_at, now)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use domain::{PullRequestState, ServiceId, Ticket, TicketState, TicketStatus};

    use super::*;
    use crate::demo;
    use crate::list::{List, Tone};

    fn github(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("github"), id)
    }

    fn jira(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("jira"), id)
    }

    fn detail(tab: Tab, id: &ItemRef) -> Detail {
        Detail::of(tab, id, &demo::snapshot(), &demo::context(), &Filter::All)
            .expect("el detalle existe")
    }

    /// Los campos como `etiqueta: valor`.
    fn fields(detail: &Detail) -> Vec<String> {
        detail
            .fields
            .iter()
            .map(|f| format!("{}: {}", f.label, f.value))
            .collect()
    }

    /// Los chips como texto: `[texto]` si no son neutros.
    fn chips(detail: &Detail) -> Vec<String> {
        detail
            .chips
            .iter()
            .map(|c| match c.tone {
                Tone::Neutral => c.text.clone(),
                _ => format!("[{}]", c.text),
            })
            .collect()
    }

    /// Cada caja como `etiqueta · % · cuenta · cuánto sube`.
    fn boxes(detail: &Detail) -> Vec<String> {
        detail
            .groupings
            .iter()
            .map(|g| {
                format!(
                    "{} · {}% · {} · {}",
                    g.label,
                    g.bar.percent,
                    g.tally,
                    g.rise.as_deref().unwrap_or("-")
                )
            })
            .collect()
    }

    // --- Ticket ---

    #[test]
    fn ticket_shows_original_state_fields_and_how_much_its_grouping_rises() {
        let modo = detail(Tab::Tickets, &github("demo/bandeja#16"));

        assert_eq!(modo.header, "GitHub · #16");
        assert_eq!(modo.title, "Modo oscuro");
        assert_eq!(modo.percent, None);
        assert_eq!(chips(&modo), vec!["Pendiente"]);
        assert_eq!(
            fields(&modo),
            vec![
                "Estado en GitHub: OPEN",
                "Asignados: ana-demo",
                "Actualizado: 7 dic",
            ]
        );
        assert_eq!(
            boxes(&modo),
            vec![
                "Milestone Bandeja jugable · 43% · 3 de 7 tickets cerrados · \
                 Si se cierra, Bandeja jugable sube de 43% a 57%."
            ]
        );
        assert_eq!(
            modo.groupings[0].bar.blocks,
            vec![
                Block::Closed,
                Block::Closed,
                Block::Closed,
                Block::OpenWithPr,
                Block::OpenWithPr,
                Block::Open,
                Block::Open,
            ]
        );
        assert_eq!(modo.note, None);
        assert!(modo.pending.is_empty());
    }

    #[test]
    fn ticket_in_three_groupings_shows_a_box_for_each() {
        let csv = detail(Tab::Tickets, &jira("10011"));

        assert_eq!(csv.header, "Jira · DEMO-11");
        assert_eq!(chips(&csv), vec!["En curso"]);
        assert_eq!(
            fields(&csv),
            vec![
                "Te necesita: Tuyo, en curso",
                "Estado en Jira: En curso",
                "Asignados: Ana Demo",
                "Hijos: DEMO-14",
                "Actualizado: 8 dic",
            ]
        );
        assert_eq!(
            boxes(&csv),
            vec![
                "Sprint 7 · 33% · 1 de 3 tickets cerrados · \
                 Si se cierra, Sprint 7 sube de 33% a 67%.",
                "Epic Exportar reportes · 0% · 0 de 2 tickets cerrados · \
                 Si se cierra, Exportar reportes sube de 0% a 50%.",
                "Versión 1.2 · 50% · 1 de 2 tickets cerrados · \
                 Si se cierra, 1.2 sube de 50% a 100%.",
            ]
        );
    }

    #[test]
    fn ticket_without_grouping_has_no_boxes_and_shows_its_parent() {
        let child = detail(Tab::Tickets, &jira("10014"));

        assert_eq!(
            fields(&child),
            vec![
                "Estado en Jira: Por hacer",
                "Asignados: sin asignar",
                "Padre: DEMO-11 · Exportar a CSV",
                "Actualizado: 7 dic",
            ]
        );
        assert!(child.groupings.is_empty());

        let labels = detail(Tab::Tickets, &github("demo/bandeja#15"));
        assert_eq!(chips(&labels), vec!["Pendiente", "ui"]);
    }

    #[test]
    fn chosen_ticket_that_closes_has_no_detail() {
        // Un refresco trae DEMO-11 hecho: sale de la lista y del detalle.
        let mut s = demo::snapshot();
        let csv = jira("10011");
        for t in &mut s.tickets {
            if t.id == csv {
                t.state = TicketState::new(TicketStatus::Done, "Listo");
            }
        }

        assert_eq!(
            Detail::of(Tab::Tickets, &csv, &s, &demo::context(), &Filter::All),
            None
        );
        let list =
            List::of(Tab::Tickets, &s, &demo::context(), &Filter::All).with_chosen(Some(&csv));
        assert!(list.rows.iter().all(|r| !r.selected));
        // #13 ya venía cerrado en el demo.
        assert_eq!(
            Detail::of(
                Tab::Tickets,
                &github("demo/bandeja#13"),
                &s,
                &demo::context(),
                &Filter::All
            ),
            None
        );
    }

    #[test]
    fn ticket_links_to_missing_pieces_are_not_shown() {
        // Sin agrupaciones y sin el padre de DEMO-14 cargado.
        let mut s = demo::snapshot();
        s.groupings.clear();
        s.tickets.retain(|t| t.key != "DEMO-11");

        let child = Detail::of(
            Tab::Tickets,
            &jira("10014"),
            &s,
            &demo::context(),
            &Filter::All,
        )
        .expect("existe");
        assert!(!fields(&child).iter().any(|f| f.starts_with("Padre")));
        let csv = Detail::of(
            Tab::Tickets,
            &jira("10012"),
            &s,
            &demo::context(),
            &Filter::All,
        )
        .expect("existe");
        assert!(csv.groupings.is_empty());
    }

    #[test]
    fn rise_that_does_not_move_the_percent_says_it_stays() {
        // 300 tickets en "Ideas sueltas", 1 cerrado: cerrar otro deja el 1%.
        let mut s = demo::snapshot();
        let ideas = github("demo/motor/milestone/2");
        let template = s.tickets[0].clone();
        for i in 0..300 {
            let status = if i == 0 {
                TicketStatus::Done
            } else {
                TicketStatus::Pending
            };
            s.tickets.push(Ticket {
                id: github(&format!("demo/motor#{}", 1000 + i)),
                key: format!("#{}", 1000 + i),
                state: TicketState::new(status, "x"),
                groupings: vec![ideas.clone()],
                ..template.clone()
            });
        }

        let one = Detail::of(
            Tab::Tickets,
            &github("demo/motor#1001"),
            &s,
            &demo::context(),
            &Filter::All,
        )
        .expect("existe");
        assert_eq!(
            one.groupings[0].rise.as_deref(),
            Some("Si se cierra, Ideas sueltas sigue en 1%.")
        );
        assert_eq!(one.groupings[0].tally, "1 de 300 tickets cerrados");
    }

    // --- PR ---

    #[test]
    fn pull_request_shows_its_grouping_once_and_the_rise_on_merge() {
        let barra = detail(Tab::PullRequests, &github("demo/bandeja#40"));

        assert_eq!(barra.header, "GitHub · #40 · feat/barra-bloques");
        assert_eq!(barra.title, "Barra de bloques en el detalle");
        assert_eq!(chips(&barra), vec!["Revisión pedida", "CI en curso"]);
        assert_eq!(
            fields(&barra),
            vec![
                "Te necesita: Te piden revisión",
                "Autor: beto-demo",
                "Revisión pedida a: ana-demo",
                "Tickets: #15",
                "Actualizado: 8 dic",
            ]
        );
        assert_eq!(
            boxes(&barra),
            vec![
                "Milestone Bandeja jugable · 43% · 3 de 7 tickets cerrados · \
                 Con el merge, Bandeja jugable sube de 43% a 57%."
            ]
        );
    }

    #[test]
    fn pull_request_closing_two_tickets_raises_both() {
        let mut s = demo::snapshot();
        let pr = s
            .pull_requests
            .iter_mut()
            .find(|p| p.key == "#41")
            .expect("#41");
        pr.tickets.push(github("demo/bandeja#17"));

        let oscuro = Detail::of(
            Tab::PullRequests,
            &github("demo/bandeja#41"),
            &s,
            &demo::context(),
            &Filter::All,
        )
        .expect("existe");
        assert_eq!(
            oscuro.groupings[0].rise.as_deref(),
            Some("Con el merge, Bandeja jugable sube de 43% a 71%.")
        );
        assert!(fields(&oscuro).contains(&"Tickets: #16, #17".to_owned()));
    }

    #[test]
    fn pull_request_without_links_has_no_tickets_nor_boxes() {
        let mut s = demo::snapshot();
        for p in &mut s.pull_requests {
            p.author = None;
        }
        let atajos = Detail::of(
            Tab::PullRequests,
            &github("demo/bandeja#42"),
            &s,
            &demo::context(),
            &Filter::All,
        )
        .expect("existe");

        assert_eq!(chips(&atajos), vec!["[Cambios pedidos]", "[CI ok]"]);
        assert_eq!(
            fields(&atajos),
            vec!["Autor: sin autor", "Actualizado: 8 dic"]
        );
        assert!(atajos.groupings.is_empty());
    }

    #[test]
    fn pull_request_grouping_reached_only_through_its_ticket_is_shown() {
        let mut s = demo::snapshot();
        for p in &mut s.pull_requests {
            p.groupings.clear();
        }

        let cache = Detail::of(
            Tab::PullRequests,
            &github("demo/motor#9"),
            &s,
            &demo::context(),
            &Filter::All,
        )
        .expect("existe");
        assert_eq!(
            boxes(&cache),
            vec![
                "Milestone Primer motor · 25% · 1 de 4 tickets cerrados · \
                 Con el merge, Primer motor sube de 25% a 50%."
            ]
        );
    }

    // --- Agrupación ---

    #[test]
    fn grouping_shows_percent_note_bar_and_what_is_left() {
        let jugable = detail(Tab::Groupings, &github("demo/bandeja/milestone/1"));

        assert_eq!(jugable.header, "GitHub · Milestone · vence 20 dic");
        assert_eq!(jugable.title, "Bandeja jugable");
        assert_eq!(jugable.percent, Some(43));
        assert_eq!(chips(&jugable), vec!["4 pendientes"]);
        assert_eq!(
            jugable.note,
            Some("El % se calcula con los tickets cerrados sobre el total de la agrupación.")
        );
        assert_eq!(
            boxes(&jugable),
            vec!["Milestone Bandeja jugable · 43% · 3 de 7 tickets cerrados · -"]
        );
        let pending: Vec<(&str, &str, Block)> = jugable
            .pending
            .iter()
            .map(|p| (p.key.as_str(), p.title.as_str(), p.block))
            .collect();
        assert_eq!(
            pending,
            vec![
                ("#15", "Barra de bloques en el detalle", Block::OpenWithPr),
                ("#16", "Modo oscuro", Block::OpenWithPr),
                ("#17", "Plegar el panel de vistas", Block::Open),
                ("#18", "Guardar el ancho de los paneles", Block::Open),
            ]
        );
    }

    #[test]
    fn upcoming_grouping_with_one_ticket_says_so() {
        let sprint = detail(Tab::Groupings, &jira("sprint:8"));

        assert_eq!(sprint.header, "Jira · Sprint · vence 31 dic");
        assert_eq!(chips(&sprint), vec!["1 pendiente", "Próxima"]);
        assert_eq!(fields(&sprint), vec!["Empieza: 17 dic"]);
        assert_eq!(sprint.groupings[0].tally, "0 de 1 ticket cerrado");
        assert_eq!(sprint.percent, Some(0));
    }

    #[test]
    fn empty_grouping_has_no_percent_nor_bar() {
        let ideas = detail(Tab::Groupings, &github("demo/motor/milestone/2"));

        assert_eq!(ideas.header, "GitHub · Milestone · sin fecha");
        assert_eq!(ideas.percent, None);
        assert!(ideas.chips.is_empty());
        assert_eq!(ideas.note, Some("Todavía no tiene tickets."));
        assert!(ideas.groupings.is_empty());
        assert!(ideas.pending.is_empty());
    }

    // --- CI y seguridad ---

    #[test]
    fn check_shows_trigger_actor_commit_and_attempt() {
        let failed = detail(Tab::Checks, &github("demo/motor/run/7101"));

        assert_eq!(failed.header, "GitHub · feat/cache-disco");
        assert_eq!(failed.title, "CI");
        assert_eq!(chips(&failed), vec!["[Falló]"]);
        assert_eq!(
            fields(&failed),
            vec![
                "Disparo: pull_request",
                "Actor: ana-demo",
                "Commit: 0000000",
                "Intento: 2",
                "Actualizado: 8 dic",
            ]
        );
        assert!(failed.groupings.is_empty());
    }

    #[test]
    fn alert_shows_original_state_and_severity() {
        let secret = detail(Tab::Security, &github("demo/bandeja/secret-scanning/1"));

        assert_eq!(secret.header, "GitHub · Secreto");
        assert_eq!(secret.title, "Token de prueba de demo");
        assert_eq!(chips(&secret), vec!["[Activo]"]);
        assert_eq!(
            fields(&secret),
            vec![
                "Te necesita: Alerta nueva",
                "Estado en GitHub: open",
                "Creada: 7 dic"
            ]
        );

        let dependency = detail(Tab::Security, &github("demo/bandeja/dependabot/1"));
        assert_eq!(dependency.header, "GitHub · Dependencia");
        assert_eq!(chips(&dependency), vec!["[Alta]"]);
    }

    // --- Lo que no está ---

    #[test]
    fn merged_pull_request_has_no_detail() {
        // Un refresco trae #40 mergeado: ya no diría "Con el merge, …".
        let mut s = demo::snapshot();
        let barra = github("demo/bandeja#40");
        for p in &mut s.pull_requests {
            if p.id == barra {
                p.state = PullRequestState::Merged;
            }
        }

        assert_eq!(
            Detail::of(
                Tab::PullRequests,
                &barra,
                &s,
                &demo::context(),
                &Filter::All
            ),
            None
        );
        // #38 ya venía mergeado y #39 cerrado sin merge.
        for id in ["demo/bandeja#38", "demo/bandeja#39"] {
            assert_eq!(
                Detail::of(
                    Tab::PullRequests,
                    &github(id),
                    &s,
                    &demo::context(),
                    &Filter::All
                ),
                None,
                "{id}"
            );
        }
    }

    #[test]
    fn closed_grouping_and_closed_alert_have_no_detail() {
        let s = demo::snapshot();

        // "Prototipo" está cerrada; la alerta dependabot/2, arreglada.
        assert_eq!(
            Detail::of(
                Tab::Groupings,
                &github("demo/bandeja/milestone/2"),
                &s,
                &demo::context(),
                &Filter::All
            ),
            None
        );
        assert_eq!(
            Detail::of(
                Tab::Security,
                &github("demo/bandeja/dependabot/2"),
                &s,
                &demo::context(),
                &Filter::All
            ),
            None
        );
    }

    #[test]
    fn missing_id_or_id_of_another_tab_has_no_detail() {
        let s = demo::snapshot();
        let pr = github("demo/bandeja#40");

        assert_eq!(
            Detail::of(
                Tab::Tickets,
                &github("demo/bandeja#999"),
                &s,
                &demo::context(),
                &Filter::All
            ),
            None
        );
        // #40 es un PR: no está entre los tickets.
        assert_eq!(
            Detail::of(Tab::Tickets, &pr, &s, &demo::context(), &Filter::All),
            None
        );
        assert_eq!(
            Detail::of(Tab::Checks, &pr, &s, &demo::context(), &Filter::All),
            None
        );
        assert_eq!(
            Detail::of(
                Tab::PullRequests,
                &pr,
                &Snapshot::default(),
                &demo::context(),
                &Filter::All
            ),
            None
        );
    }

    // --- Te necesita (#31) ---

    #[test]
    fn detail_says_why_it_needs_you_first() {
        let cache = detail(Tab::PullRequests, &github("demo/motor#9"));
        let csv = detail(Tab::Tickets, &jira("10011"));
        let token = detail(Tab::Security, &github("demo/bandeja/secret-scanning/1"));

        assert_eq!(fields(&cache)[0], "Te necesita: Tu CI falló");
        assert_eq!(fields(&csv)[0], "Te necesita: Tuyo, en curso");
        assert_eq!(fields(&token)[0], "Te necesita: Alerta nueva");
    }

    #[test]
    fn detail_without_reason_has_no_needs_field() {
        let oscuro = detail(Tab::PullRequests, &github("demo/bandeja#41"));
        let parser = detail(Tab::PullRequests, &github("demo/motor#10"));

        for d in [&oscuro, &parser] {
            assert!(
                !fields(d).iter().any(|f| f.starts_with("Te necesita")),
                "{}",
                d.title
            );
        }
    }

    #[test]
    fn needs_you_detail_only_finds_what_its_list_shows() {
        let s = demo::snapshot();
        let cx = demo::context();
        let find = |tab, id: &str| Detail::of(tab, &github(id), &s, &cx, &Filter::NeedsYou);

        assert!(find(Tab::PullRequests, "demo/motor#11").is_some());
        assert_eq!(find(Tab::PullRequests, "demo/bandeja#41"), None);
        assert_eq!(find(Tab::Groupings, "demo/bandeja/milestone/1"), None);
        assert_eq!(find(Tab::Checks, "demo/motor/run/7101"), None);
        // Cerrada: no está en ninguna lista.
        assert_eq!(find(Tab::Security, "demo/bandeja/dependabot/2"), None);
    }

    // --- Alertas vistas (#74) ---

    #[test]
    fn the_held_alert_keeps_its_detail_without_the_needs_field() {
        let s = demo::snapshot();
        let cx = demo::context();
        let token = github("demo/bandeja/secret-scanning/1");
        let mut arrangement = Arrangement::default();
        arrangement.choose(&token, true);

        let held = Detail::arranged(
            Tab::Security,
            &token,
            &s,
            &cx,
            &Filter::NeedsYou,
            &arrangement,
        )
        .expect("la retenida sigue en la lista");

        assert_eq!(held.title, "Token de prueba de demo");
        assert!(!fields(&held).iter().any(|f| f.starts_with("Te necesita")));
    }

    #[test]
    fn a_seen_alert_has_no_detail_in_needs_you_but_has_one_in_all() {
        let s = demo::snapshot();
        let cx = demo::context();
        let token = github("demo/bandeja/secret-scanning/1");
        let mut arrangement = Arrangement::default();
        arrangement.choose(&token, true);
        // Otra fila: la suelta.
        arrangement.choose(&github("demo/bandeja#41"), false);
        let find = |filter: &Filter| {
            Detail::arranged(Tab::Security, &token, &s, &cx, filter, &arrangement)
        };

        assert_eq!(find(&Filter::NeedsYou), None);
        assert!(find(&Filter::All).is_some());
    }

    // --- Alcance (#63) ---

    #[test]
    fn detail_inside_the_scope_is_the_same_as_in_all() {
        let s = demo::snapshot();
        let cx = demo::context();
        let motor = Filter::Projects(vec![github("demo/motor")]);
        let id = github("demo/motor#9");

        assert_eq!(
            Detail::of(Tab::PullRequests, &id, &s, &cx, &motor),
            Some(detail(Tab::PullRequests, &id))
        );
    }

    #[test]
    fn detail_outside_the_scope_is_none() {
        let s = demo::snapshot();
        let cx = demo::context();
        let producto = Filter::Projects(vec![github("demo/bandeja"), jira("DEMO")]);
        let find = |tab, id: &ItemRef, filter: &Filter| Detail::of(tab, id, &s, &cx, filter);

        assert_eq!(
            find(Tab::PullRequests, &github("demo/motor#9"), &producto),
            None
        );
        assert_eq!(
            find(Tab::Checks, &github("demo/motor/run/7101"), &producto),
            None
        );
        assert!(find(Tab::Tickets, &jira("10011"), &producto).is_some());
        // Un sprint no tiene proyecto: solo tiene detalle en "Todo".
        assert_eq!(find(Tab::Groupings, &jira("sprint:7"), &producto), None);
        assert!(find(Tab::Groupings, &jira("sprint:7"), &Filter::All).is_some());
        // Una vista vacía no tiene nada.
        let empty = Filter::Projects(Vec::new());
        assert_eq!(find(Tab::Tickets, &jira("10011"), &empty), None);
    }

    #[test]
    fn bot_by_the_list_has_the_bot_chip_in_the_detail() {
        let deps = detail(Tab::PullRequests, &github("demo/motor#11"));

        assert!(chips(&deps).contains(&"Bot".to_owned()));
        assert_eq!(fields(&deps)[0], "Te necesita: Te piden revisión");
    }

    // --- Abrir en el navegador (#65) ---

    /// El botón como `etiqueta -> URL`.
    fn link(detail: &Detail) -> Option<String> {
        detail
            .link
            .as_ref()
            .map(|l| format!("{} -> {}", l.label, l.url.as_str()))
    }

    #[test]
    fn each_piece_opens_its_own_url_in_its_service() {
        let cases = [
            (
                Tab::Tickets,
                github("demo/bandeja#16"),
                "Abrir en GitHub -> https://github.example/demo/bandeja/issues/16",
            ),
            (
                Tab::Tickets,
                jira("10011"),
                "Abrir en Jira -> https://jira.example/browse/DEMO-11",
            ),
            (
                Tab::PullRequests,
                github("demo/bandeja#40"),
                "Abrir en GitHub -> https://github.example/demo/bandeja/pull/40",
            ),
            (
                Tab::Groupings,
                github("demo/bandeja/milestone/1"),
                "Abrir en GitHub -> https://github.example/demo/bandeja/milestone/1",
            ),
            (
                Tab::Groupings,
                jira("epic:10001"),
                "Abrir en Jira -> https://jira.example/browse/DEMO-1",
            ),
            (
                Tab::Checks,
                github("demo/motor/run/7101"),
                "Abrir en GitHub -> https://github.example/demo/motor/actions/runs/7101",
            ),
            (
                Tab::Security,
                github("demo/bandeja/secret-scanning/1"),
                "Abrir en GitHub -> https://github.example/demo/bandeja/security/secret-scanning/1",
            ),
        ];
        for (tab, id, expected) in cases {
            assert_eq!(link(&detail(tab, &id)).as_deref(), Some(expected), "{id:?}");
        }
    }

    #[test]
    fn link_is_the_url_of_the_data_as_it_came() {
        // Mayúsculas en el host y escapes: se abre tal cual, sin normalizar.
        let mut s = demo::snapshot();
        let modo = github("demo/bandeja#16");
        let raw = "https://GitHub.Example/demo/bandeja/issues/16?x=%2F#c-1";
        for t in &mut s.tickets {
            if t.id == modo {
                t.url = raw.to_owned();
            }
        }

        let detail =
            Detail::of(Tab::Tickets, &modo, &s, &demo::context(), &Filter::All).expect("existe");
        assert_eq!(
            detail.link.map(|l| l.url.as_str().to_owned()).as_deref(),
            Some(raw)
        );
    }

    #[test]
    fn sprint_without_url_has_no_link() {
        assert_eq!(link(&detail(Tab::Groupings, &jira("sprint:7"))), None);
    }

    #[test]
    fn url_that_does_not_pass_has_no_link() {
        let modo = github("demo/bandeja#16");
        for raw in [
            "http://github.example/demo/bandeja/issues/16",
            "HTTPS://github.example/demo/bandeja/issues/16",
            "https://github.example/demo/bandeja/issues/*",
            "javascript:alert(1)",
            "https://github.example.evil.test/demo/bandeja/issues/16",
            "https://ana:clave@github.example/demo/bandeja/issues/16",
            // El host de Jira no sirve para una pieza de GitHub.
            "https://jira.example/browse/DEMO-11",
            "",
        ] {
            let mut s = demo::snapshot();
            for t in &mut s.tickets {
                if t.id == modo {
                    t.url = raw.to_owned();
                }
            }
            let detail = Detail::of(Tab::Tickets, &modo, &s, &demo::context(), &Filter::All)
                .expect("existe");
            assert_eq!(detail.link, None, "{raw:?}");
        }
    }

    #[test]
    fn context_without_hosts_has_no_link() {
        let cx = Context {
            web_hosts: domain::WebHosts::default(),
            ..demo::context()
        };

        let modo = Detail::of(
            Tab::Tickets,
            &github("demo/bandeja#16"),
            &demo::snapshot(),
            &cx,
            &Filter::All,
        )
        .expect("existe");
        assert_eq!(modo.link, None);
    }
}
