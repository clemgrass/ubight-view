//! El guion: una lista `[[step]]` en TOML, con una acción por paso. Se valida
//! a mano sobre un `toml::Table`, igual que el tema, para que los errores
//! salgan cortos y en español.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result, anyhow, bail};
use toml::{Table, Value};

use super::runner::WAIT_TICKS;

/// Las vistas que suma `views`, como mucho.
const MAX_VIEWS: u32 = 100;

/// Un paso del guion.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// `wait = "drawn"`: espera a que la ventana tenga tamaño y esté visible.
    WaitDrawn,
    /// `capture = "nombre"`: guarda `nombre.png`.
    Capture(String),
    /// `click = { x, y }`: clic izquierdo en píxeles lógicos.
    Click { x: f32, y: f32 },
    /// `drag = { from = { x, y }, to = { x, y } }`: arrastre con el botón
    /// izquierdo, en píxeles lógicos.
    Drag { from: Point, to: Point },
    /// `key = "tab" | "backtab" | "enter" | "space" | "escape" | "backspace"
    /// | "up" | "down" | "alt+up" | "alt+down" | "home" | "end"`: aprieta y
    /// suelta una tecla, o Alt con una flecha.
    Key(Key),
    /// `type = "texto"`: escribe el texto letra por letra, donde esté el
    /// foco.
    Type(String),
    /// `wait = N`: deja pasar N ticks, de 1 a `WAIT_TICKS`. Para que termine
    /// una animación, como el scroll hasta el foco (#78).
    WaitTicks(u32),
    /// `wheel = { x, y, dy }`: un giro de la rueda en `at`, en píxeles
    /// lógicos. `dy` va como en Slint: negativo desplaza hacia abajo.
    Wheel { at: Point, dy: f32 },
    /// `views = N`: suma N vistas, "Vista 1" a "Vista N", como el `+` de
    /// "Mis vistas" (#78).
    Views(u32),
    /// `dark = true | false`: cambia de modo.
    Dark(bool),
    /// `quit = true`: cierra la app.
    Quit,
}

/// Un punto en píxeles lógicos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Las teclas que el guion sabe apretar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab,
    /// Shift+Tab: el foco va hacia atrás.
    Backtab,
    Escape,
    Backspace,
    Enter,
    Space,
    Up,
    Down,
    /// Alt+↑: sube la fila elegida (#35).
    AltUp,
    /// Alt+↓: baja la fila elegida (#35).
    AltDown,
    Home,
    End,
}

/// Un guion validado.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    steps: Vec<Step>,
}

impl Script {
    /// Lee y valida un guion. El error es una frase corta en español.
    pub fn parse(source: &str) -> Result<Self> {
        let table: Table = source.parse().map_err(|error: toml::de::Error| {
            match error.span().map(|span| line_of(source, span.start)) {
                Some(line) => anyhow!("el guion no es TOML válido (línea {line})"),
                None => anyhow!("el guion no es TOML válido"),
            }
        })?;
        for key in table.keys() {
            if key != "step" {
                bail!("clave desconocida {key} en el guion (usa [[step]])");
            }
        }
        let list = match table.get("step") {
            None => &[][..],
            Some(Value::Array(list)) => list.as_slice(),
            Some(_) => bail!("step tiene que ser una lista [[step]]"),
        };
        if list.is_empty() {
            bail!("el guion no tiene pasos");
        }
        let mut steps = Vec::with_capacity(list.len());
        let mut names = HashSet::new();
        for (index, value) in list.iter().enumerate() {
            let n = index + 1;
            if steps.last() == Some(&Step::Quit) {
                bail!("paso {n}: no puede haber pasos después de quit");
            }
            let step = step(value).with_context(|| format!("paso {n}"))?;
            if let Step::Capture(name) = &step
                && !names.insert(name.clone())
            {
                bail!("paso {n}: la captura {name} ya existe en el guion");
            }
            steps.push(step);
        }
        Ok(Self { steps })
    }

    /// Lee y valida el guion de un archivo.
    pub fn load(path: &Path) -> Result<Self> {
        let source = fs::read_to_string(path).map_err(|error| match error.kind() {
            ErrorKind::NotFound => anyhow!("no existe el guion {}", path.display()),
            _ => anyhow!(error).context(format!("no se pudo leer el guion {}", path.display())),
        })?;
        Self::parse(&source)
    }

