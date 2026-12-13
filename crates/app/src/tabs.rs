//! Las pestañas del centro (requisitos, "La bandeja"): cuáles están, cuál
//! está elegida y la franja del `+` con las quitadas.
//!
//! La UI dibuja `items()` y `addable()` tal cual y avisa con índices. Qué se
//! quita, qué se agrega y en qué lugar se decide aquí (0017). Guardar qué
//! pestañas hay es de la config (#32, #34): aquí vive en memoria.
//!
//! Cada pestaña recuerda su fila elegida, la que muestra el detalle (#30).
//! Las flechas, Inicio y Fin la mueven (#66).

use domain::ItemRef;

use crate::Capability;
use crate::list::List;

/// Una pestaña del centro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Tickets,
    PullRequests,
    Groupings,
    Checks,
    Security,
}

impl Tab {
    /// Todas, en el orden fijo de la barra.
    pub const ALL: [Tab; 5] = [
        Tab::Tickets,
        Tab::PullRequests,
        Tab::Groupings,
        Tab::Checks,
        Tab::Security,
    ];

    /// El nombre en la pestaña.
    pub fn label(self) -> &'static str {
        match self {
            Tab::Tickets => "Tickets",
            Tab::PullRequests => "PRs",
            Tab::Groupings => "Agrupaciones",
            Tab::Checks => "CI",
            Tab::Security => "Seguridad",
        }
    }

    /// La capacidad que llena la pestaña (0012).
    pub fn capability(self) -> Capability {
        match self {
            Tab::Tickets => Capability::Tickets,
            Tab::PullRequests => Capability::PullRequests,
            Tab::Groupings => Capability::Groupings,
            Tab::Checks => Capability::Checks,
            Tab::Security => Capability::Security,
        }
    }

    /// Lugar en el orden fijo.
    fn position(self) -> usize {
        Self::ALL
            .iter()
            .position(|&t| t == self)
            .unwrap_or(Self::ALL.len())
    }
}

/// Una tecla sobre la lista del centro (#66): qué fila elegir respecto de la
/// elegida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Arriba: la anterior.
    Previous,
    /// Abajo: la siguiente.
    Next,
    /// Inicio: la primera.
    First,
    /// Fin: la última.
    Last,
    /// Enter o Espacio: la que tiene el foco. Es la elegida o, sin elegida,
    /// la primera.
    Current,
}

/// Una pestaña lista para dibujar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabItem {
    pub tab: Tab,
    pub label: &'static str,
    /// Cuántas filas tiene.
    pub count: usize,
    pub active: bool,
    /// Si lleva `×`. La última que queda no se quita.
    pub closable: bool,
}

/// El estado de las pestañas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs {
    /// Las que están, en el orden fijo. Nunca vacía.
    open: Vec<Tab>,
    active: Tab,
    /// Si la franja del `+` está abierta.
    adding: bool,
    /// La fila elegida de cada pestaña que la tiene.
    chosen: Vec<(Tab, ItemRef)>,
    /// Si la línea "N archivados" está abierta (#35). Una sola para todas
    /// las pestañas y listas; no se guarda.
    show_archived: bool,
}

impl Default for Tabs {
    /// Las cinco, con Tickets elegida y la franja cerrada.
    fn default() -> Self {
        Self {
            open: Tab::ALL.to_vec(),
            active: Tab::Tickets,
            adding: false,
            chosen: Vec::new(),
            show_archived: false,
        }
    }
}

impl Tabs {
    /// Las pestañas de la config (#32): solo `open`, en el orden fijo, con
    /// la primera elegida. Una repetida cuenta una vez. Sin ninguna, las
    /// cinco: la barra nunca queda vacía.
    pub fn with_open(open: impl IntoIterator<Item = Tab>) -> Self {
        let wanted: Vec<Tab> = open.into_iter().collect();
        let open: Vec<Tab> = Tab::ALL
            .into_iter()
            .filter(|tab| wanted.contains(tab))
            .collect();
        match open.first() {
            Some(&active) => Self {
                open,
                active,
                ..Self::default()
            },
            None => Self::default(),
        }
    }

