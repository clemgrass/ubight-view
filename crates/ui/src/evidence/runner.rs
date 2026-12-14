//! Recorre los pasos del guion, uno por tick. La ventana y el disco van detrás
//! de `Stage` y `Sink`: así la lógica se prueba sin ventana.

use anyhow::{Context, Result, bail};

use super::script::{Key, Point, Script, Step};

/// Ticks que espera `wait = "drawn"` antes de rendirse. Con ticks de 50 ms
/// son 5 s. Se cuentan ticks y no tiempo, para no depender del reloj.
pub const WAIT_TICKS: u32 = 100;

/// Ticks seguidos con el mismo tamaño para dar la ventana por dibujada.
/// En Hyprland la ventana llega primero a escala 1 y después a la del
/// monitor: con 4 ticks (200 ms) la captura sale con el tamaño final. Es una
/// heurística: Wayland no avisa cuándo terminó de cambiar la escala.
pub const STABLE_TICKS: u32 = 4;

/// Una captura: RGBA de 8 bits, fila por fila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Lo que el guion necesita de la ventana.
pub trait Stage {
    /// El tamaño en píxeles físicos, o `None` si no está visible o no tiene
    /// tamaño.
    fn size(&self) -> Option<(u32, u32)>;
    /// Clic izquierdo en píxeles lógicos. `false` si ningún elemento lo tomó.
    fn click(&mut self, x: f32, y: f32) -> Result<bool>;
    /// Arrastra con el botón izquierdo de `from` a `to`, en píxeles lógicos.
    /// `false` si ningún elemento tomó el botón en `from`.
    fn drag(&mut self, from: Point, to: Point) -> Result<bool>;
    /// Un giro de la rueda en `at`, en píxeles lógicos. `false` si ningún
    /// elemento lo tomó.
    fn wheel(&mut self, at: Point, dy: f32) -> Result<bool>;
    /// Suma `count` vistas, "Vista 1" a "Vista N", y dibuja.
    fn add_views(&mut self, count: u32) -> Result<()>;
    /// Aprieta y suelta una tecla.
    fn key(&mut self, key: Key) -> Result<()>;
    /// Escribe `text` letra por letra, como un teclado.
    fn type_text(&mut self, text: &str) -> Result<()>;
    /// Cambia de modo, como `--dark`.
    fn set_dark(&mut self, dark: bool);
    /// Dibuja la ventana en una imagen.
    fn snapshot(&mut self) -> Result<Image>;
}

/// Dónde quedan las capturas.
pub trait Sink {
    /// Guarda `image` como `name`.
    fn save(&mut self, name: &str, image: &Image) -> Result<()>;
}

/// Cómo quedó el guion después de un tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Quedan pasos.
    Running,
    /// Terminó: se acabaron los pasos o hubo un `quit`.
    Done,
}

/// Recorre un guion.
#[derive(Debug)]
pub struct Runner {
    steps: Vec<Step>,
    next: usize,
    /// Ticks que lleva esperando el `wait` actual.
    waited: u32,
    /// Tamaño del tick anterior y cuántos ticks seguidos lo vio.
    last_size: Option<(u32, u32)>,
    seen: u32,
    captures: usize,
}

impl Runner {
    pub fn new(script: &Script) -> Self {
        Self {
            steps: script.steps().to_vec(),
            next: 0,
            waited: 0,
            last_size: None,
            seen: 0,
            captures: 0,
        }
    }

    /// Cuántas capturas guardó.
    pub fn captures(&self) -> usize {
        self.captures
    }

