use crate::fonts::{font_slot_index, EMBEDDED_FONTS};
use crate::model::{next_image_id, DocBlock, DocumentState, ImageBlock};
use crate::mtk_layout::{build_mtk_sheets, BoxContent, MtkSheet};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

struct PdfFont {
    fid: usize,
    gids: BTreeMap<char, u16>,
    advs: BTreeMap<u16, u16>,
}

pub fn export_pdf(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let mut dummy_pfonts: Vec<Option<PdfFont>> = (0..EMBEDDED_FONTS.len()).map(|_| None).collect();
    for sl in 0..EMBEDDED_FONTS.len() {
        let mut all = BTreeMap::new();
        for c in " АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюяABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,-:;!?()\"'№/".chars() {
            all.insert(c, 0);
        }
        let (gids, advs) = parse_ttf_cmap_hmtx(EMBEDDED_FONTS.get(sl).unwrap().bytes, &all);
        dummy_pfonts.get_mut(sl).unwrap().replace(PdfFont { fid: 0, gids, advs });
    }
    let m_fn = |ch: char, pt: f32, bold: bool, italic: bool, fname: &str| -> f32 {
        let sl = font_slot_index(fname, bold, italic);
        let Some(Some(pf)) = dummy_pfonts.get(sl) else {
            return pt * 0.352778 * 0.5;
        };
        let g = *pf.gids.get(&ch).unwrap_or(&0);
        let aw = *pf.advs.get(&g).unwrap_or(&500) as f32 / 1000.0;
        pt * 0.352778 * aw
    };
    let sheets = build_mtk_sheets(doc, &m_fn);
    export_sheets_to_pdf(&sheets, path)
}
pub fn export_sheets_to_pdf(sheets: &[MtkSheet], path: &Path) -> Result<(), String> {
    let n_fonts = EMBEDDED_FONTS.len();
    let mut slot_chars: Vec<BTreeMap<char, u16>> = (0..n_fonts)
        .map(|_| {
            let mut m = BTreeMap::new();
            m.insert(' ', 0);
            m
        })
        .collect();
    let mut used = vec![false; n_fonts];
    if let Some(u) = used.get_mut(0) { *u = true; }
    for sh in sheets {
        for bx in &sh.boxes {
            match &bx.content {
                BoxContent::Text { text, bold, italic, font_name, .. } => {
                    let sl = font_slot_index(font_name, *bold, *italic);
                    if let Some(u) = used.get_mut(sl) { *u = true; }
                    if let Some(sc) = slot_chars.get_mut(sl) {
                        for c in text.chars() { sc.entry(c).or_insert(0); }
                    }
                }
                BoxContent::Cell { text, .. } => {
                    if let Some(sc) = slot_chars.get_mut(0) {
                        for c in text.chars() { sc.entry(c).or_insert(0); }
                    }
                }
                BoxContent::Img { .. } => {}
            }
        }
    }
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let add_obj = |objs: &mut Vec<Vec<u8>>, data: Vec<u8>| -> usize {
        objs.push(data);
        objs.len()
    };
    let (o2, c2) = (concat!("<", "<"), concat!(">", ">"));
    add_obj(&mut objs, format!("{o2} /Type /Catalog /Pages 2 0 R {c2}").into_bytes());
    add_obj(&mut objs, Vec::new());
    let mut pfonts: Vec<Option<PdfFont>> = (0..n_fonts).map(|_| None).collect();
    for sl in 0..n_fonts {
        if !used.get(sl).copied().unwrap_or(false) { continue; }
        let ttf = EMBEDDED_FONTS.get(sl).unwrap().bytes;
        let (gids, advs) = parse_ttf_cmap_hmtx(ttf, slot_chars.get(sl).unwrap());
        let mut g2c: BTreeMap<u16, char> = BTreeMap::new();
        for (&ch, &g) in &gids { if g > 0 { g2c.entry(g).or_insert(ch); } }
        let mut w_arr = String::from("[ ");
        for &g in g2c.keys() { w_arr.push_str(&format!("{g} [{}] ", advs.get(&g).unwrap_or(&500))); }
        w_arr.push(']');
        let mut touni = format!("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo {o2} /Registry (Adobe) /Ordering (UCS) /Supplement 0 {c2} def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange ");
        let ents: Vec<(u16, char)> = g2c.into_iter().collect();
        for ch_blk in ents.chunks(100) {
            touni.push_str(&format!("{} beginbfchar ", ch_blk.len()));
            for &(g, ch) in ch_blk { touni.push_str(&format!("<{:04X}> <{:04X}> ", g, ch as u32)); }
            touni.push_str("endbfchar ");
        }
        touni.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
        let fs_id = add_obj(&mut objs, {
            let mut v = format!("{o2} /Length {} /Length1 {} {c2}\nstream\n", ttf.len(), ttf.len()).into_bytes();
            v.extend_from_slice(ttf);
            v.extend_from_slice(b"\nendstream");
            v
        });
        let is_ital = matches!(sl, 2 | 3 | 6 | 7);
        let (flags, iang) = if is_ital { (96, -11) } else { (32, 0) };
        let fd_id = add_obj(&mut objs, format!("{o2} /Type /FontDescriptor /FontName /MTKFont{sl} /Flags {flags} /FontBBox [-200 -250 1100 950] /ItalicAngle {iang} /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 {fs_id} 0 R {c2}").into_bytes());
        let cid_id = add_obj(&mut objs, format!("{o2} /Type /Font /Subtype /CIDFontType2 /BaseFont /MTKFont{sl} /CIDSystemInfo {o2} /Registry (Adobe) /Ordering (Identity) /Supplement 0 {c2} /FontDescriptor {fd_id} 0 R /CIDToGIDMap /Identity /DW 500 /W {w_arr} {c2}").into_bytes());
        let tu_id = add_obj(&mut objs, {
            let mut v = format!("{o2} /Length {} {c2}\nstream\n", touni.len()).into_bytes();
            v.extend_from_slice(touni.as_bytes());
            v.extend_from_slice(b"\nendstream");
            v
        });
        let fid = add_obj(&mut objs, format!("{o2} /Type /Font /Subtype /Type0 /BaseFont /MTKFont{sl} /Encoding /Identity-H /DescendantFonts [{cid_id} 0 R] /ToUnicode {tu_id} 0 R {c2}").into_bytes());
        pfonts.get_mut(sl).unwrap().replace(PdfFont { fid, gids, advs });
    }
    let mut fdict = String::new();
    for (sl, pf_opt) in pfonts.iter().enumerate() {
        if let Some(pf) = pf_opt { fdict.push_str(&format!("/F{sl} {} 0 R ", pf.fid)); }
    }
    let (mut page_ids, mm2pt) = (Vec::new(), 72.0 / 25.4_f32);
    for sh in sheets {
        let (pw, ph) = (sh.geom.width_mm * mm2pt, sh.geom.height_mm * mm2pt);
        let (mut cs, mut xobjs, mut img_n) = (String::new(), String::new(), 0usize);
        for bx in &sh.boxes {
            match &bx.content {
                BoxContent::Text { text, bold, italic, font_pt, font_name, .. } => {
                    let sl = font_slot_index(font_name, *bold, *italic);
                    let Some(Some(pf)) = pfonts.get(sl) else { continue };
                    let (tx, ty) = (bx.x_mm * mm2pt, ph - (bx.y_mm * mm2pt + font_pt * 0.82));
                    let mut hex = String::from("<");
                    for c in text.chars() { hex.push_str(&format!("{:04X}", pf.gids.get(&c).unwrap_or(&0))); }
                    hex.push('>');
                    cs.push_str(&format!("BT /F{sl} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm {hex} Tj ET\n", font_pt, tx, ty));
                }
                BoxContent::Cell { text, borders, .. } => {
                    let (cx, cy, cw, ch) = (bx.x_mm * mm2pt, ph - (bx.y_mm + bx.h_mm) * mm2pt, bx.w_mm * mm2pt, bx.h_mm * mm2pt);
                    if *borders { cs.push_str(&format!("q 0.5 w {:.2} {:.2} {:.2} {:.2} re S Q\n", cx, cy, cw, ch)); }
                    if let Some(Some(pf)) = pfonts.first() {
                        let c_pt = 10.5_f32;
                        let max_line_pt = (cw - 8.0).max(16.0);
                        let mut lines: Vec<String> = Vec::new();
                        let mut cur = String::new();
                        let mut cur_w = 0.0_f32;
                        for word in text.split_whitespace() {
                            let ww: f32 = word.chars().map(|ch| {
                                let g = *pf.gids.get(&ch).unwrap_or(&0);
                                (*pf.advs.get(&g).unwrap_or(&500) as f32 / 1000.0) * c_pt
                            }).sum();
                            let sp_w = c_pt * 0.28;
                            if !cur.is_empty() && cur_w + sp_w + ww > max_line_pt {
                                lines.push(std::mem::take(&mut cur));
                                cur_w = 0.0;
                            }
                            if !cur.is_empty() { cur.push(' '); cur_w += sp_w; }
                            cur.push_str(word);
                            cur_w += ww;
                        }
                        if !cur.is_empty() { lines.push(cur); }
                        for (li, ln) in lines.iter().enumerate() {
                            let ly = cy + ch - 12.0 - li as f32 * (c_pt * 1.25);
                            if ly < cy + 2.0 { break; }
                            let mut hex = String::from("<");
                            for c in ln.chars() { hex.push_str(&format!("{:04X}", pf.gids.get(&c).unwrap_or(&0))); }
                            hex.push('>');
                            cs.push_str(&format!("BT /F0 {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm {hex} Tj ET\n", c_pt, cx + 4.0, ly));
                        }
                    }
                }
                BoxContent::Img { im, .. } => {
                    img_n += 1;
                    let has_alpha = im.rgba.chunks_exact(4).any(|px| px.get(3).copied().unwrap_or(255) < 250);
                    let im_id = if has_alpha {
                        let mut rgb_raw = Vec::with_capacity(im.width_px * im.height_px * 3);
                        let mut alpha_raw = Vec::with_capacity(im.width_px * im.height_px);
                        for px in im.rgba.chunks_exact(4) {
                            rgb_raw.push(px.first().copied().unwrap_or(0));
                            rgb_raw.push(px.get(1).copied().unwrap_or(0));
                            rgb_raw.push(px.get(2).copied().unwrap_or(0));
                            alpha_raw.push(px.get(3).copied().unwrap_or(255));
                        }
                        let mut alpha_st = lopdf::Stream::new(lopdf::Dictionary::new(), alpha_raw);
                        let _ = alpha_st.compress();
                        let alpha_bytes = alpha_st.content;
                        let smask_id = add_obj(&mut objs, {
                            let mut v = format!("{o2} /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} {c2}\nstream\n", im.width_px, im.height_px, alpha_bytes.len()).into_bytes();
                            v.extend_from_slice(&alpha_bytes);
                            v.extend_from_slice(b"\nendstream");
                            v
                        });
                        let mut rgb_st = lopdf::Stream::new(lopdf::Dictionary::new(), rgb_raw);
                        let _ = rgb_st.compress();
                        let rgb_bytes = rgb_st.content;
                        add_obj(&mut objs, {
                            let mut v = format!("{o2} /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {smask_id} 0 R /Filter /FlateDecode /Length {} {c2}\nstream\n", im.width_px, im.height_px, rgb_bytes.len()).into_bytes();
                            v.extend_from_slice(&rgb_bytes);
                            v.extend_from_slice(b"\nendstream");
                            v
                        })
                    } else {
                        let mut rgb = Vec::with_capacity(im.width_px * im.height_px * 3);
                        for px in im.rgba.chunks_exact(4) {
                            rgb.push(px.first().copied().unwrap_or(0));
                            rgb.push(px.get(1).copied().unwrap_or(0));
                            rgb.push(px.get(2).copied().unwrap_or(0));
                        }
                        let mut jpg = Vec::new();
                        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88);
                        let _ = enc.encode(&rgb, im.width_px as u32, im.height_px as u32, image::ExtendedColorType::Rgb8);
                        add_obj(&mut objs, {
                            let mut v = format!("{o2} /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} {c2}\nstream\n", im.width_px, im.height_px, jpg.len()).into_bytes();
                            v.extend_from_slice(&jpg);
                            v.extend_from_slice(b"\nendstream");
                            v
                        })
                    };
                    xobjs.push_str(&format!("/Im{img_n} {im_id} 0 R "));
                    let (ix, iy, iw, ih) = (bx.x_mm * mm2pt, ph - (bx.y_mm + bx.h_mm) * mm2pt, bx.w_mm * mm2pt, bx.h_mm * mm2pt);
                    cs.push_str(&format!("q {:.2} 0 0 {:.2} {:.2} {:.2} cm /Im{img_n} Do Q\n", iw, ih, ix, iy));
                }
            }
        }
        let cont_id = add_obj(&mut objs, {
            let mut v = format!("{o2} /Length {} {c2}\nstream\n", cs.len()).into_bytes();
            v.extend_from_slice(cs.as_bytes());
            v.extend_from_slice(b"\nendstream");
            v
        });
        let pg_id = add_obj(&mut objs, format!("{o2} /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources {o2} /Font {o2} {fdict}{c2} /XObject {o2} {xobjs}{c2} {c2} /Contents {cont_id} 0 R {c2}", pw, ph).into_bytes());
        page_ids.push(pg_id);
    }
    let kids: String = page_ids.iter().map(|id| format!("{id} 0 R ")).collect();
    if let Some(p_obj) = objs.get_mut(1) {
        *p_obj = format!("{o2} /Type /Pages /Kids [ {kids}] /Count {} {c2}", page_ids.len()).into_bytes();
    }
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![0usize];
    for (i, obj) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(obj);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offs.iter().skip(1) {
        pdf.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }
    pdf.extend_from_slice(format!("trailer\n{o2} /Size {} /Root 1 0 R {c2}\nstartxref\n{xref_pos}\n%%EOF", objs.len() + 1).as_bytes());
    std::fs::write(path, pdf).map_err(|e| e.to_string())
}
fn parse_ttf_cmap_hmtx(ttf: &[u8], chars: &BTreeMap<char, u16>) -> (BTreeMap<char, u16>, BTreeMap<u16, u16>) {
    let (mut gids, mut advs) = (BTreeMap::new(), BTreeMap::new());
    let u16be = |o: usize| -> u16 { if o + 2 <= ttf.len() { u16::from_be_bytes([ttf.get(o).copied().unwrap_or(0), ttf.get(o + 1).copied().unwrap_or(0)]) } else { 0 } };
    let u32be = |o: usize| -> u32 { if o + 4 <= ttf.len() { u32::from_be_bytes([ttf.get(o).copied().unwrap_or(0), ttf.get(o + 1).copied().unwrap_or(0), ttf.get(o + 2).copied().unwrap_or(0), ttf.get(o + 3).copied().unwrap_or(0)]) } else { 0 } };
    let ntab = u16be(4) as usize;
    let (mut cmap_off, mut hmtx_off, mut hhea_off, mut head_off) = (0usize, 0usize, 0usize, 0usize);
    for i in 0..ntab {
        let o = 12 + i * 16;
        if o + 16 > ttf.len() { break; }
        let (tag, toff) = (ttf.get(o..o + 4).unwrap_or(b""), u32be(o + 8) as usize);
        match tag { b"cmap" => cmap_off = toff, b"hmtx" => hmtx_off = toff, b"hhea" => hhea_off = toff, b"head" => head_off = toff, _ => {} }
    }
    let upem = if head_off > 0 { u16be(head_off + 18).max(1) as u32 } else { 1000 };
    let nhm = if hhea_off > 0 { u16be(hhea_off + 34) as usize } else { 0 };
    if cmap_off > 0 {
        let nsub = u16be(cmap_off + 2) as usize;
        for i in 0..nsub {
            let so = cmap_off + 4 + i * 8;
            let (pid, eid, sub) = (u16be(so), u16be(so + 2), cmap_off + u32be(so + 4) as usize);
            if ((pid == 3 && eid == 1) || pid == 0) && u16be(sub) == 4 {
                let segc = (u16be(sub + 6) / 2) as usize;
                let (end_o, start_o, delta_o, range_o) = (sub + 14, sub + 14 + segc * 2 + 2, sub + 14 + segc * 4 + 2, sub + 14 + segc * 6 + 2);
                for (&ch, _) in chars {
                    if (ch as u32) > 0xFFFF { continue; }
                    let c16 = ch as u16;
                    for s in 0..segc {
                        let (ec, sc) = (u16be(end_o + s * 2), u16be(start_o + s * 2));
                        if c16 >= sc && c16 <= ec {
                            let ro = u16be(range_o + s * 2);
                            let g = if ro == 0 { c16.wrapping_add(u16be(delta_o + s * 2)) } else {
                                let raw = u16be(range_o + s * 2 + ro as usize + (c16 - sc) as usize * 2);
                                if raw == 0 { 0 } else { raw.wrapping_add(u16be(delta_o + s * 2)) }
                            };
                            gids.insert(ch, g);
                            break;
                        }
                    }
                }
                break;
            }
        }
    }
    if hmtx_off > 0 && nhm > 0 {
        let last_aw = u16be(hmtx_off + (nhm - 1) * 4);
        for &g in gids.values() {
            let raw_aw = if (g as usize) < nhm { u16be(hmtx_off + g as usize * 4) } else { last_aw };
            advs.insert(g, ((raw_aw as u32 * 1000) / upem) as u16);
        }
    }
    (gids, advs)
}
fn decode_adobe_glyph(name: &str) -> Option<char> {
    let n = name.trim_start_matches('/');
    match n {
        "space" => Some(' '), "exclam" => Some('!'), "quotedbl" => Some('"'), "numbersign" => Some('#'),
        "dollar" => Some('$'), "percent" => Some('%'), "ampersand" => Some('&'), "quotesingle" => Some('\''),
        "parenleft" => Some('('), "parenright" => Some(')'), "asterisk" => Some('*'), "plus" => Some('+'),
        "comma" => Some(','), "hyphen" | "minus" => Some('-'), "period" => Some('.'), "slash" => Some('/'),
        "zero" => Some('0'), "one" => Some('1'), "two" => Some('2'), "three" => Some('3'), "four" => Some('4'),
        "five" => Some('5'), "six" => Some('6'), "seven" => Some('7'), "eight" => Some('8'), "nine" => Some('9'),
        "colon" => Some(':'), "semicolon" => Some(';'), "less" => Some('<'), "equal" => Some('='), "greater" => Some('>'),
        "question" => Some('?'), "at" => Some('@'), "bracketleft" => Some('['), "backslash" => Some('\\'), "bracketright" => Some(']'),
        "underscore" => Some('_'), "braceleft" => Some('{'), "bar" => Some('|'), "braceright" => Some('}'),
        "endash" => Some('–'), "emdash" => Some('—'), "guillemotleft" => Some('«'), "guillemotright" => Some('»'),
        "afii61352" | "numero" => Some('№'),
        "afii10017" => Some('А'), "afii10018" => Some('Б'), "afii10019" => Some('В'), "afii10020" => Some('Г'),
        "afii10021" => Some('Д'), "afii10022" => Some('Е'), "afii10023" => Some('Ё'), "afii10024" => Some('Ж'),
        "afii10025" => Some('З'), "afii10026" => Some('И'), "afii10027" => Some('Й'), "afii10028" => Some('К'),
        "afii10029" => Some('Л'), "afii10030" => Some('М'), "afii10031" => Some('Н'), "afii10032" => Some('О'),
        "afii10033" => Some('П'), "afii10034" => Some('Р'), "afii10035" => Some('С'), "afii10036" => Some('Т'),
        "afii10037" => Some('У'), "afii10038" => Some('Ф'), "afii10039" => Some('Х'), "afii10040" => Some('Ц'),
        "afii10041" => Some('Ч'), "afii10042" => Some('Ш'), "afii10043" => Some('Щ'), "afii10044" => Some('Ъ'),
        "afii10045" => Some('Ы'), "afii10046" => Some('Ь'), "afii10047" => Some('Э'), "afii10048" => Some('Ю'),
        "afii10049" => Some('Я'),
        "afii10065" => Some('а'), "afii10066" => Some('б'), "afii10067" => Some('в'), "afii10068" => Some('г'),
        "afii10069" => Some('д'), "afii10070" => Some('е'), "afii10071" => Some('ё'), "afii10072" => Some('ж'),
        "afii10073" => Some('з'), "afii10074" => Some('и'), "afii10075" => Some('й'), "afii10076" => Some('к'),
        "afii10077" => Some('л'), "afii10078" => Some('м'), "afii10079" => Some('н'), "afii10080" => Some('о'),
        "afii10081" => Some('п'), "afii10082" => Some('р'), "afii10083" => Some('с'), "afii10084" => Some('т'),
        "afii10085" => Some('у'), "afii10086" => Some('ф'), "afii10087" => Some('х'), "afii10088" => Some('ц'),
        "afii10089" => Some('ч'), "afii10090" => Some('ш'), "afii10091" => Some('щ'), "afii10092" => Some('ъ'),
        "afii10093" => Some('ы'), "afii10094" => Some('ь'), "afii10095" => Some('э'), "afii10096" => Some('ю'),
        "afii10097" => Some('я'),
        _ => {
            if n.len() == 1 {
                n.chars().next()
            } else if let Some(hex) = n.strip_prefix("uni") {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else {
                None
            }
        }
    }
}
#[derive(Clone, Default)]
struct FontCMap {
    map2: BTreeMap<u16, String>,
    map1: BTreeMap<u8, String>,
    diffs: BTreeMap<u8, char>,
    is_two_byte: bool,
}

fn parse_hex_u16(tok: &str) -> Option<(usize, u16)> {
    let clean = tok.trim().trim_start_matches('<').trim_end_matches('>');
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let val = u16::from_str_radix(clean.get(..clean.len().min(4)).unwrap_or(clean), 16).ok()?;
    Some((clean.len(), val))
}

fn hex_to_string(tok: &str) -> String {
    let clean: String = tok.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mut out = String::new();
    let mut i = 0;
    while i + 4 <= clean.len() {
        if let Ok(v) = u16::from_str_radix(&clean[i..i + 4], 16) {
            if let Some(ch) = char::from_u32(v as u32) {
                out.push(ch);
            }
        }
        i += 4;
    }
    if out.is_empty() && clean.len() == 2 {
        if let Ok(v) = u8::from_str_radix(&clean, 16) {
            out.push(v as char);
        }
    }
    out
}

fn tokenize_cmap(s: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '<' {
            let start = i;
            while i < chars.len() && chars[i] != '>' { i += 1; }
            if i < chars.len() { i += 1; }
            toks.push(chars[start..i].iter().collect());
        } else if c == '[' || c == ']' {
            toks.push(c.to_string());
            i += 1;
        } else {
            i += 1;
        }
    }
    toks
}
fn parse_tounicode_cmap(data: &[u8], fcm: &mut FontCMap) {
    let s = String::from_utf8_lossy(data);
    let mut pos = 0usize;
    while let Some(bi) = s.get(pos..).and_then(|sub| sub.find("beginbfchar")) {
        let start = pos + bi + 11;
        let Some(ei) = s.get(start..).and_then(|sub| sub.find("endbfchar")) else { break };
        let toks = tokenize_cmap(s.get(start..start + ei).unwrap_or(""));
        for pair in toks.chunks_exact(2) {
            if let Some((klen, k)) = parse_hex_u16(&pair[0]) {
                let dst = hex_to_string(&pair[1]);
                if !dst.is_empty() {
                    if klen <= 2 { fcm.map1.insert(k as u8, dst); } else { fcm.is_two_byte = true; fcm.map2.insert(k, dst); }
                }
            }
        }
        pos = start + ei + 9;
    }
    pos = 0;
    while let Some(bi) = s.get(pos..).and_then(|sub| sub.find("beginbfrange")) {
        let start = pos + bi + 12;
        let Some(ei) = s.get(start..).and_then(|sub| sub.find("endbfrange")) else { break };
        let toks = tokenize_cmap(s.get(start..start + ei).unwrap_or(""));
        let mut idx = 0usize;
        while idx + 2 < toks.len() {
            let Some((klen, a)) = parse_hex_u16(&toks[idx]) else { idx += 1; continue; };
            let Some((_, b)) = parse_hex_u16(&toks[idx + 1]) else { idx += 1; continue; };
            if toks[idx + 2] == "[" {
                idx += 3;
                let mut cur = a;
                while idx < toks.len() && toks[idx] != "]" {
                    if cur <= b {
                        let dst = hex_to_string(&toks[idx]);
                        if !dst.is_empty() {
                            if klen <= 2 { fcm.map1.insert(cur as u8, dst); } else { fcm.is_two_byte = true; fcm.map2.insert(cur, dst); }
                        }
                        cur = cur.saturating_add(1);
                    }
                    idx += 1;
                }
                if idx < toks.len() && toks[idx] == "]" { idx += 1; }
            } else {
                if let Some((_, mut dst_u)) = parse_hex_u16(&toks[idx + 2]) {
                    for k in a..=b.min(a.saturating_add(1024)) {
                        if let Some(ch) = char::from_u32(dst_u as u32) {
                            if klen <= 2 { fcm.map1.insert(k as u8, ch.to_string()); } else { fcm.is_two_byte = true; fcm.map2.insert(k, ch.to_string()); }
                        }
                        dst_u = dst_u.saturating_add(1);
                    }
                }
                idx += 3;
            }
        }
        pos = start + ei + 10;
    }
}
fn build_font_cmaps(pdf: &lopdf::Document, res_dict: &lopdf::Dictionary, out: &mut BTreeMap<Vec<u8>, FontCMap>) {
    let Ok(fobj) = res_dict.get(b"Font") else { return };
    let fdict = match fobj {
        lopdf::Object::Dictionary(d) => d.clone(),
        lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned().unwrap_or_default(),
        _ => return,
    };
    for (fname, fval) in fdict.iter() {
        let fd = match fval {
            lopdf::Object::Dictionary(d) => d.clone(),
            lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned().unwrap_or_default(),
            _ => continue,
        };
        let mut fcm = FontCMap::default();
        if let Ok(sub) = fd.get(b"Subtype").and_then(|o| o.as_name()) {
            if sub == b"Type0" { fcm.is_two_byte = true; }
        }
        if let Ok(enc_obj) = fd.get(b"Encoding") {
            let enc_d = match enc_obj {
                lopdf::Object::Dictionary(d) => Some(d.clone()),
                lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned().ok(),
                _ => None,
            };
            if let Some(ed) = enc_d {
                if let Ok(lopdf::Object::Array(arr)) = ed.get(b"Differences") {
                    let mut code = 0u8;
                    for item in arr {
                        match item {
                            lopdf::Object::Integer(n) => code = (*n).clamp(0, 255) as u8,
                            lopdf::Object::Name(nm) => {
                                if let Some(ch) = decode_adobe_glyph(&String::from_utf8_lossy(nm)) { fcm.diffs.insert(code, ch); }
                                code = code.wrapping_add(1);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let mut tu_obj = fd.get(b"ToUnicode").ok().cloned();
        if tu_obj.is_none() {
            if let Ok(lopdf::Object::Array(desc_arr)) = fd.get(b"DescendantFonts") {
                if let Some(first) = desc_arr.first() {
                    let dfd = match first {
                        lopdf::Object::Dictionary(d) => Some(d.clone()),
                        lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned().ok(),
                        _ => None,
                    };
                    if let Some(dd) = dfd { tu_obj = dd.get(b"ToUnicode").ok().cloned(); }
                }
            }
        }
        if let Some(tu) = tu_obj {
            let st_opt = match tu {
                lopdf::Object::Reference(id) => pdf.get_object(id).ok().and_then(|o| o.as_stream().ok()).cloned(),
                lopdf::Object::Stream(s) => Some(s),
                _ => None,
            };
            if let Some(st) = st_opt {
                if let Ok(dec) = st.decompressed_content() { parse_tounicode_cmap(&dec, &mut fcm); } else { parse_tounicode_cmap(&st.content, &mut fcm); }
            }
        }
        out.insert(fname.clone(), fcm);
    }
}
fn decode_pdf_glyphs(bytes: &[u8], fcm: Option<&FontCMap>) -> String {
    if let Some(cm) = fcm {
        if cm.is_two_byte {
            if cm.map2.is_empty() || bytes.len() < 2 { return String::new(); }
            let mut s = String::new();
            for pair in bytes.chunks_exact(2) {
                let k = u16::from_be_bytes([pair[0], pair[1]]);
                if let Some(mapped) = cm.map2.get(&k) { s.push_str(mapped); }
            }
            return s;
        }
        if !cm.map1.is_empty() || !cm.diffs.is_empty() {
            let mut s = String::new();
            for &b in bytes {
                if let Some(mapped) = cm.map1.get(&b) { s.push_str(mapped); }
                else if let Some(&ch) = cm.diffs.get(&b) { s.push(ch); }
                else if b >= 0x20 && b < 0x7F { s.push(b as char); }
                else { s.push_str(&crate::io_guard::decode_text_smart(&[b])); }
            }
            return s;
        }
    }
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 4 {
        let u16s: Vec<u16> = bytes.get(2..).unwrap_or(&[]).chunks_exact(2)
            .map(|c| u16::from_be_bytes([c.first().copied().unwrap_or(0), c.get(1).copied().unwrap_or(0)]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    crate::io_guard::decode_text_smart(bytes)
}

fn mat_mul(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}
fn eval_pdf_stream(
    pdf: &lopdf::Document, raw_stream: &[u8], res_dict: &lopdf::Dictionary,
    ctm_init: [f32; 6], pw_pt: f32, ph_pt: f32, pg_idx: usize,
    frags: &mut Vec<(f32, f32, f32, String)>, imgs: &mut Vec<DocBlock>,
    xray: &mut crate::model::XrayReport, depth: usize,
) {
    if depth > 6 { return; }
    let mut fcmaps = BTreeMap::new();
    build_font_cmaps(pdf, res_dict, &mut fcmaps);
    let Ok(content) = lopdf::content::Content::decode(raw_stream) else { return };
    let mut ctm = ctm_init;
    let mut ctm_stack: Vec<[f32; 6]> = Vec::new();
    let mut tm = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut cur_font: Vec<u8> = Vec::new();
    let mut raw_font_pt = 12.0_f32;
    let mut render_mode = 0i64;
    let num = |o: &lopdf::Object| -> f32 { match o { lopdf::Object::Real(v) => *v, lopdf::Object::Integer(v) => *v as f32, _ => 0.0 } };
    for op in &content.operations {
        match op.operator.as_str() {
            "q" => ctm_stack.push(ctm),
            "Q" => if let Some(prev) = ctm_stack.pop() { ctm = prev; },
            "cm" if op.operands.len() >= 6 => {
                let m = [num(op.operands.first().unwrap()), num(op.operands.get(1).unwrap()), num(op.operands.get(2).unwrap()), num(op.operands.get(3).unwrap()), num(op.operands.get(4).unwrap()), num(op.operands.get(5).unwrap())];
                ctm = mat_mul(&m, &ctm);
            }
            "BT" => tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            "Tf" if op.operands.len() >= 2 => {
                if let Ok(nm) = op.operands.first().unwrap().as_name() { cur_font = nm.to_vec(); }
                raw_font_pt = num(op.operands.get(1).unwrap()).abs().max(0.5);
            }
            "Tr" if !op.operands.is_empty() => { if let lopdf::Object::Integer(m) = op.operands.first().unwrap() { render_mode = *m; } }
            "Tm" if op.operands.len() >= 6 => {
                tm = [num(op.operands.first().unwrap()), num(op.operands.get(1).unwrap()), num(op.operands.get(2).unwrap()), num(op.operands.get(3).unwrap()), num(op.operands.get(4).unwrap()), num(op.operands.get(5).unwrap())];
            }
            "Td" | "TD" if op.operands.len() >= 2 => {
                let (dx, dy) = (num(op.operands.first().unwrap()), num(op.operands.get(1).unwrap()));
                tm = mat_mul(&[1.0, 0.0, 0.0, 1.0, dx, dy], &tm);
            }
            "T*" => tm = mat_mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -raw_font_pt * 1.2], &tm),
            "Tj" | "TJ" | "'" | "\"" => {
                if op.operator == "'" || op.operator == "\"" { tm = mat_mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -raw_font_pt * 1.2], &tm); }
                let fcm = fcmaps.get(&cur_font);
                let mut txt = String::new();
                for arg in &op.operands {
                    match arg {
                        lopdf::Object::String(b, _) => txt.push_str(&decode_pdf_glyphs(b, fcm)),
                        lopdf::Object::Array(arr) => {
                            for item in arr {
                                match item {
                                    lopdf::Object::String(b, _) => txt.push_str(&decode_pdf_glyphs(b, fcm)),
                                    lopdf::Object::Real(kern) if *kern < -120.0 => txt.push(' '),
                                    lopdf::Object::Integer(kern) if *kern < -120 => txt.push(' '),
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if !txt.is_empty() {
                    let full_m = mat_mul(&tm, &ctm);
                    let (gx, gy) = (full_m[4], full_m[5]);
                    let scale_y = (full_m[2] * full_m[2] + full_m[3] * full_m[3]).sqrt();
                    let eff_pt = (raw_font_pt * scale_y).max(1.0);
                    let off_page = gx < -25.0 || gx > pw_pt + 25.0 || gy < -25.0 || gy > ph_pt + 25.0;
                    if render_mode == 3 || eff_pt < 2.0 || off_page {
                        if !txt.trim().is_empty() { xray.hidden_text_runs += 1; }
                    } else {
                        frags.push((gx, gy, eff_pt.clamp(6.0, 72.0), txt));
                    }
                }
            }
            "Do" if !op.operands.is_empty() => {
                let Ok(xname) = op.operands.first().unwrap().as_name() else { continue };
                let Ok(xdict) = res_dict.get(b"XObject").and_then(|o| match o {
                    lopdf::Object::Dictionary(d) => Ok(d.clone()),
                    lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned(),
                    _ => Err(lopdf::Error::Type),
                }) else { continue };
                let Ok(xobj) = xdict.get(xname) else { continue };
                let st_owned;
                let st = match xobj { lopdf::Object::Reference(id) => match pdf.get_object(*id).and_then(|o| o.as_stream()) { Ok(s) => s, Err(_) => continue }, lopdf::Object::Stream(s) => { st_owned = s.clone(); &st_owned }, _ => continue };
                let sub = st.dict.get(b"Subtype").and_then(|o| o.as_name()).unwrap_or(b"");
                if sub == b"Form" {
                    let mut f_ctm = ctm;
                    if let Ok(lopdf::Object::Array(m_arr)) = st.dict.get(b"Matrix") {
                        if m_arr.len() >= 6 {
                            let fm = [num(m_arr.first().unwrap()), num(m_arr.get(1).unwrap()), num(m_arr.get(2).unwrap()), num(m_arr.get(3).unwrap()), num(m_arr.get(4).unwrap()), num(m_arr.get(5).unwrap())];
                            f_ctm = mat_mul(&fm, &ctm);
                        }
                    }
                    let form_res = st.dict.get(b"Resources").and_then(|o| match o {
                        lopdf::Object::Dictionary(d) => Ok(d.clone()),
                        lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned(),
                        _ => Err(lopdf::Error::Type),
                    }).unwrap_or_else(|_| res_dict.clone());
                    if let Ok(dec) = st.decompressed_content() {
                        eval_pdf_stream(pdf, &dec, &form_res, f_ctm, pw_pt, ph_pt, pg_idx, frags, imgs, xray, depth + 1);
                    }
                } else if sub == b"Image" {
                    let w = st.dict.get(b"Width").and_then(|o| o.as_i64()).unwrap_or(0) as usize;
                    let h = st.dict.get(b"Height").and_then(|o| o.as_i64()).unwrap_or(0) as usize;
                    let bpc = st.dict.get(b"BitsPerComponent").and_then(|o| o.as_i64()).unwrap_or(8);
                    let filt = match st.dict.get(b"Filter") {
                        Ok(lopdf::Object::Name(n)) => n.as_slice(),
                        Ok(lopdf::Object::Array(a)) => a.first().and_then(|o| o.as_name().ok()).unwrap_or(b""),
                        _ => b"",
                    };
                    let mm = 25.4 / 72.0_f32;
                    let (w_mm, h_mm) = ((ctm[0].abs() * mm).clamp(8.0, 210.0), (ctm[3].abs() * mm).clamp(8.0, 297.0));
                    let (x_mm, y_mm) = ((ctm[4] * mm).clamp(0.0, 200.0), ((ph_pt - ctm[5] - ctm[3].abs()) * mm).clamp(0.0, 280.0));
                    if filt == b"DCTDecode" {
                        if let Some(DocBlock::Img(mut im)) = crate::io_mtk::decode_zip_image(&st.content, x_mm, y_mm, 210.0) {
                            im.page = pg_idx; im.w_mm = w_mm; im.h_mm = h_mm;
                            imgs.push(DocBlock::Img(im));
                        }
                    } else if w > 0 && h > 0 && bpc == 8 {
                        let raw_cow = if filt.is_empty() { Ok(std::borrow::Cow::Borrowed(st.content.as_slice())) } else { st.decompressed_content().map(std::borrow::Cow::Owned) };
                        if let Ok(raw) = raw_cow {
                            let mut rgba = Vec::with_capacity(w * h * 4);
                            if raw.len() >= w * h * 3 {
                                for c in raw.chunks_exact(3).take(w * h) { rgba.extend_from_slice(&[c[0], c[1], c[2], 255]); }
                            } else if raw.len() >= w * h {
                                for &g in raw.iter().take(w * h) { rgba.extend_from_slice(&[g, g, g, 255]); }
                            }
                            if rgba.len() == w * h * 4 {
                                imgs.push(DocBlock::Img(ImageBlock {
                                    id: next_image_id(), width_px: w, height_px: h,
                                    w_mm, h_mm, rgba: Arc::new(rgba.clone()), orig_rgba: Arc::new(rgba), page: pg_idx, x_mm, y_mm,
                                    is_stamp: false, brightness: 0.0, contrast: 1.0, opacity: 1.0, tint_blue: false,
                                }));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
pub fn open_pdf_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let mut pdf = lopdf::Document::load_mem(bytes).map_err(|e| format!("PDF повреждён: {e}"))?;
    if pdf.is_encrypted() { let _ = pdf.decrypt(""); }
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "PDF".into();
    doc.show_layer_tint = true;
    doc.blocks.clear();

    if let Ok(cat) = pdf.trailer.get(b"Root").and_then(|o| match o {
        lopdf::Object::Reference(id) => pdf.get_dictionary(*id),
        lopdf::Object::Dictionary(d) => Ok(d),
        _ => Err(lopdf::Error::Type),
    }) {
        if cat.has(b"OpenAction") || cat.has(b"AA") || cat.has(b"JavaScript") {
            doc.xray.pdf_scripts_or_embeds += 1;
            doc.xray.notes.push("В PDF обнаружено автодействие или сценарий (OpenAction/JavaScript)".into());
        }
        if let Ok(names) = cat.get(b"Names").and_then(|o| match o {
            lopdf::Object::Reference(id) => pdf.get_dictionary(*id),
            lopdf::Object::Dictionary(d) => Ok(d),
            _ => Err(lopdf::Error::Type),
        }) {
            if names.has(b"JavaScript") { doc.xray.pdf_scripts_or_embeds += 1; }
            if names.has(b"EmbeddedFiles") {
                doc.xray.pdf_scripts_or_embeds += 1;
                doc.xray.notes.push("В PDF обнаружены встроенные файлы (EmbeddedFiles)".into());
            }
        }
    }
    if let Ok(lopdf::Object::Reference(iid)) = pdf.trailer.get(b"Info") {
        if let Ok(info) = pdf.get_dictionary(*iid) {
            let gstr = |k: &[u8]| info.get(k).ok().and_then(|o| o.as_str().ok()).map(crate::io_guard::decode_text_smart).unwrap_or_default();
            doc.xray.author = gstr(b"Author");
            doc.xray.company = gstr(b"Company");
            doc.xray.generator_app = gstr(b"Producer");
            if doc.xray.generator_app.is_empty() { doc.xray.generator_app = gstr(b"Creator"); }
        }
    }
    let mut imgs = Vec::new();
    let pages = pdf.get_pages();
    for (pg_idx, (_, &pid)) in pages.iter().enumerate() {
        let Ok(pdict) = pdf.get_dictionary(pid).cloned() else { continue };
        let (mut pw_pt, mut ph_pt) = (595.28_f32, 841.89_f32);
        if let Ok(lopdf::Object::Array(mb)) = pdict.get(b"MediaBox") {
            if mb.len() >= 4 {
                let gf = |i: usize| match mb.get(i) { Some(lopdf::Object::Real(v)) => *v, Some(lopdf::Object::Integer(v)) => *v as f32, _ => 0.0 };
                pw_pt = (gf(2) - gf(0)).abs().max(100.0);
                ph_pt = (gf(3) - gf(1)).abs().max(100.0);
            }
        }
        if pg_idx == 0 {
            doc.geom.width_mm = (pw_pt * 25.4 / 72.0).clamp(50.0, 600.0);
            doc.geom.height_mm = (ph_pt * 25.4 / 72.0).clamp(50.0, 600.0);
        } else if (pw_pt > ph_pt) != (doc.geom.width_mm > doc.geom.height_mm) {
            doc.landscape_pages.push(pg_idx);
        }
        let res_dict = pdict.get(b"Resources").and_then(|o| match o {
            lopdf::Object::Dictionary(d) => Ok(d.clone()),
            lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned(),
            _ => Err(lopdf::Error::Type),
        }).unwrap_or_default();
        let Ok(raw) = pdf.get_page_content(pid) else { continue };
        let mut frags: Vec<(f32, f32, f32, String)> = Vec::new();
        eval_pdf_stream(&pdf, &raw, &res_dict, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], pw_pt, ph_pt, pg_idx, &mut frags, &mut imgs, &mut doc.xray, 0);
        frags.sort_by(|a, b| {
            if (a.1 - b.1).abs() > 4.0 { b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal) }
            else { a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal) }
        });
        let (mut cur_line, mut last_y, mut last_x, mut line_pt) = (String::new(), f32::NAN, 0.0_f32, 12.0_f32);
        for (x, y, pt, txt) in frags {
            if last_y.is_nan() || (y - last_y).abs() > 4.0 {
                if !cur_line.trim().is_empty() {
                    doc.blocks.push(DocBlock::Para(crate::model::Paragraph {
                        runs: vec![crate::model::TextRun { text: std::mem::take(&mut cur_line), bold: false, italic: false, font_size_pt: line_pt, font_name: "PT Astra Serif".into() }],
                        align: crate::model::TextAlign::Left, role: crate::model::BlockRole::Body, first_line_mm: 0.0,
                    }));
                }
                cur_line.clear();
                line_pt = pt;
            } else if x - last_x > pt * 0.25 && !cur_line.ends_with(' ') && !txt.starts_with(' ') {
                cur_line.push(' ');
            }
            cur_line.push_str(&txt);
            last_y = y;
            last_x = x + txt.chars().count() as f32 * pt * 0.45;
        }
        if !cur_line.trim().is_empty() {
            doc.blocks.push(DocBlock::Para(crate::model::Paragraph {
                runs: vec![crate::model::TextRun { text: cur_line, bold: false, italic: false, font_size_pt: line_pt, font_name: "PT Astra Serif".into() }],
                align: crate::model::TextAlign::Left, role: crate::model::BlockRole::Body, first_line_mm: 0.0,
            }));
        }
    }
    doc.blocks.extend(imgs);
    doc.ensure_text_cursor();
    Ok(doc)
}
