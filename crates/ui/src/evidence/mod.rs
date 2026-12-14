//! Guion de evidencia (0008): con `--demo --script GUION.toml`, la app se
//! recorre sola y guarda una captura PNG por paso `capture`. Solo existe con
//! la feature `evidence`, que el release no lleva.

pub mod capture;
pub mod runner;
pub mod script;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use slint::platform::{PointerEventButton, WindowEvent, WindowEventDispatchResult};
use slint::{ComponentHandle, LogicalPosition, SharedString, Timer, TimerMode};

use self::capture::DirSink;
use self::runner::{Image, Progress, Runner, Stage};
use self::script::{Key, Point, Script};
use crate::generated::MainWindow;
use crate::tray;

/// Cada cuánto corre un paso. Entre uno y otro, Slint procesa eventos y
/// redibuja.
const TICK: Duration = Duration::from_millis(50);

/// Movimientos del puntero entre el inicio y el fin de un arrastre.
const DRAG_STEPS: u16 = 4;

/// Abre la frase que imprime el guion al terminar. `scripts/no-evidence.sh`
/// la busca en el binario de release: si está, el release trae la evidencia.
/// Un test ata las dos.
const MARKER: &str = "guion de evidencia";

/// La ventana real detrás de `Stage`.
struct WindowStage {
    window: slint::Weak<MainWindow>,
    tray: tray::Shared,
}

impl WindowStage {
    fn window(&self) -> Result<MainWindow> {
        self.window
            .upgrade()
            .ok_or_else(|| anyhow!("la ventana ya se cerró"))
    }
}

impl Stage for WindowStage {
    fn size(&self) -> Option<(u32, u32)> {
        let window = self.window.upgrade()?;
        let window = window.window();
        let size = window.size();
        (window.is_visible() && size.width > 0 && size.height > 0)
            .then_some((size.width, size.height))
    }

    fn click(&mut self, x: f32, y: f32) -> Result<bool> {
        let window = self.window()?;
        let window = window.window();
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        // El mismo orden que un mouse: llegar, apretar y soltar.
        window.dispatch_event_with_result(WindowEvent::PointerMoved { position })?;
        let pressed =
            window.dispatch_event_with_result(WindowEvent::PointerPressed { position, button })?;
        window.dispatch_event_with_result(WindowEvent::PointerReleased { position, button })?;
        Ok(pressed == WindowEventDispatchResult::Accepted)
    }

    fn drag(&mut self, from: Point, to: Point) -> Result<bool> {
        let window = self.window()?;
        let window = window.window();
        let at = |p: Point| LogicalPosition::new(p.x, p.y);
        let button = PointerEventButton::Left;
        // Como un mouse: llegar, apretar, moverse en pasos y soltar. El borde
        // se mueve con cada paso, igual que con un arrastre real.
        window.dispatch_event_with_result(WindowEvent::PointerMoved { position: at(from) })?;
        let pressed = window.dispatch_event_with_result(WindowEvent::PointerPressed {
            position: at(from),
            button,
        })?;
        for step in 1..=DRAG_STEPS {
            let t = step as f32 / DRAG_STEPS as f32;
            let position = at(Point {
                x: from.x + (to.x - from.x) * t,
                y: from.y + (to.y - from.y) * t,
            });
            window.dispatch_event_with_result(WindowEvent::PointerMoved { position })?;
        }
        window.dispatch_event_with_result(WindowEvent::PointerReleased {
            position: at(to),
            button,
        })?;
        Ok(pressed == WindowEventDispatchResult::Accepted)
    }

