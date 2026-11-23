use crate::clipboard::{
    backspace_action, copy_selection, delete_selection, insert_text, move_cursor, paste_clipboard,
    selection_for_block, set_role_for_selection, split_paragraph_on_enter,
};
use crate::model::{BlockRole, DocBlock, DocumentState, TextAlign};
use crate::mtk_layout::{build_mtk_sheets, BoxContent};
use eframe::egui::{
    self, Color32, ColorImage, FontFamily, FontId, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};

pub struct Artist {
    pub zoom: f32,
    pub tex_cache: Vec<(String, TextureHandle)>,
    pub drag_img: Option<(usize, Vec2)>,
    pub resize_img: Option<(usize, Pos2, f32, f32)>,
    pub drag_margin: Option<u8>,
    pub active_page: usize,
    pub page_end_bounds: Vec<Option<(usize, usize)>>,
    pub hover_img: Option<usize>,
}
impl Default for Artist {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            tex_cache: Vec::new(),
            drag_img: None,
            resize_img: None,
            drag_margin: None,
            active_page: 0,
            page_end_bounds: Vec::new(),
            hover_img: None,
        }
    }
}

impl Artist {
    fn mm(&self, mm: f32) -> f32 {
        mm * 3.7795
    }
    fn font_family(name: &str, bold: bool, italic: bool) -> FontFamily {
        let key = if name.contains("Mono") {
            if bold {
                "mono_bold"
            } else {
                "mono_reg"
            }
        } else if name.contains("Sans") {
            match (bold, italic) {
                (true, true) => "sans_bi",
                (true, false) => "sans_bold",
                (false, true) => "sans_ital",
                _ => "sans_reg",
            }
        } else {
            match (bold, italic) {
                (true, true) => "serif_bi",
                (true, false) => "serif_bold",
                (false, true) => "serif_ital",
                _ => "serif_reg",
            }
        };
        FontFamily::Name(key.into())
    }
    pub fn draw_canvas(&mut self, ui: &mut egui::Ui, doc: &mut DocumentState) {
        if ui.input(|i| i.modifiers.ctrl) {
            let s = ui.input(|i| i.raw_scroll_delta.y);
            if s.abs() > 0.0 {
                self.zoom = (((self.zoom + if s > 0.0 { 0.1 } else { -0.1 }) * 10.0).round()
                    / 10.0)
                    .clamp(0.4, 2.5);
            }
        }
        self.handle_keyboard(ui, doc);
        let bg = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(bg, 0.0, Color32::from_rgb(235, 238, 242));
        let z = self.zoom;
        let m_fn = |ch: char, pt: f32, bold: bool, italic: bool, fname: &str| -> f32 {
            let fid = FontId::new(
                (pt * 1.333).max(4.0),
                Self::font_family(fname, bold, italic),
            );
            ui.fonts(|f| f.glyph_width(&fid, ch)) / 3.7795
        };
        let sheets = build_mtk_sheets(doc, &m_fn);
        self.page_end_bounds = sheets
            .iter()
            .map(|sh| {
                sh.boxes.iter().rev().find_map(|bx| match &bx.content {
                    BoxContent::Text {
                        block_idx,
                        char_start,
                        text,
                        ..
                    } => Some((*block_idx, *char_start + text.chars().count())),
                    _ => None,
                })
            })
            .collect();
        if sheets.is_empty() {
            return;
        }
        let gap = 22.0 * z;
        let max_pw = sheets
            .iter()
            .map(|s| self.mm(s.geom.width_mm) * z)
            .fold(200.0_f32, f32::max);
        let total_w = (max_pw + 48.0).max(bg.width());
        let total_h: f32 = sheets
            .iter()
            .map(|s| self.mm(s.geom.height_mm) * z + gap)
            .sum::<f32>()
            + 32.0;
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (area, resp) =
                    ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click_and_drag());
                let painter = ui.painter();
                let (ptr_down, ptr_pressed, ptr_pos) = (
                    ui.input(|i| i.pointer.primary_down()),
                    ui.input(|i| i.pointer.primary_pressed()),
                    ui.input(|i| i.pointer.interact_pos()),
                );
                if !ptr_down {
                    self.drag_img = None;
                    self.resize_img = None;
                    self.drag_margin = None;
                }
                self.hover_img = None;
                let (mut best_hit, mut on_page, total_pages, mut cur_py) = (
                    None::<(f32, usize, usize)>,
                    false,
                    sheets.len(),
                    area.top() + 26.0,
                );
                for (pg_i, sheet) in sheets.iter().enumerate() {
                    let (pw, ph) = (
                        self.mm(sheet.geom.width_mm) * z,
                        self.mm(sheet.geom.height_mm) * z,
                    );
                    let px = area.left() + ((total_w - pw) * 0.5).max(24.0);
                    let py = cur_py;
                    cur_py += ph + gap;
                    let page_r = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pw, ph));
                    if let Some(cp) = ptr_pos {
                        if page_r.contains(cp) && resp.hovered() {
                            on_page = true;
                            if ptr_pressed {
                                self.active_page = pg_i;
                            }
                        }
                    }
                    if !page_r.intersects(ui.painter().clip_rect()) {
                        continue;
                    }
                    painter.rect_filled(
                        page_r.translate(Vec2::new(3.0, 4.0)),
                        0.0,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 30),
                    );
                    painter.rect_filled(page_r, 0.0, Color32::WHITE);
                    let p_st = if pg_i == self.active_page {
                        Stroke::new(1.8_f32, Color32::from_rgb(35, 115, 225))
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(190, 195, 200))
                    };
                    painter.rect_stroke(page_r, 0.0, p_st, egui::StrokeKind::Inside);
                    let ori = if sheet.geom.width_mm > sheet.geom.height_mm {
                        "Альбомная"
                    } else {
                        "Книжная"
                    };
                    let ltop = if pg_i == self.active_page {
                        Color32::from_rgb(35, 115, 225)
                    } else {
                        Color32::from_rgb(120, 130, 145)
                    };
                    painter.text(
                        Pos2::new(page_r.right() - 6.0, page_r.top() - 4.0),
                        egui::Align2::RIGHT_BOTTOM,
                        format!("Лист {} / {} · {}", pg_i + 1, total_pages, ori),
                        FontId::proportional(11.0),
                        ltop,
                    );
                    if doc.show_margin_guides {
                        let (ml, mr, mt, mb) = (
                            px + self.mm(sheet.geom.margin_left_mm) * z,
                            px + pw - self.mm(sheet.geom.margin_right_mm) * z,
                            py + self.mm(sheet.geom.margin_top_mm) * z,
                            py + ph - self.mm(sheet.geom.margin_bottom_mm) * z,
                        );
                        if let Some(cp) = ptr_pos {
                            if ptr_pressed
                                && resp.hovered()
                                && page_r.contains(cp)
                                && self.drag_img.is_none()
                                && self.resize_img.is_none()
                            {
                                if (cp.x - ml).abs() < 5.0 {
                                    self.drag_margin = Some(0);
                                } else if (cp.x - mr).abs() < 5.0 {
                                    self.drag_margin = Some(1);
                                } else if (cp.y - mt).abs() < 5.0 {
                                    self.drag_margin = Some(2);
                                } else if (cp.y - mb).abs() < 5.0 {
                                    self.drag_margin = Some(3);
                                }
                            }
                            if let Some(m) = self.drag_margin {
                                let (mx, my) =
                                    (sheet.geom.width_mm * 0.45, sheet.geom.height_mm * 0.45);
                                match m {
                                    0 => {
                                        doc.geom.margin_left_mm =
                                            (((cp.x - px) / (3.7795 * z)).round()).clamp(5.0, mx)
                                    }
                                    1 => {
                                        doc.geom.margin_right_mm =
                                            (((px + pw - cp.x) / (3.7795 * z)).round())
                                                .clamp(5.0, mx)
                                    }
                                    2 => {
                                        doc.geom.margin_top_mm =
                                            (((cp.y - py) / (3.7795 * z)).round()).clamp(5.0, my)
                                    }
                                    _ => {
                                        doc.geom.margin_bottom_mm =
                                            (((py + ph - cp.y) / (3.7795 * z)).round())
                                                .clamp(5.0, my)
                                    }
                                }
                            }
                        }
                        let col = if self.drag_margin.is_some() {
                            Color32::from_rgb(80, 155, 235)
                        } else {
                            Color32::from_rgb(220, 232, 246)
                        };
                        painter.rect_stroke(
                            Rect::from_min_max(Pos2::new(ml, mt), Pos2::new(mr, mb)),
                            0.0,
                            Stroke::new(1.0_f32, col),
                            egui::StrokeKind::Inside,
                        );
                        let (lcol, lfid) =
                            (Color32::from_rgb(175, 190, 210), FontId::proportional(10.5));
                        painter.text(
                            Pos2::new((ml + mr) * 0.5, mt + 2.0),
                            egui::Align2::CENTER_BOTTOM,
                            format!("поле {:.0} мм", sheet.geom.margin_top_mm),
                            lfid.clone(),
                            lcol,
                        );
                        painter.text(
                            Pos2::new((ml + mr) * 0.5, mb - 2.0),
                            egui::Align2::CENTER_TOP,
                            format!("поле {:.0} мм", sheet.geom.margin_bottom_mm),
                            lfid.clone(),
                            lcol,
                        );
                        painter.text(
                            Pos2::new(ml + 3.0, (mt + mb) * 0.5),
                            egui::Align2::RIGHT_CENTER,
                            format!("поле {:.0} мм", sheet.geom.margin_left_mm),
                            lfid.clone(),
                            lcol,
                        );
                        painter.text(
                            Pos2::new(mr - 3.0, (mt + mb) * 0.5),
                            egui::Align2::LEFT_CENTER,
                            format!("поле {:.0} мм", sheet.geom.margin_right_mm),
                            lfid,
                            lcol,
                        );
                    }
                    for b in &sheet.boxes {
                        let br = Rect::from_min_size(
                            Pos2::new(px + self.mm(b.x_mm) * z, py + self.mm(b.y_mm) * z),
                            Vec2::new(self.mm(b.w_mm) * z, self.mm(b.h_mm) * z),
                        );
                        match &b.content {
                            BoxContent::Text {
                                block_idx,
                                char_start,
                                text,
                                bold,
                                italic,
                                font_pt,
                                font_name,
                            } => {
                                let fid = FontId::new(
                                    (font_pt * 1.333 * z).max(4.0),
                                    Self::font_family(font_name, *bold, *italic),
                                );
                                let len = text.chars().count();
                                if let Some((pm0, sm1)) = selection_for_block(doc, *block_idx) {
                                    let (a, b_end) =
                                        (pm0.max(*char_start), sm1.min(*char_start + len));
                                    if a < b_end {
                                        let x0: f32 = text
                                            .chars()
                                            .take(a - *char_start)
                                            .map(|c| ui.fonts(|f| f.glyph_width(&fid, c)))
                                            .sum();
                                        let x1: f32 = text
                                            .chars()
                                            .take(b_end - *char_start)
                                            .map(|c| ui.fonts(|f| f.glyph_width(&fid, c)))
                                            .sum();
                                        painter.rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(br.left() + x0, br.top()),
                                                Pos2::new(br.left() + x1, br.bottom()),
                                            ),
                                            1.0_f32,
                                            Color32::from_rgb(180, 215, 255),
                                        );
                                    }
                                }
                                painter.text(
                                    br.min,
                                    egui::Align2::LEFT_TOP,
                                    text,
                                    fid.clone(),
                                    Color32::BLACK,
                                );
                                if on_page
                                    && self.drag_img.is_none()
                                    && self.resize_img.is_none()
                                    && self.drag_margin.is_none()
                                {
                                    if let Some(cp) = ptr_pos {
                                        if page_r.contains(cp) {
                                            let dy = if cp.y < br.top() {
                                                br.top() - cp.y
                                            } else if cp.y > br.bottom() {
                                                cp.y - br.bottom()
                                            } else {
                                                0.0
                                            };
                                            let dx = if cp.x < br.left() {
                                                br.left() - cp.x
                                            } else if cp.x > br.right() {
                                                cp.x - br.right()
                                            } else {
                                                0.0
                                            };
                                            let dist = dy * 6.0 + dx;
                                            let (mut acc, mut best_i, mut best_dx) =
                                                (0.0_f32, 0usize, (cp.x - br.left()).abs());
                                            for (i, ch_c) in text.chars().enumerate() {
                                                acc += ui.fonts(|f| f.glyph_width(&fid, ch_c));
                                                let d = (cp.x - (br.left() + acc)).abs();
                                                if d < best_dx {
                                                    best_dx = d;
                                                    best_i = i + 1;
                                                }
                                            }
                                            if best_hit.is_none_or(|(bd, _, _)| dist < bd) {
                                                best_hit =
                                                    Some((dist, *block_idx, *char_start + best_i));
                                            }
                                        }
                                    }
                                }
                                if *block_idx == doc.cursor_block
                                    && doc.cursor_char >= *char_start
                                    && doc.cursor_char <= *char_start + len
                                    && (ui.input(|i| i.time) * 2.0) as i32 % 2 == 0
                                {
                                    let off_px: f32 = text
                                        .chars()
                                        .take(doc.cursor_char - *char_start)
                                        .map(|c| ui.fonts(|f| f.glyph_width(&fid, c)))
                                        .sum();
                                    painter.line_segment(
                                        [
                                            Pos2::new(br.left() + off_px, br.top()),
                                            Pos2::new(br.left() + off_px, br.bottom()),
                                        ],
                                        Stroke::new(1.5_f32, Color32::from_rgb(20, 90, 210)),
                                    );
                                }
                            }
                            BoxContent::Img { block_idx, im } => {
                                let ir = br;
                                let h_r =
                                    Rect::from_center_size(ir.right_bottom(), Vec2::splat(16.0));
                                if let Some(cp) = ptr_pos {
                                    if ir.contains(cp) || h_r.contains(cp) {
                                        self.hover_img = Some(*block_idx);
                                    }
                                    if ptr_pressed
                                        && resp.hovered()
                                        && h_r.contains(cp)
                                        && self.drag_margin.is_none()
                                    {
                                        self.resize_img = Some((*block_idx, cp, im.w_mm, im.h_mm));
                                    } else if ptr_pressed
                                        && resp.hovered()
                                        && ir.contains(cp)
                                        && self.drag_margin.is_none()
                                    {
                                        self.drag_img = Some((*block_idx, cp - ir.min));
                                    }
                                    if let Some((r_idx, p0, w0, h0)) = self.resize_img {
                                        if r_idx == *block_idx {
                                            let nw = (w0 + (cp.x - p0.x) / 3.7795)
                                                .clamp(10.0, sheet.geom.width_mm - im.x_mm);
                                            let nh = nw * (h0 / w0.max(1.0));
                                            if let Some(DocBlock::Img(im_m)) =
                                                doc.blocks.get_mut(*block_idx)
                                            {
                                                im_m.w_mm = nw;
                                                im_m.h_mm = nh;
                                            }
                                        }
                                    } else if let Some((d_idx, off)) = self.drag_img {
                                        if d_idx == *block_idx {
                                            let sx = ((cp.x - off.x - px) / 3.7795)
                                                .clamp(0.0, sheet.geom.width_mm - im.w_mm);
                                            let sy = ((cp.y - off.y - py) / 3.7795)
                                                .clamp(0.0, sheet.geom.height_mm - im.h_mm);
                                            if let Some(DocBlock::Img(im_m)) =
                                                doc.blocks.get_mut(*block_idx)
                                            {
                                                im_m.page = pg_i;
                                                im_m.x_mm = sx;
                                                im_m.y_mm = sy;
                                            }
                                        }
                                    }
                                }
                                let key = format!("{}_{}x{}", block_idx, im.width_px, im.height_px);
                                let tex = if let Some((_, t)) =
                                    self.tex_cache.iter().find(|(k, _)| k == &key)
                                {
                                    t.clone()
                                } else {
                                    let ci = ColorImage::from_rgba_unmultiplied(
                                        [im.width_px, im.height_px],
                                        &im.rgba,
                                    );
                                    let h = ui.ctx().load_texture(&key, ci, TextureOptions::LINEAR);
                                    self.tex_cache.push((key, h.clone()));
                                    h
                                };
                                painter.image(
                                    tex.id(),
                                    ir,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                                if self.hover_img == Some(*block_idx) || self.resize_img.is_some() {
                                    painter.rect_stroke(
                                        ir,
                                        0.0,
                                        Stroke::new(1.0_f32, Color32::from_rgb(35, 120, 225)),
                                        egui::StrokeKind::Outside,
                                    );
                                    painter.rect_filled(h_r, 2.0, Color32::from_rgb(35, 120, 225));
                                }
                                let out_m = im.x_mm < sheet.geom.margin_left_mm - 0.5
                                    || im.x_mm + im.w_mm
                                        > sheet.geom.width_mm - sheet.geom.margin_right_mm + 0.5
                                    || im.y_mm < sheet.geom.margin_top_mm - 0.5
                                    || im.y_mm + im.h_mm
                                        > sheet.geom.height_mm - sheet.geom.margin_bottom_mm + 0.5;
                                if doc.show_margin_guides && out_m {
                                    painter.rect_stroke(
                                        ir,
                                        0.0,
                                        Stroke::new(1.5_f32, Color32::from_rgb(230, 90, 40)),
                                        egui::StrokeKind::Outside,
                                    );
                                }
                            }
                        }
                    }
                }
                if on_page
                    && self.drag_img.is_none()
                    && self.resize_img.is_none()
                    && self.drag_margin.is_none()
                {
                    if let Some((_, b_idx, ch)) = best_hit {
                        if ptr_pressed {
                            resp.request_focus();
                            doc.cursor_block = b_idx;
                            doc.cursor_char = ch;
                            doc.anchor = Some((b_idx, ch));
                        } else if ptr_down && doc.anchor.is_some() {
                            doc.cursor_block = b_idx;
                            doc.cursor_char = ch;
                        }
                    }
                }
                let del_im = self.hover_img;
                resp.context_menu(|ui| {
                    if let Some(im_i) = del_im {
                        if ui.button("Удалить картинку").clicked() {
                            doc.push_undo();
                            doc.blocks.remove(im_i);
                            self.hover_img = None;
                            ui.close_menu();
                        }
                        ui.separator();
                    }
                    if ui.button("Копировать").clicked() {
                        copy_selection(doc);
                        ui.close_menu();
                    }
                    if ui.button("Вырезать").clicked() {
                        copy_selection(doc);
                        delete_selection(doc);
                        ui.close_menu();
                    }
                    if ui.button("Вставить").clicked() {
                        paste_clipboard(doc);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Роль: Обычный").clicked() {
                        set_role_for_selection(doc, BlockRole::Body, TextAlign::Left);
                        ui.close_menu();
                    }
                    if ui.button("Роль: Заголовок").clicked() {
                        set_role_for_selection(doc, BlockRole::Heading, TextAlign::Center);
                        ui.close_menu();
                    }
                });
            });
    }
    fn handle_keyboard(&mut self, ui: &egui::Ui, doc: &mut DocumentState) {
        ui.input(|i| {
            let (ctrl, shift) = (i.modifiers.ctrl, i.modifiers.shift);
            for ev in &i.events {
                match ev {
                    egui::Event::Copy => copy_selection(doc),
                    egui::Event::Cut => {
                        copy_selection(doc);
                        delete_selection(doc);
                    }
                    egui::Event::Paste(s) => {
                        doc.push_undo();
                        delete_selection(doc);
                        insert_text(doc, s);
                    }
                    egui::Event::Text(t) if !ctrl => {
                        doc.push_undo();
                        delete_selection(doc);
                        insert_text(doc, t);
                    }
                    egui::Event::Key {
                        key: egui::Key::Enter,
                        pressed: true,
                        ..
                    } => split_paragraph_on_enter(doc),
                    egui::Event::Key {
                        key: egui::Key::Backspace,
                        pressed: true,
                        ..
                    } => backspace_action(doc),
                    egui::Event::Key {
                        key: egui::Key::Z,
                        pressed: true,
                        ..
                    } if ctrl => {
                        doc.undo();
                    }
                    egui::Event::Key {
                        key: egui::Key::ArrowLeft,
                        pressed: true,
                        ..
                    } => move_cursor(doc, -1, 0, shift),
                    egui::Event::Key {
                        key: egui::Key::ArrowRight,
                        pressed: true,
                        ..
                    } => move_cursor(doc, 1, 0, shift),
                    egui::Event::Key {
                        key: egui::Key::ArrowUp,
                        pressed: true,
                        ..
                    } => move_cursor(doc, 0, -1, shift),
                    egui::Event::Key {
                        key: egui::Key::ArrowDown,
                        pressed: true,
                        ..
                    } => move_cursor(doc, 0, 1, shift),
                    _ => {}
                }
            }
        });
    }
}
