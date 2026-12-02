use crate::io_guard::save_any;
use crate::model::DocumentState;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};

pub fn draw_xray_window(
    ctx: &egui::Context,
    doc: &mut DocumentState,
    open: &mut bool,
    status_msg: &mut String,
) {
    if !*open {
        return;
    }
    let mut is_open = *open;
    egui::Window::new("Document X-Ray & Sanitization")
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let count = doc.xray.findings_count();
            let (badge_bg, badge_fg, header_txt) = if count == 0 {
                (
                    Color32::from_rgb(232, 248, 240),
                    Color32::from_rgb(15, 125, 75),
                    "Document is clean — no hidden traces or metadata detected",
                )
            } else {
                (
                    Color32::from_rgb(255, 244, 224),
                    Color32::from_rgb(185, 95, 10),
                    "Hidden data and editing traces detected",
                )
            };
            egui::Frame::new()
                .fill(badge_bg)
                .stroke(Stroke::new(1.0_f32, badge_fg))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.label(RichText::new(header_txt).strong().color(badge_fg));
                });
            ui.add_space(10.0);
            egui::Grid::new("xray_grid")
                .num_columns(2)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    let src = if doc.xray.source_format.is_empty() {
                        "New Document"
                    } else {
                        &doc.xray.source_format
                    };
                    ui.label(RichText::new("Source:").color(Color32::GRAY));
                    ui.label(src);
                    ui.end_row();

                    if !doc.xray.author.is_empty() {
                        ui.label(RichText::new("Metadata Author:").color(Color32::GRAY));
                        ui.label(RichText::new(&doc.xray.author).strong());
                        ui.end_row();
                    }
                    if !doc.xray.company.is_empty() {
                        ui.label(RichText::new("Company:").color(Color32::GRAY));
                        ui.label(&doc.xray.company);
                        ui.end_row();
                    }
                    if !doc.xray.generator_app.is_empty() {
                        ui.label(RichText::new("Generator App:").color(Color32::GRAY));
                        ui.label(&doc.xray.generator_app);
                        ui.end_row();
                    }
                    if doc.xray.stripped_macros > 0 {
                        ui.label(RichText::new("Macros stripped:").color(Color32::GRAY));
                        ui.label(
                            RichText::new(format!(
                                "{} (stripped on load)",
                                doc.xray.stripped_macros
                            ))
                            .color(Color32::from_rgb(190, 45, 45)),
                        );
                        ui.end_row();
                    }
                    if doc.xray.hidden_text_runs > 0 {
                        ui.label(RichText::new("Hidden text (vanish):").color(Color32::GRAY));
                        ui.label(format!(
                            "{} runs (excluded on export)",
                            doc.xray.hidden_text_runs
                        ));
                        ui.end_row();
                    }
                    if doc.xray.tracked_changes > 0 {
                        ui.label(RichText::new("Tracked changes (ins/del):").color(Color32::GRAY));
                        ui.label(format!("{} marks", doc.xray.tracked_changes));
                        ui.end_row();
                    }
                    if doc.xray.comments_count > 0 {
                        ui.label(RichText::new("Hidden comments:").color(Color32::GRAY));
                        ui.label(format!("{} шт.", doc.xray.comments_count));
                        ui.end_row();
                    }
                    if doc.xray.external_links > 0 {
                        ui.label(RichText::new("External tracking links:").color(Color32::GRAY));
                        ui.label(format!("{} шт.", doc.xray.external_links));
                        ui.end_row();
                    }
                    if doc.xray.pdf_scripts_or_embeds > 0 {
                        ui.label(RichText::new("PDF scripts / attachments:").color(Color32::GRAY));
                        ui.label(format!("{} шт.", doc.xray.pdf_scripts_or_embeds));
                        ui.end_row();
                    }
                });
            if !doc.xray.notes.is_empty() {
                ui.add_space(6.0);
                for n in &doc.xray.notes {
                    ui.label(
                        RichText::new(format!("• {n}"))
                            .size(12.0)
                            .color(Color32::from_rgb(80, 90, 105)),
                    );
                }
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Sanitize & Save DOCX...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Безопасный DOCX", &["docx"])
                        .set_file_name("Clean_Document.docx")
                        .save_file()
                    {
                        match save_any(doc, &p) {
                            Ok(_) => {
                                doc.xray.clear_metadata();
                                doc.undo_stack.clear();
                                *status_msg = format!("Сохранена очищенная копия: {}", p.display());
                            }
                            Err(e) => *status_msg = format!("Ошибка сохранения: {e}"),
                        }
                    }
                }
                if ui.button("Sanitize & Save PDF...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Чистый PDF", &["pdf"])
                        .set_file_name("Clean_Document.pdf")
                        .save_file()
                    {
                        match save_any(doc, &p) {
                            Ok(_) => {
                                doc.xray.clear_metadata();
                                doc.undo_stack.clear();
                                *status_msg = format!("Сохранена очищенная PDF-копия: {}", p.display());
                            }
                            Err(e) => *status_msg = format!("Ошибка сохранения: {e}"),
                        }
                    }
                }
            });
        });
    *open = is_open;
}
