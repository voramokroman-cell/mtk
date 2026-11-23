use crate::model::{DocBlock, DocumentState, PageGeometry};
use eframe::egui::{self, Color32};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GostKind {
    R7097,
    Eskd2105,
    R7011,
    IsoDin5008,
    UsaApa7,
    UsaMla9,
}

pub const ALL_STANDARDS: &[GostKind] = &[
    GostKind::R7097,
    GostKind::Eskd2105,
    GostKind::R7011,
    GostKind::IsoDin5008,
    GostKind::UsaApa7,
    GostKind::UsaMla9,
];

pub struct GostState {
    pub kind: GostKind,
    pub open: bool,
}
impl Default for GostState {
    fn default() -> Self {
        Self {
            kind: GostKind::R7097,
            open: false,
        }
    }
}

impl GostKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::R7097 => "ГОСТ Р 7.0.97-2016 (РФ, Делопроизводство)",
            Self::Eskd2105 => "ГОСТ 2.105-2019 (РФ, ЕСКД)",
            Self::R7011 => "ГОСТ Р 7.0.11-2011 (РФ, Научные работы)",
            Self::IsoDin5008 => "ISO 216 / DIN 5008 (Европа, Деловое письмо)",
            Self::UsaApa7 => "APA 7th Edition (США, US Letter 1\")",
            Self::UsaMla9 => "MLA 9th Edition (США/UK, US Letter 1\")",
        }
    }
    pub fn target_geom(self) -> PageGeometry {
        match self {
            Self::R7097 => PageGeometry {
                width_mm: 210.0,
                height_mm: 297.0,
                margin_top_mm: 20.0,
                margin_bottom_mm: 20.0,
                margin_left_mm: 30.0,
                margin_right_mm: 15.0,
            },
            Self::Eskd2105 => PageGeometry {
                width_mm: 210.0,
                height_mm: 297.0,
                margin_top_mm: 20.0,
                margin_bottom_mm: 20.0,
                margin_left_mm: 20.0,
                margin_right_mm: 10.0,
            },
            Self::R7011 => PageGeometry {
                width_mm: 210.0,
                height_mm: 297.0,
                margin_top_mm: 20.0,
                margin_bottom_mm: 20.0,
                margin_left_mm: 25.0,
                margin_right_mm: 10.0,
            },
            Self::IsoDin5008 => PageGeometry {
                width_mm: 210.0,
                height_mm: 297.0,
                margin_top_mm: 27.0,
                margin_bottom_mm: 20.0,
                margin_left_mm: 25.0,
                margin_right_mm: 20.0,
            },
            Self::UsaApa7 | Self::UsaMla9 => PageGeometry {
                width_mm: 215.9,
                height_mm: 279.4,
                margin_top_mm: 25.4,
                margin_bottom_mm: 25.4,
                margin_left_mm: 25.4,
                margin_right_mm: 25.4,
            },
        }
    }
    pub fn target_font(self) -> (&'static str, f32) {
        match self {
            Self::Eskd2105 => ("PT Astra Sans", 14.0),
            Self::IsoDin5008 => ("PT Astra Sans", 11.0),
            Self::UsaApa7 | Self::UsaMla9 => ("PT Astra Serif", 12.0),
            _ => ("PT Astra Serif", 14.0),
        }
    }
}

pub fn check_gost(doc: &DocumentState, kind: GostKind) -> Vec<(bool, String)> {
    let tg = kind.target_geom();
    let (tf, tpt) = kind.target_font();
    let g = &doc.geom;
    let ok_sz = (g.width_mm - tg.width_mm).abs() < 1.5 && (g.height_mm - tg.height_mm).abs() < 1.5;
    let ok_m = (g.margin_left_mm - tg.margin_left_mm).abs() < 1.0
        && (g.margin_right_mm - tg.margin_right_mm).abs() < 1.0
        && (g.margin_top_mm - tg.margin_top_mm).abs() < 1.0
        && (g.margin_bottom_mm - tg.margin_bottom_mm).abs() < 1.0;
    let mut bad_f = 0usize;
    for b in &doc.blocks {
        if let DocBlock::Para(p) = b {
            for r in &p.runs {
                if !r.text.trim().is_empty()
                    && (r.font_name != tf || (r.font_size_pt - tpt).abs() > 1.5)
                {
                    bad_f += 1;
                }
            }
        }
    }
    vec![
        (
            ok_sz,
            format!(
                "Формат листа ({:.0}×{:.0} мм): {:.0}×{:.0}",
                tg.width_mm, tg.height_mm, g.width_mm, g.height_mm
            ),
        ),
        (
            ok_m,
            format!(
                "Поля ({:.0}/{:.0}/{:.0}/{:.0} мм): {:.0}/{:.0}/{:.0}/{:.0}",
                tg.margin_top_mm,
                tg.margin_bottom_mm,
                tg.margin_left_mm,
                tg.margin_right_mm,
                g.margin_top_mm,
                g.margin_bottom_mm,
                g.margin_left_mm,
                g.margin_right_mm
            ),
        ),
        (
            bad_f == 0,
            format!("Шрифт {} {} pt (отклонений: {bad_f})", tf, tpt),
        ),
    ]
}

pub fn apply_gost(doc: &mut DocumentState, kind: GostKind) {
    doc.push_undo();
    doc.geom = kind.target_geom();
    let (tf, tpt) = kind.target_font();
    for b in &mut doc.blocks {
        if let DocBlock::Para(p) = b {
            for r in &mut p.runs {
                r.font_name = tf.into();
                r.font_size_pt = tpt;
            }
        }
    }
}

pub fn draw_gost_window(ctx: &egui::Context, doc: &mut DocumentState, st: &mut GostState) {
    if !st.open {
        return;
    }
    egui::Window::new("Стандарты оформления (ГОСТ / ISO / APA / MLA)")
        .open(&mut st.open)
        .resizable(false)
        .show(ctx, |ui| {
            for &k in ALL_STANDARDS {
                ui.radio_value(&mut st.kind, k, k.title());
            }
            ui.separator();
            for (ok, msg) in check_gost(doc, st.kind) {
                let (ic, col) = if ok {
                    ("[OK]", Color32::from_rgb(30, 145, 70))
                } else {
                    ("[!]", Color32::from_rgb(215, 95, 30))
                };
                ui.horizontal(|ui| {
                    ui.colored_label(col, ic);
                    ui.label(msg);
                });
            }
            ui.add_space(8.0);
            if ui
                .button(egui::RichText::new("Привести весь документ к стандарту").strong())
                .clicked()
            {
                apply_gost(doc, st.kind);
            }
        });
}
