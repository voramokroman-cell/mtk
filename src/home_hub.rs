use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubAction {
    NewDoc,
    OpenFile,
    NewGost,
    ImposeAndMerge,
    XrayAudit,
    StampCensorScan,
    OpenRecent(usize),
}

struct TileSpec {
    act: HubAction,
    badge: &'static str,
    accent: Color32,
    title: &'static str,
    desc: &'static str,
}
const ROW_CREATE: [TileSpec; 3] = [
    TileSpec {
        act: HubAction::NewDoc,
        badge: "DOCX / PDF",
        accent: Color32::from_rgb(37, 99, 235),
        title: "New Document",
        desc: "Blank A4 sheet with live layout, tables, and images",
    },
    TileSpec {
        act: HubAction::OpenFile,
        badge: "DOCX / PDF / RTF",
        accent: Color32::from_rgb(2, 132, 199),
        title: "Open Document",
        desc: "Read & edit DOCX, PDF, ODT, RTF, CSV, and plain text files",
    },
    TileSpec {
        act: HubAction::NewGost,
        badge: "ISO / DIN / APA",
        accent: Color32::from_rgb(16, 145, 95),
        title: "Layout Presets",
        desc: "ISO/DIN 5008, APA 7, MLA 9, US Letter & GOST standards",
    },
];