    /// Los pasos, en orden.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}

/// Lee un paso: una tabla con una sola acción.
fn step(value: &Value) -> Result<Step> {
    let Value::Table(table) = value else {
        bail!("tiene que ser una tabla [[step]]");
    };
    let mut actions = table.iter();
    let (Some((action, value)), None) = (actions.next(), actions.next()) else {
        bail!("un paso lleva una sola acción");
    };
    match action.as_str() {
        "wait" => match (value.as_str(), count(value, WAIT_TICKS)) {
            (Some("drawn"), _) => Ok(Step::WaitDrawn),
            (_, Some(ticks)) => Ok(Step::WaitTicks(ticks)),
            _ => bail!("wait admite \"drawn\" o un número de ticks de 1 a {WAIT_TICKS}"),
        },
        "wheel" => wheel(value),
        "views" => match count(value, MAX_VIEWS) {
            Some(views) => Ok(Step::Views(views)),
            None => bail!("views tiene que ser un número de 1 a {MAX_VIEWS}"),
        },
        "capture" => match value.as_str() {
            Some(name) if is_capture_name(name) => Ok(Step::Capture(name.to_owned())),
            Some(_) => bail!("el nombre de la captura solo lleva a-z, 0-9, - y _"),
            None => bail!("capture tiene que ser un nombre entre comillas"),
        },
        "click" => click(value),
        "drag" => drag(value),
        "key" => match value.as_str() {
            Some("tab") => Ok(Step::Key(Key::Tab)),
            Some("backtab") => Ok(Step::Key(Key::Backtab)),
            Some("escape") => Ok(Step::Key(Key::Escape)),
            Some("backspace") => Ok(Step::Key(Key::Backspace)),
            Some("enter") => Ok(Step::Key(Key::Enter)),
            Some("space") => Ok(Step::Key(Key::Space)),
            Some("up") => Ok(Step::Key(Key::Up)),
            Some("down") => Ok(Step::Key(Key::Down)),
            Some("alt+up") => Ok(Step::Key(Key::AltUp)),
            Some("alt+down") => Ok(Step::Key(Key::AltDown)),
            Some("home") => Ok(Step::Key(Key::Home)),
            Some("end") => Ok(Step::Key(Key::End)),
            _ => bail!(
                "key solo admite \"tab\", \"backtab\", \"enter\", \"space\", \"escape\", \"backspace\", \"up\", \"down\", \"alt+up\", \"alt+down\", \"home\" o \"end\""
            ),
        },
        "type" => match value.as_str() {
            Some(text) if !text.is_empty() && !text.chars().any(char::is_control) => {
                Ok(Step::Type(text.to_owned()))
            }
            Some(_) => bail!("type lleva al menos una letra y ninguna tecla de control"),
            None => bail!("type tiene que ser un texto entre comillas"),
        },
        "dark" => match value.as_bool() {
            Some(dark) => Ok(Step::Dark(dark)),
            None => bail!("dark tiene que ser true o false"),
        },
        "quit" => match value.as_bool() {
            Some(true) => Ok(Step::Quit),
            _ => bail!("quit solo admite true"),
        },
        other => {
            bail!(
                "acción desconocida {other} (usa wait, capture, click, drag, wheel, key, type, views, dark o quit)"
            )
        }
    }
}

fn click(value: &Value) -> Result<Step> {
    let Point { x, y } = point(value, "click")?;
    Ok(Step::Click { x, y })
}

fn drag(value: &Value) -> Result<Step> {
    let Value::Table(table) = value else {
        bail!("drag tiene que ser {{ from = {{ x = …, y = … }}, to = {{ x = …, y = … }} }}");
    };
    if table.keys().any(|key| key != "from" && key != "to") {
        bail!("drag lleva solo from y to");
    }
    let end = |name: &str| match table.get(name) {
        None => bail!("a drag le falta {name}"),
        Some(value) => point(value, &format!("{name} de drag")),
    };
    Ok(Step::Drag {
        from: end("from")?,
        to: end("to")?,
    })
}

/// Un entero de 1 a `max`, o `None`.
fn count(value: &Value, max: u32) -> Option<u32> {
    value
        .as_integer()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=max).contains(n))
}

