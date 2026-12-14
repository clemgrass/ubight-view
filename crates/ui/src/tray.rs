//! Conecta la ventana con el estado de la bandeja en `app` (0017): los
//! callbacks cambian el estado y `render` lo vuelve a dibujar. Aquí no se
//! decide nada; solo se traduce entre Slint y `app`.

use std::cell::RefCell;
use std::rc::Rc;

use app::appearance::Appearance;
use app::arrange::{Arrangement, Shift, StateFile};
use app::browser::Browser;
use app::config::{Saved, Settings};
use app::detail::{self, Detail};
use app::list::{self, Archive, Chip, List, Tone};
use app::panes::{self, Border, Panes};
use app::sidebar::{self, Sidebar};
use app::tabs::{self, Move, Tabs};
use app::{Block, Context, Snapshot, Timestamp, needs};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::generated::{
    BlockKind, ChipItem, ChipTone, DetailData, DetailField, DetailGrouping, ListMove, ListRow,
    ListShift, MainWindow, PendingTicket, RowAction, RowFocus, RowKind, SidebarItem, TabItem,
    Theme,
};
use crate::summary::{self, Summary};
use crate::theme;

/// El estado de la bandeja que dibuja la ventana.
#[derive(Debug)]
pub struct Tray {
    pub sidebar: Sidebar,
    pub panes: Panes,
    pub appearance: Appearance,
    pub tabs: Tabs,
    snapshot: Snapshot,
    /// El reloj (el del demo, o el del sistema al abrir) y la lista de bots.
    context: Context,
    palette: theme::Theme,
    /// El botón "Abrir en …" del detalle y su aviso (#65).
    browser: Browser,
    /// Si el modo y las pestañas se guardan en la config, y su aviso (#34).
    settings: Settings,
    /// El orden manual y lo archivado (#35).
    arrangement: Arrangement,
    /// Dónde se guardan el orden y lo archivado, y su aviso.
    state: StateFile,
    /// El reloj al momento de archivar: el del sistema, o el del demo.
    /// `context.now` es el de abrir y no avanza.
    clock: fn() -> Timestamp,
    /// El resumen arriba de las pestañas. `None` en `--demo` (#29).
    summary: Option<Summary>,
    /// Ancho de la ventana en píxeles lógicos.
    width: f32,
}

/// El estado compartido entre los callbacks.
pub type Shared = Rc<RefCell<Tray>>;

