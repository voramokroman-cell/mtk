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
        .default_width(450.0)
        .show(ctx, |ui| {
            let cnt = doc.xray.findings_count();
            if cnt == 0 && doc.xray.notes.is_empty() {
                ui.colored_label(Color32::from_rgb(22, 163, 74), lang.xray_clean_hdr());
            } else {
                ui.colored_label(Color32::from_rgb(217, 119, 6), lang.xray_dirty_hdr());
            }
            ui.add_space(6.0);
            ui.separator();
            let pcs = |n: usize| match lang {
                Lang::En => format!("{n}"),
                Lang::Ru => format!("{n} шт."),
            };
            egui::Grid::new("xray_grid").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                ui.label(lang.pick("Source format:", "Исходный формат:"));
                ui.strong(if doc.xray.source_format.is_empty() { "MTK" } else { &doc.xray.source_format });
                ui.end_row();
                if !doc.xray.author.is_empty() {
                    ui.label(lang.pick("Author (Creator):", "Автор (Creator):"));
                    ui.colored_label(Color32::from_rgb(185, 28, 28), &doc.xray.author);
                    ui.end_row();
                }
                if !doc.xray.company.is_empty() {
                    ui.label(lang.pick("Organization:", "Организация:"));
                    ui.colored_label(Color32::from_rgb(185, 28, 28), &doc.xray.company);
                    ui.end_row();
                }
                if !doc.xray.generator_app.is_empty() {
                    ui.label(lang.pick("Created in:", "Создано в программе:"));
                    ui.label(&doc.xray.generator_app);
                    ui.end_row();
                }
                if doc.xray.stripped_macros > 0 {
                    ui.label(lang.pick("Neutralized macros (VBA/ActiveX):", "Обезврежено макросов (VBA/ActiveX):"));
                    ui.colored_label(Color32::from_rgb(185, 28, 28), pcs(doc.xray.stripped_macros));
                    ui.end_row();
                }
                if doc.xray.hidden_text_runs > 0 {
                    ui.label(lang.pick("Hidden / invisible text:", "Скрытый / невидимый текст:"));
                    ui.colored_label(Color32::from_rgb(185, 28, 28), pcs(doc.xray.hidden_text_runs));
                    ui.end_row();
                }
                if doc.xray.tracked_changes > 0 {
                    ui.label(lang.pick("Tracked changes:", "Непринятые правки (Tracked Changes):"));
                    ui.colored_label(Color32::from_rgb(217, 119, 6), pcs(doc.xray.tracked_changes));
                    ui.end_row();
                }
                if doc.xray.comments_count > 0 {
                    ui.label(lang.pick("Reviewer comments:", "Скрытые комментарии рецензентов:"));
                    ui.colored_label(Color32::from_rgb(217, 119, 6), pcs(doc.xray.comments_count));
                    ui.end_row();
                }
                if doc.xray.external_links > 0 {
                    ui.label(lang.pick("External links:", "Внешние ссылки:"));
                    ui.label(pcs(doc.xray.external_links));
                    ui.end_row();
                }
                if doc.xray.pdf_scripts_or_embeds > 0 {
                    ui.label(lang.pick("PDF scripts / attachments:", "Скрипты / вложения внутри PDF:"));
                    ui.colored_label(Color32::from_rgb(185, 28, 28), pcs(doc.xray.pdf_scripts_or_embeds));
                    ui.end_row();
                }
            });
            for n in &doc.xray.notes {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("• {n}")).size(11.5).color(Color32::from_rgb(90, 100, 115)));
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(
                RichText::new(lang.pick(
                    "Exporting creates a clean file without macros, author metadata, comments, or hidden layers:",
                    "При экспорте формируется чистый файл без макросов, метаданных автора, комментариев и скрытых слоёв:",
                ))
                .size(11.0),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(lang.btn_sanitize_docx()).clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter(lang.pick("Clean DOCX", "Безопасный DOCX"), &["docx"])
                        .set_file_name("sanitized.docx")
                        .save_file()
                    {
                        if let Err(e) = save_docx(doc, &p) {
                            *status = match lang {
                                Lang::En => format!("Error: {e}"),
                                Lang::Ru => format!("Ошибка: {e}"),
                            };
                        } else {
                            doc.xray.clear_metadata();
                            *status = match lang {
                                Lang::En => format!("Saved sanitized copy: {}", p.display()),
                                Lang::Ru => format!("Сохранена очищенная копия: {}", p.display()),
                            };
                        }
                    }
                }
                if ui.button(lang.btn_sanitize_pdf()).clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter(lang.pick("Clean PDF", "Чистый PDF"), &["pdf"])
                        .set_file_name("sanitized.pdf")
                        .save_file()
                    {
                        if let Err(e) = export_pdf(doc, &p) {
                            *status = match lang {
                                Lang::En => format!("Error: {e}"),
                                Lang::Ru => format!("Ошибка: {e}"),
                            };
                        } else {
                            doc.xray.clear_metadata();
                            *status = match lang {
                                Lang::En => format!("Saved sanitized PDF: {}", p.display()),
                                Lang::Ru => format!("Сохранён чистый PDF: {}", p.display()),
                            };
                        }
                    }
                }
            });
        });
    *open = still_open;
}