const ROW_SECURITY: [TileSpec; 3] = [
    TileSpec {
        act: HubAction::ImposeAndMerge,
        badge: "A5 -> A4 / MERGE",
        accent: Color32::from_rgb(124, 58, 237),
        title: "Merge & Imposition",
        desc: "Combine files into PDF, scan spreads, and 2-up A5 on A4",
    },
    TileSpec {
        act: HubAction::XrayAudit,
        badge: "X-RAY / AUDIT",
        accent: Color32::from_rgb(217, 119, 6),
        title: "X-Ray & Sanitize",
        desc: "Detect hidden text, macros, metadata, and clean export",
    },
    TileSpec {
        act: HubAction::StampCensorScan,
        badge: "STAMP / PII / SCAN",
        accent: Color32::from_rgb(225, 29, 72),
        title: "Stamp, Redact & Scan",
        desc: "Transparent stamps, burn PII, and bake into raster PDF",
    },
];
fn draw_tile(ui: &mut egui::Ui, spec: &TileSpec, w: f32) -> bool {
    let h = w;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter();
    let border = if hov {
        Stroke::new(1.6_f32, spec.accent)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(222, 227, 236))
    };
    p.rect_filled(rect.translate(Vec2::new(0.0, 2.0)), CornerRadius::same(12), Color32::from_black_alpha(14));
    p.rect_filled(rect, CornerRadius::same(12), spec.accent);

    let body_rect = Rect::from_min_max(Pos2::new(rect.min.x + 5.0, rect.min.y + 0.5), Pos2::new(rect.max.x - 0.5, rect.max.y - 0.5));
    let body_cr = CornerRadius { nw: 7, sw: 7, ne: 12, se: 12 };
    p.rect_filled(body_rect, body_cr, Color32::WHITE);

    let alpha_left = if hov { 62 } else { 36 };
    let left_col = Color32::from_rgba_unmultiplied(spec.accent.r(), spec.accent.g(), spec.accent.b(), alpha_left);
    let right_col = Color32::from_rgba_unmultiplied(spec.accent.r(), spec.accent.g(), spec.accent.b(), if hov { 10 } else { 0 });

    let mut mesh = egui::Mesh::default();
    let grad_rect = body_rect.shrink(2.0);
    mesh.colored_vertex(grad_rect.left_top(), left_col);
    mesh.colored_vertex(grad_rect.right_top(), right_col);
    mesh.colored_vertex(grad_rect.right_bottom(), right_col);
    mesh.colored_vertex(grad_rect.left_bottom(), left_col);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    p.rect_stroke(rect, CornerRadius::same(12), border, egui::StrokeKind::Inside);

    let badge_rect = Rect::from_min_size(rect.min + Vec2::new(18.0, 18.0), Vec2::new(138.0, 22.0));
    p.rect_filled(badge_rect, CornerRadius::same(5), spec.accent);
    p.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        spec.badge,
        egui::FontId::proportional(10.5),
        Color32::WHITE,
    );
    p.text(
        rect.min + Vec2::new(18.0, 56.0),
        egui::Align2::LEFT_TOP,
        spec.title,
        egui::FontId::proportional(16.5),
        Color32::from_rgb(18, 22, 32),
    );
    let galley = p.layout(
        spec.desc.to_string(),
        egui::FontId::proportional(13.0),
        Color32::from_rgb(88, 96, 112),
        w - 34.0,
    );
    p.galley(rect.min + Vec2::new(18.0, 86.0), galley, Color32::GRAY);
    resp.clicked()
}
pub fn draw_home_hub(
    ui: &mut egui::Ui,
    recents: &[PathBuf],
    has_open_tabs: bool,
    custom_fonts_count: usize,
) -> Option<(HubAction, bool, bool)> {
    let mut result = None;
    let mut open_fonts_dir = false;
    egui::ScrollArea::vertical().show(ui, |ui| {
        let max_w = 720.0_f32;
        let pad_x = ((ui.available_width() - max_w) * 0.5).max(24.0);
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(pad_x);
            ui.vertical(|ui| {
                ui.set_max_width(max_w);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Mtk · Documents").size(24.0).strong().color(Color32::from_rgb(20, 24, 34)));
                    ui.add_space(16.0);
                    if has_open_tabs && ui.button("Back to Editor").clicked() {
                        result = Some((HubAction::NewDoc, true, false));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let flbl = if custom_fonts_count > 0 {
                            format!("Custom Fonts ({custom_fonts_count})")
                        } else {
                            "Fonts Folder".into()
                        };
                        if ui.button(flbl).on_hover_text("Open fonts/ folder next to executable (auto-loads .ttf and .otf)").clicked() {
                            open_fonts_dir = true;
                        }
                    });
                });
                ui.label(RichText::new("Local-first document suite — no cloud, no subscriptions, no hidden risks").size(13.5).color(Color32::from_rgb(100, 108, 122)));
                ui.add_space(16.0);

                let gap = 14.0;
                let tile_w = ((max_w - gap * 2.0) / 3.0).floor();

                ui.label(RichText::new("CREATE & LAYOUT").size(11.5).strong().color(Color32::from_rgb(110, 118, 132)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for spec in &ROW_CREATE {
                        if draw_tile(ui, spec, tile_w) {
                            result = Some((spec.act, false, false));
                        }
                    }
                });

                ui.add_space(20.0);
                ui.label(RichText::new("ASSEMBLY & SECURITY").size(11.5).strong().color(Color32::from_rgb(110, 118, 132)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for spec in &ROW_SECURITY {
                        if draw_tile(ui, spec, tile_w) {
                            result = Some((spec.act, false, false));
                        }
                    }
                });

                if !recents.is_empty() {
                    ui.add_space(24.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(RichText::new("RECENT DOCUMENTS").size(11.5).strong().color(Color32::from_rgb(110, 118, 132)));
                    ui.add_space(6.0);
                    for (idx, p) in recents.iter().enumerate() {
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("Файл");
                        let full = p.display().to_string();
                        ui.horizontal(|ui| {
                            if ui.link(RichText::new(format!("📄 {name}")).strong()).clicked() {
                                result = Some((HubAction::OpenRecent(idx), false, false));
                            }
                            ui.label(RichText::new(full).size(11.5).color(Color32::GRAY));
                        });
                    }
                }
            });
        });
    });
    if open_fonts_dir {
        return Some((HubAction::NewDoc, false, true));
    }
    result
}
