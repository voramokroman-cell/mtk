use crate::clipboard::{
    backspace_action, copy_selection, delete_selection, has_selection, insert_text, move_cursor,
    paste_clipboard, selection_for_block, split_paragraph_on_enter,
};
use crate::fonts::resolve_font_id;
use crate::i18n::Lang;
use crate::model::{DocBlock, DocumentState, ImageLayer, PageGeometry};
use crate::mtk_layout::{build_mtk_sheets, BoxContent, MtkSheet};
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;

pub const BASE_ZOOM: f32 = 3.1;

#[derive(Clone, Debug)]
pub enum RenderItem {
    TextSpan {
        block_idx: usize,
        char_start: usize,
        text: String,
        bold: bool,
        italic: bool,
        font_pt: f32,
        font_name: String,
        color: Option<[u8; 3]>,
        hidden_layer: bool,
    },
    Image {
        block_idx: usize,
        img_id: u64,
        w_px: usize,
        h_px: usize,
        rgba: std::sync::Arc<Vec<u8>>,
        layer: ImageLayer,
    },
    TableCell {
        text: String,
        borders: bool,
    },
    VectorLine {
        x0_mm: f32,
        y0_mm: f32,
        x1_mm: f32,
        y1_mm: f32,
        is_blue: bool,
    },
}
#[derive(Clone, Debug)]
pub struct PositionedItem {
    pub x_mm: f32,
    pub y_mm: f32,
    pub w_mm: f32,
    pub h_mm: f32,
    pub item: RenderItem,
}

#[derive(Clone, Debug)]
pub struct SheetV2 {
    pub geom: PageGeometry,
    pub items: Vec<PositionedItem>,
    pub has_text: bool,
}

#[derive(Clone, Copy, Debug)]
enum SnapGuide {
    Vertical(f32),
    Horizontal(f32),
}

pub struct ArtistV2 {
    pub sheets: Vec<SheetV2>,
    pub zoom: f32,
    pub settled_zoom: f32,
    pub zoom_timer: f32,
    pub current_page: usize,
    pub selected_img: Option<usize>,
    pub redact_mode: bool,
    pub show_xray_overlay: bool,
    pub show_edit_warning: bool,
    pub dirty: bool,
    redact_drag: Option<(usize, Pos2, Pos2)>,
    drag_img: Option<(usize, Vec2, f32, f32)>,
    resize_img: Option<(usize, Pos2, f32, f32)>,
    active_guides: Vec<(usize, SnapGuide)>,
    tex_cache: HashMap<u64, TextureHandle>,
}
impl Default for ArtistV2 {
    fn default() -> Self {
        Self {
            sheets: Vec::new(),
            zoom: BASE_ZOOM,
            settled_zoom: BASE_ZOOM,
            zoom_timer: 0.0,
            current_page: 0,
            selected_img: None,
            redact_mode: false,
            show_xray_overlay: false,
            show_edit_warning: false,
            dirty: true,
            redact_drag: None,
            drag_img: None,
            resize_img: None,
            active_guides: Vec::new(),
            tex_cache: HashMap::new(),
        }
    }
}

