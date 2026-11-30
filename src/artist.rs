use crate::clipboard::{
    backspace_action, copy_selection, delete_selection, has_selection, insert_text, move_cursor,
    paste_clipboard, selection_for_block, split_paragraph_on_enter, style_selection,
};
use crate::fonts::font_id;
use crate::model::{DocBlock, DocumentState};
use crate::mtk_layout::{build_mtk_sheets, BoxContent, MtkSheet};
use eframe::egui::{self, Color32, ColorImage, Key, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;

pub struct Artist {
    pub tex_cache: HashMap<String, TextureHandle>,
    pub selected_img: Option<usize>,
    pub drag_img: Option<(usize, bool, Vec2)>,
    pub drag_margin: Option<u8>,
    pub drag_text: bool,
    pub active_page: usize,
    pub scroll_to_page: Option<usize>,
    pub zoom_mul: f32,
    pub last_sheets: Vec<MtkSheet>,
    pub layout_dirty: bool,
    pub drag_redact: Option<(usize, Pos2, Pos2)>,
}

impl Default for Artist {
    fn default() -> Self {
        Self {
            tex_cache: HashMap::new(),
            selected_img: None,
            drag_img: None,
            drag_margin: None,
            drag_text: false,
            active_page: 0,
            scroll_to_page: None,
            zoom_mul: 1.0,
            last_sheets: Vec::new(),
            layout_dirty: true,
            drag_redact: None,
        }
    }
}
impl Artist {
    pub fn reset_view(&mut self) {
        self.tex_cache.clear();
        self.selected_img = None;
        self.drag_img = None;
        self.drag_margin = None;
        self.drag_text = false;
        self.active_page = 0;
        self.last_sheets.clear();
        self.layout_dirty = true;
        self.drag_redact = None;
    }

    pub fn invalidate_layout(&mut self) {
        self.layout_dirty = true;
    }

    pub fn ensure_sheets<'a>(&'a mut self, ctx: &egui::Context, doc: &DocumentState) -> &'a [MtkSheet] {
        if self.layout_dirty || self.last_sheets.is_empty() {
            let m_fn = |ch: char, pt: f32, bold: bool, italic: bool, fname: &str| -> f32 {
                let fid = font_id(fname, pt * (10.0 / 2.8346), bold, italic);
                ctx.fonts(|f| f.glyph_width(&fid, ch)) / 10.0
            };
            self.last_sheets = build_mtk_sheets(doc, &m_fn);
            self.layout_dirty = false;
        }
        &self.last_sheets
    }

    pub fn draw_canvas(&mut self, ctx: &egui::Context, doc: &mut DocumentState, redact_mode: bool) {
        let mut out_of_bounds = false;
        for b in &doc.blocks {
            if let DocBlock::Img(im) = b {
                if im.is_stamp {
                    continue;
                }
                let g = doc.geom.for_page(im.page, &doc.landscape_pages);
                if im.x_mm < g.margin_left_mm - 0.5
                    || im.y_mm < g.margin_top_mm - 0.5
                    || im.x_mm + im.w_mm > g.width_mm - g.margin_right_mm + 0.5
                    || im.y_mm + im.h_mm > g.height_mm - g.margin_bottom_mm + 0.5
                {
                    out_of_bounds = true;
                }
            }
        }
        if out_of_bounds {
            egui::Area::new(egui::Id::new("mtk_warn_overlay"))
                .fixed_pos(Pos2::new(185.0, 82.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(255, 241, 241, 235))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(220, 80, 80)))
                        .corner_radius(6.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.colored_label(
                                Color32::from_rgb(190, 35, 35),
                                "! Картинка выходит за границы полей",
                            );
                        });
                });
        }
        let (zoom_d, scroll_y, ctrl_held) = ctx.input(|i| {
            (i.zoom_delta(), i.raw_scroll_delta.y, i.modifiers.command || i.modifiers.ctrl)
        });
        if (zoom_d - 1.0).abs() > 0.001 {
            self.zoom_mul = (self.zoom_mul * zoom_d).clamp(0.45, 2.5);
        } else if ctrl_held && scroll_y.abs() > 0.1 {
            let factor = if scroll_y > 0.0 { 1.1 } else { 0.9 };
            self.zoom_mul = (self.zoom_mul * factor).clamp(0.45, 2.5);
        }

        if !ctx.wants_keyboard_input() {
            let evs = ctx.input(|i| i.events.clone());
            for ev in evs {
                match ev {
                    egui::Event::Text(t) => {
                        if !t.chars().all(|c| c.is_control()) {
                            doc.push_undo();
                            delete_selection(doc);
                            insert_text(doc, &t);
                            self.layout_dirty = true;
                        }
                    }
                    egui::Event::Copy => copy_selection(doc),
                    egui::Event::Cut => {
                        if has_selection(doc) {
                            doc.push_undo();
                            copy_selection(doc);
                            delete_selection(doc);
                            self.layout_dirty = true;
                        }
                    }
                    egui::Event::Paste(t) => {
                        if !t.is_empty() {
                            doc.push_undo();
                            delete_selection(doc);
                            insert_text(doc, &t);
                        } else {
                            paste_clipboard(doc);
                        }
                        self.layout_dirty = true;
                    }
                    egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                        Key::Escape => { self.selected_img = None; }
                        Key::Enter => { split_paragraph_on_enter(doc); self.layout_dirty = true; }
                        Key::Backspace => { backspace_action(doc); self.layout_dirty = true; }
                        Key::Delete => {
                            if let Some(bi) = self.selected_img.take() {
                                if bi < doc.blocks.len() {
                                    doc.push_undo();
                                    doc.blocks.remove(bi);
                                    self.layout_dirty = true;
                                }
                            } else if has_selection(doc) {
                                doc.push_undo();
                                delete_selection(doc);
                                self.layout_dirty = true;
                            }
                        }
                        Key::ArrowLeft => move_cursor(doc, -1, 0, modifiers.shift),
                        Key::ArrowRight => move_cursor(doc, 1, 0, modifiers.shift),
                        Key::ArrowUp => move_cursor(doc, 0, -1, modifiers.shift),
                        Key::ArrowDown => move_cursor(doc, 0, 1, modifiers.shift),
                        Key::Z if modifiers.command => { doc.undo(); self.layout_dirty = true; }
                        Key::C if modifiers.command => copy_selection(doc),
                        Key::V if modifiers.command => { paste_clipboard(doc); self.layout_dirty = true; }
                        Key::B if modifiers.command => { style_selection(doc, None, None, true, false); self.layout_dirty = true; }
                        Key::I if modifiers.command => { style_selection(doc, None, None, false, true); self.layout_dirty = true; }
                        Key::Plus | Key::Equals if modifiers.command => { self.zoom_mul = (self.zoom_mul * 1.1).clamp(0.45, 2.5); }
                        Key::Minus if modifiers.command => { self.zoom_mul = (self.zoom_mul * 0.9).clamp(0.45, 2.5); }
                        Key::Num0 if modifiers.command => { self.zoom_mul = 1.0; }
                        Key::A if modifiers.command => {
                            if !doc.blocks.is_empty() {
                                let last = doc.blocks.len() - 1;
                                doc.anchor = Some((0, 0));
                                doc.cursor_block = last;
                                doc.cursor_char = crate::clipboard::block_char_len(doc, last);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        let sheets = self.ensure_sheets(ctx, doc).to_vec();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(232, 236, 243)))
            .show(ctx, |ui| {
                egui::ScrollArea::both()
                    .drag_to_scroll(false)
                    .enable_scrolling(!ctrl_held)
                    .show(ui, |ui| {
                        let base_zoom = ((ui.available_width() - 48.0) / 210.0).clamp(2.3, 4.2);
                        let zoom = (base_zoom * self.zoom_mul).clamp(1.1, 8.0);
                        let q_chars: Vec<char> = doc.search_query.to_lowercase().chars().collect();
                        let clip = ui.clip_rect();
                        let ptr = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
                        let down = ui.input(|i| i.pointer.primary_down());
                        let over_canvas = ptr.is_some_and(|p| clip.contains(p));
                        let pressed = over_canvas && ui.input(|i| i.pointer.primary_pressed());
                        let clicked = over_canvas && ui.input(|i| i.pointer.primary_clicked());
                        let released = ui.input(|i| i.pointer.primary_released());

                        let mut hit_anything = false;
                        let mut drag_just_ended = false;
                        if released || !down {
                            if self.drag_img.is_some() || self.drag_margin.is_some() || self.drag_text {
                                drag_just_ended = true;
                            }
                            self.drag_img = None;
                            self.drag_margin = None;
                            self.drag_text = false;
                            if let Some((rsi, p0, p1)) = self.drag_redact.take() {
                                let rx = p0.x.min(p1.x);
                                let ry = p0.y.min(p1.y);
                                let rw = (p1.x - p0.x).abs();
                                let rh = (p1.y - p0.y).abs();
                                if rw > 1.5 && rh > 1.5 {
                                    doc.push_undo();
                                    doc.redactions.push((rsi, rx, ry, rw, rh));
                                }
                            }
                        }
                        if down && self.drag_img.is_some() {
                            if let Some(mp) = ptr {
                                if mp.y > clip.max.y - 36.0 {
                                    ui.scroll_with_delta(Vec2::new(0.0, -10.0));
                                } else if mp.y < clip.min.y + 36.0 {
                                    ui.scroll_with_delta(Vec2::new(0.0, 10.0));
                                }
                            }
                        }
                        ui.vertical_centered(|ui| {
                            ui.add_space(16.0);
                            let last_si = sheets.len().saturating_sub(1);
                            for (si, sh) in sheets.iter().enumerate() {
                                let sz = Vec2::new(sh.geom.width_mm * zoom, sh.geom.height_mm * zoom);
                                let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
                                if self.scroll_to_page == Some(si) {
                                    ui.scroll_to_rect(rect, Some(egui::Align::TOP));
                                    self.scroll_to_page = None;
                                }

                                if over_canvas && ptr.is_some_and(|p| rect.contains(p)) {
                                    self.active_page = si;
                                }
                                let p = ui.painter();
                                p.rect_filled(rect.translate(Vec2::new(3.0, 4.0)), 2.0, Color32::from_black_alpha(28));
                                p.rect_filled(rect, 0.0, Color32::WHITE);
                                p.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(198, 204, 214)), egui::StrokeKind::Inside);
                                let (ml, mr) = (rect.min.x + sh.geom.margin_left_mm * zoom, rect.max.x - sh.geom.margin_right_mm * zoom);
                                let (mt, mb) = (rect.min.y + sh.geom.margin_top_mm * zoom, rect.max.y - sh.geom.margin_bottom_mm * zoom);
                                if doc.show_margin_guides {
                                    let gs = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 140, 220, 95));
                                    p.line_segment([Pos2::new(ml, rect.min.y), Pos2::new(ml, rect.max.y)], gs);
                                    p.line_segment([Pos2::new(mr, rect.min.y), Pos2::new(mr, rect.max.y)], gs);
                                    p.line_segment([Pos2::new(rect.min.x, mt), Pos2::new(rect.max.x, mt)], gs);
                                    p.line_segment([Pos2::new(rect.min.x, mb), Pos2::new(rect.max.x, mb)], gs);
                                }

                                if let Some(mp) = ptr {
                                    if !redact_mode && down {
                                        if let Some((di, rsz, off)) = self.drag_img {
                                            if let Some(DocBlock::Img(rim)) = doc.blocks.get_mut(di) {
                                                if rsz && rim.page == si {
                                                    let bx_min_x = rect.min.x + rim.x_mm * zoom;
                                                    let bx_min_y = rect.min.y + rim.y_mm * zoom;
                                                    rim.w_mm = ((mp.x - bx_min_x) / zoom).clamp(12.0, 180.0);
                                                    rim.h_mm = ((mp.y - bx_min_y) / zoom).clamp(12.0, 250.0);
                                                    self.layout_dirty = true;
                                                } else if !rsz {
                                                    let top_ok = si == 0 || mp.y >= rect.min.y - 12.0;
                                                    let bot_ok = si == last_si || mp.y <= rect.max.y + 12.0;
                                                    if top_ok && bot_ok {
                                                        rim.page = si;
                                                        rim.x_mm = ((mp.x - off.x - rect.min.x) / zoom).clamp(0.0, (sh.geom.width_mm - rim.w_mm).max(0.0));
                                                        rim.y_mm = ((mp.y - off.y - rect.min.y) / zoom).clamp(0.0, (sh.geom.height_mm - rim.h_mm).max(0.0));
                                                        self.layout_dirty = true;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                let mut hit_any_img = false;
                                if let Some(mp) = ptr {
                                    if !redact_mode && pressed && rect.contains(mp) {
                                        for bx in sh.boxes.iter().rev() {
                                            if let BoxContent::Img { block_idx, .. } = &bx.content {
                                                let br = Rect::from_min_size(
                                                    Pos2::new(rect.min.x + bx.x_mm * zoom, rect.min.y + bx.y_mm * zoom),
                                                    Vec2::new(bx.w_mm * zoom, bx.h_mm * zoom),
                                                );
                                                let handle = Rect::from_min_size(br.max - Vec2::splat(12.0), Vec2::splat(14.0));
                                                if br.contains(mp) || handle.contains(mp) {
                                                    self.selected_img = Some(*block_idx);
                                                    doc.push_undo();
                                                    self.drag_img = Some((*block_idx, handle.contains(mp), mp - br.min));
                                                    hit_any_img = true;
                                                    hit_anything = true;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                                if let Some(mp) = ptr {
                                    if redact_mode && rect.contains(mp) {
                                        let rel = Pos2::new(
                                            ((mp.x - rect.min.x) / zoom).clamp(0.0, sh.geom.width_mm),
                                            ((mp.y - rect.min.y) / zoom).clamp(0.0, sh.geom.height_mm),
                                        );
                                        if clicked {
                                            self.drag_redact = Some((si, rel, rel));
                                        } else if down {
                                            if let Some((rsi, p0, _)) = self.drag_redact {
                                                if rsi == si {
                                                    self.drag_redact = Some((si, p0, rel));
                                                }
                                            }
                                        }
                                    } else if !redact_mode && !hit_any_img && self.drag_img.is_none() && !self.drag_text {
                                        if clicked && rect.contains(mp) {
                                            if (mp.x - ml).abs() < 6.0 { hit_anything = true; doc.push_undo(); self.drag_margin = Some(1); }
                                            else if (mp.x - mr).abs() < 6.0 { hit_anything = true; doc.push_undo(); self.drag_margin = Some(2); }
                                            else if (mp.y - mt).abs() < 6.0 { hit_anything = true; doc.push_undo(); self.drag_margin = Some(3); }
                                            else if (mp.y - mb).abs() < 6.0 { hit_anything = true; doc.push_undo(); self.drag_margin = Some(4); }
                                        }
                                        if down && self.drag_margin.is_some() {
                                            let max_w = sh.geom.width_mm;
                                            let max_h = sh.geom.height_mm;
                                            match self.drag_margin {
                                                Some(1) => doc.geom.margin_left_mm = ((mp.x - rect.min.x) / zoom).clamp(5.0, (max_w - doc.geom.margin_right_mm - 20.0).max(5.0)),
                                                Some(2) => doc.geom.margin_right_mm = ((rect.max.x - mp.x) / zoom).clamp(5.0, (max_w - doc.geom.margin_left_mm - 20.0).max(5.0)),
                                                Some(3) => doc.geom.margin_top_mm = ((mp.y - rect.min.y) / zoom).clamp(5.0, (max_h - doc.geom.margin_bottom_mm - 20.0).max(5.0)),
                                                Some(4) => doc.geom.margin_bottom_mm = ((rect.max.y - mp.y) / zoom).clamp(5.0, (max_h - doc.geom.margin_top_mm - 20.0).max(5.0)),
                                                _ => {}
                                            }
                                            self.layout_dirty = true;
                                        }
                                    }
                                }
                                let page_p = p.with_clip_rect(rect);
                                if doc.show_layer_tint {
                                    let mut txt_bounds: std::collections::BTreeMap<usize, (f32, f32, f32)> = std::collections::BTreeMap::new();
                                    for bx in &sh.boxes {
                                        if let BoxContent::Text { block_idx, text, .. } = &bx.content {
                                            if text.is_empty() { continue; }
                                            let x0 = rect.min.x + bx.x_mm * zoom;
                                            let y0 = rect.min.y + bx.y_mm * zoom;
                                            let y1 = y0 + bx.h_mm * zoom;
                                            txt_bounds.entry(*block_idx)
                                                .and_modify(|(mx, my0, my1)| {
                                                    *mx = mx.min(x0);
                                                    *my0 = my0.min(y0);
                                                    *my1 = my1.max(y1);
                                                })
                                                .or_insert((x0, y0, y1));
                                        }
                                    }
                                    for (mx, my0, my1) in txt_bounds.values() {
                                        let bar = Rect::from_min_max(Pos2::new(*mx - 6.0, *my0), Pos2::new(*mx - 2.0, *my1));
                                        page_p.rect_filled(bar, 1.0, Color32::from_rgb(59, 130, 246));
                                        if ptr.is_some_and(|mp| bar.expand(3.0).contains(mp)) {
                                            egui::show_tooltip_at_pointer(ctx, ui.layer_id(), egui::Id::new("tip_txt"), |ui| {
                                                ui.label("[Текст] Редактируемый блок");
                                            });
                                        }
                                    }
                                }
                                for bx in &sh.boxes {
                                    let br = Rect::from_min_size(
                                        Pos2::new(rect.min.x + bx.x_mm * zoom, rect.min.y + bx.y_mm * zoom),
                                        Vec2::new(bx.w_mm * zoom, bx.h_mm * zoom),
                                    );
                                    match &bx.content {
                                        BoxContent::Text { block_idx, char_start, text, bold, italic, font_pt, font_name } => {
                                            let fid = font_id(font_name, font_pt * (zoom / 2.8346), *bold, *italic);
                                            let len = text.chars().count();
                                            if let Some((s0, s1)) = selection_for_block(doc, *block_idx) {
                                                let (a, b) = (s0.max(*char_start), s1.min(*char_start + len));
                                                if a < b {
                                                    let pre: String = text.chars().take(a - *char_start).collect();
                                                    let mid: String = text.chars().skip(a - *char_start).take(b - a).collect();
                                                    let x0 = br.min.x + ui.fonts(|f| f.layout_no_wrap(pre, fid.clone(), Color32::BLACK).size().x);
                                                    let sw = ui.fonts(|f| f.layout_no_wrap(mid, fid.clone(), Color32::BLACK).size().x).max(3.0);
                                                    p.rect_filled(Rect::from_min_size(Pos2::new(x0, br.min.y), Vec2::new(sw, br.height())), 1.0, Color32::from_rgba_unmultiplied(59, 130, 246, 65));
                                                }
                                            }
                                            if !q_chars.is_empty() {
                                                let tl_chars: Vec<char> = text.to_lowercase().chars().collect();
                                                if tl_chars.len() >= q_chars.len() {
                                                    for ci in 0..=(tl_chars.len() - q_chars.len()) {
                                                        if tl_chars.get(ci..ci + q_chars.len()) == Some(q_chars.as_slice()) {
                                                            let pre: String = text.chars().take(ci).collect();
                                                            let hit: String = text.chars().skip(ci).take(q_chars.len()).collect();
                                                            let x0 = br.min.x + ui.fonts(|f| f.layout_no_wrap(pre, fid.clone(), Color32::BLACK).size().x);
                                                            let hw = ui.fonts(|f| f.layout_no_wrap(hit, fid.clone(), Color32::BLACK).size().x);
                                                            p.rect_filled(Rect::from_min_size(Pos2::new(x0, br.min.y), Vec2::new(hw, br.height())), 1.0, Color32::from_rgba_unmultiplied(250, 204, 21, 130));
                                                        }
                                                    }
                                                }
                                            }
                                            page_p.text(br.min, egui::Align2::LEFT_TOP, text, fid.clone(), Color32::from_rgb(18, 20, 26));
                                            if *block_idx == doc.cursor_block && doc.cursor_char >= *char_start && doc.cursor_char <= *char_start + len {
                                                let sub: String = text.chars().take(doc.cursor_char - *char_start).collect();
                                                let cx = br.min.x + ui.fonts(|f| f.layout_no_wrap(sub, fid.clone(), Color32::BLACK).size().x);
                                                p.line_segment([Pos2::new(cx, br.min.y + 1.0), Pos2::new(cx, br.max.y - 1.0)], Stroke::new(1.5_f32, Color32::from_rgb(37, 99, 235)));
                                            }
                                            if let Some(mp) = ptr {
                                                let text_hit = !redact_mode && !hit_any_img && !drag_just_ended && self.drag_img.is_none() && self.drag_margin.is_none()
                                                    && br.expand2(Vec2::new(6.0, 3.0)).contains(mp);
                                                if text_hit && (pressed || (down && self.drag_text)) {
                                                    self.selected_img = None;
                                                    let mut best = 0usize;
                                                    let mut best_d = f32::MAX;
                                                    for k in 0..=len {
                                                        let sub: String = text.chars().take(k).collect();
                                                        let lx = br.min.x + ui.fonts(|f| f.layout_no_wrap(sub, font_id(font_name, font_pt * (zoom / 2.8346), *bold, *italic), Color32::BLACK).size().x);
                                                        let d = (mp.x - lx).abs();
                                                        if d < best_d { best_d = d; best = k; }
                                                    }
                                                    let pos = (*block_idx, *char_start + best);
                                                    if pressed {
                                                        doc.cursor_block = pos.0;
                                                        doc.cursor_char = pos.1;
                                                        doc.anchor = Some(pos);
                                                        self.drag_text = true;
                                                    } else if self.drag_text {
                                                        doc.cursor_block = pos.0;
                                                        doc.cursor_char = pos.1;
                                                    }
                                                }
                                            }
                                        }
                                        BoxContent::Cell { text, borders, .. } => {
                                            if *borders {
                                                p.rect_stroke(br, 0.0, Stroke::new(0.8_f32, Color32::from_rgb(90, 95, 105)), egui::StrokeKind::Inside);
                                            }
                                            let fid = font_id("PT Astra Serif", 10.5 * (zoom / 2.8346), false, false);
                                            let cell_p = p.with_clip_rect(br.shrink(1.0));
                                            let galley = cell_p.layout(text.clone(), fid, Color32::from_rgb(20, 22, 28), (br.width() - 5.0).max(8.0));
                                            cell_p.galley(br.min + Vec2::new(2.5, 2.0), galley, Color32::BLACK);
                                        }
                                        BoxContent::Img { block_idx, im } => {
                                            let cache_key = format!("blk_{block_idx}_{}", im.id);
                                            if !self.tex_cache.contains_key(&cache_key) {
                                                self.tex_cache.retain(|k, _| !k.starts_with(&format!("blk_{block_idx}_")));
                                            }
                                            let tex = self.tex_cache.entry(cache_key.clone()).or_insert_with(|| {
                                                let ci = ColorImage::from_rgba_unmultiplied([im.width_px, im.height_px], &im.rgba);
                                                ctx.load_texture(cache_key, ci, egui::TextureOptions::LINEAR)
                                            });
                                            page_p.image(tex.id(), br, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                            if doc.show_layer_tint && !im.is_stamp {
                                                let bar = Rect::from_min_max(Pos2::new(br.min.x - 6.0, br.min.y), Pos2::new(br.min.x - 2.0, br.max.y));
                                                p.rect_filled(bar, 1.0, Color32::from_rgb(239, 68, 68));
                                                if ptr.is_some_and(|mp| br.contains(mp) || bar.expand(3.0).contains(mp)) {
                                                    egui::show_tooltip_at_pointer(ctx, ui.layer_id(), egui::Id::new("tip_img"), |ui| {
                                                        ui.label("[Скан] Растровый блок: можно двигать, но не править текст");
                                                    });
                                                }
                                            }
                                            let handle = Rect::from_min_size(br.max - Vec2::splat(10.0), Vec2::splat(10.0));
                                            if self.selected_img == Some(*block_idx) {
                                                p.rect_stroke(br, 0.0, Stroke::new(1.5_f32, Color32::from_rgb(37, 99, 235)), egui::StrokeKind::Outside);
                                                p.rect_filled(handle, 2.0, Color32::from_rgb(37, 99, 235));
                                            }
                                        }
                                    }
                                }
                                for &(rsi, rx, ry, rw, rh) in &doc.redactions {
                                    if rsi == si {
                                        let rr = Rect::from_min_size(
                                            Pos2::new(rect.min.x + rx * zoom, rect.min.y + ry * zoom),
                                            Vec2::new(rw * zoom, rh * zoom),
                                        );
                                        p.rect_filled(rr, 0.0, Color32::from_rgb(15, 15, 18));
                                    }
                                }
                                if let Some((rsi, p0, p1)) = self.drag_redact {
                                    if rsi == si {
                                        let rr = Rect::from_two_pos(
                                            Pos2::new(rect.min.x + p0.x * zoom, rect.min.y + p0.y * zoom),
                                            Pos2::new(rect.min.x + p1.x * zoom, rect.min.y + p1.y * zoom),
                                        );
                                        p.rect_filled(rr, 0.0, Color32::from_rgba_unmultiplied(15, 15, 18, 180));
                                    }
                                }
                                p.text(
                                    Pos2::new(rect.center().x, rect.max.y + 4.0),
                                    egui::Align2::CENTER_TOP,
                                    format!("— {} —", si + 1),
                                    egui::FontId::proportional(11.0),
                                    Color32::GRAY,
                                );
                                ui.add_space(22.0);
                            }
                            if clicked && !hit_anything && !drag_just_ended && !redact_mode {
                                self.selected_img = None;
                            }
                        });
                    });
            });
    }
}
