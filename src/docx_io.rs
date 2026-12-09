use crate::i18n::Lang;
use crate::io_guard::{is_macro_entry, read_bounded, MAX_IMG_BYTES, MAX_XML_BYTES, MAX_ZIP_ENTRIES};
use crate::io_mtk::{decode_zip_image, encode_png};
use crate::model::{
    BlockRole, DocBlock, DocumentState, ImageLayer, PageGeometry, Paragraph, TableBlock, TextAlign,
    TextRun, XrayReport,
};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn extract_xml_tag(xml: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    if let Some(s) = xml.find(&open) {
        if let Some(gt) = xml.get(s..).and_then(|sub| sub.find('>')) {
            let bs = s + gt + 1;
            if let Some(e) = xml.get(bs..).and_then(|sub| sub.find(&close)) {
                return xml.get(bs..bs + e).unwrap_or("").trim().to_string();
            }
        }
    }
    String::new()
}
fn xml_bool(e: &BytesStart) -> bool {
    for a in e.attributes().flatten() {
        if a.key.as_ref().ends_with(b"val") {
            let v = String::from_utf8_lossy(&a.value);
            return v != "0" && !v.eq_ignore_ascii_case("false");
        }
    }
    true
}

fn scan_docx_metadata(zip: &mut ZipArchive<Cursor<&[u8]>>, budget: &mut u64, xray: &mut XrayReport, lang: Lang) {
    if let Ok(cf) = zip.by_name("docProps/core.xml") {
        if let Ok(cb) = read_bounded(cf, MAX_XML_BYTES, budget) {
            let s = String::from_utf8_lossy(&cb);
            xray.author = extract_xml_tag(&s, "dc:creator");
            let lm = extract_xml_tag(&s, "cp:lastModifiedBy");
            if !lm.is_empty() && lm != xray.author {
                let lbl = lang.pick("Last modified by", "Последний редактор");
                xray.notes.push(format!("{lbl}: {lm}"));
            }
        }
    }
    if let Ok(af) = zip.by_name("docProps/app.xml") {
        if let Ok(ab) = read_bounded(af, MAX_XML_BYTES, budget) {
            let s = String::from_utf8_lossy(&ab);
            xray.company = extract_xml_tag(&s, "Company");
            xray.generator_app = extract_xml_tag(&s, "Application");
        }
    }
    if let Ok(cmf) = zip.by_name("word/comments.xml") {
        if let Ok(cmb) = read_bounded(cmf, MAX_XML_BYTES, budget) {
            xray.comments_count = String::from_utf8_lossy(&cmb).matches("<w:comment ").count().max(1);
        }
    }
    if let Ok(rf) = zip.by_name("word/_rels/document.xml.rels") {
        if let Ok(rb) = read_bounded(rf, MAX_XML_BYTES, budget) {
            xray.external_links = String::from_utf8_lossy(&rb).matches("TargetMode=\"External\"").count();
        }
    }
}
pub fn open_docx_bytes(bytes: &[u8], lang: Lang) -> Result<DocumentState, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if zip.len() > MAX_ZIP_ENTRIES {
        return Err(lang
            .pick("ZIP bomb protection: too many entries in archive", "Защита от ZIP-бомб: слишком много файлов в архиве")
            .into());
    }
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "DOCX".into();
    let (mut budget, mut rid_bytes) = (0u64, HashMap::<String, Vec<u8>>::new());
    scan_docx_metadata(&mut zip, &mut budget, &mut doc.xray, lang);

    let mut rel_targets: Vec<(String, String)> = Vec::new();
    if let Ok(rf) = zip.by_name("word/_rels/document.xml.rels") {
        if let Ok(rb) = read_bounded(rf, MAX_XML_BYTES, &mut budget) {
            let rxml = String::from_utf8_lossy(&rb);
            let (mut rr, mut rbuf) = (Reader::from_str(&rxml), Vec::new());
            loop {
                match rr.read_event_into(&mut rbuf) {
                    Ok(Event::Empty(e)) if e.name().as_ref().ends_with(b"Relationship") => {
                        let (mut id, mut tgt) = (String::new(), String::new());
                        for a in e.attributes().flatten() {
                            if a.key.as_ref() == b"Id" { id = String::from_utf8_lossy(&a.value).into_owned(); }
                            if a.key.as_ref() == b"Target" { tgt = String::from_utf8_lossy(&a.value).into_owned(); }
                        }
                        if !id.is_empty() && !tgt.is_empty() { rel_targets.push((id, tgt)); }
                    }
                    Ok(Event::Eof) | Err(_) => break,
                    _ => {}
                }
                rbuf.clear();
            }
        }
    }
    for ix in 0..zip.len() {
        let nm = zip.by_index(ix).map(|f| f.name().to_string()).unwrap_or_default();
        if is_macro_entry(&nm) { doc.xray.stripped_macros += 1; continue; }
        if nm.contains("media/") {
            if let Ok(mf) = zip.by_index(ix) {
                if let Ok(mb) = read_bounded(mf, MAX_IMG_BYTES, &mut budget) {
                    for (rid, tgt) in &rel_targets {
                        if nm.ends_with(tgt.trim_start_matches('/')) { rid_bytes.insert(rid.clone(), mb.clone()); }
                    }
                }
            }
        }
    }
    let xb = read_bounded(zip.by_name("word/document.xml").map_err(|e| e.to_string())?, MAX_XML_BYTES, &mut budget)?;
    let xml = String::from_utf8_lossy(&xb);
    doc.blocks.clear();
    let (mut r, mut buf) = (Reader::from_str(&xml), Vec::new());
    r.config_mut().trim_text(false);
    let (mut in_p, mut in_r, mut in_t, mut in_pos_h, mut in_pos_v, mut run_hidden, mut in_del) = (false, false, false, false, false, false, false);
    let (mut pos_h_rel, mut pos_v_rel) = (String::from("page"), String::from("page"));
    let (mut runs, mut cur_txt, mut placed_imgs) = (Vec::new(), String::new(), Vec::new());
    let (mut bold, mut italic, mut pt, mut fname, mut orig_fname, mut run_col) = (false, false, 14.0_f32, String::from("PT Astra Serif"), None::<String>, None::<[u8; 3]>);
    let (mut align, mut first_line) = (TextAlign::Left, 0.0_f32);
    let (mut last_ox, mut last_oy, mut last_cx, mut last_cy) = (30.0_f32, 112.0_f32, 60.0_f32, 60.0_f32);
    let (mut img_behind, mut img_wrap_none, mut is_anchor) = (false, false, false);
    let (mut sect_idx, mut sect_paras) = (0usize, 0usize);
    let (mut in_tbl, mut in_tr, mut in_tc, mut tbl_borders) = (false, false, false, true);
    let (mut tbl_rows, mut cur_row, mut cur_cell, mut tbl_col_widths) = (Vec::new(), Vec::new(), String::new(), Vec::new());
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let loc = e.name().as_ref().split(|&b| b == b':').last().unwrap_or(b"").to_vec();
                match loc.as_slice() {
                    b"ins" => doc.xray.tracked_changes += 1, b"del" => { doc.xray.tracked_changes += 1; in_del = true; }
                    b"tbl" => { in_tbl = true; tbl_borders = true; tbl_rows.clear(); tbl_col_widths.clear(); }
                    b"tr" if in_tbl => { in_tr = true; cur_row.clear(); }
                    b"tc" if in_tr => { in_tc = true; cur_cell.clear(); }
                    b"p" => { in_p = true; runs.clear(); align = TextAlign::Left; first_line = 0.0; if in_tc && !cur_cell.is_empty() { cur_cell.push(' '); } }
                    b"r" => { in_r = true; bold = false; italic = false; run_hidden = false; pt = 14.0; fname = "PT Astra Serif".into(); orig_fname = None; run_col = None; cur_txt.clear(); }
                    b"t" | b"posOffset" => in_t = true,
                    b"anchor" => {
                        is_anchor = true; img_wrap_none = false; img_behind = false;
                        for a in e.attributes().flatten() {
                            if a.key.as_ref() == b"behindDoc" {
                                let v = String::from_utf8_lossy(&a.value);
                                img_behind = v == "1" || v.eq_ignore_ascii_case("true");
                            }
                        }
                    }
                    b"inline" => {
                        is_anchor = false; img_wrap_none = false; img_behind = false;
                        last_ox = doc.geom.margin_left_mm;
                        last_oy = (doc.geom.margin_top_mm + sect_paras as f32 * 7.2).clamp(15.0, 240.0);
                    }
                    b"positionH" => { in_pos_h = true; pos_h_rel = "page".into(); for a in e.attributes().flatten() { if a.key.as_ref() == b"relativeFrom" { pos_h_rel = String::from_utf8_lossy(&a.value).into_owned(); } } }
                    b"positionV" => { in_pos_v = true; pos_v_rel = "page".into(); for a in e.attributes().flatten() { if a.key.as_ref() == b"relativeFrom" { pos_v_rel = String::from_utf8_lossy(&a.value).into_owned(); } } }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let loc = e.name().as_ref().split(|&b| b == b':').last().unwrap_or(b"").to_vec();
                match loc.as_slice() {
                    b"wrapNone" => img_wrap_none = true,
                    b"vanish" if in_r => { run_hidden = xml_bool(&e); if run_hidden { doc.xray.hidden_text_runs += 1; } }
                    b"b" | b"bCs" if in_r => bold = xml_bool(&e),
                    b"i" | b"iCs" if in_r => italic = xml_bool(&e),
                    b"color" if in_r => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref().ends_with(b"val") {
                                let v = String::from_utf8_lossy(&a.value);
                                let hex = v.trim_start_matches('#');
                                if hex.len() == 6 && !hex.eq_ignore_ascii_case("auto") && hex != "000000" {
                                    if let (Ok(cr), Ok(cg), Ok(cb)) = (
                                        u8::from_str_radix(&hex[0..2], 16),
                                        u8::from_str_radix(&hex[2..4], 16),
                                        u8::from_str_radix(&hex[4..6], 16),
                                    ) {
                                        run_col = Some([cr, cg, cb]);
                                    }
                                }
                            }
                        }
                    }
                    b"top" | b"bottom" | b"left" | b"right" if in_tbl => { for a in e.attributes().flatten() { if a.key.as_ref().ends_with(b"val") && (a.value.as_ref() == b"none" || a.value.as_ref() == b"nil") { tbl_borders = false; } } }
                    b"gridCol" if in_tbl => { for a in e.attributes().flatten() { if a.key.as_ref().ends_with(b"w") { if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() { tbl_col_widths.push((v / 56.6929).clamp(15.0, 260.0)); } } } }
                    b"rFonts" if in_r => {
                        for a in e.attributes().flatten() {
                            let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b"");
                            if k == b"ascii" || k == b"hAnsi" || k == b"cs" {
                                let v = String::from_utf8_lossy(&a.value);
                                if !v.is_empty() && orig_fname.is_none() {
                                    orig_fname = Some(v.to_string());
                                }
                                if v.contains("Mono") || v.contains("Courier") { fname = "PT Mono".into(); }
                                else if v.contains("Sans") || v.contains("Arial") || v.contains("Calibri") { fname = "PT Astra Sans".into(); }
                            }
                        }
                    }
                    b"sz" if in_r => { for a in e.attributes().flatten() { if a.key.as_ref().ends_with(b"val") { if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() { pt = (v * 0.5).clamp(8.0, 72.0); } } } }
                    b"jc" if in_p => { for a in e.attributes().flatten() { if a.key.as_ref().ends_with(b"val") { align = match String::from_utf8_lossy(&a.value).as_ref() { "center" => TextAlign::Center, "right" => TextAlign::Right, "both" => TextAlign::Justify, _ => TextAlign::Left }; } } }
                    b"ind" if in_p => { for a in e.attributes().flatten() { if a.key.as_ref().ends_with(b"firstLine") { if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() { first_line = (v / 56.6929).clamp(0.0, 50.0); } } } }
                    b"pgSz" => {
                        let (mut sw, mut sh, mut is_land) = (0.0_f32, 0.0_f32, false);
                        for a in e.attributes().flatten() {
                            let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b"");
                            let vs = String::from_utf8_lossy(&a.value);
                            if k == b"w" { sw = vs.parse::<f32>().unwrap_or(0.0) / 56.6929; }
                            if k == b"h" { sh = vs.parse::<f32>().unwrap_or(0.0) / 56.6929; }
                            if k == b"orient" && vs == "landscape" { is_land = true; }
                        }
                        if sw > sh + 5.0 { is_land = true; }
                        if sect_idx == 0 {
                            if is_land && sw > 50.0 && sh > 50.0 { doc.geom.width_mm = sw.max(sh).clamp(50.0, 600.0); doc.geom.height_mm = sw.min(sh).clamp(50.0, 600.0); }
                            else if sw > 50.0 && sh > 50.0 { doc.geom.width_mm = sw.clamp(50.0, 600.0); doc.geom.height_mm = sh.clamp(50.0, 600.0); }
                        } else {
                            let base_land = doc.geom.width_mm > doc.geom.height_mm;
                            if is_land != base_land && !doc.landscape_pages.contains(&sect_idx) { doc.landscape_pages.push(sect_idx); }
                        }
                    }
                    b"pgMar" if sect_idx == 0 => { for a in e.attributes().flatten() { let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b""); if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() { let mm = (v / 56.6929).clamp(2.0, 150.0); match k { b"top" => doc.geom.margin_top_mm = mm, b"bottom" => doc.geom.margin_bottom_mm = mm, b"left" => doc.geom.margin_left_mm = mm, b"right" => doc.geom.margin_right_mm = mm, _ => {} } } } }
                    b"extent" => { for a in e.attributes().flatten() { let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b""); if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() { if k == b"cx" { last_cx = (v / 36000.0).clamp(10.0, 220.0); } if k == b"cy" { last_cy = (v / 36000.0).clamp(10.0, 280.0); } } } }
                    b"blip" => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref().ends_with(b"embed") {
                                let rid = String::from_utf8_lossy(&a.value).into_owned();
                                if let Some(mb) = rid_bytes.get(&rid) {
                                    if let Some(DocBlock::Img(mut im)) = decode_zip_image(mb, last_ox, last_oy, 180.0) {
                                        im.page = sect_idx;
                                        im.w_mm = last_cx;
                                        im.h_mm = last_cy;
                                        im.layer = if is_anchor && img_wrap_none {
                                            if img_behind { ImageLayer::Underlay } else { ImageLayer::OverlayStamp }
                                        } else {
                                            ImageLayer::InlineFlow
                                        };
                                        placed_imgs.push(DocBlock::Img(im));
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_t => {
                if let Ok(t) = e.unescape() {
                    if in_pos_h { if let Ok(v) = t.trim().parse::<f32>() { let mm = v / 36000.0; last_ox = (if pos_h_rel == "column" || pos_h_rel == "margin" { doc.geom.margin_left_mm + mm } else { mm }).clamp(0.0, 240.0); } }
                    else if in_pos_v { if let Ok(v) = t.trim().parse::<f32>() { let mm = v / 36000.0; last_oy = (if pos_v_rel == "paragraph" { doc.geom.margin_top_mm + sect_paras as f32 * 7.2 + mm } else { mm }).clamp(0.0, 270.0); } }
                    else if in_tc { if !run_hidden && !in_del { cur_cell.push_str(&t); } }
                    else if !run_hidden && !in_del { cur_txt.push_str(&t); }
                }
            }
            Ok(Event::End(e)) => {
                let loc = e.name().as_ref().split(|&b| b == b':').last().unwrap_or(b"").to_vec();
                match loc.as_slice() {
                    b"del" => in_del = false, b"posOffset" | b"t" => in_t = false,
                    b"positionH" => in_pos_h = false,
                    b"positionV" => in_pos_v = false,
                    b"r" => {
                        if !in_tc && !cur_txt.is_empty() {
                            runs.push(TextRun {
                                text: std::mem::take(&mut cur_txt),
                                bold,
                                italic,
                                font_size_pt: pt,
                                font_name: fname.clone(),
                                orig_font_name: orig_fname.clone(),
                                color: run_col,
                                hidden_layer: false,
                            });
                        }
                        in_r = false;
                    }
                    b"p" => {
                        if !in_tc {
                            if runs.is_empty() { runs.push(TextRun::default_plain(String::new())); }
                            let role = if align == TextAlign::Center && runs.iter().all(|x| x.bold) { BlockRole::Heading } else { BlockRole::Body };
                            doc.blocks.push(DocBlock::Para(Paragraph { runs: std::mem::take(&mut runs), first_line_mm: first_line, left_indent_mm: 0.0, pos_mm: None, page: 0, align, role }));
                            sect_paras += 1;
                        }
                        in_p = false;
                    }
                    b"sectPr" => { sect_idx += 1; sect_paras = 0; }
                    b"tc" if in_tc => { cur_row.push(std::mem::take(&mut cur_cell).trim().to_string()); in_tc = false; }
                    b"tr" if in_tr => { if !cur_row.is_empty() { tbl_rows.push(std::mem::take(&mut cur_row)); } in_tr = false; }
                    b"tbl" if in_tbl => {
                        if !tbl_rows.is_empty() {
                            let cols = tbl_rows.iter().map(|r| r.len()).max().unwrap_or(1);
                            if (!tbl_borders || tbl_rows.len() <= 2) && cols <= 2 {
                                for row in std::mem::take(&mut tbl_rows) {
                                    for cell in row {
                                        let t = cell.trim();
                                        if t.is_empty() { continue; }
                                        doc.blocks.push(DocBlock::Para(Paragraph {
                                            runs: vec![TextRun { font_size_pt: 10.5, ..TextRun::default_plain(t.to_string()) }],
                                            align: TextAlign::Left, role: BlockRole::Body,
                                            first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None, page: 0,
                                        }));
                                    }
                                }
                                tbl_col_widths.clear();
                                in_tbl = false;
                                continue;
                            }
                            if tbl_col_widths.len() != cols { let cw = (doc.geom.width_mm - doc.geom.margin_left_mm - doc.geom.margin_right_mm).max(60.0); tbl_col_widths = vec![cw / cols as f32; cols]; }
                            doc.blocks.push(DocBlock::Table(TableBlock { rows: std::mem::take(&mut tbl_rows), col_widths_mm: std::mem::take(&mut tbl_col_widths), borders: tbl_borders }));
                        }
                        in_tbl = false;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                doc.xray.notes.push(lang.pick(
                    "Warning: DOCX XML was truncated/damaged - recovered all readable content.",
                    "Внимание: структура XML повреждена - восстановлено всё уцелевшее содержимое.",
                ).into());
                break;
            }
            _ => {}
        }
        buf.clear();
    }
    doc.blocks.extend(placed_imgs);
    doc.ensure_text_cursor();
    Ok(doc)
}

fn para_to_docx_xml(p: &Paragraph, sect_xml: Option<&str>) -> String {
    let mut s = String::from("<w:p>");
    let has_ppr = p.align != TextAlign::Left || p.first_line_mm > 0.1 || sect_xml.is_some();
    if has_ppr {
        s.push_str("<w:pPr>");
        if p.align != TextAlign::Left {
            let al = match p.align { TextAlign::Center => "center", TextAlign::Right => "right", TextAlign::Justify => "both", _ => "left" };
            s.push_str(&format!("<w:jc w:val=\"{al}\"/>"));
        }
        if p.first_line_mm > 0.1 {
            s.push_str(&format!("<w:ind w:firstLine=\"{}\"/>", (p.first_line_mm * 56.6929).round() as i32));
        }
        if let Some(sx) = sect_xml { s.push_str(sx); }
        s.push_str("</w:pPr>");
    }
    for r in &p.runs {
        let sz = (r.font_size_pt * 2.0).round() as i32;
        let bt = if r.bold { "<w:b/>" } else { "" };
        let it = if r.italic { "<w:i/>" } else { "" };
        let col_tag = r.color.map(|[cr, cg, cb]| format!("<w:color w:val=\"{cr:02X}{cg:02X}{cb:02X}\"/>")).unwrap_or_default();
        let export_fn = r.orig_font_name.as_deref().unwrap_or(&r.font_name);
        let fnm = xml_esc(export_fn);
        let txt = xml_esc(&r.text);
        s.push_str(&format!("<w:r><w:rPr><w:rFonts w:ascii=\"{fnm}\" w:hAnsi=\"{fnm}\" w:cs=\"{fnm}\"/>{bt}{it}{col_tag}<w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/></w:rPr><w:t xml:space=\"preserve\">{txt}</w:t></w:r>"));
    }
    s.push_str("</w:p>");
    s
}
fn table_to_docx_xml(tb: &TableBlock) -> String {
    let bdr = if tb.borders {
        "<w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/><w:insideH w:val=\"single\" w:sz=\"4\"/><w:insideV w:val=\"single\" w:sz=\"4\"/></w:tblBorders>"
    } else {
        "<w:tblBorders><w:top w:val=\"none\"/><w:left w:val=\"none\"/><w:bottom w:val=\"none\"/><w:right w:val=\"none\"/><w:insideH w:val=\"none\"/><w:insideV w:val=\"none\"/></w:tblBorders>"
    };
    let mut grid = String::from("<w:tblGrid>");
    for w in &tb.col_widths_mm { grid.push_str(&format!("<w:gridCol w:w=\"{}\"/>", (w * 56.6929).round() as i32)); }
    grid.push_str("</w:tblGrid>");
    let mut txml = format!("<w:tbl><w:tblPr>{bdr}</w:tblPr>{grid}");
    for row in &tb.rows {
        txml.push_str("<w:tr>");
        for (ci, cell) in row.iter().enumerate() {
            let cw = (tb.col_widths_mm.get(ci).copied().unwrap_or(80.0) * 56.6929).round() as i32;
            let ec = xml_esc(cell);
            txml.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"{cw}\" w:type=\"dxa\"/></w:tcPr><w:p><w:r><w:t xml:space=\"preserve\">{ec}</w:t></w:r></w:p></w:tc>"));
        }
        txml.push_str("</w:tr>");
    }
    txml.push_str("</w:tbl>");
    txml
}

