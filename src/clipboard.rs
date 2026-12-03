use crate::model::{
    next_image_id, BlockRole, DocBlock, DocumentState, ImageBlock, ImageLayer, Paragraph,
    TextAlign, TextRun,
};
use std::sync::Arc;

fn norm_runs(p: &mut Paragraph) {
    let mut out: Vec<TextRun> = Vec::new();
    for r in p.runs.drain(..) {
        if r.text.is_empty() {
            continue;
        }
        if let Some(prev) = out.last_mut() {
            if prev.bold == r.bold
                && prev.italic == r.italic
                && (prev.font_size_pt - r.font_size_pt).abs() < 0.01
                && prev.font_name == r.font_name
                && prev.orig_font_name == r.orig_font_name
                && prev.color == r.color
                && prev.hidden_layer == r.hidden_layer
            {
                prev.text.push_str(&r.text);
                continue;
            }
        }
        out.push(r);
    }
    if out.is_empty() {
        out.push(TextRun::default_plain(String::new()));
    }
    p.runs = out;
}
pub fn selection_bounds(doc: &DocumentState) -> Option<((usize, usize), (usize, usize))> {
    let a = doc.anchor?;
    let b = (doc.cursor_block, doc.cursor_char);
    if a == b {
        None
    } else if a < b {
        Some((a, b))
    } else {
        Some((b, a))
    }
}

pub fn has_selection(doc: &DocumentState) -> bool {
    selection_bounds(doc).is_some()
}

pub fn block_char_len(doc: &DocumentState, idx: usize) -> usize {
    match doc.blocks.get(idx) {
        Some(DocBlock::Para(p)) => p.runs.iter().map(|r| r.text.chars().count()).sum(),
        _ => 0,
    }
}

pub fn selection_for_block(doc: &DocumentState, idx: usize) -> Option<(usize, usize)> {
    let ((b0, c0), (b1, c1)) = selection_bounds(doc)?;
    if idx < b0 || idx > b1 {
        return None;
    }
    let tot = block_char_len(doc, idx);
    let (s, e) = (
        if idx == b0 { c0.min(tot) } else { 0 },
        if idx == b1 { c1.min(tot) } else { tot },
    );
    if s < e {
        Some((s, e))
    } else {
        None
    }
}
fn insert_single_line(doc: &mut DocumentState, line: &str) {
    if line.is_empty() {
        return;
    }
    doc.ensure_text_cursor();
    let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) else {
        return;
    };
    if p.runs.is_empty() {
        p.runs.push(TextRun::default_plain(String::new()));
    }
    let (mut rem, mut ins) = (doc.cursor_char, false);
    for r in &mut p.runs {
        let len = r.text.chars().count();
        if rem < len || (rem == len && r.text.is_empty()) {
            let b = r
                .text
                .char_indices()
                .nth(rem)
                .map(|(x, _)| x)
                .unwrap_or(r.text.len());
            r.text.insert_str(b, line);
            doc.cursor_char += line.chars().count();
            ins = true;
            break;
        }
        rem -= len;
    }
    if !ins {
        if let Some(last) = p.runs.last_mut() {
            last.text.push_str(line);
            doc.cursor_char += line.chars().count();
        }
    }
    norm_runs(p);
}
pub fn insert_text(doc: &mut DocumentState, t: &str) {
    if t.is_empty() {
        return;
    }
    let norm = t.replace("\r\n", "\n").replace('\r', "\n");
    for (i, part) in norm.split('\n').enumerate() {
        if i > 0 {
            split_paragraph_inner(doc);
        }
        insert_single_line(doc, part);
    }
}

fn split_paragraph_inner(doc: &mut DocumentState) {
    doc.ensure_text_cursor();
    let idx = doc.cursor_block;
    let ch_pos = doc.cursor_char;
    let Some(DocBlock::Para(p)) = doc.blocks.get_mut(idx) else {
        return;
    };
    let (mut left_runs, mut right_runs, mut pos) = (Vec::new(), Vec::new(), 0usize);
    for r in &p.runs {
        let len = r.text.chars().count();
        if pos + len <= ch_pos {
            left_runs.push(r.clone());
        } else if pos >= ch_pos {
            right_runs.push(r.clone());
        } else {
            let cut = ch_pos - pos;
            let ch: Vec<char> = r.text.chars().collect();
            let lt: String = ch.iter().take(cut).collect();
            let rt: String = ch.iter().skip(cut).collect();
            if !lt.is_empty() {
                left_runs.push(TextRun { text: lt, ..r.clone() });
            }
            if !rt.is_empty() {
                right_runs.push(TextRun { text: rt, ..r.clone() });
            }
        }
        pos += len;
    }
    p.runs = left_runs;
    norm_runs(p);
    let mut np = Paragraph {
        runs: right_runs,
        align: TextAlign::Left,
        role: BlockRole::Body,
        first_line_mm: 0.0,
        left_indent_mm: 0.0,
        pos_mm: None,
        page: 0,
    };
    norm_runs(&mut np);
    doc.blocks.insert(idx + 1, DocBlock::Para(np));
    doc.cursor_block = idx + 1;
    doc.cursor_char = 0;
    doc.anchor = None;
}
pub fn split_paragraph_on_enter(doc: &mut DocumentState) {
    doc.ensure_text_cursor();
    doc.push_undo();
    delete_selection(doc);
    split_paragraph_inner(doc);
}