fn wheel(value: &Value) -> Result<Step> {
    let Value::Table(table) = value else {
        bail!("wheel tiene que ser {{ x = …, y = …, dy = … }}");
    };
    if table
        .keys()
        .any(|key| key != "x" && key != "y" && key != "dy")
    {
        bail!("wheel lleva solo x, y y dy");
    }
    let dy = match table.get("dy") {
        None => bail!("a wheel le falta dy"),
        Some(Value::Integer(n)) => *n as f64,
        Some(Value::Float(n)) => *n,
        Some(_) => f64::NAN,
    };
    // Se valida ya en f32, lo que llega a Slint: un f64 enorme pasa a inf y
    // uno diminuto, a 0.
    let dy = dy as f32;
    if !(dy.is_finite() && dy != 0.0) {
        bail!("dy de wheel tiene que ser un número distinto de 0");
    }
    Ok(Step::Wheel {
        at: Point {
            x: coordinate(table, "x", "wheel")?,
            y: coordinate(table, "y", "wheel")?,
        },
        dy,
    })
}

/// Un punto `{ x, y }`. `what` nombra el punto en los errores: "click" o
/// "from de drag".
fn point(value: &Value, what: &str) -> Result<Point> {
    let Value::Table(table) = value else {
        bail!("{what} tiene que ser {{ x = …, y = … }}");
    };
    if table.keys().any(|key| key != "x" && key != "y") {
        bail!("{what} lleva solo x e y");
    }
    Ok(Point {
        x: coordinate(table, "x", what)?,
        y: coordinate(table, "y", what)?,
    })
}

/// Una coordenada en píxeles lógicos: entero o decimal, de 0 o más.
fn coordinate(table: &Table, name: &str, what: &str) -> Result<f32> {
    let number = match table.get(name) {
        None => bail!("a {what} le falta {name}"),
        Some(Value::Integer(n)) => *n as f64,
        Some(Value::Float(n)) => *n,
        Some(_) => f64::NAN,
    };
    if !(number.is_finite() && number >= 0.0) {
        bail!("{name} de {what} tiene que ser un número de 0 o más");
    }
    Ok(number as f32)
}