    /// Las que están, en el orden fijo: lo que se guarda en la config (#34).
    pub fn open(&self) -> &[Tab] {
        &self.open
    }

    pub fn active(&self) -> Tab {
        self.active
    }

    pub fn is_adding(&self) -> bool {
        self.adding
    }

    /// Las pestañas que están, con su número. `count` dice cuántas filas
    /// tiene cada una.
    pub fn items(&self, count: impl Fn(Tab) -> usize) -> Vec<TabItem> {
        let closable = self.open.len() > 1;
        self.open
            .iter()
            .map(|&tab| TabItem {
                tab,
                label: tab.label(),
                count: count(tab),
                active: tab == self.active,
                closable,
            })
            .collect()
    }

    /// Las quitadas, en el orden fijo: lo que muestra la franja del `+`.
    pub fn addable(&self) -> Vec<Tab> {
        Tab::ALL
            .into_iter()
            .filter(|t| !self.open.contains(t))
            .collect()
    }

    /// Clic en la pestaña `index`: la elige y cierra la franja. `false` si no
    /// existe.
    pub fn select(&mut self, index: usize) -> bool {
        let Some(&tab) = self.open.get(index) else {
            return false;
        };
        self.active = tab;
        self.adding = false;
        true
    }

    /// La `×` de la pestaña `index`: la quita. Si era la elegida, pasa a la
    /// de la derecha o, si no hay, a la de la izquierda. `false` si no existe
    /// o es la última.
    pub fn close(&mut self, index: usize) -> bool {
        if self.open.len() <= 1 || index >= self.open.len() {
            return false;
        }
        let tab = self.open.remove(index);
        self.chosen.retain(|(t, _)| *t != tab);
        if tab == self.active {
            let next = index.min(self.open.len() - 1);
            self.active = self.open[next];
        }
        true
    }

    /// Clic en la fila `index` de `list`, la lista de la pestaña elegida: la
    /// elige en esa pestaña. `false` si no existe.
    pub fn choose(&mut self, index: usize, list: &List) -> bool {
        let Some(row) = list.rows.get(index) else {
            return false;
        };
        let active = self.active;
        self.chosen.retain(|(t, _)| *t != active);
        self.chosen.push((active, row.id.clone()));
        true
    }

    /// Una tecla sobre `list`, la lista que se ve de la pestaña elegida: elige
    /// otra fila según `step`. En los bordes no da la vuelta. Sin elegida, o
    /// si `list` ya no la muestra, abajo, Inicio, Enter y Espacio eligen la
    /// primera, y arriba y Fin la última. `false` si nada cambió.
    pub fn step(&mut self, step: Move, list: &List) -> bool {
        let Some(last) = list.rows.len().checked_sub(1) else {
            return false;
        };
        let here = self
            .chosen()
            .and_then(|id| list.rows.iter().position(|row| &row.id == id));
        let next = match (here, step) {
            (None, Move::Next | Move::First | Move::Current) => 0,
            (None, Move::Previous | Move::Last) => last,
            (Some(i), Move::Previous) => i.saturating_sub(1),
            (Some(i), Move::Next) => (i + 1).min(last),
            (Some(_), Move::First) => 0,
            (Some(_), Move::Last) => last,
            (Some(i), Move::Current) => i,
        };
        if here == Some(next) {
            return false;
        }
        self.choose(next, list)
    }

    /// La fila elegida de la pestaña elegida, si tiene.
    pub fn chosen(&self) -> Option<&ItemRef> {
        self.chosen
            .iter()
            .find(|(t, _)| *t == self.active)
            .map(|(_, id)| id)
    }

    /// Si la lista muestra lo archivado, al final (#35).
    pub fn shows_archived(&self) -> bool {
        self.show_archived
    }

    /// La línea "N archivados": la abre o la cierra.
    pub fn toggle_show_archived(&mut self) {
        self.show_archived = !self.show_archived;
    }

    /// El `+`: abre o cierra la franja.
    pub fn toggle_adding(&mut self) {
        self.adding = !self.adding;
    }

