//! Modo claro u oscuro de la bandeja (requisitos, "Colores").
//!
//! Al primer arranque sigue al sistema. Cuando la persona elige con el botón,
//! deja de seguirlo. Guardar la elección es de la config (#32).

/// El modo y si todavía sigue al sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Appearance {
    dark: bool,
    follows_system: bool,
}

impl Appearance {
    /// Arranca siguiendo al sistema. `system_dark` es lo que dice el sistema;
    /// un esquema desconocido llega como claro.
    pub fn follow(system_dark: bool) -> Self {
        Self {
            dark: system_dark,
            follows_system: true,
        }
    }

    pub fn is_dark(self) -> bool {
        self.dark
    }

    pub fn follows_system(self) -> bool {
        self.follows_system
    }

    /// El sistema cambió de esquema. Solo cuenta si nadie eligió. Devuelve
    /// `true` si el modo cambió.
    pub fn system_changed(&mut self, system_dark: bool) -> bool {
        if !self.follows_system || self.dark == system_dark {
            return false;
        }
        self.dark = system_dark;
        true
    }

    /// El botón de modo: cambia al otro y deja de seguir al sistema.
    pub fn toggle(&mut self) {
        self.set(!self.dark);
    }

    /// Fija un modo, como `--dark`, y deja de seguir al sistema.
    pub fn set(&mut self, dark: bool) {
        self.dark = dark;
        self.follows_system = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_the_system_scheme() {
        assert!(Appearance::follow(true).is_dark());
        assert!(!Appearance::follow(false).is_dark());
        assert!(Appearance::follow(true).follows_system());
    }

    #[test]
    fn follows_the_system_until_someone_chooses() {
        let mut mode = Appearance::follow(false);

        assert!(mode.system_changed(true));
        assert!(mode.is_dark());
        assert!(
            !mode.system_changed(true),
            "el mismo esquema no cambia nada"
        );
        assert!(mode.system_changed(false));
        assert!(!mode.is_dark());
    }

    #[test]
    fn toggle_stops_following_the_system() {
        let mut mode = Appearance::follow(false);
        mode.toggle();

        assert!(mode.is_dark());
        assert!(!mode.follows_system());
        assert!(!mode.system_changed(false));
        assert!(mode.is_dark());

        mode.toggle();
        assert!(!mode.is_dark());
    }

    #[test]
    fn set_fixes_the_mode_even_if_it_is_the_same() {
        let mut mode = Appearance::follow(true);
        mode.set(true);

        assert!(mode.is_dark());
        assert!(!mode.follows_system());
        assert!(!mode.system_changed(false));
        assert!(mode.is_dark());
    }
}
