//! El único crate con ureq (0012): `Secret`, el trait `Sender` y las políticas
//! que revisan cada petición antes de enviarla.
//!
//! Cada crate recibe solo su política: `auth` recibe `GithubLogin` y `github`
//! recibe `GithubApi`. Las de Jira llegan en #24. Ningún otro crate declara
//! hosts ni rutas: `Policy` y `Route` son privados de este crate.

mod error;
#[cfg(any(test, feature = "fake"))]
mod fake;
mod github;
mod graphql;
mod policy;
mod secret;
mod sender;
#[cfg(test)]
mod test_support;
mod transport;

pub use error::Error;
#[cfg(any(test, feature = "fake"))]
pub use fake::{Call, FakeSender};
pub use github::{GithubApi, GithubLogin};
pub use secret::Secret;
pub use sender::{Method, Request, Response, Sender};
pub use transport::Transport;
