use crate::i18n::Lang;
use crate::io_guard::decode_text_smart;
use crate::model::{
    next_image_id, BlockRole, DocBlock, DocumentState, ImageBlock, ImageLayer, PageGeometry,
    Paragraph, TableBlock, TextAlign, TextRun,
};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

pub fn save_mtk(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let g = &doc.geom;
    let lp = doc.landscape_pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
    let pb = doc.page_breaks.iter().map(|(b, c)| format!("{b}:{c}")).collect::<Vec<_>>().join(",");
    let mut lines = vec![format!(
        "MTK1|{}|{}|{}|{}|{}|{}|{}|{}",
        g.width_mm, g.height_mm, g.margin_top_mm, g.margin_bottom_mm,
        g.margin_left_mm, g.margin_right_mm, lp, pb
    )];
    for b in &doc.blocks {
        match b {
            DocBlock::Para(p) => {
                let al = match p.align {
                    TextAlign::Left => "L",
                    TextAlign::Center => "C",
                    TextAlign::Right => "R",
                    TextAlign::Justify => "J",
                };
                let rl = if p.role == BlockRole::Heading { "H" } else { "B" };
                let segs: Vec<String> = p.runs.iter().map(|r| {
                    let col_s = r.color.map(|[cr, cg, cb]| format!("{cr:02X}{cg:02X}{cb:02X}")).unwrap_or_default();
                    let ofn = r.orig_font_name.as_deref().unwrap_or("");
                    format!(
                        "{};{};{};{};{};{};{}",
                        if r.bold { 1 } else { 0 },
                        if r.italic { 1 } else { 0 },
                        r.font_size_pt,
                        esc(&r.font_name),
                        esc(&r.text),
                        col_s,
                        esc(ofn)
                    )
                }).collect();
                let ps = p.pos_mm.map(|(x, y)| format!("{:.2},{:.2}", x, y)).unwrap_or_default(); lines.push(format!("P4|{}|{}|{:.2}|{}|{}|{}", al, rl, p.first_line_mm, p.page, ps, segs.join("\t")));
            }
            DocBlock::Table(tb) => {
                let ws = tb.col_widths_mm.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(",");
                let rs = tb.rows.iter().map(|r| r.iter().map(|c| esc(c)).collect::<Vec<_>>().join(";")).collect::<Vec<_>>().join("\t");
                lines.push(format!("T|{}|{}|{}", if tb.borders { 1 } else { 0 }, ws, rs));
            }
            DocBlock::Img(im) => {
                let png = encode_png(&im.rgba, im.width_px, im.height_px)?;
                let lcode = match im.layer {
                    ImageLayer::Underlay => 0,
                    ImageLayer::InlineFlow => 1,
                    ImageLayer::OverlayStamp => 2,
                };
                lines.push(format!(
                    "I|{}|{}|{}|{}|{}|{}|{}|{}|{:.2}|{:.2}|{:.2}|{}",
                    im.page, im.x_mm, im.y_mm, im.w_mm, im.h_mm, im.width_px, b64_enc(&png),
                    lcode, im.brightness, im.contrast, im.opacity, if im.tint_blue { 1 } else { 0 }
                ));
            }
        }
    }
    for &(pg, rx, ry, rw, rh) in &doc.redactions {
        lines.push(format!("R|{pg}|{rx:.2}|{ry:.2}|{rw:.2}|{rh:.2}"));
    }
    std::fs::write(path, lines.join("\n")).map_err(|e| e.to_string())
}

