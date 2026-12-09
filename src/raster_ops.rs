use crate::fonts::{font_slot_index, EMBEDDED_FONTS};
use crate::model::{next_image_id, ImageBlock, ImageLayer, PageGeometry};
use crate::mtk_layout::{BoxContent, MtkBox, MtkSheet};
use crate::pdf_io::export_sheets_to_pdf;
use image::{imageops, RgbaImage};
use std::path::Path;
use std::sync::Arc;

pub fn apply_image_color_fx(im: &mut ImageBlock) {
    let mut raw = (*im.orig_rgba).clone();
    let br = im.brightness;
    let ct = im.contrast;
    let op = im.opacity.clamp(0.05, 1.0);
    for px in raw.chunks_exact_mut(4) {
        let a = px.get(3).copied().unwrap_or(0);
        if a == 0 { continue; }
        let mut r = px.first().copied().unwrap_or(0) as f32;
        let mut g = px.get(1).copied().unwrap_or(0) as f32;
        let mut b = px.get(2).copied().unwrap_or(0) as f32;
        r = ((r - 128.0) * ct + 128.0 + br).clamp(0.0, 255.0);
        g = ((g - 128.0) * ct + 128.0 + br).clamp(0.0, 255.0);
        b = ((b - 128.0) * ct + 128.0 + br).clamp(0.0, 255.0);
        if im.tint_blue {
            let luma = r * 0.3 + g * 0.59 + b * 0.11;
            let ink = (255.0 - luma) / 255.0;
            r = (255.0 - ink * 235.0).clamp(0.0, 255.0);
            g = (255.0 - ink * 185.0).clamp(0.0, 255.0);
            b = (255.0 - ink * 35.0).clamp(0.0, 255.0);
        }
        if let Some(p0) = px.first_mut() { *p0 = r as u8; }
        if let Some(p1) = px.get_mut(1) { *p1 = g as u8; }
        if let Some(p2) = px.get_mut(2) { *p2 = b as u8; }
        if let Some(p3) = px.get_mut(3) { *p3 = (a as f32 * op).round().clamp(0.0, 255.0) as u8; }
    }
    im.id = next_image_id();
    im.rgba = Arc::new(raw);
}
pub fn strip_stamp_background(im: &mut ImageBlock) {
    im.brightness = 0.0;
    im.contrast = 1.0;
    im.opacity = 1.0;
    let mut raw = (*im.orig_rgba).clone();
    let bg_r = raw.first().copied().unwrap_or(255) as i32;
    let bg_g = raw.get(1).copied().unwrap_or(255) as i32;
    let bg_b = raw.get(2).copied().unwrap_or(255) as i32;
    for px in raw.chunks_exact_mut(4) {
        let r = px.first().copied().unwrap_or(255) as i32;
        let g = px.get(1).copied().unwrap_or(255) as i32;
        let b = px.get(2).copied().unwrap_or(255) as i32;
        let dist_bg = ((r - bg_r).abs() + (g - bg_g).abs() + (b - bg_b).abs()) / 3;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = max_c - min_c;
        let luma = (r * 30 + g * 59 + b * 11) / 100;
        if dist_bg < 38 || (luma > 185 && sat < 65) {
            if let Some(a) = px.get_mut(3) { *a = 0; }
        } else if sat > 45 && luma < 220 {
            let alpha = ((sat - 35) * 6).clamp(130, 255) as u8;
            if let Some(a) = px.get_mut(3) { *a = (*a).min(alpha); }
        } else if luma < 140 {
            let alpha = ((155 - luma) * 5).clamp(110, 255) as u8;
            if let Some(a) = px.get_mut(3) { *a = (*a).min(alpha); }
        } else if let Some(a) = px.get_mut(3) {
            *a = 0;
        }
    }
    let arc = Arc::new(raw);
    im.orig_rgba = arc.clone();
    im.rgba = arc;
    im.layer = ImageLayer::OverlayStamp;
    if im.w_mm > 48.0 {
        let sc = 42.0 / im.w_mm;
        im.w_mm *= sc;
        im.h_mm *= sc;
    }
    apply_image_color_fx(im);
}
pub fn rotate_image_90(im: &mut ImageBlock) {
    let Some(buf) = RgbaImage::from_raw(im.width_px as u32, im.height_px as u32, (*im.orig_rgba).clone()) else {
        return;
    };
    let rot = imageops::rotate90(&buf);
    im.width_px = rot.width() as usize;
    im.height_px = rot.height() as usize;
    std::mem::swap(&mut im.w_mm, &mut im.h_mm);
    im.orig_rgba = Arc::new(rot.into_raw());
    apply_image_color_fx(im);
}

