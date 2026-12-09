use crate::model::{
    BlockRole, DocBlock, DocumentState, ImageBlock, ImageLayer, PageGeometry, Paragraph, TextAlign,
    TextRun, XrayReport,
};
use lopdf::{Document, Object, ObjectId};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

#[inline]
pub fn snap_025(v_mm: f32) -> f32 {
    (v_mm * 4.0).round() * 0.25
}

#[derive(Clone, Debug)]
struct RawSpan {
    op_seq: usize,
    x_pt: f32,
    y_pt: f32,
    w_pt: f32,
    pt: f32,
    bold: bool,
    italic: bool,
    color: Option<[u8; 3]>,
    hidden: bool,
    text: String,
}

#[derive(Clone, Debug)]
struct RawRect {
    op_seq: usize,
    x0_pt: f32,
    y0_pt: f32,
    x1_pt: f32,
    y1_pt: f32,
    filled: bool,
    is_white: bool,
    color: [u8; 3],
}
#[derive(Clone, Debug)]
struct RawLine {
    x0_pt: f32,
    y0_pt: f32,
    x1_pt: f32,
    y1_pt: f32,
    color: [u8; 3],
}

#[derive(Clone, Debug)]
struct RawImage {
    op_seq: usize,
    x_pt: f32,
    y_pt: f32,
    w_pt: f32,
    h_pt: f32,
    w_px: usize,
    h_px: usize,
    rgba: Vec<u8>,
}

