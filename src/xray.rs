use crate::docx_io::save_docx;
use crate::i18n::Lang;
use crate::model::DocumentState;
use crate::pdf_io::export_pdf;
use eframe::egui::{self, Color32, RichText};

pub fn draw_xray_window(
    ctx: &egui::Context,
    open: &mut bool,
    doc: &mut DocumentState,
    status: &mut String,
    lang: Lang,
) {
    if !*open {
        return;
    }
    let mut still_open = *open;
    egui::Window::new(lang.xray_win_title())
        .open(&mut still_open)
        .resizable(false)
        .default_width(510.0)
        .show(ctx, |ui| {
            let cnt = doc.xray.findings_count();
            if cnt == 0 && doc.xray.notes.is_empty() {
                ui.label(RichText::new(lang.xray_clean_hdr()).color(Color32::from_rgb(22, 163, 74)).size(15.0).strong());
            } else {
                ui.label(RichText::new(lang.xray_dirty_hdr()).color(Color32::from_rgb(217, 119, 6)).size(15.0).strong());
            }
            ui.add_space(6.0);
            ui.separator();
            let pcs = |n: usize| match lang {
                Lang::En => format!("{n}"),
                Lang::Ru => format!("{n} шт."),
            };
            egui::Grid::new("xray_grid").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.label(RichText::new(lang.pick("Source format:", "Исходный формат:")).size(14.0));
                ui.label(RichText::new(if doc.xray.source_format.is_empty() { "MTK" } else { &doc.xray.source_format }).size(14.0).strong());
                ui.end_row();
                if !doc.xray.author.is_empty() {
                    ui.label(RichText::new(lang.pick("Author (Creator):", "Автор (Creator):")).size(14.0));
                    ui.label(RichText::new(&doc.xray.author).size(14.0).color(Color32::from_rgb(185, 28, 28)));
                    ui.end_row();
                }
                if !doc.xray.company.is_empty() {
                    ui.label(RichText::new(lang.pick("Organization:", "Организация:")).size(14.0));
                    ui.label(RichText::new(&doc.xray.company).size(14.0).color(Color32::from_rgb(185, 28, 28)));
                    ui.end_row();
                }
                if !doc.xray.generator_app.is_empty() {
                    ui.label(RichText::new(lang.pick("Created in:", "Создано в программе:")).size(14.0));
                    ui.label(RichText::new(&doc.xray.generator_app).size(14.0));
                    ui.end_row();
                }
                if doc.xray.stripped_macros > 0 {
                    ui.label(RichText::new(lang.pick("Neutralized macros (VBA/ActiveX):", "Обезврежено макросов (VBA/ActiveX):")).size(14.0));
                    ui.label(RichText::new(pcs(doc.xray.stripped_macros)).size(14.0).color(Color32::from_rgb(185, 28, 28)));
                    ui.end_row();
                }
                if doc.xray.hidden_text_runs > 0 {
                    ui.label(RichText::new(lang.pick("Hidden / invisible text:", "Скрытый / невидимый текст:")).size(14.0));
                    ui.label(RichText::new(pcs(doc.xray.hidden_text_runs)).size(14.0).color(Color32::from_rgb(185, 28, 28)));
                    ui.end_row();
                }
                if doc.xray.tracked_changes > 0 {
                    ui.label(RichText::new(lang.pick("Tracked changes:", "Непринятые правки:")).size(14.0));
                    ui.label(RichText::new(pcs(doc.xray.tracked_changes)).size(14.0).color(Color32::from_rgb(217, 119, 6)));
                    ui.end_row();
                }
                if doc.xray.comments_count > 0 {
                    ui.label(RichText::new(lang.pick("Reviewer comments:", "Комментарии рецензентов:")).size(14.0));
                    ui.label(RichText::new(pcs(doc.xray.comments_count)).size(14.0).color(Color32::from_rgb(217, 119, 6)));
                    ui.end_row();
                }
                if doc.xray.external_links > 0 {
                    ui.label(RichText::new(lang.pick("External links:", "Внешние ссылки:")).size(14.0));
                    ui.label(RichText::new(pcs(doc.xray.external_links)).size(14.0));
                    ui.end_row();
                }
                if doc.xray.pdf_scripts_or_embeds > 0 {
                    ui.label(RichText::new(lang.pick("PDF scripts / attachments:", "Скрипты / вложения PDF:")).size(14.0));
                    ui.label(RichText::new(pcs(doc.xray.pdf_scripts_or_embeds)).size(14.0).color(Color32::from_rgb(185, 28, 28)));
                    ui.end_row();
                }
            });
            for n in &doc.xray.notes {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("• {n}")).size(14.0).color(Color32::from_rgb(75, 86, 106)));
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new(lang.pick("Exporting creates a clean file without macros, author metadata, comments, or hidden layers:", "При экспорте формируется чистый файл без макросов, метаданных автора, комментариев и скрытых слоёв:")).size(14.0));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(RichText::new(lang.btn_sanitize_docx()).size(14.0).strong()).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter(lang.pick("Clean DOCX", "Безопасный DOCX"), &["docx"]).set_file_name("sanitized.docx").save_file() {
                        if let Err(e) = save_docx(doc, &p) { *status = format!("Error: {e}"); } else { doc.xray.clear_metadata(); *status = format!("{}: {}", lang.saved_ok(), p.display()); }
                    }
                }
                if ui.button(RichText::new(lang.btn_sanitize_pdf()).size(14.0).strong()).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter(lang.pick("Clean PDF", "Чистый PDF"), &["pdf"]).set_file_name("sanitized.pdf").save_file() {
                        if let Err(e) = export_pdf(doc, &p) { *status = format!("Error: {e}"); } else { doc.xray.clear_metadata(); *status = format!("{}: {}", lang.saved_ok(), p.display()); }
                    }
                }
            });
        });
    *open = still_open;
}
