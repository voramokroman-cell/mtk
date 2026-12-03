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
fn draw_tile(
    ui: &mut egui::Ui,
    w: f32,
    accent: Color32,
    bg_tint: Color32,
    icon: TileIcon,
    title: &str,
    desc: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 102.0), egui::Sense::click());
    let hov = resp.hovered();
    let fill = if hov { Color32::WHITE } else { Color32::from_rgb(252, 253, 255) };
    let border = if hov {
        Stroke::new(1.5_f32, accent)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(218, 224, 234))
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(10), fill);
    p.rect_stroke(rect, CornerRadius::same(10), border, egui::StrokeKind::Inside);

    let badge = Rect::from_min_size(Pos2::new(rect.min.x + 14.0, rect.min.y + 18.0), Vec2::splat(44.0));
    p.rect_filled(badge, CornerRadius::same(10), bg_tint);
    let c = badge.center();
    let st = Stroke::new(2.0_f32, accent);
    match icon {
        TileIcon::PlusDoc => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(16.0, 20.0)), CornerRadius::same(2), st, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)], st);
            p.line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 4.0)], st);
        }
        TileIcon::FolderOpen => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 2.0), Vec2::new(20.0, 14.0)), CornerRadius::same(2), st, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 10.0, c.y - 5.0), Pos2::new(c.x - 2.0, c.y - 8.0)], st);
        }
        TileIcon::ShieldGost => {
            p.circle_stroke(c, 9.5, st);
            p.line_segment([Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x - 1.0, c.y + 3.5)], st);
            p.line_segment([Pos2::new(c.x - 1.0, c.y + 3.5), Pos2::new(c.x + 5.0, c.y - 3.5)], st);
        }
        TileIcon::MergeDocs => {
            p.rect_stroke(Rect::from_center_size(c - Vec2::new(3.5, 2.0), Vec2::new(12.0, 15.0)), CornerRadius::same(1), st, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(3.5, 2.0), Vec2::new(12.0, 15.0)), CornerRadius::same(1), st, egui::StrokeKind::Middle);
        }
        TileIcon::XrayScan => {
            p.circle_stroke(c - Vec2::new(2.0, 2.0), 7.5, st);
            p.line_segment([Pos2::new(c.x + 3.5, c.y + 3.5), Pos2::new(c.x + 9.0, c.y + 9.0)], st);
        }
        TileIcon::StampBurn => {
            p.circle_stroke(c, 9.0, st);
            p.circle_filled(c, 3.5, accent);
        }
    }
    let tx = badge.max.x + 14.0;
    p.text(Pos2::new(tx, rect.min.y + 20.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(14.5), Color32::from_rgb(17, 24, 39));
    let gal = ui.fonts(|f| f.layout(desc.to_string(), egui::FontId::proportional(11.5), Color32::from_rgb(100, 116, 139), (rect.max.x - tx - 12.0).max(80.0))); p.galley(Pos2::new(tx, rect.min.y + 42.0), gal, Color32::TRANSPARENT);
    resp.clicked()
}
pub fn draw_home_hub(
    ui: &mut egui::Ui,
    recent: &[PathBuf],
    has_open_docs: bool,
    open_recent: &mut Option<PathBuf>,
    lang: Lang,
    toggle_lang: &mut bool,
) -> HubAction {
    let mut act = HubAction::None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        let max_w = ui.available_width().min(940.0);
        let pad_x = ((ui.available_width() - max_w) * 0.5).max(16.0);
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.add_space(pad_x);
            ui.vertical(|ui| {
                ui.set_width(max_w);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(lang.hub_title()).size(26.0).strong().color(Color32::from_rgb(15, 23, 42)));
                        ui.label(RichText::new(lang.hub_subtitle()).size(12.5).color(Color32::from_rgb(100, 116, 139)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lang.badge()).strong().size(12.0))
                                    .fill(Color32::from_rgb(226, 232, 240)),
                            )
                            .on_hover_text("Switch language (EN / RU)")
                            .clicked()
                        {
                            *toggle_lang = true;
                        }
                        if has_open_docs && ui.button(lang.back_to_editor()).clicked() {
                            act = HubAction::BackToEditor;
                        }
                        let c_cnt = custom_font_count();
                        let flbl = if c_cnt > 0 { lang.custom_fonts(c_cnt) } else { lang.fonts_folder().to_string() };
                        if ui.button(flbl).on_hover_text(lang.fonts_folder_tip()).clicked() {
                            open_fonts_folder();
                        }
                    });
                });
                ui.add_space(18.0);
                ui.label(RichText::new(lang.sec_create()).size(11.0).strong().color(Color32::from_rgb(100, 116, 139)));
                ui.add_space(8.0);
                let col_w = ((max_w - 28.0) / 3.0).max(220.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if draw_tile(ui, col_w, Color32::from_rgb(37, 99, 235), Color32::from_rgb(219, 234, 254), TileIcon::PlusDoc, lang.tile_new_title(), lang.tile_new_desc()) {
                        act = HubAction::NewDoc;
                    }
                    if draw_tile(ui, col_w, Color32::from_rgb(13, 148, 136), Color32::from_rgb(204, 251, 241), TileIcon::FolderOpen, lang.tile_open_title(), lang.tile_open_desc()) {
                        act = HubAction::OpenDoc;
                    }
                    if draw_tile(ui, col_w, Color32::from_rgb(79, 70, 229), Color32::from_rgb(224, 231, 255), TileIcon::ShieldGost, lang.tile_gost_title(), lang.tile_gost_desc()) {
                        act = HubAction::Gost;
                    }
                });
                ui.add_space(18.0);
                ui.label(RichText::new(lang.sec_security()).size(11.0).strong().color(Color32::from_rgb(100, 116, 139)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if draw_tile(ui, col_w, Color32::from_rgb(217, 119, 6), Color32::from_rgb(254, 243, 199), TileIcon::MergeDocs, lang.tile_merge_title(), lang.tile_merge_desc()) {
                        act = HubAction::Merge;
                    }
                    if draw_tile(ui, col_w, Color32::from_rgb(220, 38, 38), Color32::from_rgb(254, 226, 226), TileIcon::XrayScan, lang.tile_xray_title(), lang.tile_xray_desc()) {
                        act = HubAction::Xray;
                    }
                    if draw_tile(ui, col_w, Color32::from_rgb(147, 51, 234), Color32::from_rgb(243, 232, 255), TileIcon::StampBurn, lang.tile_redact_title(), lang.tile_redact_desc()) {
                        act = HubAction::RedactScan;
                    }
                });
                if !recent.is_empty() {
                    ui.add_space(22.0);
                    ui.label(RichText::new(lang.sec_recent()).size(11.0).strong().color(Color32::from_rgb(100, 116, 139)));
                    ui.add_space(6.0);
                    let fallback_nm = lang.pick("File", "Файл");
                    for p in recent.iter().take(6) {
                        let nm = p.file_name().and_then(|s| s.to_str()).unwrap_or(fallback_nm);
                        let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                        ui.horizontal(|ui| {
                            if ui.link(RichText::new(nm).strong().size(12.5)).clicked() {
                                *open_recent = Some(p.clone());
                            }
                            ui.label(RichText::new(dir).size(11.0).color(Color32::from_rgb(148, 163, 184)));
                        });
                    }
                }
            });
        });
    });
    act
}
