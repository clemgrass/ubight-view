//! Fuente demo: datos sintéticos para `--demo` (0008).
//!
//! `app` los carga directo, sin pasar por `github` ni `jira` (0012). Los nombres
//! son inventados y las URLs van a hosts `.example` (RFC 2606), así que nada
//! apunta a un sitio real.
//!
//! Los datos cubren lo que dibuja la bandeja:
//!
//! - GitHub (`demo/bandeja`, `demo/motor`) no tiene "en curso"; Jira (`DEMO`)
//!   no trae "descartado" por defecto (matriz §2). Entre los dos están los
//!   cuatro estados.
//! - "Bandeja jugable" copia el prototipo: 3 de 7 cerrados, con los tres
//!   bloques de la barra.
//! - "Ideas sueltas" es la agrupación vacía.
//! - `ana-demo` es "yo" (`demo-ana` en Jira) y cae en cada regla de "Te
//!   necesita": revisión pedida (también en un PR de bot), PR suyo con CI
//!   fallido o cambios pedidos, ticket en curso y alerta nueva. Otras piezas
//!   suyas no caen: un borrador con CI ok y tickets pendientes.
//! - `--demo` no lee el estado: no hay alertas vistas, así que las cuatro
//!   abiertas son nuevas, como en un primer arranque (#74).
//! - Dos bots: `renovate-demo[bot]` de tipo `Bot` y `deps-demo`, cuenta
//!   normal que solo reconoce la lista de `context()`.
//! - La seguridad de `demo/motor` no está disponible, sin permiso (0012).
//! - Cada pieza lleva su proyecto: `demo/bandeja`, `demo/motor` o `DEMO`. Los
//!   sprints van sin proyecto, porque cuelgan de un board (#63).
//!
//! Todo vínculo apunta a algo del snapshot. El epic `epic:10001` está como
//! agrupación y no como ticket, porque un epic va a `Grouping` (matriz §2).

use domain::{
    AlertKind, AlertState, AlertStatus, Author, Bots, Check, CheckStatus, Grouping, GroupingKind,
    GroupingStatus, ItemRef, Me, Mergeable, Person, PullRequest, PullRequestState, ReviewDecision,
    SecretValidity, SecurityAlert, ServiceId, Severity, Ticket, TicketState, TicketStatus,
    Timestamp, View, WebHosts,
};

use crate::{Capability, Context, Reason, Snapshot, Unavailable};

#[cfg(test)]
mod tests;

const HOUR: i64 = 3_600;
const DAY: i64 = 24 * HOUR;

const BANDEJA: &str = "demo/bandeja";
const MOTOR: &str = "demo/motor";
/// La clave del proyecto de Jira.
const JIRA_PROJECT: &str = "DEMO";
/// Un bot con cuenta normal, como un Renovate con PAT: solo lo reconoce la
/// lista de bots.
const DEPS_BOT: &str = "deps-demo";
/// Los hosts de las páginas, de RFC 2606: no apuntan a un sitio real.
const GITHUB_HOST: &str = "github.example";
const JIRA_HOST: &str = "jira.example";

/// El instante al que están anclados los datos: 2026-12-08 12:00 UTC.
///
/// Sirve de reloj fijo en `--demo`, para que los plazos no cambien con el día.
pub fn now() -> Timestamp {
    Timestamp::from_unix_seconds(1_796_731_200)
}

/// El conjunto demo. Es puro: siempre devuelve lo mismo.
pub fn snapshot() -> Snapshot {
    Snapshot {
        tickets: tickets(),
        groupings: groupings(),
        pull_requests: pull_requests(),
        checks: checks(),
        alerts: alerts(),
        unavailable: unavailable(),
        me: me(),
    }
}

/// El contexto de `--demo`: el reloj fijo, la lista de bots, con
/// `deps-demo`, un bot con cuenta normal, y los hosts `.example` de las
/// páginas. La lista y los hosts reales vienen de la config (#32).
pub fn context() -> Context {
    Context {
        bots: Bots::new([DEPS_BOT]),
        web_hosts: WebHosts::default()
            .with(ServiceId::new("github"), GITHUB_HOST)
            .with(ServiceId::new("jira"), JIRA_HOST),
        ..Context::new(now())
    }
}

