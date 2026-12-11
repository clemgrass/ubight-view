//! Las reglas de las vistas del panel izquierdo (#34): nombre y proyectos.
//! Las cumple `Sidebar` al crear, renombrar y borrar vistas y al agregar y
//! quitar proyectos. Guardarlas es de `config::Settings`.

use domain::{ItemRef, View};

use crate::Snapshot;

/// Por qué no se hizo un cambio en las vistas. Es una regla que el usuario
/// no cumplió, no un fallo: no implementa `std::error::Error` y su texto
/// sale de `text` (así `app` no suma `thiserror` por un enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewError {
    /// El nombre está vacío o solo tiene espacios.
    Empty,
    /// Otra vista ya tiene ese nombre.
    Repeated,
    /// El proyecto ya está en esa vista.
    ProjectRepeated,
    /// La vista o el proyecto no existen.
    Missing,
}

impl ViewError {
    /// El aviso corto que ve el usuario.
    pub fn text(self) -> &'static str {
        match self {
            ViewError::Empty => "La vista necesita un nombre.",
            ViewError::Repeated => "Ya hay una vista con ese nombre.",
            ViewError::ProjectRepeated => "El proyecto ya está en la vista.",
            ViewError::Missing => "La vista o el proyecto ya no está.",
        }
    }
}

/// El nombre que se guarda para `name`, sin espacios ni caracteres invisibles
/// (`invisible`) al inicio ni al final. Falla si no queda nada visible o si
/// otra vista de `views` ya lo tiene, sin contar `except` (la que se
/// renombra).
///
/// Los invisibles de adentro se guardan: un emoji de familia une sus partes
/// con U+200D. Al comparar no cuentan (`key`).
///
/// Renombrar una vista a su propio nombre, o cambiarle solo las mayúsculas,
/// siempre vale. También si el archivo trae otra vista con el mismo nombre:
/// la app no las crea, pero las deja como vienen.
pub(crate) fn clean_name(
    name: &str,
    views: &[View],
    except: Option<usize>,
) -> Result<String, ViewError> {
    let name = name.trim_matches(|c: char| c.is_whitespace() || invisible(c));
    if name.chars().all(|c| c.is_whitespace() || invisible(c)) {
        return Err(ViewError::Empty);
    }
    let wanted = key(name);
    let own = except
        .and_then(|i| views.get(i))
        .is_some_and(|view| key(&view.name) == wanted);
    let taken = !own
        && views
            .iter()
            .enumerate()
            .any(|(i, view)| Some(i) != except && key(&view.name) == wanted);
    if taken {
        return Err(ViewError::Repeated);
    }
    Ok(name.to_owned())
}

/// Con qué se comparan dos nombres: sin distinguir mayúsculas, sin
/// caracteres invisibles y con los espacios juntados. "Mi  vista",
/// " mi vista" y "Mi\u{200B} vista" son el mismo. Sin normalizar Unicode
/// (NFC): pediría un crate.
fn key(name: &str) -> String {
    let visible: String = name.chars().filter(|&c| !invisible(c)).collect();
    visible
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Un carácter que no se ve y que `trim` no quita: los de control y los de
/// formato de ancho cero (U+200B, U+200C, U+200D, U+2060 y U+FEFF). Pegados
/// solos, darían una vista con el nombre en blanco.
fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}'
        )
}

/// Los proyectos que la app conoce: el de cada pieza de `snapshot` (la caché
/// o el demo) y los de `views`. Sin repetidos y ordenados por id sin
/// distinguir mayúsculas, después por servicio y al final por id exacto.
/// De aquí se eligen los que se agregan a una vista (#34).
pub fn known_projects(snapshot: &Snapshot, views: &[View]) -> Vec<ItemRef> {
    let mut known: Vec<ItemRef> = snapshot
        .tickets
        .iter()
        .map(|t| &t.project)
        .chain(snapshot.groupings.iter().filter_map(|g| g.project.as_ref()))
        .chain(snapshot.pull_requests.iter().map(|p| &p.project))
        .chain(snapshot.checks.iter().map(|c| &c.project))
        .chain(snapshot.alerts.iter().map(|a| &a.project))
        .chain(snapshot.unavailable.iter().map(|u| &u.project))
        .chain(views.iter().flat_map(|v| &v.projects))
        .cloned()
        .collect();
    known.sort_by(|a, b| {
        a.id.to_lowercase()
            .cmp(&b.id.to_lowercase())
            .then_with(|| a.service.as_str().cmp(b.service.as_str()))
            .then_with(|| a.id.cmp(&b.id))
    });
    known.dedup();
    known
}

