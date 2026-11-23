use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HubAction {
    NewDoc,
    OpenFile,
    NewGost,
    ConvertToPdf,
    StampToPdf,
    MergeToPdf,
    OpenRecent(usize),
}

struct Tile {
    title: &'static str,
    desc: &'static str,
    badge: &'static str,
    is_pdf: bool,
    act: HubAction,
}
const TILES: &[Tile] = &[
    Tile {
        title: "Новый документ",
        desc: "Чистый лист А4 с живой вёрсткой",
        badge: "Редактор",
        is_pdf: false,
        act: HubAction::NewDoc,
    },
    Tile {
        title: "Открыть файл...",
        desc: "DOCX, DOC, ODT, MTK или TXT",
        badge: "Редактор",
        is_pdf: false,
        act: HubAction::OpenFile,
    },
    Tile {
        title: "Документ по ГОСТ",
        desc: "Поля 20/20/30/15 мм, PT Astra Serif",
        badge: "Редактор",
        is_pdf: false,
        act: HubAction::NewGost,
    },
    Tile {
        title: "В PDF из DOCX / ODT",
        desc: "Быстрая сборка векторного PDF",
        badge: "PDF",
        is_pdf: true,
        act: HubAction::ConvertToPdf,
    },
    Tile {
        title: "Документ + Печать -> PDF",
        desc: "Поставить штамп и сохранить в PDF",
        badge: "PDF",
        is_pdf: true,
        act: HubAction::StampToPdf,
    },
    Tile {
        title: "Склейка файлов в PDF",
        desc: "Объединить несколько документов в PDF",
        badge: "PDF",
        is_pdf: true,
        act: HubAction::MergeToPdf,
    },
];
fn paint_gradient_spine(
    painter: &egui::Painter,
    rect: Rect,
    color: Color32,
    left_alpha: u8,
    right_alpha: u8,
) {
    let mut mesh = egui::Mesh::default();
    let c_left = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), left_alpha);
    let c_right = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), right_alpha);
    let spine_rect = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.left() + (rect.width() * 0.65), rect.max.y),
    );
    mesh.colored_vertex(spine_rect.left_top(), c_left);
    mesh.colored_vertex(spine_rect.right_top(), c_right);
    mesh.colored_vertex(spine_rect.right_bottom(), c_right);
    mesh.colored_vertex(spine_rect.left_bottom(), c_left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    let bar = Rect::from_min_size(
        Pos2::new(rect.left() + 1.0, rect.top() + 10.0),
        Vec2::new(4.0, rect.height() - 20.0),
    );
    painter.rect_filled(bar, CornerRadius::same(2), c_left);
}
pub fn draw_home_hub(
    ui: &mut egui::Ui,
    recents: &[PathBuf],
    has_open_tabs: bool,
) -> Option<(HubAction, bool)> {
    let (mut out, mut back) = (None, false);
    ui.painter().rect_filled(
        ui.available_rect_before_wrap(),
        0.0,
        Color32::from_rgb(245, 247, 250),
    );
    egui::ScrollArea::vertical().show(ui, |ui| {
        let w = ui.available_width();
        let grid_w = 780.0_f32.min(w - 40.0);
        let pad_x = ((w - grid_w) * 0.5).max(20.0);
        ui.add_space(34.0);
        ui.horizontal(|ui| {
            ui.add_space(pad_x);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("МТК — Инструменты для документов")
                            .size(24.0)
                            .strong()
                            .color(Color32::from_rgb(28, 33, 40)),
                    );
                    if has_open_tabs {
                        ui.add_space(20.0);
                        if ui.button("< Вернуться к вкладкам").clicked() {
                            back = true;
                        }
                    }
                });
                ui.label(
                    egui::RichText::new("Выберите инструмент редактирования или сборки PDF")
                        .size(13.5)
                        .color(Color32::from_rgb(100, 110, 125)),
                );
                ui.add_space(22.0);
                let card_w = ((grid_w - 28.0) / 3.0).max(185.0);
                for row in TILES.chunks(3) {
                    ui.horizontal(|ui| {
                        for (ci, t) in row.iter().enumerate() {
                            if ci > 0 {
                                ui.add_space(14.0);
                            }
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(card_w, 118.0), Sense::click());
                            let hov = resp.hovered();
                            let acc = if t.is_pdf {
                                Color32::from_rgb(215, 65, 50)
                            } else {
                                Color32::from_rgb(35, 115, 225)
                            };
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(12), Color32::WHITE);
                            paint_gradient_spine(
                                ui.painter(),
                                r,
                                acc,
                                if hov { 52 } else { 28 },
                                0,
                            );
                            let stroke = if hov {
                                Stroke::new(1.5_f32, acc)
                            } else {
                                Stroke::new(1.0_f32, Color32::from_rgb(218, 224, 232))
                            };
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(12),
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                            let br = Rect::from_min_size(
                                Pos2::new(r.left() + 16.0, r.top() + 13.0),
                                Vec2::new(68.0, 20.0),
                            );
                            ui.painter().rect_filled(
                                br,
                                CornerRadius::same(6),
                                acc.linear_multiply(0.14),
                            );
                            ui.painter().text(
                                br.center(),
                                egui::Align2::CENTER_CENTER,
                                t.badge,
                                egui::FontId::proportional(11.5),
                                acc,
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 16.0, r.top() + 43.0),
                                egui::Align2::LEFT_TOP,
                                t.title,
                                egui::FontId::proportional(15.0),
                                Color32::from_rgb(22, 27, 35),
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 16.0, r.top() + 69.0),
                                egui::Align2::LEFT_TOP,
                                t.desc,
                                egui::FontId::proportional(12.0),
                                Color32::from_rgb(95, 105, 120),
                            );
                            if resp.clicked() {
                                out = Some((t.act, false));
                            }
                        }
                    });
                    ui.add_space(14.0);
                }
                if !recents.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("Недавние файлы")
                            .size(14.0)
                            .strong()
                            .color(Color32::from_rgb(50, 58, 70)),
                    );
                    ui.add_space(6.0);
                    for (idx, p) in recents.iter().enumerate() {
                        let lbl = p.file_name().and_then(|s| s.to_str()).unwrap_or("File");
                        if ui
                            .selectable_label(false, format!("📄  {}   ({})", lbl, p.display()))
                            .clicked()
                        {
                            out = Some((HubAction::OpenRecent(idx), false));
                        }
                    }
                }
            });
        });
    });
    if back {
        Some((HubAction::NewDoc, true))
    } else {
        out
    }
}