    /// Clic en la quitada `index` de `addable()`: vuelve a su lugar del
    /// orden fijo, queda elegida y la franja se cierra. `false` si no existe.
    pub fn add(&mut self, index: usize) -> bool {
        let Some(&tab) = self.addable().get(index) else {
            return false;
        };
        let at = self
            .open
            .iter()
            .position(|t| t.position() > tab.position())
            .unwrap_or(self.open.len());
        self.open.insert(at, tab);
        self.active = tab;
        self.adding = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    /// Las pestañas como texto: `*` la elegida y `×` si se puede quitar.
    fn sketch(tabs: &Tabs) -> Vec<String> {
        tabs.items(|_| 0)
            .iter()
            .map(|item| {
                let mark = if item.active { "*" } else { "" };
                let close = if item.closable { " ×" } else { "" };
                format!("{mark}{}{close}", item.label)
            })
            .collect()
    }

    fn labels(tabs: &[Tab]) -> Vec<&'static str> {
        tabs.iter().map(|t| t.label()).collect()
    }

    #[test]
    fn starts_with_the_five_tabs_and_tickets_chosen() {
        let tabs = Tabs::default();

        assert_eq!(
            sketch(&tabs),
            vec![
                "*Tickets ×",
                "PRs ×",
                "Agrupaciones ×",
                "CI ×",
                "Seguridad ×"
            ]
        );
        assert!(tabs.addable().is_empty());
        assert!(!tabs.is_adding());
    }

    // --- La línea de archivados (#35) ---

    #[test]
    fn the_archived_line_starts_closed_and_toggles_for_every_tab() {
        let mut tabs = Tabs::default();
        assert!(!tabs.shows_archived());

        tabs.toggle_show_archived();
        assert!(tabs.shows_archived());
        tabs.select(1);
        assert!(tabs.shows_archived(), "una sola para todas las pestañas");

        tabs.toggle_show_archived();
        assert!(!tabs.shows_archived());
    }

    // --- Desde la config (#32) ---

    #[test]
    fn with_open_keeps_only_those_in_the_fixed_order() {
        let tabs = Tabs::with_open([Tab::Security, Tab::Tickets]);

        assert_eq!(sketch(&tabs), vec!["*Tickets ×", "Seguridad ×"]);
        assert_eq!(labels(&tabs.addable()), vec!["PRs", "Agrupaciones", "CI"]);
    }

    #[test]
    fn with_open_counts_a_repeated_tab_once() {
        let tabs = Tabs::with_open([Tab::Checks, Tab::Checks]);

        assert_eq!(sketch(&tabs), vec!["*CI"]);
    }

    #[test]
    fn with_open_and_nothing_gives_the_five() {
        assert_eq!(Tabs::with_open([]), Tabs::default());
    }

    #[test]
    fn items_carry_the_count_of_each_tab() {
        let tabs = Tabs::default();
        let counts: Vec<usize> = tabs
            .items(|tab| tab.position() * 10)
            .iter()
            .map(|item| item.count)
            .collect();

        assert_eq!(counts, vec![0, 10, 20, 30, 40]);
    }

    #[test]
    fn each_tab_maps_to_its_capability() {
        let capabilities: Vec<Capability> = Tab::ALL.iter().map(|t| t.capability()).collect();

        assert_eq!(
            capabilities,
            vec![
                Capability::Tickets,
                Capability::PullRequests,
                Capability::Groupings,
                Capability::Checks,
                Capability::Security
            ]
        );
    }

    #[test]
    fn clicking_a_tab_chooses_it() {
        let mut tabs = Tabs::default();

        assert!(tabs.select(3));
        assert_eq!(tabs.active(), Tab::Checks);
        assert_eq!(sketch(&tabs)[3], "*CI ×");
    }

    #[test]
    fn closing_another_tab_keeps_the_chosen_one() {
        let mut tabs = Tabs::default();
        tabs.select(2);

        assert!(tabs.close(0));
        assert_eq!(tabs.active(), Tab::Groupings);
        assert_eq!(
            sketch(&tabs),
            vec!["PRs ×", "*Agrupaciones ×", "CI ×", "Seguridad ×"]
        );
        assert_eq!(labels(&tabs.addable()), vec!["Tickets"]);
    }