pub fn impose_2up_a5_to_a4(sheets: &[MtkSheet]) -> Vec<MtkSheet> {
    let a4_land = PageGeometry {
        width_mm: 297.0,
        height_mm: 210.0,
        margin_top_mm: 8.0,
        margin_bottom_mm: 8.0,
        margin_left_mm: 8.0,
        margin_right_mm: 8.0,
    };
    let mut out = Vec::new();
    for pair in sheets.chunks(2) {
        let mut boxes = Vec::new();
        let mut lines = Vec::new();
        for (slot, sh) in pair.iter().enumerate() {
            let half_w = 142.0_f32;
            let max_h = 194.0_f32;
            let sx = half_w / sh.geom.width_mm.max(1.0);
            let sy = max_h / sh.geom.height_mm.max(1.0);
            let sc = sx.min(sy);
            let ox = if slot == 0 { 6.0 } else { 151.0 };
            let oy = 8.0 + (max_h - sh.geom.height_mm * sc) * 0.5;
            for ln in &sh.lines {
                lines.push(crate::model::PdfLine {
                    page: out.len(),
                    x0_mm: ox + ln.x0_mm * sc,
                    y0_mm: oy + ln.y0_mm * sc,
                    x1_mm: ox + ln.x1_mm * sc,
                    y1_mm: oy + ln.y1_mm * sc,
                    is_blue: ln.is_blue,
                });
            }
            for bx in &sh.boxes {
                let mut nb = bx.clone();
                nb.x_mm = ox + bx.x_mm * sc;
                nb.y_mm = oy + bx.y_mm * sc;
                nb.w_mm = bx.w_mm * sc;
                nb.h_mm = bx.h_mm * sc;
                if let BoxContent::Text { ref mut font_pt, .. } = nb.content {
                    *font_pt = (*font_pt * sc).max(5.0);
                }
                boxes.push(nb);
            }
        }
        out.push(MtkSheet { geom: a4_land.clone(), lines, boxes });
    }
    out
}
pub fn export_as_scan_pdf(
    sheets: &[MtkSheet],
    redactions: &[(usize, f32, f32, f32, f32)],
    scan_look: bool,
    path: &Path,
) -> Result<(), String> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

    let dpi = 150.0_f32;
    let mm_to_px = dpi / 25.4;
    let pt_to_px = dpi / 72.0;

    let mut font_refs: Vec<Option<FontRef<'static>>> = Vec::new();
    for b in EMBEDDED_FONTS {
        font_refs.push(FontRef::try_from_slice(b.bytes).ok());
    }

    let mut scan_sheets = Vec::new();
    for (si, sh) in sheets.iter().enumerate() {
        let w_px = (sh.geom.width_mm * mm_to_px).round().max(100.0) as usize;
        let h_px = (sh.geom.height_mm * mm_to_px).round().max(100.0) as usize;
        let mut buf = vec![255u8; w_px * h_px * 4];

        for bx in &sh.boxes {
            if let BoxContent::Img { im, .. } = &bx.content {
                if !im.layer.is_overlay() {
                    blit_img_to_scan(&mut buf, w_px, h_px, im, bx.x_mm * mm_to_px, bx.y_mm * mm_to_px, bx.w_mm * mm_to_px, bx.h_mm * mm_to_px);
                }
            }
        }
        for ln in &sh.lines {
            let col = if ln.is_blue { [30, 64, 175, 255] } else { [35, 40, 50, 255] };
            draw_line_scan(&mut buf, w_px, h_px, ln.x0_mm * mm_to_px, ln.y0_mm * mm_to_px, ln.x1_mm * mm_to_px, ln.y1_mm * mm_to_px, col);
        }
        for bx in &sh.boxes {
            match &bx.content {
                BoxContent::Text { text, bold, italic, font_pt, font_name, color, hidden_layer, .. } => { if *hidden_layer { continue; }
                    let slot = font_slot_index(font_name, *bold, *italic);
                    if let Some(Some(f)) = font_refs.get(slot) {
                        let scale = PxScale::from(font_pt * pt_to_px);
                        let sf = f.as_scaled(scale);
                        let [tr_c, tg_c, tb_c] = color.unwrap_or([22, 24, 30]); let mut cx = bx.x_mm * mm_to_px;
                        let cy = bx.y_mm * mm_to_px + sf.ascent();
                        for ch in text.chars() {
                            let gid = f.glyph_id(ch);
                            let g = gid.with_scale_and_position(scale, ab_glyph::point(cx, cy));
                            if let Some(og) = f.outline_glyph(g) {
                                let b = og.px_bounds();
                                og.draw(|gx, gy, cov| {
                                    let px = b.min.x as i32 + gx as i32;
                                    let py = b.min.y as i32 + gy as i32;
                                    if px >= 0 && py >= 0 && (px as usize) < w_px && (py as usize) < h_px {
                                        let idx = (py as usize * w_px + px as usize) * 4;
                                        blend_pixel(&mut buf, idx, tr_c, tg_c, tb_c, (cov * 235.0) as u8);
                                    }
                                });
                            }
                            cx += sf.h_advance(gid);
                        }
                    }
                }
                BoxContent::Cell { text, borders, .. } => {
                    let x0 = (bx.x_mm * mm_to_px) as i32;
                    let y0 = (bx.y_mm * mm_to_px) as i32;
                    let x1 = ((bx.x_mm + bx.w_mm) * mm_to_px) as i32;
                    let y1 = ((bx.y_mm + bx.h_mm) * mm_to_px) as i32;
                    if *borders {
                        draw_rect_stroke(&mut buf, w_px, h_px, x0, y0, x1, y1, [70, 75, 85, 255]);
                    }
                    if let Some(Some(f)) = font_refs.first() {
                        let scale = PxScale::from(10.5 * pt_to_px);
                        let sf = f.as_scaled(scale);
                        let [tr_c, tg_c, tb_c] = [22u8, 24, 30]; let mut cx = (x0 + 4) as f32;
                        let cy = (y0 + 3) as f32 + sf.ascent();
                        for ch in text.chars() {
                            if cx > (x1 - 4) as f32 { break; }
                            let gid = f.glyph_id(ch);
                            let g = gid.with_scale_and_position(scale, ab_glyph::point(cx, cy));
                            if let Some(og) = f.outline_glyph(g) {
                                let b = og.px_bounds();
                                og.draw(|gx, gy, cov| {
                                    let px = b.min.x as i32 + gx as i32;
                                    let py = b.min.y as i32 + gy as i32;
                                    if px >= 0 && py >= 0 && (px as usize) < w_px && (py as usize) < h_px {
                                        let idx = (py as usize * w_px + px as usize) * 4;
                                        blend_pixel(&mut buf, idx, tr_c, tg_c, tb_c, (cov * 235.0) as u8);
                                    }
                                });
                            }
                            cx += sf.h_advance(gid);
                        }
                    }
                }
                BoxContent::Img { .. } => {}
            }
        }
        for bx in &sh.boxes {
            if let BoxContent::Img { im, .. } = &bx.content {
                if im.layer.is_overlay() {
                    blit_img_to_scan(&mut buf, w_px, h_px, im, bx.x_mm * mm_to_px, bx.y_mm * mm_to_px, bx.w_mm * mm_to_px, bx.h_mm * mm_to_px);
                }
            }
        }
        for &(rsi, rx, ry, rw, rh) in redactions {
            if rsi == si {
                let x0 = (rx * mm_to_px) as i32;
                let y0 = (ry * mm_to_px) as i32;
                let x1 = ((rx + rw) * mm_to_px) as i32;
                let y1 = ((ry + rh) * mm_to_px) as i32;
                for py in y0.max(0)..y1.min(h_px as i32) {
                    for px in x0.max(0)..x1.min(w_px as i32) {
                        let idx = (py as usize * w_px + px as usize) * 4;
                        if let Some(s) = buf.get_mut(idx..idx + 4) { s.copy_from_slice(&[15, 15, 18, 255]); }
                    }
                }
            }
        }
        if scan_look {
            apply_scan_distortion(&mut buf, w_px, h_px, si as u32);
        }
        let arc = Arc::new(buf);
        let im = ImageBlock {
            id: next_image_id(), width_px: w_px, height_px: h_px,
            w_mm: sh.geom.width_mm, h_mm: sh.geom.height_mm,
            rgba: arc.clone(), orig_rgba: arc, page: si, x_mm: 0.0, y_mm: 0.0,
            layer: ImageLayer::Underlay, brightness: 0.0, contrast: 1.0, opacity: 1.0, tint_blue: false,
        };
        scan_sheets.push(MtkSheet {
            geom: sh.geom.clone(),
            lines: Vec::new(),
            boxes: vec![MtkBox { x_mm: 0.0, y_mm: 0.0, w_mm: sh.geom.width_mm, h_mm: sh.geom.height_mm, content: BoxContent::Img { block_idx: 0, im } }],
        });
    }
    export_sheets_to_pdf(&scan_sheets, path)
}
fn draw_line_scan(buf: &mut [u8], bw: usize, bh: usize, x0: f32, y0: f32, x1: f32, y1: f32, c: [u8; 4]) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as i32;
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let px = (x0 + (x1 - x0) * t).round() as i32;
        let py = (y0 + (y1 - y0) * t).round() as i32;
        if px >= 0 && py >= 0 && (px as usize) < bw && (py as usize) < bh {
            let idx = (py as usize * bw + px as usize) * 4;
            if let Some(dst) = buf.get_mut(idx..idx + 4) { dst.copy_from_slice(&c); }
        }
    }
}

