use crate::i18n::Lang;
use crate::model::DocumentState;
use std::io::Read;
use std::path::Path;

pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_ZIP_ENTRIES: usize = 512;
pub const MAX_XML_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_IMG_BYTES: u64 = 24 * 1024 * 1024;

pub fn is_macro_entry(name: &str) -> bool {
    let low = name.to_lowercase();
    low.ends_with(".bin")
        || low.contains("vbaproject")
        || low.contains("vbadata")
        || low.contains("activex")
}

pub fn read_bounded<R: Read>(mut r: R, limit: u64, budget: &mut u64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        *budget += n as u64;
        if *budget > MAX_FILE_BYTES || out.len() as u64 + n as u64 > limit {
            return Err("Safe file size limit exceeded (64 MB max)".into());
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}
pub fn decode_text_smart(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(bytes.get(3..).unwrap_or(&[])).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 4 {
        let u16s: Vec<u16> = bytes.get(2..).unwrap_or(&[]).chunks_exact(2)
            .map(|c| u16::from_le_bytes([c.first().copied().unwrap_or(0), c.get(1).copied().unwrap_or(0)]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 4 {
        let u16s: Vec<u16> = bytes.get(2..).unwrap_or(&[]).chunks_exact(2)
            .map(|c| u16::from_be_bytes([c.first().copied().unwrap_or(0), c.get(1).copied().unwrap_or(0)]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    let (mut score_1251, mut score_866) = (0i32, 0i32);
    for &b in bytes {
        match b {
            0xC0..=0xFF => score_1251 += 2,
            0x80..=0x9F => score_1251 -= 3,
            _ => {}
        }
        match b {
            0x80..=0xAF | 0xE0..=0xEF => score_866 += 2,
            0xB0..=0xDF => score_866 -= 2,
            _ => {}
        }
    }
    let use_866 = score_866 > score_1251;
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = if b <= 0x7F {
            b as char
        } else if use_866 {
            match b {
                0x80..=0x9F => char::from_u32(0x0410 + (b - 0x80) as u32).unwrap_or(' '),
                0xA0..=0xAF => char::from_u32(0x0430 + (b - 0xA0) as u32).unwrap_or(' '),
                0xE0..=0xEF => char::from_u32(0x0440 + (b - 0xE0) as u32).unwrap_or(' '),
                0xF0 => 'Ё',
                0xF1 => 'ё',
                0xFC => '№',
                _ => ' ',
            }
        } else {
            match b {
                0xA8 => 'Ё',
                0xB8 => 'ё',
                0xB9 => '№',
                0x96 => '–',
                0x97 => '-',
                0xAB => '«',
                0xBB => '»',
                0xC0..=0xDF => char::from_u32(0x0410 + (b - 0xC0) as u32).unwrap_or(' '),
                0xE0..=0xFF => char::from_u32(0x0430 + (b - 0xE0) as u32).unwrap_or(' '),
                _ => ' ',
            }
        };
        out.push(ch);
    }
    out
}
pub fn open_any(path: &Path, lang: Lang) -> Result<DocumentState, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(lang
            .pick(
                "File exceeds 64 MB safety limit",
                "Файл больше 64 МБ - отклонено защитой",
            )
            .into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Doc.mtk")
        .to_string();

    let mut doc = if bytes.starts_with(b"MTK1|") || ext == "mtk" {
        crate::io_mtk::open_mtk_bytes(&bytes, lang)?
    } else if ext == "docx" || ext == "docm" {
        crate::docx_io::open_docx_bytes(&bytes, lang)?
    } else if bytes.starts_with(b"%PDF") || ext == "pdf" {
        crate::pdf_v2::import_pdf_v2(path)?
    } else {
        crate::import_io::open_legacy_or_text(&bytes, &ext, lang)?
    };
    doc.title = fname;
    doc.source_path = Some(path.to_path_buf());
    Ok(doc)
}

pub fn save_any(doc: &DocumentState, path: &Path) -> Result<(), String> {
    let mut target = path.to_path_buf();
    if let Some(ref orig) = doc.source_path {
        if orig == &target || orig.to_string_lossy().eq_ignore_ascii_case(&target.to_string_lossy()) {
            let stem = target.file_stem().and_then(|s| s.to_str()).unwrap_or("Document");
            let ext_s = target.extension().and_then(|s| s.to_str()).unwrap_or("docx");
            target.set_file_name(format!("{stem}_clean.{ext_s}"));
        }
    }
    let path = target.as_path();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "pdf" => crate::pdf_io::export_pdf(doc, path),
        "mtk" => crate::io_mtk::save_mtk(doc, path),
        "docx" => crate::docx_io::save_docx(doc, path),
        _ => {
            let clean = path.with_extension("docx");
            crate::docx_io::save_docx(doc, &clean)
        }
    }
}
