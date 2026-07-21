// Point d'entrée : lance la fenêtre native (eframe/egui).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod pdf_edit;
mod pdf_render;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Editeur PDF",
        native_options,
        Box::new(|_cc| Box::new(app::PdfEditorApp::default())),
    )
}
