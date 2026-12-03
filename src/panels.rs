use crate::artist_v2::ArtistV2;
use crate::i18n::{Lang, Tr};
use crate::model::{DocBlock, DocumentState, ImageLayer};
use crate::raster_ops::{
    apply_image_color_fx, downsample_image_dpi, impose_2up_a5_to_a4, rotate_image_90,
    strip_stamp_background,
};
use eframe::egui::{self, Color32, Stroke};

pub enum PanelAction {
    None,
    DeletePage(usize),
    ToggleLandscape(usize),
    PageBreakAtCursor,
    SaveAsPdf,
    ExportScan(bool),
    SaveAsDocx,
    SaveAsMtk,
    OpenGostWindow,
    OpenXrayWindow,
    SaveImposed2Up(Vec<crate::mtk_layout::MtkSheet>),
}

pub fn show_left_pages_panel(
    ctx: &egui::Context,
    doc: &DocumentState,
    artist: &mut ArtistV2,
    lang: Lang,
    tr: &Tr,
) -> PanelAction {
    let mut act = PanelAction::None;
    egui::SidePanel::left("mtk_pages_panel")
        .resizable(true)
        .default_width(142.0)
        .width_range(120.0..=220.0)
        .frame(egui::Frame::new().fill(Color32::from_rgb(245, 247, 250)).inner_margin(8.0))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new(tr.pages).strong().size(13.0));
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let total = artist.sheets.len().max(1);
                for i in 0..total {
                    let is_cur = artist.current_page == i;
                    let is_land = doc.landscape_pages.contains(&i);
                    let fill = if is_cur { Color32::from_rgb(219, 234, 254) } else { Color32::WHITE };
                    let stroke = if is_cur { Stroke::new(1.5, Color32::from_rgb(37, 99, 235)) } else { Stroke::new(1.0, Color32::from_rgb(203, 213, 225)) };
                    egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(4.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.selectable_label(is_cur, format!("{} {}", tr.page_word, i + 1)).clicked() {
                                    artist.current_page = i;
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if total > 1 && ui.small_button("×").on_hover_text(tr.del_page).clicked() {
                                        act = PanelAction::DeletePage(i);
                                    }
                                    let lbl = if is_land { "L" } else { "P" };
                                    if ui.small_button(lbl).on_hover_text(tr.rotate_page).clicked() {
                                        act = PanelAction::ToggleLandscape(i);
                                    }
                                });
                            });
                            ui.label(egui::RichText::new(if is_land { tr.landscape } else { tr.portrait }).size(10.5).color(Color32::GRAY));
                        });
                    ui.add_space(4.0);
                }
                ui.separator();
                if ui.button(tr.page_break_here).clicked() {
                    act = PanelAction::PageBreakAtCursor;
                }
                ui.add_space(4.0);
                if ui.button(lang.pick("2 pages per sheet", "2 страницы на лист")).clicked() {
                    let sh = artist.to_mtk_sheets(ctx, doc);
                    act = PanelAction::SaveImposed2Up(impose_2up_a5_to_a4(&sh));
                }
            });
        });
    act
}
pub fn show_right_inspector_panel(
    ctx: &egui::Context,
    doc: &mut DocumentState,
    artist: &mut ArtistV2,
    lang: Lang,
    tr: &Tr,
) -> PanelAction {
    let mut act = PanelAction::None;
    egui::SidePanel::right("mtk_inspector_panel")
        .resizable(true)
        .default_width(240.0)
        .width_range(210.0..=320.0)
        .frame(egui::Frame::new().fill(Color32::from_rgb(248, 250, 252)).inner_margin(10.0))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(egui::RichText::new(tr.inspector).strong().size(13.5));
                ui.separator();
                if let Some(bi) = artist.selected_img {
                    if let Some(DocBlock::Img(im)) = doc.blocks.get_mut(bi) {
                        ui.label(egui::RichText::new(tr.stamp_panel).strong());
                        let mut changed = false;
                        ui.horizontal(|ui| {
                            ui.label("X:");
                            changed |= ui.add(egui::DragValue::new(&mut im.x_mm).speed(0.5).range(0.0..=400.0).suffix(" mm")).changed();
                            ui.label("Y:");
                            changed |= ui.add(egui::DragValue::new(&mut im.y_mm).speed(0.5).range(0.0..=400.0).suffix(" mm")).changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("W:");
                            changed |= ui.add(egui::DragValue::new(&mut im.w_mm).speed(0.5).range(5.0..=350.0).suffix(" mm")).changed();
                            ui.label("H:");
                            changed |= ui.add(egui::DragValue::new(&mut im.h_mm).speed(0.5).range(5.0..=350.0).suffix(" mm")).changed();
                        });
                        ui.horizontal(|ui| {
                            if ui.selectable_label(matches!(im.layer, ImageLayer::Underlay), lang.pick("Underlay", "Подложка")).clicked() {
                                im.layer = ImageLayer::Underlay;
                                changed = true;
                            }
                            if ui.selectable_label(matches!(im.layer, ImageLayer::InlineFlow), lang.pick("Wrap", "Обтекание")).clicked() {
                                im.layer = ImageLayer::InlineFlow;
                                changed = true;
                            }
                            if ui.selectable_label(matches!(im.layer, ImageLayer::OverlayStamp), lang.pick("Stamp", "Печать")).clicked() {
                                im.layer = ImageLayer::OverlayStamp;
                                changed = true;
                            }
                        });
                        let mut fx = false;
                        fx |= ui.add(egui::Slider::new(&mut im.brightness, -80.0..=80.0).text(tr.brightness)).changed();
                        fx |= ui.add(egui::Slider::new(&mut im.contrast, 0.4..=2.0).text(tr.contrast)).changed();
                        fx |= ui.add(egui::Slider::new(&mut im.opacity, 0.1..=1.0).text(tr.opacity)).changed();
                        fx |= ui.checkbox(&mut im.tint_blue, tr.blue_ink).changed();
                        if fx { apply_image_color_fx(im); changed = true; }
                        ui.horizontal(|ui| {
                            if ui.button(tr.strip_bg).clicked() { strip_stamp_background(im); changed = true; }
                            if ui.button(tr.rotate_90).clicked() { rotate_image_90(im); changed = true; }
                        });
                        if ui.button(tr.compress_150).clicked() && downsample_image_dpi(im, 150.0) { changed = true; }
                        if changed { artist.mark_dirty(); }
                        ui.separator();
                    }
                }
                ui.label(egui::RichText::new(tr.page_setup).strong());
                let mut gchg = false;
                ui.horizontal(|ui| {
                    ui.label(tr.margins_mm);
                    gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_top_mm).speed(0.5).range(0.0..=80.0).prefix("T:")).changed();
                    gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_bottom_mm).speed(0.5).range(0.0..=80.0).prefix("B:")).changed();
                });
                ui.horizontal(|ui| {
                    gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_left_mm).speed(0.5).range(0.0..=80.0).prefix("L:")).changed();
                    gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_right_mm).speed(0.5).range(0.0..=80.0).prefix("R:")).changed();
                });
                ui.checkbox(&mut doc.show_margin_guides, tr.show_guides);
                if gchg { artist.mark_dirty(); }
                ui.separator();

                                ui.label(egui::RichText::new(tr.security_audit).strong());
                let findings = doc.xray.findings_count();
                if findings == 0 {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(220, 252, 231))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 197, 94)))
                        .corner_radius(4.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(lang.pick("X-RAY AUDIT: Document is clean", "X-RAY АУДИТ: Документ чист"))
                                    .color(Color32::from_rgb(21, 128, 61))
                                    .strong()
                                    .size(12.0),
                            );
                            ui.label(
                                egui::RichText::new(lang.pick(
                                    "No macros, hidden text, or personal metadata found.",
                                    "Макросы, скрытый текст и метаданные не найдены.",
                                ))
                                .size(11.0)
                                .color(Color32::from_rgb(22, 101, 52)),
                            );
                        });
                } else {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(254, 226, 226))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(239, 68, 68)))
                        .corner_radius(4.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(lang.pick(
                                    &format!("X-RAY ALERT: {findings} hidden item(s)"),
                                    &format!("ТРЕВОГА X-RAY: найдено следов ({findings})"),
                                ))
                                .color(Color32::from_rgb(185, 28, 28))
                                .strong()
                                .size(12.0),
                            );
                            if doc.xray.hidden_text_runs > 0 {
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        &format!("• Hidden text fragments: {}", doc.xray.hidden_text_runs),
                                        &format!("• Скрытых фрагментов текста: {}", doc.xray.hidden_text_runs),
                                    ))
                                    .size(11.0)
                                    .color(Color32::from_rgb(127, 29, 29)),
                                );
                            }
                            if !doc.xray.author.is_empty() || !doc.xray.company.is_empty() || !doc.xray.generator_app.is_empty() {
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        "• Metadata (author / app) present",
                                        "• Метаданные (автор / программа)",
                                    ))
                                    .size(11.0)
                                    .color(Color32::from_rgb(127, 29, 29)),
                                );
                            }
                            if doc.xray.pdf_scripts_or_embeds > 0 || doc.xray.stripped_macros > 0 {
                                ui.label(
                                    egui::RichText::new(lang.pick(
                                        "• Active scripts / macros detected",
                                        "• Активные скрипты / макросы",
                                    ))
                                    .size(11.0)
                                    .color(Color32::from_rgb(127, 29, 29)),
                                );
                            }
                            ui.add_space(4.0);
                            if ui.button(lang.pick("Highlight & Inspect X-Ray", "Подсветить и открыть X-Ray")).clicked() {
                                artist.show_xray_overlay = true;
                                act = PanelAction::OpenXrayWindow;
                            }
                        });
                }
                ui.add_space(4.0);
                ui.checkbox(&mut artist.show_xray_overlay, lang.pick("Layer Scanner (X-Ray)", "Сканер слоёв (X-Ray)"));
                if ui.button(tr.open_xray).clicked() { act = PanelAction::OpenXrayWindow; }
                if ui.button(tr.open_gost).clicked() { act = PanelAction::OpenGostWindow; }
                ui.separator();


                ui.label(egui::RichText::new(tr.export_sec).strong());
                if ui.button(tr.export_pdf).clicked() { act = PanelAction::SaveAsPdf; }
                if ui.button(tr.export_scan_clean).clicked() { act = PanelAction::ExportScan(false); }
                if ui.button(tr.export_scan_look).clicked() { act = PanelAction::ExportScan(true); }
                if ui.button(tr.export_docx).clicked() { act = PanelAction::SaveAsDocx; }
                if ui.button(tr.export_mtk).clicked() { act = PanelAction::SaveAsMtk; }
            });
        });
    act
}