    #[test]
    fn closing_the_chosen_tab_chooses_the_one_on_its_right() {
        let mut tabs = Tabs::default();
        tabs.select(1);

        assert!(tabs.close(1));
        assert_eq!(tabs.active(), Tab::Groupings);
    }

    #[test]
    fn closing_the_chosen_last_tab_chooses_the_one_on_its_left() {
        let mut tabs = Tabs::default();
        tabs.select(4);

        assert!(tabs.close(4));
        assert_eq!(tabs.active(), Tab::Checks);
    }

    #[test]
    fn the_last_tab_cannot_be_closed_and_has_no_close_button() {
        let mut tabs = Tabs::default();
        for _ in 0..4 {
            assert!(tabs.close(0));
        }

        assert_eq!(sketch(&tabs), vec!["*Seguridad"]);
        assert!(!tabs.close(0));
        assert_eq!(sketch(&tabs), vec!["*Seguridad"]);
    }

    #[test]
    fn missing_indexes_do_nothing() {
        let mut tabs = Tabs::default();
        tabs.close(1);
        let before = tabs.clone();

        assert!(!tabs.select(4));
        assert!(!tabs.close(4));
        assert!(!tabs.close(usize::MAX));
        assert!(!tabs.add(1));
        assert!(!tabs.add(usize::MAX));
        assert_eq!(tabs, before);
    }

    #[test]
    fn adding_puts_the_tab_back_in_its_place_and_chooses_it() {
        let mut tabs = Tabs::default();
        tabs.close(3);
        tabs.close(1);
        tabs.toggle_adding();
        assert!(tabs.is_adding());
        assert_eq!(labels(&tabs.addable()), vec!["PRs", "CI"]);

        assert!(tabs.add(1));
        assert_eq!(
            sketch(&tabs),
            vec!["Tickets ×", "Agrupaciones ×", "*CI ×", "Seguridad ×"]
        );
        assert!(!tabs.is_adding());

        assert!(tabs.add(0));
        assert_eq!(tabs.active(), Tab::PullRequests);
        assert_eq!(
            sketch(&tabs),
            sketch(&{
                let mut all = Tabs::default();
                all.select(1);
                all
            })
        );
    }

    #[test]
    fn adding_after_the_last_open_tab_goes_at_the_end() {
        let mut tabs = Tabs::default();
        tabs.close(4);

        assert!(tabs.add(0));
        assert_eq!(sketch(&tabs)[4], "*Seguridad ×");
    }

    #[test]
    fn plus_toggles_the_strip_and_choosing_a_tab_closes_it() {
        let mut tabs = Tabs::default();

        tabs.toggle_adding();
        assert!(tabs.is_adding());
        tabs.toggle_adding();
        assert!(!tabs.is_adding());

        tabs.toggle_adding();
        tabs.select(0);
        assert!(!tabs.is_adding());
    }

    // --- Fila elegida ---

    fn list_of(tabs: &Tabs) -> List {
        List::of(
            tabs.active(),
            &demo::snapshot(),
            &demo::context(),
            &crate::Filter::All,
        )
    }

    /// El título de la fila elegida en la pestaña elegida.
    fn chosen_title(tabs: &Tabs) -> Option<String> {
        let list = list_of(tabs);
        let id = tabs.chosen()?;
        list.rows
            .iter()
            .find(|r| &r.id == id)
            .map(|r| r.title.clone())
    }

    #[test]
    fn starts_with_nothing_chosen() {
        assert_eq!(Tabs::default().chosen(), None);
    }

    #[test]
    fn clicking_a_row_chooses_it() {
        let mut tabs = Tabs::default();
        let list = list_of(&tabs);

        assert!(tabs.choose(1, &list));
        assert_eq!(tabs.chosen(), Some(&list.rows[1].id));
        assert_eq!(
            chosen_title(&tabs).as_deref(),
            Some("Barra de bloques en el detalle")
        );

        assert!(tabs.choose(0, &list));
        assert_eq!(chosen_title(&tabs).as_deref(), Some("Exportar a CSV"));
    }

