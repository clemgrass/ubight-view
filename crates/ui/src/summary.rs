//! El texto que resume la fuente de datos. Provisorio: va en el centro hasta
//! que lleguen las pestañas (#29).

use app::Snapshot;

/// Lo que se muestra sin fuente de datos. Todavía no hay fuente real.
pub const NO_SOURCE: &str =
    "Todavía no hay una fuente de datos. Abre la app con --demo para ver datos de prueba.";

/// Resume una carga de la fuente demo: cuántas piezas de cada tipo trae.
pub fn demo(snapshot: &Snapshot) -> String {
    let parts = [
        count(snapshot.tickets.len(), "ticket", "tickets"),
        count(snapshot.pull_requests.len(), "PR", "PRs"),
        count(snapshot.groupings.len(), "agrupación", "agrupaciones"),
        count(
            snapshot.checks.len(),
            "ejecución de CI",
            "ejecuciones de CI",
        ),
        count(snapshot.alerts.len(), "alerta", "alertas"),
    ];
    let [first @ .., last] = parts;
    format!("Demo: {} y {last}.", first.join(", "))
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_demo_source() {
        assert_eq!(
            demo(&app::demo::snapshot()),
            "Demo: 20 tickets, 9 PRs, 8 agrupaciones, 5 ejecuciones de CI y 6 alertas."
        );
    }

    #[test]
    fn empty_snapshot_shows_zeros() {
        assert_eq!(
            demo(&Snapshot::default()),
            "Demo: 0 tickets, 0 PRs, 0 agrupaciones, 0 ejecuciones de CI y 0 alertas."
        );
    }

    #[test]
    fn one_of_each_is_singular() {
        let full = app::demo::snapshot();
        let one = Snapshot {
            tickets: full.tickets[..1].to_vec(),
            groupings: full.groupings[..1].to_vec(),
            pull_requests: full.pull_requests[..1].to_vec(),
            checks: full.checks[..1].to_vec(),
            alerts: full.alerts[..1].to_vec(),
        };
        assert_eq!(
            demo(&one),
            "Demo: 1 ticket, 1 PR, 1 agrupación, 1 ejecución de CI y 1 alerta."
        );
    }

    #[test]
    fn no_source_text_points_to_demo() {
        assert!(NO_SOURCE.contains("--demo"));
    }
}
