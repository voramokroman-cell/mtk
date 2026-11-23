use crate::fonts::{font_slot_index, EMBEDDED_FONTS};
use crate::model::{DocBlock, DocumentState};
use crate::mtk_layout::{build_mtk_sheets, BoxContent};
use std::collections::BTreeMap;
use std::path::Path;

struct PdfFont {
    fid: usize,
    gids: BTreeMap<char, u16>,
    advs: BTreeMap<u16, u16>,
}

pub fn export_pdf(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let n_fonts = EMBEDDED_FONTS.len();
    let mut slot_chars: Vec<BTreeMap<char, u16>> = (0..n_fonts)
        .map(|_| {
            let mut m = BTreeMap::new();
            m.insert(' ', 0);
            m
        })
        .collect();
    let mut used = vec![false; n_fonts];
    used[0] = true;
    for b in &doc.blocks {
        if let DocBlock::Para(p) = b {
            for r in &p.runs {
                let sl = font_slot_index(&r.font_name, r.bold, r.italic);
                used[sl] = true;
                for c in r.text.chars() {
                    slot_chars[sl].entry(c).or_insert(0);
                }
            }
        }
    }
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let add_obj = |objs: &mut Vec<Vec<u8>>, data: Vec<u8>| -> usize {
        objs.push(data);
        objs.len()
    };
    let (o2, c2) = (concat!("<", "<"), concat!(">", ">"));
    add_obj(
        &mut objs,
        format!("{o2} /Type /Catalog /Pages 2 0 R {c2}").into_bytes(),
    );
    add_obj(&mut objs, Vec::new());

    let mut pfonts: Vec<Option<PdfFont>> = (0..n_fonts).map(|_| None).collect();
    for sl in 0..n_fonts {
        if !used[sl] {
            continue;
        }
        let ttf = EMBEDDED_FONTS[sl].bytes;
        let (gids, advs) = parse_ttf_cmap_hmtx(ttf, &slot_chars[sl]);
        let mut g2c: BTreeMap<u16, char> = BTreeMap::new();
        for (&ch, &g) in &gids {
            if g > 0 {
                g2c.entry(g).or_insert(ch);
            }
        }
        let mut w_arr = String::from("[ ");
        for &g in g2c.keys() {
            w_arr.push_str(&format!("{g} [{}] ", advs.get(&g).unwrap_or(&500)));
        }
        w_arr.push(']');
        let mut touni = format!("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo {o2} /Registry (Adobe) /Ordering (UCS) /Supplement 0 {c2} def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange ");
        let ents: Vec<(u16, char)> = g2c.into_iter().collect();
        for ch_blk in ents.chunks(100) {
            touni.push_str(&format!("{} beginbfchar ", ch_blk.len()));
            for &(g, ch) in ch_blk {
                touni.push_str(&format!("<{:04X}> <{:04X}> ", g, ch as u32));
            }
            touni.push_str("endbfchar ");
        }
        touni.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
        let fs_id = add_obj(&mut objs, {
            let mut v = format!(
                "{o2} /Length {} /Length1 {} {c2}\nstream\n",
                ttf.len(),
                ttf.len()
            )
            .into_bytes();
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
        pfonts[sl] = Some(PdfFont { fid, gids, advs });
    }
    let m_fn = |ch: char, pt: f32, bold: bool, italic: bool, fname: &str| -> f32 {
        let sl = font_slot_index(fname, bold, italic);
        let Some(pf) = &pfonts[sl] else {
            return pt * 0.352778 * 0.5;
        };
        let g = *pf.gids.get(&ch).unwrap_or(&0);
        let aw = *pf.advs.get(&g).unwrap_or(&500) as f32 / 1000.0;
        pt * 0.352778 * aw
    };
    let sheets = build_mtk_sheets(doc, &m_fn);
    let mut fdict = String::new();
    for (sl, pf_opt) in pfonts.iter().enumerate() {
        if let Some(pf) = pf_opt {
            fdict.push_str(&format!("/F{sl} {} 0 R ", pf.fid));
        }
    }
    let (mut page_ids, mm2pt) = (Vec::new(), 72.0 / 25.4_f32);
    for sh in &sheets {
        let (pw, ph) = (sh.geom.width_mm * mm2pt, sh.geom.height_mm * mm2pt);
        let (mut cs, mut xobjs, mut img_n) = (String::new(), String::new(), 0usize);
        for bx in &sh.boxes {
            match &bx.content {
                BoxContent::Text {
                    text,
                    bold,
                    italic,
                    font_pt,
                    font_name,
                    ..
                } => {
                    let sl = font_slot_index(font_name, *bold, *italic);
                    let Some(pf) = &pfonts[sl] else { continue };
                    let (tx, ty) = (bx.x_mm * mm2pt, ph - (bx.y_mm * mm2pt + font_pt * 0.82));
                    let mut hex = String::from("<");
                    for c in text.chars() {
                        hex.push_str(&format!("{:04X}", pf.gids.get(&c).unwrap_or(&0)));
                    }
                    hex.push('>');
                    cs.push_str(&format!(
                        "BT /F{sl} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm {hex} Tj ET\n",
                        font_pt, tx, ty
                    ));
                }
                BoxContent::Img { im, .. } => {
                    img_n += 1;
                    let mut rgb = Vec::with_capacity(im.width_px * im.height_px * 3);
                    for px in im.rgba.chunks_exact(4) {
                        let a = px[3] as u32;
                        rgb.push(((px[0] as u32 * a + 255 * (255 - a)) / 255) as u8);
                        rgb.push(((px[1] as u32 * a + 255 * (255 - a)) / 255) as u8);
                        rgb.push(((px[2] as u32 * a + 255 * (255 - a)) / 255) as u8);
                    }
                    let im_id = add_obj(&mut objs, {
                        let mut v = format!("{o2} /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} {c2}\nstream\n", im.width_px, im.height_px, rgb.len()).into_bytes();
                        v.extend_from_slice(&rgb);
                        v.extend_from_slice(b"\nendstream");
                        v
                    });
                    xobjs.push_str(&format!("/Im{img_n} {im_id} 0 R "));
                    let (ix, iy, iw, ih) = (
                        bx.x_mm * mm2pt,
                        ph - (bx.y_mm + bx.h_mm) * mm2pt,
                        bx.w_mm * mm2pt,
                        bx.h_mm * mm2pt,
                    );
                    cs.push_str(&format!(
                        "q {:.2} 0 0 {:.2} {:.2} {:.2} cm /Im{img_n} Do Q\n",
                        iw, ih, ix, iy
                    ));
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
    objs[1] = format!(
        "{o2} /Type /Pages /Kids [ {kids}] /Count {} {c2}",
        page_ids.len()
    )
    .into_bytes();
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
    pdf.extend_from_slice(
        format!(
            "trailer\n{o2} /Size {} /Root 1 0 R {c2}\nstartxref\n{xref_pos}\n%%EOF",
            objs.len() + 1
        )
        .as_bytes(),
    );
    std::fs::write(path, pdf).map_err(|e| e.to_string())
}
fn parse_ttf_cmap_hmtx(
    ttf: &[u8],
    chars: &BTreeMap<char, u16>,
) -> (BTreeMap<char, u16>, BTreeMap<u16, u16>) {
    let (mut gids, mut advs) = (BTreeMap::new(), BTreeMap::new());
    let u16be = |o: usize| -> u16 {
        if o + 2 <= ttf.len() {
            u16::from_be_bytes([ttf[o], ttf[o + 1]])
        } else {
            0
        }
    };
    let u32be = |o: usize| -> u32 {
        if o + 4 <= ttf.len() {
            u32::from_be_bytes([ttf[o], ttf[o + 1], ttf[o + 2], ttf[o + 3]])
        } else {
            0
        }
    };
    let ntab = u16be(4) as usize;
    let (mut cmap_off, mut hmtx_off, mut hhea_off, mut head_off) = (0usize, 0usize, 0usize, 0usize);
    for i in 0..ntab {
        let o = 12 + i * 16;
        if o + 16 > ttf.len() {
            break;
        }
        let (tag, toff) = (&ttf[o..o + 4], u32be(o + 8) as usize);
        match tag {
            b"cmap" => cmap_off = toff,
            b"hmtx" => hmtx_off = toff,
            b"hhea" => hhea_off = toff,
            b"head" => head_off = toff,
            _ => {}
        }
    }
    let (upem, nhm) = (
        u16be(head_off + 18).max(1) as u32,
        u16be(hhea_off + 34) as usize,
    );
    if cmap_off > 0 {
        let nsub = u16be(cmap_off + 2) as usize;
        for i in 0..nsub {
            let so = cmap_off + 4 + i * 8;
            let (pid, eid, sub) = (u16be(so), u16be(so + 2), cmap_off + u32be(so + 4) as usize);
            if ((pid == 3 && eid == 1) || pid == 0) && u16be(sub) == 4 {
                let segc = (u16be(sub + 6) / 2) as usize;
                let (end_o, start_o, delta_o, range_o) = (
                    sub + 14,
                    sub + 14 + segc * 2 + 2,
                    sub + 14 + segc * 4 + 2,
                    sub + 14 + segc * 6 + 2,
                );
                for (&ch, _) in chars {
                    if (ch as u32) > 0xFFFF {
                        continue;
                    }
                    let c16 = ch as u16;
                    for s in 0..segc {
                        let (ec, sc) = (u16be(end_o + s * 2), u16be(start_o + s * 2));
                        if c16 >= sc && c16 <= ec {
                            let ro = u16be(range_o + s * 2);
                            let g = if ro == 0 {
                                c16.wrapping_add(u16be(delta_o + s * 2))
                            } else {
                                let raw =
                                    u16be(range_o + s * 2 + ro as usize + (c16 - sc) as usize * 2);
                                if raw == 0 {
                                    0
                                } else {
                                    raw.wrapping_add(u16be(delta_o + s * 2))
                                }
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
            let raw_aw = if (g as usize) < nhm {
                u16be(hmtx_off + g as usize * 4)
            } else {
                last_aw
            };
            advs.insert(g, ((raw_aw as u32 * 1000) / upem) as u16);
        }
    }
    (gids, advs)
}
