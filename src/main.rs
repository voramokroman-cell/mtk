#![windows_subsystem = "windows"]
mod artist;
mod clipboard;
mod fonts;
mod gost;
mod home_hub;
mod io_guard;
mod io_mtk;
mod launcher;
mod model;
mod mtk_layout;
mod pdf_io;
mod toolbar;
fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("\u{041C}\u{0422}\u{041A}")
            .with_inner_size([1180.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MTK",
        opts,
        Box::new(|cc| Ok(Box::new(launcher::MtkApp::new(cc)))),
    )
}
