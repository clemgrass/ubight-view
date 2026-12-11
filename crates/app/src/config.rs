//! La config del usuario en la bandeja (#32): de `store` a vistas, bots,
//! pestañas y modo.
//!
//! Solo sin `--demo`: el demo no pide ni la ruta. `Settings` guarda lo que
//! cambia el usuario (#34), y solo si la config se leyó bien, para no
//! escribir encima de una inválida o de una versión más nueva.
//! Spec: `docs/superpowers/specs/2026-12-11-guardar-config-design.md`.

use std::path::{Path, PathBuf};

use domain::{Bots, ItemRef, ServiceId, View};
use store::{Config, Mode, ProjectRef, TabName, ViewConfig};

use crate::tabs::{Tab, Tabs};

pub use store::Error as ConfigError;

/// Una config que se leyó bien, con su ruta: la única donde `Settings`
/// guarda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserConfig {
    path: PathBuf,
    config: Config,
}

impl UserConfig {
    /// Lee la config de `path`. Sin archivo, los valores por defecto; no crea
    /// nada.
    pub fn load(path: PathBuf) -> Result<Self, ConfigError> {
        let config = store::load(&path)?;
        Ok(Self { path, config })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Las vistas del panel izquierdo. Un proyecto repetido en una vista
    /// cuenta una vez, en el lugar del primero (#34, nota del #63): si no,
    /// los subtítulos nombrarían el repo como si la vista tuviera dos. El
    /// archivo no se corrige al leer.
    pub fn views(&self) -> Vec<View> {
        self.config
            .views
            .iter()
            .map(|view| {
                let mut projects: Vec<ItemRef> = Vec::with_capacity(view.projects.len());
                for p in &view.projects {
                    let project = ItemRef::new(ServiceId::new(p.service.clone()), p.id.clone());
                    if !projects.contains(&project) {
                        projects.push(project);
                    }
                }
                View {
                    name: view.name.clone(),
                    projects,
                }
            })
            .collect()
    }

    /// Los logins que cuentan como bot.
    pub fn bots(&self) -> Bots {
        Bots::new(self.config.bots.iter().cloned())
    }

    /// Las pestañas del centro.
    pub fn tabs(&self) -> Tabs {
        Tabs::with_open(self.config.tabs.iter().map(|&name| tab(name)))
    }

    /// El modo pedido: `Some(true)` oscuro, `Some(false)` claro y `None`
    /// sigue al sistema.
    pub fn dark(&self) -> Option<bool> {
        match self.config.theme.mode {
            Mode::System => None,
            Mode::Light => Some(false),
            Mode::Dark => Some(true),
        }
    }
}

/// Con qué abre la bandeja sin `--demo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Startup {
    pub views: Vec<View>,
    pub bots: Bots,
    pub tabs: Tabs,
    pub dark: Option<bool>,
    /// El aviso si la config no se pudo usar. Corto y sin valores del
    /// archivo.
    pub notice: Option<String>,
    /// La config leída. `None` si no hay ruta o si falló: así nada la
    /// sobrescribe.
    pub config: Option<UserConfig>,
}

impl Default for Startup {
    /// Los valores por defecto: sin vistas ni bots, las cinco pestañas y el
    /// modo del sistema.
    fn default() -> Self {
        Self {
            views: Vec::new(),
            bots: Bots::default(),
            tabs: Tabs::default(),
            dark: None,
            notice: None,
            config: None,
        }
    }
}

/// Arma el arranque desde la config de `path`. Sin ruta (sin HOME), los
/// valores por defecto sin aviso. Con un error, los valores por defecto y el
/// aviso.
pub fn startup(path: Option<PathBuf>) -> Startup {
    let Some(path) = path else {
        return Startup::default();
    };
    match UserConfig::load(path) {
        Ok(config) => Startup {
            views: config.views(),
            bots: config.bots(),
            tabs: config.tabs(),
            dark: config.dark(),
            notice: None,
            config: Some(config),
        },
        Err(error) => Startup {
            notice: Some(notice(&error)),
            ..Startup::default()
        },
    }
}

