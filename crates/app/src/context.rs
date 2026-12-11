//! Lo que las listas y el detalle necesitan además de los datos: el reloj, la
//! lista de bots y el filtro del panel izquierdo.

use domain::{Bots, ItemRef, Timestamp, WebHosts};

/// Cuántos días cuenta como nueva una alerta en "Te necesita" (decisión de
/// la IA, spec de #31). Cuando el estado guarde qué alerta ya vi, cambia
/// quién calcula el corte, no la regla de `domain` (decisión del dueño en
/// #33). #33 dejó el estado listo, pero ninguna parte de la UI marca una
/// alerta como vista todavía.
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
    /// Los hosts de las páginas de cada servicio: solo una URL con uno de
    /// ellos se abre en el navegador (#65). En `--demo`, los `.example`; con
    /// servicios reales vienen de la config (#32).
    pub web_hosts: WebHosts,
}

impl Context {
    /// Un contexto sin lista de bots, donde solo cuenta el tipo `Bot`, y sin
    /// hosts: nada se abre en el navegador.
    pub fn new(now: Timestamp) -> Self {
        Self {
            now,
            bots: Bots::default(),
            web_hosts: WebHosts::default(),
        }
    }

    /// Desde cuándo una alerta es nueva: `now` menos `NEW_ALERT_DAYS`.
    pub fn since(&self) -> Timestamp {
        Timestamp::from_unix_seconds(self.now.unix_seconds() - NEW_ALERT_DAYS * DAY)
    }
}

/// Qué filas muestra el centro según lo elegido en el panel izquierdo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    /// Todo lo abierto, de todos los proyectos.
    All,
    /// Solo lo que cumple las reglas de "Te necesita", de todos los
    /// proyectos.
    NeedsYou,
    /// Lo abierto de estos proyectos: los de una vista o uno solo (#63).
    /// Vacía, no entra nada.
    Projects(Vec<ItemRef>),
}

impl Filter {
    /// Si aplica las reglas de "Te necesita".
    pub(crate) fn needs_you(&self) -> bool {
        matches!(self, Self::NeedsYou)
    }

    /// Si entra una pieza de `project`. "Todo" y "Te necesita" miran todos
    /// los proyectos. Una pieza sin proyecto, como un sprint, no entra en una
    /// vista ni en un proyecto.
    pub(crate) fn includes(&self, project: Option<&ItemRef>) -> bool {
        match self {
            Self::All | Self::NeedsYou => true,
            Self::Projects(projects) => project.is_some_and(|p| projects.contains(p)),
        }
    }

    /// Si las filas dicen de qué proyecto son: el alcance tiene más de uno.
    /// "Todo" y "Te necesita" cuentan como más de uno siempre, aunque el
    /// snapshot traiga uno solo, para que el subtítulo no cambie con un
    /// refresco.
    pub(crate) fn names_projects(&self) -> bool {
        match self {
            Self::All | Self::NeedsYou => true,
            Self::Projects(projects) => projects.len() > 1,
        }
    }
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
    fn new_context_has_no_bot_list_nor_web_hosts() {
        let context = Context::new(Timestamp::from_unix_seconds(0));

        assert_eq!(context.bots, Bots::default());
        assert_eq!(context.web_hosts, WebHosts::default());
    }

    // --- Alcance (#63) ---

    fn github(id: &str) -> ItemRef {
        ItemRef::new(domain::ServiceId::new("github"), id)
    }

    fn uno_y_dos() -> Filter {
        Filter::Projects(vec![github("demo/uno"), github("demo/dos")])
    }

    #[test]
    fn projects_include_their_own() {
        assert!(uno_y_dos().includes(Some(&github("demo/uno"))));
        assert!(uno_y_dos().includes(Some(&github("demo/dos"))));
    }

    #[test]
    fn all_and_needs_you_include_any_project_and_none() {
        for filter in [Filter::All, Filter::NeedsYou] {
            assert!(filter.includes(Some(&github("demo/otro"))), "{filter:?}");
            assert!(filter.includes(None), "{filter:?}");
        }
    }

    #[test]
    fn projects_do_not_include_others_nor_a_piece_without_project() {
        let same_id_in_jira = ItemRef::new(domain::ServiceId::new("jira"), "demo/uno");

        assert!(!uno_y_dos().includes(Some(&github("demo/otro"))));
        assert!(!uno_y_dos().includes(Some(&same_id_in_jira)));
        // Un sprint cuelga de un board: solo entra en "Todo".
        assert!(!uno_y_dos().includes(None));
    }

    #[test]
    fn empty_projects_include_nothing() {
        let empty = Filter::Projects(Vec::new());

        assert!(!empty.includes(Some(&github("demo/uno"))));
        assert!(!empty.includes(None));
    }

    #[test]
    fn only_needs_you_applies_its_rules() {
        assert!(Filter::NeedsYou.needs_you());
        assert!(!Filter::All.needs_you());
        assert!(!uno_y_dos().needs_you());
    }

    #[test]
    fn rows_name_their_project_with_more_than_one() {
        assert!(Filter::All.names_projects());
        assert!(Filter::NeedsYou.names_projects());
        assert!(uno_y_dos().names_projects());
        assert!(!Filter::Projects(vec![github("demo/uno")]).names_projects());
        assert!(!Filter::Projects(Vec::new()).names_projects());
    }
}
