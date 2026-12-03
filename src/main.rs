#![allow(float_literal_f32_fallback)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod artist_v2;
mod clipboard;
mod docx_io;
mod fonts;
mod gost;
mod home_hub;
mod i18n;
mod import_io;
mod io_guard;
mod io_mtk;
mod launcher;
mod model;
mod mtk_layout;
mod panels;
mod pdf_io;
mod pdf_v2;
mod raster_ops;
mod toolbar;
mod xray;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let cli_path = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Mtk - Document & Redaction Suite")
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([860.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Mtk",
        opts,
        Box::new(move |cc| {
            fonts::install_fonts(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(launcher::MtkApp::new(cli_path)))
        }),
    )
}