/// La ruta de la config del usuario (0006). Solo la arma: no lee nada.
pub fn user_path() -> Option<PathBuf> {
    store::config_path()
}

/// El aviso de una config que no se usa. El error de `store` no cita valores
/// del archivo. Dice al abrir que los cambios no se guardan (#34), para no
/// avisar en cada clic.
fn notice(error: &ConfigError) -> String {
    format!(
        "No se usa la config: {error}. Se abre con los valores por defecto \
         y los cambios no se guardan."
    )
}

/// Guarda en la config lo que el usuario cambia: el modo, las pestañas y
/// las vistas (0015, #34). Lo demás de la bandeja (paneles, lo elegido) no
/// es config.
///
/// Guarda al instante, en el hilo de quien llama: el archivo pesa menos de
/// 1 KB y los cambios son de a un clic. Cada guardado relee el archivo y
/// cambia solo su parte (`store::update`): lo editado a mano se queda, y una
/// config que se rompió después de abrir no se pisa.
///
/// Sin archivo (demo, sin HOME o una config que no se usó) los cambios
/// quedan en memoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Dónde se guarda. `None`: solo en memoria.
    path: Option<PathBuf>,
    /// Lo que falta escribir: lo del último cambio y lo de los que fallaron.
    pending: Pending,
    /// El aviso de la config: el de arranque si no se usó, o el del último
    /// guardado que falló.
    notice: Option<String>,
}

/// Los cambios que todavía no están en el archivo. Cada uno guarda el
/// último valor de su parte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Pending {
    mode: Option<Mode>,
    tabs: Option<Vec<TabName>>,
    views: Option<Vec<ViewConfig>>,
}

impl Pending {
    fn apply(&self, config: &mut Config) {
        if let Some(mode) = self.mode {
            config.theme.mode = mode;
        }
        if let Some(tabs) = &self.tabs {
            config.tabs.clone_from(tabs);
        }
        if let Some(views) = &self.views {
            config.views.clone_from(views);
        }
    }
}

/// Qué pasó con un cambio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// Se escribió el archivo.
    Written,
    /// El archivo ya decía eso: no se escribió.
    Unchanged,
    /// No hay archivo donde guardar: el cambio vive en memoria.
    InMemory,
    /// No se pudo guardar. El cambio sigue en memoria y `notice` dice por
    /// qué; el próximo guardado lo vuelve a intentar.
    Failed,
}

impl Settings {
    /// Guarda en `path`: una config que se leyó bien, o que no existe.
    pub fn file(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            pending: Pending::default(),
            notice: None,
        }
    }

    /// Nunca guarda: `--demo`, sin HOME o una config que no se usó. `notice`
    /// es el aviso de arranque, que se queda.
    pub fn memory(notice: Option<String>) -> Self {
        Self {
            path: None,
            pending: Pending::default(),
            notice,
        }
    }

    /// Si los cambios llegan al archivo.
    pub fn saves(&self) -> bool {
        self.path.is_some()
    }

    /// El aviso de la config, corto y sin la ruta ni valores del archivo.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// El botón de modo: `light` o `dark`. Que el sistema cambie de esquema
    /// o `--dark` no llaman aquí.
    pub fn save_mode(&mut self, dark: bool) -> Saved {
        self.pending.mode = Some(if dark { Mode::Dark } else { Mode::Light });
        self.save()
    }

    /// Las pestañas que están, en el orden fijo de la barra.
    pub fn save_tabs(&mut self, tabs: &Tabs) -> Saved {
        self.pending.tabs = Some(tabs.open().iter().map(|&t| tab_name(t)).collect());
        self.save()
    }

    /// Las vistas, en su orden, con sus proyectos.
    pub fn save_views(&mut self, views: &[View]) -> Saved {
        self.pending.views = Some(views.iter().map(view_config).collect());
        self.save()
    }

    /// Escribe lo pendiente. Si sale bien, no queda nada pendiente ni aviso.
    fn save(&mut self) -> Saved {
        let Some(path) = &self.path else {
            return Saved::InMemory;
        };
        match store::update(path, |config| self.pending.apply(config)) {
            Ok(written) => {
                self.pending = Pending::default();
                self.notice = None;
                if written {
                    Saved::Written
                } else {
                    Saved::Unchanged
                }
            }
            Err(error) => {
                self.notice = Some(save_notice(&error));
                Saved::Failed
            }
        }
    }
}

