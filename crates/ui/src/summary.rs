//! Lo que muestra el centro arriba de las pestañas sin `--demo`: el aviso de
//! la config y de dónde salen los datos. Con `--demo` no sale (#29).

use std::time::{SystemTime, UNIX_EPOCH};

use app::Timestamp;

/// Lo que se muestra sin fuente de datos ni caché. Todavía no hay fuente
/// real.
pub const NO_SOURCE: &str =
    "Todavía no hay una fuente de datos. Abre la app con --demo para ver datos de prueba.";

/// Con qué se arma el resumen sin `--demo`. El aviso lo pone la config al
/// dibujar: cambia si un guardado falla (#34).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    /// Cuándo se guardó la caché que se muestra.
    pub cached_at: Option<Timestamp>,
    /// El reloj al abrir.
    pub now: Timestamp,
}

/// El resumen sin `--demo`: el aviso de la config primero si lo hay (#32), y
/// después la fecha de la caché que se muestra (#33) o `NO_SOURCE`.
pub fn text(notice: Option<&str>, cached_at: Option<Timestamp>, now: Timestamp) -> String {
    let source = match cached_at {
        Some(at) => format!(
            "Datos guardados el {}. Todavía no hay una fuente de datos para actualizarlos.",
            app::dates::short(at, now)
        ),
        None => NO_SOURCE.to_owned(),
    };
    match notice {
        Some(notice) => format!("{notice} {source}"),
        None => source,
    }
}

/// El reloj del sistema al abrir, para las fechas sin `--demo`. Antes de 1970
/// o más allá de `i64` queda en 0: con la lista vacía, no se ve.
pub fn system_now() -> Timestamp {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0);
    Timestamp::from_unix_seconds(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-08 12:00 UTC, como `demo::now()`.
    fn saved() -> Timestamp {
        Timestamp::from_unix_seconds(1_796_731_200)
    }

    fn later() -> Timestamp {
        Timestamp::from_unix_seconds(saved().unix_seconds() + 3 * 86_400)
    }

    #[test]
    fn no_source_text_points_to_demo() {
        assert!(NO_SOURCE.contains("--demo"));
    }

    #[test]
    fn without_notice_nor_cache_is_just_no_source() {
        assert_eq!(text(None, None, later()), NO_SOURCE);
    }

    #[test]
    fn config_notice_goes_first() {
        let text = text(Some("No se usa la config: x."), None, later());

        assert_eq!(text, format!("No se usa la config: x. {NO_SOURCE}"));
    }

    #[test]
    fn with_cache_it_says_when_the_data_was_saved() {
        assert_eq!(
            text(None, Some(saved()), later()),
            "Datos guardados el 8 dic. Todavía no hay una fuente de datos para actualizarlos."
        );
    }

    #[test]
    fn with_cache_and_notice_the_notice_goes_first() {
        assert_eq!(
            text(Some("No se usa la config: x."), Some(saved()), later()),
            "No se usa la config: x. Datos guardados el 8 dic. Todavía no hay una fuente de datos para actualizarlos."
        );
    }

    #[test]
    fn a_cache_from_another_year_names_the_year() {
        let next_year = Timestamp::from_unix_seconds(saved().unix_seconds() + 40 * 86_400);

        assert!(
            text(None, Some(saved()), next_year).starts_with("Datos guardados el 8 dic 2026."),
            "{}",
            text(None, Some(saved()), next_year)
        );
    }
}