pub fn backspace_action(doc: &mut DocumentState) {
    doc.ensure_text_cursor();
    doc.push_undo();
    if has_selection(doc) {
        delete_selection(doc);
        return;
    }
    if doc.cursor_char > 0 {
        let tot = block_char_len(doc, doc.cursor_block);
        doc.cursor_char = doc.cursor_char.min(tot);
        if doc.cursor_char > 0 {
            doc.anchor = Some((doc.cursor_block, doc.cursor_char - 1));
            delete_selection(doc);
        }
        return;
    }
    let cur = doc.cursor_block;
    if cur == 0 || cur >= doc.blocks.len() {
        return;
    }
    let Some(pidx) = (0..cur)
        .rev()
        .find(|&i| matches!(doc.blocks.get(i), Some(DocBlock::Para(_))))
    else {
        return;
    };
    let plen = block_char_len(doc, pidx);
    let cblk = doc.blocks.remove(cur);
    if let (DocBlock::Para(cp), Some(DocBlock::Para(pp))) = (cblk, doc.blocks.get_mut(pidx)) {
        for r in cp.runs {
            if !r.text.is_empty() {
                pp.runs.push(r);
            }
        }
        norm_runs(pp);
    }
    doc.cursor_block = pidx;
    doc.cursor_char = plen;
    doc.anchor = None;
}
pub fn delete_selection(doc: &mut DocumentState) {
    let Some(((b0, c0), (b1, c1))) = selection_bounds(doc) else {
        doc.anchor = None;
        return;
    };
    if b0 >= doc.blocks.len() {
        doc.anchor = None;
        return;
    }
    let b1 = b1.min(doc.blocks.len() - 1);
    let (mut left_runs, mut right_runs) = (Vec::new(), Vec::new());
    let mut fallback = TextRun::default_plain(String::new());
    if let Some(DocBlock::Para(p0)) = doc.blocks.get(b0) {
        if let Some(r0) = p0.runs.first() {
            fallback = r0.clone();
        }
        let mut pos = 0usize;
        for r in &p0.runs {
            let len = r.text.chars().count();
            if pos + len <= c0 {
                left_runs.push(r.clone());
            } else if pos < c0 {
                let txt: String = r.text.chars().take(c0 - pos).collect();
                if !txt.is_empty() {
                    left_runs.push(TextRun { text: txt, ..r.clone() });
                }
            }
            pos += len;
        }
    }
    if let Some(DocBlock::Para(p1)) = doc.blocks.get(b1) {
        let mut pos = 0usize;
        for r in &p1.runs {
            let len = r.text.chars().count();
            if pos >= c1 {
                right_runs.push(r.clone());
            } else if pos + len > c1 {
                let txt: String = r.text.chars().skip(c1 - pos).collect();
                if !txt.is_empty() {
                    right_runs.push(TextRun { text: txt, ..r.clone() });
                }
            }
            pos += len;
        }
    }
    if b1 > b0 {
        doc.blocks.drain(b0 + 1..=b1);
    }
    left_runs.extend(right_runs);
    if left_runs.is_empty() {
        left_runs.push(TextRun { text: String::new(), ..fallback });
    }
    if let Some(DocBlock::Para(p0)) = doc.blocks.get_mut(b0) {
        p0.runs = left_runs;
        norm_runs(p0);
    }
    doc.cursor_block = b0;
    doc.cursor_char = c0.min(block_char_len(doc, b0));
    doc.anchor = None;
}
pub fn copy_selection(doc: &DocumentState) {
    let Some(((b0, c0), (b1, c1))) = selection_bounds(doc) else {
        return;
    };
    let mut lines = Vec::new();
    for idx in b0..=b1 {
        if let Some(DocBlock::Para(p)) = doc.blocks.get(idx) {
            let full: String = p.runs.iter().map(|r| r.text.as_str()).collect();
            let tot = full.chars().count();
            let (s, e) = (
                if idx == b0 { c0.min(tot) } else { 0 },
                if idx == b1 { c1.min(tot) } else { tot },
            );
            lines.push(full.chars().skip(s).take(e.saturating_sub(s)).collect::<String>());
        }
    }
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(lines.join("\n"));
    }
}

