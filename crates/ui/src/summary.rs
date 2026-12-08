//! Lo que muestra el centro sin fuente de datos. Con `--demo` no sale: las
//! pestañas muestran los datos (#29).

use std::time::{SystemTime, UNIX_EPOCH};

use domain::Timestamp;

/// Lo que se muestra sin fuente de datos. Todavía no hay fuente real.
pub const NO_SOURCE: &str =
    "Todavía no hay una fuente de datos. Abre la app con --demo para ver datos de prueba.";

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
}