impl ArtistV2 {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn ensure_layout(&mut self, ctx: &egui::Context, doc: &DocumentState) {
        if !self.dirty && !self.sheets.is_empty() {
            return;
        }
        let m_fn = |ch: char, pt: f32, bold: bool, italic: bool, fname: &str| -> f32 {
            let fid = resolve_font_id(fname, bold, italic, pt, BASE_ZOOM);
            let px = ctx.fonts(|f| f.glyph_width(&fid, ch));
            px / BASE_ZOOM
        };
        let mtk_sheets = build_mtk_sheets(doc, &m_fn);
        self.sheets.clear();
        for sh in mtk_sheets {
            let mut items = Vec::with_capacity(sh.lines.len() + sh.boxes.len());
            let mut has_text = false;
            for ln in sh.lines {
                items.push(PositionedItem {
                    x_mm: ln.x0_mm.min(ln.x1_mm),
                    y_mm: ln.y0_mm.min(ln.y1_mm),
                    w_mm: (ln.x1_mm - ln.x0_mm).abs().max(0.2),
                    h_mm: (ln.y1_mm - ln.y0_mm).abs().max(0.2),
                    item: RenderItem::VectorLine {
                        x0_mm: ln.x0_mm, y0_mm: ln.y0_mm, x1_mm: ln.x1_mm, y1_mm: ln.y1_mm, is_blue: ln.is_blue,
                    },
                });
            }
            for bx in sh.boxes {
                match bx.content {
                    BoxContent::Text { block_idx, char_start, text, bold, italic, font_pt, font_name, color, hidden_layer } => {
                        if !text.trim().is_empty() { has_text = true; }
                        items.push(PositionedItem {
                            x_mm: bx.x_mm, y_mm: bx.y_mm, w_mm: bx.w_mm, h_mm: bx.h_mm,
                            item: RenderItem::TextSpan { block_idx, char_start, text, bold, italic, font_pt, font_name, color, hidden_layer },
                        });
                    }
                    BoxContent::Img { block_idx, im } => {
                        items.push(PositionedItem {
                            x_mm: bx.x_mm, y_mm: bx.y_mm, w_mm: bx.w_mm, h_mm: bx.h_mm,
                            item: RenderItem::Image { block_idx, img_id: im.id, w_px: im.width_px, h_px: im.height_px, rgba: im.rgba, layer: im.layer },
                        });
                    }
                    BoxContent::Cell { text, borders, .. } => {
                        if !text.trim().is_empty() { has_text = true; }
                        items.push(PositionedItem {
                            x_mm: bx.x_mm, y_mm: bx.y_mm, w_mm: bx.w_mm, h_mm: bx.h_mm,
                            item: RenderItem::TableCell { text, borders },
                        });
                    }
                }
            }
            self.sheets.push(SheetV2 { geom: sh.geom, items, has_text });
        }
        self.dirty = false;
    }

    pub fn to_mtk_sheets(&self, ctx: &egui::Context, doc: &DocumentState) -> Vec<MtkSheet> {
        let m_fn = |ch: char, pt: f32, bold: bool, italic: bool, fname: &str| -> f32 {
            let fid = resolve_font_id(fname, bold, italic, pt, BASE_ZOOM);
            let px = ctx.fonts(|f| f.glyph_width(&fid, ch));
            px / BASE_ZOOM
        };
        build_mtk_sheets(doc, &m_fn)
    }
    fn get_or_upload_tex(&mut self, ctx: &egui::Context, id: u64, w: usize, h: usize, rgba: &[u8]) -> TextureHandle {
        if let Some(t) = self.tex_cache.get(&id) {
            return t.clone();
        }
        let img = ColorImage::from_rgba_unmultiplied([w.max(1), h.max(1)], rgba);
        let tex = ctx.load_texture(format!("mtk_v2_{id}"), img, TextureOptions::LINEAR);
        self.tex_cache.insert(id, tex.clone());
        tex
    }

