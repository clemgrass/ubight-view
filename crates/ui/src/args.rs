//! Argumentos de la línea de comandos.

use anyhow::{Result, bail};

/// Lo que pide la línea de comandos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Args {
    /// `--demo`: datos sintéticos, sin token ni red (0008).
    pub demo: bool,
    /// `--dark`: modo oscuro. Provisorio hasta el botón de modo (#28).
    pub dark: bool,
}

impl Args {
    /// Lee los argumentos, sin el nombre del programa.
    pub fn parse<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut out = Self::default();
        for arg in args {
            match arg.as_ref() {
                "--demo" => out.demo = true,
                "--dark" => out.dark = true,
                other => bail!("argumento desconocido: {other} (usa --demo o --dark)"),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_args_is_light_without_source() {
        assert_eq!(Args::parse([] as [&str; 0]).unwrap(), Args::default());
    }

    #[test]
    fn reads_demo_and_dark_in_any_order() {
        let both = Args {
            demo: true,
            dark: true,
        };
        assert_eq!(Args::parse(["--demo", "--dark"]).unwrap(), both);
        assert_eq!(Args::parse(["--dark", "--demo"]).unwrap(), both);
        assert_eq!(
            Args::parse(["--demo"]).unwrap(),
            Args {
                demo: true,
                dark: false
            }
        );
    }

    #[test]
    fn repeated_flag_is_harmless() {
        assert_eq!(
            Args::parse(["--dark", "--dark"]).unwrap(),
            Args {
                demo: false,
                dark: true
            }
        );
    }

    #[test]
    fn rejects_unknown_argument() {
        let error = Args::parse(["--demo", "--oscuro"]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "argumento desconocido: --oscuro (usa --demo o --dark)"
        );
    }
}