fn blit_img_to_scan(buf: &mut [u8], bw: usize, bh: usize, im: &ImageBlock, x: f32, y: f32, w: f32, h: f32) {
    let x0 = x.round() as i32;
    let y0 = y.round() as i32;
    let dw = w.round().max(1.0) as i32;
    let dh = h.round().max(1.0) as i32;
    for dy in 0..dh {
        let py = y0 + dy;
        if py < 0 || py >= bh as i32 { continue; }
        let sy = ((dy as f32 / dh as f32) * im.height_px as f32) as usize;
        for dx in 0..dw {
            let px = x0 + dx;
            if px < 0 || px >= bw as i32 { continue; }
            let sx = ((dx as f32 / dw as f32) * im.width_px as f32) as usize;
            let sidx = (sy.min(im.height_px.saturating_sub(1)) * im.width_px + sx.min(im.width_px.saturating_sub(1))) * 4;
            if let Some(sp) = im.rgba.get(sidx..sidx + 4) {
                let didx = (py as usize * bw + px as usize) * 4;
                blend_pixel(buf, didx, sp[0], sp[1], sp[2], sp[3]);
            }
        }
    }
}
fn blend_pixel(buf: &mut [u8], idx: usize, sr: u8, sg: u8, sb: u8, sa: u8) {
    if sa == 0 { return; }
    if let Some(dp) = buf.get_mut(idx..idx + 4) {
        let a = sa as u32;
        let inv = 255 - a;
        dp[0] = ((sr as u32 * a + dp[0] as u32 * inv) / 255) as u8;
        dp[1] = ((sg as u32 * a + dp[1] as u32 * inv) / 255) as u8;
        dp[2] = ((sb as u32 * a + dp[2] as u32 * inv) / 255) as u8;
        dp[3] = 255;
    }
}

