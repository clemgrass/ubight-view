//! Lo que guarda la config (0006, 0015): vistas, pestañas, mods, tema,
//! `client_id` y la lista de bots. Nunca una credencial.

use serde::{Deserialize, Serialize};

/// La config del usuario. Todo campo es opcional en el archivo: lo que falta
/// toma su valor por defecto, y un archivo vacío es válido.
///
/// Un campo desconocido es un error (`deny_unknown_fields`): así una errata
/// no se pierde en silencio y un `token = …` no entra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Siempre la versión de este binario en memoria: `parse` migra y `save`
    /// la escribe.
    version: u32,
    /// El `client_id` de una GitHub App propia (0013). Sin él vale el del
    /// repo. Es público, no un secreto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    /// Los logins que cuentan como bot (requisitos, "Bots").
    pub bots: Vec<String>,
    /// Las pestañas del centro que están.
    pub tabs: Vec<TabName>,
    /// Los mods prendidos (0012).
    pub mods: Vec<ModName>,
    pub theme: Theme,
    pub views: Vec<ViewConfig>,
}

impl Default for Config {
    /// Sin `client_id`, sin bots, las cinco pestañas, los siete mods, modo
    /// `system` y sin vistas.
    fn default() -> Self {
        Self {
            version: crate::CURRENT,
            client_id: None,
            bots: Vec::new(),
            tabs: TabName::ALL.to_vec(),
            mods: ModName::ALL.to_vec(),
            theme: Theme::default(),
            views: Vec::new(),
        }
    }
}

impl Config {
    pub fn version(&self) -> u32 {
        self.version
    }

    pub(crate) fn with_version(mut self, version: u32) -> Self {
        self.version = version;
        self
    }
}

/// Una pestaña del centro, con su nombre en el archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TabName {
    Tickets,
    PullRequests,
    Groupings,
    Checks,
    Security,
}

impl TabName {
    pub const ALL: [TabName; 5] = [
        TabName::Tickets,
        TabName::PullRequests,
        TabName::Groupings,
        TabName::Checks,
        TabName::Security,
    ];
}

/// Un mod de la V1 (0012), con su nombre en el archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModName {
    GithubIssues,
    GithubMilestones,
    GithubPrs,
    GithubActions,
    GithubSecurity,
    JiraTickets,
    JiraGroupings,
}

impl ModName {
    pub const ALL: [ModName; 7] = [
        ModName::GithubIssues,
        ModName::GithubMilestones,
        ModName::GithubPrs,
        ModName::GithubActions,
        ModName::GithubSecurity,
        ModName::JiraTickets,
        ModName::JiraGroupings,
    ];
}

/// El tema. Por ahora solo el modo: el nombre llega con los temas del
/// usuario (0017).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub mode: Mode,
}

/// Claro, oscuro o lo que diga el sistema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

/// Una vista: un nombre libre y de 0 a n proyectos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewConfig {
    pub name: String,
    #[serde(default)]
    pub projects: Vec<ProjectRef>,
}

/// Un proyecto de una vista: el servicio y su id, como `github` +
/// `owner/repo` o `jira` + `CLAVE`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectRef {
    pub service: String,
    pub id: String,
}