pub fn paste_clipboard(doc: &mut DocumentState) {
    let Ok(mut cb) = arboard::Clipboard::new() else {
        return;
    };
    if let Ok(txt) = cb.get_text() {
        if !txt.is_empty() {
            doc.push_undo();
            delete_selection(doc);
            insert_text(doc, &txt);
            return;
        }
    }
    if let Ok(im) = cb.get_image() {
        let (w, h) = (im.width.max(1), im.height.max(1));
        let w_mm = (w as f32 * 0.264).clamp(20.0, 140.0);
        let h_mm = w_mm * (h as f32 / w as f32);
        doc.push_undo();
        doc.blocks.push(DocBlock::Img(ImageBlock {
            id: next_image_id(),
            page: 0,
            x_mm: 30.0,
            y_mm: 55.0,
            w_mm,
            h_mm,
            width_px: w,
            height_px: h,
            rgba: Arc::new(im.bytes.clone().into_owned()),
            orig_rgba: Arc::new(im.bytes.into_owned()),
            layer: ImageLayer::InlineFlow,
            brightness: 0.0,
            contrast: 1.0,
            opacity: 1.0,
            tint_blue: false,
        }));
    }
}
fn apply_run_style(
    r: &mut TextRun,
    font: &Option<String>,
    pt: Option<f32>,
    toggle_bold: bool,
    toggle_italic: bool,
    new_color: Option<Option<[u8; 3]>>,
) {
    
    if let Some(ref f) = font {
        r.font_name = f.clone();
        r.orig_font_name = None;
    }
    if let Some(sz) = pt { r.font_size_pt = sz; }
    if toggle_bold { r.bold = !r.bold; }
    if toggle_italic { r.italic = !r.italic; }
    if let Some(col) = new_color { r.color = col; }
}

pub fn style_selection_ex(
    doc: &mut DocumentState,
    font: Option<String>,
    pt: Option<f32>,
    toggle_bold: bool,
    toggle_italic: bool,
    new_color: Option<Option<[u8; 3]>>,
) {
    if has_selection(doc) { unlock_pdf_to_flow(doc); }
    let Some(((b0, c0), (b1, c1))) = selection_bounds(doc) else {
        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) {
            let (mut out, mut pos, mut done) = (Vec::new(), 0usize, false);
            for r in &p.runs {
                let len = r.text.chars().count();
                if !done && doc.cursor_char >= pos && doc.cursor_char <= pos + len {
                    let cut = doc.cursor_char - pos;
                    let ch: Vec<char> = r.text.chars().collect();
                    if cut > 0 { out.push(TextRun { text: ch.iter().take(cut).collect(), ..r.clone() }); }
                    let mut mid = TextRun { text: String::new(), ..r.clone() };
                    apply_run_style(&mut mid, &font, pt, toggle_bold, toggle_italic, new_color);
                    out.push(mid);
                    if cut < len { out.push(TextRun { text: ch.iter().skip(cut).collect(), ..r.clone() }); }
                    done = true;
                } else { out.push(r.clone()); }
                pos += len;
            }
            if done { p.runs = out; }
        }
        return;
    };
    doc.push_undo();
    for idx in b0..=b1 {
        let Some(DocBlock::Para(p)) = doc.blocks.get_mut(idx) else { continue; };
        let tot: usize = p.runs.iter().map(|r| r.text.chars().count()).sum();
        let (s0, s1) = (if idx == b0 { c0.min(tot) } else { 0 }, if idx == b1 { c1.min(tot) } else { tot });
        if s0 >= s1 { continue; }
        let (mut out, mut pos) = (Vec::new(), 0usize);
        for r in &p.runs {
            let len = r.text.chars().count();
            let (rs, re) = (pos, pos + len);
            pos = re;
            if re <= s0 || rs >= s1 { out.push(r.clone()); continue; }
            let (a, b) = (s0.max(rs) - rs, s1.min(re) - rs);
            let ch: Vec<char> = r.text.chars().collect();
            if a > 0 { out.push(TextRun { text: ch.iter().take(a).collect(), ..r.clone() }); }
            if a < b {
                let mut st = TextRun { text: ch.iter().skip(a).take(b - a).collect(), ..r.clone() };
                apply_run_style(&mut st, &font, pt, toggle_bold, toggle_italic, new_color);
                out.push(st);
            }
            if b < len { out.push(TextRun { text: ch.iter().skip(b).collect(), ..r.clone() }); }
        }
        p.runs = out;
        norm_runs(p);
    }
}
pub fn style_selection(doc: &mut DocumentState, font: Option<String>, pt: Option<f32>, toggle_bold: bool, toggle_italic: bool) {
    if has_selection(doc) { unlock_pdf_to_flow(doc); }
style_selection_ex(doc, font, pt, toggle_bold, toggle_italic, None);
}

