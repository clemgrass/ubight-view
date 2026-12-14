//! El trait `Sender` y lo que viaja por él.

use std::fmt;

use crate::{Error, Secret};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

/// Una petición ya revisada por una política.
///
/// Solo `transport` la crea: con un `Sender` en la mano, otro crate igual no
/// puede armar una petición. Sin `Debug`, porque lleva la credencial.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// needs_debug::<transport::Request<'static>>();
/// ```
pub struct Request<'a> {
    method: Method,
    url: &'a str,
    bearer: Option<&'a Secret>,
    body: Option<&'a [u8]>,
}

impl<'a> Request<'a> {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "lo usan las políticas concretas (#14)")
    )]
    pub(crate) fn new(
        method: Method,
        url: &'a str,
        bearer: Option<&'a Secret>,
        body: Option<&'a [u8]>,
    ) -> Self {
        Self {
            method,
            url,
            bearer,
            body,
        }
    }

    pub fn method(&self) -> Method {
        self.method
    }

    pub fn url(&self) -> &str {
        self.url
    }

    /// Si lleva credencial. El valor no sale de `transport`.
    pub fn is_authorized(&self) -> bool {
        self.bearer.is_some()
    }

    pub(crate) fn body(&self) -> Option<&[u8]> {
        self.body
    }

    pub(crate) fn bearer(&self) -> Option<&Secret> {
        self.bearer
    }
}

/// Una respuesta HTTP, sin interpretar.
pub struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    pub fn new(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> Self {
        Self {
            status,
            headers,
            body,
        }
    }

    pub fn status(&self) -> u16 {
        self.status
    }

    /// La primera cabecera con ese nombre, sin distinguir mayúsculas.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }

    pub fn into_body(self) -> Vec<u8> {
        self.body
    }
}

/// Muestra el estado y el largo del cuerpo, nunca el cuerpo: la respuesta del
/// login de GitHub trae tokens (#15).
impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Response")
            .field("status", &self.status)
            .field("body_len", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// Envía una petición ya revisada. No sigue redirecciones: las sigue la
/// política. Lo implementan `Transport` (ureq) y `FakeSender` (feature `fake`).
///
/// Otro crate no puede implementarlo: recibiría la petición, con su cuerpo.
///
/// ```compile_fail
/// struct Mine;
/// impl transport::Sender for Mine {
///     fn send(
///         &self,
///         _: &transport::Request<'_>,
///     ) -> Result<transport::Response, transport::Error> {
///         Err(transport::Error::Network)
///     }
/// }
/// ```
pub trait Sender: sealed::Sealed + Send + Sync {
    fn send(&self, request: &Request<'_>) -> Result<Response, Error>;
}

/// Sella `Sender`: solo los tipos de este crate implementan `Sealed`.
pub(crate) mod sealed {
    pub trait Sealed {}
}
