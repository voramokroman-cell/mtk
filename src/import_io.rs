use crate::io_guard::{decode_text_smart, read_bounded, MAX_XML_BYTES, MAX_ZIP_ENTRIES};
use crate::model::{BlockRole, DocBlock, DocumentState, Paragraph, TableBlock, TextAlign, TextRun};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::Cursor;
use zip::ZipArchive;

pub fn open_legacy_or_text(bytes: &[u8], ext: &str) -> Result<DocumentState, String> {
    match ext {
        "odt" => open_odt_bytes(bytes),
        "rtf" => open_rtf_bytes(bytes),
        "doc" => open_doc_bytes(bytes),
        "csv" | "tsv" => open_csv_bytes(bytes, ext),
        "fb2" => open_fb2_bytes(bytes),
        "epub" => open_epub_bytes(bytes),
        "html" | "htm" => open_html_bytes(bytes),
        "xml" => open_xml_pretty_bytes(bytes),
        "json" => open_json_pretty_bytes(bytes),
        _ => open_txt_bytes(bytes, ext),
    }
}

pub fn open_txt_bytes(bytes: &[u8], ext: &str) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = ext.to_uppercase();
    doc.blocks.clear();
    let is_md = ext == "md";
    for line in raw.lines() {
        let trimmed = line.trim_end();
        let (is_h, clean) = if is_md && trimmed.starts_with('#') {
            (true, trimmed.trim_start_matches('#').trim())
        } else {
            (false, trimmed)
        };
        doc.blocks.push(DocBlock::Para(Paragraph {
            runs: vec![TextRun {
                text: clean.to_string(),
                bold: is_h,
                italic: false,
                font_size_pt: if is_h { 16.0 } else { 14.0 },
                font_name: "PT Astra Serif".into(),
            }],
            align: if is_h { TextAlign::Center } else { TextAlign::Left },
            role: if is_h { BlockRole::Heading } else { BlockRole::Body },
            first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None,
        }));
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
pub fn open_odt_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if zip.len() > MAX_ZIP_ENTRIES {
        return Err("ZIP-бомба: слишком много файлов в архиве ODT".into());
    }
    let mut budget = 0u64;
    let xb = read_bounded(
        zip.by_name("content.xml").map_err(|_| "ODT повреждён: нет content.xml".to_string())?,
        MAX_XML_BYTES,
        &mut budget,
    )?;
    let xml = String::from_utf8_lossy(&xb);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "ODT".into();
    doc.blocks.clear();

    let (mut r, mut buf) = (Reader::from_str(&xml), Vec::new());
    let (mut in_p, mut is_h, mut cur) = (false, false, String::new());
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let loc = e.name().as_ref().split(|&b| b == b':').last().unwrap_or(b"").to_vec();
                if loc == b"p" || loc == b"h" {
                    in_p = true;
                    is_h = loc == b"h";
                    cur.clear();
                } else if loc == b"s" && in_p {
                    cur.push(' ');
                }
            }
            Ok(Event::Empty(e)) => {
                let loc = e.name().as_ref().split(|&b| b == b':').last().unwrap_or(b"").to_vec();
                if (loc == b"s" || loc == b"tab") && in_p {
                    cur.push(' ');
                }
            }
            Ok(Event::Text(e)) if in_p => {
                if let Ok(t) = e.unescape() { cur.push_str(&t); }
            }
            Ok(Event::End(e)) => {
                let loc = e.name().as_ref().split(|&b| b == b':').last().unwrap_or(b"").to_vec();
                if (loc == b"p" || loc == b"h") && in_p {
                    doc.blocks.push(DocBlock::Para(Paragraph {
                        runs: vec![TextRun {
                            text: std::mem::take(&mut cur),
                            bold: is_h,
                            italic: false,
                            font_size_pt: if is_h { 16.0 } else { 14.0 },
                            font_name: "PT Astra Serif".into(),
                        }],
                        align: if is_h { TextAlign::Center } else { TextAlign::Left },
                        role: if is_h { BlockRole::Heading } else { BlockRole::Body },
                        first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None,
                    }));
                    in_p = false;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
pub fn open_doc_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "DOC (Binary, макросы отключены)".into();
    doc.xray.notes.push("Старый бинарный формат .doc открыт в безопасном режиме извлечения текста без исполнения VBA/OLE".into());
    doc.blocks.clear();

    let mut u16_runs: Vec<String> = Vec::new();
    let mut cur_u16: Vec<u16> = Vec::new();
    for pair in bytes.chunks_exact(2) {
        let code = u16::from_le_bytes([pair.first().copied().unwrap_or(0), pair.get(1).copied().unwrap_or(0)]);
        let is_ok = matches!(code, 0x0009 | 0x000D | 0x0020..=0x007E | 0x0400..=0x045F | 0x2010..=0x2122);
        if is_ok {
            cur_u16.push(code);
        } else {
            if cur_u16.len() >= 10 {
                let s = String::from_utf16_lossy(&cur_u16);
                if s.chars().any(|c| c.is_alphabetic()) { u16_runs.push(s); }
            }
            cur_u16.clear();
        }
    }
    if cur_u16.len() >= 10 {
        let s = String::from_utf16_lossy(&cur_u16);
        if s.chars().any(|c| c.is_alphabetic()) { u16_runs.push(s); }
    }
    let full = if !u16_runs.is_empty() {
        u16_runs.join("\r")
    } else {
        decode_text_smart(bytes)
    };
    for line in full.split(['\r', '\n']) {
        let cl: String = line.chars().filter(|&c| !c.is_control() || c == '\t').collect();
        let tr = cl.trim();
        if tr.len() >= 2 {
            doc.blocks.push(DocBlock::Para(Paragraph {
                runs: vec![TextRun {
                    text: tr.to_string(),
                    bold: false,
                    italic: false,
                    font_size_pt: 14.0,
                    font_name: "PT Astra Serif".into(),
                }],
                align: TextAlign::Left,
                role: BlockRole::Body,
                first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None,
            }));
        }
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
pub fn open_rtf_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "RTF".into();
    doc.blocks.clear();

    let chars: Vec<char> = raw.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut skip_depth: Option<usize> = None;
    let mut uc_skip = 1usize;
    let mut stack: Vec<(Option<usize>, usize)> = Vec::new();
    let mut out = String::new();

    while i < len {
        let ch = chars.get(i).copied().unwrap_or('\0');
        if ch == '{' {
            stack.push((skip_depth, uc_skip));
            depth += 1;
            if skip_depth.is_none() {
                let mut j = i + 1;
                while j < len && chars.get(j).copied().unwrap_or(' ').is_whitespace() {
                    j += 1;
                }
                if chars.get(j) == Some(&'\\') && chars.get(j + 1) == Some(&'*') {
                    skip_depth = Some(depth);
                }
            }
            i += 1;
        } else if ch == '}' {
            depth = depth.saturating_sub(1);
            if let Some((prev_skip, prev_uc)) = stack.pop() {
                skip_depth = prev_skip;
                uc_skip = prev_uc;
            } else {
                skip_depth = None;
            }
            i += 1;
        } else if ch == '\\' {
            i += 1;
            let Some(&nx) = chars.get(i) else { break };
            if nx == '\'' {
                let h1 = chars.get(i + 1).copied().unwrap_or('0');
                let h2 = chars.get(i + 2).copied().unwrap_or('0');
                let hex: String = [h1, h2].iter().collect();
                if let Ok(b) = u8::from_str_radix(&hex, 16) {
                    if skip_depth.is_none() {
                        out.push_str(&decode_text_smart(&[b]));
                    }
                    i += 3;
                } else {
                    i += 1;
                }
            } else if matches!(nx, '\\' | '{' | '}') {
                if skip_depth.is_none() {
                    out.push(nx);
                }
                i += 1;
            } else if nx == '~' {
                if skip_depth.is_none() {
                    out.push(' ');
                }
                i += 1;
            } else if nx == '-' || nx == '_' {
                if skip_depth.is_none() && nx == '_' {
                    out.push('-');
                }
                i += 1;
            } else if nx == '\n' || nx == '\r' {
                if skip_depth.is_none() {
                    out.push('\n');
                }
                i += 1;
            } else if nx.is_ascii_alphabetic() {
                let start = i;
                while i < len && chars.get(i).copied().unwrap_or(' ').is_ascii_alphabetic() {
                    i += 1;
                }
                let word: String = chars.get(start..i).unwrap_or(&[]).iter().collect();
                let mut sign = 1i32;
                if chars.get(i) == Some(&'-') {
                    sign = -1;
                    i += 1;
                }
                let nstart = i;
                while i < len && chars.get(i).copied().unwrap_or(' ').is_ascii_digit() {
                    i += 1;
                }
                let num_opt: Option<i32> = if i > nstart {
                    chars.get(nstart..i).unwrap_or(&[]).iter().collect::<String>().parse::<i32>().ok().map(|v| v * sign)
                } else {
                    None
                };
                if chars.get(i) == Some(&' ') {
                    i += 1;
                }
                match word.as_str() {
                    "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "object"

                    | "datastore" | "themedata" | "colorschememapping" | "latentstyles"
                    | "header" | "footer" | "headerl" | "headerr" | "footerl" | "footerr" => {
                        if skip_depth.is_none() {
                            skip_depth = Some(depth);
                        }
                    }
                    "uc" => {
                        if let Some(n) = num_opt {
                            uc_skip = n.max(0) as usize;
                        }
                    }
                    "u" => {
                        if let Some(n) = num_opt {
                            let code = if n < 0 { (n + 65536) as u32 } else { n as u32 };
                            if skip_depth.is_none() {
                                if let Some(c) = char::from_u32(code) {
                                    out.push(c);
                                }
                            }
                            let mut skipped = 0usize;
                            while skipped < uc_skip && i < len {
                                if chars.get(i) == Some(&'\\') && chars.get(i + 1) == Some(&'\'') {
                                    i += 4;
                                } else {
                                    i += 1;
                                }
                                skipped += 1;
                            }
                        }
                    }
               "par" | "line" => {
                        if skip_depth.is_none() {
                            out.push('\n');
                        }
                    }
                    "tab" => {
                        if skip_depth.is_none() {
                            out.push_str("    ");
                        }
                    }
                    "cell" => {
                        if skip_depth.is_none() {
                            out.push_str("  |  ");
                        }
                    }
                    "row" => {
                        if skip_depth.is_none() {
                            out.push('\n');
                        }
                    }
                    "emdash" => if skip_depth.is_none() { out.push('—'); },
                    "endash" => if skip_depth.is_none() { out.push('–'); },
                    "lquote" | "rquote" => if skip_depth.is_none() { out.push('\''); },
                    "ldblquote" => if skip_depth.is_none() { out.push('«'); },
                    "rdblquote" => if skip_depth.is_none() { out.push('»'); },
                    _ => {}
                }
            } else {
                i += 1;
            }
        } else {
            if skip_depth.is_none() && ch != '\r' && ch != '\n' {
                out.push(ch);
            }
            i += 1;
        }
    }

    for line in out.lines() {
        let trimmed = line.trim_end();
        doc.blocks.push(DocBlock::Para(Paragraph {
            runs: vec![TextRun {
                text: trimmed.to_string(),
                bold: false,
                italic: false,
                font_size_pt: 14.0,
                font_name: "PT Astra Serif".into(),
            }],
            align: TextAlign::Left,
            role: BlockRole::Body,
            first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None,
        }));
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
pub fn open_csv_bytes(bytes: &[u8], ext: &str) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = ext.to_uppercase();
    doc.blocks.clear();

    let first_line = raw.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let sep = if ext == "tsv" || first_line.matches('\t').count() > first_line.matches(';').count() {
        '\t'
    } else if first_line.matches(';').count() >= first_line.matches(',').count() {
        ';'
    } else {
        ','
    };

    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut row = Vec::new();
        let mut cur = String::new();
        let mut in_q = false;
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars.get(i).copied().unwrap_or('\0');
            if c == '"' {
                if in_q && chars.get(i + 1) == Some(&'"') {
                    cur.push('"');
                    i += 2;
                    continue;
                }
                in_q = !in_q;
            } else if c == sep && !in_q {
                row.push(cur.trim().to_string());
                cur.clear();
            } else {
                cur.push(c);
            }
            i += 1;
        }
        row.push(cur.trim().to_string());
        rows.push(row);
    }

    if !rows.is_empty() {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).min(16);
        for r in &mut rows {
            r.truncate(cols);
            while r.len() < cols {
                r.push(String::new());
            }
        }
        if cols > 5 {
            doc.landscape_pages.push(0);
        }
        let g = doc.geom.for_page(0, &doc.landscape_pages);
        let cw = ((g.width_mm - g.margin_left_mm - g.margin_right_mm) / cols as f32).max(14.0);
        doc.blocks.push(DocBlock::Table(TableBlock {
            rows,
            col_widths_mm: vec![cw; cols],
            borders: true,
        }));
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
fn parse_markup_text(xml: &str, doc: &mut DocumentState, is_html: bool) {
    let (mut r, mut buf) = (Reader::from_str(xml), Vec::new());
    r.config_mut().check_end_names = false;
    let (mut skip_depth, mut in_h, mut cur) = (0usize, false, String::new());
    let flush = |cur: &mut String, in_h: bool, doc: &mut DocumentState| {
        let tr = cur.trim().to_string();
        cur.clear();
        if !tr.is_empty() {
            doc.blocks.push(DocBlock::Para(Paragraph {
                runs: vec![TextRun {
                    text: tr,
                    bold: in_h,
                    italic: false,
                    font_size_pt: if in_h { 16.0 } else { 14.0 },
                    font_name: "PT Astra Serif".into(),
                }],
                align: if in_h { TextAlign::Center } else { TextAlign::Left },
                role: if in_h { BlockRole::Heading } else { BlockRole::Body },
                first_line_mm: if in_h { 0.0 } else { 12.5 }, left_indent_mm: 0.0, pos_mm: None,
            }));
        }
    };
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                let loc = tag.split(':').last().unwrap_or("");
                if matches!(loc, "script" | "style" | "head" | "binary" | "description") {
                    skip_depth += 1;
                } else if skip_depth == 0 {
                    if matches!(loc, "title" | "subtitle" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                        flush(&mut cur, in_h, doc);
                        in_h = true;
                    } else if matches!(loc, "p" | "v" | "div" | "li" | "tr") {
                        flush(&mut cur, in_h, doc);
                        in_h = false;
                    }
                }
            }
            Ok(Event::Empty(e)) if skip_depth == 0 => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                if tag.ends_with("br") {
                    flush(&mut cur, in_h, doc);
                }
            }
            Ok(Event::Text(e)) if skip_depth == 0 => {
                if let Ok(t) = e.unescape() {
                    for part in t.split_whitespace() {
                        if !cur.is_empty() {
                            cur.push(' ');
                        }
                        cur.push_str(part);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                let loc = tag.split(':').last().unwrap_or("");
                if matches!(loc, "script" | "style" | "head" | "binary" | "description") {
                    skip_depth = skip_depth.saturating_sub(1);
                } else if skip_depth == 0
                    && matches!(loc, "p" | "v" | "div" | "li" | "tr" | "title" | "subtitle" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
                {
                    flush(&mut cur, in_h, doc);
                    if is_html || loc == "title" || loc == "subtitle" {
                        in_h = false;
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    flush(&mut cur, in_h, doc);
}

pub fn open_fb2_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "FB2".into();
    doc.blocks.clear();
    parse_markup_text(&raw, &mut doc, false);
    doc.ensure_text_cursor();
    Ok(doc)
}

pub fn open_html_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "HTML".into();
    doc.blocks.clear();
    parse_markup_text(&raw, &mut doc, true);
    doc.ensure_text_cursor();
    Ok(doc)
}
pub fn open_epub_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if zip.len() > MAX_ZIP_ENTRIES {
        return Err("ZIP-бомба: слишком много файлов в архиве EPUB".into());
    }
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "EPUB".into();
    doc.blocks.clear();

    let mut names: Vec<String> = (0..zip.len())
        .filter_map(|i| zip.by_index(i).ok().map(|f| f.name().to_string()))
        .filter(|n| {
            let nl = n.to_ascii_lowercase();
            (nl.ends_with(".xhtml") || nl.ends_with(".html") || nl.ends_with(".htm"))
                && !nl.contains("nav.")
                && !nl.contains("toc.")
        })
        .collect();
    names.sort();

    let mut budget = 0u64;
    for nm in names {
        if let Ok(zf) = zip.by_name(&nm) {
            if let Ok(xb) = read_bounded(zf, MAX_XML_BYTES, &mut budget) {
                let html = decode_text_smart(&xb);
                parse_markup_text(&html, &mut doc, true);
            }
        }
    }
    doc.ensure_text_cursor();
    Ok(doc)
}
fn push_mono_lines(doc: &mut DocumentState, pretty: &str) {
    for line in pretty.lines() {
        doc.blocks.push(DocBlock::Para(Paragraph {
            runs: vec![TextRun {
                text: line.to_string(),
                bold: false,
                italic: false,
                font_size_pt: 11.0,
                font_name: "PT Mono".into(),
            }],
            align: TextAlign::Left,
            role: BlockRole::Body,
            first_line_mm: 0.0, left_indent_mm: 0.0, pos_mm: None,
        }));
    }
}

pub fn open_json_pretty_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "JSON".into();
    doc.blocks.clear();

    let mut out = String::with_capacity(raw.len() + 64);
    let (mut indent, mut in_str, mut esc) = (0usize, false, false);
    for ch in raw.chars() {
        if in_str {
            out.push(ch);
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                out.push(ch);
            }
            '{' | '[' => {
                out.push(ch);
                indent += 2;
                out.push('\n');
                out.push_str(&" ".repeat(indent));
            }
            '}' | ']' => {
                indent = indent.saturating_sub(2);
                out.push('\n');
                out.push_str(&" ".repeat(indent));
                out.push(ch);
            }
            ',' => {
                out.push(ch);
                out.push('\n');
                out.push_str(&" ".repeat(indent));
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    push_mono_lines(&mut doc, &out);
    doc.ensure_text_cursor();
    Ok(doc)
}

pub fn open_xml_pretty_bytes(bytes: &[u8]) -> Result<DocumentState, String> {
    let raw = decode_text_smart(bytes);
    let mut doc = DocumentState::new_notepad();
    doc.xray.source_format = "XML".into();
    doc.blocks.clear();

    let mut out = String::new();
    let mut indent = 0usize;
    for part in raw.split('>') {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with("</") {
            indent = indent.saturating_sub(2);
            out.push_str(&format!("{}{}>\n", " ".repeat(indent), t));
        } else if t.ends_with('/') || t.starts_with("<?") || t.starts_with("<!") {
            out.push_str(&format!("{}{}>\n", " ".repeat(indent), t));
        } else if let Some(lt) = t.find('<') {
            let txt = t.get(..lt).unwrap_or("").trim();
            let tag = t.get(lt..).unwrap_or("");
            if !txt.is_empty() {
                out.push_str(&format!("{}{}\n", " ".repeat(indent), txt));
            }
            if tag.starts_with("</") {
                indent = indent.saturating_sub(2);
                out.push_str(&format!("{}{}>\n", " ".repeat(indent), tag));
            } else {
                out.push_str(&format!("{}{}>\n", " ".repeat(indent), tag));
                indent += 2;
            }
        }
    }
    push_mono_lines(&mut doc, &out);
    doc.ensure_text_cursor();
    Ok(doc)
}
