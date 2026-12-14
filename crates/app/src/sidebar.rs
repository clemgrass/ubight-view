//! El panel izquierdo: "Todo", "Te necesita" y las vistas como carpetas
//! (requisitos, "La bandeja").
//!
//! La UI dibuja `rows()` tal cual y avisa con el índice de la fila. Qué se
//! elige y qué carpeta se abre se decide aquí (0017).

use domain::{ItemRef, View};

use crate::arrange::Shift;
use crate::views::{self, ViewError};
use crate::{Filter, Snapshot};

/// Qué es una fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    All,
    NeedsYou,
    /// El título "Mis vistas". No se elige.
    Heading,
    View,
    Project,
    /// El campo del nombre: al crear una vista, al final, o al renombrarla,
    /// en su lugar (#34).
    Naming,
    /// La pregunta antes de borrar una vista, en su lugar.
    Confirm,
    /// Un proyecto conocido que se puede agregar a la vista de arriba.
    Choice,
    /// El aviso de que no hay proyectos para agregar.
    Note,
}

/// El control de una fila que pide el foco del teclado después de una
/// acción (#34).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowFocus {
    /// El de la fila que se abrió: el campo, "Cancelar" o el primer
    /// proyecto de la lista.
    Main,
    /// El `+` de "Mis vistas".
    Create,
    /// Los íconos de una vista: renombrar, agregar un proyecto y borrar.
    Rename,
    Add,
    Delete,
    /// Los botones Subir y Bajar del campo al renombrar (#76).
    Up,
    Down,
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
    /// En una vista: si su lista para agregar proyectos está abierta.
    pub adding: bool,
    /// En el campo: el error del último Enter.
    pub error: Option<ViewError>,
    /// En el campo: lo escrito, si ya se escribió algo. Al mover la vista,
    /// el campo se dibuja de nuevo con esto (#76).
    pub typed: Option<String>,
    /// En el campo: si renombra una vista (`true`) o crea una (`false`).
    /// Solo al renombrar la vista tiene lugar y se puede mover (#76).
    pub renaming: bool,
    /// El control de la fila que toma el foco del teclado.
    pub focus: Option<RowFocus>,
    /// Si la fila pide verse entera, además del control con el foco: el
    /// campo con su error, el aviso de la lista vacía, el último proyecto de
    /// la lista o el proyecto recién agregado (#78). Dura lo mismo que el
    /// pedido de foco y lleva su número.
    pub show: bool,
    /// El número del pedido de foco, o 0 sin pedido. Cambia en cada pedido,
    /// aunque sea al mismo control de la misma fila: así la UI ve un cambio
    /// y lo cumple, aunque la fila ya tuviera ese pedido (#76).
    pub focus_serial: usize,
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
    /// Lo que se está editando. Una cosa a la vez (#34).
    editing: Editing,
    /// Qué control pide el foco después de la última acción. Dura hasta
    /// `forget_focus`.
    focus: Option<Focus>,
    /// La fila que pide verse entera con el último pedido, además del
    /// control con el foco (#78). Dura hasta `forget_focus`, como el foco.
    show: Option<Show>,
    /// El número del último pedido de foco. Nunca 0: 0 es "sin pedido".
    focus_serial: usize,
}

/// La fila que pide verse entera (#78). Slint ya desplaza hasta el control
/// con el foco; esto es lo que queda fuera de ese control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    /// El campo, con el error debajo.
    Naming,
    /// El aviso de que no hay proyectos para agregar.
    Note,
    /// El último proyecto de la lista para agregar: así se ve la lista
    /// entera, si cabe.
    LastChoice,
    /// El proyecto recién agregado.
    Project { view: usize, project: usize },
}

/// Lo que se edita en el panel.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Editing {
    Nothing,
    /// El campo de una vista nueva, al final.
    Create {
        error: Option<ViewError>,
    },
    /// El campo en el lugar de la vista `view`, con lo escrito si ya se
    /// escribió algo (#76).
    Rename {
        view: usize,
        error: Option<ViewError>,
        typed: Option<String>,
    },
    /// La pregunta en el lugar de la vista `view`.
    Delete {
        view: usize,
    },
    /// La lista de proyectos para agregar, debajo de la vista `view`.
    /// `known` dice si la app conocía algún proyecto, para el aviso.
    Add {
        view: usize,
        choices: Vec<ItemRef>,
        known: bool,
    },
}

/// El control que pide el foco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// El de lo que se abrió: el campo, "Cancelar" o el primer proyecto.
    Editing,
    Create,
    Rename(usize),
    Add(usize),
    Delete(usize),
    /// Subir y Bajar del campo al renombrar (#76).
    Up,
    Down,
}

/// Lo que es cada fila, con los índices que hacen falta para dibujarla y
/// para atender sus acciones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    All,
    NeedsYou,
    Heading,
    View(usize),
    Project { view: usize, project: usize },
    Naming,
    Confirm(usize),
    Choice(usize),
    Note,
}

const ALL: &str = "Todo";
const NEEDS_YOU: &str = "Te necesita";
const HEADING: &str = "Mis vistas";
const NOTHING_KNOWN: &str = "No hay proyectos conocidos todavía.";
const ALL_KNOWN: &str = "La vista ya tiene todos los proyectos conocidos.";

