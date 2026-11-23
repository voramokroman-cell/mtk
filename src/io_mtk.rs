use crate::io_guard::{
    decode_text_smart, is_macro_entry, open_legacy_doc, read_bounded, MAX_IMG_BYTES, MAX_XML_BYTES,
    MAX_ZIP_ENTRIES,
};
use crate::model::{
    BlockRole, DocBlock, DocumentState, ImageBlock, PageGeometry, Paragraph, TextAlign, TextRun,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::{Cursor, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};
pub fn save_document(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext == "txt" {
        let out: Vec<String> = doc
            .blocks
            .iter()
            .filter_map(|b| match b {
                DocBlock::Para(p) => {
                    Some(p.runs.iter().map(|r| r.text.as_str()).collect::<String>())
                }
                _ => None,
            })
            .collect();
        return std::fs::write(path, out.join("\r\n")).map_err(|e| e.to_string());
    }
    if ext == "pdf" {
        return crate::pdf_io::export_pdf(doc, path);
    }
    if ext == "docx" || ext == "docm" {
        return save_docx(doc, path);
    }
    let g = &doc.geom;
    let lp = doc
        .landscape_pages
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let pb = doc
        .page_breaks
        .iter()
        .map(|(b, c)| format!("{b}:{c}"))
        .collect::<Vec<_>>()
        .join(",");
    let mut lines = vec![format!(
        "MTK1|{}|{}|{}|{}|{}|{}|{}|{}",
        g.width_mm,
        g.height_mm,
        g.margin_top_mm,
        g.margin_bottom_mm,
        g.margin_left_mm,
        g.margin_right_mm,
        lp,
        pb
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
                let rl = if p.role == BlockRole::Heading {
                    "H"
                } else {
                    "B"
                };
                let segs: Vec<String> = p
                    .runs
                    .iter()
                    .map(|r| {
                        format!(
                            "{};{};{};{};{}",
                            if r.bold { 1 } else { 0 },
                            if r.italic { 1 } else { 0 },
                            r.font_size_pt,
                            esc(&r.font_name),
                            esc(&r.text)
                        )
                    })
                    .collect();
                lines.push(format!("P|{}|{}|{}", al, rl, segs.join("\t")));
            }
            DocBlock::Img(im) => {
                let png = encode_png(&im.rgba, im.width_px, im.height_px)?;
                lines.push(format!(
                    "I|{}|{}|{}|{}|{}|{}|{}",
                    im.page,
                    im.x_mm,
                    im.y_mm,
                    im.w_mm,
                    im.h_mm,
                    im.width_px,
                    b64_enc(&png)
                ));
            }
        }
    }
    std::fs::write(path, lines.join("\n")).map_err(|e| e.to_string())
}
pub fn open_document(path: &Path) -> Result<DocumentState, String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut doc = DocumentState::new_notepad();
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Doc.mtk")
        .to_string();
    if ext == "txt" {
        let raw = decode_text_smart(&std::fs::read(path).map_err(|e| e.to_string())?);
        doc.blocks = raw
            .replace("\r\n", "\n")
            .split('\n')
            .map(|l| {
                DocBlock::Para(Paragraph {
                    runs: vec![TextRun {
                        text: l.into(),
                        bold: false,
                        italic: false,
                        font_size_pt: 14.0,
                        font_name: "PT Astra Serif".into(),
                    }],
                    align: TextAlign::Left,
                    role: BlockRole::Body,
                    first_line_mm: 0.0,
                })
            })
            .collect();
        if doc.blocks.is_empty() {
            doc = DocumentState::new_notepad();
        }
        doc.title = fname;
        return Ok(doc);
    }
    if ext == "doc" {
        let mut d = open_legacy_doc(&std::fs::read(path).map_err(|e| e.to_string())?)?;
        d.title = fname;
        return Ok(d);
    }
    if ext == "docx" || ext == "docm" {
        let mut d = open_docx(path)?;
        d.title = fname;
        return Ok(d);
    }
    if ext == "odt" {
        let mut d = open_odt(path)?;
        d.title = fname;
        return Ok(d);
    }
    let raw = decode_text_smart(&std::fs::read(path).map_err(|e| e.to_string())?);
    let mut it = raw.lines();
    let hdr = it.next().ok_or("Empty")?;
    let hp: Vec<&str> = hdr.split('|').collect();
    if hp.len() < 7 || hp.first() != Some(&"MTK1") {
        return Err("Bad header".into());
    }
    let gf = |i: usize, d: f32| hp.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    doc.geom = PageGeometry {
        width_mm: gf(1, 210.0),
        height_mm: gf(2, 297.0),
        margin_top_mm: gf(3, 20.0),
        margin_bottom_mm: gf(4, 20.0),
        margin_left_mm: gf(5, 25.0),
        margin_right_mm: gf(6, 15.0),
    };
    if let Some(lp_s) = hp.get(7) {
        doc.landscape_pages = lp_s
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
    }
    if let Some(pb_s) = hp.get(8) {
        doc.page_breaks = pb_s
            .split(',')
            .filter_map(|s| {
                let (a, b) = s.split_once(':')?;
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            })
            .collect();
    }
    doc.blocks.clear();
    for line in it {
        let p: Vec<&str> = line.splitn(4, '|').collect();
        if p.len() < 4 {
            continue;
        }
        if p.first() == Some(&"P") {
            let align = match p.get(1).copied() {
                Some("C") => TextAlign::Center,
                Some("R") => TextAlign::Right,
                Some("J") => TextAlign::Justify,
                _ => TextAlign::Left,
            };
            let role = if p.get(2) == Some(&"H") {
                BlockRole::Heading
            } else {
                BlockRole::Body
            };
            let mut runs = Vec::new();
            for seg in p.get(3).unwrap_or(&"").split('\t') {
                let sp: Vec<&str> = seg.splitn(5, ';').collect();
                if sp.len() == 5 {
                    runs.push(TextRun {
                        bold: sp.first() == Some(&"1"),
                        italic: sp.get(1) == Some(&"1"),
                        font_size_pt: sp.get(2).and_then(|s| s.parse().ok()).unwrap_or(14.0),
                        font_name: unesc(sp.get(3).unwrap_or(&"")),
                        text: unesc(sp.get(4).unwrap_or(&"")),
                    });
                }
            }
            if runs.is_empty() {
                runs.push(TextRun {
                    text: String::new(),
                    bold: false,
                    italic: false,
                    font_size_pt: 14.0,
                    font_name: "PT Astra Serif".into(),
                });
            }
            doc.blocks.push(DocBlock::Para(Paragraph {
                runs,
                align,
                role,
                first_line_mm: 0.0,
            }));
        } else if p.first() == Some(&"I") {
            let ip: Vec<&str> = line.splitn(8, '|').collect();
            if ip.len() == 8 {
                let iv = |i: usize, d: f32| ip.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
                if let Ok(bytes) = b64_dec(ip.get(7).unwrap_or(&"")) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        doc.blocks.push(DocBlock::Img(ImageBlock {
                            page: ip.get(1).and_then(|s| s.parse().ok()).unwrap_or(0),
                            x_mm: iv(2, 40.0),
                            y_mm: iv(3, 40.0),
                            w_mm: iv(4, 60.0),
                            h_mm: iv(5, 40.0),
                            width_px: rgba.width() as usize,
                            height_px: rgba.height() as usize,
                            rgba: rgba.into_raw(),
                        }));
                    }
                }
            }
        }
    }
    if doc.blocks.is_empty() {
        doc = DocumentState::new_notepad();
    }
    doc.title = fname;
    Ok(doc)
}
fn decode_zip_image(bytes: &[u8], x_mm: f32, y_mm: f32, max_w: f32) -> Option<DocBlock> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let w_mm = (w as f32 * 0.264).clamp(15.0, max_w);
    let h_mm = w_mm * (h as f32 / w.max(1) as f32);
    Some(DocBlock::Img(ImageBlock {
        page: 0,
        x_mm,
        y_mm,
        w_mm,
        h_mm,
        width_px: w,
        height_px: h,
        rgba: rgba.into_raw(),
    }))
}

