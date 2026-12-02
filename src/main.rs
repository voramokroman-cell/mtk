#![windows_subsystem = "windows"]
mod artist;
mod clipboard;
mod docx_io;
mod fonts;
mod gost;
mod home_hub;
mod import_io;
mod io_guard;
mod io_mtk;
mod panels;
mod launcher;
mod model;
mod mtk_layout;
mod pdf_io;
mod raster_ops;
mod toolbar;
mod xray;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Mtk — Document & Redaction Suite")
            .with_inner_size([1180.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MTK",
        opts,
        Box::new(|cc| Ok(Box::new(launcher::MtkApp::new(cc)))),
    )
}
