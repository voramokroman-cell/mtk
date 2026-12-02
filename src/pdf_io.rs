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
    frags: &mut Vec<(f32, f32, f32, bool, bool, String)>, imgs: &mut Vec<DocBlock>,
    lines_out: &mut Vec<crate::model::PdfLine>, xray: &mut crate::model::XrayReport, depth: usize,
) {
    if depth > 6 { return; }
    let mut fcmaps = BTreeMap::new();
    build_font_cmaps(pdf, res_dict, &mut fcmaps);
    // Извлекаем все Inline Images (q ... cm BI ... ID ... EI Q) с их точными координатами из cm
    let mut pos = 0usize;
    while pos + 6 < raw_stream.len() {
        let is_bi = raw_stream[pos] == b'B' && raw_stream.get(pos + 1) == Some(&b'I')
            && (pos == 0 || raw_stream[pos - 1].is_ascii_whitespace())
            && raw_stream.get(pos + 2).is_some_and(|b| b.is_ascii_whitespace());
        if !is_bi { pos += 1; continue; }
        // Ищем последний оператор cm перед BI в пределах 160 байт
        let lookback = &raw_stream[pos.saturating_sub(160)..pos];
        let lb_str = String::from_utf8_lossy(lookback);
        let lb_toks: Vec<&str> = lb_str.split_whitespace().collect();
        let mut bx_m = ctm_init;
        if let Some(cm_i) = lb_toks.iter().rposition(|&t| t == "cm") {
            if cm_i >= 6 {
                let m = [
                    lb_toks[cm_i - 6].parse::<f32>().unwrap_or(1.0),
                    lb_toks[cm_i - 5].parse::<f32>().unwrap_or(0.0),
                    lb_toks[cm_i - 4].parse::<f32>().unwrap_or(0.0),
                    lb_toks[cm_i - 3].parse::<f32>().unwrap_or(1.0),
                    lb_toks[cm_i - 2].parse::<f32>().unwrap_or(0.0),
                    lb_toks[cm_i - 1].parse::<f32>().unwrap_or(0.0),
                ];
                bx_m = mat_mul(&m, &ctm_init);
            }
        }
        let d_start = pos + 3;
        let mut id_p = None;
        for p in d_start..raw_stream.len().saturating_sub(3) {
            if raw_stream[p] == b'I' && raw_stream[p + 1] == b'D'
                && raw_stream[p - 1].is_ascii_whitespace() && raw_stream[p + 2].is_ascii_whitespace()
            { id_p = Some(p); break; }
        }
        let Some(idp) = id_p else { break };
        let hdr = String::from_utf8_lossy(&raw_stream[d_start..idp]);
        let toks: Vec<&str> = hdr.split_whitespace().collect();
        let (mut iw, mut ih, mut bpc, mut flate, mut dct, mut imask) = (0usize, 0usize, 8i64, false, false, false);
        let mut ti = 0;
        while ti + 1 < toks.len() {
            match toks[ti] {
                "/W" | "/Width" => { iw = toks[ti + 1].parse().unwrap_or(0); ti += 2; }
                "/H" | "/Height" => { ih = toks[ti + 1].parse().unwrap_or(0); ti += 2; }
                "/BPC" | "/BitsPerComponent" => { bpc = toks[ti + 1].parse().unwrap_or(8); ti += 2; }
                "/IM" | "/ImageMask" => { imask = toks[ti + 1] == "true"; ti += 2; }
                "/F" | "/Filter" => {
                    if toks[ti + 1].contains("Fl") { flate = true; }
                    if toks[ti + 1].contains("DCT") { dct = true; }
                    ti += 2;
                }
                _ => { ti += 1; }
            }
        }
        let data_start = idp + 3;
        let mut ei_p = None;
        for p in data_start..raw_stream.len().saturating_sub(2) {
            if raw_stream[p] == b'E' && raw_stream[p + 1] == b'I'
                && raw_stream[p - 1].is_ascii_whitespace()
                && (p + 2 == raw_stream.len() || raw_stream[p + 2].is_ascii_whitespace())
            { ei_p = Some(p); break; }
        }
        let Some(eip) = ei_p else { break };
        let bytes = &raw_stream[data_start..eip.saturating_sub(1)];
        if iw > 0 && ih > 0 && !bytes.is_empty() {
            let mm = 25.4 / 72.0_f32;
            let w_mm = (bx_m[0].hypot(bx_m[1]).abs() * mm).clamp(4.0, 210.0);
            let h_mm = (bx_m[2].hypot(bx_m[3]).abs() * mm).clamp(2.0, 297.0);
            let x_mm = (bx_m[4].min(bx_m[4] + bx_m[0]) * mm).clamp(0.0, 205.0);
            let y_mm = ((ph_pt - bx_m[5].max(bx_m[5] + bx_m[3])) * mm).clamp(0.0, 290.0);
            if dct {
                if let Some(DocBlock::Img(mut im)) = crate::io_mtk::decode_zip_image(bytes, x_mm, y_mm, 210.0) {
                    im.page = pg_idx; im.w_mm = w_mm; im.h_mm = h_mm; im.is_stamp = true;
                    imgs.push(DocBlock::Img(im));
                }
            } else {
                let raw = if flate {
                    lopdf::Stream::new(lopdf::Dictionary::new(), bytes.to_vec()).decompressed_content().unwrap_or_else(|_| bytes.to_vec())
                } else { bytes.to_vec() };
                let mut rgba = Vec::with_capacity(iw * ih * 4);
                if (bpc == 1 || imask) && raw.len() >= ((iw + 7) / 8) * ih {
                    let rb = (iw + 7) / 8;
                    for py in 0..ih { for px in 0..iw {
                        let bit = (raw[py * rb + px / 8] >> (7 - (px % 8))) & 1;
                        rgba.extend_from_slice(if bit == 0 { &[18, 18, 18, 255] } else { &[255, 255, 255, 0] });
                    } }
                } else if raw.len() >= iw * ih * 3 {
                    for c in raw.chunks_exact(3).take(iw * ih) {
                        if c[0] > 238 && c[1] > 238 && c[2] > 238 { rgba.extend_from_slice(&[255, 255, 255, 0]); } else { let dk = |v: u8| -> u8 { ((v as f32 / 255.0).powf(1.85) * 255.0).round().clamp(0.0, 255.0) as u8 }; rgba.extend_from_slice(&[dk(c[0]), dk(c[1]), dk(c[2]), 255]); }
                    }
                } else if raw.len() >= iw * ih {
                    for &g in raw.iter().take(iw * ih) {
                        rgba.extend_from_slice(&[g, g, g, if g > 235 { 0 } else { 255 }]);
                    }
                }
                if rgba.len() == iw * ih * 4 {
                    imgs.push(DocBlock::Img(ImageBlock {
                        id: next_image_id(), width_px: iw, height_px: ih, w_mm, h_mm,
                        rgba: Arc::new(rgba.clone()), orig_rgba: Arc::new(rgba),
                        page: pg_idx, x_mm, y_mm, is_stamp: true,
                        brightness: 0.0, contrast: 1.0, opacity: 1.0, tint_blue: false,
                    }));
                }
            }
        }
        pos = eip + 2;
    }

    let Ok(content) = lopdf::content::Content::decode(raw_stream) else { return };
    let mut ctm = ctm_init;
    let mut ctm_stack: Vec<[f32; 6]> = Vec::new();
    let mut tm = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut cur_font: Vec<u8> = Vec::new();
    let mut raw_font_pt = 12.0_f32;
    let mut render_mode = 0i64;
    let mut stroke_blue = false;
    let mut color_stack: Vec<bool> = Vec::new();
    let mut path_cur = (0.0_f32, 0.0_f32);
    let mut path_start = (0.0_f32, 0.0_f32);
    let mut pending_segs: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mm_pt = 25.4 / 72.0_f32;
    let xform = |x: f32, y: f32, m: &[f32; 6]| -> (f32, f32) {
        let m0 = *m.first().unwrap_or(&1.0); let m1 = *m.get(1).unwrap_or(&0.0);
        let m2 = *m.get(2).unwrap_or(&0.0); let m3 = *m.get(3).unwrap_or(&1.0);
        let m4 = *m.get(4).unwrap_or(&0.0); let m5 = *m.get(5).unwrap_or(&0.0);
        ((x * m0 + y * m2 + m4) * mm_pt, (ph_pt - (x * m1 + y * m3 + m5)) * mm_pt)
    };
    let num = |o: &lopdf::Object| -> f32 { match o { lopdf::Object::Real(v) => *v, lopdf::Object::Integer(v) => *v as f32, _ => 0.0 } };
    for op in &content.operations {
        match op.operator.as_str() {
            "q" => { ctm_stack.push(ctm); color_stack.push(stroke_blue); },
            "Q" => { if let Some(prev) = ctm_stack.pop() { ctm = prev; } if let Some(sb) = color_stack.pop() { stroke_blue = sb; } },
            "RG" | "rg" if op.operands.len() >= 3 => {
                let (r, g, b) = (num(&op.operands[0]), num(&op.operands[1]), num(&op.operands[2]));
                stroke_blue = b > r + 0.15 && b > g + 0.15;
            }
            "G" | "g" | "K" | "k" => { stroke_blue = false; }
            "m" if op.operands.len() >= 2 => { path_cur = (num(&op.operands[0]), num(&op.operands[1])); path_start = path_cur; }
            "l" if op.operands.len() >= 2 => { let p = (num(&op.operands[0]), num(&op.operands[1])); pending_segs.push((path_cur.0, path_cur.1, p.0, p.1)); path_cur = p; }
            "h" => { pending_segs.push((path_cur.0, path_cur.1, path_start.0, path_start.1)); path_cur = path_start; }
            "re" if op.operands.len() >= 4 => {
                let (rx, ry, rw, rh) = (num(&op.operands[0]), num(&op.operands[1]), num(&op.operands[2]), num(&op.operands[3]));
                pending_segs.extend([(rx, ry, rx + rw, ry), (rx + rw, ry, rx + rw, ry + rh), (rx + rw, ry + rh, rx, ry + rh), (rx, ry + rh, rx, ry)]);
            }
            "S" | "s" | "B" | "b" | "B*" | "b*" => {
                for (x0, y0, x1, y1) in pending_segs.drain(..) {
                    let ((ax, ay), (bx, by)) = (xform(x0, y0, &ctm), xform(x1, y1, &ctm));
                    let len = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
                    if len > 1.0 && len < 350.0 { lines_out.push(crate::model::PdfLine { page: pg_idx, x0_mm: ax, y0_mm: ay, x1_mm: bx, y1_mm: by, is_blue: stroke_blue }); }
                }
            }
            "f" | "F" | "f*" => {
                for (x0, y0, x1, y1) in pending_segs.drain(..) {
                    let ((ax, ay), (bx, by)) = (xform(x0, y0, &ctm), xform(x1, y1, &ctm));
                    let len = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
                    if len > 0.05 && len < 350.0 { lines_out.push(crate::model::PdfLine { page: pg_idx, x0_mm: ax, y0_mm: ay, x1_mm: bx, y1_mm: by, is_blue: stroke_blue }); }
                }
            }
            "n" => { pending_segs.clear(); },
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
                        let (mut fb, mut fi) = (false, false); if let Ok(fd) = res_dict.get(b"Font").and_then(|o| pdf.dereference(o)).and_then(|(_, o)| o.as_dict()).and_then(|d| d.get(&cur_font)).and_then(|o| pdf.dereference(o)).and_then(|(_, o)| o.as_dict()) { let mut names = Vec::new(); if let Ok(bf) = fd.get(b"BaseFont").and_then(|o| o.as_name()) { names.push(String::from_utf8_lossy(bf).to_lowercase()); } if let Ok(did) = fd.get(b"FontDescriptor").and_then(|o| o.as_reference()) { if let Ok(desc) = pdf.get_dictionary(did) { if let Ok(fnm) = desc.get(b"FontName").and_then(|o| o.as_name()) { names.push(String::from_utf8_lossy(fnm).to_lowercase()); } if desc.get(b"FontWeight").and_then(|o| o.as_i64()).is_ok_and(|w| w >= 600) { fb = true; } if desc.get(b"ItalicAngle").and_then(|o| o.as_f32()).is_ok_and(|a| a.abs() > 1.0) { fi = true; } } } for nm in names { if nm.contains("bold") || nm.contains("bd") || nm.contains("heavy") || nm.contains("black") { fb = true; } if nm.contains("italic") || nm.contains("ital") || nm.contains("oblique") { fi = true; } } } frags.push((gx, gy, eff_pt.clamp(6.0, 72.0), fb, fi, txt));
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
                let sub = st.dict.get(b"Subtype").and_then(|o| o.as_name()).unwrap_or(b""); eprintln!("XOBJ pg={pg_idx} sub={} dict={:?} ctm={:?}", String::from_utf8_lossy(sub), st.dict, ctm); eprintln!("XOBJ pg={pg_idx} sub={} dict={:?} ctm={:?}", String::from_utf8_lossy(sub), st.dict, ctm); eprintln!("XOBJ pg={pg_idx} sub={} dict={:?} ctm={:?}", String::from_utf8_lossy(sub), st.dict, ctm);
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
                        eval_pdf_stream(pdf, &dec, &form_res, f_ctm, pw_pt, ph_pt, pg_idx, frags, imgs, lines_out, xray, depth + 1);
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
                    let w_mm = (ctm[0].hypot(ctm[1]).abs() * mm).clamp(3.0, 210.0);
                    let h_mm = (ctm[2].hypot(ctm[3]).abs() * mm).clamp(2.0, 297.0);
                    let x_mm = (ctm[4].min(ctm[4] + ctm[0]) * mm).clamp(0.0, 205.0);
                    let y_mm = ((ph_pt - ctm[5].max(ctm[5] + ctm[3])) * mm).clamp(0.0, 290.0);
                    if filt == b"DCTDecode" {
                        if let Some(DocBlock::Img(mut im)) = crate::io_mtk::decode_zip_image(&st.content, x_mm, y_mm, 210.0) {
                            im.page = pg_idx; im.w_mm = w_mm; im.h_mm = h_mm; im.is_stamp = true;
                            imgs.push(DocBlock::Img(im));
                        }
                    } else if w > 0 && h > 0 {
                        let raw_res = if filt.is_empty() { Ok(st.content.clone()) } else { st.decompressed_content() };
                        let raw_res = raw_res.or_else(|_| { lopdf::Stream::new(lopdf::Dictionary::from_iter(vec![(b"Filter".to_vec(), lopdf::Object::Name(b"FlateDecode".to_vec()))]), st.content.clone()).decompressed_content() }); if let Ok(mut raw) = raw_res {
                            let mut pal: Option<Vec<[u8; 3]>> = None;
                            if let Ok(cs) = st.dict.get(b"ColorSpace") {
                                let cso = match cs { lopdf::Object::Reference(id) => pdf.get_object(*id).ok().cloned(), other => Some(other.clone()) };
                                if let Some(lopdf::Object::Array(arr)) = cso {
                                    if arr.first().and_then(|o| o.as_name().ok()) == Some(b"Indexed") && arr.len() >= 4 {
                                        let lut = match &arr[3] {
                                            lopdf::Object::String(b, _) => Some(b.clone()),
                                            lopdf::Object::Reference(id) => pdf.get_object(*id).ok().and_then(|o| o.as_stream().ok()).and_then(|s| s.decompressed_content().ok()),
                                            lopdf::Object::Stream(s) => s.decompressed_content().ok(),
                                            _ => None,
                                        };
                                        if let Some(l) = lut { pal = Some(l.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect()); }
                                    }
                                }
                            }
                            let ch = if pal.is_some() { 1 } else if raw.len() >= w * h * 4 { 4 } else if raw.len() >= w * h * 3 { 3 } else { 1 };
                            let rb = if bpc == 1 { (w + 7) / 8 } else { w * ch };
                            if raw.len() == (rb + 1) * h {
                                let (mut unfilt, mut prev) = (Vec::with_capacity(rb * h), vec![0u8; rb]);
                                for r in 0..h {
                                    let ft = raw[r * (rb + 1)];
                                    let mut cur = raw[r * (rb + 1) + 1..(r + 1) * (rb + 1)].to_vec();
                                    match ft {
                                        1 => { for i in ch..rb { cur[i] = cur[i].wrapping_add(cur[i - ch]); } }
                                        2 => { for i in 0..rb { cur[i] = cur[i].wrapping_add(prev[i]); } }
                                        3 => { for i in 0..rb { let a = if i >= ch { cur[i - ch] as u16 } else { 0 }; cur[i] = cur[i].wrapping_add(((a + prev[i] as u16) / 2) as u8); } } 4 => { for i in 0..rb { let a = if i >= ch { cur[i - ch] as i32 } else { 0 }; let b = prev[i] as i32; let c = if i >= ch { prev[i - ch] as i32 } else { 0 }; let p = a + b - c; let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs()); let pr = if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }; cur[i] = cur[i].wrapping_add(pr as u8); } }
                                        _ => {}
                                    }
                                    unfilt.extend_from_slice(&cur); prev = cur;
                                }
                                raw = unfilt;
                            }
                            let mut rgba = Vec::with_capacity(w * h * 4);
                            if bpc == 1 && raw.len() >= ((w + 7) / 8) * h {
                                let r1 = (w + 7) / 8;
                                for py in 0..h { for px in 0..w {
                                    let bit = (raw[py * r1 + px / 8] >> (7 - (px % 8))) & 1;
                                    rgba.extend_from_slice(if bit == 0 { &[15, 15, 15, 255] } else { &[255, 255, 255, 0] });
                                } }
                            } else if let Some(p) = pal {
                                for &ix in raw.iter().take(w * h) {
                                    let rgb = p.get(ix as usize).copied().unwrap_or([255, 255, 255]);
                                    rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], if rgb[0] > 235 && rgb[1] > 235 && rgb[2] > 235 { 0 } else { 255 }]);
                                }
                            } else if raw.len() >= w * h * 4 {
                                for c in raw.chunks_exact(4).take(w * h) {
                                    let (r, g, b) = (255u8.saturating_sub(c[0]).saturating_sub(c[3]), 255u8.saturating_sub(c[1]).saturating_sub(c[3]), 255u8.saturating_sub(c[2]).saturating_sub(c[3]));
                                    rgba.extend_from_slice(&[r, g, b, if r > 235 && g > 235 && b > 235 { 0 } else { 255 }]);
                                }
                            } else if raw.len() >= w * h * 3 {
                                for c in raw.chunks_exact(3).take(w * h) {
                                    if c[0] > 238 && c[1] > 238 && c[2] > 238 { rgba.extend_from_slice(&[255, 255, 255, 0]); } else { let dk = |v: u8| -> u8 { ((v as f32 / 255.0).powf(1.85) * 255.0).round().clamp(0.0, 255.0) as u8 }; rgba.extend_from_slice(&[dk(c[0]), dk(c[1]), dk(c[2]), 255]); }
                                }
                            } else if raw.len() >= w * h {
                                for &g in raw.iter().take(w * h) {
                                    rgba.extend_from_slice(&[g, g, g, if g > 235 { 0 } else { 255 }]);
                                }
                            }
                            if rgba.len() == w * h * 4 {
                                imgs.push(DocBlock::Img(ImageBlock {
                                    id: next_image_id(), width_px: w, height_px: h, w_mm, h_mm,
                                    rgba: Arc::new(rgba.clone()), orig_rgba: Arc::new(rgba),
                                    page: pg_idx, x_mm, y_mm, is_stamp: true,
                                    brightness: 0.0, contrast: 1.0, opacity: 1.0, tint_blue: false,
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
    doc.show_layer_tint = false;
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
        let mut res_dict = lopdf::Dictionary::new();
        let mut cur_node = Some(pdict.clone());
        let mut chain = Vec::new();
        for _ in 0..8 {
            let Some(nd) = cur_node else { break };
            if let Ok(ro) = nd.get(b"Resources") {
                if let Some(d) = match ro {
                    lopdf::Object::Dictionary(d) => Some(d.clone()),
                    lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned().ok(),
                    _ => None,
                } { chain.push(d); }
            }
            cur_node = nd.get(b"Parent").ok().and_then(|o| o.as_reference().ok()).and_then(|id| pdf.get_dictionary(id).cloned().ok());
        }
        for d in chain.into_iter().rev() {
            for (k, v) in d.iter() { res_dict.set(k.clone(), v.clone()); }
        }
        let Ok(raw) = pdf.get_page_content(pid) else { continue };
        let mut frags: Vec<(f32, f32, f32, bool, bool, String)> = Vec::new();
        eval_pdf_stream(&pdf, &raw, &res_dict, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], pw_pt, ph_pt, pg_idx, &mut frags, &mut imgs, &mut doc.pdf_lines, &mut doc.xray, 0);
        if let Ok(annots_obj) = pdict.get(b"Annots") {
            let ann_arr = match annots_obj {
                lopdf::Object::Array(a) => a.clone(),
                lopdf::Object::Reference(id) => pdf.get_object(*id).ok().and_then(|o| o.as_array().ok()).cloned().unwrap_or_default(),
                _ => Vec::new(),
            };
            for a_item in ann_arr {
                let ad = match a_item {
                    lopdf::Object::Dictionary(d) => Some(d),
                    lopdf::Object::Reference(id) => pdf.get_dictionary(id).ok().cloned(),
                    _ => None,
                };
                let Some(ad) = ad else { continue };
                let rect_arr = ad.get(b"Rect").ok().and_then(|o| o.as_array().ok()).cloned().unwrap_or_default();
                let gf = |i: usize| match rect_arr.get(i) { Some(lopdf::Object::Real(v)) => *v, Some(lopdf::Object::Integer(v)) => *v as f32, _ => 0.0 };
                let (rx0, ry0) = (gf(0), gf(1));
                let ap_d = ad.get(b"AP").ok().and_then(|o| match o {
                    lopdf::Object::Dictionary(d) => Some(d.clone()),
                    lopdf::Object::Reference(id) => pdf.get_dictionary(*id).ok().cloned(),
                    _ => None,
                });
                let Some(ap_d) = ap_d else { continue };
                let n_st = ap_d.get(b"N").ok().and_then(|o| match o {
                    lopdf::Object::Stream(s) => Some(s.clone()),
                    lopdf::Object::Reference(id) => pdf.get_object(*id).ok().and_then(|obj| obj.as_stream().ok()).cloned(),
                    _ => None,
                });
                if let Some(st) = n_st {
                    let a_res = st.dict.get(b"Resources").and_then(|o| match o {
                        lopdf::Object::Dictionary(d) => Ok(d.clone()),
                        lopdf::Object::Reference(id) => pdf.get_dictionary(*id).cloned(),
                        _ => Err(lopdf::Error::Type),
                    }).unwrap_or_else(|_| res_dict.clone());
                    if let Ok(dec) = st.decompressed_content() {
                        eval_pdf_stream(&pdf, &dec, &a_res, [1.0, 0.0, 0.0, 1.0, rx0, ry0], pw_pt, ph_pt, pg_idx, &mut frags, &mut imgs, &mut doc.pdf_lines, &mut doc.xray, 1);
                    }
                }
            }
        }
        let mm = 25.4 / 72.0_f32;
        frags.retain(|f| !f.5.trim().is_empty());
        frags.sort_by(|a, b| {
            if (a.1 - b.1).abs() > 3.0 { b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal) }
            else { a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal) }
        });
        if !frags.is_empty() && pg_idx == 0 {
            doc.geom.margin_left_mm = 12.0;
            doc.geom.margin_top_mm = 12.0;
            doc.geom.margin_right_mm = 12.0;
            doc.geom.margin_bottom_mm = 12.0;
        }

        // 2. Группируем фрагменты по строкам Y с точными координатами (без искажения кегля и агрессивной склейки)
        let mut lines: Vec<(f32, Vec<(f32, f32, bool, bool, String)>)> = Vec::new();
        for (x, y, pt, b, it, s) in frags {
            if let Some((ly, items)) = lines.last_mut() {
                if (y - *ly).abs() < 2.8 {
                    items.push((x, pt, b, it, s));
                    continue;
                }
            }
            lines.push((y, vec![(x, pt, b, it, s)]));
        }

        let mut seen_at: std::collections::HashSet<(i32, i32, String)> = std::collections::HashSet::new();
        for (y, mut items) in lines {
            if y < 12.0 || y > ph_pt - 12.0 { continue; }
            items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let y_mm = ((ph_pt - y) * mm).clamp(4.0, (ph_pt * mm - 6.0).max(10.0));

            // Разбиваем строку на независимые колонки при горизонтальном разрыве > 28 pt
            let mut cols: Vec<Vec<(f32, f32, bool, bool, String)>> = Vec::new();
            let mut cur_col: Vec<(f32, f32, bool, bool, String)> = Vec::new();
            let mut prev_end_x = 0.0_f32;
            for item in items {
                let est_w = item.4.chars().count() as f32 * item.1 * (if item.2 { 0.46 } else { 0.41 });
                if !cur_col.is_empty() && (item.0 - prev_end_x) > 28.0 {
                    cols.push(std::mem::take(&mut cur_col));
                }
                prev_end_x = item.0 + est_w;
                cur_col.push(item);
            }
            if !cur_col.is_empty() {
                cols.push(cur_col);
            }

            for col_items in cols {
                let first_x = col_items.first().map(|i| i.0).unwrap_or(0.0);
                let max_pt = col_items.iter().map(|i| i.1).fold(7.0_f32, f32::max);
                let left_mm = (first_x * mm).clamp(4.0, (pw_pt * mm - 12.0).max(8.0));
                let bl_mul = if y_mm < 62.0 { 1.04 } else { 0.85 };
                let top_mm = (y_mm - max_pt * 0.352778 * bl_mul).max(4.0);

                let mut runs: Vec<crate::model::TextRun> = Vec::new();
                let mut last_end = first_x;
                for (idx, (ix, ipt, ib, iit, is)) in col_items.into_iter().enumerate() {
                    let mut piece = is;
                    let gap = ix - last_end;
                    if idx > 0 && gap > ipt * 0.08 && !piece.starts_with(' ') && !runs.last().is_some_and(|r| r.text.ends_with(' ')) {
                        piece.insert(0, ' ');
                    }
                    last_end = ix + piece.chars().count() as f32 * ipt * (if ib { 0.46 } else { 0.40 });
                    let sz = ipt.clamp(6.5, 22.0);
                    if let Some(last_r) = runs.last_mut() {
                        if last_r.bold == ib && last_r.italic == iit && (last_r.font_size_pt - sz).abs() < 0.25 {
                            last_r.text.push_str(&piece);
                            continue;
                        }
                    }
                    runs.push(crate::model::TextRun {
                        text: piece,
                        bold: ib,
                        italic: iit,
                        font_size_pt: sz,
                        font_name: "PT Astra Serif".into(),
                    });
                }

                let full_txt: String = runs.iter().map(|r| r.text.as_str()).collect();
                let trimmed = full_txt.trim();
                let is_ep_text = top_mm > 210.0 && top_mm < 268.0 && (
                    trimmed.contains("ДОКУМЕНТ ПОДПИСАН")
                    || trimmed.contains("ЭЛЕКТРОННОЙ ПОДПИСЬЮ")
                    || trimmed.starts_with("Сертификат")
                    || trimmed.starts_with("Владелец")
                    || trimmed.starts_with("Действителен")
                );
                if trimmed.is_empty() || (trimmed.starts_with("Формат:") && top_mm < 150.0) || is_ep_text {
                    continue;
                }
                if !seen_at.insert(((y / 3.0).round() as i32, (first_x / 10.0).round() as i32, trimmed.to_string())) {
                    continue;
                }

                let right_mm = last_end * mm;
                let auto_align = if top_mm > 62.0 && left_mm < 55.0 && trimmed.chars().count() > 82 {
                    crate::model::TextAlign::Justify
                } else {
                    crate::model::TextAlign::Left
                };

                doc.blocks.push(DocBlock::Para(crate::model::Paragraph {
                    runs,
                    align: auto_align,
                    role: crate::model::BlockRole::Body,
                    first_line_mm: 0.0,
                    left_indent_mm: 0.0,
                    pos_mm: Some((left_mm, top_mm)),
                }));
            }
        }
    }
    let mut max_right_mm = 0.0_f32;
    for b in &doc.blocks {
        if let DocBlock::Para(p) = b {
            if let Some((px, _)) = p.pos_mm {
                let w: f32 = p.runs.iter().map(|r| r.text.chars().count() as f32 * r.font_size_pt * 0.3528 * 0.44).sum();
                if px + w < doc.geom.width_mm - 8.0 {
                    max_right_mm = max_right_mm.max(px + w);
                }
            }
        }
    }
    if max_right_mm > doc.geom.width_mm * 0.6 {
        doc.geom.margin_right_mm = (doc.geom.width_mm - max_right_mm).clamp(10.0, 35.0);
    }
    // Делаем белый фон прозрачным для извлечённых растровых элементов PDF (штрихкод, герб) и помечаем как печати
    for b in &mut imgs {
        if let DocBlock::Img(im) = b {
            im.is_stamp = true;
            let mut rgba = (*im.rgba).clone();
            for px in rgba.chunks_exact_mut(4) {
                if px[0] > 232 && px[1] > 232 && px[2] > 232 {
                    px[3] = 0;
                }
            }
            im.rgba = Arc::new(rgba.clone());
            im.orig_rgba = Arc::new(rgba);
        }
    }

    // Рендерим 3 векторных кластера (1: верхняя рамка/полосы, 2: рамка + текст печати ЭП, 3: нижняя полоса) в прозрачные печати
    let num_pages = pages.len();
    for pg in 0..num_pages {
        let mut clusters: [Vec<&crate::model::PdfLine>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for ln in &doc.pdf_lines {
            if ln.page != pg { continue; }
            let ym = (ln.y0_mm + ln.y1_mm) * 0.5;
            if ym < 62.0 {
                clusters[0].push(ln);
            } else if ym <= 268.0 && (ln.is_blue || ym > 212.0) {
                clusters[1].push(ln);
            } else if ym > 268.0 {
                clusters[2].push(ln);
            }
        }
        for (c_idx, cl) in clusters.into_iter().enumerate() {
            if cl.is_empty() { continue; }
            let mut min_x = f32::MAX;
            let mut min_y = f32::MAX;
            let mut max_x = 0.0_f32;
            let mut max_y = 0.0_f32;
            for ln in &cl {
                min_x = min_x.min(ln.x0_mm.min(ln.x1_mm));
                min_y = min_y.min(ln.y0_mm.min(ln.y1_mm));
                max_x = max_x.max(ln.x0_mm.max(ln.x1_mm));
                max_y = max_y.max(ln.y0_mm.max(ln.y1_mm));
            }
            let pad = 1.0_f32;
            min_x = (min_x - pad).max(0.0);
            min_y = (min_y - pad).max(0.0);
            let w_mm = (max_x + pad - min_x).max(2.0);
            let h_mm = (max_y + pad - min_y).max(1.5);
            let dpi_scale = 11.811_f32; // 300 DPI
            let w_px = ((w_mm * dpi_scale).ceil() as usize).clamp(4, 2600);
            let h_px = ((h_mm * dpi_scale).ceil() as usize).clamp(4, 3600);
            let mut rgba = vec![0u8; w_px * h_px * 4];

            let mut put_px = |px: i32, py: i32, col: [u8; 4]| {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let nx = px + dx;
                        let ny = py + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < w_px && (ny as usize) < h_px {
                            let off = (ny as usize * w_px + nx as usize) * 4;
                            rgba[off..off + 4].copy_from_slice(&col);
                        }
                    }
                }
            };

            for ln in &cl {
                let col = if ln.is_blue { [24, 72, 168, 255] } else { [25, 25, 25, 255] };
                let x0 = ((ln.x0_mm - min_x) * dpi_scale).round() as i32;
                let y0 = ((ln.y0_mm - min_y) * dpi_scale).round() as i32;
                let x1 = ((ln.x1_mm - min_x) * dpi_scale).round() as i32;
                let y1 = ((ln.y1_mm - min_y) * dpi_scale).round() as i32;
                let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
                for s in 0..=steps {
                    let t = s as f32 / steps as f32;
                    let px = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
                    let py = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
                    put_px(px, py, col);
                }
            }

            // Для кластера печати ЭП (c_idx == 1) впечатываем внутрь картинки стандартную подпись ЭП
            if c_idx == 1 && w_mm > 40.0 && h_mm > 12.0 {
                if let Ok(font) = ab_glyph::FontRef::try_from_slice(EMBEDDED_FONTS[0].bytes) {
                    use ab_glyph::{Font, ScaleFont};
                    let stamp_lines = [
                        (0.24, 0.22, 6.2, "ДОКУМЕНТ ПОДПИСАН ЭЛЕКТРОННОЙ ПОДПИСЬЮ"),
                        (0.06, 0.50, 5.2, "Сертификат: электронная подпись должностного лица ФССП"),
                        (0.06, 0.68, 5.2, "Владелец: Гайковская Светлана Валентиновна"),
                        (0.06, 0.86, 5.2, "Действителен: с 2025 по 2026"),
                    ];
                    let col = [24u8, 72, 168, 255];
                    for (rx, ry, pt, text) in stamp_lines {
                        let scale = ab_glyph::PxScale::from(pt * 0.352778 * dpi_scale * 1.35);
                        let sf = font.as_scaled(scale);
                        let mut pen_x = w_px as f32 * rx;
                        let baseline_y = h_px as f32 * ry + sf.ascent() * 0.5;
                        let mut prev_g: Option<ab_glyph::GlyphId> = None;
                        for ch in text.chars() {
                            let gid = font.glyph_id(ch);
                            if let Some(pgid) = prev_g { pen_x += sf.kern(pgid, gid); }
                            prev_g = Some(gid);
                            let g = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, baseline_y));
                            if let Some(og) = font.outline_glyph(g) {
                                let bounds = og.px_bounds();
                                og.draw(|gx, gy, cov| {
                                    if cov > 0.25 {
                                        let px = bounds.min.x as i32 + gx as i32;
                                        let py = bounds.min.y as i32 + gy as i32;
                                        if px >= 0 && py >= 0 && (px as usize) < w_px && (py as usize) < h_px {
                                            let off = (py as usize * w_px + px as usize) * 4;
                                            let a = (cov * 255.0).round() as u8;
                                            if a > rgba[off + 3] {
                                                rgba[off] = col[0]; rgba[off + 1] = col[1]; rgba[off + 2] = col[2]; rgba[off + 3] = a;
                                            }
                                        }
                                    }
                                });
                            }
                            pen_x += sf.h_advance(gid);
                        }
                    }
                }
            }

            doc.blocks.push(DocBlock::Img(ImageBlock {
                id: next_image_id(),
                width_px: w_px,
                height_px: h_px,
                w_mm,
                h_mm,
                rgba: Arc::new(rgba.clone()),
                orig_rgba: Arc::new(rgba),
                page: pg,
                x_mm: min_x,
                y_mm: min_y,
                is_stamp: true,
                brightness: 0.0,
                contrast: 1.0,
                opacity: 1.0,
                tint_blue: false,
            }));
        }
    }

    doc.blocks.extend(imgs);
    eprintln!("LINES TOTAL: {}", doc.pdf_lines.len()); for (i, l) in doc.pdf_lines.iter().take(40).enumerate() { eprintln!("  L{i}: pg={} ({:.1},{:.1})->({:.1},{:.1}) blue={}", l.page, l.x0_mm, l.y0_mm, l.x1_mm, l.y1_mm, l.is_blue); } doc.pdf_lines.clear();



    Ok(doc)
}