/// Yo en el demo: `ana-demo` en GitHub y `demo-ana` en Jira.
fn me() -> Me {
    Me::default()
        .with(ServiceId::new("github"), "ana-demo")
        .with(ServiceId::new("jira"), ana_jira().id)
}

/// Las vistas demo del panel izquierdo. Las reales vienen de la config (#34).
///
/// Cada proyecto existe en `snapshot()`. "Producto" mezcla GitHub y Jira,
/// `demo/bandeja` está en dos vistas e "Ideas" no tiene proyectos.
pub fn views() -> Vec<View> {
    let view = |name: &str, projects: Vec<ItemRef>| View {
        name: name.to_owned(),
        projects,
    };
    vec![
        view("Producto", vec![github(BANDEJA), jira(JIRA_PROJECT)]),
        view("Motor", vec![github(MOTOR), github(BANDEJA)]),
        view("Ideas", Vec::new()),
    ]
}

// --- Piezas comunes ---

fn at(offset_seconds: i64) -> Timestamp {
    Timestamp::from_unix_seconds(now().unix_seconds() + offset_seconds)
}

fn github(id: &str) -> ItemRef {
    ItemRef::new(ServiceId::new("github"), id)
}

fn jira(id: &str) -> ItemRef {
    ItemRef::new(ServiceId::new("jira"), id)
}

fn login(name: &str) -> Person {
    Person {
        id: name.to_owned(),
        name: name.to_owned(),
    }
}

fn ana_jira() -> Person {
    Person {
        id: "demo-ana".to_owned(),
        name: "Ana Demo".to_owned(),
    }
}

fn milestone(repo: &str, number: u32) -> ItemRef {
    github(&format!("{repo}/milestone/{number}"))
}

fn sprint(id: u32) -> ItemRef {
    jira(&format!("sprint:{id}"))
}

fn epic(id: u32) -> ItemRef {
    jira(&format!("epic:{id}"))
}

fn version(id: u32) -> ItemRef {
    jira(&format!("version:{id}"))
}

// --- Agrupaciones ---

fn groupings() -> Vec<Grouping> {
    let gh_milestone = |repo: &str, number: u32, name: &str| Grouping {
        id: milestone(repo, number),
        project: Some(github(repo)),
        kind: GroupingKind::Milestone,
        name: name.to_owned(),
        status: GroupingStatus::Active,
        start: None,
        due: None,
        closed_at: None,
        url: Some(format!("https://{GITHUB_HOST}/{repo}/milestone/{number}")),
    };
    // Un epic y una versión son del proyecto; un sprint cuelga de un board.
    let jira_grouping = |id: ItemRef, kind: GroupingKind, name: &str| Grouping {
        project: (kind != GroupingKind::Sprint).then(|| jira(JIRA_PROJECT)),
        id,
        kind,
        name: name.to_owned(),
        status: GroupingStatus::Active,
        start: None,
        due: None,
        closed_at: None,
        url: None,
    };
    vec![
        Grouping {
            due: Some(at(12 * DAY)),
            ..gh_milestone(BANDEJA, 1, "Bandeja jugable")
        },
        Grouping {
            status: GroupingStatus::Closed,
            due: Some(at(-21 * DAY)),
            closed_at: Some(at(-20 * DAY)),
            ..gh_milestone(BANDEJA, 2, "Prototipo")
        },
        gh_milestone(MOTOR, 1, "Primer motor"),
        gh_milestone(MOTOR, 2, "Ideas sueltas"),
        Grouping {
            start: Some(at(-5 * DAY)),
            due: Some(at(9 * DAY)),
            ..jira_grouping(sprint(7), GroupingKind::Sprint, "Sprint 7")
        },
        Grouping {
            status: GroupingStatus::Upcoming,
            start: Some(at(9 * DAY)),
            due: Some(at(23 * DAY)),
            ..jira_grouping(sprint(8), GroupingKind::Sprint, "Sprint 8")
        },
        Grouping {
            url: Some(format!("https://{JIRA_HOST}/browse/{JIRA_PROJECT}-1")),
            ..jira_grouping(epic(10001), GroupingKind::Epic, "Exportar reportes")
        },
        Grouping {
            due: Some(at(20 * DAY)),
            ..jira_grouping(version(10100), GroupingKind::Version, "1.2")
        },
    ]
}

