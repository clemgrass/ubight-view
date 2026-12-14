//! El valor de una credencial, opaco (0012).

/// Guarda el valor de una credencial.
///
/// Sin `Debug`, `Display`, `Clone` ni `Serialize`: el valor no se imprime ni
/// se copia por descuido. Lo leen solo `transport` (cabecera y refresh) y
/// `auth` (llavero), con [`Secret::expose_secret`]. `scripts/no-expose-secret.sh`
/// falla si otro crate lo llama.
///
/// Se crea y se mueve sin leerlo:
///
/// ```
/// let secret = transport::Secret::new(String::from("valor-inventado"));
/// let moved = secret;
/// # drop(moved);
/// ```
///
/// No implementa `Debug`:
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>(_: &T) {}
/// needs_debug(&transport::Secret::new(String::from("valor-inventado")));
/// ```
///
/// Ni `Display`:
///
/// ```compile_fail
/// fn needs_display<T: std::fmt::Display>(_: &T) {}
/// needs_display(&transport::Secret::new(String::from("valor-inventado")));
/// ```
///
/// Ni `Clone`:
///
/// ```compile_fail
/// fn needs_clone<T: Clone>(_: &T) {}
/// needs_clone(&transport::Secret::new(String::from("valor-inventado")));
/// ```
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// Lee el valor. Solo en `transport` y `auth` (0012).
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}