fn mat_mul(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn mat_pt(m: [f32; 6], x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn obj_f32(o: &Object) -> Option<f32> {
    match o {
        Object::Real(v) => Some(*v),
        Object::Integer(v) => Some(*v as f32),
        _ => None,
    }
}
#[derive(Clone, Default)]
struct FontMap {
    cmap: HashMap<u32, String>,
    diffs: HashMap<u8, String>,
    is_two_byte: bool,
    bold: bool,
    italic: bool,
}

fn glyph_name_to_str(name: &str) -> Option<&'static str> {
    let clean = name.split('.').next().unwrap_or(name);
    match clean {
        "space" => Some(" "), "period" => Some("."), "comma" => Some(","),
        "colon" => Some(":"), "semicolon" => Some(";"), "hyphen" | "minus" => Some("-"),
        "endash" => Some("\u{2013}"), "emdash" => Some("\u{2014}"), "slash" => Some("/"),
        "parenleft" => Some("("), "parenright" => Some(")"),
        "guillemotleft" => Some("\u{00AB}"), "guillemotright" => Some("\u{00BB}"),
        "afii61352" | "numero" => Some("\u{2116}"), "percent" => Some("%"),
        "plus" => Some("+"), "equal" => Some("="), "underscore" => Some("_"),
        _ => None,
    }
}

fn hex_to_utf16_string(h: &str) -> String {
    let mut u16s = Vec::new();
    let mut i = 0;
    while i + 3 < h.len() {
        if let Ok(v) = u16::from_str_radix(&h[i..i + 4], 16) {
            u16s.push(v);
        }
        i += 4;
    }
    if u16s.is_empty() && h.len() == 2 {
        if let Ok(v) = u8::from_str_radix(h, 16) {
            return (v as char).to_string();
        }
    }
    String::from_utf16_lossy(&u16s)
}
fn parse_cmap(raw: &[u8]) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let txt = String::from_utf8_lossy(raw);
    let mut rest = txt.as_ref();
    while let Some(p0) = rest.find("beginbfchar") {
        let after = &rest[p0 + 11..];
        let end = after.find("endbfchar").unwrap_or(after.len());
        let hexes: Vec<&str> = after[..end].split('<').skip(1).filter_map(|s| s.split('>').next()).collect();
        for pair in hexes.chunks_exact(2) {
            if let Ok(src) = u32::from_str_radix(pair[0].trim(), 16) {
                map.insert(src, hex_to_utf16_string(pair[1].trim()));
            }
        }
        rest = &after[end..];
    }
    let mut rest = txt.as_ref();
    while let Some(p0) = rest.find("beginbfrange") {
        let after = &rest[p0 + 12..];
        let end = after.find("endbfrange").unwrap_or(after.len());
        let hexes: Vec<&str> = after[..end].split('<').skip(1).filter_map(|s| s.split('>').next()).collect();
        for tri in hexes.chunks_exact(3) {
            if let (Ok(s0), Ok(s1)) = (u32::from_str_radix(tri[0].trim(), 16), u32::from_str_radix(tri[1].trim(), 16)) {
                let mut dst = u32::from_str_radix(tri[2].trim(), 16).unwrap_or(0);
                for code in s0..=s1 {
                    if let Some(ch) = char::from_u32(dst) { map.insert(code, ch.to_string()); }
                    dst += 1;
                }
            }
        }
        rest = &after[end..];
    }
    map
}
fn build_fonts(doc: &Document, res: &lopdf::Dictionary) -> HashMap<Vec<u8>, FontMap> {
    let mut out = HashMap::new();
    let Ok(fobj) = res.get(b"Font").and_then(|o| doc.dereference(o)).map(|(_, o)| o) else {
        return out;
    };
    let Ok(fdict) = fobj.as_dict() else { return out };
    for (name, val) in fdict.iter() {
        let Ok((_, fo)) = doc.dereference(val) else { continue };
        let Ok(fd) = fo.as_dict() else { continue };
        let mut fm = FontMap::default();
        if let Ok(bf) = fd.get(b"BaseFont").and_then(|o| o.as_name_str()) {
            let low = bf.to_lowercase();
            fm.bold = low.contains("bold") || low.contains("bd") || low.contains("black");
            fm.italic = low.contains("italic") || low.contains("oblique");
        }
        if let Ok(enc) = fd.get(b"Encoding").and_then(|o| doc.dereference(o)).map(|(_, o)| o) {
            if let Ok(n) = enc.as_name_str() {
                if n.contains("Identity") || n.contains("UTF16") { fm.is_two_byte = true; }
            }
            if let Ok(ed) = enc.as_dict() {
                if let Ok(arr) = ed.get(b"Differences").and_then(|o| o.as_array()) {
                    let mut code = 0u8;
                    for item in arr {
                        if let Ok(v) = item.as_i64() { code = v as u8; }
                        else if let Ok(gn) = item.as_name_str() {
                            if let Some(s) = glyph_name_to_str(gn) { fm.diffs.insert(code, s.into()); }
                            code = code.wrapping_add(1);
                        }
                    }
                }
            }
        }
        if let Ok(tu) = fd.get(b"ToUnicode").and_then(|o| doc.dereference(o)).map(|(_, o)| o) {
            if let Ok(st) = tu.as_stream() {
                let raw = st.decompressed_content().unwrap_or_else(|_| st.content.clone()); fm.cmap = parse_cmap(&raw);
            }
        }
        if fm.cmap.keys().any(|&k| k > 255) { fm.is_two_byte = true; }
        out.insert(name.clone(), fm);
    }
    out
}
fn decode_text(bytes: &[u8], fm: &FontMap) -> String {
    let mut out = String::new();
    if fm.is_two_byte || (bytes.len() >= 2 && bytes.len() % 2 == 0 && bytes[0] == 0) {
        let mut i = 0;
        while i + 1 < bytes.len() {
            let code = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as u32;
            if let Some(s) = fm.cmap.get(&code) { out.push_str(s); }
            else if let Some(ch) = char::from_u32(code) { out.push(ch); }
            i += 2;
        }
    } else {
        for &b in bytes {
            if let Some(s) = fm.cmap.get(&(b as u32)) { out.push_str(s); }
            else if let Some(s) = fm.diffs.get(&b) { out.push_str(s); }
            else if (0x20..=0x7E).contains(&b) { out.push(b as char); }
            else if b >= 0xC0 {
                let cp = 0x0410 + (b as u32 - 0xC0);
                if let Some(ch) = char::from_u32(cp) { out.push(ch); }
            } else if b == 0xA8 { out.push('\u{0401}'); }
            else if b == 0xB8 { out.push('\u{0451}'); }
        }
    }
    out
}
fn decode_xobject_image(doc: &Document, st: &lopdf::Stream, fill_rgb: [u8; 3]) -> Option<(usize, usize, Vec<u8>)> { let d = &st.dict; let w = d.get(b"Width").and_then(|o| o.as_i64()).unwrap_or(0) as usize; let h = d.get(b"Height").and_then(|o| o.as_i64()).unwrap_or(0) as usize; if w == 0 || h == 0 || w > 8000 || h > 8000 { return None; } let bpc = d.get(b"BitsPerComponent").and_then(|o| o.as_i64()).unwrap_or(8) as usize; let is_mask = d.get(b"ImageMask").and_then(|o| o.as_bool()).unwrap_or(false); let mut inv_mask = false; if let Ok(arr) = d.get(b"Decode").and_then(|o| o.as_array()) { if arr.len() >= 2 && obj_f32(&arr[0]).unwrap_or(0.0) > obj_f32(&arr[1]).unwrap_or(1.0) { inv_mask = true; } } let is_dct = match d.get(b"Filter").ok() { Some(Object::Name(n)) => n == b"DCTDecode", Some(Object::Array(a)) => a.iter().any(|x| x.as_name_str().unwrap_or("") == "DCTDecode"), _ => false }; if is_dct { if let Ok(img) = image::load_from_memory(&st.content) { let im = img.to_rgba8(); return Some((im.width() as usize, im.height() as usize, im.into_raw())); } } let raw_vec = st.decompressed_content().unwrap_or_else(|_| st.content.clone()); let mut rgba = vec![0u8; w * h * 4]; if is_mask || bpc == 1 { let rb = (w + 7) / 8; let raw = if raw_vec.len() > rb * h && raw_vec.len() <= rb * h + 4 { &raw_vec[raw_vec.len() - rb * h..] } else { &raw_vec[..] }; for y in 0..h { for x in 0..w { let bit = (raw.get(y * rb + x / 8).copied().unwrap_or(0) >> (7 - (x % 8))) & 1; let paint = if inv_mask { bit == 1 } else { bit == 0 }; if paint { let p = (y * w + x) * 4; rgba[p] = fill_rgb[0]; rgba[p + 1] = fill_rgb[1]; rgba[p + 2] = fill_rgb[2]; rgba[p + 3] = 255; } } } return Some((w, h, rgba)); } let ch = match d.get(b"ColorSpace").ok().and_then(|o| doc.dereference(o).ok()).map(|(_, o)| o) { Some(Object::Name(n)) if n == b"DeviceGray" => 1, Some(Object::Name(n)) if n == b"DeviceCMYK" => 4, Some(Object::Array(a)) => { match a.first().and_then(|x| x.as_name_str().ok()).unwrap_or("") { "DeviceGray" | "CalGray" => 1, "DeviceCMYK" => 4, "ICCBased" => a.get(1).and_then(|o| doc.dereference(o).ok()).and_then(|(_, o)| o.as_stream().ok()).and_then(|s| s.dict.get(b"N").and_then(|n| n.as_i64()).ok()).unwrap_or(3) as usize, _ => 3 } } _ => 3 }; let step = if bpc == 16 { 2 } else { 1 }; let need = w * h * ch * step; let mut raw = if raw_vec.len() > need && raw_vec.len() <= need + 4 { raw_vec[raw_vec.len() - need..].to_vec() } else { raw_vec }; let rb = w * ch * step; if raw.len() == (rb + 1) * h { let (mut unf, mut prev) = (Vec::with_capacity(rb * h), vec![0u8; rb]); for r in 0..h { let ft = raw[r * (rb + 1)]; let mut cur = raw[r * (rb + 1) + 1..(r + 1) * (rb + 1)].to_vec(); match ft { 1 => { for i in (ch * step)..rb { cur[i] = cur[i].wrapping_add(cur[i - ch * step]); } } 2 => { for i in 0..rb { cur[i] = cur[i].wrapping_add(prev[i]); } } 3 => { for i in 0..rb { let a = if i >= ch * step { cur[i - ch * step] as u16 } else { 0 }; cur[i] = cur[i].wrapping_add(((a + prev[i] as u16) / 2) as u8); } } 4 => { for i in 0..rb { let (a, b, c) = (if i >= ch * step { cur[i - ch * step] as i32 } else { 0 }, prev[i] as i32, if i >= ch * step { prev[i - ch * step] as i32 } else { 0 }); let pr = a + b - c; let (pa, pb, pc) = ((pr - a).abs(), (pr - b).abs(), (pr - c).abs()); cur[i] = cur[i].wrapping_add((if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }) as u8); } } _ => {} } unf.extend_from_slice(&cur); prev = cur; } raw = unf; } for i in 0..(w * h) { let s = i * ch * step; let p = i * 4; if ch == 1 { let g = raw.get(s).copied().unwrap_or(255); rgba[p] = g; rgba[p + 1] = g; rgba[p + 2] = g; rgba[p + 3] = 255; } else if ch == 3 { rgba[p] = raw.get(s).copied().unwrap_or(255); rgba[p + 1] = raw.get(s + step).copied().unwrap_or(255); rgba[p + 2] = raw.get(s + 2 * step).copied().unwrap_or(255); rgba[p + 3] = 255; } else { let c = raw.get(s).copied().unwrap_or(0) as f32 / 255.0; let m = raw.get(s + step).copied().unwrap_or(0) as f32 / 255.0; let yk = raw.get(s + 2 * step).copied().unwrap_or(0) as f32 / 255.0; let k = raw.get(s + 3 * step).copied().unwrap_or(0) as f32 / 255.0; rgba[p] = ((1.0 - c) * (1.0 - k) * 255.0) as u8; rgba[p + 1] = ((1.0 - m) * (1.0 - k) * 255.0) as u8; rgba[p + 2] = ((1.0 - yk) * (1.0 - k) * 255.0) as u8; rgba[p + 3] = 255; } } if let Ok(sm_obj) = d.get(b"SMask").and_then(|o| doc.dereference(o)).map(|(_, o)| o) { if let Ok(sm_st) = sm_obj.as_stream() { let sm_v = sm_st.decompressed_content().unwrap_or_else(|_| sm_st.content.clone()); let sm_raw = if sm_v.len() > w * h && sm_v.len() <= w * h + 4 { &sm_v[sm_v.len() - w * h..] } else { &sm_v[..] }; if sm_raw.iter().filter(|&&v| v > 10).count() > (w * h / 20) { for i in 0..(w * h).min(sm_raw.len()) { rgba[i * 4 + 3] = sm_raw[i]; } } } } Some((w, h, rgba)) }
#[derive(Clone)]
struct GState {
    ctm: [f32; 6],
    tm: [f32; 6],
    tlm: [f32; 6],
    font: Vec<u8>,
    font_pt: f32,
    tl: f32,
    tz: f32,
    fill_rgb: [u8; 3],
    stroke_rgb: [u8; 3],
    render_mode: i64,
    fill_alpha: f32,
    clip_rect: Option<[f32; 4]>,
    pending_clip: Option<[f32; 4]>,
}