// --- Tickets ---

/// Un issue abierto de GitHub, sin agrupación ni asignados.
fn issue(repo: &str, number: u32, title: &str, updated_at: Timestamp) -> Ticket {
    Ticket {
        id: github(&format!("{repo}#{number}")),
        project: github(repo),
        key: format!("#{number}"),
        title: title.to_owned(),
        url: format!("https://{GITHUB_HOST}/{repo}/issues/{number}"),
        state: TicketState::new(TicketStatus::Pending, "OPEN"),
        assignees: Vec::new(),
        labels: Vec::new(),
        updated_at,
        closed_at: None,
        parent: None,
        groupings: Vec::new(),
    }
}

/// Un issue de GitHub cerrado como completado.
fn closed_issue(repo: &str, number: u32, title: &str, closed_at: Timestamp) -> Ticket {
    Ticket {
        state: TicketState::new(TicketStatus::Done, "CLOSED · COMPLETED"),
        closed_at: Some(closed_at),
        ..issue(repo, number, title, closed_at)
    }
}

/// Un ticket de Jira por hacer, sin agrupación ni asignado. El id es el
/// numérico de Jira; la clave, `DEMO-n`.
fn jira_ticket(number: u32, title: &str, updated_at: Timestamp) -> Ticket {
    Ticket {
        id: jira(&format!("{}", 10_000 + number)),
        project: jira(JIRA_PROJECT),
        key: format!("{JIRA_PROJECT}-{number}"),
        title: title.to_owned(),
        url: format!("https://{JIRA_HOST}/browse/{JIRA_PROJECT}-{number}"),
        state: TicketState::new(TicketStatus::Pending, "Por hacer"),
        assignees: Vec::new(),
        labels: Vec::new(),
        updated_at,
        closed_at: None,
        parent: None,
        groupings: Vec::new(),
    }
}

