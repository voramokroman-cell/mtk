use crate::model::{
    DocBlock, DocumentState, ImageBlock, PageGeometry, Paragraph, PdfLine, TableBlock, TextAlign,
};

#[derive(Clone, Debug)]
pub enum BoxContent {
    Text {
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
    Img {
        block_idx: usize,
        im: ImageBlock,
    },
    Cell {
        block_idx: usize,
        row: usize,
        col: usize,
        text: String,
        borders: bool,
    },
}

#[derive(Clone, Debug)]
pub struct MtkBox {
    pub x_mm: f32,
    pub y_mm: f32,
    pub w_mm: f32,
    pub h_mm: f32,
    pub content: BoxContent,
}

#[derive(Clone, Debug)]
pub struct MtkSheet {
    pub geom: PageGeometry,
    pub lines: Vec<PdfLine>,
    pub boxes: Vec<MtkBox>,
}
fn free_slots(
    pg: usize,
    y0: f32,
    y1: f32,
    lx: f32,
    rx: f32,
    obs: &[(usize, f32, f32, f32, f32)],
) -> Vec<(f32, f32)> {
    let mut slots = vec![(lx, rx)];
    for &(opg, ox0, oy0, ox1, oy1) in obs {
        if opg != pg || y1 <= oy0 || y0 >= oy1 {
            continue;
        }
        let mut next = Vec::with_capacity(slots.len() + 1);
        for (sx0, sx1) in slots {
            if ox1 <= sx0 || ox0 >= sx1 {
                next.push((sx0, sx1));
            } else {
                if ox0 - sx0 >= 14.0 {
                    next.push((sx0, ox0));
                }
                if sx1 - ox1 >= 14.0 {
                    next.push((ox1, sx1));
                }
            }
        }
        slots = next;
    }
    slots
}
pub fn build_mtk_sheets(
    doc: &DocumentState,
    m_fn: &dyn Fn(char, f32, bool, bool, &str) -> f32,
) -> Vec<MtkSheet> {
    let (base_g, lp, pbs) = (&doc.geom, &doc.landscape_pages, &doc.page_breaks);
    let mut sheets = vec![MtkSheet {
        geom: base_g.for_page(0, lp),
        lines: Vec::new(),
        boxes: Vec::new(),
    }];
    let ensure_sh = |sheets: &mut Vec<MtkSheet>, target: usize| {
        while sheets.len() <= target {
            let n = sheets.len();
            sheets.push(MtkSheet {
                geom: base_g.for_page(n, lp),
                lines: Vec::new(),
                boxes: Vec::new(),
            });
        }
    };
    for ln in &doc.pdf_lines {
        ensure_sh(&mut sheets, ln.page);
        if let Some(sh) = sheets.get_mut(ln.page) {
            sh.lines.push(ln.clone());
        }
    }
    let mut obs = Vec::new();
    for (idx, blk) in doc.blocks.iter().enumerate() {
        if let DocBlock::Img(im) = blk {
            ensure_sh(&mut sheets, im.page);
            if let Some(sh) = sheets.get_mut(im.page) {
                sh.boxes.push(MtkBox {
                    x_mm: im.x_mm,
                    y_mm: im.y_mm,
                    w_mm: im.w_mm,
                    h_mm: im.h_mm,
                    content: BoxContent::Img {
                        block_idx: idx,
                        im: im.clone(),
                    },
                });
            }
            if im.layer.blocks_flow() {
                obs.push((
                    im.page,
                    im.x_mm - 2.0,
                    im.y_mm - 1.5,
                    im.x_mm + im.w_mm + 2.0,
                    im.y_mm + im.h_mm + 1.5,
                ));
            }
        }
    }
    let (mut pg, mut y) = (0usize, base_g.margin_top_mm);
    for (idx, blk) in doc.blocks.iter().enumerate() {
        match blk {
            DocBlock::Para(p) => layout_para(
                idx, p, base_g, lp, pbs, &obs, &mut sheets, &mut pg, &mut y, m_fn,
            ),
            DocBlock::Table(tb) => layout_table(idx, tb, base_g, lp, &obs, &mut sheets, &mut pg, &mut y, m_fn),
            DocBlock::Img(_) => {}
        }
    }
    sheets
}
#[allow(clippy::too_many_arguments)]
fn layout_table(
    block_idx: usize,
    tb: &TableBlock,
    base_g: &PageGeometry,
    lp: &[usize],
    obs: &[(usize, f32, f32, f32, f32)],
    sheets: &mut Vec<MtkSheet>,
    pg: &mut usize,
    y: &mut f32,
    m_fn: &dyn Fn(char, f32, bool, bool, &str) -> f32,
) {
    for (r_idx, row) in tb.rows.iter().enumerate() {
        let g = base_g.for_page(*pg, lp);
        let def_w = ((g.width_mm - g.margin_left_mm - g.margin_right_mm) / row.len().max(1) as f32).max(15.0);
        let mut max_lines = 1usize;
        for (ci, cell) in row.iter().enumerate() {
            let cw = tb.col_widths_mm.get(ci).copied().unwrap_or(def_w);
            let avail = (cw - 2.5).max(8.0);
            let mut lines = 1usize;
            let mut cur_w = 0.0_f32;
            let sp_w = m_fn(' ', 10.5, false, false, "PT Astra Serif");
            for para_line in cell.split('\n') {
                if cur_w > 0.0 { lines += 1; cur_w = 0.0; }
                for word in para_line.split_whitespace() {
                    let ww: f32 = word.chars().map(|ch| m_fn(ch, 10.5, false, false, "PT Astra Serif")).sum();
                    if cur_w > 0.0 && cur_w + sp_w + ww > avail { lines += 1; cur_w = ww; }
                    else { cur_w += if cur_w > 0.0 { sp_w + ww } else { ww }; }
                }
            }
            max_lines = max_lines.max(lines.max(1));
        }
        let row_h = (max_lines as f32 * 4.7 + 2.5).max(7.5);
        for &(opg, _, oy0, _, oy1) in obs {
            if opg == *pg && *y + row_h > oy0 && *y < oy1 { *y = oy1 + 1.0; }
        }
        if *y + row_h > g.height_mm - g.margin_bottom_mm && *y > g.margin_top_mm + 1.0 {
            *pg += 1;
            *y = base_g.for_page(*pg, lp).margin_top_mm;
        }
        let g = base_g.for_page(*pg, lp);
        while sheets.len() <= *pg {
            let n = sheets.len();
            sheets.push(MtkSheet { geom: base_g.for_page(n, lp), lines: Vec::new(), boxes: Vec::new() });
        }
        let mut cx = g.margin_left_mm;
        for (ci, cell) in row.iter().enumerate() {
            let cw = tb.col_widths_mm.get(ci).copied().unwrap_or(def_w);
            if let Some(sh) = sheets.get_mut(*pg) {
                sh.boxes.push(MtkBox {
                    x_mm: cx, y_mm: *y, w_mm: cw, h_mm: row_h,
                    content: BoxContent::Cell { block_idx, row: r_idx, col: ci, text: cell.clone(), borders: tb.borders },
                });
            }
            cx += cw;
        }
        *y += row_h;
    }
    *y += 3.0;
}
#[derive(Clone)]
struct Tok {
    cs: usize,
    text: String,
    bold: bool,
    italic: bool,
    pt: f32,
    fname: String,
    color: Option<[u8; 3]>,
    hidden_layer: bool,
    w: f32,
    h: f32,
    is_space: bool,
    is_newline: bool,
    word_id: usize,
}

#[allow(clippy::too_many_arguments)]
fn layout_para(
    idx: usize,
    p: &Paragraph,
    base_g: &PageGeometry,
    lp: &[usize],
    pbs: &[(usize, usize)],
    obs: &[(usize, f32, f32, f32, f32)],
    sheets: &mut Vec<MtkSheet>,
    pg: &mut usize,
    y: &mut f32,
    m_fn: &dyn Fn(char, f32, bool, bool, &str) -> f32,
) {
    if let Some((px, py)) = p.pos_mm {
        let target_pg = p.page;
        while sheets.len() <= target_pg {
            let n = sheets.len();
            sheets.push(MtkSheet { geom: base_g.for_page(n, lp), lines: Vec::new(), boxes: Vec::new() });
        }
        let mut cx = px;
        let mut cc = 0usize;
        for r in &p.runs {
            let mul = if r.font_size_pt <= 11.5 { 1.14 } else { 1.24 };
            let lh = (r.font_size_pt * 0.352778 * mul).max(3.5);
            let w: f32 = r.text.chars().map(|ch| m_fn(ch, r.font_size_pt, r.bold, r.italic, &r.font_name)).sum();
            if let Some(sh) = sheets.get_mut(target_pg) {
                sh.boxes.push(MtkBox {
                    x_mm: cx, y_mm: py, w_mm: w.max(1.5), h_mm: lh,
                    content: BoxContent::Text {
                        block_idx: idx, char_start: cc, text: r.text.clone(),
                        bold: r.bold, italic: r.italic, font_pt: r.font_size_pt,
                        font_name: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer,
                    },
                });
            }
            cx += w;
            cc += r.text.chars().count();
        }
        return;
    }
    let cur_g = base_g.for_page(*pg, lp);
    let def_pt = p.runs.first().map(|r| r.font_size_pt).unwrap_or(14.0);
    let def_fname = p.runs.first().map(|r| r.font_name.clone()).unwrap_or_else(|| "PT Astra Serif".into());
    let def_col = p.runs.first().and_then(|r| r.color);
    let mul = if def_pt <= 11.5 { 1.14 } else { 1.32 };
    let def_lh = (def_pt * 0.352778 * mul).max(4.0);
    if p.runs.iter().map(|r| r.text.chars().count()).sum::<usize>() == 0 {
        if *y + def_lh > cur_g.height_mm - cur_g.margin_bottom_mm && *y > cur_g.margin_top_mm + 1.0 {
            *pg += 1;
            *y = base_g.for_page(*pg, lp).margin_top_mm;
        }
        while sheets.len() <= *pg {
            let n = sheets.len();
            sheets.push(MtkSheet { geom: base_g.for_page(n, lp), lines: Vec::new(), boxes: Vec::new() });
        }
        if let Some(sh) = sheets.get_mut(*pg) {
            sh.boxes.push(MtkBox {
                x_mm: cur_g.margin_left_mm + p.left_indent_mm + p.first_line_mm,
                y_mm: *y, w_mm: 2.0, h_mm: def_lh,
                content: BoxContent::Text {
                    block_idx: idx, char_start: 0, text: String::new(),
                    bold: false, italic: false, font_pt: def_pt, font_name: def_fname, color: def_col, hidden_layer: false,
                },
            });
        }
        *y += def_lh;
        if pbs.iter().any(|&(bi, ci)| bi == idx && ci == 0) {
            *pg += 1;
            *y = base_g.for_page(*pg, lp).margin_top_mm;
        }
        return;
    }
    let base_left = cur_g.margin_left_mm + p.left_indent_mm;
    let max_w = (cur_g.width_mm - base_left - cur_g.margin_right_mm).max(20.0);
    let (mut tokens, mut c_idx, mut wid) = (Vec::new(), 0usize, 1usize);
    for r in &p.runs {
        let lh = (r.font_size_pt * 0.352778 * mul).max(4.0);
        let (mut cur, mut cur_w, mut start) = (String::new(), 0.0_f32, c_idx);
        for ch in r.text.chars() {
            if ch == '\n' {
                if !cur.is_empty() {
                    tokens.push(Tok { cs: start, text: std::mem::take(&mut cur), bold: r.bold, italic: r.italic, pt: r.font_size_pt, fname: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer, w: cur_w, h: lh, is_space: false, is_newline: false, word_id: wid });
                    cur_w = 0.0;
                }
                wid += 1;
                tokens.push(Tok { cs: c_idx, text: String::new(), bold: r.bold, italic: r.italic, pt: r.font_size_pt, fname: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer, w: 0.0, h: lh, is_space: false, is_newline: true, word_id: 0 });
                c_idx += 1; start = c_idx; continue;
            }
            let cw = m_fn(ch, r.font_size_pt, r.bold, r.italic, &r.font_name);
            if ch == ' ' || ch == '\u{00A0}' {
                if !cur.is_empty() {
                    tokens.push(Tok { cs: start, text: std::mem::take(&mut cur), bold: r.bold, italic: r.italic, pt: r.font_size_pt, fname: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer, w: cur_w, h: lh, is_space: false, is_newline: false, word_id: wid });
                    cur_w = 0.0;
                }
                wid += 1;
                tokens.push(Tok { cs: c_idx, text: " ".into(), bold: r.bold, italic: r.italic, pt: r.font_size_pt, fname: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer, w: cw, h: lh, is_space: true, is_newline: false, word_id: 0 });
                c_idx += 1; start = c_idx; continue;
            }
            if cur_w + cw > max_w && !cur.is_empty() {
                tokens.push(Tok { cs: start, text: std::mem::take(&mut cur), bold: r.bold, italic: r.italic, pt: r.font_size_pt, fname: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer, w: cur_w, h: lh, is_space: false, is_newline: false, word_id: wid });
                start = c_idx; cur_w = 0.0; wid += 1;
            }
            cur.push(ch); cur_w += cw; c_idx += 1;
        }
        if !cur.is_empty() {
            tokens.push(Tok { cs: start, text: cur, bold: r.bold, italic: r.italic, pt: r.font_size_pt, fname: r.font_name.clone(), color: r.color, hidden_layer: r.hidden_layer, w: cur_w, h: lh, is_space: false, is_newline: false, word_id: wid });
        }
    }
    let (mut line, mut is_first) = (Vec::<Tok>::new(), true);
    let flush = |lt: &mut Vec<Tok>, pg: &mut usize, y: &mut f32, sheets: &mut Vec<MtkSheet>, first_ln: &mut bool, is_last_para_line: bool| {
        while !lt.is_empty() {
            let line_h = lt.iter().map(|t| t.h).fold(def_lh, f32::max);
            let max_pt = lt.iter().map(|t| t.pt).fold(def_pt, f32::max);
            let g0 = base_g.for_page(*pg, lp);
            if *y + line_h > g0.height_mm - g0.margin_bottom_mm && *y > g0.margin_top_mm + 1.0 {
                *pg += 1; *y = base_g.for_page(*pg, lp).margin_top_mm;
            }
            let g = base_g.for_page(*pg, lp);
            let indent = if *first_ln { p.first_line_mm } else { 0.0 };
            let lx = g.margin_left_mm + p.left_indent_mm + indent;
            let rx = g.width_mm - g.margin_right_mm;
            let slots = free_slots(*pg, *y, *y + line_h, lx, rx, obs);
            if slots.is_empty() {
                *y += line_h * 0.5;
                continue;
            }
            let baseline_y = *y + (line_h - max_pt * 0.352778) * 0.5 + max_pt * 0.352778 * 0.82;
            while sheets.len() <= *pg {
                let n = sheets.len();
                sheets.push(MtkSheet { geom: base_g.for_page(n, lp), lines: Vec::new(), boxes: Vec::new() });
            }
            let total_slots = slots.len();
            for (si, (slx, srx)) in slots.into_iter().enumerate() {
                if lt.is_empty() { break; }
                let avail = (srx - slx).max(1.0);
                let (mut kept, mut rest, mut acc_w) = (Vec::new(), Vec::new(), 0.0_f32);
                while let Some(tok) = lt.first() {
                    if kept.is_empty() && tok.is_space && si > 0 {
                        lt.remove(0);
                        continue;
                    }
                    let wid = tok.word_id;
                    let mut gend = 1usize;
                    if wid > 0 {
                        while gend < lt.len() && lt[gend].word_id == wid { gend += 1; }
                    }
                    let gw: f32 = lt[..gend].iter().map(|t| t.w).sum();
                    if acc_w + gw <= avail || (kept.is_empty() && si == 0) {
                        acc_w += gw;
                        kept.extend(lt.drain(..gend));
                    } else {
                        rest.extend(lt.drain(..));
                        break;
                    }
                }
                *lt = rest;
                while kept.last().is_some_and(|t| t.is_space) {
                    if let Some(sp) = kept.pop() { acc_w -= sp.w; }
                }
                if kept.is_empty() { continue; }
                let last_line = is_last_para_line && lt.is_empty() && si + 1 == total_slots;
                let sc = kept.first().map(|t| t.cs).unwrap_or(0);
                let ec = kept.last().map(|t| t.cs + t.text.chars().count()).unwrap_or(0);
                let has_brk = pbs.iter().any(|&(bi, ci)| bi == idx && ci > sc && ci <= ec);
                let sp_cnt = kept.iter().filter(|t| t.is_space).count();
                let can_justify = !last_line || acc_w > avail * 0.52;
                let sp_bonus = if p.align == TextAlign::Justify && can_justify && !has_brk && sp_cnt > 0 && avail > acc_w {
                    (avail - acc_w) / sp_cnt as f32
                } else { 0.0 };
                let mut cx = match p.align {
                    TextAlign::Center => slx + (avail - acc_w).max(0.0) * 0.5,
                    TextAlign::Right => slx + (avail - acc_w).max(0.0),
                    _ => slx,
                };
                let mut merged: Vec<Tok> = Vec::new();
                for t in kept {
                    let w_out = t.w + if t.is_space { sp_bonus } else { 0.0 };
                    if let Some(prev) = merged.last_mut() {
                        if prev.bold == t.bold && prev.italic == t.italic && (prev.pt - t.pt).abs() < 0.05 && prev.fname == t.fname && prev.color == t.color && prev.hidden_layer == t.hidden_layer {
                            prev.text.push_str(&t.text);
                            prev.w += w_out;
                            prev.h = prev.h.max(t.h);
                            continue;
                        }
                    }
                    let mut nt = t;
                    nt.w = w_out;
                    merged.push(nt);
                }
                for t in merged {
                    let top_y = baseline_y - t.pt * 0.352778 * 0.82;
                    if let Some(sh) = sheets.get_mut(*pg) {
                        sh.boxes.push(MtkBox {
                            x_mm: cx, y_mm: top_y, w_mm: t.w, h_mm: t.h,
                            content: BoxContent::Text {
                                block_idx: idx, char_start: t.cs, text: t.text,
                                bold: t.bold, italic: t.italic, font_pt: t.pt, font_name: t.fname, color: t.color, hidden_layer: t.hidden_layer,
                            },
                        });
                    }
                    cx += t.w;
                }
            }
            *first_ln = false;
            *y += line_h;
            let has_brk = pbs.iter().any(|&(bi, _)| bi == idx) && lt.is_empty();
            if has_brk { *pg += 1; *y = base_g.for_page(*pg, lp).margin_top_mm; }
        }
    };
    let mut ti = 0usize;
    while ti < tokens.len() {
        if tokens.get(ti).is_some_and(|t| t.is_newline) {
            flush(&mut line, pg, y, sheets, &mut is_first, true);
            ti += 1;
            continue;
        }
        let mut grp_end = ti + 1;
        let wid = tokens.get(ti).map(|t| t.word_id).unwrap_or(0);
        if wid > 0 {
            while grp_end < tokens.len() && tokens.get(grp_end).map(|t| t.word_id) == Some(wid) { grp_end += 1; }
        }
        let grp = &tokens[ti..grp_end];
        let grp_w: f32 = grp.iter().map(|t| t.w).sum();
        let grp_h: f32 = grp.iter().map(|t| t.h).fold(def_lh, f32::max);
        let is_sp = grp.first().map(|t| t.is_space).unwrap_or(false);
        let g = base_g.for_page(*pg, lp);
        let indent = if is_first && line.is_empty() { p.first_line_mm } else { 0.0 };
        let lx = g.margin_left_mm + p.left_indent_mm + indent;
        let rx = g.width_mm - g.margin_right_mm;
        let slots = free_slots(*pg, *y, *y + grp_h, lx, rx, obs);
        let cap: f32 = slots.iter().map(|(a, b)| b - a).sum();
        let line_w: f32 = line.iter().map(|t| t.w).sum();
        if line_w + grp_w > cap && !line.is_empty() {
            if is_sp {
                for tok in grp { line.push(tok.clone()); }
                flush(&mut line, pg, y, sheets, &mut is_first, false);
                ti = grp_end;
                continue;
            }
            flush(&mut line, pg, y, sheets, &mut is_first, false);
        }
        for tok in grp { line.push(tok.clone()); }
        ti = grp_end;
    }
    flush(&mut line, pg, y, sheets, &mut is_first, true);
}
