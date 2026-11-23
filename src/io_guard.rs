use crate::model::{BlockRole, DocBlock, DocumentState, Paragraph, TextAlign, TextRun};
use std::io::Read;

pub const MAX_XML_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_IMG_BYTES: u64 = 25 * 1024 * 1024;
pub const MAX_TOTAL_UNPACKED: u64 = 128 * 1024 * 1024;
pub const MAX_ZIP_ENTRIES: usize = 500;

pub fn read_bounded<R: Read>(mut r: R, limit: u64, budget: &mut u64) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let n = (&mut r)
        .take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if n as u64 > limit {
        return Err("ZIP-бомба: превышен лимит размера файла в архиве".into());
    }
    *budget = budget.saturating_add(n as u64);
    if *budget > MAX_TOTAL_UNPACKED {
        return Err("ZIP-бомба: превышен общий лимит распаковки".into());
    }
    Ok(buf)
}

pub fn is_macro_entry(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("vbaproject.bin")
        || low.contains("vbadata.xml")
        || low.starts_with("scripts/")
        || low.starts_with("basic/")
}
pub fn decode_text_smart(bytes: &[u8]) -> String {
    const HIGH: [char; 128] = [
        '\u{0402}', '\u{0403}', '\u{201A}', '\u{0453}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{20AC}', '\u{2030}', '\u{0409}', '\u{2039}', '\u{040A}', '\u{040C}',
        '\u{040B}', '\u{040F}', '\u{0452}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{FFFD}', '\u{2122}', '\u{0459}', '\u{203A}',
        '\u{045A}', '\u{045C}', '\u{045B}', '\u{045F}', '\u{00A0}', '\u{040E}', '\u{045E}',
        '\u{0408}', '\u{00A4}', '\u{0490}', '\u{00A6}', '\u{00A7}', '\u{0401}', '\u{00A9}',
        '\u{0404}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{0407}', '\u{00B0}',
        '\u{00B1}', '\u{0406}', '\u{0456}', '\u{0491}', '\u{00B5}', '\u{00B6}', '\u{00B7}',
        '\u{0451}', '\u{2116}', '\u{0454}', '\u{00BB}', '\u{0458}', '\u{0405}', '\u{0455}',
        '\u{0457}', '\u{0410}', '\u{0411}', '\u{0412}', '\u{0413}', '\u{0414}', '\u{0415}',
        '\u{0416}', '\u{0417}', '\u{0418}', '\u{0419}', '\u{041A}', '\u{041B}', '\u{041C}',
        '\u{041D}', '\u{041E}', '\u{041F}', '\u{0420}', '\u{0421}', '\u{0422}', '\u{0423}',
        '\u{0424}', '\u{0425}', '\u{0426}', '\u{0427}', '\u{0428}', '\u{0429}', '\u{042A}',
        '\u{042B}', '\u{042C}', '\u{042D}', '\u{042E}', '\u{042F}', '\u{0430}', '\u{0431}',
        '\u{0432}', '\u{0433}', '\u{0434}', '\u{0435}', '\u{0436}', '\u{0437}', '\u{0438}',
        '\u{0439}', '\u{043A}', '\u{043B}', '\u{043C}', '\u{043D}', '\u{043E}', '\u{043F}',
        '\u{0440}', '\u{0441}', '\u{0442}', '\u{0443}', '\u{0444}', '\u{0445}', '\u{0446}',
        '\u{0447}', '\u{0448}', '\u{0449}', '\u{044A}', '\u{044B}', '\u{044C}', '\u{044D}',
        '\u{044E}', '\u{044F}',
    ];
    let raw = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_owned(),
        Err(_) => raw
            .iter()
            .map(|&b| {
                if b < 128 {
                    b as char
                } else {
                    HIGH[(b - 128) as usize]
                }
            })
            .collect(),
    }
}
pub fn open_legacy_doc(data: &[u8]) -> Result<DocumentState, String> {
    let mut text = String::new();
    let mut i = 512usize;
    while i + 1 < data.len() {
        let code = u16::from_le_bytes([data[i], data[i + 1]]);
        if code == 0x000D || code == 0x000A {
            if !text.ends_with('\n') {
                text.push('\n');
            }
        } else if (0x0400..=0x04FF).contains(&code)
            || (0x0020..=0x007E).contains(&code)
            || code == 0x2116
        {
            if let Some(ch) = char::from_u32(code as u32) {
                text.push(ch);
            }
        }
        i += 2;
    }
    let clean: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| l.chars().count() >= 2 && l.chars().any(|c| c.is_alphabetic()))
        .collect();
    if clean.is_empty() {
        return Err("Не удалось извлечь текст из бинарного .doc".into());
    }
    let mut doc = DocumentState::new_notepad();
    doc.blocks = clean
        .into_iter()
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
    Ok(doc)
}
