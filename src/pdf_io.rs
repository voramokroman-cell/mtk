use crate::fonts::{font_slot_index, EMBEDDED_FONTS};
use crate::model::{DocumentState, ImageBlock};
use crate::mtk_layout::{build_mtk_sheets, BoxContent, MtkSheet};
use crate::pdf_v2::import_pdf_v2;
use ab_glyph::{Font, FontRef};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[allow(dead_code)]
pub fn open_pdf(path: &Path) -> Result<DocumentState, String> {
    import_pdf_v2(path)
}

pub fn export_pdf(doc: &DocumentState, path: &Path) -> Result<(), String> {
    save_pdf(doc, path)
}

pub fn save_pdf(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let mut work_doc = doc.clone();
    let _m_fn = |ch: char, pt: f32, bold: bool, _: bool, fname: &str| -> f32 {
        let base = if fname.contains("Mono") { 0.6 } else if ch.is_ascii() { 0.48 } else { 0.54 };
        pt * 0.3528 * base * if bold { 1.06 } else { 1.0 }
    };
    let mut sheets = build_mtk_sheets(&work_doc, &crate::fonts::measure_glyph_mm);
    if !work_doc.redactions.is_empty() {
        crate::raster_ops::burn_redactions_permanent(&mut work_doc, &sheets, true, false);
        sheets = build_mtk_sheets(&work_doc, &crate::fonts::measure_glyph_mm);
    }
    export_sheets_to_pdf(&sheets, path)
}
fn parse_ttf_metrics(bytes: &[u8]) -> (i32, i32, i32, i32, Vec<(u16, u16)>) {
    let Ok(f) = FontRef::try_from_slice(bytes) else {
        return (800, -200, 700, 1000, Vec::new());
    };
    let upem = f.units_per_em().unwrap_or(1000.0);
    let sc = 1000.0 / upem.max(1.0);
    let asc = (f.ascent_unscaled() * sc).round() as i32;
    let desc = (f.descent_unscaled() * sc).round() as i32;
    let cap = (asc as f32 * 0.88).round() as i32;
    let mut widths = Vec::new();
    for cp in 32u32..=0x04FFu32 {
        if let Some(ch) = char::from_u32(cp) {
            let gid = f.glyph_id(ch);
            if gid.0 != 0 {
                let adv = (f.h_advance_unscaled(gid) * sc).round() as u16;
                widths.push((gid.0, adv));
            }
        }
    }
    widths.sort_by_key(|x| x.0);
    widths.dedup_by_key(|x| x.0);
    (asc, desc, cap, 1000, widths)
}

