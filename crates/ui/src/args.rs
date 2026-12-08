//! Argumentos de la línea de comandos.

use std::ffi::OsStr;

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
    /// Lee los argumentos, sin el nombre del programa. Recibe `OsStr` para no
    /// hacer panic con un argumento que no es UTF-8: ese también es
    /// desconocido.
    pub fn parse<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut out = Self::default();
        for arg in args {
            let arg = arg.as_ref();
            match arg.to_str() {
                Some("--demo") => out.demo = true,
                Some("--dark") => out.dark = true,
                _ => bail!(
                    "argumento desconocido: {} (usa --demo o --dark)",
                    arg.to_string_lossy()
                ),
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
    fn rejects_non_utf8_argument_without_panicking() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let invalid = OsString::from_vec(vec![b'-', b'-', 0xff]);
        let error = Args::parse([OsString::from("--demo"), invalid]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "argumento desconocido: --\u{fffd} (usa --demo o --dark)"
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