    fn apply_magnetic_snap(
        &mut self,
        si: usize,
        nx: f32,
        ny: f32,
        w_mm: f32,
        h_mm: f32,
        alt_held: bool,
    ) -> (f32, f32) {
        self.active_guides.clear();
        if alt_held {
            return (nx, ny);
        }
        let Some(sh) = self.sheets.get(si) else {
            return (nx, ny);
        };
        let thr = (6.0 / self.zoom).clamp(0.4, 2.5);
        let mut x_anchors = vec![
            0.0,
            sh.geom.margin_left_mm,
            sh.geom.width_mm - sh.geom.margin_right_mm,
            sh.geom.width_mm,
            sh.geom.width_mm * 0.5,
        ];
        let mut y_anchors = vec![
            0.0,
            sh.geom.margin_top_mm,
            sh.geom.height_mm - sh.geom.margin_bottom_mm,
            sh.geom.height_mm,
            sh.geom.height_mm * 0.5,
        ];
        for pi in &sh.items {
            match &pi.item {
                RenderItem::Image { .. } | RenderItem::TableCell { .. } => {
                    x_anchors.push(pi.x_mm);
                    x_anchors.push(pi.x_mm + pi.w_mm);
                    y_anchors.push(pi.y_mm);
                    y_anchors.push(pi.y_mm + pi.h_mm);
                }
                _ => {}
            }
        }
        let mut best_x = nx;
        let mut best_dx = thr;
        let mut guide_x = None;
        for &ax in &x_anchors {
            for (cand_x, edge_x) in [(ax, ax), (ax - w_mm, ax), (ax - w_mm * 0.5, ax)] {
                let d = (nx - cand_x).abs();
                if d < best_dx {
                    best_dx = d;
                    best_x = cand_x;
                    guide_x = Some(edge_x);
                }
            }
        }
        let mut best_y = ny;
        let mut best_dy = thr;
        let mut guide_y = None;
        for &ay in &y_anchors {
            for (cand_y, edge_y) in [(ay, ay), (ay - h_mm, ay), (ay - h_mm * 0.5, ay)] {
                let d = (ny - cand_y).abs();
                if d < best_dy {
                    best_dy = d;
                    best_y = cand_y;
                    guide_y = Some(edge_y);
                }
            }
        }
        if let Some(gx) = guide_x { self.active_guides.push((si, SnapGuide::Vertical(gx))); }
        if let Some(gy) = guide_y { self.active_guides.push((si, SnapGuide::Horizontal(gy))); }
        (best_x, best_y)
    }
    pub fn show(&mut self, ui: &mut egui::Ui, doc: &mut DocumentState, lang: Lang) {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if self.zoom_timer > 0.0 {
            self.zoom_timer = (self.zoom_timer - dt).max(0.0);
            if self.zoom_timer == 0.0 {
                self.settled_zoom = self.zoom;
            }
            ui.ctx().request_repaint();
        }
        if ui.input(|i| i.modifiers.ctrl) {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 0.1 {
                const STEPS: &[f32] = &[0.25, 0.50, 0.75, 0.90, 1.00, 1.20, 1.50, 2.00, 2.50, 3.00, 4.00];
                let cur_pct = self.zoom / BASE_ZOOM;
                let next_pct = if scroll > 0.0 {
                    STEPS.iter().copied().find(|&st| st > cur_pct + 0.02).unwrap_or(4.00)
                } else {
                    STEPS.iter().rev().copied().find(|&st| st < cur_pct - 0.02).unwrap_or(0.25)
                };
                self.zoom = next_pct * BASE_ZOOM;
                self.settled_zoom = self.zoom;
                self.zoom_timer = 0.0;
            }
        }
        let is_pdf = doc.blocks.iter().any(|b| matches!(b, DocBlock::Para(p) if p.pos_mm.is_some()));
        if self.show_edit_warning {
            egui::Frame::new()
                .fill(Color32::from_rgb(254, 243, 199))
                .stroke(Stroke::new(1.0, Color32::from_rgb(245, 158, 11)))
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(lang.pick(
                            "Warning: editing text may shift original layout and line wraps.",
                            "Внимание: при изменении текста оригинальная вёрстка и переносы могут сместиться.",
                        )).color(Color32::from_rgb(146, 64, 14)).size(12.5).strong());
                        if ui.small_button("OK").clicked() {
                            self.show_edit_warning = false;
                        }
                    });
                });
        }
        self.handle_keyboard(ui.ctx(), doc, is_pdf);
        self.ensure_layout(ui.ctx(), doc);
        let z = self.zoom;
        let text_z = self.settled_zoom.min(12.5);
        let mut new_img_pos: Option<(usize, f32, f32)> = None;
        let mut new_img_size: Option<(usize, f32, f32)> = None;
        let mut clicked_span: Option<(usize, usize, bool)> = None;
        let mut clicked_img: Option<(usize, usize, Vec2, f32, f32)> = None;
        let mut clicked_resize: Option<(usize, Pos2, f32, f32)> = None;
        let alt_held = ui.input(|i| i.modifiers.alt);

        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let avail_w = ui.available_width();
            for si in 0..self.sheets.len() {
                let sh_geom = self.sheets[si].geom.clone();
                let sh_has_text = self.sheets[si].has_text;
                let (pw, ph) = (sh_geom.width_mm * z, sh_geom.height_mm * z);
                let pad_x = ((avail_w - pw) * 0.5).max(24.0);
                let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w.max(pw + 48.0), ph + 28.0), egui::Sense::hover());
                let rect = Rect::from_min_size(Pos2::new(row_rect.min.x + pad_x, row_rect.min.y + 14.0), Vec2::new(pw, ph));
                if rect.intersects(ui.clip_rect()) {
                    self.current_page = si;
                }
                let resp = ui.interact(rect, ui.id().with(("sheet_v2", si)), egui::Sense::click_and_drag());
                let painter = ui.painter_at(rect.expand(4.0));
                painter.rect_filled(rect.translate(Vec2::new(3.0, 4.0)), CornerRadius::ZERO, Color32::from_black_alpha(30));
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
                painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_rgb(185, 192, 204)), egui::StrokeKind::Outside);
                if doc.show_margin_guides && (sh_geom.margin_left_mm > 0.5 || sh_geom.margin_top_mm > 0.5) {
                    let mrect = Rect::from_min_max(
                        Pos2::new(rect.min.x + sh_geom.margin_left_mm * z, rect.min.y + sh_geom.margin_top_mm * z),
                        Pos2::new(rect.max.x - sh_geom.margin_right_mm * z, rect.max.y - sh_geom.margin_bottom_mm * z),
                    );
                    painter.rect_stroke(mrect, CornerRadius::ZERO, Stroke::new(0.7, Color32::from_rgba_unmultiplied(148, 163, 184, 110)), egui::StrokeKind::Inside);
                }

                let mut img_list = Vec::new();
                for pi in &self.sheets[si].items {
                    if let RenderItem::Image { block_idx, img_id, w_px, h_px, rgba, layer } = &pi.item {
                        let irect = Rect::from_min_size(Pos2::new(rect.min.x + pi.x_mm * z, rect.min.y + pi.y_mm * z), Vec2::new(pi.w_mm * z, pi.h_mm * z));
                        img_list.push((*block_idx, *img_id, *w_px, *h_px, rgba.clone(), *layer, irect, pi.x_mm, pi.y_mm, pi.w_mm, pi.h_mm));
                    }
                }
                for (_, img_id, w_px, h_px, rgba, layer, irect, _, _, _, _) in &img_list {
                    if !layer.is_overlay() {
                        let tex = self.get_or_upload_tex(ui.ctx(), *img_id, *w_px, *h_px, rgba);
                        painter.image(tex.id(), *irect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        if self.show_xray_overlay {
                            let col = if !sh_has_text && matches!(layer, ImageLayer::Underlay) {
                                Color32::from_rgb(217, 119, 6)
                            } else {
                                Color32::from_rgb(220, 38, 38)
                            };
                            painter.rect_stroke(*irect, CornerRadius::ZERO, Stroke::new(1.2, col), egui::StrokeKind::Inside);
                        }
                    }
                }
                for pi in &self.sheets[si].items {
                    let irect = Rect::from_min_size(Pos2::new(rect.min.x + pi.x_mm * z, rect.min.y + pi.y_mm * z), Vec2::new(pi.w_mm * z, pi.h_mm * z));
                    match &pi.item {
                        RenderItem::VectorLine { x0_mm, y0_mm, x1_mm, y1_mm, is_blue } => {
                            let p0 = Pos2::new(rect.min.x + x0_mm * z, rect.min.y + y0_mm * z);
                            let p1 = Pos2::new(rect.min.x + x1_mm * z, rect.min.y + y1_mm * z);
                            let col = if *is_blue { Color32::from_rgb(30, 64, 175) } else { Color32::from_rgb(35, 40, 50) };
                            painter.line_segment([p0, p1], Stroke::new((0.35 * z).max(0.8), col));
                        }
                        RenderItem::TableCell { text, borders } => {
                            if *borders {
                                painter.rect_stroke(irect, CornerRadius::ZERO, Stroke::new(0.8, Color32::from_rgb(70, 75, 85)), egui::StrokeKind::Inside);
                            }
                            let fid = resolve_font_id("PT Astra Serif", false, false, 10.5, text_z);
                            painter.text(Pos2::new(irect.min.x + 1.5 * z, irect.min.y + 1.2 * z), egui::Align2::LEFT_TOP, text, fid, Color32::from_rgb(20, 22, 28));
                            if self.show_xray_overlay && !text.trim().is_empty() {
                                painter.rect_stroke(irect, CornerRadius::ZERO, Stroke::new(0.8, Color32::from_rgba_unmultiplied(37, 99, 235, 160)), egui::StrokeKind::Inside);
                            }
                        }
                        RenderItem::TextSpan { block_idx, char_start, text, bold, italic, font_pt, font_name, color, hidden_layer } => {
                            if *hidden_layer && !self.show_xray_overlay { continue; }
                            if *hidden_layer && !self.show_xray_overlay { continue; }

let fid = resolve_font_id(font_name, *bold, *italic, *font_pt, text_z);
                            let base_col = color.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or(Color32::from_rgb(20, 22, 28));
                            let col = if *hidden_layer { Color32::from_rgba_unmultiplied(220, 38, 38, 175) } else { base_col };
                            let len = text.chars().count();
                            let cw = if len > 0 { irect.width() / len as f32 } else { 2.0 };
                            if let Some((s0, s1)) = selection_for_block(doc, *block_idx) {
                                let a = s0.max(*char_start);
                                let b = s1.min(*char_start + len);
                                if a < b {
                                    let srect = Rect::from_min_max(
                                        Pos2::new(irect.min.x + (a - *char_start) as f32 * cw, irect.min.y),
                                        Pos2::new(irect.min.x + (b - *char_start) as f32 * cw, irect.max.y),
                                    );
                                    painter.rect_filled(srect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(59, 130, 246, 85));
                                }
                            }
                            if !doc.search_query.is_empty() {
                                let q = doc.search_query.to_lowercase();
                                let low = text.to_lowercase();
                                if let Some(bpos) = low.find(&q) {
                                    let c0 = low[..bpos].chars().count();
                                    let c1 = c0 + q.chars().count();
                                    let hrect = Rect::from_min_max(
                                        Pos2::new(irect.min.x + c0 as f32 * cw, irect.min.y),
                                        Pos2::new(irect.min.x + c1 as f32 * cw, irect.max.y),
                                    );
                                    painter.rect_filled(hrect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(250, 204, 21, 140));
                                }
                            }
                            painter.text(irect.min, egui::Align2::LEFT_TOP, text, fid, col);
                            if self.show_xray_overlay {
                                if *hidden_layer {
                                    painter.rect_filled(irect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(220, 38, 38, 45));
                                    painter.rect_stroke(irect, CornerRadius::ZERO, Stroke::new(1.1, Color32::from_rgb(220, 38, 38)), egui::StrokeKind::Inside);
                                } else if !text.trim().is_empty() {
                                    painter.rect_stroke(irect, CornerRadius::ZERO, Stroke::new(0.8, Color32::from_rgba_unmultiplied(37, 99, 235, 160)), egui::StrokeKind::Inside);
                                }
                            }
                            if doc.cursor_block == *block_idx && doc.cursor_char >= *char_start && doc.cursor_char <= *char_start + len {
                                let cx = irect.min.x + (doc.cursor_char - *char_start) as f32 * cw;
                                painter.line_segment([Pos2::new(cx, irect.min.y), Pos2::new(cx, irect.max.y)], Stroke::new(1.5, Color32::from_rgb(37, 99, 235)));
                            }
                        }
                        RenderItem::Image { .. } => {}
                    }
                }
                for (block_idx, img_id, w_px, h_px, rgba, layer, irect, _, _, _, _) in &img_list {
                    if layer.is_overlay() {
                        let tex = self.get_or_upload_tex(ui.ctx(), *img_id, *w_px, *h_px, rgba);
                        painter.image(tex.id(), *irect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        if self.show_xray_overlay {
                            painter.rect_stroke(*irect, CornerRadius::ZERO, Stroke::new(1.2, Color32::from_rgb(220, 38, 38)), egui::StrokeKind::Inside);
                        }
                    }
                    if self.selected_img == Some(*block_idx) {
                        painter.rect_stroke(*irect, CornerRadius::ZERO, Stroke::new(1.5, Color32::from_rgb(37, 99, 235)), egui::StrokeKind::Outside);
                        let hrect = Rect::from_center_size(irect.max, Vec2::splat(9.0));
                        painter.rect_filled(hrect, CornerRadius::same(2), Color32::from_rgb(37, 99, 235));
                    }
                }

                for &(gs_si, guide) in &self.active_guides {
                    if gs_si == si {
                        let gcol = Color32::from_rgb(6, 182, 212);
                        match guide {
                            SnapGuide::Vertical(gx) => {
                                let sx = rect.min.x + gx * z;
                                painter.line_segment([Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.max.y)], Stroke::new(1.1, gcol));
                            }
                            SnapGuide::Horizontal(gy) => {
                                let sy = rect.min.y + gy * z;
                                painter.line_segment([Pos2::new(rect.min.x, sy), Pos2::new(rect.max.x, sy)], Stroke::new(1.1, gcol));
                            }
                        }
                    }
                }
                for &(rsi, rx, ry, rw, rh) in &doc.redactions {
                    if rsi == si {
                        let rrect = Rect::from_min_size(Pos2::new(rect.min.x + rx * z, rect.min.y + ry * z), Vec2::new(rw * z, rh * z));
                        painter.rect_filled(rrect, CornerRadius::ZERO, Color32::from_rgb(15, 15, 18));
                        painter.rect_stroke(rrect, CornerRadius::ZERO, Stroke::new(1.0, Color32::from_rgb(220, 38, 38)), egui::StrokeKind::Inside);
                    }
                }
                if let Some((dsi, p0, p1)) = self.redact_drag {
                    if dsi == si {
                        painter.rect_filled(Rect::from_two_pos(p0, p1), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(15, 15, 18, 210));
                    }
                }

                if self.redact_mode {
                    if resp.drag_started() {
                        if let Some(p) = resp.interact_pointer_pos() { self.redact_drag = Some((si, p, p)); }
                    }
                    if resp.dragged() {
                        if let (Some((_, _, ref mut p1)), Some(p)) = (&mut self.redact_drag, resp.interact_pointer_pos()) { *p1 = p; }
                    }
                    if resp.drag_stopped() {
                        if let Some((dsi, p0, p1)) = self.redact_drag.take() {
                            if dsi == si {
                                let r = Rect::from_two_pos(p0, p1);
                                if r.width() > 3.0 && r.height() > 3.0 {
                                    doc.push_undo();
                                    doc.redactions.push((si, (r.min.x - rect.min.x) / z, (r.min.y - rect.min.y) / z, r.width() / z, r.height() / z));
                                }
                            }
                        }
                    }
                } else {
                    if resp.drag_started() {
                        if let Some(p) = resp.interact_pointer_pos() {
                            let mut hit_img = false;
                            for (bidx, _, _, _, _, _, irect, _ix, _iy, iw, ih) in img_list.iter().rev() {
                                let hrect = Rect::from_center_size(irect.max, Vec2::splat(14.0));
                                if self.selected_img == Some(*bidx) && hrect.contains(p) {
                                    clicked_resize = Some((*bidx, p, *iw, *ih));
                                    hit_img = true;
                                    break;
                                }
                                if irect.contains(p) {
                                    clicked_img = Some((si, *bidx, p - irect.min, *iw, *ih));
                                    hit_img = true;
                                    break;
                                }
                            }
                            if !hit_img {
                                self.selected_img = None;
                                if let Some((bi, ch)) = self.hit_test_text(si, rect, p, z) {
                                    clicked_span = Some((bi, ch, false));
                                }
                            }
                        }
                    }
                    if resp.dragged() {
                        if let Some(p) = resp.interact_pointer_pos() {
                            if let Some((bidx, off, iw, ih)) = self.drag_img {
                                let raw_x = ((p.x - off.x - rect.min.x) / z).clamp(0.0, (sh_geom.width_mm - iw).max(0.0));
                                let raw_y = ((p.y - off.y - rect.min.y) / z).clamp(0.0, (sh_geom.height_mm - ih).max(0.0));
                                let (nx, ny) = self.apply_magnetic_snap(si, raw_x, raw_y, iw, ih, alt_held);
                                new_img_pos = Some((bidx, nx, ny));
                            } else if let Some((bidx, p0, w0, h0)) = self.resize_img {
                                let nw = (w0 + (p.x - p0.x) / z).clamp(8.0, sh_geom.width_mm);
                                let nh = (h0 + (p.y - p0.y) / z).clamp(8.0, sh_geom.height_mm);
                                new_img_size = Some((bidx, nw, nh));
                            } else if let Some((bi, ch)) = self.hit_test_text(si, rect, p, z) {
                                clicked_span = Some((bi, ch, true));
                            }
                        }
                    }
                    if resp.drag_stopped() {
                        self.drag_img = None;
                        self.resize_img = None;
                        self.active_guides.clear();
                    }
                    if resp.clicked() {
                        if let Some(p) = resp.interact_pointer_pos() {
                            let mut hit_img = None;
                            for (bidx, _, _, _, _, _, irect, _, _, _, _) in img_list.iter().rev() {
                                if irect.contains(p) { hit_img = Some(*bidx); break; }
                            }
                            if let Some(bi) = hit_img {
                                self.selected_img = Some(bi);
                            } else {
                                self.selected_img = None;
                                if let Some((bi, ch)) = self.hit_test_text(si, rect, p, z) {
                                    clicked_span = Some((bi, ch, false));
                                }
                            }
                        }
                    }
                }
            }
        });

        if let Some((si, bidx, off, iw, ih)) = clicked_img {
            doc.push_undo();
            self.selected_img = Some(bidx);
            self.drag_img = Some((bidx, off, iw, ih));
            if let Some(DocBlock::Img(im)) = doc.blocks.get_mut(bidx) { im.page = si; }
        }
        if let Some((bidx, p0, w0, h0)) = clicked_resize {
            doc.push_undo();
            self.resize_img = Some((bidx, p0, w0, h0));
        }
        if let Some((bidx, nx, ny)) = new_img_pos {
            if let Some(DocBlock::Img(im)) = doc.blocks.get_mut(bidx) { im.x_mm = nx; im.y_mm = ny; }
            self.dirty = true;
        }
        if let Some((bidx, nw, nh)) = new_img_size {
            if let Some(DocBlock::Img(im)) = doc.blocks.get_mut(bidx) { im.w_mm = nw; im.h_mm = nh; }
            self.dirty = true;
        }
        if let Some((bi, ch, extend)) = clicked_span {
            if extend {
                if doc.anchor.is_none() { doc.anchor = Some((doc.cursor_block, doc.cursor_char)); }
            } else {
                doc.anchor = None;
            }
            doc.cursor_block = bi;
            doc.cursor_char = ch;
        }
    }
    fn hit_test_text(&self, si: usize, sheet_rect: Rect, pos: Pos2, z: f32) -> Option<(usize, usize)> {
        let sh = self.sheets.get(si)?;
        let mut best: Option<(f32, usize, usize)> = None;
        for pi in &sh.items {
            if let RenderItem::TextSpan { block_idx, char_start, text, .. } = &pi.item {
                let srect = Rect::from_min_size(Pos2::new(sheet_rect.min.x + pi.x_mm * z, sheet_rect.min.y + pi.y_mm * z), Vec2::new(pi.w_mm * z, pi.h_mm * z));
                let dy = if pos.y < srect.min.y { srect.min.y - pos.y } else if pos.y > srect.max.y { pos.y - srect.max.y } else { 0.0 };
                if dy > 16.0 { continue; }
                let len = text.chars().count();
                let rel_x = (pos.x - srect.min.x).clamp(0.0, srect.width());
                let off = if len > 0 && srect.width() > 0.1 { ((rel_x / srect.width()) * len as f32).round() as usize } else { 0 };
                let dx = if pos.x < srect.min.x { srect.min.x - pos.x } else if pos.x > srect.max.x { pos.x - srect.max.x } else { 0.0 };
                let score = dy * 4.0 + dx;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, *block_idx, char_start + off.min(len)));
                }
            }
        }
        best.map(|(_, bi, ch)| (bi, ch))
    }
    fn handle_keyboard(&mut self, ctx: &egui::Context, doc: &mut DocumentState, _is_pdf: bool) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        let mods = ctx.input(|i| i.modifiers);
        let mut changed = false;
        for ev in events {
            match ev {
                egui::Event::Text(t) if !mods.ctrl && !mods.alt => {
                    if !t.chars().all(|c| c.is_control()) {
                        doc.push_undo();
                        delete_selection(doc);
                        insert_text(doc, &t);
                        changed = true;
                        if crate::clipboard::unlock_pdf_to_flow(doc) {
    self.show_edit_warning = true;
}
                    }
                }
                egui::Event::Key { key, pressed: true, .. } => match key {
                    egui::Key::Enter => {
                        split_paragraph_on_enter(doc);
                        changed = true;
                       if crate::clipboard::unlock_pdf_to_flow(doc) {
    self.show_edit_warning = true;
}
                    }
                    egui::Key::Backspace => {
                        backspace_action(doc);
                        changed = true;
                        if crate::clipboard::unlock_pdf_to_flow(doc) {
    self.show_edit_warning = true;
}
                    }
                    egui::Key::Delete => {
                        if let Some(bi) = self.selected_img.take() {
                            if bi < doc.blocks.len() { doc.push_undo(); doc.blocks.remove(bi); changed = true; }
                        } else if has_selection(doc) {
                            doc.push_undo(); delete_selection(doc); changed = true; if crate::clipboard::unlock_pdf_to_flow(doc) { self.show_edit_warning = true; }
                        }
                    }
                    egui::Key::ArrowLeft => move_cursor(doc, -1, 0, mods.shift),
                    egui::Key::ArrowRight => move_cursor(doc, 1, 0, mods.shift),
                    egui::Key::ArrowUp => move_cursor(doc, 0, -1, mods.shift),
                    egui::Key::ArrowDown => move_cursor(doc, 0, 1, mods.shift),
                    egui::Key::Z if mods.ctrl => { if doc.undo() { changed = true; } }
                    egui::Key::C if mods.ctrl => copy_selection(doc),
                    egui::Key::V if mods.ctrl => { paste_clipboard(doc); changed = true; if crate::clipboard::unlock_pdf_to_flow(doc) { self.show_edit_warning = true; } }
                    _ => {}
                },
                _ => {}
            }
        }
        if changed {
            self.dirty = true;
        }
    }
}
