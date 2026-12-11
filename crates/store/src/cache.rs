//! La caché: lo último que trajo la bandeja, en su forma de archivo (0006).
//!
//! Son tipos propios de `store`, no los de `domain`: el formato no cambia
//! cuando cambia el modelo, y `domain` sigue sin serde. `app` convierte en
//! las dos direcciones. Los instantes van en segundos Unix (UTC).
//!
//! Ningún tipo tiene un campo para un secreto.

use serde::{Deserialize, Serialize};

/// Todo lo que muestra la bandeja, más cuándo se guardó.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cache {
    /// Cuándo se guardó, en segundos Unix.
    pub saved_at: i64,
    pub tickets: Vec<Ticket>,
    pub groupings: Vec<Grouping>,
    pub pull_requests: Vec<PullRequest>,
    pub checks: Vec<Check>,
    pub alerts: Vec<Alert>,
    pub unavailable: Vec<Unavailable>,
    /// Quién soy en cada servicio.
    pub me: Vec<Account>,
}

/// Una referencia a una pieza: el servicio y su id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ref {
    pub service: String,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
}

/// Mi id en un servicio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub service: String,
    pub id: String,
}

// --- Tickets ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TicketStatus {
    Pending,
    InProgress,
    Done,
    Discarded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketState {
    pub status: TicketStatus,
    pub original: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub id: Ref,
    pub project: Ref,
    pub key: String,
    pub title: String,
    pub url: String,
    pub state: TicketState,
    pub assignees: Vec<Person>,
    pub labels: Vec<String>,
    pub updated_at: i64,
    pub closed_at: Option<i64>,
    pub parent: Option<Ref>,
    pub groupings: Vec<Ref>,
}

// --- Agrupaciones ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupingKind {
    Milestone,
    Sprint,
    Epic,
    Version,
    Cycle,
    Module,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupingStatus {
    Upcoming,
    Active,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grouping {
    pub id: Ref,
    pub project: Option<Ref>,
    pub kind: GroupingKind,
    pub name: String,
    pub status: GroupingStatus,
    pub start: Option<i64>,
    pub due: Option<i64>,
    pub closed_at: Option<i64>,
    pub url: Option<String>,
}

// --- PRs ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PullRequestState {
    Open,
    Closed,
    Merged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mergeable {
    Mergeable,
    Conflicting,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub person: Person,
    pub is_bot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest {
    pub id: Ref,
    pub project: Ref,
    pub key: String,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    pub is_draft: bool,
    pub mergeable: Mergeable,
    pub review: Option<ReviewDecision>,
    pub requested_reviewers: Vec<Person>,
    pub author: Option<Author>,
    pub branch: String,
    pub checks: Option<CheckStatus>,
    pub updated_at: i64,
    pub groupings: Vec<Ref>,
    pub labels: Vec<String>,
    pub tickets: Vec<Ref>,
}

// --- Checks ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckStatus {
    Success,
    Failure,
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub id: Ref,
    pub project: Ref,
    pub name: String,
    pub status: CheckStatus,
    pub branch: String,
    pub commit: String,
    pub trigger: String,
    pub attempt: u32,
    pub url: String,
    pub updated_at: i64,
    pub actor: Option<Person>,
}

// --- Seguridad ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SecretValidity {
    Active,
    Inactive,
    Unknown,
}

/// El tipo de alerta. Un secreto va como `{"secret":{"validity":"active"}}`:
/// su validez, nunca su valor (0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlertKind {
    Dependency,
    Code,
    Secret { validity: SecretValidity },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlertStatus {
    Open,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertState {
    pub status: AlertStatus,
    pub original: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    pub id: Ref,
    pub project: Ref,
    pub kind: AlertKind,
    pub state: AlertState,
    pub severity: Option<Severity>,
    pub title: String,
    pub url: String,
    pub created_at: i64,
}

// --- Lo que no está disponible ---

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    Tickets,
    PullRequests,
    Groupings,
    Checks,
    Security,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    NoPermission,
    NotEnabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unavailable {
    pub capability: Capability,
    pub project: Ref,
    pub reason: Reason,
}
