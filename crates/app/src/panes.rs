//! Los anchos de los tres paneles y sus límites (requisitos, "La bandeja").
//!
//! La UI avisa cuánto se arrastró un borde y el ancho de la ventana; aquí se
//! decide el ancho de cada panel (0017). Valores en píxeles lógicos, de
//! `docs/diseno/README.md`.

/// Ancho de cada borde arrastrable.
pub const BORDER: f32 = 5.0;
/// Panel izquierdo: al abrir, mínimo y máximo.
pub const LEFT_START: f32 = 250.0;
pub const LEFT_MIN: f32 = 180.0;
pub const LEFT_MAX: f32 = 420.0;
/// Panel izquierdo plegado: solo íconos.
pub const LEFT_FOLDED: f32 = 56.0;
/// Centro: al abrir, mínimo y máximo.
pub const CENTER_START: f32 = 470.0;
pub const CENTER_MIN: f32 = 280.0;
pub const CENTER_MAX: f32 = 900.0;
/// Derecho: toma lo que queda, con este mínimo si la ventana alcanza.
pub const RIGHT_MIN: f32 = 300.0;

/// Cuál borde se arrastra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Border {
    /// Entre el panel izquierdo y el centro.
    Left,
    /// Entre el centro y el derecho.
    Center,
}

/// Los anchos que se dibujan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widths {
    pub left: f32,
    pub center: f32,
    pub right: f32,
}

/// Los anchos pedidos, si el panel izquierdo está plegado y si el detalle
/// está oculto. Los que se dibujan salen de `widths`, que los ajusta a la
/// ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panes {
    left: f32,
    center: f32,
    folded: bool,
    detail_hidden: bool,
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            left: LEFT_START,
            center: CENTER_START,
            folded: false,
            detail_hidden: false,
        }
    }
}

impl Panes {
    pub fn is_folded(&self) -> bool {
        self.folded
    }

    /// El botón de menú: pliega o despliega el panel izquierdo.
    pub fn toggle_folded(&mut self) {
        self.folded = !self.folded;
    }

    /// Si el panel derecho, el detalle, se ve.
    pub fn is_detail_open(&self) -> bool {
        !self.detail_hidden
    }

    /// La `×` del detalle lo oculta; el botón del centro lo vuelve a mostrar.
    pub fn toggle_detail(&mut self) {
        self.detail_hidden = !self.detail_hidden;
    }

    /// Los anchos para una ventana de `window` de ancho. Si no caben, achica
    /// primero el centro y después el izquierdo, hasta sus mínimos. El derecho
    /// se queda con el resto, nunca negativo.
    ///
    /// Con el detalle oculto, el derecho mide 0, su borde no está y el centro
    /// toma todo lo que queda, sin su máximo.
    pub fn widths(&self, window: f32) -> Widths {
        if self.detail_hidden {
            let room = window - BORDER;
            let mut left = if self.folded { LEFT_FOLDED } else { self.left };
            if !self.folded {
                left = left.min(room - CENTER_MIN).max(LEFT_MIN);
            }
            return Widths {
                left,
                center: (room - left).max(CENTER_MIN),
                right: 0.0,
            };
        }
        // Lo que pueden ocupar el izquierdo y el centro sin quitarle su
        // mínimo al derecho.
        let room = window - 2.0 * BORDER - RIGHT_MIN;
        let mut left = if self.folded { LEFT_FOLDED } else { self.left };
        let center = self.center.min(room - left).max(CENTER_MIN);
        if !self.folded {
            left = left.min(room - center).max(LEFT_MIN);
        }
        Widths {
            left,
            center,
            right: (window - 2.0 * BORDER - left - center).max(0.0),
        }
    }