fn tickets() -> Vec<Ticket> {
    let jugable = || vec![milestone(BANDEJA, 1)];
    let prototipo = || vec![milestone(BANDEJA, 2)];
    let motor = || vec![milestone(MOTOR, 1)];
    vec![
        // "Bandeja jugable": 3 de 7 cerrados, 2 con PR abierto y 2 abiertos.
        Ticket {
            groupings: jugable(),
            ..closed_issue(BANDEJA, 12, "Lista de tickets con filtro", at(-6 * DAY))
        },
        Ticket {
            groupings: jugable(),
            labels: vec!["ui".to_owned()],
            ..closed_issue(BANDEJA, 13, "Atajos de teclado", at(-4 * DAY))
        },
        Ticket {
            state: TicketState::new(TicketStatus::Discarded, "CLOSED · NOT_PLANNED"),
            closed_at: Some(at(-3 * DAY)),
            groupings: jugable(),
            ..issue(BANDEJA, 14, "Abrir con doble clic", at(-3 * DAY))
        },
        Ticket {
            assignees: vec![login("beto-demo")],
            labels: vec!["ui".to_owned()],
            groupings: jugable(),
            ..issue(BANDEJA, 15, "Barra de bloques en el detalle", at(-2 * HOUR))
        },
        Ticket {
            assignees: vec![login("ana-demo")],
            groupings: jugable(),
            ..issue(BANDEJA, 16, "Modo oscuro", at(-DAY))
        },
        Ticket {
            groupings: jugable(),
            ..issue(BANDEJA, 17, "Plegar el panel de vistas", at(-2 * DAY))
        },
        // Su único PR se cerró sin merge: sigue como abierto.
        Ticket {
            groupings: jugable(),
            ..issue(BANDEJA, 18, "Guardar el ancho de los paneles", at(-5 * DAY))
        },
        // Sin agrupación.
        issue(BANDEJA, 19, "Ícono en la bandeja del sistema", at(-7 * DAY)),
        // "Prototipo", cerrado y completo.
        Ticket {
            groupings: prototipo(),
            ..closed_issue(BANDEJA, 5, "Tema salvia", at(-22 * DAY))
        },
        Ticket {
            groupings: prototipo(),
            ..closed_issue(BANDEJA, 6, "Primer lienzo", at(-20 * DAY))
        },
        // "Primer motor": 1 de 4.
        Ticket {
            groupings: motor(),
            ..closed_issue(MOTOR, 3, "Leer la configuración", at(-9 * DAY))
        },
        Ticket {
            assignees: vec![login("ana-demo")],
            groupings: motor(),
            ..issue(MOTOR, 4, "Caché en disco", at(-3 * HOUR))
        },
        Ticket {
            groupings: motor(),
            ..issue(MOTOR, 5, "Reintentos con espera", at(-8 * DAY))
        },
        Ticket {
            assignees: vec![login("carla-demo")],
            groupings: motor(),
            ..issue(MOTOR, 6, "Medir la memoria en reposo", at(-6 * DAY))
        },
        // Jira: un ticket en sprint, epic y versión a la vez.
        Ticket {
            state: TicketState::new(TicketStatus::InProgress, "En curso"),
            assignees: vec![ana_jira()],
            groupings: vec![sprint(7), epic(10001), version(10100)],
            ..jira_ticket(11, "Exportar a CSV", at(-5 * HOUR))
        },
        Ticket {
            groupings: vec![sprint(7), epic(10001)],
            ..jira_ticket(12, "Exportar a PDF", at(-2 * DAY))
        },
        Ticket {
            state: TicketState::new(TicketStatus::Done, "Listo"),
            closed_at: Some(at(-DAY)),
            groupings: vec![sprint(7), version(10100)],
            ..jira_ticket(13, "Filtro por fecha", at(-DAY))
        },
        // Subtask de DEMO-11, sin agrupación propia.
        Ticket {
            parent: Some(jira("10011")),
            ..jira_ticket(14, "Encabezados del CSV", at(-DAY))
        },
        Ticket {
            groupings: vec![sprint(8)],
            ..jira_ticket(15, "Revisar los textos de la ayuda", at(-3 * DAY))
        },
        // Sin agrupación.
        jira_ticket(16, "Migrar la configuración antigua", at(-10 * DAY)),
    ]
}

// --- PRs ---

/// Un PR abierto, listo para merge, con checks en verde y sin vínculos.
fn pr(repo: &str, number: u32, title: &str, author: &str, branch: &str) -> PullRequest {
    PullRequest {
        id: github(&format!("{repo}#{number}")),
        project: github(repo),
        key: format!("#{number}"),
        title: title.to_owned(),
        url: format!("https://{GITHUB_HOST}/{repo}/pull/{number}"),
        state: PullRequestState::Open,
        is_draft: false,
        mergeable: Mergeable::Mergeable,
        review: None,
        requested_reviewers: Vec::new(),
        author: Some(Author {
            person: login(author),
            is_bot: false,
        }),
        branch: branch.to_owned(),
        checks: Some(CheckStatus::Success),
        updated_at: at(-DAY),
        groupings: Vec::new(),
        labels: Vec::new(),
        tickets: Vec::new(),
    }
}

