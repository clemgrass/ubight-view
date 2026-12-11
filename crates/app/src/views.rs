//! Las reglas de las vistas del panel izquierdo (#34): nombre y proyectos.
//! Las cumple `Sidebar` al crear, renombrar y borrar vistas y al agregar y
//! quitar proyectos. Guardarlas es de `config::Settings`.

use domain::View;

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

/// El nombre que se guarda para `name`, sin espacios al inicio ni al final.
/// Falla si queda vacío o si otra vista de `views` ya lo tiene, sin contar
/// `except` (la que se renombra).
///
/// Renombrar una vista a su propio nombre, o cambiarle solo las mayúsculas,
/// siempre vale. También si el archivo trae otra vista con el mismo nombre:
/// la app no las crea, pero las deja como vienen.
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

/// Con qué se comparan dos nombres: sin distinguir mayúsculas y con los
/// espacios juntados. "Mi  vista" y " mi vista" son el mismo. Sin normalizar
/// Unicode (NFC): pediría un crate.
fn key(name: &str) -> String {
    name.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}
