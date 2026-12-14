//! Errores de `transport`. Cortos y sin datos: ninguno lleva la URL ni el
//! valor de un `Secret`.

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("la URL no es válida")]
    InvalidUrl,
    #[error("la política no permite esta petición")]
    NotAllowed,
    #[error("la ruta trae una secuencia no permitida")]
    UnsafePath,
    #[error("la consulta GraphQL no está permitida")]
    GraphqlNotAllowed,
    #[error("la redirección no está permitida")]
    Redirect,
    #[error("demasiadas redirecciones")]
    TooManyRedirects,
    #[error("no se pudo conectar")]
    Network,
    #[error("no se pudo leer la respuesta")]
    Body,
}
