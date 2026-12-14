//! El único crate con ureq (0012): `Secret`, el trait `Sender` y las políticas
//! que revisan cada petición antes de enviarla.
//!
//! Las políticas concretas (`GithubApi`, `GithubLogin`, las de Jira) llegan
//! en #14 y #24. Ningún otro crate declara hosts ni rutas: el constructor de
//! una política es privado de este crate.

mod error;
#[cfg(any(test, feature = "fake"))]
mod fake;
mod graphql;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "lo usan las políticas concretas (#14)")
)]
mod policy;
mod secret;
mod sender;
mod transport;

pub use error::Error;
#[cfg(any(test, feature = "fake"))]
pub use fake::{Call, FakeSender};
pub use secret::Secret;
pub use sender::{Method, Request, Response, Sender};
pub use transport::Transport;
