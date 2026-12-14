//! El motor de las políticas (0012): un host, rutas cerradas y redirecciones
//! solo dentro de la misma política.

use std::sync::Arc;

use ureq::http::Uri;
use ureq::http::uri::Scheme;

use crate::{Error, Method, Request, Response, Secret, Sender};

#[cfg(test)]
mod tests;

/// Los estados de redirección que sigue un GET. 304 no es uno: es la
/// respuesta a `If-None-Match`.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];
const MAX_REDIRECTS: u32 = 5;
/// `.`, `/` y `\` codificados, y `%` codificado (doble codificación).
const UNSAFE_ENCODED: [&str; 4] = ["%2e", "%2f", "%5c", "%25"];

/// Un método y una plantilla de ruta. En la plantilla, `{nombre}` es un
/// segmento variable y lo demás es fijo.
pub(crate) struct Route {
    method: Method,
    template: &'static str,
}

impl Route {
    pub(crate) const fn get(template: &'static str) -> Self {
        Self {
            method: Method::Get,
            template,
        }
    }

    pub(crate) const fn post(template: &'static str) -> Self {
        Self {
            method: Method::Post,
            template,
        }
    }
}

/// Una política: un solo host con HTTPS, una lista cerrada de rutas y una
/// credencial opcional. Sin `Debug`, porque lleva la credencial.
pub(crate) struct Policy {
    sender: Arc<dyn Sender>,
    host: String,
    routes: &'static [Route],
    bearer: Option<Secret>,
}

impl Policy {
    /// `host` va en minúsculas. Si viene de la config, lo valida antes la
    /// política concreta (0012).
    pub(crate) fn new(
        sender: Arc<dyn Sender>,
        host: &str,
        routes: &'static [Route],
        bearer: Option<Secret>,
    ) -> Self {
        Self {
            sender,
            host: host.to_owned(),
            routes,
            bearer,
        }
    }

    /// Revisa la petición, la envía y sigue las redirecciones permitidas.
    ///
    /// Solo un GET sigue una redirección, y solo si el destino cumple esta
    /// misma política. Como la política tiene un solo host, la credencial no
    /// va nunca a otro.
    pub(crate) fn send(
        &self,
        method: Method,
        url: &str,
        body: Option<&[u8]>,
    ) -> Result<Response, Error> {
        self.check(method, url)?;
        let mut url = url.to_owned();
        let mut redirects = 0;
        loop {
            let request = Request::new(method, &url, self.bearer.as_ref(), body);
            let response = self.sender.send(&request)?;
            if !REDIRECTS.contains(&response.status()) {
                return Ok(response);
            }
            if method != Method::Get {
                return Err(Error::Redirect);
            }
            if redirects == MAX_REDIRECTS {
                return Err(Error::TooManyRedirects);
            }
            let location = response.header("location").ok_or(Error::Redirect)?;
            let next = self.resolve(location);
            self.check(Method::Get, &next)?;
            url = next;
            redirects += 1;
        }
    }

    /// Una `Location` relativa (`/ruta`) queda en el host de la política. Las
    /// demás se revisan tal cual: `//otro-host` no tiene esquema y se rechaza.
    fn resolve(&self, location: &str) -> String {
        if location.starts_with('/') && !location.starts_with("//") {
            format!("https://{}{location}", self.host)
        } else {
            location.to_owned()
        }
    }

    /// Las reglas de 0012, en orden: URL bien formada, HTTPS, la autoridad
    /// igual al host (sin usuario ni puerto, ni siquiera vacío), ruta sin
    /// secuencias peligrosas y una ruta de la lista con ese método.
    fn check(&self, method: Method, url: &str) -> Result<(), Error> {
        if url.contains('#') {
            return Err(Error::InvalidUrl);
        }
        let uri: Uri = url.parse().map_err(|_| Error::InvalidUrl)?;
        let (Some(scheme), Some(authority)) = (uri.scheme(), uri.authority()) else {
            return Err(Error::InvalidUrl);
        };
        if *scheme != Scheme::HTTPS || authority.as_str() != self.host {
            return Err(Error::NotAllowed);
        }
        let path = uri.path();
        if is_unsafe(path) {
            return Err(Error::UnsafePath);
        }
        let allowed = self
            .routes
            .iter()
            .any(|route| route.method == method && matches(route.template, path));
        if allowed {
            Ok(())
        } else {
            Err(Error::NotAllowed)
        }
    }
}

/// `..`, `\` y sus formas codificadas, sin distinguir mayúsculas.
fn is_unsafe(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("..")
        || lower.contains('\\')
        || UNSAFE_ENCODED.iter().any(|seq| lower.contains(seq))
}

/// Un segmento `{nombre}` calza con un segmento de caracteres no reservados
/// de RFC 3986 (`A-Z a-z 0-9 . _ ~ -`), no vacío y distinto de `.` y `..`.
/// Sin `%XX`: una plantilla que necesite más lo declara (#14). Un segmento
/// fijo calza con el mismo texto. Mismo número de segmentos.
fn matches(template: &str, path: &str) -> bool {
    let mut wanted = template.split('/');
    let mut given = path.split('/');
    loop {
        match (wanted.next(), given.next()) {
            (None, None) => return true,
            (Some(want), Some(got)) => {
                let variable = want.starts_with('{') && want.ends_with('}');
                let ok = if variable {
                    is_variable_segment(got)
                } else {
                    want == got
                };
                if !ok {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

fn is_variable_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-'))
}