pub fn open_mtk_bytes(bytes: &[u8], lang: Lang) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut it = raw.lines();
    let hdr = it.next().ok_or_else(|| lang.pick("Empty file", "Пустой файл").to_string())?;
    let hp: Vec<&str> = hdr.split('|').collect();
    if hp.len() < 7 || hp.first() != Some(&"MTK1") {
        return Err(lang.pick("Corrupted MTK file header", "Повреждённый заголовок MTK").into());
    }
    let gf = |i: usize, d: f32| hp.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "MTK".into();
    doc.geom = PageGeometry {
        width_mm: gf(1, 210.0),
        height_mm: gf(2, 297.0),
        margin_top_mm: gf(3, 20.0),
        margin_bottom_mm: gf(4, 20.0),
        margin_left_mm: gf(5, 25.0),
        margin_right_mm: gf(6, 15.0),
    };
    if let Some(lp_s) = hp.get(7) {
        doc.landscape_pages = lp_s.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    }
    if let Some(pb_s) = hp.get(8) {
        doc.page_breaks = pb_s.split(',').filter_map(|s| {
            let (a, b) = s.split_once(':')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        }).collect();
    }
    doc.blocks.clear();
    for line in it {
        if line.starts_with("P4|") { let p: Vec<&str> = line.splitn(7, '|').collect(); if p.len() == 7 { let align = match p[1] { "C" => TextAlign::Center, "R" => TextAlign::Right, "J" => TextAlign::Justify, _ => TextAlign::Left }; let role = if p[2] == "H" { BlockRole::Heading } else { BlockRole::Body }; let first_line_mm = p[3].parse::<f32>().unwrap_or(0.0).clamp(0.0, 50.0); let page = p[4].parse::<usize>().unwrap_or(0); let pos_mm = p[5].split_once(',').and_then(|(xs, ys)| Some((xs.parse().ok()?, ys.parse().ok()?))); doc.blocks.push(DocBlock::Para(Paragraph { runs: parse_runs_str(p[6]), align, role, first_line_mm, left_indent_mm: 0.0, pos_mm, page })); } continue; } if line.starts_with("P3|") || line.starts_with("P2|") {
            let p: Vec<&str> = line.splitn(5, '|').collect();
            if p.len() == 5 {
                let align = match p.get(1).copied() {
                    Some("C") => TextAlign::Center,
                    Some("R") => TextAlign::Right,
                    Some("J") => TextAlign::Justify,
                    _ => TextAlign::Left,
                };
                let role = if p.get(2) == Some(&"H") { BlockRole::Heading } else { BlockRole::Body };
                let first_line_mm = p.get(3).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0).clamp(0.0, 50.0);
                let runs = parse_runs_str(p.get(4).unwrap_or(&""));
                doc.blocks.push(DocBlock::Para(Paragraph {
                    runs, align, role, first_line_mm, left_indent_mm: 0.0, pos_mm: None, page: 0,
                }));
            }
            continue;
        }
        let p: Vec<&str> = line.splitn(4, '|').collect();
        if p.len() < 4 { continue; }
        if p.first() == Some(&"P") {
            let align = match p.get(1).copied() {
                Some("C") => TextAlign::Center,
                Some("R") => TextAlign::Right,
                Some("J") => TextAlign::Justify,
                _ => TextAlign::Left,
            };
            let role = if p.get(2) == Some(&"H") { BlockRole::Heading } else { BlockRole::Body };
            let runs = parse_runs_str(p.get(3).unwrap_or(&""));
            doc.blocks.push(DocBlock::Para(Paragraph {
                runs, align, role, first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None, page: 0,
            }));
        } else if p.first() == Some(&"T") {
            let borders = p.get(1) == Some(&"1");
            let col_widths_mm = p.get(2).unwrap_or(&"").split(',').filter_map(|s| s.parse().ok()).collect();
            let rows = p.get(3).unwrap_or(&"").split('\t').map(|r| r.split(';').map(unesc).collect()).collect();
            doc.blocks.push(DocBlock::Table(TableBlock { rows, col_widths_mm, borders }));
        }
        else if p.first() == Some(&"R") {
            let rp: Vec<&str> = line.splitn(6, '|').collect();
            if rp.len() == 6 {
                let rv = |i: usize, d: f32| rp.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
                let pg = rp.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
                doc.redactions.push((pg, rv(2, 0.0), rv(3, 0.0), rv(4, 10.0), rv(5, 10.0)));
            }
        } else if p.first() == Some(&"I") {
            let ip: Vec<&str> = line.splitn(13, '|').collect();
            if ip.len() >= 8 {
                let iv = |i: usize, d: f32| ip.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
                if let Ok(bytes) = b64_dec(ip.get(7).unwrap_or(&"")) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let layer = match ip.get(8).copied() {
                            Some("0") => ImageLayer::Underlay,
                            Some("2") => ImageLayer::OverlayStamp,
                            _ => ImageLayer::InlineFlow,
                        };
                        doc.blocks.push(DocBlock::Img(ImageBlock {
                            id: next_image_id(),
                            page: ip.get(1).and_then(|s| s.parse().ok()).unwrap_or(0),
                            x_mm: iv(2, 40.0), y_mm: iv(3, 40.0),
                            w_mm: iv(4, 60.0), h_mm: iv(5, 40.0),
                            width_px: rgba.width() as usize, height_px: rgba.height() as usize,
                            rgba: Arc::new(rgba.clone().into_raw()), orig_rgba: Arc::new(rgba.into_raw()),
                            layer, brightness: iv(9, 0.0),
                            contrast: iv(10, 1.0), opacity: iv(11, 1.0), tint_blue: ip.get(12) == Some(&"1"),
                        }));
                    }
                }
            }
        }
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
fn parse_runs_str(raw: &str) -> Vec<TextRun> {
    let mut runs = Vec::new();
    for seg in raw.split('\t') {
        let sp: Vec<&str> = seg.splitn(7, ';').collect();
        if sp.len() >= 5 {
            let color = sp.get(5).and_then(|h| {
                if h.len() == 6 {
                    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
                    Some([r, g, b])
                } else {
                    None
                }
            });
            let orig_font_name = sp.get(6).and_then(|s| {
                let u = unesc(s);
                if u.is_empty() { None } else { Some(u) }
            });
            runs.push(TextRun {
                bold: sp.first() == Some(&"1"),
                italic: sp.get(1) == Some(&"1"),
                font_size_pt: sp.get(2).and_then(|s| s.parse().ok()).unwrap_or(14.0),
                font_name: unesc(sp.get(3).unwrap_or(&"")),
                text: unesc(sp.get(4).unwrap_or(&"")),
                orig_font_name,
                color,
                hidden_layer: false,
            });
        }
    }
    if runs.is_empty() {
        runs.push(TextRun::default_plain(String::new()));
    }
    runs
}

