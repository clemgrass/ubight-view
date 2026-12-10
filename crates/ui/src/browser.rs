//! El lanzador real del navegador: `xdg-open`, el estándar de freedesktop
//! (#65). Spec: `docs/superpowers/specs/2026-12-10-abrir-navegador-design.md`.

use std::process::{Child, Command, Stdio};
use std::thread;

use app::WebUrl;
use app::browser::{OpenFailed, Opener};

/// Lanza `xdg-open` con la URL como único argumento, sin shell.
#[derive(Debug)]
pub struct XdgOpen {
    program: &'static str,
}

impl Default for XdgOpen {
    fn default() -> Self {
        Self {
            program: "xdg-open",
        }
    }
}

impl XdgOpen {
    /// Sin shell y con la URL como un solo argumento: empieza con `https://`,
    /// así que no se lee como opción. Sin stdin, stdout ni stderr: el hijo no
    /// lee de la terminal ni escribe la URL en ella.
    fn command(&self, url: &WebUrl) -> Command {
        let mut command = Command::new(self.program);
        command
            .arg(url.as_str())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
}

impl Opener for XdgOpen {
    /// Lanza sin esperar. Los errores van a stderr sin la URL.
    fn open(&self, url: &WebUrl) -> Result<(), OpenFailed> {
        let child = self.command(url).spawn().map_err(|error| {
            eprintln!("ubight-view: no se pudo lanzar {}: {error}", self.program);
            OpenFailed
        })?;
        reap(child, self.program);
        Ok(())
    }
}

/// Recoge al hijo en un hilo propio: no queda zombi y la UI no espera.
/// `xdg-open` puede durar lo que dura el navegador si este no estaba
/// abierto.
fn reap(mut child: Child, program: &'static str) {
    let spawned = thread::Builder::new()
        .name(program.to_owned())
        .spawn(move || match child.wait() {
            Ok(status) if status.success() => {}
            Ok(status) => eprintln!("ubight-view: {program} terminó con {status}"),
            Err(error) => eprintln!("ubight-view: no se pudo esperar a {program}: {error}"),
        });
    // Sin hilo, el hijo queda sin recoger hasta que la app se cierre.
    if let Err(error) = spawned {
        eprintln!("ubight-view: no se pudo recoger a {program}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    fn url() -> WebUrl {
        WebUrl::parse(
            "https://github.example/demo/bandeja/issues/16?q=a&b=%27#c-1",
            &["github.example"],
        )
        .expect("URL válida")
    }

    #[test]
    fn command_is_xdg_open_with_the_url_as_its_only_argument() {
        let command = XdgOpen::default().command(&url());

        assert_eq!(command.get_program(), OsStr::new("xdg-open"));
        let args: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(args, vec![OsStr::new(url().as_str())]);
    }

    #[test]
    fn program_that_starts_is_ok() {
        // `true` sale al tiro con 0: prueba el spawn y la recogida sin abrir
        // nada.
        let opener = XdgOpen { program: "true" };

        assert_eq!(opener.open(&url()), Ok(()));
    }

    #[test]
    fn missing_program_is_open_failed() {
        let opener = XdgOpen {
            program: "ubight-view-no-existe",
        };

        assert_eq!(opener.open(&url()), Err(OpenFailed));
    }
}
