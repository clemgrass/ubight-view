//! Conecta la ventana con el estado de la bandeja en `app` (0017): los
//! callbacks cambian el estado y `render` lo vuelve a dibujar. Aquí no se
//! decide nada; solo se traduce entre Slint y `app`.

use std::cell::RefCell;
use std::rc::Rc;

use app::appearance::Appearance;
use app::list::{self, List, Tone};
use app::panes::{self, Border, Panes};
use app::sidebar::{self, Sidebar};
use app::tabs::{self, Tabs};
use app::{Block, Snapshot, Timestamp};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::generated::{
    BlockKind, ChipItem, ChipTone, ListRow, MainWindow, RowKind, SidebarItem, TabItem, Theme,
};
use crate::theme;

/// El estado de la bandeja que dibuja la ventana.
#[derive(Debug)]
pub struct Tray {
    pub sidebar: Sidebar,
    pub panes: Panes,
    pub appearance: Appearance,
    pub tabs: Tabs,
    snapshot: Snapshot,
    /// El reloj de las fechas: el del demo, o el del sistema al abrir.
    now: Timestamp,
    palette: theme::Theme,
    /// Ancho de la ventana en píxeles lógicos.
    width: f32,
}

/// El estado compartido entre los callbacks.
pub type Shared = Rc<RefCell<Tray>>;

impl Tray {
    /// Arranca con el panel izquierdo, los datos, los anchos de referencia,
    /// las cinco pestañas y el modo pedido: `dark` lo fuerza (`--dark`); sin
    /// él, sigue al sistema.
    pub fn new(
        sidebar: Sidebar,
        snapshot: Snapshot,
        now: Timestamp,
        palette: theme::Theme,
        dark: bool,
        system_dark: bool,
    ) -> Self {
        let mut appearance = Appearance::follow(system_dark);
        if dark {
            appearance.set(true);
        }
        Self {
            sidebar,
            panes: Panes::default(),
            appearance,
            tabs: Tabs::default(),
            snapshot,
            now,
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
    on_index(
        window,
        &shared,
        |w, f| w.on_row_clicked(f),
        |t, row| {
            t.sidebar.click(row);
        },
    );
    on_index(
        window,
        &shared,
        |w, f| w.on_row_selected(f),
        |t, row| {
            t.sidebar.select(row);
        },
    );
    on_index(
        window,
        &shared,
        |w, f| w.on_tab_clicked(f),
        |t, index| {
            t.tabs.select(index);
        },
    );
    on_index(
        window,
        &shared,
        |w, f| w.on_tab_closed(f),
        |t, index| {
            t.tabs.close(index);
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_add_clicked(f),
        |t| {
            t.tabs.toggle_adding();
        },
    );
    on_index(
        window,
        &shared,
        |w, f| w.on_add_chosen(f),
        |t, index| {
            t.tabs.add(index);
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

/// Registra un callback que trae un índice de Slint. Un índice negativo no
/// cambia nada.
fn on_index<R>(
    window: &MainWindow,
    shared: &Shared,
    register: impl FnOnce(&MainWindow, Box<dyn Fn(i32)>) -> R,
    update: impl Fn(&mut Tray, usize) + 'static,
) {
    on_arg(window, shared, register, move |t, index: i32| {
        if let Ok(index) = usize::try_from(index) {
            update(t, index);
        }
    });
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
    sync(window.get_rows(), rows, |m| window.set_rows(m));
    window.set_scope(tray.sidebar.scope().into());

    let widths = tray.panes.widths(tray.width);
    window.set_folded(tray.panes.is_folded());
    window.set_border_width(panes::BORDER);
    window.set_left_width(widths.left);
    window.set_center_width(widths.center);
    window.set_right_width(widths.right);

    let snapshot = &tray.snapshot;
    let tab_items: Vec<TabItem> = tray
        .tabs
        .items(|tab| list::count(tab, snapshot))
        .into_iter()
        .map(tab_item)
        .collect();
    sync(window.get_tabs(), tab_items, |m| window.set_tabs(m));
    window.set_adding(tray.tabs.is_adding());
    let addable: Vec<SharedString> = tray
        .tabs
        .addable()
        .into_iter()
        .map(|tab| tab.label().into())
        .collect();
    sync(window.get_addable(), addable, |m| window.set_addable(m));

    let List {
        rows,
        notices,
        empty,
    } = List::of(tray.tabs.active(), snapshot, tray.now);
    let rows: Vec<ListRow> = rows.into_iter().map(list_row).collect();
    sync(window.get_list_rows(), rows, |m| window.set_list_rows(m));
    let notices: Vec<SharedString> = notices.into_iter().map(Into::into).collect();
    sync(window.get_notices(), notices, |m| window.set_notices(m));
    window.set_has_empty(empty.is_some());
    window.set_empty_text(empty.unwrap_or_default().into());
}

/// Pone `items` en un modelo de la ventana. Si el modelo ya tiene ese largo,
/// escribe fila por fila en el mismo modelo: Slint no recrea los elementos y
/// uno con el foco del teclado no lo pierde (#29). Si el largo cambió, lo
/// reemplaza con `set`.
///
/// Se salta las filas iguales, pero una `ListRow` trae `ModelRc` (chips y
/// bloques) y `ModelRc` se compara por puntero: las filas de la lista nunca
/// salen iguales y se reescriben siempre. No recrea elementos igual.
fn sync<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    items: Vec<T>,
    set: impl FnOnce(ModelRc<T>),
) {
    if let Some(model) = current.as_any().downcast_ref::<VecModel<T>>()
        && model.row_count() == items.len()
    {
        for (index, item) in items.into_iter().enumerate() {
            if model.row_data(index).as_ref() != Some(&item) {
                model.set_row_data(index, item);
            }
        }
        return;
    }
    set(ModelRc::new(VecModel::from(items)));
}

/// Un número para Slint, que usa `i32`.
fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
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
        count: row.count.map_or(0, count),
        has_count: row.count.is_some(),
        open: row.open,
        selected: row.selected,
    }
}

fn tab_item(item: tabs::TabItem) -> TabItem {
    TabItem {
        label: item.label.into(),
        count: count(item.count),
        active: item.active,
        closable: item.closable,
    }
}

fn list_row(row: list::Row) -> ListRow {
    let chips: Vec<ChipItem> = row
        .chips
        .into_iter()
        .map(|chip| ChipItem {
            text: chip.text.into(),
            tone: match chip.tone {
                Tone::Neutral => ChipTone::Neutral,
                Tone::Accent => ChipTone::Accent,
                Tone::Warn => ChipTone::Warn,
                Tone::Good => ChipTone::Good,
                Tone::Bad => ChipTone::Bad,
            },
        })
        .collect();
    let (has_bar, percent, blocks) = match row.bar {
        Some(bar) => (
            true,
            format!("{}%", bar.percent),
            bar.blocks
                .into_iter()
                .map(|block| match block {
                    Block::Closed => BlockKind::Closed,
                    Block::OpenWithPr => BlockKind::OpenWithPr,
                    Block::Open => BlockKind::Open,
                })
                .collect(),
        ),
        None => (false, String::new(), Vec::new()),
    };
    ListRow {
        title: row.title.into(),
        subtitle: row.subtitle.into(),
        chips: ModelRc::new(VecModel::from(chips)),
        has_bar,
        percent: percent.into(),
        blocks: ModelRc::new(VecModel::from(blocks)),
    }
}
