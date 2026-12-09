use crate::artist_v2::ArtistV2;
use crate::i18n::{Lang, Tr};
use crate::model::{DocBlock, DocumentState, ImageLayer};
use crate::raster_ops::{
    apply_image_color_fx, downsample_image_dpi, impose_2up_a5_to_a4, rotate_image_90,
    strip_stamp_background,
};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Stroke};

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
pub fn show_left_pages_panel(ctx: &egui::Context, doc: &DocumentState, artist: &mut ArtistV2, lang: Lang, tr: &Tr) -> PanelAction {
    let mut act = PanelAction::None;
    egui::SidePanel::left("mtk_pages_panel").resizable(true).default_width(178.0).width_range(150.0..=260.0).frame(egui::Frame::new().fill(Color32::from_rgb(245, 247, 250)).inner_margin(10.0)).show(ctx, |ui| {
        ui.label(RichText::new(tr.pages).strong().size(15.0));
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let total = artist.sheets.len().max(1);
            for i in 0..total {
                let is_cur = artist.current_page == i;
                let is_land = doc.landscape_pages.contains(&i);
                let fill = if is_cur { Color32::from_rgb(219, 234, 254) } else { Color32::WHITE };
                let stroke = if is_cur { Stroke::new(1.5, Color32::from_rgb(37, 99, 235)) } else { Stroke::new(1.0, Color32::from_rgb(203, 213, 225)) };
                egui::Frame::new().fill(fill).stroke(stroke).corner_radius(8.0).inner_margin(8.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(is_cur, RichText::new(format!("{} {}", tr.page_word, i + 1)).size(14.0).strong()).clicked() { artist.current_page = i; }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if total > 1 && ui.button(RichText::new("×").size(14.0)).on_hover_text(tr.del_page).clicked() { act = PanelAction::DeletePage(i); }
                            let lbl = if is_land { "L" } else { "P" };
                            if ui.button(RichText::new(lbl).size(13.5)).on_hover_text(tr.rotate_page).clicked() { act = PanelAction::ToggleLandscape(i); }
                        });
                    });
                    ui.label(RichText::new(if is_land { tr.landscape } else { tr.portrait }).size(13.5).color(Color32::from_rgb(90, 102, 122)));
                });
                ui.add_space(6.0);
            }
            ui.separator();
            if ui.button(RichText::new(tr.page_break_here).size(14.0)).clicked() { act = PanelAction::PageBreakAtCursor; }
            ui.add_space(6.0);
            if ui.button(RichText::new(lang.pick("2 pages per sheet", "2 страницы на лист")).size(14.0)).clicked() {
                let sh = artist.to_mtk_sheets(ctx, doc);
                act = PanelAction::SaveImposed2Up(impose_2up_a5_to_a4(&sh));
            }
        });
    });
    act
}
pub fn show_right_inspector_panel(ctx: &egui::Context, doc: &mut DocumentState, artist: &mut ArtistV2, lang: Lang, tr: &Tr) -> PanelAction {
    let mut act = PanelAction::None;
    egui::SidePanel::right("mtk_inspector_panel").resizable(true).default_width(292.0).width_range(255.0..=390.0).frame(egui::Frame::new().fill(Color32::from_rgb(248, 250, 252)).inner_margin(12.0)).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(tr.inspector).strong().size(15.5));
            ui.separator();
            if let Some(bi) = artist.selected_img {
                if let Some(DocBlock::Img(im)) = doc.blocks.get_mut(bi) {
                    ui.label(RichText::new(tr.stamp_panel).strong().size(14.0));
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("X:").size(14.0));
                        changed |= ui.add(egui::DragValue::new(&mut im.x_mm).speed(0.5).range(0.0..=400.0).suffix(" mm")).changed();
                        ui.label(RichText::new("Y:").size(14.0));
                        changed |= ui.add(egui::DragValue::new(&mut im.y_mm).speed(0.5).range(0.0..=400.0).suffix(" mm")).changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("W:").size(14.0));
                        changed |= ui.add(egui::DragValue::new(&mut im.w_mm).speed(0.5).range(5.0..=350.0).suffix(" mm")).changed();
                        ui.label(RichText::new("H:").size(14.0));
                        changed |= ui.add(egui::DragValue::new(&mut im.h_mm).speed(0.5).range(5.0..=350.0).suffix(" mm")).changed();
                    });
                    ui.horizontal(|ui| {
                        if ui.selectable_label(matches!(im.layer, ImageLayer::Underlay), RichText::new(lang.pick("Underlay", "Подложка")).size(14.0)).clicked() { im.layer = ImageLayer::Underlay; changed = true; }
                        if ui.selectable_label(matches!(im.layer, ImageLayer::InlineFlow), RichText::new(lang.pick("Wrap", "Обтекание")).size(14.0)).clicked() { im.layer = ImageLayer::InlineFlow; changed = true; }
                        if ui.selectable_label(matches!(im.layer, ImageLayer::OverlayStamp), RichText::new(lang.pick("Stamp", "Печать")).size(14.0)).clicked() { im.layer = ImageLayer::OverlayStamp; changed = true; }
                    });
                    let mut fx = false;
                    fx |= ui.add(egui::Slider::new(&mut im.brightness, -80.0..=80.0).text(tr.brightness)).changed();
                    fx |= ui.add(egui::Slider::new(&mut im.contrast, 0.4..=2.0).text(tr.contrast)).changed();
                    fx |= ui.add(egui::Slider::new(&mut im.opacity, 0.1..=1.0).text(tr.opacity)).changed();
                    fx |= ui.checkbox(&mut im.tint_blue, RichText::new(tr.blue_ink).size(14.0)).changed();
                    if fx { apply_image_color_fx(im); changed = true; }
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new(tr.strip_bg).size(14.0)).clicked() { strip_stamp_background(im); changed = true; }
                        if ui.button(RichText::new(tr.rotate_90).size(14.0)).clicked() { rotate_image_90(im); changed = true; }
                    });
                    if ui.button(RichText::new(tr.compress_150).size(14.0)).clicked() && downsample_image_dpi(im, 150.0) { changed = true; }
                    if changed { artist.mark_dirty(); }
                    ui.separator();
                }
            }
            ui.label(RichText::new(tr.page_setup).strong().size(14.5));
            let mut gchg = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr.margins_mm).size(14.0));
                gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_top_mm).speed(0.5).range(0.0..=80.0).prefix("T:")).changed();
                gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_bottom_mm).speed(0.5).range(0.0..=80.0).prefix("B:")).changed();
            });
            ui.horizontal(|ui| {
                gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_left_mm).speed(0.5).range(0.0..=80.0).prefix("L:")).changed();
                gchg |= ui.add(egui::DragValue::new(&mut doc.geom.margin_right_mm).speed(0.5).range(0.0..=80.0).prefix("R:")).changed();
            });
            ui.checkbox(&mut doc.show_margin_guides, RichText::new(tr.show_guides).size(14.0));
            if gchg { artist.mark_dirty(); }
            ui.separator();

            ui.label(RichText::new(tr.security_audit).strong().size(14.5));
            let findings = doc.xray.findings_count();
            if findings == 0 {
                let acc = Color32::from_rgb(22, 163, 74);
                let bg = Color32::from_rgb(236, 252, 241);
                let resp = egui::Frame::new().fill(bg).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(22, 163, 74, 90))).corner_radius(12.0).inner_margin(egui::Margin { left: 16, right: 10, top: 10, bottom: 10 }).show(ui, |ui| {
                    ui.label(RichText::new(lang.pick("X-RAY AUDIT: Clean", "X-RAY АУДИТ: Документ чист")).color(Color32::from_rgb(21, 128, 61)).strong().size(14.0));
                    ui.label(RichText::new(lang.pick("No macros, hidden text, or personal metadata found.", "Макросы, скрытый текст и метаданные не найдены.")).size(14.0).color(Color32::from_rgb(22, 101, 52)));
                });
                let r = resp.response.rect;
                ui.painter().rect_filled(Rect::from_min_max(r.min, Pos2::new(r.min.x + 5.5, r.max.y)), CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, acc);
            } else {
                let acc = Color32::from_rgb(220, 38, 38);
                let bg = Color32::from_rgb(254, 240, 240);
                let resp = egui::Frame::new().fill(bg).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(220, 38, 38, 100))).corner_radius(12.0).inner_margin(egui::Margin { left: 16, right: 10, top: 10, bottom: 10 }).show(ui, |ui| {
                    ui.label(RichText::new(lang.pick(&format!("X-RAY ALERT: {findings} item(s)"), &format!("ТРЕВОГА X-RAY: следы ({findings})"))).color(Color32::from_rgb(185, 28, 28)).strong().size(14.0));
                    if doc.xray.hidden_text_runs > 0 { ui.label(RichText::new(lang.pick(&format!("• Hidden text: {}", doc.xray.hidden_text_runs), &format!("• Скрытый текст: {}", doc.xray.hidden_text_runs))).size(14.0).color(Color32::from_rgb(127, 29, 29))); }
                    if !doc.xray.author.is_empty() || !doc.xray.company.is_empty() || !doc.xray.generator_app.is_empty() { ui.label(RichText::new(lang.pick("• Metadata (author / app)", "• Метаданные (автор / ПО)")).size(14.0).color(Color32::from_rgb(127, 29, 29))); }
                    if doc.xray.pdf_scripts_or_embeds > 0 || doc.xray.stripped_macros > 0 { ui.label(RichText::new(lang.pick("• Active scripts / macros", "• Скрипты / макросы")).size(14.0).color(Color32::from_rgb(127, 29, 29))); }
                    ui.add_space(6.0);
                    if ui.add(egui::Button::new(RichText::new(lang.pick("Highlight & Inspect", "Подсветить и открыть")).size(14.0).strong()).fill(Color32::WHITE).corner_radius(8.0)).clicked() { artist.show_xray_overlay = true; act = PanelAction::OpenXrayWindow; }
                });
                let r = resp.response.rect;
                ui.painter().rect_filled(Rect::from_min_max(r.min, Pos2::new(r.min.x + 5.5, r.max.y)), CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, acc);
            }
            ui.add_space(6.0);
            ui.checkbox(&mut artist.show_xray_overlay, RichText::new(lang.pick("Layer Scanner (X-Ray)", "Сканер слоёв (X-Ray)")).size(14.0));
            if ui.button(RichText::new(tr.open_xray).size(14.0)).clicked() { act = PanelAction::OpenXrayWindow; }
            if ui.button(RichText::new(tr.open_gost).size(14.0)).clicked() { act = PanelAction::OpenGostWindow; }
            ui.separator();

            ui.label(RichText::new(tr.export_sec).strong().size(14.5));
            if ui.button(RichText::new(tr.export_pdf).size(14.0)).clicked() { act = PanelAction::SaveAsPdf; }
            if ui.button(RichText::new(tr.export_scan_clean).size(14.0)).clicked() { act = PanelAction::ExportScan(false); }
            if ui.button(RichText::new(tr.export_scan_look).size(14.0)).clicked() { act = PanelAction::ExportScan(true); }
            if ui.button(RichText::new(tr.export_docx).size(14.0)).clicked() { act = PanelAction::SaveAsDocx; }
            if ui.button(RichText::new(tr.export_mtk).size(14.0)).clicked() { act = PanelAction::SaveAsMtk; }
        });
    });
    act
}