fn open_docx(path: &Path) -> Result<DocumentState, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    if zip.len() > MAX_ZIP_ENTRIES {
        return Err("ZIP-бомба: слишком много файлов в архиве".into());
    }
    let (mut budget, mut media_imgs, mut py) = (0u64, Vec::new(), 112.0_f32);
    for ix in 0..zip.len() {
        let nm = zip
            .by_index(ix)
            .map(|f| f.name().to_string())
            .unwrap_or_default();
        if is_macro_entry(&nm) {
            continue;
        }
        if nm.contains("media/") {
            if let Ok(mf) = zip.by_index(ix) {
                if let Ok(mb) = read_bounded(mf, MAX_IMG_BYTES, &mut budget) {
                    if let Some(blk) = decode_zip_image(&mb, 30.0, py, 65.0) {
                        if let DocBlock::Img(ref im) = blk {
                            py += im.h_mm + 8.0;
                        }
                        media_imgs.push(blk);
                    }
                }
            }
        }
    }
    let xb = read_bounded(
        zip.by_name("word/document.xml")
            .map_err(|e| e.to_string())?,
        MAX_XML_BYTES,
        &mut budget,
    )?;
    let xml = String::from_utf8_lossy(&xb);
    let mut doc = DocumentState::new_notepad();
    doc.blocks.clear();
    let (mut r, mut buf) = (Reader::from_str(&xml), Vec::new());
    let (mut in_p, mut in_r, mut in_t, mut in_pos_h, mut in_pos_v) =
        (false, false, false, false, false);
    let (mut runs, mut cur_txt) = (Vec::new(), String::new());
    let (mut bold, mut italic, mut pt, mut fname, mut align) = (
        false,
        false,
        14.0_f32,
        String::from("PT Astra Serif"),
        TextAlign::Left,
    );
    let (mut last_ox, mut last_oy, mut last_cx, mut last_cy) =
        (30.0_f32, 112.0_f32, 60.0_f32, 60.0_f32);
    let mut img_idx = 0usize;
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let loc = e
                    .name()
                    .as_ref()
                    .split(|&b| b == b':')
                    .last()
                    .unwrap_or(b"")
                    .to_vec();
                match loc.as_slice() {
                    b"p" => {
                        in_p = true;
                        runs.clear();
                        align = TextAlign::Left;
                    }
                    b"r" => {
                        in_r = true;
                        bold = false;
                        italic = false;
                        pt = 14.0;
                        fname = "PT Astra Serif".into();
                        cur_txt.clear();
                    }
                    b"t" | b"posOffset" => {
                        in_t = true;
                    }
                    b"positionH" => {
                        in_pos_h = true;
                    }
                    b"positionV" => {
                        in_pos_v = true;
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let loc = e
                    .name()
                    .as_ref()
                    .split(|&b| b == b':')
                    .last()
                    .unwrap_or(b"")
                    .to_vec();
                match loc.as_slice() {
                    b"b" if in_r => bold = true,
                    b"i" if in_r => italic = true,
                    b"rFonts" if in_r => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref().ends_with(b"ascii") {
                                let v = String::from_utf8_lossy(&a.value);
                                if v.contains("Mono") {
                                    fname = "PT Mono".into();
                                } else if v.contains("Sans") {
                                    fname = "PT Astra Sans".into();
                                }
                            }
                        }
                    }
                    b"sz" if in_r => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref().ends_with(b"val") {
                                if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() {
                                    pt = (v * 0.5).clamp(8.0, 72.0);
                                }
                            }
                        }
                    }
                    b"jc" if in_p => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref().ends_with(b"val") {
                                let v = String::from_utf8_lossy(&a.value);
                                align = if v == "center" {
                                    TextAlign::Center
                                } else if v == "right" {
                                    TextAlign::Right
                                } else {
                                    TextAlign::Left
                                };
                            }
                        }
                    }
                    b"pgSz" => {
                        for a in e.attributes().flatten() {
                            let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b"");
                            if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() {
                                if k == b"w" {
                                    doc.geom.width_mm = (v / 56.6929).clamp(50.0, 600.0);
                                }
                                if k == b"h" {
                                    doc.geom.height_mm = (v / 56.6929).clamp(50.0, 600.0);
                                }
                            }
                        }
                    }
                    b"pgMar" => {
                        for a in e.attributes().flatten() {
                            let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b"");
                            if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() {
                                let mm = (v / 56.6929).clamp(2.0, 150.0);
                                match k {
                                    b"top" => doc.geom.margin_top_mm = mm,
                                    b"bottom" => doc.geom.margin_bottom_mm = mm,
                                    b"left" => doc.geom.margin_left_mm = mm,
                                    b"right" => doc.geom.margin_right_mm = mm,
                                    _ => {}
                                }
                            }
                        }
                    }
                    b"docPr" => {
                        for a in e.attributes().flatten() {
                            if a.key.as_ref() == b"descr" {
                                let v = String::from_utf8_lossy(&a.value);
                                let pts: Vec<&str> = v.split(':').collect();
                                if pts.len() == 3 && pts.first() == Some(&"mtk") {
                                    last_ox =
                                        pts.get(1).and_then(|s| s.parse().ok()).unwrap_or(last_ox);
                                    last_oy =
                                        pts.get(2).and_then(|s| s.parse().ok()).unwrap_or(last_oy);
                                }
                            }
                        }
                    }
                    b"extent" => {
                        for a in e.attributes().flatten() {
                            let k = a.key.as_ref().split(|&b| b == b':').last().unwrap_or(b"");
                            if let Ok(v) = String::from_utf8_lossy(&a.value).parse::<f32>() {
                                if k == b"cx" {
                                    last_cx = (v / 36000.0).clamp(10.0, 180.0);
                                }
                                if k == b"cy" {
                                    last_cy = (v / 36000.0).clamp(10.0, 260.0);
                                }
                            }
                        }
                    }
                    b"blip" | b"imagedata" => {
                        if let Some(DocBlock::Img(im)) = media_imgs.get_mut(img_idx) {
                            im.x_mm = last_ox;
                            im.y_mm = last_oy;
                            im.w_mm = last_cx;
                            im.h_mm = last_cy;
                            img_idx += 1;
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_t => {
                if let Ok(t) = e.unescape() {
                    if in_pos_h {
                        if let Ok(v) = t.trim().parse::<f32>() {
                            last_ox = (v / 36000.0).clamp(0.0, 200.0);
                        }
                    } else if in_pos_v {
                        if let Ok(v) = t.trim().parse::<f32>() {
                            last_oy = (v / 36000.0).clamp(0.0, 280.0);
                        }
                    } else {
                        cur_txt.push_str(&t);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let loc = e
                    .name()
                    .as_ref()
                    .split(|&b| b == b':')
                    .last()
                    .unwrap_or(b"")
                    .to_vec();
                match loc.as_slice() {
                    b"posOffset" | b"t" => in_t = false,
                    b"positionH" => in_pos_h = false,
                    b"positionV" => in_pos_v = false,
                    b"r" => {
                        if !cur_txt.is_empty() {
                            runs.push(TextRun {
                                text: std::mem::take(&mut cur_txt),
                                bold,
                                italic,
                                font_size_pt: pt,
                                font_name: fname.clone(),
                            });
                        }
                        in_r = false;
                    }
                    b"p" => {
                        if runs.is_empty() {
                            runs.push(TextRun {
                                text: String::new(),
                                bold: false,
                                italic: false,
                                font_size_pt: 14.0,
                                font_name: "PT Astra Serif".into(),
                            });
                        }
                        let role = if align == TextAlign::Center && runs.iter().all(|x| x.bold) {
                            BlockRole::Heading
                        } else {
                            BlockRole::Body
                        };
                        doc.blocks.push(DocBlock::Para(Paragraph {
                            runs: std::mem::take(&mut runs),
                            first_line_mm: 0.0,
                            align,
                            role,
                        }));
                        in_p = false;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    doc.blocks.extend(media_imgs);
    if doc.blocks.is_empty() {
        doc = DocumentState::new_notepad();
    }
    Ok(doc)
}
fn save_docx(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let sch = concat!("http://", "schemas.openxmlformats.org");
    let ct = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"{sch}/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>");
    zip.start_file("[Content_Types].xml", opt)
        .map_err(|e| e.to_string())?;
    zip.write_all(ct.as_bytes()).map_err(|e| e.to_string())?;
    let rels_root = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"{sch}/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{sch}/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>");
    zip.start_file("_rels/.rels", opt)
        .map_err(|e| e.to_string())?;
    zip.write_all(rels_root.as_bytes())
        .map_err(|e| e.to_string())?;
    let styles = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles xmlns:w=\"{sch}/wordprocessingml/2006/main\"><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style></w:styles>");
    zip.start_file("word/styles.xml", opt)
        .map_err(|e| e.to_string())?;
    zip.write_all(styles.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut drels = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"{sch}/package/2006/relationships\"><Relationship Id=\"rStyle\" Type=\"{sch}/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>");
    let (mut body, mut img_seq) = (String::new(), 0usize);
    for b in &doc.blocks {
        if let DocBlock::Para(p) = b {
            body.push_str("<w:p>");
            if p.align != TextAlign::Left {
                let al = if p.align == TextAlign::Center {
                    "center"
                } else {
                    "right"
                };
                body.push_str(&format!("<w:pPr><w:jc w:val=\"{al}\"/></w:pPr>"));
            }
            for r in &p.runs {
                let sz = (r.font_size_pt * 2.0).round() as i32;
                let (bt, it, fnm) = (
                    if r.bold { "<w:b/>" } else { "" },
                    if r.italic { "<w:i/>" } else { "" },
                    &r.font_name,
                );
                let txt = r
                    .text
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                body.push_str(&format!("<w:r><w:rPr><w:rFonts w:ascii=\"{fnm}\" w:hAnsi=\"{fnm}\" w:cs=\"{fnm}\"/>{bt}{it}<w:sz w:val=\"{sz}\"/><w:szCs w:val=\"{sz}\"/></w:rPr><w:t xml:space=\"preserve\">{txt}</w:t></w:r>"));
            }
            body.push_str("</w:p>");
        }
    }
    for b in &doc.blocks {
        if let DocBlock::Img(im) = b {
            img_seq += 1;
            let (rid, fname) = (format!("rImg{img_seq}"), format!("media/img{img_seq}.png"));
            let png = encode_png(&im.rgba, im.width_px, im.height_px)?;
            zip.start_file(format!("word/{fname}"), opt)
                .map_err(|e| e.to_string())?;
            zip.write_all(&png).map_err(|e| e.to_string())?;
            drels.push_str(&format!("<Relationship Id=\"{rid}\" Type=\"{sch}/officeDocument/2006/relationships/image\" Target=\"{fname}\"/>"));
            let (cx, cy, ox, oy) = (
                (im.w_mm * 36000.0) as i64,
                (im.h_mm * 36000.0) as i64,
                (im.x_mm * 36000.0) as i64,
                (im.y_mm * 36000.0) as i64,
            );
            let pic_xml = format!("<w:p><w:r><w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"114300\" distR=\"114300\" simplePos=\"0\" relativeHeight=\"251658240\" behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\"><wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"page\"><wp:posOffset>{ox}</wp:posOffset></wp:positionH><wp:positionV relativeFrom=\"page\"><wp:posOffset>{oy}</wp:posOffset></wp:positionV><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/><wp:wrapSquare wrapText=\"bothSides\"/><wp:docPr id=\"{img_seq}\" name=\"Pic{img_seq}\" descr=\"mtk:{:.2}:{:.2}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a=\"{sch}/drawingml/2006/main\" noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic xmlns:a=\"{sch}/drawingml/2006/main\"><a:graphicData uri=\"{sch}/drawingml/2006/picture\"><pic:pic xmlns:pic=\"{sch}/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{img_seq}\" name=\"Pic{img_seq}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p>", im.x_mm, im.y_mm);
            if im.page == 0 {
                body.insert_str(0, &pic_xml);
            } else {
                body.push_str(&pic_xml);
            }
        }
    }
    drels.push_str("</Relationships>");
    zip.start_file("word/_rels/document.xml.rels", opt)
        .map_err(|e| e.to_string())?;
    zip.write_all(drels.as_bytes()).map_err(|e| e.to_string())?;
    let g = &doc.geom;
    let sect = format!("<w:sectPr><w:pgSz w=\"{}\" h=\"{}\"/><w:pgMar w:top=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:right=\"{}\"/></w:sectPr>", (g.width_mm * 56.6929).round() as i32, (g.height_mm * 56.6929).round() as i32, (g.margin_top_mm * 56.6929).round() as i32, (g.margin_bottom_mm * 56.6929).round() as i32, (g.margin_left_mm * 56.6929).round() as i32, (g.margin_right_mm * 56.6929).round() as i32);
    let dxml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document xmlns:w=\"{sch}/wordprocessingml/2006/main\" xmlns:r=\"{sch}/officeDocument/2006/relationships\" xmlns:wp=\"{sch}/drawingml/2006/wordprocessingDrawing\"><w:body>{body}{sect}</w:body></w:document>");
    zip.start_file("word/document.xml", opt)
        .map_err(|e| e.to_string())?;
    zip.write_all(dxml.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::write(path, zip.finish().map_err(|e| e.to_string())?.into_inner())
        .map_err(|e| e.to_string())
}
fn open_odt(path: &Path) -> Result<DocumentState, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    if zip.len() > MAX_ZIP_ENTRIES {
        return Err("ZIP-бомба: слишком много файлов в архиве".into());
    }
    let mut budget = 0u64;
    let xb = read_bounded(
        zip.by_name("content.xml").map_err(|e| e.to_string())?,
        MAX_XML_BYTES,
        &mut budget,
    )?;
    let xml = String::from_utf8_lossy(&xb);
    let mut doc = DocumentState::new_notepad();
    doc.blocks.clear();
    let (mut r, mut buf, mut in_p, mut cur_txt) =
        (Reader::from_str(&xml), Vec::new(), false, String::new());
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let loc = e
                    .name()
                    .as_ref()
                    .split(|&b| b == b':')
                    .last()
                    .unwrap_or(b"")
                    .to_vec();
                if loc == b"p" || loc == b"h" {
                    in_p = true;
                    cur_txt.clear();
                } else if loc == b"s" {
                    cur_txt.push(' ');
                } else if loc == b"tab" {
                    cur_txt.push_str("    ");
                }
            }
            Ok(Event::Empty(e)) => {
                let loc = e
                    .name()
                    .as_ref()
                    .split(|&b| b == b':')
                    .last()
                    .unwrap_or(b"")
                    .to_vec();
                if loc == b"s" {
                    cur_txt.push(' ');
                } else if loc == b"tab" {
                    cur_txt.push_str("    ");
                } else if loc == b"image" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref().ends_with(b"href") {
                            let href = String::from_utf8_lossy(&a.value).to_string();
                            if let Ok(mf) = zip.by_name(&href) {
                                if let Ok(mb) = read_bounded(mf, MAX_IMG_BYTES, &mut budget) {
                                    if let Some(blk) = decode_zip_image(&mb, 32.0, 112.0, 130.0) {
                                        doc.blocks.push(blk);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(e)) if in_p => {
                if let Ok(t) = e.unescape() {
                    cur_txt.push_str(&t);
                }
            }
            Ok(Event::End(e)) => {
                let loc = e
                    .name()
                    .as_ref()
                    .split(|&b| b == b':')
                    .last()
                    .unwrap_or(b"")
                    .to_vec();
                if loc == b"p" || loc == b"h" {
                    doc.blocks.push(DocBlock::Para(Paragraph {
                        runs: vec![TextRun {
                            text: std::mem::take(&mut cur_txt),
                            bold: loc == b"h",
                            italic: false,
                            font_size_pt: if loc == b"h" { 16.0 } else { 14.0 },
                            font_name: "PT Astra Serif".into(),
                        }],
                        align: TextAlign::Left,
                        role: if loc == b"h" {
                            BlockRole::Heading
                        } else {
                            BlockRole::Body
                        },
                        first_line_mm: 0.0,
                    }));
                    in_p = false;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    if doc.blocks.is_empty() {
        doc = DocumentState::new_notepad();
    }
    Ok(doc)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "")
        .replace('\t', "\\t")
        .replace(';', "\\s")
}
fn unesc(s: &str) -> String {
    s.replace("\\s", ";")
        .replace("\\t", "\t")
        .replace("\\n", "\n")
        .replace("\\\\", "\\")
}
fn encode_png(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    let mut cur = Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut cur,
        rgba,
        w as u32,
        h as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| e.to_string())?;
    Ok(cur.into_inner())
}
fn b64_enc(d: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in d.chunks(3) {
        let (b0, b1, b2) = (
            *c.first().unwrap_or(&0) as u32,
            *c.get(1).unwrap_or(&0) as u32,
            *c.get(2).unwrap_or(&0) as u32,
        );
        let n = (b0 << 16) | (b1 << 8) | b2;
        o.push(T[((n >> 18) & 63) as usize] as char);
        o.push(T[((n >> 12) & 63) as usize] as char);
        o.push(if c.len() > 1 {
            T[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        o.push(if c.len() > 2 {
            T[(n & 63) as usize] as char
        } else {
            '='
        });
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
        if c.len() < 2 {
            break;
        }
        let (v0, v1) = (
            val(*c.first().unwrap_or(&0)).ok_or("b64")?,
            val(*c.get(1).unwrap_or(&0)).ok_or("b64")?,
        );
        o.push(((v0 << 2) | (v1 >> 4)) as u8);
        if c.len() > 2 {
            let v2 = val(*c.get(2).unwrap_or(&0)).ok_or("b64")?;
            o.push((((v1 & 15) << 4) | (v2 >> 2)) as u8);
            if c.len() > 3 {
                let v3 = val(*c.get(3).unwrap_or(&0)).ok_or("b64")?;
                o.push((((v2 & 3) << 6) | v3) as u8);
            }
        }
    }
    Ok(o)
}
