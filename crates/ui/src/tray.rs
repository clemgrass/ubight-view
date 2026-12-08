//! Conecta la ventana con el estado de la bandeja en `app` (0017): los
//! callbacks cambian el estado y `render` lo vuelve a dibujar. Aquí no se
//! decide nada; solo se traduce entre Slint y `app`.

use std::cell::RefCell;
use std::rc::Rc;

use app::appearance::Appearance;
use app::panes::{self, Border, Panes};
use app::sidebar::{self, Sidebar};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::generated::{MainWindow, RowKind, SidebarItem, Theme};
use crate::theme;

/// El estado de la bandeja que dibuja la ventana.
#[derive(Debug)]
pub struct Tray {
    pub sidebar: Sidebar,
    pub panes: Panes,
    pub appearance: Appearance,
    palette: theme::Theme,
    /// Ancho de la ventana en píxeles lógicos.
    width: f32,
}

/// El estado compartido entre los callbacks.
pub type Shared = Rc<RefCell<Tray>>;

impl Tray {
    /// Arranca con el panel izquierdo, los anchos de referencia y el modo
    /// pedido: `dark` lo fuerza (`--dark`); sin él, sigue al sistema.
    pub fn new(sidebar: Sidebar, palette: theme::Theme, dark: bool, system_dark: bool) -> Self {
        let mut appearance = Appearance::follow(system_dark);
        if dark {
            appearance.set(true);
        }
        Self {
            sidebar,
            panes: Panes::default(),
            appearance,
            palette,
            width: 0.0,
        }
    }
}

/// Conecta los callbacks de la ventana con el estado y dibuja el estado
/// inicial.
pub fn connect(window: &MainWindow, tray: Tray) -> Shared {
    let shared = Rc::new(RefCell::new(tray));
    shared.borrow_mut().width = window.get_window_width();

    on(
        window,
        &shared,
        |w, f| w.on_menu_clicked(f),
        |t| {
            t.panes.toggle_folded();
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_mode_clicked(f),
        |t| {
            t.appearance.toggle();
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_row_clicked(f),
        |t, row: i32| {
            if let Ok(row) = usize::try_from(row) {
                t.sidebar.click(row);
            }
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_row_selected(f),
        |t, row: i32| {
            if let Ok(row) = usize::try_from(row) {
                t.sidebar.select(row);
            }
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_left_border_dragged(f),
        |t, delta: f32| {
            t.panes.drag(Border::Left, delta, t.width);
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_center_border_dragged(f),
        |t, delta: f32| {
            t.panes.drag(Border::Center, delta, t.width);
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_window_width_changed(f),
        |t, width: f32| {
            t.width = width;
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_system_dark_changed(f),
        |t, dark: bool| {
            t.appearance.system_changed(dark);
        },
    );

    render(window, &shared.borrow());
    shared
}

/// Registra un callback sin argumentos: cambia el estado y redibuja.
fn on<R>(
    window: &MainWindow,
    shared: &Shared,
    register: impl FnOnce(&MainWindow, Box<dyn Fn()>) -> R,
    update: impl Fn(&mut Tray) + 'static,
) {
    let weak = window.as_weak();
    let tray = Rc::clone(shared);
    register(
        window,
        Box::new(move || {
            update(&mut tray.borrow_mut());
            if let Some(window) = weak.upgrade() {
                render(&window, &tray.borrow());
            }
        }),
    );
}

/// Registra un callback con un argumento: cambia el estado y redibuja.
fn on_arg<A: 'static, R>(
    window: &MainWindow,
    shared: &Shared,
    register: impl FnOnce(&MainWindow, Box<dyn Fn(A)>) -> R,
    update: impl Fn(&mut Tray, A) + 'static,
) {
    let weak = window.as_weak();
    let tray = Rc::clone(shared);
    register(
        window,
        Box::new(move |arg| {
            update(&mut tray.borrow_mut(), arg);
            if let Some(window) = weak.upgrade() {
                render(&window, &tray.borrow());
            }
        }),
    );
}

/// Pasa el estado a la ventana.
pub fn render(window: &MainWindow, tray: &Tray) {
    let dark = tray.appearance.is_dark();
    crate::apply_colors(&window.global::<Theme>(), tray.palette.mode(dark));
    window.set_dark(dark);
    if !tray.appearance.follows_system() {
        window.invoke_pin_scheme(dark);
    }

    let rows: Vec<SidebarItem> = tray.sidebar.rows().into_iter().map(item).collect();
    window.set_rows(ModelRc::new(VecModel::from(rows)));
    window.set_scope(tray.sidebar.scope().into());

    let widths = tray.panes.widths(tray.width);
    window.set_folded(tray.panes.is_folded());
    window.set_border_width(panes::BORDER);
    window.set_left_width(widths.left);
    window.set_center_width(widths.center);
    window.set_right_width(widths.right);
}

fn item(row: sidebar::Row) -> SidebarItem {
    SidebarItem {
        kind: match row.kind {
            sidebar::RowKind::All => RowKind::All,
            sidebar::RowKind::NeedsYou => RowKind::NeedsYou,
            sidebar::RowKind::Heading => RowKind::Heading,
            sidebar::RowKind::View => RowKind::View,
            sidebar::RowKind::Project => RowKind::Project,
        },
        label: row.label.into(),
        count: row
            .count
            .map_or(0, |n| i32::try_from(n).unwrap_or(i32::MAX)),
        has_count: row.count.is_some(),
        open: row.open,
        selected: row.selected,
    }
}
