//! Piezas que comparten todos los tipos neutrales.

/// Nombre de un servicio, como `"github"` o `"jira"`.
///
/// Es texto y no un `enum`: sumar un servicio no toca `domain` (0012).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServiceId(String);

impl ServiceId {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Referencia a una pieza de un servicio: un ticket, una agrupación, un PR…
///
/// Es el id estable de cada tipo y la forma de todo vínculo. Un vínculo es
/// opcional: si el destino no está cargado, no se muestra (0012).
///
/// El `id` lo arma el crate del servicio. Es único dentro del servicio, también
/// entre tipos distintos (por ejemplo `owner/repo#12` o `sprint:42`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemRef {
    pub service: ServiceId,
    pub id: String,
}

impl ItemRef {
    pub fn new(service: ServiceId, id: impl Into<String>) -> Self {
        Self {
            service,
            id: id.into(),
        }
    }
}

/// Un instante en segundos Unix, en UTC.
///
/// Cada servicio convierte su formato. Una fecha sin hora queda a las 00:00 UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    pub const fn from_unix_seconds(seconds: i64) -> Self {
        Self(seconds)
    }

    pub fn unix_seconds(self) -> i64 {
        self.0
    }
}

/// Una persona en un servicio.
///
/// En GitHub, `id` y `name` son el login. En Jira, `accountId` y `displayName`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
}