fn pull_requests() -> Vec<PullRequest> {
    let issue = |repo: &str, number: u32| github(&format!("{repo}#{number}"));
    vec![
        // Revisión pedida a ana-demo, checks en curso.
        PullRequest {
            review: Some(ReviewDecision::ReviewRequired),
            requested_reviewers: vec![login("ana-demo")],
            checks: Some(CheckStatus::Pending),
            updated_at: at(-2 * HOUR),
            groupings: vec![milestone(BANDEJA, 1)],
            tickets: vec![issue(BANDEJA, 15)],
            ..pr(
                BANDEJA,
                40,
                "Barra de bloques en el detalle",
                "beto-demo",
                "feat/barra-bloques",
            )
        },
        // Borrador: cuenta como PR abierto en la barra.
        PullRequest {
            is_draft: true,
            groupings: vec![milestone(BANDEJA, 1)],
            tickets: vec![issue(BANDEJA, 16)],
            ..pr(BANDEJA, 41, "Modo oscuro", "ana-demo", "feat/modo-oscuro")
        },
        // Cambios pedidos en un PR de ana-demo.
        PullRequest {
            review: Some(ReviewDecision::ChangesRequested),
            updated_at: at(-6 * HOUR),
            ..pr(
                BANDEJA,
                42,
                "Atajos con Ctrl en las pestañas",
                "ana-demo",
                "feat/atajos-pestanas",
            )
        },
        // Cerrado sin merge, sin checks: no cuenta en la barra.
        PullRequest {
            state: PullRequestState::Closed,
            checks: None,
            updated_at: at(-5 * DAY),
            tickets: vec![issue(BANDEJA, 18)],
            ..pr(
                BANDEJA,
                39,
                "Guardar anchos (primer intento)",
                "carla-demo",
                "feat/anchos",
            )
        },
        PullRequest {
            state: PullRequestState::Merged,
            review: Some(ReviewDecision::Approved),
            updated_at: at(-6 * DAY),
            groupings: vec![milestone(BANDEJA, 1)],
            tickets: vec![issue(BANDEJA, 12)],
            ..pr(
                BANDEJA,
                38,
                "Lista de tickets con filtro",
                "beto-demo",
                "feat/lista-filtro",
            )
        },
        // Mergeado por una cuenta que ya no existe.
        PullRequest {
            state: PullRequestState::Merged,
            author: None,
            updated_at: at(-20 * DAY),
            groupings: vec![milestone(BANDEJA, 2)],
            tickets: vec![issue(BANDEJA, 6)],
            ..pr(BANDEJA, 37, "Primer lienzo", "beto-demo", "feat/lienzo")
        },
        // Con conflicto y CI fallido, de ana-demo.
        PullRequest {
            mergeable: Mergeable::Conflicting,
            review: Some(ReviewDecision::ReviewRequired),
            requested_reviewers: vec![login("carla-demo")],
            checks: Some(CheckStatus::Failure),
            updated_at: at(-3 * HOUR),
            groupings: vec![milestone(MOTOR, 1)],
            tickets: vec![issue(MOTOR, 4)],
            ..pr(MOTOR, 9, "Caché en disco", "ana-demo", "feat/cache-disco")
        },
        // Bot de tipo `Bot`.
        PullRequest {
            review: Some(ReviewDecision::Approved),
            author: Some(Author {
                person: login("renovate-demo[bot]"),
                is_bot: true,
            }),
            labels: vec!["dependencies".to_owned()],
            updated_at: at(-12 * HOUR),
            ..pr(
                MOTOR,
                10,
                "Actualizar parser-demo a 2.1.0",
                "renovate-demo[bot]",
                "renovate/parser-demo-2.x",
            )
        },
        // Bot con cuenta normal: solo lo reconoce la lista configurable. Pide
        // revisión a ana-demo: un PR de bot en "Te necesita".
        PullRequest {
            mergeable: Mergeable::Unknown,
            review: Some(ReviewDecision::ReviewRequired),
            requested_reviewers: vec![login("ana-demo")],
            checks: Some(CheckStatus::Pending),
            labels: vec!["dependencies".to_owned()],
            updated_at: at(-HOUR),
            ..pr(
                MOTOR,
                11,
                "Actualizar las acciones de CI",
                DEPS_BOT,
                "deps/acciones-ci",
            )
        },
    ]
}

// --- Checks ---

fn run(repo: &str, number: u32, name: &str, status: CheckStatus, branch: &str) -> Check {
    Check {
        id: github(&format!("{repo}/run/{number}")),
        project: github(repo),
        name: name.to_owned(),
        status,
        branch: branch.to_owned(),
        commit: format!("{number:040x}"),
        trigger: "pull_request".to_owned(),
        attempt: 1,
        url: format!("https://{GITHUB_HOST}/{repo}/actions/runs/{number}"),
        updated_at: at(-HOUR),
        actor: Some(login("ana-demo")),
    }
}

