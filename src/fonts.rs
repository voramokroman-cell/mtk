use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

pub struct EmbeddedFont {
    pub id: &'static str,
    pub family_label: &'static str,
    pub pdf_name: &'static str,
    pub bytes: &'static [u8],
}

pub const EMBEDDED_FONTS: &[EmbeddedFont] = &[
    EmbeddedFont { id: "serif_reg", family_label: "PT Astra Serif", pdf_name: "PTAstraSerif-Regular", bytes: include_bytes!("../assets/fonts/pt-astra-serif_regular.ttf") },
    EmbeddedFont { id: "serif_bld", family_label: "PT Astra Serif", pdf_name: "PTAstraSerif-Bold", bytes: include_bytes!("../assets/fonts/pt-astra-serif_bold.ttf") },
    EmbeddedFont { id: "serif_ita", family_label: "PT Astra Serif", pdf_name: "PTAstraSerif-Italic", bytes: include_bytes!("../assets/fonts/pt-astra-serif_italic.ttf") },
    EmbeddedFont { id: "serif_bi", family_label: "PT Astra Serif", pdf_name: "PTAstraSerif-BoldItalic", bytes: include_bytes!("../assets/fonts/pt-astra-serif_bold-italic.ttf") },
    EmbeddedFont { id: "sans_reg", family_label: "PT Astra Sans", pdf_name: "PTAstraSans-Regular", bytes: include_bytes!("../assets/fonts/pt-astra-sans_regular.ttf") },
    EmbeddedFont { id: "sans_bld", family_label: "PT Astra Sans", pdf_name: "PTAstraSans-Bold", bytes: include_bytes!("../assets/fonts/pt-astra-sans_bold.ttf") },
    EmbeddedFont { id: "sans_ita", family_label: "PT Astra Sans", pdf_name: "PTAstraSans-Italic", bytes: include_bytes!("../assets/fonts/pt-astra-sans_italic.ttf") },
    EmbeddedFont { id: "sans_bi", family_label: "PT Astra Sans", pdf_name: "PTAstraSans-BoldItalic", bytes: include_bytes!("../assets/fonts/pt-astra-sans_bold-italic.ttf") },
    EmbeddedFont { id: "mono_reg", family_label: "PT Mono", pdf_name: "PTMono-Regular", bytes: include_bytes!("../assets/fonts/pt-mono_regular.ttf") },
    EmbeddedFont { id: "mono_bld", family_label: "PT Mono", pdf_name: "PTMono-Bold", bytes: include_bytes!("../assets/fonts/pt-mono_bold.ttf") },
];
static CUSTOM_FAMILIES: OnceLock<Vec<(String, String)>> = OnceLock::new();

pub fn custom_font_count() -> usize {
    CUSTOM_FAMILIES.get().map(|v| v.len()).unwrap_or(0)
}

pub fn open_fonts_folder() {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("fonts"))).unwrap_or_else(|| std::path::PathBuf::from("fonts"));
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    { let _ = std::process::Command::new("explorer").arg(&dir).spawn(); }
    #[cfg(target_os = "linux")]
    { let _ = std::process::Command::new("xdg-open").arg(&dir).spawn(); }
    #[cfg(target_os = "macos")]
    { let _ = std::process::Command::new("open").arg(&dir).spawn(); }
}

pub fn available_font_families() -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for f in EMBEDDED_FONTS {
        if seen.insert(f.family_label.to_string()) {
            out.push(f.family_label.to_string());
        }
    }
    if let Some(custom) = CUSTOM_FAMILIES.get() {
        for (label, _) in custom {
            if seen.insert(label.clone()) {
                out.push(label.clone());
            }
        }
    }
    out
}
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    for ef in EMBEDDED_FONTS {
        defs.font_data.insert(ef.id.into(), Arc::new(FontData::from_static(ef.bytes)));
        defs.families.insert(FontFamily::Name(ef.id.into()), vec![ef.id.into()]);
    }
    let mut prop = vec!["serif_reg".to_string(), "sans_reg".to_string()];
    let mut custom_list = Vec::new();
    if let Ok(entries) = std::fs::read_dir(std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("fonts"))).unwrap_or_else(|| std::path::PathBuf::from("fonts"))) {
        for (i, entry) in entries.flatten().enumerate() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf")) {
                if let Ok(bytes) = std::fs::read(&p) {
                    let key = format!("custom_{i}");
                    let label = p.file_stem().and_then(|s| s.to_str()).unwrap_or(&key).to_string();
                    defs.font_data.insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
                    defs.families.insert(FontFamily::Name(key.clone().into()), vec![key.clone()]);
                    prop.push(key.clone());
                    custom_list.push((label, key));
                }
            }
        }
    }
    let _ = CUSTOM_FAMILIES.set(custom_list);
    if let Some(base) = defs.families.get(&FontFamily::Proportional) {
        prop.extend(base.iter().cloned());
    }
    defs.families.insert(FontFamily::Proportional, prop);
    defs.families.insert(FontFamily::Monospace, vec!["mono_reg".into()]);
    ctx.set_fonts(defs);
}

pub fn font_slot_index(family: &str, bold: bool, italic: bool) -> usize {
    let low = family.to_lowercase();
    if low.contains("mono") || low.contains("courier") {
        if bold { 9 } else { 8 }
    } else if low.contains("sans") || low.contains("arial") || low.contains("calibri") {
        match (bold, italic) {
            (false, false) => 4,
            (true, false) => 5,
            (false, true) => 6,
            (true, true) => 7,
        }
    } else {
        match (bold, italic) {
            (false, false) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        }
    }
}

pub fn resolve_font_id(family: &str, bold: bool, italic: bool, pt: f32, zoom: f32) -> FontId {
    let px = (pt * zoom * 0.352778).clamp(1.5, 260.0);
    if let Some(custom) = CUSTOM_FAMILIES.get() {
        if let Some((_, key)) = custom.iter().find(|(lbl, _)| lbl == family) {
            return FontId::new(px, FontFamily::Name(key.clone().into()));
        }
    }
    let idx = font_slot_index(family, bold, italic);
    let fid = EMBEDDED_FONTS.get(idx).map(|f| f.id).unwrap_or("serif_reg");
    FontId::new(px, FontFamily::Name(fid.into()))
}

pub fn measure_glyph_mm(ch: char, pt: f32, bold: bool, italic: bool, family: &str) -> f32 {
    use ab_glyph::{Font, FontRef, ScaleFont};
    static REFS: OnceLock<Vec<Option<FontRef<'static>>>> = OnceLock::new();
    let refs = REFS.get_or_init(|| EMBEDDED_FONTS.iter().map(|ef| FontRef::try_from_slice(ef.bytes).ok()).collect());
    if let Some(Some(f)) = refs.get(font_slot_index(family, bold, italic)) {
        let sf = f.as_scaled(pt * (96.0 / 72.0));
        return sf.h_advance(f.glyph_id(ch)) * (25.4 / 96.0);
    }
    let base = if family.to_lowercase().contains("mono") { 0.6 } else if ch.is_ascii() { 0.48 } else { 0.54 };
    pt * 0.352778 * base * if bold { 1.06 } else { 1.0 }
}