    /// Ejecuta el paso que toca, o sigue esperando. Un error detiene el
    /// guion.
    pub fn tick(&mut self, stage: &mut dyn Stage, sink: &mut dyn Sink) -> Result<Progress> {
        let Some(step) = self.steps.get(self.next) else {
            return Ok(Progress::Done);
        };
        let n = self.next + 1;
        match step {
            Step::WaitDrawn => {
                let size = stage.size();
                self.seen = match size {
                    Some(_) if size == self.last_size => self.seen + 1,
                    Some(_) => 1,
                    None => 0,
                };
                self.last_size = size;
                if self.seen < STABLE_TICKS {
                    self.waited += 1;
                    if self.waited >= WAIT_TICKS {
                        bail!(
                            "paso {n}: la ventana no terminó de dibujarse en {WAIT_TICKS} intentos"
                        );
                    }
                    return Ok(Progress::Running);
                }
                self.waited = 0;
                self.seen = 0;
                self.last_size = None;
            }
            Step::Capture(name) => {
                let image = stage
                    .snapshot()
                    .with_context(|| format!("paso {n}: no se pudo tomar la captura {name}"))?;
                sink.save(name, &image)
                    .with_context(|| format!("paso {n}: no se pudo guardar la captura {name}"))?;
                self.captures += 1;
            }
            Step::Click { x, y } => {
                if !stage.click(*x, *y).with_context(|| format!("paso {n}"))? {
                    bail!("paso {n}: el clic en ({x}, {y}) no cayó en ningún elemento");
                }
            }
            Step::Drag { from, to } => {
                if !stage
                    .drag(*from, *to)
                    .with_context(|| format!("paso {n}"))?
                {
                    bail!(
                        "paso {n}: el arrastre desde ({}, {}) no cayó en ningún elemento",
                        from.x,
                        from.y
                    );
                }
            }
            Step::Key(key) => stage.key(*key).with_context(|| format!("paso {n}"))?,
            Step::Type(text) => stage.type_text(text).with_context(|| format!("paso {n}"))?,
            Step::Dark(dark) => stage.set_dark(*dark),
            Step::WaitTicks(ticks) => {
                self.waited += 1;
                if self.waited < *ticks {
                    return Ok(Progress::Running);
                }
                self.waited = 0;
            }
            Step::Wheel { at, dy } => {
                if !stage.wheel(*at, *dy).with_context(|| format!("paso {n}"))? {
                    bail!("paso {n}: la rueda en ({}, {}) no movió nada", at.x, at.y);
                }
            }
            Step::Views(count) => stage
                .add_views(*count)
                .with_context(|| format!("paso {n}"))?,
            Step::Quit => {
                self.next = self.steps.len();
                return Ok(Progress::Done);
            }
        }
        self.next += 1;
        Ok(if self.next == self.steps.len() {
            Progress::Done
        } else {
            Progress::Running
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tamaño de la ventana falsa en el tick N (desde 0).
    type SizeAt = fn(u32) -> Option<(u32, u32)>;

    /// Ventana falsa: anota lo que le piden.
    struct FakeStage {
        size_at: SizeAt,
        checks: u32,
        hits: bool,
        snapshot_fails: bool,
        key_fails: bool,
        log: Vec<String>,
    }

    impl FakeStage {
        fn new() -> Self {
            Self {
                size_at: |_| Some((900, 600)),
                checks: 0,
                hits: true,
                snapshot_fails: false,
                key_fails: false,
                log: Vec::new(),
            }
        }
    }

    impl Stage for FakeStage {
        fn size(&self) -> Option<(u32, u32)> {
            (self.size_at)(self.checks)
        }
        fn click(&mut self, x: f32, y: f32) -> Result<bool> {
            self.log.push(format!("click {x} {y}"));
            Ok(self.hits)
        }
        fn drag(&mut self, from: Point, to: Point) -> Result<bool> {
            self.log
                .push(format!("drag {} {} {} {}", from.x, from.y, to.x, to.y));
            Ok(self.hits)
        }
        fn wheel(&mut self, at: Point, dy: f32) -> Result<bool> {
            self.log.push(format!("wheel {} {} {dy}", at.x, at.y));
            Ok(self.hits)
        }
        fn add_views(&mut self, count: u32) -> Result<()> {
            if self.key_fails {
                bail!("nombre repetido");
            }
            self.log.push(format!("views {count}"));
            Ok(())
        }
        fn key(&mut self, key: Key) -> Result<()> {
            if self.key_fails {
                bail!("sin foco");
            }
            self.log.push(format!("key {key:?}"));
            Ok(())
        }
        fn type_text(&mut self, text: &str) -> Result<()> {
            if self.key_fails {
                bail!("sin foco");
            }
            self.log.push(format!("type {text}"));
            Ok(())
        }
        fn set_dark(&mut self, dark: bool) {
            self.log.push(format!("dark {dark}"));
        }
        fn snapshot(&mut self) -> Result<Image> {
            if self.snapshot_fails {
                bail!("ventana sin tamaño");
            }
            self.log.push(String::from("snapshot"));
            Ok(Image {
                width: 1,
                height: 1,
                rgba: vec![1, 2, 3, 255],
            })
        }
    }

    /// Disco falso: guarda los nombres.
    #[derive(Default)]
    struct FakeSink {
        fails: bool,
        saved: Vec<String>,
    }

    impl Sink for FakeSink {
        fn save(&mut self, name: &str, image: &Image) -> Result<()> {
            if self.fails {
                bail!("disco lleno");
            }
            assert_eq!(image.rgba, vec![1, 2, 3, 255]);
            self.saved.push(name.to_owned());
            Ok(())
        }
    }

    fn script(source: &str) -> Script {
        Script::parse(source).unwrap_or_else(|e| unreachable!("{e:#}"))
    }

    /// Corre hasta terminar o fallar, con un tope de ticks. En cada tick la
    /// ventana falsa cuenta una revisión más.
    fn run(runner: &mut Runner, stage: &mut FakeStage, sink: &mut FakeSink) -> Result<u32> {
        for tick in 1..=1000 {
            if runner.tick(stage, sink)? == Progress::Done {
                return Ok(tick);
            }
            stage.checks += 1;
        }
        unreachable!("el guion no terminó en 1000 ticks")
    }

    fn error_of(source: &str, stage: &mut FakeStage, sink: &mut FakeSink) -> String {
        let mut runner = Runner::new(&script(source));
        match run(&mut runner, stage, sink) {
            Ok(_) => String::from("(sin error)"),
            Err(error) => format!("{error:#}"),
        }
    }

    const FULL: &str = r#"
        [[step]]
        wait = "drawn"
        [[step]]
        capture = "01-claro"
        [[step]]
        click = { x = 70, y = 152 }
        [[step]]
        dark = true
        [[step]]
        capture = "02-oscuro"
    "#;

    #[test]
    fn runs_steps_in_order_and_saves_captures() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let mut runner = Runner::new(&script(FULL));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(
            ticks,
            STABLE_TICKS + 4,
            "la espera y después un paso por tick"
        );
        assert_eq!(
            stage.log,
            vec!["snapshot", "click 70 152", "dark true", "snapshot"]
        );
        assert_eq!(sink.saved, vec!["01-claro", "02-oscuro"]);
        assert_eq!(runner.captures(), 2);
    }

    #[test]
    fn waits_until_the_size_stops_changing() {
        // Sin ventana, después a escala 1 y al final a escala 2: así llegó la
        // ventana real en Hyprland.
        let mut stage = FakeStage::new();
        stage.size_at = |tick| match tick {
            0 | 1 => None,
            2 | 3 => Some((800, 437)),
            _ => Some((1600, 874)),
        };
        let mut sink = FakeSink::default();
        let mut runner = Runner::new(&script(
            "[[step]]\nwait = \"drawn\"\n[[step]]\ncapture = \"a\"\n",
        ));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(
            ticks,
            4 + STABLE_TICKS + 1,
            "la captura va después del tamaño final"
        );
        assert_eq!(sink.saved, vec!["a"]);
    }

    #[test]
    fn wait_gives_up_after_the_limit() {
        const WAIT: &str = "[[step]]\nwait = \"drawn\"\n";
        // Quieta justo en el último intento.
        let mut stage = FakeStage::new();
        stage.size_at = |tick| (tick >= WAIT_TICKS - STABLE_TICKS).then_some((900, 600));
        assert_eq!(
            error_of(WAIT, &mut stage, &mut FakeSink::default()),
            "(sin error)"
        );
        // Un intento tarde.
        let mut stage = FakeStage::new();
        stage.size_at = |tick| (tick > WAIT_TICKS - STABLE_TICKS).then_some((900, 600));
        assert_eq!(
            error_of(WAIT, &mut stage, &mut FakeSink::default()),
            "paso 1: la ventana no terminó de dibujarse en 100 intentos"
        );
        // Nunca queda quieta.
        let mut stage = FakeStage::new();
        stage.size_at = |tick| Some((900 + tick % 2, 600));
        assert_eq!(
            error_of(WAIT, &mut stage, &mut FakeSink::default()),
            "paso 1: la ventana no terminó de dibujarse en 100 intentos"
        );
    }

    #[test]
    fn quit_stops_right_there() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let mut runner = Runner::new(&script("[[step]]\ndark = true\n[[step]]\nquit = true\n"));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(ticks, 2);
        assert_eq!(stage.log, vec!["dark true"]);
    }

    #[test]
    fn click_on_nothing_is_an_error() {
        let mut stage = FakeStage::new();
        stage.hits = false;
        let source = "[[step]]\ncapture = \"a\"\n[[step]]\nclick = { x = 10, y = 12.5 }\n[[step]]\ncapture = \"b\"\n";
        let mut sink = FakeSink::default();
        assert_eq!(
            error_of(source, &mut stage, &mut sink),
            "paso 2: el clic en (10, 12.5) no cayó en ningún elemento"
        );
        assert_eq!(sink.saved, vec!["a"], "se detiene en el paso que falla");
    }

    #[test]
    fn snapshot_and_save_errors_name_the_step() {
        let mut stage = FakeStage::new();
        stage.snapshot_fails = true;
        assert_eq!(
            error_of(
                "[[step]]\ncapture = \"a\"\n",
                &mut stage,
                &mut FakeSink::default()
            ),
            "paso 1: no se pudo tomar la captura a: ventana sin tamaño"
        );
        let mut sink = FakeSink {
            fails: true,
            ..FakeSink::default()
        };
        assert_eq!(
            error_of(
                "[[step]]\ncapture = \"a\"\n",
                &mut FakeStage::new(),
                &mut sink
            ),
            "paso 1: no se pudo guardar la captura a: disco lleno"
        );
    }

    #[test]
    fn drag_and_keys_reach_the_window_in_order() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let source = r#"
            [[step]]
            drag = { from = { x = 252, y = 300 }, to = { x = 320.5, y = 290 } }
            [[step]]
            key = "tab"
            [[step]]
            key = "enter"
            [[step]]
            key = "space"
            [[step]]
            key = "down"
            [[step]]
            key = "end"
            [[step]]
            key = "home"
            [[step]]
            key = "up"
        "#;
        let mut runner = Runner::new(&script(source));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(ticks, 8, "un paso por tick");
        assert_eq!(
            stage.log,
            vec![
                "drag 252 300 320.5 290",
                "key Tab",
                "key Enter",
                "key Space",
                "key Down",
                "key End",
                "key Home",
                "key Up"
            ]
        );
    }

