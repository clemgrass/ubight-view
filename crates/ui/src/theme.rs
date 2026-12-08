//! Tema de colores: un TOML con `[light]` y `[dark]` y un color por nombre
//! semántico (0017). Se valida a mano sobre un `toml::Table`, para que los
//! errores salgan cortos y en español.

use anyhow::{Context, Result, bail};
use toml::{Table, Value};

/// El tema por defecto, embebido en el binario. Los temas del usuario se leen
/// con el mismo `Theme::parse` cuando llegue la config (0006).
pub const SALVIA: &str = include_str!("../themes/salvia.toml");

/// Un color `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Lee `#rrggbb`, en mayúsculas o minúsculas. Nada más: ni `#rgb` ni alfa.
    fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        Some(Self {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
        })
    }
}

/// Arma `Colors` con un campo por nombre, la lista `NAMES` y la lectura de
/// una sección. Así los nombres viven en un solo lugar.
macro_rules! colors {
    ($($name:ident),+ $(,)?) => {
        /// Los colores de un modo, por nombre semántico.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct Colors {
            $(pub $name: Rgb,)+
        }

        impl Colors {
            /// Los nombres que un tema tiene que traer en cada modo.
            pub const NAMES: &[&str] = &[$(stringify!($name)),+];

            fn from_section(section: &Table, mode: &str) -> Result<Self> {
                for name in section.keys() {
                    if !Self::NAMES.contains(&name.as_str()) {
                        bail!("color desconocido {name} en [{mode}]");
                    }
                }
                Ok(Self {
                    $($name: color(section, mode, stringify!($name))?,)+
                })
            }
        }
    };
}

colors!(
    bg0,
    bg1,
    bg2,
    line,
    hover,
    sel,
    active,
    accent_bg,
    text,
    strong,
    text2,
    muted,
    faint,
    accent,
    accent_text,
    block_open,
    track,
    warn,
    warn_bg,
    good,
    bad,
    btn,
    btn_text,
);

fn color(section: &Table, mode: &str, name: &str) -> Result<Rgb> {
    match section.get(name) {
        None => bail!("falta el color {name} en [{mode}]"),
        Some(Value::String(text)) => Rgb::parse(text).with_context(|| {
            format!("el color {name} en [{mode}] no es un hex #rrggbb: \"{text}\"")
        }),
        Some(_) => {
            bail!("el color {name} en [{mode}] tiene que ir entre comillas, como \"#rrggbb\"")
        }
    }
}

/// Un tema completo: los colores de cada modo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub light: Colors,
    pub dark: Colors,
}

impl Theme {
    /// Lee y valida un tema. El error es una frase corta en español.
    pub fn parse(source: &str) -> Result<Self> {
        let table: Table = source.parse().map_err(|error: toml::de::Error| {
            match error.span().map(|span| line_of(source, span.start)) {
                Some(line) => anyhow::anyhow!("el tema no es TOML válido (línea {line})"),
                None => anyhow::anyhow!("el tema no es TOML válido"),
            }
        })?;
        for key in table.keys() {
            if key != "light" && key != "dark" {
                bail!("sección desconocida [{key}] en el tema");
            }
        }
        Ok(Self {
            light: Colors::from_section(section(&table, "light")?, "light")?,
            dark: Colors::from_section(section(&table, "dark")?, "dark")?,
        })
    }

    /// Los colores del modo pedido.
    pub fn mode(&self, dark: bool) -> &Colors {
        if dark { &self.dark } else { &self.light }
    }
}

fn section<'a>(table: &'a Table, mode: &str) -> Result<&'a Table> {
    match table.get(mode) {
        None => bail!("falta la sección [{mode}] en el tema"),
        Some(Value::Table(section)) => Ok(section),
        Some(_) => bail!("[{mode}] tiene que ser una sección del tema"),
    }
}