pub fn set_role_for_selection(doc: &mut DocumentState, role: BlockRole, align: TextAlign) {
    doc.push_undo();
    let (b0, b1) = selection_bounds(doc).map(|((a, _), (b, _))| (a, b)).unwrap_or((doc.cursor_block, doc.cursor_block));
    for idx in b0..=b1 {
        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(idx) {
            p.role = role;
            p.align = align;
            for r in &mut p.runs { r.bold = role == BlockRole::Heading; }
            norm_runs(p);
        }
    }
}

pub fn set_align_for_selection(doc: &mut DocumentState, align: TextAlign) {
    if has_selection(doc) { unlock_pdf_to_flow(doc); }
doc.push_undo();
    let (b0, b1) = selection_bounds(doc).map(|((a, _), (b, _))| (a, b)).unwrap_or((doc.cursor_block, doc.cursor_block));
    for idx in b0..=b1 {
        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(idx) { p.align = align; }
    }
}

pub fn move_cursor(doc: &mut DocumentState, dx: i32, dy: i32, shift: bool) {
    doc.ensure_text_cursor();
    if shift {
        if doc.anchor.is_none() { doc.anchor = Some((doc.cursor_block, doc.cursor_char)); }
    } else { doc.anchor = None; }
    const ROW_STEP: usize = 68;
    if dx < 0 {
        if doc.cursor_char > 0 { doc.cursor_char -= 1; }
        else if let Some(p) = (0..doc.cursor_block).rev().find(|&i| matches!(doc.blocks.get(i), Some(DocBlock::Para(_)))) {
            doc.cursor_block = p; doc.cursor_char = block_char_len(doc, p);
        }
    } else if dx > 0 {
        let tot = block_char_len(doc, doc.cursor_block);
        if doc.cursor_char < tot { doc.cursor_char += 1; }
        else if let Some(n) = (doc.cursor_block + 1..doc.blocks.len()).find(|&i| matches!(doc.blocks.get(i), Some(DocBlock::Para(_)))) {
            doc.cursor_block = n; doc.cursor_char = 0;
        }
    } else if dy < 0 {
        if doc.cursor_char >= ROW_STEP { doc.cursor_char -= ROW_STEP; }
        else if let Some(p) = (0..doc.cursor_block).rev().find(|&i| matches!(doc.blocks.get(i), Some(DocBlock::Para(_)))) {
            doc.cursor_block = p; doc.cursor_char = doc.cursor_char.min(block_char_len(doc, p));
        } else { doc.cursor_char = 0; }
    } else if dy > 0 {
        let tot = block_char_len(doc, doc.cursor_block);
        if doc.cursor_char + ROW_STEP <= tot { doc.cursor_char += ROW_STEP; }
        else if let Some(n) = (doc.cursor_block + 1..doc.blocks.len()).find(|&i| matches!(doc.blocks.get(i), Some(DocBlock::Para(_)))) {
            doc.cursor_block = n; doc.cursor_char = doc.cursor_char.min(block_char_len(doc, n));
        } else { doc.cursor_char = tot; }
    }
}
pub fn unlock_pdf_to_flow(doc: &mut DocumentState) -> bool {
    let was_fixed = doc.blocks.iter().any(|b| matches!(b, DocBlock::Para(p) if p.pos_mm.is_some()));
    if !was_fixed {
        return false;
    }
    if doc.geom.margin_left_mm < 5.0 { doc.geom.margin_left_mm = 20.0; }
    if doc.geom.margin_right_mm < 5.0 { doc.geom.margin_right_mm = 15.0; }
    if doc.geom.margin_top_mm < 5.0 { doc.geom.margin_top_mm = 15.0; }
    if doc.geom.margin_bottom_mm < 5.0 { doc.geom.margin_bottom_mm = 15.0; }
    doc.show_margin_guides = true;
    doc.pdf_lines.clear();
    for b in &mut doc.blocks {
        match b {
            DocBlock::Para(p) => {
                p.pos_mm = None;
                p.page = 0;
            }
            DocBlock::Img(im) => {
                if matches!(im.layer, ImageLayer::Underlay) {
                    im.layer = ImageLayer::InlineFlow;
                }
            }
            DocBlock::Table(_) => {}
        }
    }
    true
}