fn draw_rect_stroke(buf: &mut [u8], bw: usize, bh: usize, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
    for x in x0.max(0)..x1.min(bw as i32) {
        for y in [y0, y1] {
            if y >= 0 && y < bh as i32 {
                if let Some(s) = buf.get_mut((y as usize * bw + x as usize) * 4..(y as usize * bw + x as usize) * 4 + 4) { s.copy_from_slice(&c); }
            }
        }
    }
    for y in y0.max(0)..y1.min(bh as i32) {
        for x in [x0, x1] {
            if x >= 0 && x < bw as i32 {
                if let Some(s) = buf.get_mut((y as usize * bw + x as usize) * 4..(y as usize * bw + x as usize) * 4 + 4) { s.copy_from_slice(&c); }
            }
        }
    }
}

fn apply_scan_distortion(buf: &mut [u8], w: usize, h: usize, seed: u32) {
    let mut rng = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    let mut rotated = vec![248u8; w * h * 4];
    let ang = if seed % 2 == 0 { 0.0065_f32 } else { -0.0055_f32 };
    let (sin_a, cos_a) = ang.sin_cos();
    let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let sx = (dx * cos_a + dy * sin_a + cx).round() as i32;
            let sy = (-dx * sin_a + dy * cos_a + cy).round() as i32;
            let didx = (y * w + x) * 4;
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                let sidx = (sy as usize * w + sx as usize) * 4;
                if let (Some(src), Some(dst)) = (buf.get(sidx..sidx + 4), rotated.get_mut(didx..didx + 4)) {
                    dst.copy_from_slice(src);
                }
            }
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((rng >> 24) as i32 % 9) - 4;
            if let Some(dst) = rotated.get_mut(didx..didx + 3) {
                for ch in dst.iter_mut() {
                    *ch = (*ch as i32 + noise - 3).clamp(0, 255) as u8;
                }
            }
        }
    }
    buf.copy_from_slice(&rotated);
}
pub fn burn_redactions_permanent(
    doc: &mut crate::model::DocumentState,
    sheets: &[MtkSheet],
    keep_layout: bool,
    clear_history: bool,
) {
    if doc.redactions.is_empty() { return; }
    let mut mask_chars: std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>> = std::collections::BTreeMap::new();
    let mut mask_cells: std::collections::BTreeSet<(usize, usize, usize)> = std::collections::BTreeSet::new();
    for &(rsi, rx, ry, rw, rh) in &doc.redactions {
        let Some(sh) = sheets.get(rsi) else { continue };
        let (rx1, ry1) = (rx + rw, ry + rh);
        for bx in &sh.boxes {
            if bx.x_mm + bx.w_mm < rx || bx.x_mm > rx1 || bx.y_mm + bx.h_mm < ry || bx.y_mm > ry1 { continue; }
            match &bx.content {
                BoxContent::Text { block_idx, char_start, text, bold, italic, font_pt, font_name, .. } => {
                    if text.is_empty() { continue; }
                    
                    let mut cx = bx.x_mm;
                    let set = mask_chars.entry(*block_idx).or_default();
                    for k in 0..text.chars().count() {
                        let ch = text.chars().nth(k).unwrap_or(' '); let cw = crate::fonts::measure_glyph_mm(ch, *font_pt, *bold, *italic, font_name); let cx0 = cx; cx += cw;
                        if cx0 + cw > rx && cx0 < rx1 { set.insert(*char_start + k); }
                    }
                }
                BoxContent::Cell { block_idx, row, col, .. } => { mask_cells.insert((*block_idx, *row, *col)); }
                BoxContent::Img { .. } => {}
            }
        }
    }
    for (bi, set) in mask_chars {
        if let Some(crate::model::DocBlock::Para(p)) = doc.blocks.get_mut(bi) {
            let mut pos = 0usize;
            for r in &mut p.runs {
                let mut rebuilt = String::with_capacity(r.text.len());
                for ch in r.text.chars() {
                    if set.contains(&pos) { if keep_layout && !r.hidden_layer { rebuilt.push('█'); } } else { rebuilt.push(ch); }
                    pos += 1;
                }
                r.text = rebuilt;
            }
        }
    }
    for (bi, r_idx, c_idx) in mask_cells {
        if let Some(crate::model::DocBlock::Table(tb)) = doc.blocks.get_mut(bi) {
            if let Some(cell) = tb.rows.get_mut(r_idx).and_then(|r| r.get_mut(c_idx)) {
                if keep_layout { *cell = "█".repeat(cell.chars().count().max(1)); } else { cell.clear(); }
            }
        }
    }
    doc.pdf_lines.retain(|ln| {
        !doc.redactions.iter().any(|&(rsi, rx, ry, rw, rh)| {
            ln.page == rsi
                && ln.x0_mm.min(ln.x1_mm) <= rx + rw
                && ln.x0_mm.max(ln.x1_mm) >= rx
                && ln.y0_mm.min(ln.y1_mm) <= ry + rh
                && ln.y0_mm.max(ln.y1_mm) >= ry
        })
    });
    for &(rsi, rx, ry, rw, rh) in &doc.redactions {
        for blk in &mut doc.blocks {
            if let crate::model::DocBlock::Img(im) = blk {
                if im.page != rsi || im.w_mm <= 0.1 || im.h_mm <= 0.1 { continue; }
                let ix0 = (rx.max(im.x_mm) - im.x_mm).max(0.0);
                let iy0 = (ry.max(im.y_mm) - im.y_mm).max(0.0);
                let ix1 = ((rx + rw).min(im.x_mm + im.w_mm) - im.x_mm).max(0.0);
                let iy1 = ((ry + rh).min(im.y_mm + im.h_mm) - im.y_mm).max(0.0);
                if ix1 <= ix0 || iy1 <= iy0 { continue; }
                let px0 = ((ix0 / im.w_mm) * im.width_px as f32).floor() as usize;
                let py0 = ((iy0 / im.h_mm) * im.height_px as f32).floor() as usize;
                let px1 = ((ix1 / im.w_mm) * im.width_px as f32).ceil().min(im.width_px as f32) as usize;
                let py1 = ((iy1 / im.h_mm) * im.height_px as f32).ceil().min(im.height_px as f32) as usize;
                let mut raw = (*im.rgba).clone();
                let mut orig = (*im.orig_rgba).clone();
                for py in py0..py1 { for px in px0..px1 {
                    let idx = (py * im.width_px + px) * 4;
                    if let Some(s) = raw.get_mut(idx..idx + 4) { s.copy_from_slice(&[15u8, 15, 18, 255]); }
                    if let Some(s) = orig.get_mut(idx..idx + 4) { s.copy_from_slice(&[15u8, 15, 18, 255]); }
                } }
                im.id = next_image_id();
                im.rgba = Arc::new(raw);
                im.orig_rgba = Arc::new(orig);
            }
        }
    }
    doc.redactions.clear();
    if clear_history {
        doc.undo_stack.clear();
        doc.xray.clear_metadata();
    }
}

pub fn downsample_image_dpi(im: &mut ImageBlock, target_dpi: f32) -> bool {
    if im.w_mm <= 1.0 || im.h_mm <= 1.0 || im.width_px == 0 || im.height_px == 0 { return false; }
    let nw = ((im.w_mm / 25.4) * target_dpi).round().max(16.0) as usize;
    let nh = ((im.h_mm / 25.4) * target_dpi).round().max(16.0) as usize;
    if nw >= im.width_px && nh >= im.height_px { return false; }
    let Some(buf) = RgbaImage::from_raw(im.width_px as u32, im.height_px as u32, (*im.orig_rgba).clone()) else { return false; };
    let resized = imageops::resize(&buf, nw as u32, nh as u32, imageops::FilterType::CatmullRom);
    im.width_px = nw;
    im.height_px = nh;
    im.orig_rgba = Arc::new(resized.into_raw());
    apply_image_color_fx(im);
    true
}