    #[test]
    fn clicking_a_missing_row_keeps_the_chosen_one() {
        let mut tabs = Tabs::default();
        let list = list_of(&tabs);
        tabs.choose(2, &list);

        assert!(!tabs.choose(list.rows.len(), &list));
        assert!(!tabs.choose(usize::MAX, &list));
        assert_eq!(tabs.chosen(), Some(&list.rows[2].id));
    }

    #[test]
    fn each_tab_keeps_its_own_chosen_row() {
        let mut tabs = Tabs::default();
        tabs.choose(1, &list_of(&tabs));

        tabs.select(1);
        assert_eq!(tabs.chosen(), None, "PRs todavía no tiene elegida");
        tabs.choose(0, &list_of(&tabs));
        assert_eq!(
            chosen_title(&tabs).as_deref(),
            Some("Actualizar las acciones de CI")
        );

        tabs.select(0);
        assert_eq!(
            chosen_title(&tabs).as_deref(),
            Some("Barra de bloques en el detalle")
        );
    }

    #[test]
    fn closing_a_tab_forgets_its_chosen_row() {
        let mut tabs = Tabs::default();
        tabs.choose(1, &list_of(&tabs));
        tabs.select(1);
        tabs.choose(0, &list_of(&tabs));

        // Quita Tickets, que no es la elegida: PRs sigue con la suya.
        assert!(tabs.close(0));
        assert_eq!(tabs.active(), Tab::PullRequests);
        assert!(tabs.chosen().is_some());

        // Quita PRs, la elegida: pasa a Agrupaciones, sin elegida.
        assert!(tabs.close(0));
        assert_eq!(tabs.active(), Tab::Groupings);
        assert_eq!(tabs.chosen(), None);

        // Al volver, Tickets y PRs parten sin elegida.
        tabs.add(0);
        assert_eq!(tabs.active(), Tab::Tickets);
        assert_eq!(tabs.chosen(), None);
        tabs.add(0);
        assert_eq!(tabs.active(), Tab::PullRequests);
        assert_eq!(tabs.chosen(), None);
    }

    // --- Flechas (#66) ---

    /// El lugar de la elegida en `list`.
    fn place(tabs: &Tabs, list: &List) -> Option<usize> {
        list.clone().with_chosen(tabs.chosen()).chosen_index()
    }

    /// `list` con solo las filas de `range`: lo que queda tras cambiar el
    /// alcance.
    fn slice(list: &List, range: std::ops::Range<usize>) -> List {
        List {
            rows: list.rows[range].to_vec(),
            ..list.clone()
        }
    }

    #[test]
    fn down_and_up_choose_the_next_and_the_previous_row() {
        let mut tabs = Tabs::default();
        let list = list_of(&tabs);
        tabs.choose(1, &list);

        assert!(tabs.step(Move::Next, &list));
        assert_eq!(place(&tabs, &list), Some(2));
        assert!(tabs.step(Move::Next, &list));
        assert_eq!(place(&tabs, &list), Some(3));
        assert!(tabs.step(Move::Previous, &list));
        assert_eq!(place(&tabs, &list), Some(2));
    }

    #[test]
    fn home_and_end_choose_the_first_and_the_last_row() {
        let mut tabs = Tabs::default();
        let list = list_of(&tabs);
        let last = list.rows.len() - 1;
        tabs.choose(2, &list);

        assert!(tabs.step(Move::Last, &list));
        assert_eq!(place(&tabs, &list), Some(last));
        assert!(tabs.step(Move::First, &list));
        assert_eq!(place(&tabs, &list), Some(0));
    }

    #[test]
    fn edges_do_not_wrap_around() {
        let mut tabs = Tabs::default();
        let list = list_of(&tabs);
        let last = list.rows.len() - 1;

        tabs.choose(0, &list);
        assert!(!tabs.step(Move::Previous, &list));
        assert!(!tabs.step(Move::First, &list));
        assert_eq!(place(&tabs, &list), Some(0));

        tabs.choose(last, &list);
        assert!(!tabs.step(Move::Next, &list));
        assert!(!tabs.step(Move::Last, &list));
        assert_eq!(place(&tabs, &list), Some(last));
    }