fn encode_cid_hex(text: &str, f: Option<&FontRef<'_>>) -> (String, BTreeMap<u16, char>) {
    let mut hex = String::with_capacity(text.len() * 4 + 2);
    let mut cmap = BTreeMap::new();
    hex.push('<');
    for ch in text.chars() {
        let gid = f.map(|fr| fr.glyph_id(ch).0).unwrap_or(ch as u16);
        hex.push_str(&format!("{gid:04X}"));
        cmap.insert(gid, ch);
    }
    hex.push('>');
    (hex, cmap)
}
fn build_tounicode_cmap(cmap: &BTreeMap<u16, char>) -> String {
    let ll = concat!("<", "<");
    let rr = concat!(">", ">");
    let mut s = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo {ll} /Registry (Adobe) /Ordering (UCS) /Supplement 0 {rr} def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n"
    );
    let entries: Vec<_> = cmap.iter().collect();
    for chunk in entries.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (&gid, &ch) in chunk {
            let mut u16_buf = [0u16; 2];
            let enc = ch.encode_utf16(&mut u16_buf);
            if enc.len() == 1 {
                s.push_str(&format!("<{gid:04X}> <{:04X}>\n", enc[0]));
            } else {
                s.push_str(&format!("<{gid:04X}> <{:04X}{:04X}>\n", enc[0], enc[1]));
            }
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s
}
pub fn export_sheets_to_pdf(sheets: &[MtkSheet], path: &Path) -> Result<(), String> {
    let ll = concat!("<", "<");
    let rr = concat!(">", ">");
    let mm_to_pt = 72.0 / 25.4;
    let mut objects: Vec<Vec<u8>> = vec![Vec::new()];
    let add_obj = |objs: &mut Vec<Vec<u8>>, data: Vec<u8>| -> usize {
        objs.push(data);
        objs.len() - 1
    };

    let catalog_id = add_obj(&mut objects, Vec::new());
    let pages_id = add_obj(&mut objects, Vec::new());

    let mut font_refs: Vec<Option<FontRef<'static>>> = Vec::new();
    for b in EMBEDDED_FONTS {
        font_refs.push(FontRef::try_from_slice(b.bytes).ok());
    }

    let mut font_type0_ids = Vec::new();
    let mut font_cmap_maps: Vec<BTreeMap<u16, char>> = vec![BTreeMap::new(); EMBEDDED_FONTS.len()];
    let mut tounicode_ids = Vec::new();

    for (_fi, ef) in EMBEDDED_FONTS.iter().enumerate() {
        let mut ff_stream = format!("{ll} /Length {} /Length1 {} {rr}\nstream\n", ef.bytes.len(), ef.bytes.len()).into_bytes();
        ff_stream.extend_from_slice(ef.bytes);
        ff_stream.extend_from_slice(b"\nendstream");
        let ff_id = add_obj(&mut objects, ff_stream);

        let (asc, desc, cap, def_w, widths) = parse_ttf_metrics(ef.bytes);
        let mut w_str = String::from("[");
        for (gid, adv) in widths { w_str.push_str(&format!("{gid} [{adv}] ")); }
        w_str.push(']');

        let fd_id = add_obj(&mut objects, format!("{ll} /Type /FontDescriptor /FontName /{} /Flags 32 /FontBBox [-200 {} 1200 {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {} 0 R {rr}", ef.pdf_name, desc, asc, asc, desc, cap, ff_id).into_bytes());
        let cid_id = add_obj(&mut objects, format!("{ll} /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo {ll} /Registry (Adobe) /Ordering (Identity) /Supplement 0 {rr} /FontDescriptor {} 0 R /DW {} /W {} /CIDToGIDMap /Identity {rr}", ef.pdf_name, fd_id, def_w, w_str).into_bytes());
        let tu_id = add_obj(&mut objects, Vec::new());
        tounicode_ids.push(tu_id);
        let t0_id = add_obj(&mut objects, format!("{ll} /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R {rr}", ef.pdf_name, cid_id, tu_id).into_bytes());
        font_type0_ids.push(t0_id);
    }
    let mut img_xobj_ids: HashMap<u64, usize> = HashMap::new();
    let mut register_img = |objs: &mut Vec<Vec<u8>>, im: &ImageBlock| -> usize {
        if let Some(&id) = img_xobj_ids.get(&im.id) {
            return id;
        }
        let (mut rgb, mut alpha, mut has_alpha) = (
            Vec::with_capacity(im.width_px * im.height_px * 3),
            Vec::with_capacity(im.width_px * im.height_px),
            false,
        );
        for px in im.rgba.chunks_exact(4) {
            rgb.push(px[0]);
            rgb.push(px[1]);
            rgb.push(px[2]);
            alpha.push(px[3]);
            if px[3] < 255 {
                has_alpha = true;
            }
        }
        let smask_part = if has_alpha {
            let mut sm = format!("{ll} /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} {rr}\nstream\n", im.width_px, im.height_px, alpha.len()).into_bytes();
            sm.extend_from_slice(&alpha);
            sm.extend_from_slice(b"\nendstream");
            let sm_id = add_obj(objs, sm);
            format!("/SMask {sm_id} 0 R ")
        } else {
            String::new()
        };
        let mut st = format!("{ll} /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 {smask_part}/Length {} {rr}\nstream\n", im.width_px, im.height_px, rgb.len()).into_bytes();
        st.extend_from_slice(&rgb);
        st.extend_from_slice(b"\nendstream");
        let id = add_obj(objs, st);
        img_xobj_ids.insert(im.id, id);
        id
    };
    let mut page_ids = Vec::new();
    for sh in sheets {
        let pw = sh.geom.width_mm * mm_to_pt;
        let ph = sh.geom.height_mm * mm_to_pt;
        let mut stream = String::new();
        let mut page_imgs = Vec::new();

        for bx in &sh.boxes {
            if let BoxContent::Img { im, .. } = &bx.content {
                if !im.layer.is_overlay() {
                    let xid = register_img(&mut objects, im);
                    let iname = format!("Im{}", page_imgs.len() + 1);
                    page_imgs.push((iname.clone(), xid));
                    let (x, y, w, h) = (bx.x_mm * mm_to_pt, ph - (bx.y_mm + bx.h_mm) * mm_to_pt, bx.w_mm * mm_to_pt, bx.h_mm * mm_to_pt);
                    stream.push_str(&format!("q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /{iname} Do Q\n"));
                }
            }
        }
        for ln in &sh.lines {
            let (x0, y0) = (ln.x0_mm * mm_to_pt, ph - ln.y0_mm * mm_to_pt);
            let (x1, y1) = (ln.x1_mm * mm_to_pt, ph - ln.y1_mm * mm_to_pt);
            if ln.is_blue { stream.push_str("0.12 0.25 0.69 RG "); } else { stream.push_str("0.14 0.16 0.20 RG "); }
            stream.push_str(&format!("0.6 w {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S\n"));
        }
        for bx in &sh.boxes {
            match &bx.content {
                BoxContent::Text { text, bold, italic, font_pt, font_name, color, hidden_layer, .. } => { if *hidden_layer { continue; }
                    let slot = font_slot_index(font_name, *bold, *italic);
                    let (hex, cmap) = encode_cid_hex(text, font_refs.get(slot).and_then(|o| o.as_ref()));
                    if let Some(m) = font_cmap_maps.get_mut(slot) {
                        for (g, c) in cmap { m.insert(g, c); }
                    }
                    let x = bx.x_mm * mm_to_pt;
                    let y = ph - bx.y_mm * mm_to_pt - font_pt * 0.82;
                    let cc = match color { Some([r, g, b]) => format!("{:.3} {:.3} {:.3} rg", *r as f32 / 255.0, *g as f32 / 255.0, *b as f32 / 255.0), None => "0 g".into() }; stream.push_str(&format!("BT /F{} {:.1} Tf {} 1 0 0 1 {:.2} {:.2} Tm {} Tj ET\n", slot + 1, font_pt, cc, x, y, hex));
                }
                BoxContent::Cell { text, borders, .. } => {
                    let (x, y, w, h) = (bx.x_mm * mm_to_pt, ph - (bx.y_mm + bx.h_mm) * mm_to_pt, bx.w_mm * mm_to_pt, bx.h_mm * mm_to_pt);
                    if *borders { stream.push_str(&format!("0.5 w 0.3 G {x:.2} {y:.2} {w:.2} {h:.2} re S\n")); }
                    let (hex, cmap) = encode_cid_hex(text, font_refs.first().and_then(|o| o.as_ref()));
                    if let Some(m) = font_cmap_maps.first_mut() {
                        for (g, c) in cmap { m.insert(g, c); }
                    }
                    stream.push_str(&format!("BT /F1 10.5 Tf 0 g 1 0 0 1 {:.2} {:.2} Tm {} Tj ET\n", x + 3.5, y + h - 11.5, hex));
                }
                BoxContent::Img { .. } => {}
            }
        }
        for bx in &sh.boxes {
            if let BoxContent::Img { im, .. } = &bx.content {
                if im.layer.is_overlay() {
                    let xid = register_img(&mut objects, im);
                    let iname = format!("Im{}", page_imgs.len() + 1);
                    page_imgs.push((iname.clone(), xid));
                    let (x, y, w, h) = (bx.x_mm * mm_to_pt, ph - (bx.y_mm + bx.h_mm) * mm_to_pt, bx.w_mm * mm_to_pt, bx.h_mm * mm_to_pt);
                    stream.push_str(&format!("q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /{iname} Do Q\n"));
                }
            }
        }
        let raw_s = stream.into_bytes();
        let mut cdata = format!("{ll} /Length {} {rr}\nstream\n", raw_s.len()).into_bytes();
        cdata.extend_from_slice(&raw_s);
        cdata.extend_from_slice(b"\nendstream");
        let cid = add_obj(&mut objects, cdata);

        let mut fdict = format!("/Font {ll} ");
        for (i, &fid) in font_type0_ids.iter().enumerate() {
            fdict.push_str(&format!("/F{} {fid} 0 R ", i + 1));
        }
        fdict.push_str(rr);
        let xdict = if page_imgs.is_empty() {
            String::new()
        } else {
            let mut s = format!(" /XObject {ll} ");
            for (nm, id) in &page_imgs { s.push_str(&format!("/{nm} {id} 0 R ")); }
            s.push_str(rr);
            s
        };
        let pid = add_obj(&mut objects, format!("{ll} /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources {ll} {fdict}{xdict} {rr} /Contents {cid} 0 R {rr}").into_bytes());
        page_ids.push(pid);
    }

    for (fi, &tu_id) in tounicode_ids.iter().enumerate() {
        let cmap_txt = build_tounicode_cmap(&font_cmap_maps[fi]).into_bytes();
        let mut sdata = format!("{ll} /Length {} {rr}\nstream\n", cmap_txt.len()).into_bytes();
        sdata.extend_from_slice(&cmap_txt);
        sdata.extend_from_slice(b"\nendstream");
        objects[tu_id] = sdata;
    }

    let kids: String = page_ids.iter().map(|id| format!("{id} 0 R ")).collect();
    objects[pages_id] = format!("{ll} /Type /Pages /Kids [{kids}] /Count {} {rr}", page_ids.len()).into_bytes();
    objects[catalog_id] = format!("{ll} /Type /Catalog /Pages {pages_id} 0 R {rr}").into_bytes();

    let mut pdf = Vec::from(&b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n"[..]);
    let mut offsets = vec![0usize; objects.len()];
    for (id, obj) in objects.iter().enumerate().skip(1) {
        offsets[id] = pdf.len();
        pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        pdf.extend_from_slice(obj);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len()).as_bytes());
    for &off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n{ll} /Size {} /Root {catalog_id} 0 R {rr}\nstartxref\n{xref_pos}\n%%EOF\n", objects.len()).as_bytes());
    std::fs::write(path, pdf).map_err(|e| e.to_string())
}