impl Default for GState {
    fn default() -> Self {
        Self {
            ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            tm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            tlm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            font: Vec::new(),
            font_pt: 10.0,
            tl: 0.0,
            tz: 100.0,
            fill_rgb:[0, 0, 0],
            stroke_rgb:[0, 0, 0],
            render_mode: 0, fill_alpha: 1.0, clip_rect: None, pending_clip: None,
        }
    }
}

#[derive(Default)]
struct PageCollector {
    seq: usize,
    spans: Vec<RawSpan>,
    rects: Vec<RawRect>,
    lines: Vec<RawLine>,
    images: Vec<RawImage>,
}
fn build_extgstate_alphas(doc: &Document, res: &lopdf::Dictionary) -> HashMap<Vec<u8>, f32> {
    let mut out = HashMap::new();
    let Ok(gobj) = res.get(b"ExtGState").and_then(|o| doc.dereference(o)).map(|(_, o)| o) else { return out; };
    let Ok(gdict) = gobj.as_dict() else { return out; };
    for (name, val) in gdict.iter() {
        let Ok((_, go)) = doc.dereference(val) else { continue; };
        let Ok(gd) = go.as_dict() else { continue; };
        let ca = gd.get(b"ca").ok().and_then(obj_f32).unwrap_or(1.0);
        let big_ca = gd.get(b"CA").ok().and_then(obj_f32).unwrap_or(1.0);
        out.insert(name.clone(), ca.min(big_ca));
    }
    out
}
fn walk_stream(
    doc: &Document,
    bytes: &[u8],
    res: &lopdf::Dictionary,
    gs: &mut GState,
    col: &mut PageCollector,
    depth: usize,
) {
    if depth > 8 { return; }
    let fonts = build_fonts(doc, res); let alphas = build_extgstate_alphas(doc, res);
    let Ok(content) = lopdf::content::Content::decode(bytes) else { return };
    let mut stack: Vec<GState> = Vec::new();
    let mut path_pts: Vec<(f32, f32)> = Vec::new();
    for op in &content.operations {
        let o = op.operator.as_str();
        let a = &op.operands;
        match o {
            "q" => stack.push(gs.clone()),
            "Q" => if let Some(prev) = stack.pop() { *gs = prev; },
            "cm" if a.len() >= 6 => {
                let m = [
                    obj_f32(&a[0]).unwrap_or(1.0), obj_f32(&a[1]).unwrap_or(0.0),
                    obj_f32(&a[2]).unwrap_or(0.0), obj_f32(&a[3]).unwrap_or(1.0),
                    obj_f32(&a[4]).unwrap_or(0.0), obj_f32(&a[5]).unwrap_or(0.0),
                ];
                gs.ctm = mat_mul(m, gs.ctm);
            }
            "g" if !a.is_empty() => {
                let v = (obj_f32(&a[0]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8;
                gs.fill_rgb = [v, v, v];
            }
            "G" if !a.is_empty() => {
                let v = (obj_f32(&a[0]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8;
                gs.stroke_rgb = [v, v, v];
            }
            "sc" | "scn" if !a.is_empty() => { if a.iter().all(|o| obj_f32(o).unwrap_or(0.0) > 0.96) { gs.fill_rgb = [255u8; 3]; } else { gs.fill_rgb = [0u8; 3]; } }, "rg" if a.len() >= 3 => {
                gs.fill_rgb = [
                    (obj_f32(&a[0]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8,
                    (obj_f32(&a[1]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8,
                    (obj_f32(&a[2]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8,
                ];
            }
            "k" if a.len() >= 4 => { if obj_f32(&a[3]).unwrap_or(1.0) < 0.05 && obj_f32(&a[0]).unwrap_or(1.0) < 0.05 { gs.fill_rgb = [255; 3]; } else { gs.fill_rgb = [0; 3]; } }
            "RG" if a.len() >= 3 => {
                gs.stroke_rgb = [
                    (obj_f32(&a[0]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8,
                    (obj_f32(&a[1]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8,
                    (obj_f32(&a[2]).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8,
                ];
            }
            _ => walk_op_part2(doc, res, gs, col, depth, &fonts, &alphas, &mut path_pts, o, a),
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn walk_op_part2(
    doc: &Document,
    res: &lopdf::Dictionary,
    gs: &mut GState,
    col: &mut PageCollector,
    depth: usize,
    fonts: &HashMap<Vec<u8>, FontMap>, alphas: &HashMap<Vec<u8>, f32>,
    path_pts: &mut Vec<(f32, f32)>,
    o: &str,
    a: &[Object],
) {
    match o {
        "BT" => { gs.tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]; gs.tlm = gs.tm; }
        "Tf" if a.len() >= 2 => {
            if let Ok(n) = a[0].as_name() { gs.font = n.to_vec(); }
            gs.font_pt = obj_f32(&a[1]).unwrap_or(10.0).abs().max(1.0);
        }
        "TL" if !a.is_empty() => gs.tl = obj_f32(&a[0]).unwrap_or(0.0),
        "Tz" if !a.is_empty() => gs.tz = obj_f32(&a[0]).unwrap_or(100.0),
        "Tr" if !a.is_empty() => gs.render_mode = a[0].as_i64().unwrap_or(0), "gs" if !a.is_empty() => { if let Ok(n) = a[0].as_name() { if let Some(&al) = alphas.get(n) { gs.fill_alpha = al; } } },
        "Tm" if a.len() >= 6 => {
            gs.tm = [
                obj_f32(&a[0]).unwrap_or(1.0), obj_f32(&a[1]).unwrap_or(0.0),
                obj_f32(&a[2]).unwrap_or(0.0), obj_f32(&a[3]).unwrap_or(1.0),
                obj_f32(&a[4]).unwrap_or(0.0), obj_f32(&a[5]).unwrap_or(0.0),
            ];
            gs.tlm = gs.tm;
        }
        "Td" | "TD" if a.len() >= 2 => {
            let (tx, ty) = (obj_f32(&a[0]).unwrap_or(0.0), obj_f32(&a[1]).unwrap_or(0.0));
            if o == "TD" { gs.tl = -ty; }
            gs.tlm = mat_mul([1.0, 0.0, 0.0, 1.0, tx, ty], gs.tlm);
            gs.tm = gs.tlm;
        }
        "T*" => {
            gs.tlm = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -gs.tl], gs.tlm);
            gs.tm = gs.tlm;
        }
        "Tj" | "TJ" | "'" | "\"" => emit_text(gs, col, fonts, o, a),
        "m" | "l" if a.len() >= 2 => {
            path_pts.push(mat_pt(gs.ctm, obj_f32(&a[0]).unwrap_or(0.0), obj_f32(&a[1]).unwrap_or(0.0)));
        }
        "re" if a.len() >= 4 => {
            let (x, y) = (obj_f32(&a[0]).unwrap_or(0.0), obj_f32(&a[1]).unwrap_or(0.0));
            let (w, h) = (obj_f32(&a[2]).unwrap_or(0.0), obj_f32(&a[3]).unwrap_or(0.0));
            let (p0, p1) = (mat_pt(gs.ctm, x, y), mat_pt(gs.ctm, x + w, y + h));
            col.seq += 1;
            col.rects.push(RawRect {
                op_seq: col.seq, x0_pt: p0.0.min(p1.0), y0_pt: p0.1.min(p1.1),
                x1_pt: p0.0.max(p1.0), y1_pt: p0.1.max(p1.1),
                filled: false, is_white: false, color: gs.stroke_rgb,
            });
            gs.pending_clip = Some([p0.0.min(p1.0), p0.1.min(p1.1), p0.0.max(p1.0), p0.1.max(p1.1)]);
        }
        "W" | "W*" => { if let Some(pc) = gs.pending_clip.take() { gs.clip_rect = Some(match gs.clip_rect { Some(c) => [c[0].max(pc[0]), c[1].max(pc[1]), c[2].min(pc[2]), c[3].min(pc[3])], None => pc }); } else if path_pts.len() >= 2 { let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN); for &(px, py) in path_pts.iter() { x0 = x0.min(px); y0 = y0.min(py); x1 = x1.max(px); y1 = y1.max(py); } gs.clip_rect = Some(match gs.clip_rect { Some(c) => [c[0].max(x0), c[1].max(y0), c[2].min(x1), c[3].min(y1)], None => [x0, y0, x1, y1] }); } }, "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => { gs.pending_clip = None;
            flush_path(gs, col, path_pts, o);
        }
        "Do" if !a.is_empty() => handle_do(doc, res, gs, col, depth, a),
        _ => {}
    }
}
fn emit_text(
    gs: &mut GState,
    col: &mut PageCollector,
    fonts: &HashMap<Vec<u8>, FontMap>,
    o: &str,
    a: &[Object],
) {
    if o == "'" || o == "\"" {
        gs.tlm = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -gs.tl], gs.tlm);
        gs.tm = gs.tlm;
    }
    let fm = fonts.get(&gs.font).cloned().unwrap_or_default();
    let mut txt = String::new();
    let mut kern_shift = 0.0f32;
    let items: &[Object] = if o == "\"" && a.len() >= 3 { &a[2..3] } else { a };
    for item in items {
        if let Ok(b) = item.as_str() { txt.push_str(&decode_text(b, &fm)); }
        else if let Ok(arr) = item.as_array() {
            for sub in arr {
                if let Ok(b) = sub.as_str() { txt.push_str(&decode_text(b, &fm)); }
                else if let Some(k) = obj_f32(sub) {
                    if k < -140.0 && !txt.ends_with(' ') && !txt.is_empty() { txt.push(' '); }
                    kern_shift -= (k / 1000.0) * gs.font_pt * (gs.tz / 100.0);
                }
            }
        }
    }
    if txt.trim().is_empty() { return; }
    let full = mat_mul(gs.tm, gs.ctm);
    let raw_pt = gs.font_pt * full[0].hypot(full[1]); let eff_pt = raw_pt.max(4.0);
    let w_pt = txt.chars().count() as f32 * eff_pt * 0.48 * (gs.tz / 100.0) + kern_shift;
    let is_white = gs.fill_rgb[0] > 245 && gs.fill_rgb[1] > 245 && gs.fill_rgb[2] > 245;
    let clipped_out = gs.clip_rect.is_some_and(|c| full[5] > c[3] + 0.5 || full[5] + eff_pt < c[1] - 0.5 || full[4] > c[2] + 0.5 || full[4] + w_pt < c[0] - 0.5); let hidden = gs.render_mode == 3 || is_white || raw_pt < 1.5 || gs.fill_alpha < 0.05 || clipped_out;
    let color = if gs.fill_rgb == [0, 0, 0] || is_white { None } else { Some(gs.fill_rgb) };
    col.seq += 1;
    col.spans.push(RawSpan {
        op_seq: col.seq, x_pt: full[4], y_pt: full[5], w_pt: w_pt.max(1.0),
        pt: eff_pt, bold: fm.bold, italic: fm.italic, color, hidden, text: txt,
    });
    gs.tm = mat_mul([1.0, 0.0, 0.0, 1.0, w_pt.max(1.0), 0.0], gs.tm);
}
fn flush_path(
    gs: &GState,
    col: &mut PageCollector,
    pts: &mut Vec<(f32, f32)>,
    op: &str,
) {
    let filled = matches!(op, "f" | "F" | "f*" | "B" | "B*" | "b" | "b*");
    if op == "n" { pts.clear(); return; }
    if let Some(last) = col.rects.last_mut() {
        if last.op_seq == col.seq {
            last.filled = filled;
            last.color = if filled { gs.fill_rgb } else { gs.stroke_rgb };
            last.is_white = filled && gs.fill_rgb[0] > 245 && gs.fill_rgb[1] > 245 && gs.fill_rgb[2] > 245;
        }
    }
    for win in pts.windows(2) {
        col.lines.push(RawLine {
            x0_pt: win[0].0, y0_pt: win[0].1, x1_pt: win[1].0, y1_pt: win[1].1,
            color: gs.stroke_rgb,
        });
    }
    pts.clear();
}

fn handle_do(
    doc: &Document,
    res: &lopdf::Dictionary,
    gs: &mut GState,
    col: &mut PageCollector,
    depth: usize,
    a: &[Object],
) {
    let Ok(name) = a[0].as_name() else { return };
    let Ok(xobj) = res.get(b"XObject").and_then(|o| doc.dereference(o)).map(|(_, o)| o) else { return };
    let Ok(xdict) = xobj.as_dict() else { return };
    let Ok((_, target)) = xdict.get(name).and_then(|o| doc.dereference(o)) else { return };
    let Ok(st) = target.as_stream() else { return };
    let sub = st.dict.get(b"Subtype").ok().and_then(|o| o.as_name_str().ok()).unwrap_or("");
    if sub == "Image" || (sub.is_empty() && st.dict.has(b"Width")) {
        if let Some((w_px, h_px, rgba)) = decode_xobject_image(doc, st, gs.fill_rgb) {
            let p0 = mat_pt(gs.ctm, 0.0, 0.0);
            let p1 = mat_pt(gs.ctm, 1.0, 1.0);
            col.seq += 1;
            col.images.push(RawImage {
                op_seq: col.seq, x_pt: p0.0.min(p1.0), y_pt: p0.1.min(p1.1),
                w_pt: (p1.0 - p0.0).abs().max(1.0), h_pt: (p1.1 - p0.1).abs().max(1.0),
                w_px, h_px, rgba,
            });
        }
    } else if sub == "Form" {
        let mut sub_gs = gs.clone();
        if let Ok(marr) = st.dict.get(b"Matrix").and_then(|o| o.as_array()) {
            if marr.len() >= 6 {
                let m = [
                    obj_f32(&marr[0]).unwrap_or(1.0), obj_f32(&marr[1]).unwrap_or(0.0),
                    obj_f32(&marr[2]).unwrap_or(0.0), obj_f32(&marr[3]).unwrap_or(1.0),
                    obj_f32(&marr[4]).unwrap_or(0.0), obj_f32(&marr[5]).unwrap_or(0.0),
                ];
                sub_gs.ctm = mat_mul(m, sub_gs.ctm);
            }
        }
        let sub_res = st.dict.get(b"Resources").ok().and_then(|o| doc.dereference(o).ok()).and_then(|(_, o)| o.as_dict().ok()).unwrap_or(res);
        if let Ok(raw) = st.decompressed_content() {
            walk_stream(doc, &raw, sub_res, &mut sub_gs, col, depth + 1);
        }
    }
}
fn build_page_blocks(
    col: &PageCollector,
    pg_idx: usize,
    box_pt: [f32; 4],
    blocks: &mut Vec<DocBlock>,
    xray: &mut XrayReport,
    next_id: &mut u64,
) {
    let (cx0, _cy0, _cx1, cy1) = (box_pt[0], box_pt[1], box_pt[2], box_pt[3]);
    let k = 25.4 / 72.0_f32;
    let white_boxes: Vec<(usize, f32, f32, f32, f32)> = col
        .rects
        .iter()
        .filter(|r| r.filled)
        .map(|r| (r.op_seq, r.x0_pt, r.y0_pt, r.x1_pt, r.y1_pt))
        .collect();
    for im in &col.images {
        let x_mm = snap_025(((im.x_pt - cx0) * k).max(0.0));
        let y_mm = snap_025(((cy1 - (im.y_pt + im.h_pt)) * k).max(0.0));
        let w_mm = snap_025((im.w_pt * k).max(1.0));
        let h_mm = snap_025((im.h_pt * k).max(1.0));
        let over_text = col.spans.iter().any(|sp| {
            im.op_seq > sp.op_seq
                && sp.x_pt + sp.w_pt > im.x_pt
                && sp.x_pt < im.x_pt + im.w_pt
                && sp.y_pt + sp.pt > im.y_pt
                && sp.y_pt < im.y_pt + im.h_pt
        });
        let layer = if over_text && w_mm < 130.0 && h_mm < 90.0 {
            ImageLayer::OverlayStamp
        } else {
            ImageLayer::Underlay
        };
        *next_id += 1;
        blocks.push(DocBlock::Img(ImageBlock {
            id: *next_id, page: pg_idx, x_mm, y_mm, w_mm, h_mm,
            width_px: im.w_px, height_px: im.h_px,
            rgba: Arc::new(im.rgba.clone()), orig_rgba: Arc::new(im.rgba.clone()),
            brightness: 0.0, contrast: 1.0, tint_blue: false, opacity: 1.0, layer,
        }));
    }
    let mut rows: BTreeMap<i32, Vec<&RawSpan>> = BTreeMap::new();
    for sp in &col.spans {
        let key = (sp.y_pt * 1.5).round() as i32;
        rows.entry(key).or_default().push(sp);
    }
    for (_, mut line_spans) in rows.into_iter().rev() {
        line_spans.sort_by(|a, b| a.x_pt.partial_cmp(&b.x_pt).unwrap_or(std::cmp::Ordering::Equal));
        let mut seg: Vec<&RawSpan> = Vec::new();
        for sp in line_spans {
            if let Some(prev) = seg.last() {
                let gap = sp.x_pt - (prev.x_pt + prev.w_pt);
                if gap > sp.pt * 0.85 {
                    flush_pdf_seg(&seg, pg_idx, box_pt, &white_boxes, &col.images, blocks, xray);
                    seg.clear();
                }
            }
            seg.push(sp);
        }
        if !seg.is_empty() {
            flush_pdf_seg(&seg, pg_idx, box_pt, &white_boxes, &col.images, blocks, xray);
        }
    }
}
fn flush_pdf_seg(
    seg: &[&RawSpan],
    pg_idx: usize,
    box_pt: [f32; 4],
    white_boxes: &[(usize, f32, f32, f32, f32)],
    images: &[RawImage],
    blocks: &mut Vec<DocBlock>,
    xray: &mut XrayReport,
) {
    let (cx0, cy0, cx1, cy1) = (box_pt[0], box_pt[1], box_pt[2], box_pt[3]);
    let k = 25.4 / 72.0_f32;
    let first = seg[0];
    let x_mm = snap_025(((first.x_pt - cx0) * k).max(0.0));
    let y_mm = snap_025(((cy1 - first.y_pt - first.pt * 0.78) * k).max(0.0));
    let mut runs = Vec::new();
    let mut prev_end = first.x_pt;
    for sp in seg {
        let occluded = white_boxes.iter().any(|&(wseq, wx0, wy0, wx1, wy1)| {
            wseq > sp.op_seq && sp.x_pt >= wx0 - 1.0 && sp.x_pt <= wx1 && sp.y_pt >= wy0 - 2.0 && sp.y_pt <= wy1 + 2.0
        }) || images.iter().any(|im| {
            im.op_seq > sp.op_seq
                && (im.w_pt * k) >= 130.0
                && sp.x_pt >= im.x_pt
                && sp.x_pt <= im.x_pt + im.w_pt
                && sp.y_pt >= im.y_pt
                && sp.y_pt <= im.y_pt + im.h_pt
        });
        let off_page = sp.x_pt + sp.w_pt < cx0 || sp.x_pt > cx1 || sp.y_pt < cy0 - 4.0 || sp.y_pt > cy1 + 4.0;
        let hid = sp.hidden || occluded || off_page;
        if hid {
            xray.hidden_text_runs += 1;
            xray.notes.push(format!("p.{}: {}", pg_idx + 1, sp.text.trim()));
        }
        let gap = sp.x_pt - prev_end;
        let txt = if gap > sp.pt * 0.25 && !runs.is_empty() { format!(" {}", sp.text) } else { sp.text.clone() };
        prev_end = sp.x_pt + sp.w_pt;
        runs.push(TextRun {
            text: txt, bold: sp.bold, italic: sp.italic,
            font_size_pt: sp.pt, font_name: "PT Astra Serif".into(), orig_font_name: None,
            color: sp.color, hidden_layer: hid,
        });
    }
    blocks.push(DocBlock::Para(Paragraph {
        role: BlockRole::Body, align: TextAlign::Left,
        first_line_mm: 0.0, left_indent_mm: 0.0,
        pos_mm: Some((x_mm, y_mm)), page: pg_idx, runs,
    }));
}
fn audit_pdf_security(doc: &Document, xray: &mut XrayReport) {
    let keys: &[&[u8]] = &[b"JavaScript", b"JS", b"OpenAction", b"AA", b"Launch", b"EmbeddedFiles"];
    for (_, obj) in &doc.objects {
        if let Ok(dict) = obj.as_dict() {
            for &k in keys {
                if dict.has(k) {
                    xray.pdf_scripts_or_embeds += 1;
                }
            }
        }
    }
}

pub fn import_pdf_v2(path: &Path) -> Result<DocumentState, String> {
    let doc = Document::load(path).map_err(|e| format!("PDF load error: {e}"))?;
    let pages = doc.get_pages();
    if pages.is_empty() { return Err("PDF has 0 pages".into()); }
    let mut blocks = Vec::new();
    let mut xray = XrayReport { source_format: "PDF".into(), ..Default::default() };
    audit_pdf_security(&doc, &mut xray);
    let mut geom = PageGeometry::a4();
    geom.margin_left_mm = 0.0;
    geom.margin_right_mm = 0.0;
    geom.margin_top_mm = 0.0;
    geom.margin_bottom_mm = 0.0;
    let mut landscape_pages = Vec::new();
    let mut pdf_lines = Vec::new();
    let mut next_id = 500u64;
    let k = 25.4 / 72.0_f32;
    let mut page_cols: Vec<(usize, ObjectId, PageCollector, [f32; 4])> = Vec::new();
    for (pg_idx, (_, page_id)) in pages.into_iter().enumerate() {
        let Ok(po) = doc.get_object(page_id) else { continue };
        let Ok(pd) = po.as_dict() else { continue };
        let mut box_pt = [0.0, 0.0, 595.28, 841.89];
        for key in [b"CropBox".as_slice(), b"MediaBox".as_slice()] {
            if let Ok(arr) = pd.get(key).and_then(|o| doc.dereference(o)).and_then(|(_, o)| o.as_array()) {
                if arr.len() >= 4 {
                    box_pt = [
                        obj_f32(&arr[0]).unwrap_or(0.0), obj_f32(&arr[1]).unwrap_or(0.0),
                        obj_f32(&arr[2]).unwrap_or(595.28), obj_f32(&arr[3]).unwrap_or(841.89),
                    ];
                    break;
                }
            }
        }
        if let Ok(annots) = pd.get(b"Annots").and_then(|o| doc.dereference(o)).and_then(|(_, o)| o.as_array()) {
            for ao in annots {
                let Ok((_, aobj)) = doc.dereference(ao) else { continue; };
                let Ok(ad) = aobj.as_dict() else { continue; };
                if let Ok(act) = ad.get(b"A").and_then(|o| doc.dereference(o)).and_then(|(_, o)| o.as_dict()) {
                    if let Ok(uri_b) = act.get(b"URI").and_then(|o| o.as_str()) {
                        let uri = String::from_utf8_lossy(uri_b).to_string();
                        xray.external_links += 1;
                        xray.notes.push(format!("p.{} Link: {uri}", pg_idx + 1));
                    }
                }
                if let Ok(cnt_b) = ad.get(b"Contents").and_then(|o| o.as_str()) {
                    let cnt = String::from_utf8_lossy(cnt_b).trim().to_string();
                    if !cnt.is_empty() {
                        xray.comments_count += 1;
                        xray.notes.push(format!("p.{} Note: {cnt}", pg_idx + 1));
                    }
                }
            }
        }
        let res = pd.get(b"Resources").ok().and_then(|o| doc.dereference(o).ok()).and_then(|(_, o)| o.as_dict().ok()).cloned().unwrap_or_default();
        let mut col = PageCollector::default();
        if let Ok(raw) = doc.get_page_content(page_id) {
            let mut gs = GState::default();
            walk_stream(&doc, &raw, &res, &mut gs, &mut col, 0);
        }
        page_cols.push((pg_idx, page_id, col, box_pt));
    }

    while page_cols.len() > 1 {
        let last = &page_cols[page_cols.len() - 1].2;
        if last.spans.is_empty() && last.images.is_empty() && last.lines.is_empty() {
            page_cols.pop();
        } else { break; }
    }

    for (pg_idx, _, col, box_pt) in &page_cols {
        let w_mm = snap_025((box_pt[2] - box_pt[0]).abs() * k);
        let h_mm = snap_025((box_pt[3] - box_pt[1]).abs() * k);
        if *pg_idx == 0 { geom.width_mm = w_mm; geom.height_mm = h_mm; }
        if w_mm > h_mm { landscape_pages.push(*pg_idx); }
        for ln in &col.lines {
            pdf_lines.push(crate::model::PdfLine {
                page: *pg_idx,
                x0_mm: ((ln.x0_pt - box_pt[0]) * k).clamp(0.0, w_mm),
                y0_mm: ((box_pt[3] - ln.y0_pt) * k).clamp(0.0, h_mm),
                x1_mm: ((ln.x1_pt - box_pt[0]) * k).clamp(0.0, w_mm),
                y1_mm: ((box_pt[3] - ln.y1_pt) * k).clamp(0.0, h_mm),
                is_blue: ln.color[2] > ln.color[0].saturating_add(30),
            });
        }
        build_page_blocks(col, *pg_idx, *box_pt, &mut blocks, &mut xray, &mut next_id);
    }

    if blocks.is_empty() {
        blocks.push(DocBlock::Para(Paragraph {
            role: BlockRole::Body, align: TextAlign::Left,
            first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None, page: 0, runs: Vec::new(),
        }));
    }

    Ok(DocumentState {
        title: path.file_stem().and_then(|s| s.to_str()).unwrap_or("Document").into(),
        source_path: Some(path.to_path_buf()),
        blocks, geom, landscape_pages, pdf_lines, xray,
        show_margin_guides: false, ..DocumentState::new_notepad()
    })
}
