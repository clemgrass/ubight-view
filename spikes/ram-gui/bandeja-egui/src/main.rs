//! Bandeja mínima en egui para la prueba de RAM (0001): panel redimensionable,
//! carpeta plegable y barra de bloques.

use eframe::egui;

const BLOCKS: usize = 10;
const DONE: usize = 6;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("bandeja-egui")
            .with_inner_size([900.0, 600.0]),
        #[cfg(feature = "glow")]
        renderer: eframe::Renderer::Glow,
        #[cfg(feature = "wgpu")]
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native("bandeja-egui", options, Box::new(|_| Ok(Box::new(Tray))))
}

struct Tray;

impl eframe::App for Tray {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("repos")
            .resizable(true)
            .default_size(240.0)
            .show(ui, |ui| {
                egui::CollapsingHeader::new("Carpeta")
                    .default_open(true)
                    .show(ui, |ui| {
                        for name in ["repo-uno", "repo-dos", "repo-tres"] {
                            ui.label(name);
                        }
                    });
            });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Milestone de prueba");
            ui.horizontal(|ui| {
                for i in 0..BLOCKS {
                    let color = if i < DONE {
                        egui::Color32::from_rgb(63, 185, 80)
                    } else {
                        egui::Color32::from_rgb(48, 54, 61)
                    };
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(24.0, 16.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, color);
                }
            });
        });
    }
}
