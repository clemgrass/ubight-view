//! Lo que las listas y el detalle necesitan además de los datos: el reloj, la
//! lista de bots y el filtro del panel izquierdo.

use domain::{Bots, Timestamp};

/// Cuántos días cuenta como nueva una alerta en "Te necesita" (decisión de
/// la IA, spec de #31). Cuando el estado guarde qué alerta ya vi (#32, #33),
/// cambia quién calcula el corte, no la regla de `domain`.
pub const NEW_ALERT_DAYS: i64 = 7;

const DAY: i64 = 24 * 3_600;

/// El entorno de una carga: el reloj y la lista de bots de la config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// El reloj: fija el año de las fechas y el corte de alerta nueva.
    pub now: Timestamp,
    /// Los logins que cuentan como bot (requisitos, "Bots"). Vienen de la
    /// config (#32).
    pub bots: Bots,
}

impl Context {
    /// Un contexto sin lista de bots: solo cuenta el tipo `Bot`.
    pub fn new(now: Timestamp) -> Self {
        Self {
            now,
            bots: Bots::default(),
        }
    }

    /// Desde cuándo una alerta es nueva: `now` menos `NEW_ALERT_DAYS`.
    pub fn since(&self) -> Timestamp {
        Timestamp::from_unix_seconds(self.now.unix_seconds() - NEW_ALERT_DAYS * DAY)
    }
}

/// Qué filas muestra el centro según lo elegido en el panel izquierdo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Todo lo abierto.
    All,
    /// Solo lo que cumple las reglas de "Te necesita".
    NeedsYou,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn since_is_seven_days_before_now() {
        let context = Context::new(Timestamp::from_unix_seconds(10 * DAY));

        assert_eq!(context.since(), Timestamp::from_unix_seconds(3 * DAY));
    }

    #[test]
    fn new_context_has_no_bot_list() {
        let context = Context::new(Timestamp::from_unix_seconds(0));

        assert_eq!(context.bots, Bots::default());
    }
}
