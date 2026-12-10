//! La versión de la config y su migración hacia adelante (0006).

use toml::{Table, Value};

use crate::config::Config;
use crate::error::{Error, from_toml};

/// La versión de la config que escribe este binario.
pub const CURRENT: u32 = 1;

/// Un paso de migración: lleva la tabla de la versión `i + 1` a la `i + 2`,
/// donde `i` es su lugar en la cadena.
pub(crate) type Step = fn(&mut Table);

/// La cadena de pasos de este binario. Tiene `CURRENT - 1` pasos: una
/// versión nueva suma el suyo y un test con un archivo de la anterior.
const MIGRATIONS: [Step; (CURRENT - 1) as usize] = [];

impl Config {
    /// Lee el texto de un `config.toml` y lo migra a `CURRENT`. Lo migrado
    /// queda en memoria: el archivo se reescribe recién cuando el usuario
    /// guarda (0015).
    pub fn parse(text: &str) -> Result<Self, Error> {
        parse_with(text, &MIGRATIONS)
    }

    /// El texto que escribe `save`, con `version = CURRENT` primero.
    pub fn to_toml(&self) -> Result<String, Error> {
        // Serializar estos tipos no falla; si fallara, el mensaje de `toml`
        // no sale (podría citar un valor).
        toml::to_string(self)
            .map_err(|_| Error::Write(std::io::Error::other("la config no se pudo serializar")))
    }
}

