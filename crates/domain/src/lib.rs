//! Modelo neutral y reglas puras: ticket, agrupación, PR, check, alerta de seguridad, vista, % e impacto, regla de bots, URL que se puede abrir. Traits por capacidad. Sin IO.

mod bots;
mod check;
mod common;
mod grouping;
mod needs;
mod progress;
mod pull_request;
mod security;
mod ticket;
mod view;
mod web;

pub use bots::Bots;
pub use check::{Check, CheckStatus};
pub use common::{ItemRef, Person, ServiceId, Timestamp};
pub use grouping::{Grouping, GroupingKind, GroupingStatus};
pub use needs::{Me, Need, alert_needs, pull_request_needs, ticket_needs};
pub use progress::{Block, Progress, Rise, block, blocks, rise};
pub use pull_request::{Author, Mergeable, PullRequest, PullRequestState, ReviewDecision};
pub use security::{AlertKind, AlertState, AlertStatus, SecretValidity, SecurityAlert, Severity};
pub use ticket::{Ticket, TicketState, TicketStatus};
pub use view::View;
pub use web::{MAX_URL_LEN, Rejected, WebHosts, WebUrl};
