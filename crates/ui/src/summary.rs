//! Lo que muestra el centro sin fuente de datos. Con `--demo` no sale: las
//! pestañas muestran los datos (#29).

use std::time::{SystemTime, UNIX_EPOCH};

use app::Timestamp;

/// Lo que se muestra sin fuente de datos. Todavía no hay fuente real.
pub const NO_SOURCE: &str =
    "Todavía no hay una fuente de datos. Abre la app con --demo para ver datos de prueba.";

/// El resumen sin fuente de datos, con el aviso de la config primero si lo
/// hay (#32).
pub fn without_source(notice: Option<&str>) -> String {
    match notice {
        Some(notice) => format!("{notice} {NO_SOURCE}"),
        None => NO_SOURCE.to_owned(),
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

    #[test]
    fn no_source_text_points_to_demo() {
        assert!(NO_SOURCE.contains("--demo"));
    }

    #[test]
    fn without_notice_is_just_no_source() {
        assert_eq!(without_source(None), NO_SOURCE);
    }

    #[test]
    fn config_notice_goes_first() {
        let text = without_source(Some("No se usa la config: x."));

        assert_eq!(text, format!("No se usa la config: x. {NO_SOURCE}"));
    }
}