/// Número de línea (desde 1) del byte `offset` de `source`.
fn line_of(source: &str, offset: usize) -> usize {
    let end = offset.min(source.len());
    source.as_bytes()[..end]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un tema válido con `value` en cada color de los dos modos.
    fn theme_with(value: &str) -> String {
        let mut out = String::new();
        for mode in ["light", "dark"] {
            out.push_str(&format!("[{mode}]\n"));
            for name in Colors::NAMES {
                out.push_str(&format!("{name} = \"{value}\"\n"));
            }
        }
        out
    }

    fn error_of(source: &str) -> String {
        match Theme::parse(source) {
            Ok(_) => String::from("(sin error)"),
            Err(error) => format!("{error:#}"),
        }
    }

    #[test]
    fn salvia_loads_both_modes() {
        let theme = Theme::parse(SALVIA).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(
            theme.light.accent,
            Rgb {
                r: 0x5a,
                g: 0x7a,
                b: 0x57
            }
        );
        assert_eq!(
            theme.dark.bg1,
            Rgb {
                r: 0x22,
                g: 0x23,
                b: 0x21
            }
        );
        assert_eq!(theme.mode(true), &theme.dark);
        assert_eq!(theme.mode(false), &theme.light);
    }

    #[test]
    fn salvia_has_the_23_colors() {
        assert_eq!(Colors::NAMES.len(), 23);
    }

    #[test]
    fn accepts_uppercase_hex_and_comments() {
        let source = format!("# comentario\n{}", theme_with("#ABCDEF"));
        let theme = Theme::parse(&source).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(
            theme.dark.text,
            Rgb {
                r: 0xab,
                g: 0xcd,
                b: 0xef
            }
        );
    }

    #[test]
    fn rejects_missing_color() {
        let source = theme_with("#000000").replacen("\ntext = \"#000000\"\n", "\n", 2);
        assert_eq!(error_of(&source), "falta el color text en [light]");
    }

    #[test]
    fn rejects_missing_color_only_in_dark() {
        let source = theme_with("#000000");
        let (light, dark) = source.split_at(source.find("[dark]").unwrap_or_default());
        let source = format!("{light}{}", dark.replace("muted = \"#000000\"\n", ""));
        assert_eq!(error_of(&source), "falta el color muted en [dark]");
    }

    #[test]
    fn rejects_invalid_hex() {
        let source =
            theme_with("#000000").replacen("accent = \"#000000\"", "accent = \"#12345g\"", 1);
        assert_eq!(
            error_of(&source),
            "el color accent en [light] no es un hex #rrggbb: \"#12345g\""
        );
    }

    #[test]
    fn rejects_short_hex() {
        let source = theme_with("#fff");
        assert!(error_of(&source).contains("no es un hex #rrggbb: \"#fff\""));
    }

    #[test]
    fn rejects_hex_without_hash_and_with_alpha() {
        assert!(error_of(&theme_with("000000")).contains("no es un hex"));
        assert!(error_of(&theme_with("#000000ff")).contains("no es un hex"));
    }

    #[test]
    fn rejects_non_ascii_hex_without_panicking() {
        assert!(error_of(&theme_with("#ñññ")).contains("no es un hex"));
    }

    #[test]
    fn rejects_unknown_color() {
        let source =
            theme_with("#000000").replacen("[light]\n", "[light]\ntxet = \"#000000\"\n", 1);
        assert_eq!(error_of(&source), "color desconocido txet en [light]");
    }

    #[test]
    fn rejects_missing_mode() {
        let source = theme_with("#000000");
        let light = &source[..source.find("[dark]").unwrap_or_default()];
        assert_eq!(error_of(light), "falta la sección [dark] en el tema");
    }

    #[test]
    fn rejects_unknown_section() {
        let source = format!("{}[meta]\nname = \"x\"\n", theme_with("#000000"));
        assert_eq!(error_of(&source), "sección desconocida [meta] en el tema");
    }

    #[test]
    fn rejects_broken_toml_with_line() {
        let source = "[light]\nbg0 = \"#000000\"\nbg1 = \n";
        assert_eq!(error_of(source), "el tema no es TOML válido (línea 3)");
    }

    #[test]
    fn rejects_color_that_is_not_text() {
        let source = theme_with("#000000").replacen("bg0 = \"#000000\"", "bg0 = 0", 1);
        assert_eq!(
            error_of(&source),
            "el color bg0 en [light] tiene que ir entre comillas, como \"#rrggbb\""
        );
    }

    #[test]
    fn rejects_mode_that_is_not_a_section() {
        let source = "light = 1\n";
        assert_eq!(
            error_of(source),
            "[light] tiene que ser una sección del tema"
        );
    }
}
