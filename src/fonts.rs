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
