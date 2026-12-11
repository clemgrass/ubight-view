//! Los errores de la config: cortos, en español y sin valores del archivo.

use std::io;

/// Por qué no se pudo leer o guardar la config, o guardar la caché o el
/// estado. Leer la caché o el estado nunca falla: lo que no sirve se
/// descarta (`Loaded::Discarded`).
///
/// Ningún mensaje cita un valor del archivo, ni el texto de `toml`, que sí lo
/// cita: un token pegado por error saldría en el aviso o en stderr. Solo la
/// línea.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no se pudo leer la config")]
    Read(#[source] io::Error),
    #[error("la config no es texto UTF-8")]
    NotText,
    #[error("{}", invalid(*line))]
    Invalid { line: Option<usize> },
    #[error("la versión de la config no es válida")]
    Version,
    #[error("la config es de una versión más nueva de ubight-view")]
    Future,
    #[error("no se pudo guardar la config")]
    Write(#[source] io::Error),
    /// `config.toml` es un enlace roto, un ciclo o una cadena de más de 40
    /// enlaces (#34). Guardar no crea el destino.
    #[error("el enlace de la config no lleva a un archivo")]
    Link,
    #[error("no se pudo guardar la caché")]
    WriteCache(#[source] io::Error),
    #[error("no se pudo guardar el estado")]
    WriteState(#[source] io::Error),
}

fn invalid(line: Option<usize>) -> String {
    match line {
        Some(line) => format!("la config no es válida en la línea {line}"),
        None => "la config no es válida".to_owned(),
    }
}

/// El error de `toml` sin su mensaje: solo la línea donde empieza, contada
/// desde 1.
pub(crate) fn from_toml(text: &str, error: &toml::de::Error) -> Error {
    let line = error.span().map(|span| {
        let start = span.start.min(text.len());
        text.as_bytes()[..start]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1
    });
    Error::Invalid { line }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_short_spanish() {
        assert_eq!(
            Error::Invalid { line: Some(3) }.to_string(),
            "la config no es válida en la línea 3"
        );
        assert_eq!(
            Error::Invalid { line: None }.to_string(),
            "la config no es válida"
        );
        assert_eq!(
            Error::Future.to_string(),
            "la config es de una versión más nueva de ubight-view"
        );
        assert_eq!(
            Error::Read(io::Error::other("x")).to_string(),
            "no se pudo leer la config"
        );
        assert_eq!(
            Error::Link.to_string(),
            "el enlace de la config no lleva a un archivo"
        );
        assert_eq!(
            Error::WriteCache(io::Error::other("x")).to_string(),
            "no se pudo guardar la caché"
        );
        assert_eq!(
            Error::WriteState(io::Error::other("x")).to_string(),
            "no se pudo guardar el estado"
        );
    }
}
