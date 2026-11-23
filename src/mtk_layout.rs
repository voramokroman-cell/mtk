use crate::model::{DocBlock, DocumentState, ImageBlock, PageGeometry, Paragraph, TextAlign};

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
    },
    Img {
        block_idx: usize,
        im: ImageBlock,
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
pub struct MtkSheet {
    pub geom: PageGeometry,
    pub boxes: Vec<MtkBox>,
}

pub fn build_mtk_sheets(
    doc: &DocumentState,
    m_fn: &dyn Fn(char, f32, bool, bool, &str) -> f32,
) -> Vec<MtkSheet> {
    let (base_g, lp, pbs) = (&doc.geom, &doc.landscape_pages, &doc.page_breaks);
    let mut sheets = vec![MtkSheet {
        geom: base_g.for_page(0, lp),
        boxes: Vec::new(),
    }];
    let mut obs = Vec::new();
    for (idx, blk) in doc.blocks.iter().enumerate() {
        if let DocBlock::Img(im) = blk {
            while sheets.len() <= im.page {
                let n = sheets.len();
                sheets.push(MtkSheet {
                    geom: base_g.for_page(n, lp),
                    boxes: Vec::new(),
                });
            }
            sheets[im.page].boxes.push(MtkBox {
                x_mm: im.x_mm,
                y_mm: im.y_mm,
                w_mm: im.w_mm,
                h_mm: im.h_mm,
                content: BoxContent::Img {
                    block_idx: idx,
                    im: im.clone(),
                },
            });
            obs.push((
                im.page,
                im.x_mm - 2.0,
                im.y_mm - 1.5,
                im.x_mm + im.w_mm + 2.0,
                im.y_mm + im.h_mm + 1.5,
            ));
        }
    }
    let (mut pg, mut y) = (0usize, base_g.margin_top_mm);
    for (idx, blk) in doc.blocks.iter().enumerate() {
        if let DocBlock::Para(p) = blk {
            layout_para(
                idx,
                p,
                base_g,
                lp,
                pbs,
                &obs,
                &mut sheets,
                &mut pg,
                &mut y,
                m_fn,
            );
        }
    }
    sheets
}
struct Tok {
    cs: usize,
    text: String,
    bold: bool,
    italic: bool,
    pt: f32,
    fname: String,
    w: f32,
    h: f32,
    is_space: bool,
}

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
    let cur_g = base_g.for_page(*pg, lp);
    let def_pt = p.runs.first().map(|r| r.font_size_pt).unwrap_or(14.0);
    let def_fname = p
        .runs
        .first()
        .map(|r| r.font_name.clone())
        .unwrap_or_else(|| "PT Astra Serif".into());
    let def_lh = (def_pt * 0.352778 * 1.32).max(4.5);
    if p.runs.iter().map(|r| r.text.chars().count()).sum::<usize>() == 0 {
        if *y + def_lh > cur_g.height_mm - cur_g.margin_bottom_mm && *y > cur_g.margin_top_mm + 1.0
        {
            *pg += 1;
            *y = base_g.for_page(*pg, lp).margin_top_mm;
        }
        while sheets.len() <= *pg {
            let n = sheets.len();
            sheets.push(MtkSheet {
                geom: base_g.for_page(n, lp),
                boxes: Vec::new(),
            });
        }
        sheets[*pg].boxes.push(MtkBox {
            x_mm: cur_g.margin_left_mm,
            y_mm: *y,
            w_mm: 2.0,
            h_mm: def_lh,
            content: BoxContent::Text {
                block_idx: idx,
                char_start: 0,
                text: String::new(),
                bold: false,
                italic: false,
                font_pt: def_pt,
                font_name: def_fname,
            },
        });
        *y += def_lh;
        if pbs.iter().any(|&(bi, ci)| bi == idx && ci == 0) {
            *pg += 1;
            *y = base_g.for_page(*pg, lp).margin_top_mm;
        }
        return;
    }
    let max_w = (cur_g.width_mm - cur_g.margin_left_mm - cur_g.margin_right_mm)
        .min(165.0)
        .max(20.0);
    let (mut tokens, mut c_idx) = (Vec::new(), 0usize);
    for r in &p.runs {
        let lh = (r.font_size_pt * 0.352778 * 1.32).max(4.5);
        let (mut cur, mut cur_w, mut start) = (String::new(), 0.0_f32, c_idx);
        for ch in r.text.chars() {
            let cw = m_fn(ch, r.font_size_pt, r.bold, r.italic, &r.font_name);
            if ch == ' ' {
                if !cur.is_empty() {
                    tokens.push(Tok {
                        cs: start,
                        text: std::mem::take(&mut cur),
                        bold: r.bold,
                        italic: r.italic,
                        pt: r.font_size_pt,
                        fname: r.font_name.clone(),
                        w: cur_w,
                        h: lh,
                        is_space: false,
                    });
                    cur_w = 0.0;
                }
                tokens.push(Tok {
                    cs: c_idx,
                    text: " ".into(),
                    bold: r.bold,
                    italic: r.italic,
                    pt: r.font_size_pt,
                    fname: r.font_name.clone(),
                    w: cw,
                    h: lh,
                    is_space: true,
                });
                c_idx += 1;
                start = c_idx;
                continue;
            }
            if cur_w + cw > max_w && !cur.is_empty() {
                tokens.push(Tok {
                    cs: start,
                    text: std::mem::take(&mut cur),
                    bold: r.bold,
                    italic: r.italic,
                    pt: r.font_size_pt,
                    fname: r.font_name.clone(),
                    w: cur_w,
                    h: lh,
                    is_space: false,
                });
                start = c_idx;
                cur_w = 0.0;
            }
            cur.push(ch);
            cur_w += cw;
            c_idx += 1;
        }
        if !cur.is_empty() {
            tokens.push(Tok {
                cs: start,
                text: cur,
                bold: r.bold,
                italic: r.italic,
                pt: r.font_size_pt,
                fname: r.font_name.clone(),
                w: cur_w,
                h: lh,
                is_space: false,
            });
        }
    }
    let (mut line, mut line_w) = (Vec::<Tok>::new(), 0.0_f32);
    let flush = |lt: &mut Vec<Tok>, pg: &mut usize, y: &mut f32, sheets: &mut Vec<MtkSheet>| {
        while !lt.is_empty() {
            let line_h = lt.iter().map(|t| t.h).fold(def_lh, f32::max);
            let max_pt = lt.iter().map(|t| t.pt).fold(def_pt, f32::max);
            let g0 = base_g.for_page(*pg, lp);
            if *y + line_h > g0.height_mm - g0.margin_bottom_mm && *y > g0.margin_top_mm + 1.0 {
                *pg += 1;
                *y = base_g.for_page(*pg, lp).margin_top_mm;
            }
            let g = base_g.for_page(*pg, lp);
            let baseline_y = *y + (line_h - max_pt * 0.352778) * 0.5 + max_pt * 0.352778 * 0.82;
            while sheets.len() <= *pg {
                let n = sheets.len();
                sheets.push(MtkSheet {
                    geom: base_g.for_page(n, lp),
                    boxes: Vec::new(),
                });
            }
            let (mut lx, mut rx) = (g.margin_left_mm, g.width_mm - g.margin_right_mm);
            for &(opg, ox0, oy0, ox1, oy1) in obs {
                if opg == *pg && *y + line_h > oy0 && *y < oy1 {
                    if ox0 - lx >= rx - ox1 {
                        rx = rx.min(ox0);
                    } else {
                        lx = lx.max(ox1);
                    }
                }
            }
            rx = rx.min(g.width_mm - g.margin_right_mm);
            let avail = (rx - lx).max(1.0);
            let (mut kept, mut rest, mut acc_w) = (Vec::new(), Vec::new(), 0.0_f32);
            for t in lt.drain(..) {
                if acc_w + t.w <= avail || kept.is_empty() {
                    acc_w += t.w;
                    kept.push(t);
                } else {
                    rest.push(t);
                }
            }
            *lt = rest;
            let sc = kept.first().map(|t| t.cs).unwrap_or(0);
            let ec = kept
                .last()
                .map(|t| t.cs + t.text.chars().count())
                .unwrap_or(0);
            let has_brk = pbs.iter().any(|&(bi, ci)| bi == idx && ci > sc && ci <= ec);
            let mut cx = match p.align {
                TextAlign::Center => lx + (avail - acc_w).max(0.0) * 0.5,
                TextAlign::Right => lx + (avail - acc_w).max(0.0),
                TextAlign::Left => lx,
            };
            for t in kept {
                let top_y = baseline_y - t.pt * 0.352778 * 0.82;
                sheets[*pg].boxes.push(MtkBox {
                    x_mm: cx,
                    y_mm: top_y,
                    w_mm: t.w,
                    h_mm: t.h,
                    content: BoxContent::Text {
                        block_idx: idx,
                        char_start: t.cs,
                        text: t.text,
                        bold: t.bold,
                        italic: t.italic,
                        font_pt: t.pt,
                        font_name: t.fname,
                    },
                });
                cx += t.w;
            }
            *y += line_h;
            if has_brk {
                *pg += 1;
                *y = base_g.for_page(*pg, lp).margin_top_mm;
            }
        }
    };
    for tok in tokens {
        let g = base_g.for_page(*pg, lp);
        let mw = (g.width_mm - g.margin_left_mm - g.margin_right_mm).max(20.0);
        let (mut lx, mut rx) = (g.margin_left_mm, g.width_mm - g.margin_right_mm);
        for &(opg, ox0, oy0, ox1, oy1) in obs {
            if opg == *pg && *y + tok.h > oy0 && *y < oy1 {
                if ox0 - lx >= rx - ox1 {
                    rx = rx.min(ox0);
                } else {
                    lx = lx.max(ox1);
                }
            }
        }
        rx = rx.min(g.width_mm - g.margin_right_mm);
        let avail = (rx - lx).max(1.0);
        if tok.w > avail && !tok.is_space && avail < mw * 0.85 {
            if !line.is_empty() {
                flush(&mut line, pg, y, sheets);
                line_w = 0.0;
            }
            for &(opg, _, oy0, _, oy1) in obs {
                if opg == *pg && *y + tok.h > oy0 && *y < oy1 {
                    *y = oy1 + 0.5;
                }
            }
        }
        if line_w + tok.w > avail && !line.is_empty() {
            if tok.is_space {
                line_w += tok.w;
                line.push(tok);
                flush(&mut line, pg, y, sheets);
                line_w = 0.0;
                continue;
            }
            flush(&mut line, pg, y, sheets);
            line_w = 0.0;
        }
        line_w += tok.w;
        line.push(tok);
    }
    flush(&mut line, pg, y, sheets);
}
