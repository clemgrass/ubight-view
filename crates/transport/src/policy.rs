//! El motor de las políticas (0012): un host, rutas cerradas y redirecciones
//! solo dentro de la misma política.

use std::sync::Arc;

use ureq::http::Uri;
use ureq::http::uri::Scheme;

use crate::{Error, Method, Request, Response, Secret, Sender, graphql};

#[cfg(test)]
mod tests;

/// Los estados de redirección que sigue un GET. 304 no es uno: es la
/// respuesta a `If-None-Match`.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];
const MAX_REDIRECTS: u32 = 5;
/// `.`, `/` y `\` codificados, y `%` codificado (doble codificación).
const UNSAFE_ENCODED: [&str; 4] = ["%2e", "%2f", "%5c", "%25"];

/// Una clave aceptada en el query string de una ruta. Si es obligatoria,
/// viene una vez, con ese valor exacto y sin codificar (0014).
#[derive(Clone, Copy)]
pub(crate) struct Param {
    key: &'static str,
    required: Option<&'static str>,
}

impl Param {
    pub(crate) const fn optional(key: &'static str) -> Self {
        Self {
            key,
            required: None,
        }
    }

    pub(crate) const fn required(key: &'static str, value: &'static str) -> Self {
        Self {
            key,
            required: Some(value),
        }
    }
}

/// Lo que acepta una ruta en el cuerpo.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    /// Cualquier cuerpo, o ninguno.
    Any,
    /// Un documento GraphQL de solo lectura (0012).
    GraphqlQuery,
}

/// Un método, una plantilla de ruta, las claves del query string y la regla
/// del cuerpo. En la plantilla, `{nombre}` es un segmento variable y lo demás
/// es fijo. Sin claves, la ruta no acepta query string.
pub(crate) struct Route {
    method: Method,
    template: &'static str,
    params: &'static [Param],
    body: Body,
}

impl Route {
    pub(crate) const fn get(template: &'static str) -> Self {
        Self::new(Method::Get, template)
    }

    pub(crate) const fn post(template: &'static str) -> Self {
        Self::new(Method::Post, template)
    }

    const fn new(method: Method, template: &'static str) -> Self {
        Self {
            method,
            template,
            params: &[],
            body: Body::Any,
        }
    }

    /// Las claves que acepta el query string.
    pub(crate) const fn query(self, params: &'static [Param]) -> Self {
        Self { params, ..self }
    }

    /// La regla del cuerpo.
    pub(crate) const fn body(self, body: Body) -> Self {
        Self { body, ..self }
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
        self.check(method, url, body)?;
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
            self.check(Method::Get, &next, None)?;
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

    /// Las reglas de 0012 y 0014, en orden: URL bien formada, HTTPS, la
    /// autoridad igual al host (sin usuario ni puerto, ni siquiera vacío), ruta
    /// sin secuencias peligrosas, una ruta de la lista con ese método, su query
    /// string y su regla del cuerpo.
    fn check(&self, method: Method, url: &str, body: Option<&[u8]>) -> Result<(), Error> {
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
        let route = self
            .routes
            .iter()
            .find(|route| route.method == method && matches(route.template, path))
            .ok_or(Error::NotAllowed)?;
        if !query_allowed(route.params, uri.query()) {
            return Err(Error::NotAllowed);
        }
        if route.body == Body::GraphqlQuery && !body.is_some_and(graphql::is_read_only_body) {
            return Err(Error::GraphqlNotAllowed);
        }
        Ok(())
    }
}

/// El query string de 0014, en orden: cada par trae `=`; la clave está tal
/// cual en la lista (una clave codificada nunca calza) y no se repite; el
/// valor de una obligatoria es el exacto, y el de las demás es seguro; al
/// final, están todas las obligatorias.
fn query_allowed(params: &[Param], query: Option<&str>) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for pair in query.into_iter().flat_map(|query| query.split('&')) {
        let Some((key, value)) = pair.split_once('=') else {
            return false;
        };
        let Some(param) = params.iter().find(|param| param.key == key) else {
            return false;
        };
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        let ok = match param.required {
            Some(wanted) => value == wanted,
            None => is_safe_value(value),
        };
        if !ok {
            return false;
        }
    }
    params
        .iter()
        .all(|param| param.required.is_none() || seen.contains(&param.key))
}

/// Caracteres no reservados de RFC 3986 o `%XX` con dos dígitos
/// hexadecimales que no sea un carácter de control (así no pasa un CRLF
/// codificado). Puede ser vacío.
fn is_safe_value(value: &str) -> bool {
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        let ok = if byte == b'%' {
            let high = bytes.next().and_then(hex);
            let low = bytes.next().and_then(hex);
            match (high, low) {
                (Some(high), Some(low)) => {
                    let decoded = high * 16 + low;
                    !decoded.is_ascii_control()
                }
                _ => false,
            }
        } else {
            is_unreserved(byte)
        };
        if !ok {
            return false;
        }
    }
    true
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

/// `A-Z a-z 0-9 . _ ~ -` (RFC 3986).
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'~' | b'-')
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
    !segment.is_empty() && segment != "." && segment != ".." && segment.bytes().all(is_unreserved)
}