    #[test]
    fn enter_keeps_the_chosen_row() {
        let mut tabs = Tabs::default();
        let list = list_of(&tabs);
        tabs.choose(3, &list);

        assert!(!tabs.step(Move::Current, &list));
        assert_eq!(place(&tabs, &list), Some(3));
    }

    #[test]
    fn without_a_chosen_row_down_home_and_enter_choose_the_first() {
        for step in [Move::Next, Move::First, Move::Current] {
            let mut tabs = Tabs::default();
            let list = list_of(&tabs);

            assert!(tabs.step(step, &list), "{step:?}");
            assert_eq!(place(&tabs, &list), Some(0), "{step:?}");
        }
    }

    #[test]
    fn without_a_chosen_row_up_and_end_choose_the_last() {
        for step in [Move::Previous, Move::Last] {
            let mut tabs = Tabs::default();
            let list = list_of(&tabs);

            assert!(tabs.step(step, &list), "{step:?}");
            assert_eq!(place(&tabs, &list), Some(list.rows.len() - 1), "{step:?}");
        }
    }

    #[test]
    fn a_chosen_row_the_list_no_longer_shows_counts_as_none() {
        let mut tabs = Tabs::default();
        let all = list_of(&tabs);
        tabs.choose(0, &all);
        // Otro alcance: la elegida ya no está, y las demás corren un lugar.
        let scoped = slice(&all, 1..4);

        assert!(tabs.step(Move::Next, &scoped));
        assert_eq!(tabs.chosen(), Some(&all.rows[1].id));

        tabs.choose(0, &all);
        assert!(tabs.step(Move::Previous, &scoped));
        assert_eq!(tabs.chosen(), Some(&all.rows[3].id));

        tabs.choose(0, &all);
        assert!(tabs.step(Move::Current, &scoped));
        assert_eq!(tabs.chosen(), Some(&all.rows[1].id));
    }

    #[test]
    fn an_empty_list_changes_nothing() {
        let mut tabs = Tabs::default();
        let all = list_of(&tabs);
        let empty = slice(&all, 0..0);

        for step in [
            Move::Previous,
            Move::Next,
            Move::First,
            Move::Last,
            Move::Current,
        ] {
            assert!(!tabs.step(step, &empty), "{step:?}");
            assert_eq!(tabs.chosen(), None, "{step:?}");
        }

        tabs.choose(2, &all);
        assert!(!tabs.step(Move::Next, &empty));
        assert_eq!(tabs.chosen(), Some(&all.rows[2].id), "la elegida se queda");
    }

    #[test]
    fn a_one_row_list_stays_on_its_row() {
        let mut tabs = Tabs::default();
        let one = slice(&list_of(&tabs), 0..1);

        assert!(tabs.step(Move::Previous, &one));
        assert_eq!(place(&tabs, &one), Some(0));
        for step in [Move::Previous, Move::Next, Move::First, Move::Last] {
            assert!(!tabs.step(step, &one), "{step:?}");
        }
    }

    #[test]
    fn arrows_move_only_the_chosen_row_of_the_active_tab() {
        let mut tabs = Tabs::default();
        tabs.choose(1, &list_of(&tabs));
        tabs.select(1);

        assert!(tabs.step(Move::Next, &list_of(&tabs)));
        assert_eq!(place(&tabs, &list_of(&tabs)), Some(0), "PRs parte de cero");

        tabs.select(0);
        assert_eq!(
            chosen_title(&tabs).as_deref(),
            Some("Barra de bloques en el detalle"),
            "Tickets sigue igual"
        );
    }

    #[test]
    fn closing_a_tab_keeps_the_strip_open() {
        let mut tabs = Tabs::default();
        tabs.toggle_adding();

        assert!(tabs.close(2));
        assert!(tabs.is_adding());
        assert_eq!(labels(&tabs.addable()), vec!["Agrupaciones"]);
    }
}