/// El aviso de un guardado que falló. `store::Error` no lleva la ruta ni
/// valores del archivo.
fn save_notice(error: &ConfigError) -> String {
    const LASTS: &str = "El cambio dura hasta que cierres la app.";
    match error {
        // Su texto repetiría el comienzo del aviso.
        ConfigError::Write(_) => format!("No se pudo guardar la config. {LASTS}"),
        error => format!("No se pudo guardar la config: {error}. {LASTS}"),
    }
}

/// El nombre en el archivo de una pestaña.
fn tab_name(tab: Tab) -> TabName {
    match tab {
        Tab::Tickets => TabName::Tickets,
        Tab::PullRequests => TabName::PullRequests,
        Tab::Groupings => TabName::Groupings,
        Tab::Checks => TabName::Checks,
        Tab::Security => TabName::Security,
    }
}

/// Una vista como va en el archivo.
fn view_config(view: &View) -> ViewConfig {
    ViewConfig {
        name: view.name.clone(),
        projects: view
            .projects
            .iter()
            .map(|p| ProjectRef {
                service: p.service.as_str().to_owned(),
                id: p.id.clone(),
            })
            .collect(),
    }
}

/// La pestaña de un nombre del archivo.
fn tab(name: TabName) -> Tab {
    match name {
        TabName::Tickets => Tab::Tickets,
        TabName::PullRequests => Tab::PullRequests,
        TabName::Groupings => Tab::Groupings,
        TabName::Checks => Tab::Checks,
        TabName::Security => Tab::Security,
    }
}

#[cfg(test)]
mod tests {
    use store::{ProjectRef, ViewConfig};

    use super::*;
    use crate::Filter;

    fn user(views: Vec<ViewConfig>) -> UserConfig {
        let mut config = Config::default();
        config.views = views;
        UserConfig {
            path: PathBuf::from("config.toml"),
            config,
        }
    }

    fn view(name: &str, projects: &[(&str, &str)]) -> ViewConfig {
        ViewConfig {
            name: name.to_owned(),
            projects: projects
                .iter()
                .map(|&(service, id)| ProjectRef {
                    service: service.to_owned(),
                    id: id.to_owned(),
                })
                .collect(),
        }
    }

    fn ids(view: &View) -> Vec<&str> {
        view.projects.iter().map(|p| p.id.as_str()).collect()
    }

    // --- Proyectos repetidos (nota del #63 en #34) ---

    #[test]
    fn a_repeated_project_counts_once_in_the_place_of_the_first() {
        let views = user(vec![view(
            "Producto",
            &[
                ("github", "demo/uno"),
                ("github", "demo/dos"),
                ("github", "demo/uno"),
                ("jira", "DEMO"),
                ("github", "demo/dos"),
            ],
        )])
        .views();

        assert_eq!(ids(&views[0]), ["demo/uno", "demo/dos", "DEMO"]);
    }

    #[test]
    fn a_view_with_one_project_twice_does_not_name_the_project() {
        let views = user(vec![view(
            "Uno",
            &[("github", "demo/uno"), ("github", "demo/uno")],
        )])
        .views();

        assert_eq!(views[0].projects.len(), 1);
        assert!(!Filter::Projects(views[0].projects.clone()).names_projects());
    }

    #[test]
    fn the_same_id_in_another_service_or_another_view_is_not_repeated() {
        let views = user(vec![
            view("A", &[("github", "DEMO"), ("jira", "DEMO")]),
            view("B", &[("github", "DEMO")]),
        ])
        .views();

        assert_eq!(views[0].projects.len(), 2);
        assert!(Filter::Projects(views[0].projects.clone()).names_projects());
        assert_eq!(ids(&views[1]), ["DEMO"]);
    }
}