impl Tray {
    /// Arranca con el panel izquierdo, las pestañas, los datos, el contexto,
    /// los anchos de referencia, el lanzador del navegador y el modo pedido:
    /// `Some` lo fija (`--dark` o la config); `None` sigue al sistema. Fijarlo
    /// así no guarda nada. `settings` guarda lo que el usuario cambia en la
    /// config; `state`, el orden y lo archivado (`arrangement`), con la
    /// marca del archivado tomada de `clock`. `summary` es `None` en
    /// `--demo`.
    #[allow(
        clippy::too_many_arguments,
        reason = "un argumento por pieza del estado; main los arma uno a uno"
    )]
    pub fn new(
        sidebar: Sidebar,
        tabs: Tabs,
        snapshot: Snapshot,
        context: Context,
        palette: theme::Theme,
        browser: Browser,
        dark: Option<bool>,
        system_dark: bool,
        settings: Settings,
        arrangement: Arrangement,
        state: StateFile,
        clock: fn() -> Timestamp,
        summary: Option<Summary>,
    ) -> Self {
        let mut appearance = Appearance::follow(system_dark);
        if let Some(dark) = dark {
            appearance.set(dark);
        }
        Self {
            sidebar,
            panes: Panes::default(),
            appearance,
            tabs,
            snapshot,
            context,
            palette,
            browser,
            settings,
            arrangement,
            state,
            clock,
            summary,
            width: 0.0,
        }
    }

    /// El botón de menú: pliega o despliega el panel izquierdo. Plegar
    /// cancela lo que se editaba, como Esc y sin guardar: plegado, cada vista
    /// tiene que verse como su carpeta (#34).
    pub fn toggle_folded(&mut self) {
        self.panes.toggle_folded();
        if self.panes.is_folded() {
            self.sidebar.stop_editing();
        }
    }

    /// El botón de modo: cambia al otro y lo guarda (#34).
    pub fn toggle_mode(&mut self) {
        self.appearance.toggle();
        let saved = self.settings.save_mode(self.appearance.is_dark());
        self.report(saved);
    }

    /// La `×` de la pestaña `index`. Si no quitó nada, no guarda.
    pub fn close_tab(&mut self, index: usize) {
        if self.tabs.close(index) {
            self.save_tabs();
        }
    }

    /// La pestaña quitada `index` de la franja del `+`. Si no agregó nada,
    /// no guarda.
    pub fn add_tab(&mut self, index: usize) {
        if self.tabs.add(index) {
            self.save_tabs();
        }
    }

    /// Un botón de una fila del panel izquierdo (#34). `app::sidebar`
    /// decide; si cambiaron las vistas, se guardan.
    pub fn row_action(&mut self, row: usize, action: RowAction) {
        let sidebar = &mut self.sidebar;
        let changed = match action {
            RowAction::Choose => sidebar.choose(row),
            RowAction::Remove => sidebar.remove(row),
            RowAction::Confirm => sidebar.confirm_delete(),
            // Abrir o cerrar el campo, la pregunta o la lista no cambia las
            // vistas.
            RowAction::Create => {
                sidebar.start_create();
                false
            }
            RowAction::Rename => {
                sidebar.start_rename(row);
                false
            }
            RowAction::Delete => {
                sidebar.start_delete(row);
                false
            }
            RowAction::Add => {
                sidebar.toggle_adding(row, &self.snapshot);
                false
            }
            RowAction::Cancel => {
                sidebar.cancel();
                false
            }
        };
        if changed {
            self.save_views();
        }
    }

    /// Enter en el campo del nombre de una vista.
    pub fn enter_name(&mut self, text: &str) {
        if self.sidebar.enter_name(text) {
            self.save_views();
        }
    }

    /// Alt+↑ y Alt+↓ en una vista, o Subir y Bajar del campo (#76).
    /// `app::sidebar` decide; si se movió, se guardan las vistas.
    pub fn shift_view(&mut self, row: usize, shift: Shift, holder: Option<sidebar::RowFocus>) {
        if self.sidebar.shift_view(row, shift, holder) {
            self.save_views();
        }
    }

    /// Subir o Bajar del campo, con un clic o con el teclado (#76). Si se
    /// movió, se guardan las vistas.
    pub fn press_shift(&mut self, row: usize, shift: Shift, holder: Option<sidebar::RowFocus>) {
        if self.sidebar.press_shift(row, shift, holder) {
            self.save_views();
        }
    }

    /// Una tecla en el campo del nombre: `app::sidebar` guarda lo escrito
    /// para no perderlo si la vista se mueve (#76).
    pub fn type_name(&mut self, text: &str) {
        self.sidebar.type_name(text);
    }

    fn save_views(&mut self) {
        let saved = self.settings.save_views(self.sidebar.views());
        self.report(saved);
    }

    fn save_tabs(&mut self) {
        let saved = self.settings.save_tabs(&self.tabs);
        self.report(saved);
    }

    /// Un guardado que falló también va a stderr, como el aviso de arranque.
    fn report(&self, saved: Saved) {
        if let (Saved::Failed, Some(notice)) = (saved, self.settings.notice()) {
            eprintln!("ubight-view: {notice}");
        }
    }

    /// Clic en la fila `index` de la lista: la elige.
    pub fn choose_row(&mut self, index: usize) {
        let list = self.list();
        if self.tabs.choose(index, &list) {
            self.chosen_changed();
        }
    }

    /// Una tecla sobre la lista (#66): elige otra fila.
    pub fn step_row(&mut self, step: Move) {
        let list = self.list();
        if self.tabs.step(step, &list) {
            self.chosen_changed();
        }
    }

    /// Se eligió otra fila: `app::list` decide si es una alerta que queda
    /// vista (#74). Si la marcó, se guarda.
    fn chosen_changed(&mut self) {
        let Some(id) = self.tabs.chosen().cloned() else {
            return;
        };
        if list::choose(
            self.tabs.active(),
            &self.snapshot,
            &mut self.arrangement,
            &id,
        ) {
            let saved = self.state.save_seen(&id, &self.snapshot);
            self.report_state(saved);
        }
    }

    /// Alt+↑ y Alt+↓, o Subir y Bajar del detalle: mueve la fila elegida
    /// (#35). `app::list` decide dónde queda; si se movió, se guarda.
    pub fn shift_chosen(&mut self, shift: Shift) {
        let Some(id) = self.tabs.chosen().cloned() else {
            return;
        };
        let tab = self.tabs.active();
        if list::shift(
            tab,
            &self.snapshot,
            &self.context,
            &self.sidebar.filter(),
            &mut self.arrangement,
            &id,
            shift,
        ) {
            let saved = self
                .state
                .save_order(tab, &self.arrangement, &self.snapshot);
            self.report_state(saved);
        }
    }

    /// Archivar o Desarchivar del detalle, sobre la fila elegida.
    pub fn toggle_archive_chosen(&mut self) {
        let Some(id) = self.tabs.chosen().cloned() else {
            return;
        };
        if list::toggle_archive(
            self.tabs.active(),
            &self.snapshot,
            (self.clock)(),
            &mut self.arrangement,
            &id,
        ) {
            let saved = self.state.save_mark(&id, &self.arrangement, &self.snapshot);
            self.report_state(saved);
        }
    }

    /// Desarchivar en la fila `index` de la lista. La fila queda elegida: el
    /// botón se va con el archivado, y el foco vuelve a la lista sobre ella.
    /// Una fila activa no cambia.
    pub fn unarchive_row(&mut self, index: usize) {
        let list = self.list();
        let Some(row) = list.rows.get(index).filter(|row| row.archived) else {
            return;
        };
        if self.tabs.choose(index, &list) {
            self.chosen_changed();
        }
        if self.arrangement.unarchive(&row.id) {
            let saved = self
                .state
                .save_mark(&row.id, &self.arrangement, &self.snapshot);
            self.report_state(saved);
        }
    }

    /// Un guardado del estado que falló también va a stderr.
    fn report_state(&self, saved: Saved) {
        if let (Saved::Failed, Some(notice)) = (saved, self.state.notice()) {
            eprintln!("ubight-view: {notice}");
        }
    }

    /// El texto del resumen, o `None` en `--demo`. Lleva los avisos de la
    /// config y del estado.
    fn summary_text(&self) -> Option<String> {
        let notices: Vec<&str> = [self.settings.notice(), self.state.notice()]
            .into_iter()
            .flatten()
            .collect();
        let notice = (!notices.is_empty()).then(|| notices.join(" "));
        self.summary
            .map(|s| summary::text(notice.as_deref(), s.cached_at, s.now))
    }

    /// La lista de la pestaña elegida con el filtro del panel izquierdo, en
    /// el orden manual y sin lo archivado salvo con la línea abierta, con su
    /// fila elegida marcada.
    fn list(&self) -> List {
        List::arranged(
            self.tabs.active(),
            &self.snapshot,
            &self.context,
            &self.sidebar.filter(),
            &self.arrangement,
            self.tabs.shows_archived(),
            self.tabs.chosen(),
        )
    }

    /// El botón de archivar del detalle de la fila elegida.
    fn archive_button(&self) -> Option<Archive> {
        let id = self.tabs.chosen()?;
        list::archive_button(
            self.tabs.active(),
            id,
            &self.snapshot,
            (self.clock)(),
            &self.arrangement,
        )
    }

    /// El detalle de la fila elegida, si hay una y la lista la muestra.
    fn detail(&self) -> Option<Detail> {
        let id = self.tabs.chosen()?;
        Detail::arranged(
            self.tabs.active(),
            id,
            &self.snapshot,
            &self.context,
            &self.sidebar.filter(),
            &self.arrangement,
        )
    }

    /// El botón "Abrir en …": `app::browser` decide con la fila elegida y su
    /// detalle.
    fn open(&mut self) {
        let detail = self.detail();
        self.browser
            .open_chosen(self.tabs.chosen(), detail.as_ref());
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
            t.toggle_folded();
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_mode_clicked(f),
        |t| {
            t.toggle_mode();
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
    // Los botones y el campo de las vistas (#34).
    {
        let weak = window.as_weak();
        let tray = Rc::clone(&shared);
        window.on_row_action(move |row, action| {
            if let Ok(row) = usize::try_from(row) {
                tray.borrow_mut().row_action(row, action);
            }
            redraw(&weak, &tray);
        });
    }
    on_arg(
        window,
        &shared,
        |w, f| w.on_name_entered(f),
        |t, text: SharedString| {
            t.enter_name(&text);
        },
    );
    // Mover una vista (#76).
    {
        let weak = window.as_weak();
        let tray = Rc::clone(&shared);
        window.on_row_shifted(move |row, direction, holder, pressed| {
            if let Ok(row) = usize::try_from(row) {
                let mut t = tray.borrow_mut();
                // pressed: Subir o Bajar del campo; si no, Alt+↑ o Alt+↓.
                if pressed {
                    t.press_shift(row, shift(direction), row_focus(holder));
                } else {
                    t.shift_view(row, shift(direction), row_focus(holder));
                }
            }
            redraw(&weak, &tray);
        });
    }
    // Lo escrito en el campo no cambia nada a la vista: no redibuja.
    {
        let tray = Rc::clone(&shared);
        window.on_name_edited(move |text| tray.borrow_mut().type_name(&text));
    }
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
            t.close_tab(index);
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
            t.add_tab(index);
        },
    );
    on_index(
        window,
        &shared,
        |w, f| w.on_list_row_clicked(f),
        |t, index| {
            t.choose_row(index);
        },
    );
    on_arg(
        window,
        &shared,
        |w, f| w.on_list_moved(f),
        |t, step: ListMove| {
            t.step_row(list_move(step));
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_open_clicked(f),
        |t| {
            t.open();
        },
    );
    // El orden manual y el archivado (#35).
    on_arg(
        window,
        &shared,
        |w, f| w.on_shift_requested(f),
        |t, direction: ListShift| {
            t.shift_chosen(shift(direction));
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_archive_clicked(f),
        |t| {
            t.toggle_archive_chosen();
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_archived_line_clicked(f),
        |t| {
            t.tabs.toggle_show_archived();
        },
    );
    on_index(
        window,
        &shared,
        |w, f| w.on_list_unarchived(f),
        |t, index| {
            t.unarchive_row(index);
        },
    );
    on(
        window,
        &shared,
        |w, f| w.on_detail_toggled(f),
        |t| {
            t.panes.toggle_detail();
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

/// Una tecla sobre la lista, para `app::tabs` (#66).
fn list_move(step: ListMove) -> Move {
    match step {
        ListMove::Previous => Move::Previous,
        ListMove::Next => Move::Next,
        ListMove::First => Move::First,
        ListMove::Last => Move::Last,
        ListMove::Current => Move::Current,
    }
}

/// Alt+↑ o Alt+↓, Subir o Bajar, para `app` (#35, #76).
fn shift(direction: ListShift) -> Shift {
    match direction {
        ListShift::Up => Shift::Up,
        ListShift::Down => Shift::Down,
    }
}

/// El control de una fila del panel que tenía el foco, para `app::sidebar`
/// (#76).
fn row_focus(focus: RowFocus) -> Option<sidebar::RowFocus> {
    match focus {
        RowFocus::None => None,
        RowFocus::Main => Some(sidebar::RowFocus::Main),
        RowFocus::Create => Some(sidebar::RowFocus::Create),
        RowFocus::Rename => Some(sidebar::RowFocus::Rename),
        RowFocus::Add => Some(sidebar::RowFocus::Add),
        RowFocus::Delete => Some(sidebar::RowFocus::Delete),
        RowFocus::Up => Some(sidebar::RowFocus::Up),
        RowFocus::Down => Some(sidebar::RowFocus::Down),
    }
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
            redraw(&weak, &tray);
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
            redraw(&weak, &tray);
        }),
    );
}

/// Dibuja el estado después de un callback. El pedido de foco del panel
/// izquierdo ya llegó a la ventana: se olvida, para que plegar y desplegar
/// el panel no lo repita (#34).
fn redraw(weak: &slint::Weak<MainWindow>, tray: &Shared) {
    if let Some(window) = weak.upgrade() {
        render(&window, &tray.borrow());
    }
    tray.borrow_mut().sidebar.forget_focus();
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
    // Sin --demo, el resumen con el aviso de la config, que cambia si un
    // guardado falla (#34). En demo no sale (#29).
    if let Some(text) = tray.summary_text() {
        window.set_summary(text.into());
        window.set_has_summary(true);
    }

    let needs_you = needs::count(&tray.snapshot, &tray.arrangement);
    let rows: Vec<SidebarItem> = tray.sidebar.rows(needs_you).into_iter().map(item).collect();
    sync(window.get_rows(), rows, |m| window.set_rows(m));
    window.set_scope(tray.sidebar.scope().into());

    let widths = tray.panes.widths(tray.width);
    window.set_folded(tray.panes.is_folded());
    window.set_detail_open(tray.panes.is_detail_open());
    window.set_border_width(panes::BORDER);
    window.set_left_width(widths.left);
    window.set_center_width(widths.center);
    window.set_right_width(widths.right);

    let (snapshot, filter) = (&tray.snapshot, tray.sidebar.filter());
    let tab_items: Vec<TabItem> = tray
        .tabs
        .items(|tab| list::count(tab, snapshot, &filter, &tray.arrangement))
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

    let list = tray.list();
    // Con -1, la lista no desplaza nada y su anillo rodea la lista entera.
    window.set_chosen_row(list.chosen_index().map_or(-1, count));
    let archived_text = list.archived_text();
    window.set_has_archived(archived_text.is_some());
    window.set_archived_text(archived_text.unwrap_or_default().into());
    window.set_archived_open(tray.tabs.shows_archived());
    let List {
        rows,
        notices,
        empty,
        ..
    } = list;
    let rows: Vec<ListRow> = rows.into_iter().map(list_row).collect();
    sync(window.get_list_rows(), rows, |m| window.set_list_rows(m));
    let notices: Vec<SharedString> = notices.into_iter().map(Into::into).collect();
    sync(window.get_notices(), notices, |m| window.set_notices(m));
    window.set_has_empty(empty.is_some());
    window.set_empty_text(empty.unwrap_or_default().into());

    let detail = tray.detail();
    let notice = tray.browser.notice(tray.tabs.chosen());
    let archive = tray.archive_button();
    window.set_has_detail(detail.is_some());
    window.set_detail(
        detail
            .map(|d| detail_data(d, notice, archive))
            .unwrap_or_default(),
    );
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
            sidebar::RowKind::Naming => RowKind::Naming,
            sidebar::RowKind::Confirm => RowKind::Confirm,
            sidebar::RowKind::Choice => RowKind::Choice,
            sidebar::RowKind::Note => RowKind::Note,
        },
        label: row.label.into(),
        count: row.count.map_or(0, count),
        has_count: row.count.is_some(),
        open: row.open,
        selected: row.selected,
        adding: row.adding,
        has_error: row.error.is_some(),
        error: row.error.map(|e| e.text()).unwrap_or_default().into(),
        has_typed: row.typed.is_some(),
        typed: row.typed.unwrap_or_default().into(),
        renaming: row.renaming,
        focus_serial: count(row.focus_serial),
        show: row.show,
        focus: match row.focus {
            None => RowFocus::None,
            Some(sidebar::RowFocus::Main) => RowFocus::Main,
            Some(sidebar::RowFocus::Create) => RowFocus::Create,
            Some(sidebar::RowFocus::Rename) => RowFocus::Rename,
            Some(sidebar::RowFocus::Add) => RowFocus::Add,
            Some(sidebar::RowFocus::Delete) => RowFocus::Delete,
            Some(sidebar::RowFocus::Up) => RowFocus::Up,
            Some(sidebar::RowFocus::Down) => RowFocus::Down,
        },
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

fn chips(chips: Vec<Chip>) -> ModelRc<ChipItem> {
    let chips: Vec<ChipItem> = chips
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
    ModelRc::new(VecModel::from(chips))
}

fn block_kind(block: Block) -> BlockKind {
    match block {
        Block::Closed => BlockKind::Closed,
        Block::OpenWithPr => BlockKind::OpenWithPr,
        Block::Open => BlockKind::Open,
    }
}

fn blocks(blocks: Vec<Block>) -> ModelRc<BlockKind> {
    let blocks: Vec<BlockKind> = blocks.into_iter().map(block_kind).collect();
    ModelRc::new(VecModel::from(blocks))
}

/// Un % para mostrar: "43%".
fn percent(percent: u8) -> SharedString {
    format!("{percent}%").into()
}

fn list_row(row: list::Row) -> ListRow {
    let (has_bar, percent, blocks) = match row.bar {
        Some(bar) => (true, percent(bar.percent), blocks(bar.blocks)),
        None => (false, SharedString::new(), blocks(Vec::new())),
    };
    ListRow {
        title: row.title.into(),
        subtitle: row.subtitle.into(),
        chips: chips(row.chips),
        has_bar,
        percent,
        blocks,
        selected: row.selected,
        archived: row.archived,
    }
}

/// El detalle para Slint, con el aviso del botón de abrir y el botón de
/// archivar (#35). La URL no va: el botón avisa y `Tray::open` la busca en
/// `app`.
fn detail_data(detail: Detail, notice: Option<&str>, archive: Option<Archive>) -> DetailData {
    let (archivable, archived, archive_note) = match archive {
        None => (false, false, String::new()),
        Some(Archive::Visible) => (true, false, String::new()),
        Some(Archive::Hidden { note }) => (true, true, note),
    };
    let fields: Vec<DetailField> = detail
        .fields
        .into_iter()
        .map(|f| DetailField {
            label: f.label.into(),
            value: f.value.into(),
        })
        .collect();
    let groupings: Vec<DetailGrouping> = detail
        .groupings
        .into_iter()
        .map(|g: detail::GroupingBox| DetailGrouping {
            label: g.label.into(),
            percent: percent(g.bar.percent),
            blocks: blocks(g.bar.blocks),
            tally: g.tally.into(),
            has_rise: g.rise.is_some(),
            rise: g.rise.unwrap_or_default().into(),
        })
        .collect();
    let pending: Vec<PendingTicket> = detail
        .pending
        .into_iter()
        .map(|p| PendingTicket {
            title: p.title.into(),
            key: p.key.into(),
            kind: block_kind(p.block),
        })
        .collect();
    DetailData {
        archivable,
        archived,
        archive_note: archive_note.into(),
        has_link: detail.link.is_some(),
        link_label: detail.link.map(|l| l.label).unwrap_or_default().into(),
        has_notice: notice.is_some(),
        notice: notice.unwrap_or_default().into(),
        header: detail.header.into(),
        title: detail.title.into(),
        has_percent: detail.percent.is_some(),
        percent: detail.percent.map(percent).unwrap_or_default(),
        chips: chips(detail.chips),
        has_note: detail.note.is_some(),
        note: detail.note.unwrap_or_default().into(),
        fields: ModelRc::new(VecModel::from(fields)),
        groupings: ModelRc::new(VecModel::from(groupings)),
        pending: ModelRc::new(VecModel::from(pending)),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use app::arrange::{Arrangement, Shift, StateFile};
    use app::config::Settings;
    use app::{Timestamp, demo};

    use crate::generated::RowAction;

    use super::*;
    use crate::browser::XdgOpen;

    /// Una carpeta vacía para el test `name`, en el `target/` del workspace.
    /// Nunca la config real del usuario.
    fn fresh(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/ui-tray")
            .join(name);
        if dir.exists() {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Una bandeja como sin `--demo` (con resumen), o como con `--demo`.
    fn tray(settings: Settings, demo_mode: bool) -> Tray {
        tray_with(settings, StateFile::memory(), demo_mode)
    }

    /// `tray` con dónde se guardan el orden y lo archivado (#35).
    fn tray_with(settings: Settings, state: StateFile, demo_mode: bool) -> Tray {
        let summary = (!demo_mode).then_some(Summary {
            cached_at: None,
            now: Timestamp::from_unix_seconds(0),
        });
        Tray::new(
            Sidebar::new(demo::views()),
            Tabs::default(),
            demo::snapshot(),
            demo::context(),
            theme::Theme::parse(theme::SALVIA).unwrap(),
            Browser::new(Box::new(XdgOpen::default()), true),
            None,
            false,
            settings,
            Arrangement::default(),
            state,
            demo::now,
            summary,
        )
    }

    /// Los títulos de la lista que se ve.
    fn titles(tray: &Tray) -> Vec<String> {
        tray.list().rows.into_iter().map(|r| r.title).collect()
    }

    // --- Orden y archivado (#35) ---

    #[test]
    fn shifting_and_archiving_write_the_state() {
        let dir = fresh("arrange");
        let path = dir.join("state.json");
        let mut tray = tray_with(Settings::memory(None), StateFile::file(path.clone()), false);
        let second = titles(&tray)[1].clone();

        tray.tabs.choose(1, &tray.list());
        tray.shift_chosen(Shift::Up);
        assert_eq!(titles(&tray)[0], second);
        assert_eq!(app::arrange::load(&dir), tray.arrangement);
        assert!(path.exists());

        tray.toggle_archive_chosen();
        assert!(!titles(&tray).contains(&second));
        assert_eq!(tray.list().archived, 1);
        assert_eq!(app::arrange::load(&dir), tray.arrangement);

        // La línea abierta suma el archivado al final; su Desarchivar lo
        // devuelve.
        tray.tabs.toggle_show_archived();
        let last = tray.list().rows.len() - 1;
        assert!(tray.list().rows[last].archived);
        tray.unarchive_row(last);
        assert_eq!(titles(&tray)[0], second);
        assert_eq!(tray.list().archived, 0);
        assert_eq!(app::arrange::load(&dir), tray.arrangement);
    }

    #[test]
    fn unarchiving_a_row_chooses_it() {
        let mut tray = tray(Settings::memory(None), false);
        let second = tray.list().rows[1].id.clone();
        tray.tabs.choose(1, &tray.list());
        tray.toggle_archive_chosen();
        // Otra fila elegida: el Desarchivar de la fila no es el del detalle.
        tray.tabs.choose(0, &tray.list());
        tray.tabs.toggle_show_archived();
        let last = tray.list().rows.len() - 1;

        tray.unarchive_row(last);

        assert_eq!(tray.tabs.chosen(), Some(&second));
        assert_eq!(tray.list().chosen_index(), Some(1), "vuelve a su lugar");
    }

    /// Dos días después de `demo::now()`, el reloj al abrir del demo.
    fn two_days_later() -> Timestamp {
        Timestamp::from_unix_seconds(demo::now().unix_seconds() + 2 * 86_400)
    }

    #[test]
    fn archiving_marks_the_clock_when_it_happens_not_when_it_opened() {
        let mut tray = tray(Settings::memory(None), false);
        tray.clock = two_days_later;
        tray.tabs.choose(1, &tray.list());
        let id = tray.tabs.chosen().cloned().unwrap();

        tray.toggle_archive_chosen();

        assert_eq!(tray.arrangement.archived_at(&id), Some(two_days_later()));
        assert_eq!(
            tray.archive_button(),
            Some(Archive::Hidden {
                note: "Archivado el 10 dic. Vuelve si tiene actividad nueva.".to_owned()
            })
        );
    }

    #[test]
    fn a_shift_that_changes_nothing_does_not_write() {
        let dir = fresh("arrange_nothing");
        let path = dir.join("state.json");
        let mut tray = tray_with(Settings::memory(None), StateFile::file(path.clone()), false);

        // Sin elegida, y la primera hacia arriba.
        tray.shift_chosen(Shift::Up);
        tray.toggle_archive_chosen();
        tray.tabs.choose(0, &tray.list());
        tray.shift_chosen(Shift::Up);
        // Una fila activa no se desarchiva.
        tray.unarchive_row(0);
        tray.unarchive_row(99);

        assert!(!path.exists());
    }

    #[test]
    fn a_failed_state_save_shows_its_notice_in_the_summary() {
        let dir = fresh("arrange_failed");
        let blocker = dir.join("carpeta-tapada");
        fs::write(&blocker, "").unwrap();
        let mut tray = tray_with(
            Settings::memory(None),
            StateFile::file(blocker.join("state.json")),
            false,
        );

        tray.tabs.choose(0, &tray.list());
        tray.toggle_archive_chosen();

        assert_eq!(tray.list().archived, 1, "el cambio sigue en memoria");
        let text = tray.summary_text().unwrap();
        assert!(text.starts_with(app::arrange::SAVE_FAILED), "{text}");
        assert!(!text.contains("carpeta-tapada"), "sin la ruta: {text}");
    }

    // --- Alertas vistas (#74) ---

    /// La bandeja con "Te necesita" y la pestaña Seguridad elegidas.
    fn needs_you_security(tray: &mut Tray) {
        // Filas del panel: 0 Todo, 1 Te necesita.
        tray.sidebar.click(1);
        tray.tabs.select(4);
        assert_eq!(tray.tabs.active(), app::tabs::Tab::Security);
    }

    /// El número de "Te necesita" y el de la pestaña Seguridad.
    fn counts(tray: &Tray) -> (usize, usize) {
        let filter = tray.sidebar.filter();
        (
            needs::count(&tray.snapshot, &tray.arrangement),
            list::count(
                app::tabs::Tab::Security,
                &tray.snapshot,
                &filter,
                &tray.arrangement,
            ),
        )
    }

    #[test]
    fn choosing_an_alert_saves_it_as_seen_and_leaves_the_config_alone() {
        let dir = fresh("seen");
        let (config, state) = (dir.join("config.toml"), dir.join("state.json"));
        let mut tray = tray_with(
            Settings::file(config.clone()),
            StateFile::file(state.clone()),
            false,
        );
        tray.toggle_mode();
        let before = fs::read(&config).unwrap();
        needs_you_security(&mut tray);
        assert_eq!(counts(&tray), (9, 4));

        tray.choose_row(0);

        let seen = tray.tabs.chosen().cloned().unwrap();
        assert_eq!(app::arrange::load(&dir).seen(), [seen]);
        assert_eq!(counts(&tray), (8, 3));
        assert_eq!(tray.list().rows.len(), 4, "sigue bajo el cursor");
        assert_eq!(tray.list().chosen_index(), Some(0));
        assert!(tray.detail().is_some());
        assert_eq!(
            fs::read(&config).unwrap(),
            before,
            "0015: la config no cambia"
        );

        // Elegir otra: la vista se va de "Te necesita".
        tray.choose_row(1);
        assert_eq!(tray.list().rows.len(), 3);
        assert_eq!(counts(&tray), (7, 2));
        assert_eq!(app::arrange::load(&dir).seen().len(), 2);
    }

    #[test]
    fn closing_security_drops_the_held_alert_from_needs_you() {
        let mut tray = tray(Settings::memory(None), false);
        needs_you_security(&mut tray);
        tray.choose_row(0);
        let held = tray.tabs.chosen().cloned().unwrap();

        // La × de Seguridad y de vuelta con el +: ya no hay elegida.
        tray.close_tab(4);
        tray.add_tab(0);
        assert_eq!(tray.tabs.active(), app::tabs::Tab::Security);
        assert_eq!(tray.tabs.chosen(), None);

        let list = tray.list();
        assert!(
            list.rows.iter().all(|row| row.id != held),
            "no queda pegada"
        );
        assert_eq!(
            list.rows.len(),
            counts(&tray).1,
            "la cuenta es lo que se ve"
        );
    }

    #[test]
    fn the_arrows_mark_each_alert_they_pass() {
        let mut tray = tray(Settings::memory(None), false);
        needs_you_security(&mut tray);

        // Sin elegida, ↓ elige la primera; después cada ↓ pasa a la siguiente.
        tray.step_row(Move::Next);
        tray.step_row(Move::Next);
        tray.step_row(Move::Next);

        assert_eq!(tray.arrangement.seen().len(), 3);
        assert_eq!(counts(&tray), (6, 1));
        assert_eq!(tray.list().chosen_index(), Some(0), "la retenida, arriba");
        // En el borde, ↓ no cambia nada ni marca otra.
        tray.step_row(Move::Next);
        tray.step_row(Move::Next);
        assert_eq!(tray.arrangement.seen().len(), 4);
        assert_eq!(counts(&tray), (5, 0));
        assert_eq!(tray.list().rows.len(), 1, "solo la retenida");
    }

    #[test]
    fn choosing_rows_of_other_tabs_does_not_write() {
        let dir = fresh("seen_nothing");
        let path = dir.join("state.json");
        let mut tray = tray_with(Settings::memory(None), StateFile::file(path.clone()), false);

        // Tickets: no es una alerta.
        tray.choose_row(0);
        tray.step_row(Move::Next);
        tray.choose_row(99);

        assert!(!path.exists());
    }

    #[test]
    fn demo_keeps_the_seen_alerts_in_memory() {
        let start = app::start::open(true, || panic!("--demo pidió las rutas"), demo::now());
        let mut tray = tray_with(start.settings, start.state, true);
        needs_you_security(&mut tray);

        tray.choose_row(0);

        assert_eq!(tray.arrangement.seen().len(), 1);
        assert_eq!(counts(&tray), (8, 3));
        assert!(!tray.state.saves());
        assert_eq!(tray.state.notice(), None);
    }

    fn config(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// Las vistas que quedaron en el archivo, como nombre y ids.
    fn saved_views(path: &Path) -> Vec<(String, Vec<String>)> {
        app::config::UserConfig::load(path.to_path_buf())
            .unwrap()
            .views()
            .into_iter()
            .map(|v| (v.name, v.projects.into_iter().map(|p| p.id).collect()))
            .collect()
    }

    fn saved_names(path: &Path) -> Vec<String> {
        saved_views(path)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    // Filas del demo: 2 "Mis vistas", 3 Producto, 4 Motor, 5 Ideas.

    #[test]
    fn creating_renaming_and_deleting_a_view_saves_the_views() {
        let path = fresh("views").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.row_action(2, RowAction::Create);
        tray.enter_name("Consolas");
        assert_eq!(
            saved_names(&path),
            ["Producto", "Motor", "Ideas", "Consolas"]
        );

        tray.row_action(6, RowAction::Rename);
        tray.enter_name("Juegos");
        assert_eq!(saved_names(&path), ["Producto", "Motor", "Ideas", "Juegos"]);

        tray.row_action(6, RowAction::Delete);
        tray.row_action(6, RowAction::Confirm);
        assert_eq!(saved_names(&path), ["Producto", "Motor", "Ideas"]);
    }

    #[test]
    fn adding_and_removing_a_project_saves_the_view() {
        let path = fresh("projects").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        // La lista de Ideas: DEMO, demo/bandeja y demo/motor en 6, 7 y 8.
        tray.row_action(5, RowAction::Add);
        tray.row_action(7, RowAction::Choose);
        assert_eq!(
            saved_views(&path)[2],
            ("Ideas".to_owned(), vec!["demo/bandeja".to_owned()])
        );

        // La carpeta quedó abierta: demo/bandeja está en la fila 6.
        tray.row_action(6, RowAction::Remove);
        assert_eq!(saved_views(&path)[2], ("Ideas".to_owned(), Vec::new()));
    }

    #[test]
    fn folding_closes_the_edit_without_saving() {
        let path = fresh("fold").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);
        let kinds = |tray: &Tray| -> Vec<sidebar::RowKind> {
            tray.sidebar.rows(0).into_iter().map(|r| r.kind).collect()
        };
        let plain = kinds(&tray);

        tray.row_action(3, RowAction::Rename);
        tray.enter_name("motor");
        tray.toggle_folded();

        assert!(tray.panes.is_folded());
        assert_eq!(kinds(&tray), plain, "las tres vistas como carpetas");
        tray.toggle_folded();
        assert_eq!(kinds(&tray), plain, "al desplegar no vuelve el campo");
        assert!(!path.exists());
        assert_eq!(tray.sidebar.views()[0].name, "Producto");
    }

    #[test]
    fn a_wrong_name_or_a_cancel_does_not_write() {
        let path = fresh("views_nothing").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.row_action(2, RowAction::Create);
        tray.enter_name("  ");
        tray.enter_name("motor");
        tray.row_action(3, RowAction::Delete);
        tray.row_action(3, RowAction::Cancel);
        tray.row_action(3, RowAction::Rename);
        tray.enter_name("Producto");

        assert!(!path.exists());
        assert_eq!(tray.sidebar.views().len(), 3);
    }

    #[test]
    fn shifting_a_view_saves_the_views_in_their_new_order() {
        let path = fresh("shift_views").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.shift_view(3, Shift::Down, Some(sidebar::RowFocus::Rename));
        assert_eq!(saved_names(&path), ["Motor", "Producto", "Ideas"]);

        tray.shift_view(4, Shift::Up, None);
        assert_eq!(saved_names(&path), ["Producto", "Motor", "Ideas"]);
    }

    #[test]
    fn shifting_from_the_field_saves_the_order_but_not_what_was_typed() {
        let path = fresh("shift_field").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);
        tray.row_action(3, RowAction::Rename);
        tray.type_name("Producto nuevo");

        tray.shift_view(3, Shift::Down, Some(sidebar::RowFocus::Main));

        assert_eq!(saved_names(&path), ["Motor", "Producto", "Ideas"]);
        assert_eq!(
            tray.sidebar.rows(0)[4].typed.as_deref(),
            Some("Producto nuevo")
        );
        tray.enter_name("Producto nuevo");
        assert_eq!(saved_names(&path), ["Motor", "Producto nuevo", "Ideas"]);
    }

    /// El caso de la revisión: dos vistas seguidas bajan a la misma fila con
    /// el foco en el lápiz. La fila dibujada tiene que cambiar su pedido de
    /// foco, o Slint no lo cumple y el foco se queda en la vista que no es.
    #[test]
    fn the_same_focus_request_twice_changes_the_drawn_row() {
        let path = fresh("focus_serial").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.shift_view(3, Shift::Down, Some(sidebar::RowFocus::Rename));
        let first = item(tray.sidebar.rows(0).swap_remove(4));
        tray.sidebar.forget_focus();
        tray.shift_view(3, Shift::Down, Some(sidebar::RowFocus::Rename));
        let second = item(tray.sidebar.rows(0).swap_remove(4));

        assert_eq!(first.focus, RowFocus::Rename);
        assert_eq!(second.focus, RowFocus::Rename);
        assert_ne!(first.focus_serial, second.focus_serial);
        // Producto bajó y después Motor: vuelven al orden de antes.
        assert_eq!(saved_names(&path), ["Producto", "Motor", "Ideas"]);
    }

    /// El pedido de mostrar una fila llega a la fila dibujada, con su
    /// número (#78).
    #[test]
    fn a_field_error_asks_the_drawn_row_to_show() {
        let mut tray = tray(Settings::memory(None), true);
        tray.row_action(2, RowAction::Create);
        tray.sidebar.forget_focus();
        let before = item(tray.sidebar.rows(0).pop().unwrap());
        assert!(!before.show);

        tray.enter_name("");
        let after = item(tray.sidebar.rows(0).pop().unwrap());

        assert!(after.show);
        assert_ne!(after.focus_serial, 0);
    }

    #[test]
    fn a_click_on_down_saves_and_focuses_the_button() {
        let path = fresh("press_shift").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);
        tray.row_action(4, RowAction::Rename);
        tray.sidebar.forget_focus();

        // Clic en Bajar del campo de Motor, con el foco en otra parte.
        tray.press_shift(4, Shift::Down, None);

        assert_eq!(saved_names(&path), ["Producto", "Ideas", "Motor"]);
        assert_eq!(
            item(tray.sidebar.rows(0).swap_remove(5)).focus,
            RowFocus::Down
        );
    }

    #[test]
    fn a_shift_at_the_edges_or_off_a_view_does_not_write() {
        let path = fresh("shift_nothing").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.shift_view(3, Shift::Up, Some(sidebar::RowFocus::Rename));
        tray.shift_view(5, Shift::Down, Some(sidebar::RowFocus::Rename));
        tray.shift_view(2, Shift::Down, Some(sidebar::RowFocus::Create));
        tray.shift_view(0, Shift::Down, None);

        assert!(!path.exists());
        assert_eq!(tray.sidebar.views(), demo::views());
    }

    #[test]
    fn the_mode_button_saves_the_mode() {
        let path = fresh("mode").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.toggle_mode();

        assert!(tray.appearance.is_dark());
        assert!(
            config(&path).contains("mode = \"dark\""),
            "{}",
            config(&path)
        );
    }

    #[test]
    fn closing_and_adding_a_tab_saves_the_open_ones() {
        let path = fresh("tabs").join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.close_tab(0);
        assert!(
            config(&path)
                .contains("tabs = [\"pull-requests\", \"groupings\", \"checks\", \"security\"]"),
            "{}",
            config(&path)
        );

        tray.add_tab(0);
        assert!(config(&path).contains("tabs = [\"tickets\", \"pull-requests\""));
    }

    #[test]
    fn a_tab_click_that_changes_nothing_does_not_write() {
        let dir = fresh("tabs_nothing");
        let path = dir.join("config.toml");
        let mut tray = tray(Settings::file(path.clone()), false);

        tray.close_tab(9);
        tray.add_tab(0);

        assert!(!path.exists());
    }

    /// Lo que arma `main` con `--demo`: `start::open` da `Settings` en
    /// memoria (lo prueba `app`) y no hay resumen.
    #[test]
    fn demo_changes_stay_in_memory() {
        let start = app::start::open(true, || panic!("--demo pidió las rutas"), demo::now());
        let mut tray = tray_with(start.settings, start.state, true);
        tray.toggle_mode();
        tray.close_tab(0);
        tray.row_action(2, RowAction::Create);
        tray.enter_name("Consolas");
        tray.shift_view(3, Shift::Down, None);
        tray.tabs.choose(1, &tray.list());
        tray.shift_chosen(Shift::Up);
        tray.toggle_archive_chosen();

        assert_eq!(tray.list().archived, 1);
        assert!(tray.appearance.is_dark());
        assert_eq!(tray.tabs.open().len(), 4);
        assert_eq!(tray.sidebar.views().len(), 4);
        assert_eq!(tray.sidebar.views()[1].name, "Producto", "orden en memoria");
        assert!(!tray.settings.saves());
        assert!(!tray.state.saves());
        assert_eq!(tray.settings.notice(), None);
        assert_eq!(tray.summary_text(), None);
    }

    #[test]
    fn a_failed_save_shows_its_notice_in_the_summary() {
        let dir = fresh("failed");
        // Un archivo donde va la carpeta: guardar falla aunque corra como
        // root.
        let blocker = dir.join("carpeta-tapada");
        fs::write(&blocker, "").unwrap();
        let mut tray = tray(Settings::file(blocker.join("config.toml")), false);

        tray.toggle_mode();

        assert!(tray.appearance.is_dark(), "el cambio sigue en memoria");
        let text = tray.summary_text().unwrap();
        assert!(
            text.starts_with(
                "No se pudo guardar la config. El cambio dura hasta que cierres la app. "
            ),
            "{text}"
        );
        assert!(!text.contains("carpeta-tapada"), "sin la ruta: {text}");
    }
}