fn checks() -> Vec<Check> {
    vec![
        Check {
            actor: Some(login("beto-demo")),
            ..run(
                BANDEJA,
                7001,
                "CI",
                CheckStatus::Pending,
                "feat/barra-bloques",
            )
        },
        Check {
            trigger: "push".to_owned(),
            updated_at: at(-DAY),
            ..run(BANDEJA, 7002, "CI", CheckStatus::Success, "main")
        },
        Check {
            attempt: 2,
            updated_at: at(-3 * HOUR),
            ..run(MOTOR, 7101, "CI", CheckStatus::Failure, "feat/cache-disco")
        },
        Check {
            trigger: "workflow_dispatch".to_owned(),
            actor: Some(login("carla-demo")),
            updated_at: at(-4 * DAY),
            ..run(MOTOR, 7102, "Release", CheckStatus::Success, "main")
        },
        Check {
            actor: Some(login(DEPS_BOT)),
            ..run(MOTOR, 7103, "CI", CheckStatus::Pending, "deps/acciones-ci")
        },
    ]
}

// --- Alertas ---

// Todas son de `demo/bandeja`: la seguridad de `demo/motor` no está
// disponible (ver `unavailable`).

fn alert(repo: &str, path: &str, kind: AlertKind, title: &str) -> SecurityAlert {
    SecurityAlert {
        id: github(&format!("{repo}/{path}")),
        project: github(repo),
        kind,
        state: AlertState::new(AlertStatus::Open, "open"),
        severity: None,
        title: title.to_owned(),
        url: format!("https://{GITHUB_HOST}/{repo}/security/{path}"),
        created_at: at(-DAY),
    }
}

fn alerts() -> Vec<SecurityAlert> {
    let secret = |validity| AlertKind::Secret { validity };
    vec![
        SecurityAlert {
            severity: Some(Severity::High),
            ..alert(
                BANDEJA,
                "dependabot/1",
                AlertKind::Dependency,
                "parser-demo · GHSA-d3m0-0001-0001",
            )
        },
        SecurityAlert {
            state: AlertState::new(AlertStatus::Closed, "fixed"),
            severity: Some(Severity::Medium),
            created_at: at(-15 * DAY),
            ..alert(
                BANDEJA,
                "dependabot/2",
                AlertKind::Dependency,
                "yaml-demo · GHSA-d3m0-0002-0002",
            )
        },
        SecurityAlert {
            severity: Some(Severity::Critical),
            created_at: at(-2 * DAY),
            ..alert(
                BANDEJA,
                "code-scanning/1",
                AlertKind::Code,
                "demo/ruta-sin-validar · CodeQL",
            )
        },
        SecurityAlert {
            state: AlertState::new(AlertStatus::Closed, "dismissed"),
            severity: Some(Severity::Low),
            created_at: at(-30 * DAY),
            ..alert(
                BANDEJA,
                "code-scanning/2",
                AlertKind::Code,
                "demo/log-con-datos · CodeQL",
            )
        },
        alert(
            BANDEJA,
            "secret-scanning/1",
            secret(SecretValidity::Active),
            "Token de prueba de demo",
        ),
        // Abierta y vieja: igual es nueva hasta que la abres (#74).
        SecurityAlert {
            severity: Some(Severity::Low),
            created_at: at(-20 * DAY),
            ..alert(
                BANDEJA,
                "dependabot/3",
                AlertKind::Dependency,
                "util-demo · GHSA-d3m0-0003-0003",
            )
        },
        SecurityAlert {
            state: AlertState::new(AlertStatus::Closed, "resolved"),
            created_at: at(-40 * DAY),
            ..alert(
                BANDEJA,
                "secret-scanning/2",
                secret(SecretValidity::Inactive),
                "Clave de API de demo",
            )
        },
    ]
}

// --- Capacidades no disponibles ---

/// La seguridad de demo/motor no está disponible por falta de permiso. Así la
/// pestaña muestra su aviso (0012). Por eso demo/motor no tiene alertas.
fn unavailable() -> Vec<Unavailable> {
    vec![Unavailable {
        capability: Capability::Security,
        project: github(MOTOR),
        reason: Reason::NoPermission,
    }]
}