fn make_sect_oo(sg: &PageGeometry) -> String {
    let or = if sg.width_mm > sg.height_mm { " w:orient=\"landscape\"" } else { " w:orient=\"portrait\"" };
    format!(
        "<w:sectPr><w:type w:val=\"nextPage\"/><w:pgSz w:w=\"{}\" w:h=\"{}\"{or}/><w:pgMar w:top=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:right=\"{}\"/></w:sectPr>",
        (sg.width_mm * 56.6929).round() as i32, (sg.height_mm * 56.6929).round() as i32,
        (sg.margin_top_mm * 56.6929).round() as i32, (sg.margin_bottom_mm * 56.6929).round() as i32,
        (sg.margin_left_mm * 56.6929).round() as i32, (sg.margin_right_mm * 56.6929).round() as i32
    )
}
pub fn save_docx(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let mut work_doc = doc.clone();
    let _m_fn = |ch: char, pt: f32, bold: bool, _: bool, fname: &str| -> f32 {
        let base = if fname.contains("Mono") { 0.6 } else if ch.is_ascii() { 0.48 } else { 0.54 };
        pt * 0.3528 * base * if bold { 1.06 } else { 1.0 }
    };
    let sheets = crate::mtk_layout::build_mtk_sheets(&work_doc, &crate::fonts::measure_glyph_mm);
    if !work_doc.redactions.is_empty() {
        crate::raster_ops::burn_redactions_permanent(&mut work_doc, &sheets, true, false);
    }
    let doc = &work_doc;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).unix_permissions(0o644);
    let sch = concat!("http://", "schemas.openxmlformats.org");
    let ct = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"{sch}/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>");
    zip.start_file("[Content_Types].xml", opt).map_err(|e| e.to_string())?;
    zip.write_all(ct.as_bytes()).map_err(|e| e.to_string())?;
    let rels_root = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"{sch}/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{sch}/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>");
    zip.start_file("_rels/.rels", opt).map_err(|e| e.to_string())?;
    zip.write_all(rels_root.as_bytes()).map_err(|e| e.to_string())?;
    let styles = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles xmlns:w=\"{sch}/wordprocessingml/2006/main\"><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style></w:styles>");
    zip.start_file("word/styles.xml", opt).map_err(|e| e.to_string())?;
    zip.write_all(styles.as_bytes()).map_err(|e| e.to_string())?;
    let mut drels = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"{sch}/package/2006/relationships\"><Relationship Id=\"rStyle\" Type=\"{sch}/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>");
    let mut img_rids: Vec<(String, usize, f32, f32, f32, f32, ImageLayer)> = Vec::new();
    for b in &doc.blocks {
        if let DocBlock::Img(im) = b {
            let seq = img_rids.len() + 1;
            let (rid, fname) = (format!("rImg{seq}"), format!("media/img{seq}.png"));
            let png = encode_png(&im.rgba, im.width_px, im.height_px)?;
            zip.start_file(format!("word/{fname}"), opt).map_err(|e| e.to_string())?;
            zip.write_all(&png).map_err(|e| e.to_string())?;
            drels.push_str(&format!("<Relationship Id=\"{rid}\" Type=\"{sch}/officeDocument/2006/relationships/image\" Target=\"{fname}\"/>"));
            img_rids.push((rid, im.page, im.x_mm, im.y_mm, im.w_mm, im.h_mm, im.layer));
        }
    }
    let anchor_run = |rid: &str, id: usize, w_mm: f32, h_mm: f32, x_mm: f32, y_mm: f32, layer: ImageLayer| -> String {
        let (cx, cy, ox, oy) = ((w_mm * 36000.0) as i64, (h_mm * 36000.0) as i64, (x_mm * 36000.0) as i64, (y_mm * 36000.0) as i64);
        let behind = if matches!(layer, ImageLayer::Underlay) { "1" } else { "0" };
        let wrap_xml = if matches!(layer, ImageLayer::InlineFlow) { "<wp:wrapSquare wrapText=\"bothSides\"/>" } else { "<wp:wrapNone/>" };
        format!("<w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"114300\" distR=\"114300\" simplePos=\"0\" relativeHeight=\"251658240\" behindDoc=\"{behind}\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\"><wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"page\"><wp:posOffset>{ox}</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"page\"><wp:posOffset>{oy}</wp:posOffset></wp:positionV><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/>{wrap_xml}<wp:docPr id=\"{id}\" name=\"Pic{id}\" descr=\"\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"{sch}/drawingml/2006/main\" noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic xmlns:a=\"{sch}/drawingml/2006/main\"><a:graphicData uri=\"{sch}/drawingml/2006/picture\"><pic:pic xmlns:pic=\"{sch}/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"Pic{id}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>")
    };
    let mut block_first_page: HashMap<usize, usize> = HashMap::new();
    for (si, sh) in sheets.iter().enumerate() {
        for bx in &sh.boxes {
            if let crate::mtk_layout::BoxContent::Text { block_idx, .. } = &bx.content {
                block_first_page.entry(*block_idx).or_insert(si);
            }
        }
    }
    let mut body = String::new();
    let mut page_anchors: HashMap<usize, String> = HashMap::new();
    for (idx, (ref rid, ipg, ix, iy, iw, ih, ilayer)) in img_rids.iter().enumerate() {
        page_anchors.entry(*ipg).or_default().push_str(&anchor_run(rid, idx + 1, *iw, *ih, *ix, *iy, *ilayer));
    }
    let mut cur_pg = 0usize;
    let mut pending_xml: Option<String> = None;
    for (bi, b) in doc.blocks.iter().enumerate() {
        let target_pg = block_first_page.get(&bi).copied().unwrap_or(cur_pg);
        if target_pg > cur_pg {
            let cur_g = doc.geom.for_page(cur_pg, &doc.landscape_pages);
            let nxt_g = doc.geom.for_page(target_pg, &doc.landscape_pages);
            if (cur_g.width_mm > cur_g.height_mm) != (nxt_g.width_mm > nxt_g.height_mm) {
                let sect = make_sect_oo(&cur_g);
                if let Some(prev) = pending_xml.take() {
                    if prev.contains("<w:pPr>") { body.push_str(&prev.replacen("</w:pPr>", &format!("{sect}</w:pPr>"), 1)); }
                    else if prev.starts_with("<w:p>") { body.push_str(&prev.replacen("<w:p>", &format!("<w:p><w:pPr>{sect}</w:pPr>"), 1)); }
                    else { body.push_str(&prev); body.push_str(&format!("<w:p><w:pPr>{sect}</w:pPr></w:p>")); }
                }
            }
            cur_pg = target_pg;
        }
        if let Some(prev) = pending_xml.take() { body.push_str(&prev); }
        match b {
            DocBlock::Para(p) => {
                let mut pxml = para_to_docx_xml(p, None);
                if let Some(anc) = page_anchors.remove(&target_pg) {
                    if let Some(pos) = pxml.rfind("</w:p>") { pxml.insert_str(pos, &anc); }
                }
                pending_xml = Some(pxml);
            }
            DocBlock::Table(tb) => { pending_xml = Some(table_to_docx_xml(tb)); }
            DocBlock::Img(_) => {}
        }
    }
    if let Some(prev) = pending_xml.take() { body.push_str(&prev); }
    let mut keys: Vec<usize> = page_anchors.keys().copied().collect();
    keys.sort_unstable();
    for k in keys { if let Some(anc) = page_anchors.remove(&k) { body.push_str(&format!("<w:p>{anc}</w:p>")); } }
    drels.push_str("</Relationships>");
    zip.start_file("word/_rels/document.xml.rels", opt).map_err(|e| e.to_string())?;
    zip.write_all(drels.as_bytes()).map_err(|e| e.to_string())?;
    let final_sect = make_sect_oo(&sheets.last().map(|s| s.geom.clone()).unwrap_or_else(|| doc.geom.clone()));
    let dxml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{sch}/wordprocessingml/2006/main\" xmlns:r=\"{sch}/officeDocument/2006/relationships\" xmlns:wp=\"{sch}/drawingml/2006/wordprocessingDrawing\"><w:body>{body}{final_sect}</w:body></w:document>"
    );
    zip.start_file("word/document.xml", opt).map_err(|e| e.to_string())?;
    zip.write_all(dxml.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::write(path, zip.finish().map_err(|e| e.to_string())?.into_inner()).map_err(|e| e.to_string())
}
