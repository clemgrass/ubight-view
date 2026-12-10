//! El panel izquierdo: "Todo", "Te necesita" y las vistas como carpetas
//! (requisitos, "La bandeja").
//!
//! La UI dibuja `rows()` tal cual y avisa con el índice de la fila. Qué se
//! elige y qué carpeta se abre se decide aquí (0017).

use domain::View;

use crate::Filter;

/// Qué es una fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    All,
    NeedsYou,
    /// El título "Mis vistas". No se elige.
    Heading,
    View,
    Project,
}

/// Una fila del panel, lista para dibujar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub label: String,
    /// El número a la derecha: cuántos proyectos tiene una vista, o cuántas
    /// filas tiene "Te necesita".
    pub count: Option<usize>,
    /// Si la carpeta está abierta. Solo en vistas.
    pub open: bool,
    pub selected: bool,
}

/// Lo elegido en el panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    All,
    NeedsYou,
    View(usize),
    Project { view: usize, project: usize },
}

/// El estado del panel izquierdo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sidebar {
    views: Vec<View>,
    open: Vec<bool>,
    selection: Selection,
}

const ALL: &str = "Todo";
const NEEDS_YOU: &str = "Te necesita";
const HEADING: &str = "Mis vistas";

impl Sidebar {
    /// Arranca con "Todo" elegido y las carpetas cerradas.
    pub fn new(views: Vec<View>) -> Self {
        let open = vec![false; views.len()];
        Self {
            views,
            open,
            selection: Selection::All,
        }
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Las filas, en orden. Los proyectos de una vista solo salen si está
    /// abierta. "Te necesita" lleva `needs_you` si es mayor que 0.
    pub fn rows(&self, needs_you: usize) -> Vec<Row> {
        self.entries()
            .into_iter()
            .map(|(kind, target)| {
                let (label, count, open) = match target {
                    None => (HEADING.to_owned(), None, false),
                    Some(Selection::All) => (ALL.to_owned(), None, false),
                    Some(Selection::NeedsYou) => (
                        NEEDS_YOU.to_owned(),
                        (needs_you > 0).then_some(needs_you),
                        false,
                    ),
                    Some(Selection::View(v)) => (
                        self.views[v].name.clone(),
                        Some(self.views[v].projects.len()),
                        self.open[v],
                    ),
                    Some(Selection::Project { view, project }) => {
                        (self.views[view].projects[project].id.clone(), None, false)
                    }
                };
                Row {
                    kind,
                    label,
                    count,
                    open,
                    selected: target == Some(self.selection),
                }
            })
            .collect()
    }

    /// Clic en una fila. Una vista se elige y se abre o se cierra; lo demás
    /// solo se elige. Devuelve `false` si la fila no existe o es el título.
    pub fn click(&mut self, row: usize) -> bool {
        let Some(target) = self.target(row) else {
            return false;
        };
        if let Selection::View(v) = target {
            self.open[v] = !self.open[v];
        }
        self.selection = target;
        true
    }

    /// Elige una fila sin abrir ni cerrar nada. Lo usa el panel plegado.
    pub fn select(&mut self, row: usize) -> bool {
        let Some(target) = self.target(row) else {
            return false;
        };
        self.selection = target;
        true
    }

    /// El filtro de lo elegido: "Todo", "Te necesita", los proyectos de una
    /// vista o uno solo. "Te necesita" no se combina con una vista: es una
    /// fila aparte y mira todos los proyectos (#63).
    pub fn filter(&self) -> Filter {
        match self.selection {
            Selection::All => Filter::All,
            Selection::NeedsYou => Filter::NeedsYou,
            Selection::View(v) => Filter::Projects(self.views[v].projects.clone()),
            Selection::Project { view, project } => {
                Filter::Projects(vec![self.views[view].projects[project].clone()])
            }
        }
    }

    /// El alcance de lo elegido, para el encabezado del centro.
    pub fn scope(&self) -> String {
        match self.selection {
            Selection::All => ALL.to_owned(),
            Selection::NeedsYou => NEEDS_YOU.to_owned(),
            Selection::View(v) => {
                let view = &self.views[v];
                match view.projects.len() {
                    0 => format!("{} · sin proyectos", view.name),
                    1 => format!("{} · 1 proyecto", view.name),
                    n => format!("{} · {n} proyectos", view.name),
                }
            }
            Selection::Project { view, project } => {
                let view = &self.views[view];
                format!("{} · {}", view.projects[project].id, view.name)
            }
        }
    }

    /// Lo que se elige con la fila, o `None` si es el título o no existe.
    fn target(&self, row: usize) -> Option<Selection> {
        self.entries().get(row).and_then(|&(_, target)| target)
    }

    /// Las filas como pares tipo y destino. El título no tiene destino.
    fn entries(&self) -> Vec<(RowKind, Option<Selection>)> {
        let mut out = vec![
            (RowKind::All, Some(Selection::All)),
            (RowKind::NeedsYou, Some(Selection::NeedsYou)),
            (RowKind::Heading, None),
        ];
        for (v, view) in self.views.iter().enumerate() {
            out.push((RowKind::View, Some(Selection::View(v))));
            if self.open[v] {
                out.extend((0..view.projects.len()).map(|project| {
                    (
                        RowKind::Project,
                        Some(Selection::Project { view: v, project }),
                    )
                }));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{ItemRef, ServiceId};

    fn views() -> Vec<View> {
        let repo = |id: &str| ItemRef::new(ServiceId::new("github"), id);
        vec![
            View {
                name: "Juegos".to_owned(),
                projects: vec![repo("demo/uno"), repo("demo/dos")],
            },
            View {
                name: "Vacía".to_owned(),
                projects: Vec::new(),
            },
        ]
    }

    /// Las filas como texto corto: `*` elegida, `v`/`>` carpeta abierta o
    /// cerrada, y el número entre paréntesis.
    fn sketch(sidebar: &Sidebar) -> Vec<String> {
        sketch_with(sidebar, 0)
    }

    fn sketch_with(sidebar: &Sidebar, needs_you: usize) -> Vec<String> {
        sidebar
            .rows(needs_you)
            .iter()
            .map(|row| {
                let mark = if row.selected { "*" } else { "" };
                let folder = match (row.kind, row.open) {
                    (RowKind::View, true) => "v ",
                    (RowKind::View, false) => "> ",
                    (RowKind::Project, _) => "  ",
                    _ => "",
                };
                let count = row.count.map(|n| format!(" ({n})")).unwrap_or_default();
                format!("{mark}{folder}{}{count}", row.label)
            })
            .collect()
    }

    #[test]
    fn starts_on_all_with_folders_closed() {
        let sidebar = Sidebar::new(views());

        assert_eq!(
            sketch(&sidebar),
            vec![
                "*Todo",
                "Te necesita",
                "Mis vistas",
                "> Juegos (2)",
                "> Vacía (0)"
            ]
        );
        assert_eq!(sidebar.selection(), Selection::All);
        assert_eq!(sidebar.rows(0)[2].kind, RowKind::Heading);
    }

    #[test]
    fn clicking_a_view_selects_it_and_opens_its_projects() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.click(3));
        assert_eq!(
            sketch(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas",
                "*v Juegos (2)",
                "  demo/uno",
                "  demo/dos",
                "> Vacía (0)"
            ]
        );
        assert_eq!(sidebar.rows(0)[4].kind, RowKind::Project);
        assert_eq!(sidebar.scope(), "Juegos · 2 proyectos");
    }

    #[test]
    fn clicking_a_project_selects_it() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);

        assert!(sidebar.click(5));
        assert_eq!(
            sidebar.selection(),
            Selection::Project {
                view: 0,
                project: 1
            }
        );
        assert_eq!(sidebar.scope(), "demo/dos · Juegos");
        assert!(sidebar.rows(0)[5].selected);
    }