/// `parse` con una cadena de pasos dada. La versión de llegada es
/// `steps.len() + 1`.
pub(crate) fn parse_with(text: &str, steps: &[Step]) -> Result<Config, Error> {
    let mut table: Table = toml::from_str(text).map_err(|e| from_toml(text, &e))?;
    let target_u32 = u32::try_from(steps.len() + 1).map_err(|_| Error::Version)?;
    let target = u64::from(target_u32);
    // Sin `version`, el archivo es de la 1 (decisión de la IA). Se compara
    // como `u64` y no como `usize`: en 32 bits, una versión enorme también
    // tiene que ser "más nueva" y no "inválida".
    let version = match table.get("version") {
        None => 1,
        Some(Value::Integer(n)) => u64::try_from(*n).map_err(|_| Error::Version)?,
        Some(_) => return Err(Error::Version),
    };
    if version == 0 {
        return Err(Error::Version);
    }
    if version > target {
        return Err(Error::Future);
    }
    if version == target {
        // Desde el texto, para que un error diga su línea.
        let config: Config = toml::from_str(text).map_err(|e| from_toml(text, &e))?;
        return Ok(config.with_version(target_u32));
    }
    // `version` es menor que `target`, que cabe en `u32`: cabe en `usize`.
    let from = usize::try_from(version - 1).map_err(|_| Error::Version)?;
    for step in steps.get(from..).unwrap_or_default() {
        step(&mut table);
    }
    table.insert("version".to_owned(), Value::Integer(i64::from(target_u32)));
    // Lo migrado ya no tiene líneas que señalar.
    table
        .try_into::<Config>()
        .map_err(|_| Error::Invalid { line: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModName, Mode, ProjectRef, TabName, Theme, ViewConfig};

    /// Una config con todos los campos llenos, con datos inventados.
    fn full() -> Config {
        let mut config = Config::default();
        config.client_id = Some("Iv1.demo0000000000".to_owned());
        config.bots = vec!["deps-demo".to_owned(), "otro-bot-demo".to_owned()];
        config.tabs = vec![TabName::Tickets, TabName::Checks];
        config.mods = vec![ModName::GithubIssues, ModName::JiraGroupings];
        config.theme = Theme { mode: Mode::Dark };
        config.views = vec![
            ViewConfig {
                name: "Producto".to_owned(),
                projects: vec![
                    ProjectRef {
                        service: "github".to_owned(),
                        id: "demo/bandeja".to_owned(),
                    },
                    ProjectRef {
                        service: "jira".to_owned(),
                        id: "DEMO".to_owned(),
                    },
                ],
            },
            ViewConfig {
                name: "Ideas".to_owned(),
                projects: Vec::new(),
            },
        ];
        config
    }

    fn line(result: Result<Config, Error>) -> Option<usize> {
        match result {
            Err(Error::Invalid { line }) => line,
            other => panic!("se esperaba Invalid, llegó {other:?}"),
        }
    }

    // --- Ida y vuelta y valores por defecto ---

    #[test]
    fn round_trip_keeps_every_field() {
        let config = full();
        let text = config.to_toml().unwrap();

        assert_eq!(Config::parse(&text).unwrap(), config);
    }

    #[test]
    fn written_text_starts_with_the_version() {
        let text = full().to_toml().unwrap();

        assert!(text.starts_with("version = 1\n"), "{text}");
    }

    #[test]
    fn empty_file_is_the_default_config() {
        let config = Config::parse("").unwrap();

        assert_eq!(config, Config::default());
        assert_eq!(config.version(), CURRENT);
        assert_eq!(config.tabs, TabName::ALL);
        assert_eq!(config.mods, ModName::ALL);
        assert_eq!(config.theme.mode, Mode::System);
    }

    #[test]
    fn missing_optional_fields_take_their_default() {
        let config =
            Config::parse("version = 1\nbots = [\"deps-demo\"]\n\n[[views]]\nname = \"Ideas\"\n")
                .unwrap();

        assert_eq!(config.bots, ["deps-demo"]);
        assert_eq!(config.client_id, None);
        assert_eq!(config.tabs, TabName::ALL);
        assert_eq!(config.mods, ModName::ALL);
        assert_eq!(config.theme, Theme::default());
        assert_eq!(config.views.len(), 1);
        assert!(config.views[0].projects.is_empty());
    }

    #[test]
    fn empty_lists_stay_empty() {
        let config = Config::parse("tabs = []\nmods = []\n").unwrap();

        assert!(config.tabs.is_empty());
        assert!(config.mods.is_empty());
    }

    #[test]
    fn reads_the_file_format_of_the_spec() {
        let text = "version = 1
client_id = \"Iv1.demo0000000000\"
bots = [\"deps-demo\"]
tabs = [\"tickets\", \"pull-requests\", \"groupings\", \"checks\", \"security\"]
mods = [\"github-issues\", \"github-milestones\", \"github-prs\", \"github-actions\", \"github-security\", \"jira-tickets\", \"jira-groupings\"]

[theme]
mode = \"light\"

[[views]]
name = \"Producto\"
projects = [
  { service = \"github\", id = \"demo/bandeja\" },
  { service = \"jira\", id = \"DEMO\" },
]
";
        let config = Config::parse(text).unwrap();

        assert_eq!(config.tabs, TabName::ALL);
        assert_eq!(config.mods, ModName::ALL);
        assert_eq!(config.theme.mode, Mode::Light);
        assert_eq!(config.views[0].projects[1].id, "DEMO");
    }

    // --- Errores ---

    #[test]
    fn broken_toml_gives_its_line() {
        assert_eq!(
            line(Config::parse("version = 1\nbots = [\n\n[theme\n")),
            Some(4)
        );
    }

    #[test]
    fn wrong_type_gives_its_line_and_not_the_value() {
        let result = Config::parse("version = 1\n\n[theme]\nmode = \"violeta-demo\"\n");
        let error = result.unwrap_err();

        assert_eq!(error.to_string(), "la config no es válida en la línea 4");
        assert!(!format!("{error:?}").contains("violeta-demo"));
    }

    #[test]
    fn unknown_tab_is_an_error() {
        assert_eq!(line(Config::parse("tabs = [\"bots\"]\n")), Some(1));
    }

    #[test]
    fn unknown_field_is_an_error() {
        assert_eq!(
            line(Config::parse("version = 1\ncolor = \"rojo\"\n")),
            Some(2)
        );
    }

    // --- Sin credenciales ---

    #[test]
    fn a_credential_field_is_rejected_without_its_value() {
        let value = "valor-inventado-0000";
        for key in ["token", "secret", "password", "jira_token"] {
            let text = format!("version = 1\nbots = []\n{key} = \"{value}\"\n");
            let error = Config::parse(&text).unwrap_err();

            assert_eq!(error.to_string(), "la config no es válida en la línea 3");
            assert!(!format!("{error:?}").contains(value), "{key}");
        }
    }

    #[test]
    fn a_credential_inside_a_view_is_rejected() {
        let text = "[[views]]\nname = \"Ideas\"\ntoken = \"valor-inventado-0000\"\n";

        assert_eq!(line(Config::parse(text)), Some(3));
    }

    #[test]
    fn written_config_has_no_credential_key() {
        let text = full().to_toml().unwrap();
        let table: Table = toml::from_str(&text).unwrap();
        let mut keys = Vec::new();
        collect_keys(&toml::Value::Table(table), &mut keys);

        assert!(keys.len() > 5, "{keys:?}");
        for key in keys {
            let key = key.to_ascii_lowercase();
            for word in ["token", "secret", "password", "credential", "key"] {
                assert!(!key.contains(word), "clave {key}");
            }
        }
    }

    fn collect_keys(value: &toml::Value, out: &mut Vec<String>) {
        match value {
            toml::Value::Table(table) => {
                for (key, value) in table {
                    out.push(key.clone());
                    collect_keys(value, out);
                }
            }
            toml::Value::Array(items) => items.iter().for_each(|v| collect_keys(v, out)),
            _ => {}
        }
    }

    // --- Versión ---

    #[test]
    fn missing_version_counts_as_one() {
        let config = Config::parse("bots = [\"deps-demo\"]\n").unwrap();

        assert_eq!(config.version(), 1);
        assert_eq!(config.bots, ["deps-demo"]);
    }

    #[test]
    fn newer_version_is_refused() {
        let error = Config::parse("version = 2\nbots = []\n").unwrap_err();

        assert!(matches!(error, Error::Future), "{error:?}");
        assert!(matches!(
            Config::parse("version = 9999999999999\n").unwrap_err(),
            Error::Future
        ));
    }

    #[test]
    fn version_beyond_u32_is_newer_not_invalid() {
        let beyond = u64::from(u32::MAX) + 1;
        for text in [
            format!("version = {beyond}\n"),
            format!("version = {}\n", i64::MAX),
        ] {
            let error = Config::parse(&text).unwrap_err();
            assert!(matches!(error, Error::Future), "{text}: {error:?}");
        }
    }

    #[test]
    fn newer_version_is_refused_even_with_unknown_fields() {
        // Una versión nueva puede traer campos que esta no conoce: el error
        // dice que es más nueva, no que es inválida.
        let error = Config::parse("version = 2\nfuturo = true\n").unwrap_err();

        assert!(matches!(error, Error::Future), "{error:?}");
    }

    #[test]
    fn invalid_version_is_an_error() {
        for text in [
            "version = 0\n",
            "version = -1\n",
            "version = \"1\"\n",
            "version = 1.5\n",
        ] {
            let error = Config::parse(text).unwrap_err();
            assert!(matches!(error, Error::Version), "{text}: {error:?}");
        }
    }

    // --- Migración (pasos inyectados: hoy no hay versión vieja) ---

    /// Un paso inventado de v1 a v2: `bot_logins` pasa a llamarse `bots`.
    fn rename_bot_logins(table: &mut Table) {
        if let Some(value) = table.remove("bot_logins") {
            table.insert("bots".to_owned(), value);
        }
    }

    #[test]
    fn old_version_is_migrated_forward() {
        let old = "version = 1\nbot_logins = [\"deps-demo\"]\n";
        let config = parse_with(old, &[rename_bot_logins]).unwrap();

        assert_eq!(config.version(), 2);
        assert_eq!(config.bots, ["deps-demo"]);
    }

    #[test]
    fn missing_version_is_migrated_from_one() {
        let old = "bot_logins = [\"deps-demo\"]\n";
        let config = parse_with(old, &[rename_bot_logins]).unwrap();

        assert_eq!(config.version(), 2);
        assert_eq!(config.bots, ["deps-demo"]);
    }

    #[test]
    fn current_version_skips_the_steps() {
        // Con `version = 2`, el paso no corre: `bot_logins` queda y es un
        // campo desconocido.
        let text = "version = 2\nbots = [\"deps-demo\"]\n";
        let config = parse_with(text, &[rename_bot_logins]).unwrap();
        assert_eq!(config.bots, ["deps-demo"]);

        let error = parse_with("version = 2\nbot_logins = []\n", &[rename_bot_logins]);
        assert!(matches!(error, Err(Error::Invalid { line: Some(2) })));
    }

    #[test]
    fn migrated_config_that_is_still_invalid_is_an_error() {
        let old = "version = 1\nbot_logins = \"no-es-lista\"\n";
        let error = parse_with(old, &[rename_bot_logins]).unwrap_err();

        assert!(matches!(error, Error::Invalid { line: None }), "{error:?}");
    }

    #[test]
    fn production_chain_matches_the_current_version() {
        assert_eq!(MIGRATIONS.len() + 1, CURRENT as usize);
    }
}
