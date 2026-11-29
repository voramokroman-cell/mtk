pub struct EmbeddedFont {
    pub key: &'static str,
    pub bytes: &'static [u8],
}

pub const EMBEDDED_FONTS: &[EmbeddedFont] = &[
    EmbeddedFont {
        key: "serif_reg",
        bytes: include_bytes!("../assets/fonts/pt-astra-serif_regular.ttf"),
    },
    EmbeddedFont {
        key: "serif_bold",
        bytes: include_bytes!("../assets/fonts/pt-astra-serif_bold.ttf"),
    },
    EmbeddedFont {
        key: "serif_ital",
        bytes: include_bytes!("../assets/fonts/pt-astra-serif_italic.ttf"),
    },
    EmbeddedFont {
        key: "serif_bi",
        bytes: include_bytes!("../assets/fonts/pt-astra-serif_bold-italic.ttf"),
    },
    EmbeddedFont {
        key: "sans_reg",
        bytes: include_bytes!("../assets/fonts/pt-astra-sans_regular.ttf"),
    },
    EmbeddedFont {
        key: "sans_bold",
        bytes: include_bytes!("../assets/fonts/pt-astra-sans_bold.ttf"),
    },
    EmbeddedFont {
        key: "sans_ital",
        bytes: include_bytes!("../assets/fonts/pt-astra-sans_italic.ttf"),
    },
    EmbeddedFont {
        key: "sans_bi",
        bytes: include_bytes!("../assets/fonts/pt-astra-sans_bold-italic.ttf"),
    },
    EmbeddedFont {
        key: "mono_reg",
        bytes: include_bytes!("../assets/fonts/pt-mono_regular.ttf"),
    },
    EmbeddedFont {
        key: "mono_bold",
        bytes: include_bytes!("../assets/fonts/pt-mono_bold.ttf"),
    },
];

pub fn font_slot_index(fname: &str, bold: bool, italic: bool) -> usize {
    if fname.contains("Mono") {
        if bold {
            9
        } else {
            8
        }
    } else if fname.contains("Sans") {
        match (bold, italic) {
            (true, true) => 7,
            (true, false) => 5,
            (false, true) => 6,
            _ => 4,
        }
    } else {
        match (bold, italic) {
            (true, true) => 3,
            (true, false) => 1,
            (false, true) => 2,
            _ => 0,
        }
    }
}
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub fn custom_fonts_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("fonts")))
        .unwrap_or_else(|| std::path::PathBuf::from("fonts"))
}

pub fn install_fonts(ctx: &egui::Context) -> usize {
    let mut defs = FontDefinitions::default();
    for ef in EMBEDDED_FONTS {
        defs.font_data.insert(
            ef.key.to_owned(),
            Arc::new(FontData::from_static(ef.bytes)),
        );
      let fam = FontFamily::Name(ef.key.into());
defs.families.insert(fam, vec![ef.key.to_owned(), "Hack".to_owned()]);

    }
    let dir = custom_fonts_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut custom_cnt = 0usize;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for ent in entries.flatten() {
            let p = ent.path();
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext == "ttf" || ext == "otf" {
                if let Ok(bytes) = std::fs::read(&p) {
                    let key = format!("custom_{custom_cnt}");
                    defs.font_data.insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
                    if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
                        prop.insert(0, key);
                    }
                    custom_cnt += 1;
                }
            }
        }
    }
    if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "sans_reg".to_owned());
    }
    if let Some(mono) = defs.families.get_mut(&FontFamily::Monospace) {
        mono.insert(0, "mono_reg".to_owned());
    }
    ctx.set_fonts(defs);
    custom_cnt
}
pub fn font_id(fname: &str, pt: f32, bold: bool, italic: bool) -> FontId {
    let sl = font_slot_index(fname, bold, italic);
    let key = EMBEDDED_FONTS.get(sl).map(|f| f.key).unwrap_or("serif_reg");
    FontId::new(pt, FontFamily::Name(key.into()))
}
