//! Argumentos de la línea de comandos.

use std::ffi::OsStr;
#[cfg(feature = "evidence")]
use std::path::PathBuf;

use anyhow::{Result, bail};

/// Lo que pide la línea de comandos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    /// `--demo`: datos sintéticos, sin token ni red (0008).
    pub demo: bool,
    /// `--dark`: fuerza el modo oscuro al abrir. Sin él, la app sigue al
    /// sistema hasta que se usa el botón de modo (#28).
    pub dark: bool,
    /// `--script GUION.toml`: guion de evidencia, siempre con `--demo` (0008).
    /// Solo existe con la feature `evidence`.
    #[cfg(feature = "evidence")]
    pub script: Option<PathBuf>,
}

impl Args {
    /// Lee los argumentos, sin el nombre del programa. Recibe `OsStr` para no
    /// hacer panic con un argumento que no es UTF-8: ese también es
    /// desconocido.
    ///
    /// El mensaje de ayuda no nombra `--script`: es una herramienta de
    /// desarrollo, no de la persona que usa la app.
    #[cfg_attr(
        not(feature = "evidence"),
        allow(
            clippy::while_let_on_iterator,
            reason = "con la feature evidence, --script lee el argumento siguiente"
        )
    )]
    pub fn parse<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut out = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let arg = arg.as_ref();
            match arg.to_str() {
                Some("--demo") => out.demo = true,
                Some("--dark") => out.dark = true,
                #[cfg(feature = "evidence")]
                Some("--script") => match args.next() {
                    Some(path) => out.script = Some(PathBuf::from(path.as_ref())),
                    None => bail!("falta la ruta del guion después de --script"),
                },
                _ => bail!(
                    "argumento desconocido: {} (usa --demo o --dark)",
                    arg.to_string_lossy()
                ),
            }
        }
        // Las capturas viajan al proveedor del modelo: con datos reales
        // llevarían nombres privados (0008).
        #[cfg(feature = "evidence")]
        if out.script.is_some() && !out.demo {
            bail!("--script va siempre con --demo");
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
        // Sin struct literal completo: con la feature evidence, Args tiene
        // un campo más.
        let both = Args::parse(["--demo", "--dark"]).unwrap();
        assert!(both.demo && both.dark);
        assert_eq!(Args::parse(["--dark", "--demo"]).unwrap(), both);
        assert_eq!(
            Args::parse(["--demo"]).unwrap(),
            Args {
                demo: true,
                ..Args::default()
            }
        );
    }

    #[test]
    fn repeated_flag_is_harmless() {
        assert_eq!(
            Args::parse(["--dark", "--dark"]).unwrap(),
            Args {
                dark: true,
                ..Args::default()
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

    /// Sin la feature `evidence` (el release), `--script` no existe.
    #[cfg(not(feature = "evidence"))]
    #[test]
    fn script_is_unknown_without_evidence() {
        let error = Args::parse(["--demo", "--script", "guion.toml"]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "argumento desconocido: --script (usa --demo o --dark)"
        );
    }

    #[cfg(feature = "evidence")]
    mod evidence {
        use super::*;
        use std::path::PathBuf;

        #[test]
        fn script_goes_with_demo_in_any_order() {
            let want = Args {
                demo: true,
                script: Some(PathBuf::from("guion.toml")),
                ..Args::default()
            };
            assert_eq!(
                Args::parse(["--demo", "--script", "guion.toml"]).unwrap(),
                want
            );
            assert_eq!(
                Args::parse(["--script", "guion.toml", "--demo"]).unwrap(),
                want
            );
        }

        #[test]
        fn script_path_can_look_like_a_flag() {
            let args = Args::parse(["--demo", "--script", "--dark"]).unwrap();
            assert_eq!(args.script, Some(PathBuf::from("--dark")));
            assert!(!args.dark);
        }

        #[test]
        fn script_without_demo_is_an_error() {
            let error = Args::parse(["--script", "guion.toml"]).unwrap_err();
            assert_eq!(error.to_string(), "--script va siempre con --demo");
        }

        #[test]
        fn script_without_path_is_an_error() {
            let error = Args::parse(["--demo", "--script"]).unwrap_err();
            assert_eq!(
                error.to_string(),
                "falta la ruta del guion después de --script"
            );
        }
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
