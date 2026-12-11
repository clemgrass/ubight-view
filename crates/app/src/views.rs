//! Las reglas de las vistas del panel izquierdo (#34): nombre y proyectos.
//! Las cumple `Sidebar` al crear, renombrar y borrar vistas y al agregar y
//! quitar proyectos. Guardarlas es de `config::Settings`.

use std::fmt;

use domain::View;

/// Por qué no se hizo un cambio en las vistas. El texto es el que ve el
/// usuario.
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

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ViewError::Empty => "La vista necesita un nombre.",
            ViewError::Repeated => "Ya hay una vista con ese nombre.",
            ViewError::ProjectRepeated => "El proyecto ya está en la vista.",
            ViewError::Missing => "La vista o el proyecto ya no está.",
        })
    }
}

impl std::error::Error for ViewError {}

/// El nombre que se guarda para `name`, sin espacios al inicio ni al final.
/// Falla si queda vacío o si otra vista de `views` ya lo tiene, sin contar
/// `except` (la que se renombra: cambiarle solo las mayúsculas vale).
pub(crate) fn clean_name(
    name: &str,
    views: &[View],
    except: Option<usize>,
) -> Result<String, ViewError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ViewError::Empty);
    }
    let wanted = key(name);
    let taken = views
        .iter()
        .enumerate()
        .any(|(i, view)| Some(i) != except && key(&view.name) == wanted);
    if taken {
        return Err(ViewError::Repeated);
    }
    Ok(name.to_owned())
}

/// Con qué se comparan dos nombres: sin distinguir mayúsculas y con los
/// espacios juntados. "Mi  vista" y " mi vista" son el mismo. Sin normalizar
/// Unicode (NFC): pediría un crate.
fn key(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}