impl Sidebar {
    /// Arranca con "Todo" elegido y las carpetas cerradas.
    pub fn new(views: Vec<View>) -> Self {
        let open = vec![false; views.len()];
        Self {
            views,
            open,
            selection: Selection::All,
            editing: Editing::Nothing,
            focus: None,
            show: None,
            focus_serial: 0,
        }
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Las filas, en orden. Los proyectos de una vista solo salen si está
    /// abierta. "Te necesita" lleva `needs_you` si es mayor que 0. Lo que se
    /// edita sale en su lugar: el campo, la pregunta de borrar o la lista
    /// para agregar proyectos.
    pub fn rows(&self, needs_you: usize) -> Vec<Row> {
        self.entries()
            .into_iter()
            .map(|entry| {
                let mut row = Row {
                    kind: RowKind::Heading,
                    label: String::new(),
                    count: None,
                    open: false,
                    selected: entry_target(entry) == Some(self.selection),
                    adding: false,
                    error: None,
                    typed: None,
                    renaming: false,
                    focus: self.focus_of(entry),
                    show: self.shows(entry),
                    focus_serial: 0,
                };
                if row.focus.is_some() || row.show {
                    row.focus_serial = self.focus_serial;
                }
                match entry {
                    Entry::All => {
                        row.kind = RowKind::All;
                        row.label = ALL.to_owned();
                    }
                    Entry::NeedsYou => {
                        row.kind = RowKind::NeedsYou;
                        row.label = NEEDS_YOU.to_owned();
                        row.count = (needs_you > 0).then_some(needs_you);
                    }
                    Entry::Heading => row.label = HEADING.to_owned(),
                    Entry::View(v) => {
                        row.kind = RowKind::View;
                        row.label = self.views[v].name.clone();
                        row.count = Some(self.views[v].projects.len());
                        row.open = self.open[v];
                        row.adding = matches!(self.editing, Editing::Add { view, .. } if view == v);
                    }
                    Entry::Project { view, project } => {
                        row.kind = RowKind::Project;
                        row.label = self.views[view].projects[project].id.clone();
                    }
                    Entry::Naming => {
                        row.kind = RowKind::Naming;
                        (row.label, row.error) = match &self.editing {
                            Editing::Rename {
                                view, error, typed, ..
                            } => {
                                row.typed.clone_from(typed);
                                row.renaming = true;
                                (self.views[*view].name.clone(), *error)
                            }
                            Editing::Create { error } => (String::new(), *error),
                            _ => (String::new(), None),
                        };
                    }
                    Entry::Confirm(v) => {
                        row.kind = RowKind::Confirm;
                        row.label = format!("¿Borrar {}?", self.views[v].name);
                    }
                    Entry::Choice(i) => {
                        row.kind = RowKind::Choice;
                        if let Editing::Add { choices, .. } = &self.editing {
                            row.label = choices[i].id.clone();
                        }
                    }
                    Entry::Note => {
                        row.kind = RowKind::Note;
                        let known = matches!(self.editing, Editing::Add { known: true, .. });
                        row.label = if known { ALL_KNOWN } else { NOTHING_KNOWN }.to_owned();
                    }
                }
                row
            })
            .collect()
    }

    /// Clic en una fila. Una vista se elige y se abre o se cierra; lo demás
    /// solo se elige. Devuelve `false` si la fila no existe o no se elige,
    /// como el título o lo que se edita.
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
    /// elegido las sigue. Cierra lo que se estaba editando: sus índices ya
    /// no valen.
    pub fn delete_view(&mut self, view: usize) -> Result<(), ViewError> {
        if view >= self.views.len() {
            return Err(ViewError::Missing);
        }
        self.views.remove(view);
        self.open.remove(view);
        self.editing = Editing::Nothing;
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
    /// Cierra lo que se estaba editando: la lista para agregar ya no vale.
    pub fn remove_project(&mut self, view: usize, project: usize) -> Result<(), ViewError> {
        let projects = &mut self.views.get_mut(view).ok_or(ViewError::Missing)?.projects;
        if project >= projects.len() {
            return Err(ViewError::Missing);
        }
        projects.remove(project);
        self.editing = Editing::Nothing;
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

    // --- La edición desde el panel (#34, parte 2) ---
    //
    // Cada acción llega con el índice de la fila, como `click`. Las que
    // cambian las vistas devuelven `true`: ahí la UI las guarda con
    // `Settings::save_views`. Empezar una edición cierra la que estaba, sin
    // guardar.

    /// El `+` de "Mis vistas": abre el campo de una vista nueva al final.
    pub fn start_create(&mut self) {
        self.editing = Editing::Create { error: None };
        self.ask_focus(Focus::Editing);
    }

    /// El lápiz de una vista: su fila pasa a ser el campo, con su nombre.
    /// `false` si la fila no es una vista.
    pub fn start_rename(&mut self, row: usize) -> bool {
        let Some(view) = self.view_at(row) else {
            return false;
        };
        self.editing = Editing::Rename {
            view,
            error: None,
            typed: None,
        };
        self.ask_focus(Focus::Editing);
        true
    }

    /// La papelera de una vista: su fila pasa a ser la pregunta. `false` si
    /// la fila no es una vista.
    pub fn start_delete(&mut self, row: usize) -> bool {
        let Some(view) = self.view_at(row) else {
            return false;
        };
        self.editing = Editing::Delete { view };
        self.ask_focus(Focus::Editing);
        true
    }

    /// El `+` de una vista: abre debajo la lista de los proyectos conocidos
    /// (`views::known_projects`) que no están en ella, o la cierra si ya
    /// estaba abierta. `false` si la fila no es una vista.
    pub fn toggle_adding(&mut self, row: usize, snapshot: &Snapshot) -> bool {
        let Some(view) = self.view_at(row) else {
            return false;
        };
        if matches!(self.editing, Editing::Add { view: v, .. } if v == view) {
            self.editing = Editing::Nothing;
            self.ask_focus(Focus::Add(view));
            return true;
        }
        let known = views::known_projects(snapshot, &self.views);
        let choices: Vec<ItemRef> = known
            .iter()
            .filter(|p| !self.views[view].projects.contains(p))
            .cloned()
            .collect();
        if choices.is_empty() {
            self.ask_focus(Focus::Add(view));
            self.ask_show(Show::Note);
        } else {
            self.ask_focus(Focus::Editing);
            self.ask_show(Show::LastChoice);
        }
        self.editing = Editing::Add {
            view,
            choices,
            known: !known.is_empty(),
        };
        true
    }

    /// Enter en el campo. Si el nombre vale, crea o renombra, cierra el campo
    /// y devuelve si las vistas cambiaron. Si no, el campo sigue abierto con
    /// el error.
    pub fn enter_name(&mut self, text: &str) -> bool {
        match self.editing {
            Editing::Create { .. } => match self.create_view(text) {
                Ok(_) => {
                    self.editing = Editing::Nothing;
                    self.ask_focus(Focus::Create);
                    true
                }
                Err(error) => {
                    self.editing = Editing::Create { error: Some(error) };
                    self.ask_show(Show::Naming);
                    false
                }
            },
            Editing::Rename { view, .. } => {
                let before = self.views[view].name.clone();
                match self.rename_view(view, text) {
                    Ok(()) => {
                        self.editing = Editing::Nothing;
                        self.ask_focus(Focus::Rename(view));
                        self.views[view].name != before
                    }
                    Err(error) => {
                        // Lo escrito es lo que queda en el campo.
                        self.editing = Editing::Rename {
                            view,
                            error: Some(error),
                            typed: Some(text.to_owned()),
                        };
                        self.ask_show(Show::Naming);
                        false
                    }
                }
            }
            _ => false,
        }
    }

    /// "Borrar" en la pregunta: borra la vista. El foco va al `+` de "Mis
    /// vistas", porque la vista ya no está.
    pub fn confirm_delete(&mut self) -> bool {
        let Editing::Delete { view } = self.editing else {
            return false;
        };
        let deleted = self.delete_view(view).is_ok();
        self.ask_focus(Focus::Create);
        deleted
    }

    /// Un proyecto de la lista: lo agrega al final de la vista, abre su
    /// carpeta para que se vea y cierra la lista.
    pub fn choose(&mut self, row: usize) -> bool {
        let Some(Entry::Choice(i)) = self.entries().get(row).copied() else {
            return false;
        };
        let Editing::Add { view, choices, .. } = &self.editing else {
            return false;
        };
        let (view, project) = (*view, choices[i].clone());
        let added = self.add_project(view, project).is_ok();
        self.open[view] = true;
        self.editing = Editing::Nothing;
        self.ask_focus(Focus::Add(view));
        if added {
            self.ask_show(Show::Project {
                view,
                project: self.views[view].projects.len() - 1,
            });
        }
        added
    }

    /// La `×` de un proyecto: lo quita de su vista, sin preguntar. El foco va
    /// al `+` de la vista.
    pub fn remove(&mut self, row: usize) -> bool {
        let Some(Entry::Project { view, project }) = self.entries().get(row).copied() else {
            return false;
        };
        let removed = self.remove_project(view, project).is_ok();
        self.ask_focus(Focus::Add(view));
        removed
    }

    /// Esc, o "Cancelar": cierra lo que se editaba sin cambios. El foco
    /// vuelve al botón que lo abrió.
    pub fn cancel(&mut self) {
        let focus = match self.editing {
            Editing::Nothing => return,
            Editing::Create { .. } => Focus::Create,
            Editing::Rename { view, .. } => Focus::Rename(view),
            Editing::Delete { view } => Focus::Delete(view),
            Editing::Add { view, .. } => Focus::Add(view),
        };
        self.editing = Editing::Nothing;
        self.ask_focus(focus);
    }

    /// Cierra lo que se editaba sin cambios y sin pedir foco. Lo usa la UI
    /// al plegar el panel: plegado, cada vista vuelve a ser su carpeta.
    pub fn stop_editing(&mut self) {
        if self.editing != Editing::Nothing {
            self.editing = Editing::Nothing;
            self.focus = None;
            self.show = None;
        }
    }

    /// Alt+↑ o Alt+↓ con el foco en la fila `row`, o Subir y Bajar del campo
    /// (#76): mueve esa vista un lugar. `row` es una vista o el campo de
    /// renombrar. `holder` es el control de la fila que tenía el foco: lo
    /// vuelve a pedir en el lugar nuevo. Devuelve `true` si las vistas
    /// cambiaron.
    pub fn shift_view(&mut self, row: usize, shift: Shift, holder: Option<RowFocus>) -> bool {
        let view = match (self.entries().get(row), &self.editing) {
            (Some(Entry::View(v)), _) => *v,
            (Some(Entry::Naming), Editing::Rename { view, .. }) => *view,
            _ => return false,
        };
        let other = match shift {
            Shift::Up => view.checked_sub(1),
            Shift::Down => Some(view + 1).filter(|&v| v < self.views.len()),
        };
        let Some(other) = other else {
            return false;
        };
        self.swap(view, other);
        let focus = holder.and_then(|holder| match holder {
            RowFocus::Main => Some(Focus::Editing),
            RowFocus::Rename => Some(Focus::Rename(other)),
            RowFocus::Add => Some(Focus::Add(other)),
            RowFocus::Delete => Some(Focus::Delete(other)),
            RowFocus::Up => Some(Focus::Up),
            RowFocus::Down => Some(Focus::Down),
            RowFocus::Create => None,
        });
        match focus {
            Some(focus) => self.ask_focus(focus),
            None => {
                self.focus = None;
                self.show = None;
            }
        }
        true
    }

    /// Subir o Bajar del campo, apretado con el teclado o con un clic. Como
    /// `shift_view`, pero si ningún control de la fila tenía el foco (un clic
    /// con el foco en otra parte), lo pide el botón apretado en el lugar
    /// nuevo, como si se hubiera apretado con el teclado (#76).
    pub fn press_shift(&mut self, row: usize, shift: Shift, holder: Option<RowFocus>) -> bool {
        let pressed = match shift {
            Shift::Up => RowFocus::Up,
            Shift::Down => RowFocus::Down,
        };
        self.shift_view(row, shift, holder.or(Some(pressed)))
    }

    /// Pide el foco para `focus`, con un número nuevo (#76). Si la UI ya
    /// tenía ese mismo pedido en esa fila, el número distinto lo vuelve a
    /// cumplir.
    fn ask_focus(&mut self, focus: Focus) {
        self.focus = Some(focus);
        self.show = None;
        self.focus_serial = self.focus_serial.wrapping_add(1).max(1);
    }

    /// Pide que una fila se vea entera, con un número nuevo (#78). No toca
    /// el pedido de foco.
    fn ask_show(&mut self, show: Show) {
        self.show = Some(show);
        self.focus_serial = self.focus_serial.wrapping_add(1).max(1);
    }

    /// Lo escrito en el campo, en cada tecla. Si la vista se mueve, el campo
    /// se dibuja de nuevo en otra fila y lo necesita (#76).
    pub fn type_name(&mut self, text: &str) {
        if let Editing::Rename { typed, .. } = &mut self.editing {
            *typed = Some(text.to_owned());
        }
    }

    /// Intercambia las vistas `a` y `b` con sus carpetas. Lo elegido y lo
    /// que se edita siguen a su vista.
    fn swap(&mut self, a: usize, b: usize) {
        self.views.swap(a, b);
        self.open.swap(a, b);
        let follow = |v: usize| match v {
            v if v == a => b,
            v if v == b => a,
            v => v,
        };
        self.selection = match self.selection {
            Selection::View(v) => Selection::View(follow(v)),
            Selection::Project { view, project } => Selection::Project {
                view: follow(view),
                project,
            },
            other => other,
        };
        match &mut self.editing {
            Editing::Rename { view, .. } | Editing::Delete { view } | Editing::Add { view, .. } => {
                *view = follow(*view);
            }
            Editing::Nothing | Editing::Create { .. } => {}
        }
    }

    /// Olvida el pedido de foco. La UI lo llama después de dibujar: así
    /// plegar y desplegar el panel no lo repite.
    pub fn forget_focus(&mut self) {
        self.focus = None;
        self.show = None;
    }

    /// La vista de la fila `row`, si es una.
    fn view_at(&self, row: usize) -> Option<usize> {
        match self.entries().get(row) {
            Some(Entry::View(v)) => Some(*v),
            _ => None,
        }
    }

    /// Qué control de la fila pide el foco.
    fn focus_of(&self, entry: Entry) -> Option<RowFocus> {
        match (self.focus?, entry) {
            (Focus::Editing, Entry::Naming | Entry::Confirm(_) | Entry::Choice(0)) => {
                Some(RowFocus::Main)
            }
            (Focus::Create, Entry::Heading) => Some(RowFocus::Create),
            (Focus::Up, Entry::Naming) => Some(RowFocus::Up),
            (Focus::Down, Entry::Naming) => Some(RowFocus::Down),
            (Focus::Rename(v), Entry::View(w)) if v == w => Some(RowFocus::Rename),
            (Focus::Add(v), Entry::View(w)) if v == w => Some(RowFocus::Add),
            (Focus::Delete(v), Entry::View(w)) if v == w => Some(RowFocus::Delete),
            _ => None,
        }
    }

    /// Si la fila pide verse entera (#78).
    fn shows(&self, entry: Entry) -> bool {
        match (self.show, entry) {
            (Some(Show::Naming), Entry::Naming) | (Some(Show::Note), Entry::Note) => true,
            (Some(Show::LastChoice), Entry::Choice(i)) => {
                matches!(&self.editing, Editing::Add { choices, .. } if i + 1 == choices.len())
            }
            (
                Some(Show::Project { view, project }),
                Entry::Project {
                    view: v,
                    project: p,
                },
            ) => view == v && project == p,
            _ => false,
        }
    }

    /// Lo que se elige con la fila, o `None` si no se elige o no existe.
    fn target(&self, row: usize) -> Option<Selection> {
        self.entries().get(row).copied().and_then(entry_target)
    }

    /// Las filas en orden. Una vista que se renombra o se borra deja su
    /// lugar al campo o a la pregunta; la lista para agregar va justo debajo
    /// de su vista; el campo de una vista nueva, al final.
    fn entries(&self) -> Vec<Entry> {
        let mut out = vec![Entry::All, Entry::NeedsYou, Entry::Heading];
        for (v, view) in self.views.iter().enumerate() {
            out.push(match self.editing {
                Editing::Rename { view, .. } if view == v => Entry::Naming,
                Editing::Delete { view } if view == v => Entry::Confirm(v),
                _ => Entry::View(v),
            });
            if let Editing::Add { view, choices, .. } = &self.editing
                && *view == v
            {
                if choices.is_empty() {
                    out.push(Entry::Note);
                } else {
                    out.extend((0..choices.len()).map(Entry::Choice));
                }
            }
            if self.open[v] {
                out.extend(
                    (0..view.projects.len()).map(|project| Entry::Project { view: v, project }),
                );
            }
        }
        if matches!(self.editing, Editing::Create { .. }) {
            out.push(Entry::Naming);
        }
        out
    }
}

/// Lo que se elige con una fila. El título y lo que se edita no se eligen.
fn entry_target(entry: Entry) -> Option<Selection> {
    match entry {
        Entry::All => Some(Selection::All),
        Entry::NeedsYou => Some(Selection::NeedsYou),
        Entry::View(v) => Some(Selection::View(v)),
        Entry::Project { view, project } => Some(Selection::Project { view, project }),
        Entry::Heading | Entry::Naming | Entry::Confirm(_) | Entry::Choice(_) | Entry::Note => None,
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

    // --- La edición desde el panel (#34, parte 2) ---

    /// Las filas con lo que se edita: `[texto]` el campo, `+ id` un proyecto
    /// para agregar, `(texto)` el aviso de la lista vacía, `[+]` la vista con
    /// su lista abierta, `!` el error y `@` el control que pide el foco.
    fn panel(sidebar: &Sidebar) -> Vec<String> {
        sidebar
            .rows(0)
            .iter()
            .map(|row| {
                let text = match row.kind {
                    RowKind::Naming => format!("[{}]", row.typed.as_ref().unwrap_or(&row.label)),
                    RowKind::Confirm => format!("{} Borrar/Cancelar", row.label),
                    RowKind::Choice => format!("  + {}", row.label),
                    RowKind::Note => format!("  ({})", row.label),
                    RowKind::View if row.open => format!("v {}", row.label),
                    RowKind::View => format!("> {}", row.label),
                    RowKind::Project => format!("  {}", row.label),
                    _ => row.label.clone(),
                };
                let adding = if row.adding { " [+]" } else { "" };
                let error = row
                    .error
                    .map(|e| format!(" !{}", e.text()))
                    .unwrap_or_default();
                let focus = row.focus.map(|f| format!(" @{f:?}")).unwrap_or_default();
                format!("{text}{adding}{error}{focus}")
            })
            .collect()
    }

    const FIXED: [&str; 3] = ["Todo", "Te necesita", "Mis vistas"];

    fn with_fixed(rest: &[&str]) -> Vec<String> {
        FIXED.iter().chain(rest).map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_plus_opens_an_empty_field_at_the_end_with_the_focus() {
        let mut sidebar = Sidebar::new(views());

        sidebar.start_create();

        assert_eq!(
            panel(&sidebar),
            with_fixed(&["> Juegos", "> Vacía", "[] @Main"])
        );
        assert_eq!(sidebar.rows(0)[5].kind, RowKind::Naming);
    }

    #[test]
    fn entering_a_name_creates_the_view_and_the_focus_goes_back_to_the_plus() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();

        assert!(sidebar.enter_name(" Consolas "));

        assert_eq!(names(&sidebar), ["Juegos", "Vacía", "Consolas"]);
        assert_eq!(
            panel(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas @Create",
                "> Juegos",
                "> Vacía",
                "> Consolas"
            ]
        );
    }

    #[test]
    fn an_empty_or_repeated_name_keeps_the_field_open_with_its_error() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();
        sidebar.forget_focus();

        assert!(!sidebar.enter_name("   "));
        assert_eq!(
            panel(&sidebar).last().map(String::as_str),
            Some("[] !La vista necesita un nombre.")
        );
        assert!(!sidebar.enter_name("juegos"));
        assert_eq!(
            panel(&sidebar).last().map(String::as_str),
            Some("[] !Ya hay una vista con ese nombre.")
        );
        assert_eq!(names(&sidebar), ["Juegos", "Vacía"]);

        assert!(sidebar.enter_name("Otra"));
        assert_eq!(names(&sidebar), ["Juegos", "Vacía", "Otra"]);
    }

    #[test]
    fn escape_cancels_creating_without_changes() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();
        sidebar.enter_name("");

        sidebar.cancel();

        assert_eq!(names(&sidebar), ["Juegos", "Vacía"]);
        assert_eq!(
            panel(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas @Create",
                "> Juegos",
                "> Vacía"
            ]
        );
    }

    #[test]
    fn renaming_turns_the_row_into_the_field_with_its_name() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.start_rename(3));
        assert_eq!(panel(&sidebar), with_fixed(&["[Juegos] @Main", "> Vacía"]));

        assert!(sidebar.enter_name("Consolas"));
        assert_eq!(names(&sidebar), ["Consolas", "Vacía"]);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["> Consolas @Rename", "> Vacía"])
        );
    }

    #[test]
    fn renaming_keeps_the_projects_of_an_open_folder_in_sight() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);

        assert!(sidebar.start_rename(3));

        assert_eq!(
            panel(&sidebar),
            with_fixed(&["[Juegos] @Main", "  demo/uno", "  demo/dos", "> Vacía"])
        );
    }

    #[test]
    fn a_rename_with_an_error_stays_open_and_escape_leaves_the_name() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_rename(3);
        sidebar.forget_focus();

        assert!(!sidebar.enter_name("vacía"));
        assert_eq!(
            panel(&sidebar)[3],
            "[vacía] !Ya hay una vista con ese nombre."
        );
        assert_eq!(sidebar.rows(0)[3].label, "Juegos");

        sidebar.cancel();
        assert_eq!(names(&sidebar), ["Juegos", "Vacía"]);
        assert_eq!(panel(&sidebar)[3], "> Juegos @Rename");
    }

    #[test]
    fn renaming_to_the_same_name_closes_the_field_with_nothing_to_save() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_rename(3);

        assert!(!sidebar.enter_name(" Juegos "));

        assert_eq!(panel(&sidebar)[3], "> Juegos @Rename");
    }

    #[test]
    fn deleting_asks_in_the_same_row_and_cancel_leaves_everything() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.start_delete(4));
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["> Juegos", "¿Borrar Vacía? Borrar/Cancelar @Main"])
        );
        assert_eq!(sidebar.rows(0)[4].kind, RowKind::Confirm);

        sidebar.cancel();
        assert_eq!(names(&sidebar), ["Juegos", "Vacía"]);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["> Juegos", "> Vacía @Delete"])
        );
    }

    #[test]
    fn confirming_deletes_and_the_focus_goes_to_the_plus() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_delete(3);

        assert!(sidebar.confirm_delete());

        assert_eq!(names(&sidebar), ["Vacía"]);
        assert_eq!(
            panel(&sidebar),
            vec!["Todo", "Te necesita", "Mis vistas @Create", "> Vacía"]
        );
        // Ya no hay nada que confirmar.
        assert!(!sidebar.confirm_delete());
        assert_eq!(names(&sidebar), ["Vacía"]);
    }

    #[test]
    fn the_plus_of_a_view_lists_the_known_projects_that_are_not_in_it() {
        let mut sidebar = Sidebar::new(views());

        assert!(sidebar.toggle_adding(3, &crate::demo::snapshot()));

        assert_eq!(
            panel(&sidebar),
            with_fixed(&[
                "> Juegos [+]",
                "  + DEMO @Main",
                "  + demo/bandeja",
                "  + demo/motor",
                "> Vacía"
            ])
        );
        assert_eq!(sidebar.rows(0)[5].kind, RowKind::Choice);
    }

    #[test]
    fn choosing_a_project_adds_it_opens_the_folder_and_closes_the_list() {
        let mut sidebar = Sidebar::new(views());
        sidebar.toggle_adding(3, &crate::demo::snapshot());

        assert!(sidebar.choose(5));

        assert_eq!(ids(&sidebar, 0), ["demo/uno", "demo/dos", "demo/bandeja"]);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&[
                "v Juegos @Add",
                "  demo/uno",
                "  demo/dos",
                "  demo/bandeja",
                "> Vacía"
            ])
        );
    }

    #[test]
    fn the_plus_again_or_escape_close_the_list_without_changes() {
        let mut sidebar = Sidebar::new(views());
        let snapshot = crate::demo::snapshot();

        sidebar.toggle_adding(3, &snapshot);
        assert!(sidebar.toggle_adding(3, &snapshot));
        assert_eq!(panel(&sidebar), with_fixed(&["> Juegos @Add", "> Vacía"]));

        sidebar.toggle_adding(4, &snapshot);
        sidebar.cancel();
        assert_eq!(panel(&sidebar), with_fixed(&["> Juegos", "> Vacía @Add"]));
        assert_eq!(sidebar.views(), views());
    }

    #[test]
    fn the_list_says_when_there_is_nothing_to_add() {
        let empty = Snapshot::default();

        let mut alone = Sidebar::new(vec![View {
            name: "Vacía".to_owned(),
            projects: Vec::new(),
        }]);
        alone.toggle_adding(3, &empty);
        assert_eq!(
            panel(&alone),
            with_fixed(&[
                "> Vacía [+] @Add",
                "  (No hay proyectos conocidos todavía.)"
            ])
        );
        assert_eq!(alone.rows(0)[4].kind, RowKind::Note);
        assert!(!alone.choose(4));

        // Juegos ya tiene los dos proyectos que se conocen.
        let mut full = Sidebar::new(views());
        full.toggle_adding(3, &empty);
        assert_eq!(
            panel(&full)[4],
            "  (La vista ya tiene todos los proyectos conocidos.)"
        );
    }

    #[test]
    fn the_x_of_a_project_removes_it() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        sidebar.forget_focus();

        assert!(sidebar.remove(5));

        assert_eq!(ids(&sidebar, 0), ["demo/uno"]);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["v Juegos @Add", "  demo/uno", "> Vacía"])
        );
    }

    #[test]
    fn actions_on_rows_that_do_not_take_them_do_nothing() {
        let mut sidebar = Sidebar::new(views());
        sidebar.click(3);
        let before = sidebar.clone();
        let snapshot = crate::demo::snapshot();

        // Todo, Te necesita, el título, un proyecto y una fila que no existe.
        for row in [0, 1, 2, 4, 99] {
            assert!(!sidebar.start_rename(row), "fila {row}");
            assert!(!sidebar.start_delete(row), "fila {row}");
            assert!(!sidebar.toggle_adding(row, &snapshot), "fila {row}");
            assert!(!sidebar.choose(row), "fila {row}");
        }
        // Una vista no es un proyecto.
        for row in [0, 2, 3, 99] {
            assert!(!sidebar.remove(row), "fila {row}");
        }
        // Sin campo ni confirmación abiertos.
        assert!(!sidebar.enter_name("Otra"));
        assert!(!sidebar.confirm_delete());
        sidebar.cancel();
        assert_eq!(sidebar, before);
    }

    #[test]
    fn only_one_edit_at_a_time() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();

        sidebar.start_rename(3);
        assert_eq!(panel(&sidebar), with_fixed(&["[Juegos] @Main", "> Vacía"]));

        sidebar.start_delete(4);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["> Juegos", "¿Borrar Vacía? Borrar/Cancelar @Main"])
        );

        sidebar.toggle_adding(3, &Snapshot::default());
        assert_eq!(
            panel(&sidebar)[4],
            "  (La vista ya tiene todos los proyectos conocidos.)"
        );
        assert_eq!(panel(&sidebar)[5], "> Vacía");
        assert!(!sidebar.confirm_delete());
        assert_eq!(names(&sidebar), ["Juegos", "Vacía"]);
    }

    #[test]
    fn choosing_rows_keeps_the_edit_open() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();
        sidebar.forget_focus();

        assert!(sidebar.click(3));
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["v Juegos", "  demo/uno", "  demo/dos", "> Vacía", "[]"])
        );
        // El campo no se elige.
        assert!(!sidebar.click(7));
        assert!(!sidebar.select(7));
        assert!(sidebar.enter_name("Otra"));
    }

    #[test]
    fn stopping_closes_any_edit_without_changes_and_shows_every_view() {
        let snapshot = crate::demo::snapshot();
        type Open = fn(&mut Sidebar, &Snapshot);
        let opens: [(&str, Open); 4] = [
            ("crear", |s, _| s.start_create()),
            ("renombrar", |s, _| {
                s.start_rename(3);
            }),
            ("borrar", |s, _| {
                s.start_delete(3);
            }),
            ("agregar", |s, snapshot| {
                s.toggle_adding(3, snapshot);
            }),
        ];
        for (what, open) in opens {
            let mut sidebar = Sidebar::new(views());
            sidebar.click(4);
            open(&mut sidebar, &snapshot);
            sidebar.enter_name("");

            sidebar.stop_editing();

            // Sin pedido de foco: el panel plegado no tiene esos botones.
            assert_eq!(
                panel(&sidebar),
                with_fixed(&["> Juegos", "v Vacía"]),
                "{what}"
            );
            assert_eq!(sidebar.views(), views(), "{what}");
            assert!(!sidebar.enter_name("Otra"), "{what}");
            assert!(!sidebar.confirm_delete(), "{what}");
        }
    }

    #[test]
    fn stopping_without_an_edit_changes_nothing() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_delete(3);
        sidebar.cancel();
        let before = sidebar.clone();

        sidebar.stop_editing();

        assert_eq!(sidebar, before);
    }

    #[test]
    fn the_focus_request_lasts_until_it_is_forgotten() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_delete(3);
        sidebar.cancel();
        assert_eq!(panel(&sidebar)[3], "> Juegos @Delete");

        sidebar.forget_focus();

        assert!(sidebar.rows(0).iter().all(|row| row.focus.is_none()));
    }

    // --- Desplazar el panel (#78) ---

    /// Las filas que piden verse, con su texto como en `panel`. Cada una
    /// lleva un número de pedido.
    fn shown(sidebar: &Sidebar) -> Vec<String> {
        let rows = sidebar.rows(0);
        let panel = panel(sidebar);
        rows.iter()
            .zip(panel)
            .filter(|(row, _)| row.show)
            .map(|(row, text)| {
                assert_ne!(row.focus_serial, 0, "{text} pide verse sin número");
                text
            })
            .collect()
    }

    #[test]
    fn an_error_in_the_field_asks_to_show_the_field() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();
        sidebar.forget_focus();

        assert!(!sidebar.enter_name(""));
        assert_eq!(shown(&sidebar), ["[] !La vista necesita un nombre."]);

        sidebar.forget_focus();
        sidebar.start_rename(3);
        sidebar.forget_focus();
        assert!(!sidebar.enter_name("Vacía"));
        assert_eq!(
            shown(&sidebar),
            ["[Vacía] !Ya hay una vista con ese nombre."]
        );
    }

    #[test]
    fn opening_the_list_asks_to_show_its_last_project_or_the_note() {
        let mut sidebar = Sidebar::new(views());
        sidebar.toggle_adding(3, &crate::demo::snapshot());
        assert_eq!(shown(&sidebar), ["  + demo/motor"]);

        let mut alone = Sidebar::new(vec![View {
            name: "Vacía".to_owned(),
            projects: Vec::new(),
        }]);
        alone.toggle_adding(3, &Snapshot::default());
        assert_eq!(shown(&alone), ["  (No hay proyectos conocidos todavía.)"]);
    }

    #[test]
    fn choosing_a_project_asks_to_show_it() {
        let mut sidebar = Sidebar::new(views());
        sidebar.toggle_adding(3, &crate::demo::snapshot());
        sidebar.forget_focus();

        sidebar.choose(5);

        assert_eq!(shown(&sidebar), ["  demo/bandeja"]);
    }

    #[test]
    fn a_list_of_one_project_asks_to_show_and_focus_it() {
        let mut sidebar = Sidebar::new(vec![View {
            name: "Juegos".to_owned(),
            projects: vec![repo("demo/bandeja"), repo("demo/motor")],
        }]);

        sidebar.toggle_adding(3, &crate::demo::snapshot());

        assert_eq!(shown(&sidebar), ["  + DEMO @Main"]);
    }

    #[test]
    fn the_request_to_show_is_forgotten_with_the_focus() {
        let mut sidebar = Sidebar::new(views());
        sidebar.start_create();
        sidebar.enter_name("");

        sidebar.forget_focus();

        // Así, cuando Slint recrea las filas sin un pedido nuevo (un clic
        // que abre una carpeta), el panel no vuelve al error.
        sidebar.click(3);
        assert!(shown(&sidebar).is_empty());
    }

    #[test]
    fn other_actions_do_not_ask_to_show_anything() {
        let mut sidebar = Sidebar::new(views());
        let snapshot = crate::demo::snapshot();

        sidebar.start_create();
        assert!(shown(&sidebar).is_empty());
        sidebar.enter_name("Consolas");
        assert!(shown(&sidebar).is_empty());
        sidebar.toggle_adding(3, &snapshot);
        sidebar.toggle_adding(3, &snapshot);
        assert!(shown(&sidebar).is_empty(), "cerrar la lista");
        sidebar.toggle_adding(3, &snapshot);
        sidebar.cancel();
        assert!(shown(&sidebar).is_empty(), "Esc en la lista");
    }

    // --- Reordenar las vistas (#76) ---

    /// Juegos, Vacía y Consolas, con un proyecto en Consolas.
    fn three() -> Sidebar {
        let mut sidebar = Sidebar::new(views());
        sidebar.create_view("Consolas").unwrap();
        sidebar.add_project(2, repo("demo/tres")).unwrap();
        sidebar
    }

    #[test]
    fn shifting_a_view_moves_it_down_and_up_one_place() {
        let mut sidebar = three();

        assert!(sidebar.shift_view(3, Shift::Down, None));
        assert_eq!(names(&sidebar), ["Vacía", "Juegos", "Consolas"]);
        assert!(sidebar.shift_view(4, Shift::Down, None));
        assert_eq!(names(&sidebar), ["Vacía", "Consolas", "Juegos"]);

        assert!(sidebar.shift_view(5, Shift::Up, None));
        assert_eq!(names(&sidebar), ["Vacía", "Juegos", "Consolas"]);
        // Los proyectos viajan con su vista.
        assert_eq!(ids(&sidebar, 1), ["demo/uno", "demo/dos"]);
        assert_eq!(ids(&sidebar, 2), ["demo/tres"]);
    }

    #[test]
    fn shifting_past_the_edges_changes_nothing() {
        let mut sidebar = three();
        sidebar.click(3);
        let before = sidebar.clone();

        // Juegos (abierta, fila 3) es la primera; Consolas (fila 7), la última.
        assert!(!sidebar.shift_view(3, Shift::Up, Some(RowFocus::Rename)));
        assert!(!sidebar.shift_view(7, Shift::Down, Some(RowFocus::Rename)));

        assert_eq!(sidebar, before);
    }

    #[test]
    fn the_chosen_view_stays_chosen_after_moving() {
        let mut sidebar = three();
        sidebar.select(4);

        assert!(sidebar.shift_view(4, Shift::Up, None));

        assert_eq!(sidebar.selection(), Selection::View(0));
        assert_eq!(sidebar.scope(), "Vacía · sin proyectos");
        assert_eq!(sidebar.filter(), Filter::Projects(Vec::new()));
        assert_eq!(
            sketch(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas",
                "*> Vacía (0)",
                "> Juegos (2)",
                "> Consolas (1)"
            ]
        );
    }

    #[test]
    fn moving_another_view_past_the_chosen_one_keeps_it_chosen() {
        let mut sidebar = three();
        sidebar.select(4);

        // Consolas sube y pasa a Vacía, la elegida.
        assert!(sidebar.shift_view(5, Shift::Up, None));

        assert_eq!(names(&sidebar), ["Juegos", "Consolas", "Vacía"]);
        assert_eq!(sidebar.selection(), Selection::View(2));
        assert_eq!(sidebar.scope(), "Vacía · sin proyectos");
    }

    #[test]
    fn the_chosen_project_stays_chosen_after_moving_its_view() {
        let mut sidebar = three();
        sidebar.click(3);
        sidebar.click(5);

        assert!(sidebar.shift_view(3, Shift::Down, None));

        assert_eq!(
            sidebar.selection(),
            Selection::Project {
                view: 1,
                project: 1
            }
        );
        assert_eq!(sidebar.scope(), "demo/dos · Juegos");
        assert_eq!(sidebar.filter(), Filter::Projects(vec![repo("demo/dos")]));
    }

    #[test]
    fn open_folders_stay_open_in_their_view() {
        let mut sidebar = three();
        // Abre Juegos y Consolas: Juegos (3), sus proyectos (4 y 5), Vacía
        // (6), Consolas (7) y demo/tres (8).
        sidebar.click(3);
        sidebar.click(7);

        assert!(sidebar.shift_view(3, Shift::Down, None));
        assert_eq!(
            sketch(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas",
                "> Vacía (0)",
                "v Juegos (2)",
                "  demo/uno",
                "  demo/dos",
                "*v Consolas (1)",
                "  demo/tres"
            ]
        );

        // Consolas sube y pasa a Juegos, abierta.
        assert!(sidebar.shift_view(7, Shift::Up, None));
        assert_eq!(
            sketch(&sidebar),
            vec![
                "Todo",
                "Te necesita",
                "Mis vistas",
                "> Vacía (0)",
                "*v Consolas (1)",
                "  demo/tres",
                "v Juegos (2)",
                "  demo/uno",
                "  demo/dos"
            ]
        );
    }

    #[test]
    fn the_focus_goes_back_to_the_same_control_in_the_new_place() {
        for holder in [RowFocus::Rename, RowFocus::Add, RowFocus::Delete] {
            let mut sidebar = three();

            assert!(sidebar.shift_view(3, Shift::Down, Some(holder)));

            assert_eq!(panel(&sidebar)[3], "> Vacía", "{holder:?}");
            assert_eq!(panel(&sidebar)[4], format!("> Juegos @{holder:?}"));
        }
    }

    #[test]
    fn without_a_holder_nobody_asks_for_the_focus() {
        let mut sidebar = three();
        sidebar.start_delete(3);
        sidebar.cancel();

        assert!(sidebar.shift_view(3, Shift::Down, None));

        assert!(sidebar.rows(0).iter().all(|row| row.focus.is_none()));
    }

    #[test]
    fn rows_that_are_not_views_do_not_shift() {
        let snapshot = crate::demo::snapshot();
        let mut sidebar = three();
        sidebar.click(3);
        let before = sidebar.clone();

        // Todo, Te necesita, el título, un proyecto y una fila que no existe.
        for row in [0, 1, 2, 4, 99] {
            for shift in [Shift::Up, Shift::Down] {
                assert!(!sidebar.shift_view(row, shift, None), "fila {row}");
            }
        }
        assert_eq!(sidebar, before);

        // La pregunta de borrar, la lista para agregar y el campo de crear.
        // Vacía es la fila 6 y Consolas, la 7.
        assert!(sidebar.start_delete(6));
        assert!(!sidebar.shift_view(6, Shift::Up, Some(RowFocus::Main)));
        assert!(sidebar.toggle_adding(7, &snapshot));
        assert!(!sidebar.shift_view(8, Shift::Up, Some(RowFocus::Main)));
        sidebar.start_create();
        assert_eq!(sidebar.rows(0)[8].kind, RowKind::Naming);
        assert!(!sidebar.shift_view(8, Shift::Up, Some(RowFocus::Main)));
        assert_eq!(names(&sidebar), ["Juegos", "Vacía", "Consolas"]);
    }

    #[test]
    fn shifting_from_the_field_keeps_what_was_typed_and_not_the_name() {
        let mut sidebar = three();
        sidebar.start_rename(3);
        sidebar.type_name("Cons");

        assert!(sidebar.shift_view(3, Shift::Down, Some(RowFocus::Main)));

        // Lo que se guarda tiene el nombre de antes, en el lugar nuevo.
        assert_eq!(names(&sidebar), ["Vacía", "Juegos", "Consolas"]);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["> Vacía", "[Cons] @Main", "> Consolas"])
        );
        assert_eq!(sidebar.rows(0)[4].label, "Juegos");

        // Subir del campo: el foco vuelve a Subir.
        assert!(sidebar.shift_view(4, Shift::Up, Some(RowFocus::Up)));
        assert_eq!(panel(&sidebar)[3], "[Cons] @Up");
        assert!(sidebar.shift_view(3, Shift::Down, Some(RowFocus::Down)));
        assert_eq!(panel(&sidebar)[4], "[Cons] @Down");

        // Enter guarda el nombre en el lugar nuevo.
        assert!(sidebar.enter_name("Consola vieja"));
        assert_eq!(names(&sidebar), ["Vacía", "Consola vieja", "Consolas"]);
        assert_eq!(panel(&sidebar)[4], "> Consola vieja @Rename");
    }

    #[test]
    fn shifting_from_the_field_keeps_its_error() {
        let mut sidebar = three();
        sidebar.start_rename(3);
        sidebar.type_name("vacía");
        sidebar.enter_name("vacía");

        assert!(sidebar.shift_view(3, Shift::Down, Some(RowFocus::Main)));

        assert_eq!(
            panel(&sidebar)[4],
            "[vacía] !Ya hay una vista con ese nombre. @Main"
        );
    }

    #[test]
    fn shifting_the_neighbour_of_the_field_keeps_what_was_typed() {
        let mut sidebar = three();
        sidebar.start_rename(4);
        sidebar.type_name("Va");
        sidebar.forget_focus();

        // Alt+↓ en el lápiz de Juegos: pasa a Vacía, la del campo.
        assert!(sidebar.shift_view(3, Shift::Down, Some(RowFocus::Rename)));

        assert_eq!(names(&sidebar), ["Vacía", "Juegos", "Consolas"]);
        assert_eq!(
            panel(&sidebar),
            with_fixed(&["[Va]", "> Juegos @Rename", "> Consolas"])
        );
        assert!(sidebar.enter_name("Vacía nueva"));
        assert_eq!(names(&sidebar), ["Vacía nueva", "Juegos", "Consolas"]);
    }

    #[test]
    fn the_add_list_and_the_question_move_with_their_view() {
        let snapshot = crate::demo::snapshot();
        let mut sidebar = three();
        sidebar.toggle_adding(4, &snapshot);
        sidebar.forget_focus();

        // Alt+↑ en el + de Vacía, con su lista abierta.
        assert!(sidebar.shift_view(4, Shift::Up, Some(RowFocus::Add)));
        assert_eq!(panel(&sidebar)[3], "> Vacía [+] @Add");
        assert_eq!(panel(&sidebar)[4], "  + DEMO");
        assert!(sidebar.choose(4));
        assert_eq!(ids(&sidebar, 0), ["DEMO"]);

        // Vacía quedó abierta con DEMO (4): Juegos es la fila 5 y Consolas,
        // la 6. Consolas pasa a ser la pregunta y Juegos baja y pasa a ella.
        sidebar.start_delete(6);
        assert!(sidebar.shift_view(5, Shift::Down, None));
        assert_eq!(names(&sidebar), ["Vacía", "Consolas", "Juegos"]);
        assert!(sidebar.confirm_delete());
        assert_eq!(names(&sidebar), ["Vacía", "Juegos"]);
    }

    #[test]
    fn what_was_typed_goes_away_when_the_field_closes() {
        let mut sidebar = three();
        sidebar.start_rename(3);
        sidebar.type_name("Cons");
        sidebar.cancel();

        sidebar.start_rename(3);

        assert_eq!(sidebar.rows(0)[3].typed, None);
        assert_eq!(panel(&sidebar)[3], "[Juegos] @Main");
    }

    /// El pedido de foco de la fila `row`: el control y su número.
    fn request(sidebar: &Sidebar, row: usize) -> (Option<RowFocus>, usize) {
        let row = &sidebar.rows(0)[row];
        (row.focus, row.focus_serial)
    }

    #[test]
    fn the_same_focus_request_twice_has_a_new_serial() {
        let mut sidebar = three();

        // Juegos baja a la fila 4 con el foco en su lápiz.
        assert!(sidebar.shift_view(3, Shift::Down, Some(RowFocus::Rename)));
        let (focus, first) = request(&sidebar, 4);
        assert_eq!(focus, Some(RowFocus::Rename));
        assert_ne!(first, 0);
        sidebar.forget_focus();

        // Vacía, ahora en la fila 3, baja también a la 4: el mismo pedido, en
        // la misma fila, con otro número.
        assert!(sidebar.shift_view(3, Shift::Down, Some(RowFocus::Rename)));
        let (focus, second) = request(&sidebar, 4);
        assert_eq!(focus, Some(RowFocus::Rename));
        assert_ne!(second, first);
        assert_ne!(second, 0);
    }

    #[test]
    fn every_kind_of_request_gets_a_new_serial() {
        let mut sidebar = three();
        let mut seen = vec![0];
        let mut check = |sidebar: &Sidebar, row: usize, what: &str| {
            let (focus, serial) = request(sidebar, row);
            assert!(focus.is_some(), "{what}");
            assert!(!seen.contains(&serial), "{what}: {serial} repetido");
            seen.push(serial);
        };

        sidebar.start_delete(3);
        sidebar.cancel();
        check(&sidebar, 3, "cancelar borrar");
        sidebar.start_delete(3);
        sidebar.cancel();
        check(&sidebar, 3, "cancelar borrar de nuevo");
        sidebar.start_rename(3);
        check(&sidebar, 3, "abrir el campo");
        sidebar.cancel();
        check(&sidebar, 3, "cerrar el campo");
    }

    #[test]
    fn rows_without_a_request_have_serial_zero() {
        let mut sidebar = three();
        assert!(sidebar.rows(0).iter().all(|row| row.focus_serial == 0));

        sidebar.start_delete(3);
        sidebar.cancel();
        sidebar.forget_focus();

        assert!(sidebar.rows(0).iter().all(|row| row.focus_serial == 0));
    }

    #[test]
    fn a_click_on_up_or_down_with_the_focus_elsewhere_focuses_the_button() {
        let mut sidebar = three();
        sidebar.start_rename(4);
        sidebar.forget_focus();

        // El foco estaba en otra fila: el clic en Bajar lo deja en Bajar.
        assert!(sidebar.press_shift(4, Shift::Down, None));
        assert_eq!(panel(&sidebar)[5], "[Vacía] @Down");
        sidebar.forget_focus();
        assert!(sidebar.press_shift(5, Shift::Up, None));
        assert_eq!(panel(&sidebar)[4], "[Vacía] @Up");
    }

    #[test]
    fn a_press_on_up_or_down_keeps_the_focus_where_it_was_in_the_row() {
        let mut sidebar = three();
        sidebar.start_rename(4);

        // El campo tenía el foco: lo sigue teniendo.
        assert!(sidebar.press_shift(4, Shift::Down, Some(RowFocus::Main)));
        assert_eq!(panel(&sidebar)[5], "[Vacía] @Main");
        // Bajar tenía el foco y se apretó Subir con un clic.
        assert!(sidebar.press_shift(5, Shift::Up, Some(RowFocus::Down)));
        assert_eq!(panel(&sidebar)[4], "[Vacía] @Down");
    }

    #[test]
    fn a_press_at_the_edge_changes_nothing_not_even_the_focus() {
        let mut sidebar = three();
        sidebar.start_rename(3);
        sidebar.forget_focus();
        let before = sidebar.clone();

        assert!(!sidebar.press_shift(3, Shift::Up, None));

        assert_eq!(sidebar, before);
    }

    #[test]
    fn only_the_rename_field_says_it_renames() {
        let mut sidebar = three();
        let renaming = |sidebar: &Sidebar| -> Vec<bool> {
            sidebar.rows(0).iter().map(|row| row.renaming).collect()
        };

        sidebar.start_create();
        assert_eq!(sidebar.rows(0)[6].kind, RowKind::Naming);
        assert!(renaming(&sidebar).iter().all(|r| !r), "crear no renombra");

        sidebar.start_rename(4);
        assert_eq!(
            renaming(&sidebar),
            [false, false, false, false, true, false]
        );
    }

    #[test]
    fn typing_without_a_field_does_nothing() {
        let mut sidebar = three();
        let before = sidebar.clone();

        sidebar.type_name("Otra");

        assert_eq!(sidebar, before);
        assert!(sidebar.rows(0).iter().all(|row| row.typed.is_none()));
    }
}