    /// Arrastra un borde `delta` píxeles: positivo hacia la derecha. El
    /// derecho conserva su mínimo. Devuelve `true` si cambió un ancho.
    pub fn drag(&mut self, border: Border, delta: f32, window: f32) -> bool {
        if !delta.is_finite() {
            return false;
        }
        let now = self.widths(window);
        // Lo que pueden ocupar el izquierdo y el centro.
        let room = if self.detail_hidden {
            window - BORDER
        } else {
            window - 2.0 * BORDER - RIGHT_MIN
        };
        // El centro que el izquierdo tiene que respetar: oculto el detalle,
        // el centro se estira y solo cuenta su mínimo.
        let center_floor = if self.detail_hidden {
            CENTER_MIN
        } else {
            now.center
        };
        match border {
            Border::Left if self.folded => false,
            Border::Center if self.detail_hidden => false,
            Border::Left => {
                let left = (now.left + delta)
                    .min(LEFT_MAX)
                    .min(room - center_floor)
                    .max(LEFT_MIN);
                // Sin cambio no se guarda: el ancho dibujado puede venir
                // achicado por la ventana y pisaría el pedido.
                if left == now.left {
                    return false;
                }
                self.left = left;
                true
            }
            Border::Center => {
                let center = (now.center + delta)
                    .min(CENTER_MAX)
                    .min(room - now.left)
                    .max(CENTER_MIN);
                if center == now.center {
                    return false;
                }
                self.center = center;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(left: f32, center: f32, right: f32) -> Widths {
        Widths {
            left,
            center,
            right,
        }
    }

    /// Una ventana donde todo cabe con holgura.
    const WIDE: f32 = 1600.0;

    #[test]
    fn opens_with_the_reference_widths_when_they_fit() {
        assert_eq!(
            Panes::default().widths(WIDE),
            widths(250.0, 470.0, WIDE - 250.0 - 470.0 - 2.0 * BORDER)
        );
    }

    #[test]
    fn small_window_shrinks_the_center_first() {
        // 900 de ventana: 890 sin bordes, 590 para izquierdo y centro.
        assert_eq!(Panes::default().widths(900.0), widths(250.0, 340.0, 300.0));
    }

    #[test]
    fn smaller_window_also_shrinks_the_left() {
        // 780 de ventana: 470 para izquierdo y centro; el centro llega a 280.
        assert_eq!(Panes::default().widths(780.0), widths(190.0, 280.0, 300.0));
    }

    #[test]
    fn tiny_window_keeps_minimums_and_right_never_negative() {
        assert_eq!(Panes::default().widths(600.0), widths(180.0, 280.0, 130.0));
        assert_eq!(Panes::default().widths(100.0), widths(180.0, 280.0, 0.0));
    }

    #[test]
    fn folded_left_is_narrow_and_gives_room_back() {
        let mut panes = Panes::default();
        panes.toggle_folded();

        assert!(panes.is_folded());
        assert_eq!(panes.widths(900.0), widths(56.0, 470.0, 364.0));
        panes.toggle_folded();
        assert_eq!(panes.widths(WIDE).left, 250.0);
    }

    #[test]
    fn dragging_the_left_border_moves_left_and_right() {
        let mut panes = Panes::default();

        assert!(panes.drag(Border::Left, 40.0, WIDE));
        assert_eq!(
            panes.widths(WIDE),
            widths(290.0, 470.0, WIDE - 290.0 - 470.0 - 2.0 * BORDER)
        );
        assert!(panes.drag(Border::Left, -60.0, WIDE));
        assert_eq!(panes.widths(WIDE).left, 230.0);
    }

    #[test]
    fn dragging_the_center_border_moves_center_and_right() {
        let mut panes = Panes::default();

        assert!(panes.drag(Border::Center, -100.0, WIDE));
        assert_eq!(
            panes.widths(WIDE),
            widths(250.0, 370.0, WIDE - 250.0 - 370.0 - 2.0 * BORDER)
        );
    }

    #[test]
    fn drag_stops_at_the_pane_limits() {
        let mut panes = Panes::default();

        assert!(panes.drag(Border::Left, -500.0, WIDE));
        assert_eq!(panes.widths(WIDE).left, LEFT_MIN);
        assert!(
            !panes.drag(Border::Left, -1.0, WIDE),
            "ya está en el mínimo"
        );
        assert!(panes.drag(Border::Left, 500.0, WIDE));
        assert_eq!(panes.widths(WIDE).left, LEFT_MAX);
        assert!(panes.drag(Border::Center, 2000.0, 3000.0));
        assert_eq!(panes.widths(3000.0).center, CENTER_MAX);
        assert!(panes.drag(Border::Center, -2000.0, WIDE));
        assert_eq!(panes.widths(WIDE).center, CENTER_MIN);
    }

    #[test]
    fn drag_keeps_the_right_minimum() {
        let mut panes = Panes::default();

        // 1100 de ventana: el centro puede llegar a 1100 - 10 - 250 - 300 = 540.
        assert!(panes.drag(Border::Center, 300.0, 1100.0));
        assert_eq!(panes.widths(1100.0), widths(250.0, 540.0, 300.0));
        assert!(!panes.drag(Border::Left, 50.0, 1100.0));
        assert_eq!(panes.widths(1100.0).left, 250.0);
    }

    #[test]
    fn folded_left_border_does_not_move() {
        let mut panes = Panes::default();
        panes.toggle_folded();

        assert!(!panes.drag(Border::Left, 40.0, WIDE));
        panes.toggle_folded();
        assert_eq!(panes.widths(WIDE).left, LEFT_START);
    }

    #[test]
    fn drag_ignores_a_delta_that_is_not_a_number() {
        let mut panes = Panes::default();

        assert!(!panes.drag(Border::Left, f32::NAN, WIDE));
        assert!(!panes.drag(Border::Center, f32::INFINITY, WIDE));
        assert_eq!(panes, Panes::default());
    }

    #[test]
    fn drag_that_changes_nothing_keeps_the_requested_center() {
        // Con 900 de ventana el centro se dibuja en 340, sin espacio para
        // crecer. El arrastre no cambia nada y no tiene que pisar los 470.
        let mut panes = Panes::default();

        assert!(!panes.drag(Border::Center, 5.0, 900.0));
        assert_eq!(panes.widths(WIDE).center, CENTER_START);
    }

    #[test]
    fn drag_that_changes_nothing_keeps_the_requested_left() {
        // Con 780 de ventana el izquierdo se dibuja en 190, sin espacio para
        // crecer. El arrastre no cambia nada y no tiene que pisar los 250.
        let mut panes = Panes::default();

        assert!(!panes.drag(Border::Left, 3.0, 780.0));
        assert_eq!(panes.widths(WIDE).left, LEFT_START);
    }

    // --- Detalle oculto ---

    fn hidden() -> Panes {
        let mut panes = Panes::default();
        panes.toggle_detail();
        panes
    }

    #[test]
    fn detail_starts_open() {
        assert!(Panes::default().is_detail_open());
    }

    #[test]
    fn hidden_detail_gives_its_width_to_the_center() {
        let mut panes = hidden();

        assert!(!panes.is_detail_open());
        // Un solo borde: el del panel izquierdo. El centro pasa su máximo.
        assert_eq!(
            panes.widths(WIDE),
            widths(250.0, WIDE - 250.0 - BORDER, 0.0)
        );
        assert_eq!(panes.widths(800.0), widths(250.0, 545.0, 0.0));

        panes.toggle_detail();
        assert!(panes.is_detail_open());
        assert_eq!(panes.widths(WIDE), Panes::default().widths(WIDE));
    }

    #[test]
    fn hidden_detail_with_folded_left() {
        let mut panes = hidden();
        panes.toggle_folded();

        assert_eq!(panes.widths(800.0), widths(56.0, 739.0, 0.0));
    }

    #[test]
    fn hidden_detail_in_a_tiny_window_keeps_minimums() {
        // 400 de ventana: 395 sin el borde. El izquierdo baja a su mínimo y el
        // centro queda en el suyo, aunque no quepa.
        assert_eq!(hidden().widths(400.0), widths(180.0, 280.0, 0.0));
    }

    #[test]
    fn hidden_detail_center_border_does_not_move() {
        let mut panes = hidden();

        assert!(!panes.drag(Border::Center, -100.0, WIDE));
        panes.toggle_detail();
        assert_eq!(panes.widths(WIDE).center, CENTER_START);
    }

    #[test]
    fn hidden_detail_left_border_still_moves_and_the_center_follows() {
        let mut panes = hidden();

        assert!(panes.drag(Border::Left, 40.0, WIDE));
        assert_eq!(
            panes.widths(WIDE),
            widths(290.0, WIDE - 290.0 - BORDER, 0.0)
        );
        // En 800 el izquierdo llega a su máximo sin quitarle el mínimo al centro.
        assert!(panes.drag(Border::Left, 500.0, 800.0));
        assert_eq!(panes.widths(800.0), widths(LEFT_MAX, 375.0, 0.0));
        // En 600 no hay lugar para crecer: el centro conserva su mínimo.
        assert!(!panes.drag(Border::Left, 10.0, 600.0));
        assert_eq!(panes.widths(600.0), widths(315.0, CENTER_MIN, 0.0));
    }

    #[test]
    fn drag_in_a_narrow_window_is_kept_when_the_window_grows() {
        let mut panes = Panes::default();

        assert!(panes.drag(Border::Center, -40.0, 900.0));
        assert_eq!(panes.widths(900.0).center, 300.0);
        assert_eq!(panes.widths(WIDE).center, 300.0);
    }
}
