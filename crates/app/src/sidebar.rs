//! El panel izquierdo: "Todo", "Te necesita" y las vistas como carpetas
//! (requisitos, "La bandeja").
//!
//! La UI dibuja `rows()` tal cual y avisa con el índice de la fila. Qué se
//! elige y qué carpeta se abre se decide aquí (0017).

use domain::{ItemRef, View};

use crate::Filter;
use crate::views::{self, ViewError};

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

    /// Las vistas, en su orden: lo que se guarda en la config (#34).
    pub fn views(&self) -> &[View] {
        &self.views
    }

    /// Crea una vista vacía al final, con la carpeta cerrada, y devuelve su
    /// lugar. Lo elegido no cambia. Ver `views::clean_name` para el nombre.
    pub fn create_view(&mut self, name: &str) -> Result<usize, ViewError> {
        let name = views::clean_name(name, &self.views, None)?;
        self.views.push(View {
            name,
            projects: Vec::new(),
        });
        self.open.push(false);
        Ok(self.views.len() - 1)
    }

    /// Cambia el nombre de la vista `view`. Su propio nombre, o el mismo con
    /// otras mayúsculas, vale.
    pub fn rename_view(&mut self, view: usize, name: &str) -> Result<(), ViewError> {
        if view >= self.views.len() {
            return Err(ViewError::Missing);
        }
        self.views[view].name = views::clean_name(name, &self.views, Some(view))?;
        Ok(())
    }

    /// Borra la vista `view`. Si era la elegida, o tenía elegido un
    /// proyecto suyo, vuelve a "Todo". Las de abajo corren un lugar y lo
    /// elegido las sigue.
    pub fn delete_view(&mut self, view: usize) -> Result<(), ViewError> {
        if view >= self.views.len() {
            return Err(ViewError::Missing);
        }
        self.views.remove(view);
        self.open.remove(view);
        self.selection = match self.selection {
            Selection::View(v) | Selection::Project { view: v, .. } if v == view => Selection::All,
            Selection::View(v) if v > view => Selection::View(v - 1),
            Selection::Project { view: v, project } if v > view => Selection::Project {
                view: v - 1,
                project,
            },
            other => other,
        };
        Ok(())
    }

    /// Agrega `project` al final de la vista `view`. Un proyecto puede estar
    /// en varias vistas, pero una vez en cada una.
    pub fn add_project(&mut self, view: usize, project: ItemRef) -> Result<(), ViewError> {
        let projects = &mut self.views.get_mut(view).ok_or(ViewError::Missing)?.projects;
        if projects.contains(&project) {
            return Err(ViewError::ProjectRepeated);
        }
        projects.push(project);
        Ok(())
    }

    /// Quita el proyecto `project` de la vista `view`. Si era el elegido,
    /// elige su vista. Los de abajo corren un lugar y lo elegido los sigue.
    pub fn remove_project(&mut self, view: usize, project: usize) -> Result<(), ViewError> {
        let projects = &mut self.views.get_mut(view).ok_or(ViewError::Missing)?.projects;
        if project >= projects.len() {
            return Err(ViewError::Missing);
        }
        projects.remove(project);
        if let Selection::Project {
            view: v,
            project: p,
        } = self.selection
            && v == view
        {
            self.selection = match p.cmp(&project) {
                std::cmp::Ordering::Equal => Selection::View(view),
                std::cmp::Ordering::Greater => Selection::Project {
                    view,
                    project: p - 1,
                },
                std::cmp::Ordering::Less => self.selection,
            };
        }
        Ok(())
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

    // --- Crear, renombrar y borrar vistas; agregar y quitar proyectos (#34) ---

    fn names(sidebar: &Sidebar) -> Vec<&str> {
        sidebar.views().iter().map(|v| v.name.as_str()).collect()
    }

    fn ids(sidebar: &Sidebar, view: usize) -> Vec<&str> {
        sidebar.views()[view]
            .projects
            .iter()
            .map(|p| p.id.as_str())
            .collect()
    }

    #[test]
    fn creating_a_view_adds_it_at_the_end_closed_and_keeps_the_selection() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);

        assert_eq!(sidebar.create_view("Consolas"), Ok(2));

        assert_eq!(names(&sidebar), ["Juegos", "Vacía", "Consolas"]);
        assert_eq!(sidebar.selection(), Selection::View(0));
        assert_eq!(
            sketch(&sidebar).last().map(String::as_str),
            Some("> Consolas (0)")
        );
    }

    #[test]
    fn a_name_is_saved_without_spaces_around() {
        let mut sidebar = Sidebar::new(Vec::new());

        assert_eq!(sidebar.create_view("  Mis  ideas \t"), Ok(0));

        assert_eq!(names(&sidebar), ["Mis  ideas"]);
    }

    #[test]
    fn an_empty_name_is_refused() {
        let mut sidebar = Sidebar::new(views());
        let before = sidebar.clone();

        for name in ["", "   ", "\t\n"] {
            assert_eq!(sidebar.create_view(name), Err(ViewError::Empty), "{name:?}");
            assert_eq!(
                sidebar.rename_view(0, name),
                Err(ViewError::Empty),
                "{name:?}"
            );
        }
        assert_eq!(sidebar, before);
    }

    #[test]
    fn a_repeated_name_is_refused_without_case_or_extra_spaces() {
        let mut sidebar = Sidebar::new(views());
        sidebar.create_view("Mis ideas").unwrap();
        let before = sidebar.clone();

        for name in ["Juegos", "juegos", " JUEGOS ", "VACÍA", "mis  ideas"] {
            assert_eq!(
                sidebar.create_view(name),
                Err(ViewError::Repeated),
                "{name:?}"
            );
        }
        assert_eq!(sidebar, before);
        // Otro nombre parecido sí vale.
        assert!(sidebar.create_view("Juegos viejos").is_ok());
        assert!(sidebar.create_view("Vacia").is_ok());
    }

    #[test]
    fn renaming_changes_only_the_name() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        sidebar.click(4);

        assert_eq!(sidebar.rename_view(0, " Consolas "), Ok(()));

        assert_eq!(names(&sidebar), ["Consolas", "Vacía"]);
        assert_eq!(ids(&sidebar, 0), ["demo/uno", "demo/dos"]);
        assert_eq!(sidebar.scope(), "demo/uno · Consolas");
    }

    #[test]
    fn renaming_to_its_own_name_or_changing_its_case_is_fine() {
        let mut sidebar = Sidebar::new(views());

        assert_eq!(sidebar.rename_view(0, "Juegos"), Ok(()));
        assert_eq!(sidebar.rename_view(0, "JUEGOS"), Ok(()));

        assert_eq!(names(&sidebar), ["JUEGOS", "Vacía"]);
    }

    #[test]
    fn renaming_to_the_name_of_another_view_is_refused() {
        let mut sidebar = Sidebar::new(views());

        assert_eq!(sidebar.rename_view(0, "vacía"), Err(ViewError::Repeated));
        assert_eq!(names(&sidebar), ["Juegos", "Vacía"]);
    }

    #[test]
    fn a_view_repeated_in_the_file_can_keep_its_own_name() {
        // Dos vistas con el mismo nombre, como las puede traer el archivo.
        let mut sidebar = Sidebar::new(vec![
            View {
                name: "Producto".to_owned(),
                projects: Vec::new(),
            },
            View {
                name: "producto".to_owned(),
                projects: Vec::new(),
            },
        ]);

        assert_eq!(sidebar.rename_view(0, "Producto"), Ok(()));
        assert_eq!(sidebar.rename_view(1, "PRODUCTO"), Ok(()));
        assert_eq!(sidebar.create_view("producto"), Err(ViewError::Repeated));
        assert_eq!(names(&sidebar), ["Producto", "PRODUCTO"]);
    }

    #[test]
    fn deleting_the_chosen_view_goes_back_to_all() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(4);

        assert_eq!(sidebar.delete_view(1), Ok(()));

        assert_eq!(names(&sidebar), ["Juegos"]);
        assert_eq!(sidebar.selection(), Selection::All);
        assert_eq!(
            sketch(&sidebar),
            vec!["*Todo", "Te necesita", "Mis vistas", "> Juegos (2)"]
        );
    }

    #[test]
    fn deleting_a_view_with_its_project_chosen_goes_back_to_all() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        sidebar.click(5);

        assert_eq!(sidebar.delete_view(0), Ok(()));

        assert_eq!(sidebar.selection(), Selection::All);
        assert_eq!(sidebar.filter(), Filter::All);
    }

    #[test]
    fn deleting_a_view_above_keeps_the_chosen_one_and_its_folder() {
        let mut sidebar = Sidebar::new(views());
        sidebar.create_view("Consolas").unwrap();
        sidebar.add_project(2, repo("demo/tres")).unwrap();
        // Abre Consolas (fila 5) y elige su proyecto (fila 6).
        sidebar.click(5);
        sidebar.click(6);

        assert_eq!(sidebar.delete_view(0), Ok(()));

        assert_eq!(
            sidebar.selection(),
            Selection::Project {
                view: 1,
                project: 0
            }
        );
        assert_eq!(sidebar.scope(), "demo/tres · Consolas");
        assert_eq!(
            sketch(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas",
                "> Vacía (0)",
                "v Consolas (1)",
                "*  demo/tres"
            ]
        );
    }

    #[test]
    fn deleting_a_view_below_keeps_everything_else() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);

        assert_eq!(sidebar.delete_view(1), Ok(()));

        assert_eq!(sidebar.selection(), Selection::View(0));
        assert!(sidebar.rows(0)[3].open);
    }

    #[test]
    fn a_project_can_be_in_several_views() {
        let mut sidebar = Sidebar::new(views());

        assert_eq!(sidebar.add_project(1, repo("demo/uno")), Ok(()));

        assert_eq!(ids(&sidebar, 0), ["demo/uno", "demo/dos"]);
        assert_eq!(ids(&sidebar, 1), ["demo/uno"]);
    }

    #[test]
    fn a_project_twice_in_the_same_view_is_refused() {
        let mut sidebar = Sidebar::new(views());

        assert_eq!(
            sidebar.add_project(0, repo("demo/dos")),
            Err(ViewError::ProjectRepeated)
        );
        assert_eq!(ids(&sidebar, 0), ["demo/uno", "demo/dos"]);
        // El mismo id en otro servicio es otro proyecto.
        assert_eq!(
            sidebar.add_project(0, ItemRef::new(ServiceId::new("jira"), "demo/dos")),
            Ok(())
        );
    }

    #[test]
    fn removing_the_chosen_project_chooses_its_view() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        sidebar.click(5);

        assert_eq!(sidebar.remove_project(0, 1), Ok(()));

        assert_eq!(ids(&sidebar, 0), ["demo/uno"]);
        assert_eq!(sidebar.selection(), Selection::View(0));
    }

    #[test]
    fn removing_a_project_above_keeps_the_chosen_one() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        sidebar.click(5);

        assert_eq!(sidebar.remove_project(0, 0), Ok(()));

        assert_eq!(
            sidebar.selection(),
            Selection::Project {
                view: 0,
                project: 0
            }
        );
        assert_eq!(sidebar.scope(), "demo/dos · Juegos");
    }

    #[test]
    fn missing_views_and_projects_change_nothing() {
        let mut sidebar = Sidebar::new(views());
        let before = sidebar.clone();

        assert_eq!(sidebar.rename_view(2, "Otra"), Err(ViewError::Missing));
        assert_eq!(sidebar.delete_view(2), Err(ViewError::Missing));
        assert_eq!(sidebar.delete_view(usize::MAX), Err(ViewError::Missing));
        assert_eq!(
            sidebar.add_project(2, repo("demo/tres")),
            Err(ViewError::Missing)
        );
        assert_eq!(sidebar.remove_project(0, 2), Err(ViewError::Missing));
        assert_eq!(sidebar.remove_project(1, 0), Err(ViewError::Missing));
        assert_eq!(sidebar, before);
    }

    #[test]
    fn errors_are_short_spanish_sentences() {
        assert_eq!(ViewError::Empty.text(), "La vista necesita un nombre.");
        assert_eq!(
            ViewError::Repeated.text(),
            "Ya hay una vista con ese nombre."
        );
        assert_eq!(
            ViewError::ProjectRepeated.text(),
            "El proyecto ya está en la vista."
        );
        assert_eq!(
            ViewError::Missing.text(),
            "La vista o el proyecto ya no está."
        );
    }
}