/// Un nombre que no sale de la carpeta: a-z, 0-9, - y _, sin vacío.
fn is_capture_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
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

    fn error_of(source: &str) -> String {
        match Script::parse(source) {
            Ok(_) => String::from("(sin error)"),
            Err(error) => format!("{error:#}"),
        }
    }

    fn steps_of(source: &str) -> Vec<Step> {
        match Script::parse(source) {
            Ok(script) => script.steps().to_vec(),
            Err(error) => unreachable!("{error:#}"),
        }
    }

    #[test]
    fn reads_every_action_in_order() {
        let source = r#"
            [[step]]
            wait = "drawn"
            [[step]]
            capture = "01-claro"
            [[step]]
            click = { x = 70, y = 152.5 }
            [[step]]
            dark = true
            [[step]]
            capture = "02_oscuro"
            [[step]]
            dark = false
            [[step]]
            quit = true
        "#;
        assert_eq!(
            steps_of(source),
            vec![
                Step::WaitDrawn,
                Step::Capture("01-claro".into()),
                Step::Click { x: 70.0, y: 152.5 },
                Step::Dark(true),
                Step::Capture("02_oscuro".into()),
                Step::Dark(false),
                Step::Quit,
            ]
        );
    }

    #[test]
    fn quit_is_optional_and_comments_are_fine() {
        let source = "# solo una captura\n[[step]]\ncapture = \"a\" # al tiro\n";
        assert_eq!(steps_of(source), vec![Step::Capture("a".into())]);
    }

    #[test]
    fn click_at_origin_is_valid() {
        let source = "[[step]]\nclick = { x = 0, y = 0 }\n";
        assert_eq!(steps_of(source), vec![Step::Click { x: 0.0, y: 0.0 }]);
    }

    #[test]
    fn missing_file_says_so_in_spanish() {
        let error = Script::load(Path::new(".tmp/no-existe/guion.toml"))
            .err()
            .map(|e| format!("{e:#}"));
        assert_eq!(
            error.as_deref(),
            Some("no existe el guion .tmp/no-existe/guion.toml")
        );
    }

    #[test]
    fn rejects_broken_toml_with_line() {
        assert_eq!(
            error_of("[[step]]\ncapture = \n"),
            "el guion no es TOML válido (línea 2)"
        );
    }

    #[test]
    fn rejects_script_without_steps() {
        assert_eq!(error_of(""), "el guion no tiene pasos");
        assert_eq!(error_of("step = []\n"), "el guion no tiene pasos");
    }

    #[test]
    fn rejects_unknown_top_level_key() {
        assert_eq!(
            error_of("steps = 1\n[[step]]\nquit = true\n"),
            "clave desconocida steps en el guion (usa [[step]])"
        );
    }

    #[test]
    fn rejects_step_that_is_not_a_list_of_tables() {
        assert_eq!(
            error_of("step = 1\n"),
            "step tiene que ser una lista [[step]]"
        );
        assert_eq!(
            error_of("step = [1]\n"),
            "paso 1: tiene que ser una tabla [[step]]"
        );
    }

    #[test]
    fn rejects_unknown_action() {
        let source = "[[step]]\nwait = \"drawn\"\n[[step]]\nscroll = 1\n";
        assert_eq!(
            error_of(source),
            "paso 2: acción desconocida scroll (usa wait, capture, click, drag, wheel, key, type, views, dark o quit)"
        );
    }

    #[test]
    fn reads_drag_and_keys() {
        let source = r#"
            [[step]]
            drag = { from = { x = 252, y = 300.5 }, to = { x = 320, y = 300 } }
            [[step]]
            key = "tab"
            [[step]]
            key = "enter"
            [[step]]
            key = "space"
            [[step]]
            key = "up"
            [[step]]
            key = "down"
            [[step]]
            key = "home"
            [[step]]
            key = "end"
        "#;
        assert_eq!(
            steps_of(source),
            vec![
                Step::Drag {
                    from: Point { x: 252.0, y: 300.5 },
                    to: Point { x: 320.0, y: 300.0 },
                },
                Step::Key(Key::Tab),
                Step::Key(Key::Enter),
                Step::Key(Key::Space),
                Step::Key(Key::Up),
                Step::Key(Key::Down),
                Step::Key(Key::Home),
                Step::Key(Key::End),
            ]
        );
    }

    #[test]
    fn reads_text_and_editing_keys() {
        let source = r#"
            [[step]]
            type = "Mis ideas ñ"
            [[step]]
            key = "escape"
            [[step]]
            key = "backspace"
            [[step]]
            key = "backtab"
        "#;
        assert_eq!(
            steps_of(source),
            vec![
                Step::Type("Mis ideas ñ".into()),
                Step::Key(Key::Escape),
                Step::Key(Key::Backspace),
                Step::Key(Key::Backtab),
            ]
        );
    }

    #[test]
    fn reads_alt_arrows() {
        let source = "[[step]]\nkey = \"alt+up\"\n[[step]]\nkey = \"alt+down\"\n";
        assert_eq!(
            steps_of(source),
            vec![Step::Key(Key::AltUp), Step::Key(Key::AltDown)]
        );
    }

    #[test]
    fn rejects_empty_text_or_control_characters() {
        for value in ["\"\"", "\"a\\nb\"", "\"a\\tb\"", "\"\\u001b\""] {
            let source = format!("[[step]]\ntype = {value}\n");
            assert_eq!(
                error_of(&source),
                "paso 1: type lleva al menos una letra y ninguna tecla de control",
                "valor {value}"
            );
        }
        assert_eq!(
            error_of("[[step]]\ntype = 1\n"),
            "paso 1: type tiene que ser un texto entre comillas"
        );
    }

    #[test]
    fn drag_can_stay_in_place_and_use_dotted_keys() {
        let source = "[[step]]\ndrag.from = { x = 0, y = 0 }\ndrag.to = { x = 0, y = 0 }\n";
        let origin = Point { x: 0.0, y: 0.0 };
        assert_eq!(
            steps_of(source),
            vec![Step::Drag {
                from: origin,
                to: origin
            }]
        );
    }

    #[test]
    fn rejects_drag_with_wrong_shape() {
        assert_eq!(
            error_of("[[step]]\ndrag = 1\n"),
            "paso 1: drag tiene que ser { from = { x = …, y = … }, to = { x = …, y = … } }"
        );
        assert_eq!(
            error_of("[[step]]\ndrag = { from = { x = 1, y = 1 } }\n"),
            "paso 1: a drag le falta to"
        );
        assert_eq!(
            error_of(
                "[[step]]\ndrag = { from = { x = 1, y = 1 }, to = { x = 2, y = 2 }, by = 3 }\n"
            ),
            "paso 1: drag lleva solo from y to"
        );
        assert_eq!(
            error_of("[[step]]\ndrag = { from = 1, to = { x = 2, y = 2 } }\n"),
            "paso 1: from de drag tiene que ser { x = …, y = … }"
        );
        assert_eq!(
            error_of("[[step]]\ndrag = { from = { x = 1 }, to = { x = 2, y = 2 } }\n"),
            "paso 1: a from de drag le falta y"
        );
        assert_eq!(
            error_of("[[step]]\ndrag = { from = { x = 1, y = 1 }, to = { x = -2, y = 2 } }\n"),
            "paso 1: x de to de drag tiene que ser un número de 0 o más"
        );
    }

    #[test]
    fn rejects_unknown_keys() {
        for value in [
            "\"esc\"",
            "\"Tab\"",
            "\"Up\"",
            "\"pageup\"",
            "\"left\"",
            "\"Alt+Up\"",
            "\"alt+left\"",
            "\"alt + up\"",
            "\"\"",
            "1",
            "true",
        ] {
            let source = format!("[[step]]\nkey = {value}\n");
            assert_eq!(
                error_of(&source),
                "paso 1: key solo admite \"tab\", \"backtab\", \"enter\", \"space\", \"escape\", \"backspace\", \"up\", \"down\", \"alt+up\", \"alt+down\", \"home\" o \"end\"",
                "valor {value}"
            );
        }
    }

    #[test]
    fn rejects_empty_step_and_two_actions() {
        assert_eq!(
            error_of("[[step]]\n"),
            "paso 1: un paso lleva una sola acción"
        );
        assert_eq!(
            error_of("[[step]]\ncapture = \"a\"\ndark = true\n"),
            "paso 1: un paso lleva una sola acción"
        );
    }

    #[test]
    fn rejects_click_with_missing_field() {
        assert_eq!(
            error_of("[[step]]\nclick = { x = 1 }\n"),
            "paso 1: a click le falta y"
        );
        assert_eq!(
            error_of("[[step]]\nclick = { y = 1 }\n"),
            "paso 1: a click le falta x"
        );
    }

    #[test]
    fn rejects_click_with_wrong_values() {
        assert_eq!(
            error_of("[[step]]\nclick = { x = \"1\", y = 1 }\n"),
            "paso 1: x de click tiene que ser un número de 0 o más"
        );
        assert_eq!(
            error_of("[[step]]\nclick = { x = 1, y = -2 }\n"),
            "paso 1: y de click tiene que ser un número de 0 o más"
        );
        assert_eq!(
            error_of("[[step]]\nclick = { x = 1, y = 2, z = 3 }\n"),
            "paso 1: click lleva solo x e y"
        );
        assert_eq!(
            error_of("[[step]]\nclick = 1\n"),
            "paso 1: click tiene que ser { x = …, y = … }"
        );
    }

    #[test]
    fn rejects_wrong_value_types() {
        assert_eq!(
            error_of("[[step]]\nwait = \"frame\"\n"),
            "paso 1: wait admite \"drawn\" o un número de ticks de 1 a 100"
        );
        assert_eq!(
            error_of("[[step]]\ndark = \"sí\"\n"),
            "paso 1: dark tiene que ser true o false"
        );
        assert_eq!(
            error_of("[[step]]\nquit = false\n"),
            "paso 1: quit solo admite true"
        );
        assert_eq!(
            error_of("[[step]]\ncapture = 1\n"),
            "paso 1: capture tiene que ser un nombre entre comillas"
        );
    }

    #[test]
    fn rejects_capture_names_that_leave_the_folder() {
        for name in ["../fuera", "a/b", "", "Claro", "a.png", "ñandú"] {
            let source = format!("[[step]]\ncapture = \"{name}\"\n");
            assert_eq!(
                error_of(&source),
                "paso 1: el nombre de la captura solo lleva a-z, 0-9, - y _",
                "nombre {name:?}"
            );
        }
    }

    #[test]
    fn rejects_repeated_capture() {
        let source = "[[step]]\ncapture = \"a\"\n[[step]]\ncapture = \"a\"\n";
        assert_eq!(
            error_of(source),
            "paso 2: la captura a ya existe en el guion"
        );
    }

    #[test]
    fn reads_wheel_views_and_tick_waits() {
        let source = r#"
            [[step]]
            views = 24
            [[step]]
            wheel = { x = 120, y = 300.5, dy = -600 }
            [[step]]
            wheel = { x = 0, y = 0, dy = 2.5 }
            [[step]]
            wait = 8
        "#;
        assert_eq!(
            steps_of(source),
            vec![
                Step::Views(24),
                Step::Wheel {
                    at: Point { x: 120.0, y: 300.5 },
                    dy: -600.0,
                },
                Step::Wheel {
                    at: Point { x: 0.0, y: 0.0 },
                    dy: 2.5,
                },
                Step::WaitTicks(8),
            ]
        );
    }

    #[test]
    fn tick_waits_and_views_accept_their_edges() {
        let source = "[[step]]\nwait = 1\n[[step]]\nwait = 100\n[[step]]\nviews = 1\n[[step]]\nviews = 100\n";
        assert_eq!(
            steps_of(source),
            vec![
                Step::WaitTicks(1),
                Step::WaitTicks(100),
                Step::Views(1),
                Step::Views(100),
            ]
        );
    }

    #[test]
    fn rejects_tick_waits_and_views_out_of_range() {
        for value in ["0", "101", "-1", "2.5", "true"] {
            assert_eq!(
                error_of(&format!("[[step]]\nwait = {value}\n")),
                "paso 1: wait admite \"drawn\" o un número de ticks de 1 a 100",
                "valor {value}"
            );
            assert_eq!(
                error_of(&format!("[[step]]\nviews = {value}\n")),
                "paso 1: views tiene que ser un número de 1 a 100",
                "valor {value}"
            );
        }
    }

    #[test]
    fn rejects_wheel_with_wrong_shape() {
        assert_eq!(
            error_of("[[step]]\nwheel = 1\n"),
            "paso 1: wheel tiene que ser { x = …, y = …, dy = … }"
        );
        assert_eq!(
            error_of("[[step]]\nwheel = { x = 1, y = 1 }\n"),
            "paso 1: a wheel le falta dy"
        );
        assert_eq!(
            error_of("[[step]]\nwheel = { x = 1, dy = 1 }\n"),
            "paso 1: a wheel le falta y"
        );
        assert_eq!(
            error_of("[[step]]\nwheel = { x = 1, y = 1, dy = 1, dx = 2 }\n"),
            "paso 1: wheel lleva solo x, y y dy"
        );
        assert_eq!(
            error_of("[[step]]\nwheel = { x = -1, y = 1, dy = 1 }\n"),
            "paso 1: x de wheel tiene que ser un número de 0 o más"
        );
        // 1e39 no cabe en f32 (llegaría como inf) y 1e-50 llegaría como 0.
        for value in ["0", "0.0", "\"1\"", "nan", "1e39", "-1e39", "1e-50"] {
            assert_eq!(
                error_of(&format!(
                    "[[step]]\nwheel = {{ x = 1, y = 1, dy = {value} }}\n"
                )),
                "paso 1: dy de wheel tiene que ser un número distinto de 0",
                "valor {value}"
            );
        }
    }

    #[test]
    fn rejects_steps_after_quit() {
        let source = "[[step]]\nquit = true\n[[step]]\ncapture = \"a\"\n";
        assert_eq!(
            error_of(source),
            "paso 2: no puede haber pasos después de quit"
        );
    }
}
