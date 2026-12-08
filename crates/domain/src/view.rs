//! La vista: una carpeta propia de la app con proyectos de cualquier servicio.

use crate::common::ItemRef;

/// Una vista del panel izquierdo (requisitos, "La bandeja").
///
/// Tiene un nombre libre y de 0 a n proyectos. Un proyecto es un `ItemRef`:
/// el servicio y su id, como `github` + `owner/repo` o `jira` + `CLAVE`. Un
/// proyecto puede estar en varias vistas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub name: String,
    pub projects: Vec<ItemRef>,
}