pub fn decode_zip_image(bytes: &[u8], x_mm: f32, y_mm: f32, max_w: f32) -> Option<DocBlock> {
    let mut img = image::load_from_memory(bytes).ok()?;
    if img.width() > 1500 || img.height() > 1500 {
        img = img.resize(1500, 1500, image::imageops::FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let w_mm = (w as f32 * 0.264).clamp(15.0, max_w);
    let h_mm = w_mm * (h as f32 / w.max(1) as f32);
    Some(DocBlock::Img(ImageBlock {
        id: next_image_id(), page: 0, x_mm, y_mm, w_mm, h_mm, width_px: w, height_px: h,
        rgba: Arc::new(rgba.clone().into_raw()), orig_rgba: Arc::new(rgba.into_raw()),
        layer: ImageLayer::InlineFlow, brightness: 0.0, contrast: 1.0, opacity: 1.0, tint_blue: false,
    }))
}
pub fn encode_png(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    let mut cur = Cursor::new(Vec::new());
    image::write_buffer_with_format(&mut cur, rgba, w as u32, h as u32, image::ColorType::Rgba8, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(cur.into_inner())
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            ';' => out.push_str("\\s"),
            '|' => out.push_str("\\p"),
            _ => out.push(ch),
        }
    }
    out
}

fn unesc(s: &str) -> String {
    let mut o = String::with_capacity(s.len()); let mut it = s.chars(); while let Some(ch) = it.next() { if ch == '\\' { match it.next() { Some('p') => o.push('|'), Some('s') => o.push(';'), Some('t') => o.push('\t'), Some('n') => o.push('\n'), Some('\\') => o.push('\\'), Some(x) => { o.push('\\'); o.push(x); }, None => o.push('\\') } } else { o.push(ch); } } o
}

fn b64_enc(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in d.chunks(3) {
        let b0 = c.first().copied().unwrap_or(0) as u32;
        let b1 = c.get(1).copied().unwrap_or(0) as u32;
        let b2 = c.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        o.push(T[((n >> 18) & 63) as usize] as char);
        o.push(T[((n >> 12) & 63) as usize] as char);
        o.push(if c.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        o.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    o
}

fn b64_dec(s: &str) -> Result<Vec<u8>, String> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let (mut o, b): (Vec<u8>, Vec<u8>) = (Vec::new(), s.bytes().filter(|&c| c != b'=').collect());
    for c in b.chunks(4) {
        if c.len() < 2 { break; }
        let v0 = val(c.first().copied().unwrap_or(0)).ok_or("b64")?;
        let v1 = val(c.get(1).copied().unwrap_or(0)).ok_or("b64")?;
        o.push(((v0 << 2) | (v1 >> 4)) as u8);
        if c.len() > 2 {
            let v2 = val(c.get(2).copied().unwrap_or(0)).ok_or("b64")?;
            o.push((((v1 & 15) << 4) | (v2 >> 2)) as u8);
            if c.len() > 3 {
                let v3 = val(c.get(3).copied().unwrap_or(0)).ok_or("b64")?;
                o.push((((v2 & 3) << 6) | v3) as u8);
            }
        }
    }
    Ok(o)
}