    #[test]
    fn closing_a_view_with_its_project_selected_selects_the_view() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        sidebar.click(4);

        assert!(sidebar.click(3));
        assert_eq!(sidebar.selection(), Selection::View(0));
        assert_eq!(
            sketch(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas",
                "*> Juegos (2)",
                "> Vacía (0)"
            ]
        );
    }

    #[test]
    fn empty_view_opens_without_projects() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.click(4));
        assert_eq!(sidebar.rows(0).len(), 5);
        assert!(sidebar.rows(0)[4].open);
        assert_eq!(sidebar.scope(), "Vacía · sin proyectos");
    }

    #[test]
    fn needs_you_and_all_are_selectable() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.click(1));
        assert_eq!(sidebar.selection(), Selection::NeedsYou);
        assert_eq!(sidebar.scope(), "Te necesita");
        assert!(sidebar.click(0));
        assert_eq!(sidebar.scope(), "Todo");
    }

    #[test]
    fn heading_and_missing_rows_do_nothing() {
        let mut sidebar = Sidebar::new(views());
        let before = sidebar.clone();

        assert!(!sidebar.click(2));
        assert!(!sidebar.click(5));
        assert!(!sidebar.click(usize::MAX));
        assert!(!sidebar.select(2));
        assert!(!sidebar.select(99));
        assert_eq!(sidebar, before);
    }

    #[test]
    fn select_does_not_open_or_close() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.select(3));
        assert_eq!(sidebar.selection(), Selection::View(0));
        assert!(!sidebar.rows(0)[3].open);
    }

    #[test]
    fn without_views_only_the_fixed_rows_remain() {
        let sidebar = Sidebar::new(Vec::new());

        assert_eq!(sketch(&sidebar), vec!["*Todo", "Te necesita", "Mis vistas"]);
    }

    #[test]
    fn one_project_is_singular() {
        let mut sidebar = Sidebar::new(vec![View {
            name: "Sola".to_owned(),
            projects: vec![ItemRef::new(ServiceId::new("jira"), "DEMO")],
        }]);
        sidebar.click(3);

        assert_eq!(sidebar.scope(), "Sola · 1 proyecto");
    }

    #[test]
    fn needs_you_shows_its_count() {
        let sidebar = Sidebar::new(views());

        assert_eq!(sketch_with(&sidebar, 8)[1], "Te necesita (8)");
        assert_eq!(sketch_with(&sidebar, 1)[1], "Te necesita (1)");
    }

    #[test]
    fn needs_you_without_anything_has_no_count() {
        let sidebar = Sidebar::new(views());

        assert_eq!(sidebar.rows(0)[1].count, None);
        // El número es solo de "Te necesita": las vistas siguen con el suyo.
        assert_eq!(sketch_with(&sidebar, 8)[3], "> Juegos (2)");
        assert_eq!(sketch_with(&sidebar, 8)[0], "*Todo");
    }

    fn repo(id: &str) -> ItemRef {
        ItemRef::new(ServiceId::new("github"), id)
    }

    #[test]
    fn all_and_needs_you_filter_every_project() {
        let mut sidebar = Sidebar::new(views());
        assert_eq!(sidebar.filter(), Filter::All);

        sidebar.click(1);
        assert_eq!(sidebar.filter(), Filter::NeedsYou);
        sidebar.click(0);
        assert_eq!(sidebar.filter(), Filter::All);
    }

    #[test]
    fn a_view_filters_its_projects_and_a_project_only_itself() {
        let mut sidebar = Sidebar::new(views());

        sidebar.click(3);
        assert_eq!(
            sidebar.filter(),
            Filter::Projects(vec![repo("demo/uno"), repo("demo/dos")])
        );
        sidebar.click(5);
        assert_eq!(sidebar.filter(), Filter::Projects(vec![repo("demo/dos")]));
    }

    #[test]
    fn an_empty_view_filters_everything_out() {
        let mut sidebar = Sidebar::new(views());

        sidebar.click(4);
        assert_eq!(sidebar.filter(), Filter::Projects(Vec::new()));
    }
}