#[cfg(test)]
mod tests {
    use domain::ServiceId;

    use super::*;
    use crate::{Capability, Reason, Unavailable, demo};

    fn github(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("github"), id)
    }

    fn jira(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("jira"), id)
    }

    /// Un snapshot con solo capacidades no disponibles: la pieza más corta
    /// que lleva un proyecto.
    fn with_projects(projects: &[ItemRef]) -> Snapshot {
        Snapshot {
            unavailable: projects
                .iter()
                .map(|project| Unavailable {
                    capability: Capability::Security,
                    project: project.clone(),
                    reason: Reason::NoPermission,
                })
                .collect(),
            ..Snapshot::default()
        }
    }

    fn view(name: &str, projects: Vec<ItemRef>) -> View {
        View {
            name: name.to_owned(),
            projects,
        }
    }

    #[test]
    fn the_demo_knows_its_three_projects() {
        assert_eq!(
            known_projects(&demo::snapshot(), &[]),
            [jira("DEMO"), github("demo/bandeja"), github("demo/motor")]
        );
    }

    #[test]
    fn projects_of_the_views_count_too() {
        let views = [view("Otra", vec![github("demo/solo-en-vista")])];

        assert_eq!(
            known_projects(&Snapshot::default(), &views),
            [github("demo/solo-en-vista")]
        );
    }

    #[test]
    fn nothing_known_gives_an_empty_list() {
        assert_eq!(known_projects(&Snapshot::default(), &[]), []);
        assert_eq!(
            known_projects(&Snapshot::default(), &[view("Vacía", Vec::new())]),
            []
        );
    }

    #[test]
    fn a_project_is_listed_once() {
        let snapshot = with_projects(&[github("demo/uno"), github("demo/uno")]);
        let views = [
            view("A", vec![github("demo/uno")]),
            view("B", vec![github("demo/uno"), jira("demo/uno")]),
        ];

        assert_eq!(
            known_projects(&snapshot, &views),
            // El mismo id en otro servicio es otro proyecto.
            [github("demo/uno"), jira("demo/uno")]
        );
    }

    // --- Caracteres invisibles en el nombre (#34) ---

    const INVISIBLE: [char; 6] = [
        '\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{FEFF}', '\u{7}',
    ];

    #[test]
    fn a_name_with_only_invisible_characters_is_empty() {
        for c in INVISIBLE {
            let name = format!(" {c}{c} ");
            assert_eq!(clean_name(&name, &[], None), Err(ViewError::Empty), "{c:?}");
        }
    }

    #[test]
    fn invisible_characters_do_not_make_a_name_different() {
        let views = [view("Ideas", Vec::new())];

        for c in INVISIBLE {
            for name in [
                format!("Ideas{c}"),
                format!("{c}ideas"),
                format!("Id{c}eas"),
            ] {
                assert_eq!(
                    clean_name(&name, &views, None),
                    Err(ViewError::Repeated),
                    "{name:?}"
                );
            }
        }
    }

    #[test]
    fn invisible_characters_around_the_name_are_not_saved() {
        assert_eq!(
            clean_name("\u{FEFF}Producto\u{200B} ", &[], None),
            Ok("Producto".to_owned())
        );
    }

    #[test]
    fn accents_and_joined_emoji_are_kept() {
        assert_eq!(
            clean_name("Diseño y acción", &[], None),
            Ok("Diseño y acción".to_owned())
        );
        // Un emoji de familia une sus partes con U+200D: adentro se queda.
        let family = "Casa \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert_eq!(clean_name(family, &[], None), Ok(family.to_owned()));
    }

    #[test]
    fn the_order_ignores_case_then_service_then_exact_id() {
        let snapshot = with_projects(&[
            github("demo/zeta"),
            jira("ALFA"),
            github("demo/Beta"),
            github("Demo/beta"),
            github("alfa"),
        ]);

        assert_eq!(
            known_projects(&snapshot, &[]),
            [
                github("alfa"),
                jira("ALFA"),
                github("Demo/beta"),
                github("demo/Beta"),
                github("demo/zeta"),
            ]
        );
    }
}