    fn wheel(&mut self, at: Point, dy: f32) -> Result<bool> {
        let window = self.window()?;
        let window = window.window();
        let position = LogicalPosition::new(at.x, at.y);
        // Como un mouse: llegar y girar la rueda.
        window.dispatch_event_with_result(WindowEvent::PointerMoved { position })?;
        let taken = window.dispatch_event_with_result(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: dy,
        })?;
        Ok(taken == WindowEventDispatchResult::Accepted)
    }

    fn add_views(&mut self, count: u32) -> Result<()> {
        let window = self.window()?;
        {
            let mut tray = self.tray.borrow_mut();
            for n in 1..=count {
                tray.sidebar
                    .create_view(&format!("Vista {n}"))
                    .map_err(|error| anyhow!("Vista {n}: {}", error.text()))?;
            }
        }
        tray::render(&window, &self.tray.borrow());
        Ok(())
    }

    fn key(&mut self, key: Key) -> Result<()> {
        // Alt con una flecha: como un teclado, Alt se aprieta antes y se
        // suelta después. Slint lleva la cuenta de los modificadores con
        // esos eventos.
        let (alt, key) = match key {
            Key::AltUp => (true, Key::Up),
            Key::AltDown => (true, Key::Down),
            other => (false, other),
        };
        let text: SharedString = match key {
            Key::Tab => slint::platform::Key::Tab.into(),
            Key::Enter => slint::platform::Key::Return.into(),
            Key::Space => " ".into(),
            Key::Up | Key::AltUp => slint::platform::Key::UpArrow.into(),
            Key::Down | Key::AltDown => slint::platform::Key::DownArrow.into(),
            Key::Home => slint::platform::Key::Home.into(),
            Key::End => slint::platform::Key::End.into(),
            Key::Backtab => slint::platform::Key::Backtab.into(),
            Key::Escape => slint::platform::Key::Escape.into(),
            Key::Backspace => slint::platform::Key::Backspace.into(),
        };
        let window = self.window()?;
        let window = window.window();
        let alt_key: SharedString = slint::platform::Key::Alt.into();
        if alt {
            window.dispatch_event_with_result(WindowEvent::KeyPressed {
                text: alt_key.clone(),
            })?;
        }
        window.dispatch_event_with_result(WindowEvent::KeyPressed { text: text.clone() })?;
        window.dispatch_event_with_result(WindowEvent::KeyReleased { text })?;
        if alt {
            window.dispatch_event_with_result(WindowEvent::KeyReleased { text: alt_key })?;
        }
        Ok(())
    }

    fn type_text(&mut self, text: &str) -> Result<()> {
        let window = self.window()?;
        let window = window.window();
        // Una letra por tecla, como un teclado: el campo las suma una a una.
        for letter in text.chars() {
            let text = SharedString::from(letter.encode_utf8(&mut [0; 4]) as &str);
            window.dispatch_event_with_result(WindowEvent::KeyPressed { text: text.clone() })?;
            window.dispatch_event_with_result(WindowEvent::KeyReleased { text })?;
        }
        Ok(())
    }

    fn set_dark(&mut self, dark: bool) {
        if let Some(window) = self.window.upgrade() {
            self.tray.borrow_mut().appearance.set(dark);
            tray::render(&window, &self.tray.borrow());
        }
    }

    fn snapshot(&mut self) -> Result<Image> {
        let buffer = self.window()?.window().take_snapshot()?;
        Ok(Image {
            width: buffer.width(),
            height: buffer.height(),
            rgba: buffer.as_bytes().to_vec(),
        })
    }
}

/// Abre la ventana, corre el guion y la cierra. Las capturas quedan en
/// `capture::DIR`.
pub fn run(window: &MainWindow, tray: tray::Shared, script: &Script) -> Result<()> {
    let mut sink = DirSink::create(capture::DIR)?;
    let mut stage = WindowStage {
        window: window.as_weak(),
        tray,
    };
    let mut runner = Runner::new(script);
    // Lo que dejó el guion al terminar: cuántas capturas o el error.
    let outcome: Rc<RefCell<Option<Result<usize>>>> = Rc::default();

    let timer = Timer::default();
    let done = Rc::clone(&outcome);
    timer.start(TimerMode::Repeated, TICK, move || {
        if done.borrow().is_some() {
            return;
        }
        let result = match runner.tick(&mut stage, &mut sink) {
            Ok(Progress::Running) => return,
            Ok(Progress::Done) => Ok(runner.captures()),
            Err(error) => Err(error),
        };
        *done.borrow_mut() = Some(result);
        if let Err(error) = slint::quit_event_loop() {
            eprintln!("ubight-view: no se pudo cerrar el bucle de eventos: {error}");
        }
    });

    window.show().context("no se pudo abrir la ventana")?;
    slint::run_event_loop().context("la ventana se cerró con un error")?;
    timer.stop();
    window.hide().context("no se pudo cerrar la ventana")?;

    match outcome.take() {
        Some(Ok(captures)) => {
            println!("{MARKER}: {captures} capturas en {}", capture::DIR);
            Ok(())
        }
        Some(Err(error)) => Err(error),
        None => bail!("la ventana se cerró antes de terminar el guion"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El chequeo del release busca la misma marca que imprime el guion. Si
    /// una cambia y la otra no, la guardia queda vacía sin avisar.
    #[test]
    fn release_check_looks_for_the_same_marker() {
        let script = include_str!("../../../../scripts/no-evidence.sh");
        let line = format!("\nmarker=\"{MARKER}\"\n");
        assert!(
            script.contains(&line),
            "scripts/no-evidence.sh no busca la marca {MARKER:?}"
        );
    }
}