    #[test]
    fn text_and_editing_keys_reach_the_window_in_order() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let source = r#"
            [[step]]
            type = "Consolas"
            [[step]]
            key = "backspace"
            [[step]]
            key = "escape"
            [[step]]
            key = "backtab"
        "#;
        let mut runner = Runner::new(&script(source));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(ticks, 4, "un paso por tick");
        assert_eq!(
            stage.log,
            vec![
                "type Consolas",
                "key Backspace",
                "key Escape",
                "key Backtab"
            ]
        );
    }

    #[test]
    fn alt_arrows_reach_the_window_in_order() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let source =
            "[[step]]\nkey = \"alt+up\"\n[[step]]\nkey = \"down\"\n[[step]]\nkey = \"alt+down\"\n";
        let mut runner = Runner::new(&script(source));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(ticks, 3, "un paso por tick");
        assert_eq!(stage.log, vec!["key AltUp", "key Down", "key AltDown"]);
    }

    #[test]
    fn type_error_names_the_step() {
        let mut stage = FakeStage::new();
        stage.key_fails = true;
        assert_eq!(
            error_of(
                "[[step]]\ntype = \"a\"\n",
                &mut stage,
                &mut FakeSink::default()
            ),
            "paso 1: sin foco"
        );
    }

    #[test]
    fn drag_on_nothing_is_an_error() {
        let mut stage = FakeStage::new();
        stage.hits = false;
        let source = "[[step]]\ndrag = { from = { x = 1, y = 2 }, to = { x = 3, y = 4 } }\n[[step]]\ncapture = \"a\"\n";
        let mut sink = FakeSink::default();
        assert_eq!(
            error_of(source, &mut stage, &mut sink),
            "paso 1: el arrastre desde (1, 2) no cayó en ningún elemento"
        );
        assert_eq!(sink.saved, Vec::<String>::new());
    }

    #[test]
    fn wheel_and_views_reach_the_window_in_order() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let source = r#"
            [[step]]
            views = 24
            [[step]]
            wheel = { x = 120, y = 300, dy = -600.5 }
            [[step]]
            key = "tab"
        "#;
        let mut runner = Runner::new(&script(source));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(ticks, 3, "un paso por tick");
        assert_eq!(
            stage.log,
            vec!["views 24", "wheel 120 300 -600.5", "key Tab"]
        );
    }

    #[test]
    fn tick_wait_lets_that_many_ticks_go_by() {
        let (mut stage, mut sink) = (FakeStage::new(), FakeSink::default());
        let source = "[[step]]\ncapture = \"a\"\n[[step]]\nwait = 5\n[[step]]\ncapture = \"b\"\n[[step]]\nwait = 1\n[[step]]\ncapture = \"c\"\n";
        let mut runner = Runner::new(&script(source));
        let ticks =
            run(&mut runner, &mut stage, &mut sink).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(ticks, 1 + 5 + 1 + 1 + 1, "cada espera ocupa sus ticks");
        assert_eq!(sink.saved, vec!["a", "b", "c"]);
    }

    #[test]
    fn wheel_on_nothing_is_an_error() {
        let mut stage = FakeStage::new();
        stage.hits = false;
        let source =
            "[[step]]\nwheel = { x = 10, y = 12.5, dy = -120 }\n[[step]]\ncapture = \"a\"\n";
        let mut sink = FakeSink::default();
        assert_eq!(
            error_of(source, &mut stage, &mut sink),
            "paso 1: la rueda en (10, 12.5) no movió nada"
        );
        assert_eq!(sink.saved, Vec::<String>::new());
    }

    #[test]
    fn views_error_names_the_step() {
        let mut stage = FakeStage::new();
        stage.key_fails = true;
        assert_eq!(
            error_of(
                "[[step]]\nviews = 2\n",
                &mut stage,
                &mut FakeSink::default()
            ),
            "paso 1: nombre repetido"
        );
    }

    #[test]
    fn key_error_names_the_step() {
        let mut stage = FakeStage::new();
        stage.key_fails = true;
        assert_eq!(
            error_of(
                "[[step]]\nkey = \"enter\"\n",
                &mut stage,
                &mut FakeSink::default()
            ),
            "paso 1: sin foco"
        );
    }
}
