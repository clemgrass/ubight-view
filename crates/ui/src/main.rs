//! Binario de ubight-view: el único crate con el framework de GUI.

mod args;
mod browser;
#[cfg(feature = "evidence")]
mod evidence;
mod summary;
mod theme;
mod tray;

use std::process::ExitCode;

use anyhow::{Context, Result};
use app::sidebar::Sidebar;
use app::start::Paths;
use slint::{Color, ComponentHandle};

use crate::args::Args;
use crate::theme::{Colors, Rgb};

/// El código que slint-build genera desde `ui/main.slint`.
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "código generado por slint-build, no escrito a mano"
)]
mod generated {
    slint::include_modules!();
}

use generated::{MainWindow, Theme};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ubight-view: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let args = Args::parse(std::env::args_os().skip(1))?;
    // El guion se valida antes de abrir la ventana: un error sale al tiro.
    #[cfg(feature = "evidence")]
    let script = args
        .script
        .as_deref()
        .map(evidence::script::Script::load)
        .transpose()?;
    let palette = theme::Theme::parse(theme::SALVIA).context("el tema salvia no es válido")?;

    let window = MainWindow::new().context("no se pudo abrir la ventana")?;
    // En demo no se piden ni las rutas: no se lee ni se escribe la config,
    // la caché ni el estado. Sin demo, la config da vistas, bots, pestañas y
    // modo (#32), y la caché, los datos de la última vez (#33).
    let start = app::start::open(args.demo, Paths::user, summary::system_now());
    if !args.demo
        && let Some(notice) = &start.notice
    {
        eprintln!("ubight-view: {notice}");
    }
    // El resumen lo dibuja `tray::render`, con el aviso de la config (#34).
    let summary = (!args.demo).then_some(summary::Summary {
        cached_at: start.cached_at,
        now: start.context.now,
    });
    // `--dark` gana sobre la config al abrir y no guarda nada. El botón de
    // modo sí guarda, también con `--dark` (#34).
    let dark = if args.dark { Some(true) } else { start.dark };
    // El sistema se lee de nuevo cuando responde el portal: system-dark-changed.
    let tray = tray::Tray::new(
        Sidebar::new(start.views),
        start.tabs,
        start.snapshot,
        start.context,
        palette,
        // En demo, app nunca llama al lanzador: el botón deja un aviso.
        app::browser::Browser::new(Box::new(browser::XdgOpen::default()), args.demo),
        dark,
        window.get_system_dark(),
        // En demo guarda solo en memoria: nunca toca la config del usuario.
        start.settings,
        // El orden y lo archivado (#35). En demo, también solo en memoria.
        start.arrangement,
        start.state,
        // El reloj al archivar: el del demo fijo, así la nota no cambia.
        if args.demo {
            app::demo::now
        } else {
            summary::system_now
        },
        summary,
    );
    let tray = tray::connect(&window, tray);
    #[cfg(feature = "evidence")]
    if let Some(script) = script {
        return evidence::run(&window, tray, &script);
    }
    #[cfg(not(feature = "evidence"))]
    let _ = tray;
    window.run().context("la ventana se cerró con un error")?;
    Ok(())
}

/// Llena el global `Theme` de Slint con los colores de un modo.
///
/// Desarma `Colors` sin `..`: si se suma un color al tema y falta aquí, no
/// compila.
fn apply_colors(global: &Theme<'_>, colors: &Colors) {
    let Colors {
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
    } = *colors;
    let c = |rgb: Rgb| Color::from_rgb_u8(rgb.r, rgb.g, rgb.b);
    global.set_bg0(c(bg0));
    global.set_bg1(c(bg1));
    global.set_bg2(c(bg2));
    global.set_line(c(line));
    global.set_hover(c(hover));
    global.set_sel(c(sel));
    global.set_active(c(active));
    global.set_accent_bg(c(accent_bg));
    global.set_text(c(text));
    global.set_strong(c(strong));
    global.set_text2(c(text2));
    global.set_muted(c(muted));
    global.set_faint(c(faint));
    global.set_accent(c(accent));
    global.set_accent_text(c(accent_text));
    global.set_block_open(c(block_open));
    global.set_track(c(track));
    global.set_warn(c(warn));
    global.set_warn_bg(c(warn_bg));
    global.set_good(c(good));
    global.set_bad(c(bad));
    global.set_btn(c(btn));
    global.set_btn_text(c(btn_text));
}
