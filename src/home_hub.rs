use crate::fonts::{custom_font_count, open_fonts_folder};
use crate::i18n::Lang;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubAction {
    None,
    NewDoc,
    OpenDoc,
    Gost,
    Merge,
    Xray,
    RedactScan,
    BackToEditor,
}

#[derive(Clone, Copy)]
enum TileIcon {
    PlusDoc,
    FolderOpen,
    ShieldGost,
    MergeDocs,
    XrayScan,
    StampBurn,
}

pub fn draw_lang_pill(ui: &mut egui::Ui, lang: Lang) -> bool {
    let is_ru = lang == Lang::Ru;
    let label = if is_ru { "РУ / ENG" } else { "ENG / РУ" };
    let accent = Color32::from_rgb(37, 99, 235);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(118.0, 32.0), egui::Sense::click());
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(16), if resp.hovered() { Color32::from_rgb(29, 78, 216) } else { accent });
    let fr = Rect::from_min_size(Pos2::new(rect.min.x + 11.0, rect.center().y - 6.0), Vec2::new(18.0, 12.0));
    if is_ru {
        p.rect_filled(Rect::from_min_size(fr.min, Vec2::new(18.0, 4.0)), 0.0, Color32::WHITE);
        p.rect_filled(Rect::from_min_size(Pos2::new(fr.min.x, fr.min.y + 4.0), Vec2::new(18.0, 4.0)), 0.0, Color32::from_rgb(0, 57, 166));
        p.rect_filled(Rect::from_min_size(Pos2::new(fr.min.x, fr.min.y + 8.0), Vec2::new(18.0, 4.0)), 0.0, Color32::from_rgb(213, 43, 30));
    } else {
        p.rect_filled(fr, 0.0, Color32::from_rgb(1, 33, 105));
        p.line_segment([Pos2::new(fr.min.x, fr.center().y), Pos2::new(fr.max.x, fr.center().y)], Stroke::new(3.2, Color32::WHITE));
        p.line_segment([Pos2::new(fr.center().x, fr.min.y), Pos2::new(fr.center().x, fr.max.y)], Stroke::new(3.2, Color32::WHITE));
        p.line_segment([Pos2::new(fr.min.x, fr.center().y), Pos2::new(fr.max.x, fr.center().y)], Stroke::new(1.8, Color32::from_rgb(200, 16, 46)));
        p.line_segment([Pos2::new(fr.center().x, fr.min.y), Pos2::new(fr.center().x, fr.max.y)], Stroke::new(1.8, Color32::from_rgb(200, 16, 46)));
    }
    p.rect_stroke(fr, 1.0, Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 210)), egui::StrokeKind::Outside);
    p.text(Pos2::new(fr.max.x + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(14.0), Color32::WHITE);
    resp.clicked()
}
fn draw_tile(ui: &mut egui::Ui, w: f32, accent: Color32, is_white: bool, badge: &str, icon: TileIcon, title: &str, desc: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 224.0), egui::Sense::click());
    if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
    let p = ui.painter();
    let rad = CornerRadius::same(16);
    let base_bg = if is_white {
        Color32::WHITE
    } else {
        Color32::from_rgb(((255u16 * 10 + accent.r() as u16) / 11) as u8, ((255u16 * 10 + accent.g() as u16) / 11) as u8, ((255u16 * 10 + accent.b() as u16) / 11) as u8)
    };
    let hov_bg = if is_white {
        Color32::from_rgb(241, 245, 249)
    } else {
        Color32::from_rgb(((255u16 * 6 + accent.r() as u16) / 7) as u8, ((255u16 * 6 + accent.g() as u16) / 7) as u8, ((255u16 * 6 + accent.b() as u16) / 7) as u8)
    };
    p.rect_filled(rect, rad, accent);
    p.rect_filled(Rect::from_min_max(Pos2::new(rect.min.x + 6.0, rect.min.y), rect.max), rad, if resp.hovered() { hov_bg } else { base_bg });
    p.rect_stroke(rect, rad, Stroke::new(if resp.hovered() { 1.5 } else { 1.0 }, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 95)), egui::StrokeKind::Inside);

    let bw = (badge.chars().count() as f32 * 8.6 + 24.0).max(118.0);
    let br = Rect::from_min_size(Pos2::new(rect.min.x + 20.0, rect.min.y + 18.0), Vec2::new(bw, 28.0));
    p.rect_filled(br, CornerRadius::same(14), accent);
    p.text(br.center(), egui::Align2::CENTER_CENTER, badge, egui::FontId::proportional(14.0), Color32::WHITE);

    let ic_rect = Rect::from_min_size(Pos2::new(rect.max.x - 54.0, rect.min.y + 15.0), Vec2::splat(36.0));
    p.rect_filled(ic_rect, CornerRadius::same(10), Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26));
    draw_icon(p, ic_rect.center(), accent, icon);

    let tx = rect.min.x + 20.0;
    let tw = (rect.max.x - tx - 20.0).max(60.0);
    let t_galley = p.layout(title.to_string(), egui::FontId::proportional(17.5), Color32::from_rgb(20, 26, 38), tw);
    let th = t_galley.size().y;
    p.galley(Pos2::new(tx, rect.min.y + 60.0), t_galley, Color32::from_rgb(20, 26, 38));
    let d_galley = p.layout(desc.to_string(), egui::FontId::proportional(14.0), Color32::from_rgb(75, 86, 106), tw);
    p.galley(Pos2::new(tx, rect.min.y + 68.0 + th), d_galley, Color32::from_rgb(75, 86, 106));
    resp.clicked()
}
fn draw_icon(p: &egui::Painter, c: Pos2, col: Color32, icon: TileIcon) {
    let st = Stroke::new(1.8, col);
    match icon {
        TileIcon::PlusDoc => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(14.0, 18.0)), 2.5, st, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 3.5, c.y), Pos2::new(c.x + 3.5, c.y)], st);
            p.line_segment([Pos2::new(c.x, c.y - 3.5), Pos2::new(c.x, c.y + 3.5)], st);
        }
        TileIcon::FolderOpen => {
            p.rect_stroke(Rect::from_center_size(Pos2::new(c.x, c.y + 1.5), Vec2::new(18.0, 13.0)), 2.5, st, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 8.5, c.y - 5.0), Pos2::new(c.x - 1.5, c.y - 5.0)], st);
        }
        TileIcon::ShieldGost => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(15.0, 17.0)), 4.0, st, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 3.5, c.y), Pos2::new(c.x - 0.8, c.y + 3.0)], st);
            p.line_segment([Pos2::new(c.x - 0.8, c.y + 3.0), Pos2::new(c.x + 4.5, c.y - 3.0)], st);
        }
        TileIcon::MergeDocs => {
            p.rect_stroke(Rect::from_center_size(Pos2::new(c.x - 2.5, c.y - 2.0), Vec2::new(11.0, 14.0)), 2.0, st, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(Pos2::new(c.x + 2.5, c.y + 2.0), Vec2::new(11.0, 14.0)), 2.0, st, egui::StrokeKind::Middle);
        }
        TileIcon::XrayScan => {
            p.circle_stroke(Pos2::new(c.x - 1.5, c.y - 1.5), 6.5, st);
            p.line_segment([Pos2::new(c.x + 3.5, c.y + 3.5), Pos2::new(c.x + 8.0, c.y + 8.0)], st);
        }
        TileIcon::StampBurn => {
            p.circle_stroke(c, 7.5, st);
            p.circle_filled(c, 2.2, col);
        }
    }
}
pub fn draw_home_hub(ui: &mut egui::Ui, recent: &[PathBuf], has_open: bool, open_rec: &mut Option<PathBuf>, lang: Lang, toggle_lang: &mut bool) -> HubAction {
    let mut act = HubAction::None;
    let is_ru = lang == Lang::Ru;
    egui::Frame::new().fill(Color32::from_rgb(245, 247, 251)).inner_margin(egui::Margin::symmetric(36, 22)).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let max_w = ui.available_width().min(1160.0);
            ui.set_max_width(max_w);
            ui.horizontal(|ui| {
                ui.label(RichText::new(if is_ru { "Mtk — Документы" } else { "Mtk — Document Studio" }).size(26.0).strong().color(Color32::from_rgb(22, 29, 42)));
                if has_open {
                    ui.add_space(12.0);
                    if ui.add(egui::Button::new(RichText::new(if is_ru { "↩ Вернуться в документ" } else { "↩ Back to document" }).size(14.0).strong()).fill(Color32::from_rgb(230, 235, 245)).corner_radius(8.0)).clicked() { act = HubAction::BackToEditor; }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if draw_lang_pill(ui, lang) { *toggle_lang = true; }
                });
            });
            ui.label(RichText::new(lang.hub_subtitle()).size(14.0).color(Color32::from_rgb(90, 102, 122)));
            ui.add_space(16.0);
            let col_w = ((max_w - 36.0) / 3.0).max(260.0);
            ui.label(RichText::new(if is_ru { "СОЗДАНИЕ И ПРОСМОТР" } else { "CREATE & VIEW" }).size(14.0).strong().color(Color32::from_rgb(75, 86, 108)));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if draw_tile(ui, col_w, Color32::from_rgb(71, 85, 105), true, if is_ru { "ЧИСТЫЙ ЛИСТ" } else { "BLANK SHEET" }, TileIcon::PlusDoc, lang.tile_new_title(), lang.tile_new_desc()) { act = HubAction::NewDoc; }
                ui.add_space(18.0);
                if draw_tile(ui, col_w, Color32::from_rgb(37, 99, 235), false, if is_ru { "ЧИТАЛКА / СЛОИ" } else { "READER / LAYERS" }, TileIcon::FolderOpen, lang.tile_open_title(), lang.tile_open_desc()) { act = HubAction::OpenDoc; }
                ui.add_space(18.0);
                if draw_tile(ui, col_w, Color32::from_rgb(22, 163, 74), false, if is_ru { "ГОСТ 7.0.97 / ЕСКД" } else { "GOST / ISO / APA" }, TileIcon::ShieldGost, lang.tile_gost_title(), lang.tile_gost_desc()) { act = HubAction::Gost; }
            });
            ui.add_space(18.0);
            ui.label(RichText::new(if is_ru { "СБОРКА И БЕЗОПАСНОСТЬ" } else { "IMPOSITION & SECURITY" }).size(14.0).strong().color(Color32::from_rgb(75, 86, 108)));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if draw_tile(ui, col_w, Color32::from_rgb(124, 58, 237), false, if is_ru { "A5 -> A4 / СБОРКА" } else { "A5 -> A4 / MERGE" }, TileIcon::MergeDocs, if is_ru { "Склейка и спуск полос" } else { "Merge & 2xA5 Imposition" }, if is_ru { "Объединение файлов в PDF, разворот сканов и 2 стр. на лист А4" } else { "Combine files into PDF, scan deskew & 2xA5 per A4 sheet" }) { act = HubAction::Merge; }
                ui.add_space(18.0);
                if draw_tile(ui, col_w, Color32::from_rgb(217, 119, 6), false, if is_ru { "РЕНТГЕН / АУДИТ" } else { "X-RAY / AUDIT" }, TileIcon::XrayScan, lang.tile_xray_title(), lang.tile_xray_desc()) { act = HubAction::Xray; }
                ui.add_space(18.0);
                if draw_tile(ui, col_w, Color32::from_rgb(220, 38, 38), false, if is_ru { "ПЕЧАТЬ / ПДН / СКАН" } else { "STAMP / REDACT" }, TileIcon::StampBurn, lang.tile_redact_title(), lang.tile_redact_desc()) { act = HubAction::RedactScan; }
            });
            ui.add_space(18.0);
            let h_col = Color32::from_rgb(79, 70, 229);
            let h_bg = Color32::from_rgb(238, 240, 252);
            let h_resp = egui::Frame::new().fill(h_bg).stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(79, 70, 229, 85))).corner_radius(14.0).inner_margin(egui::Margin { left: 20, right: 16, top: 12, bottom: 12 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let fc = custom_font_count();
                    let msg = if is_ru { format!("Свои шрифты: скопируйте файлы .ttf или .otf в папку «fonts» рядом с программой (подключено: {fc})") } else { format!("Custom fonts: drop .ttf or .otf files into the 'fonts' folder next to the app (loaded: {fc})") };
                    ui.label(RichText::new(msg).size(14.0).strong().color(Color32::from_rgb(35, 42, 65)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let bl = if is_ru { "Открыть папку fonts" } else { "Open fonts folder" };
                        if ui.add(egui::Button::new(RichText::new(bl).size(14.0).strong().color(h_col)).fill(Color32::WHITE).corner_radius(8.0)).clicked() { let _ = open_fonts_folder(); }
                    });
                });
            });
            let hr = h_resp.response.rect;
            ui.painter().rect_filled(Rect::from_min_max(hr.min, Pos2::new(hr.min.x + 6.0, hr.max.y)), CornerRadius { nw: 14, sw: 14, ne: 0, se: 0 }, h_col);
            if !recent.is_empty() {
                ui.add_space(16.0);
                ui.label(RichText::new(lang.recent_title()).size(14.0).strong().color(Color32::from_rgb(75, 86, 108)));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for path in recent.iter().take(6) {
                        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                        if ui.add(egui::Button::new(RichText::new(format!("📄  {name}")).size(14.0)).fill(Color32::WHITE).corner_radius(8.0)).clicked() { *open_rec = Some(path.clone()); }
                    }
                });
            }
        });
    });
    act
}
