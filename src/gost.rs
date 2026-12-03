use crate::i18n::Lang;
use crate::model::{BlockRole, DocBlock, DocumentState, TextAlign};
use eframe::egui::{self, Color32, RichText};

#[derive(Clone, Copy)]
pub struct LayoutPreset {
    #[allow(dead_code)] pub id: &'static str,
    pub name_en: &'static str,
    pub name_ru: &'static str,
    pub region_en: &'static str,
    pub region_ru: &'static str,
    pub width_mm: f32,
    pub height_mm: f32,
    pub m_top: f32,
    pub m_bottom: f32,
    pub m_left: f32,
    pub m_right: f32,
    pub font_name: &'static str,
    pub font_pt: f32,
    pub first_line_mm: f32,
    pub body_align: TextAlign,
}

impl LayoutPreset {
    pub fn name(self, lang: Lang) -> &'static str {
        lang.pick(self.name_en, self.name_ru)
    }
    pub fn region(self, lang: Lang) -> &'static str {
        lang.pick(self.region_en, self.region_ru)
    }
}
pub const PRESETS: &[LayoutPreset] = &[
    LayoutPreset {
        id: "iso_din_5008",
        name_en: "ISO 216 / DIN 5008 (A4 Business)",
        name_ru: "ISO 216 / DIN 5008 (Деловое письмо А4)",
        region_en: "EU / International",
        region_ru: "Европа / Международный",
        width_mm: 210.0, height_mm: 297.0,
        m_top: 20.0, m_bottom: 20.0, m_left: 25.0, m_right: 15.0,
        font_name: "PT Astra Sans", font_pt: 11.0,
        first_line_mm: 0.0, body_align: TextAlign::Left,
    },
    LayoutPreset {
        id: "apa7",
        name_en: "APA 7th Edition (Academic)",
        name_ru: "APA 7th Edition (Академический)",
        region_en: "US / Global Academia",
        region_ru: "США / Научные публикации",
        width_mm: 215.9, height_mm: 279.4,
        m_top: 25.4, m_bottom: 25.4, m_left: 25.4, m_right: 25.4,
        font_name: "PT Astra Serif", font_pt: 12.0,
        first_line_mm: 12.7, body_align: TextAlign::Left,
    },
    LayoutPreset {
        id: "mla9",
        name_en: "MLA 9th Edition (Humanities)",
        name_ru: "MLA 9th Edition (Гуманитарный)",
        region_en: "US / Humanities",
        region_ru: "США / Гуманитарные науки",
        width_mm: 215.9, height_mm: 279.4,
        m_top: 25.4, m_bottom: 25.4, m_left: 25.4, m_right: 25.4,
        font_name: "PT Astra Serif", font_pt: 12.0,
        first_line_mm: 12.7, body_align: TextAlign::Left,
    },
    LayoutPreset {
        id: "us_letter",
        name_en: "US Letter Standard (1 in margins)",
        name_ru: "US Letter Стандарт (поля 1 дюйм)",
        region_en: "North America",
        region_ru: "Северная Америка",
        width_mm: 215.9, height_mm: 279.4,
        m_top: 25.4, m_bottom: 25.4, m_left: 25.4, m_right: 25.4,
        font_name: "PT Astra Sans", font_pt: 11.0,
        first_line_mm: 0.0, body_align: TextAlign::Left,
    },
    LayoutPreset {
        id: "gost_7_0_97",
        name_en: "GOST R 7.0.97-2016 (Official)",
        name_ru: "ГОСТ Р 7.0.97-2016 (Делопроизводство)",
        region_en: "CIS / Official",
        region_ru: "РФ / Делопроизводство",
        width_mm: 210.0, height_mm: 297.0,
        m_top: 20.0, m_bottom: 20.0, m_left: 30.0, m_right: 15.0,
        font_name: "PT Astra Serif", font_pt: 14.0,
        first_line_mm: 12.5, body_align: TextAlign::Justify,
    },
];
pub fn check_preset(doc: &DocumentState, p: &LayoutPreset, lang: Lang) -> Vec<String> {
    let mut issues = Vec::new();
    let g = &doc.geom;
    if (g.width_mm - p.width_mm).abs() > 1.5 || (g.height_mm - p.height_mm).abs() > 1.5 {
        issues.push(match lang {
            Lang::En => format!("Page size: {:.0}×{:.0} mm (expected {:.0}×{:.0} mm)", g.width_mm, g.height_mm, p.width_mm, p.height_mm),
            Lang::Ru => format!("Формат листа: {:.0}×{:.0} мм (ожидается {:.0}×{:.0} мм)", g.width_mm, g.height_mm, p.width_mm, p.height_mm),
        });
    }
    if (g.margin_left_mm - p.m_left).abs() > 0.8
        || (g.margin_right_mm - p.m_right).abs() > 0.8
        || (g.margin_top_mm - p.m_top).abs() > 0.8
        || (g.margin_bottom_mm - p.m_bottom).abs() > 0.8
    {
        issues.push(match lang {
            Lang::En => format!(
                "Margins L/R/T/B: {:.1}/{:.1}/{:.1}/{:.1} mm (expected {:.1}/{:.1}/{:.1}/{:.1} mm)",
                g.margin_left_mm, g.margin_right_mm, g.margin_top_mm, g.margin_bottom_mm,
                p.m_left, p.m_right, p.m_top, p.m_bottom
            ),
            Lang::Ru => format!(
                "Поля Л/П/В/Н: {:.1}/{:.1}/{:.1}/{:.1} мм (ожидается {:.1}/{:.1}/{:.1}/{:.1} мм)",
                g.margin_left_mm, g.margin_right_mm, g.margin_top_mm, g.margin_bottom_mm,
                p.m_left, p.m_right, p.m_top, p.m_bottom
            ),
        });
    }
    let mut bad_runs = 0usize;
    for b in &doc.blocks {
        if let DocBlock::Para(pa) = b {
            for r in &pa.runs {
                if !r.text.trim().is_empty()
                    && (r.font_name != p.font_name || (r.font_size_pt - p.font_pt).abs() > 0.5)
                {
                    bad_runs += 1;
                }
            }
        }
    }
    if bad_runs > 0 {
        issues.push(match lang {
            Lang::En => format!("Font/size mismatch in {bad_runs} text fragments (expected {} {:.0} pt)", p.font_name, p.font_pt),
            Lang::Ru => format!("Шрифт/кегль отличается от {} {:.0} pt ({bad_runs} фрагм.)", p.font_name, p.font_pt),
        });
    }
    issues
}

pub fn apply_preset(doc: &mut DocumentState, p: &LayoutPreset) {
    doc.push_undo();
    doc.geom.width_mm = p.width_mm;
    doc.geom.height_mm = p.height_mm;
    doc.geom.margin_top_mm = p.m_top;
    doc.geom.margin_bottom_mm = p.m_bottom;
    doc.geom.margin_left_mm = p.m_left;
    doc.geom.margin_right_mm = p.m_right;
    for b in &mut doc.blocks {
        if let DocBlock::Para(pa) = b {
            let is_body = pa.role == BlockRole::Body;
            if is_body {
                pa.align = p.body_align;
                pa.first_line_mm = p.first_line_mm;
            }
            for r in &mut pa.runs {
                r.font_name = p.font_name.into();
                r.orig_font_name = None;
                r.font_size_pt = p.font_pt;
            }
        }
    }
}
pub fn draw_gost_window(
    ctx: &egui::Context,
    open: &mut bool,
    selected_idx: &mut usize,
    doc: &mut DocumentState,
    layout_dirty: &mut bool,
    status: &mut String,
    lang: Lang,
) {
    if !*open { return; }
    let mut still_open = *open;
    let win_title = lang.pick(
        "Layout Standards Check & Formatting",
        "Проверка и оформление по стандартам вёрстки",
    );
    egui::Window::new(win_title)
        .open(&mut still_open)
        .resizable(false)
        .default_width(470.0)
        .show(ctx, |ui| {
            let cur = PRESETS.get(*selected_idx).copied().unwrap_or(PRESETS[0]);
            ui.horizontal(|ui| {
                ui.label(lang.pick("Standard:", "Стандарт:"));
                egui::ComboBox::from_id_salt("gost_preset_box")
                    .selected_text(cur.name(lang))
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        for (i, pr) in PRESETS.iter().enumerate() {
                            ui.selectable_value(selected_idx, i, pr.name(lang));
                        }
                    });
            });
            let cur = PRESETS.get(*selected_idx).copied().unwrap_or(PRESETS[0]);
            ui.label(
                RichText::new(match lang {
                    Lang::En => format!(
                        "{} • Page {:.0}×{:.0} mm • Margins L/R/T/B: {:.1}/{:.1}/{:.1}/{:.1} mm • {} {:.0} pt",
                        cur.region(lang), cur.width_mm, cur.height_mm, cur.m_left, cur.m_right, cur.m_top, cur.m_bottom, cur.font_name, cur.font_pt
                    ),
                    Lang::Ru => format!(
                        "{} • Лист {:.0}×{:.0} мм • Поля Л/П/В/Н: {:.1}/{:.1}/{:.1}/{:.1} мм • {} {:.0} pt",
                        cur.region(lang), cur.width_mm, cur.height_mm, cur.m_left, cur.m_right, cur.m_top, cur.m_bottom, cur.font_name, cur.font_pt
                    ),
                })
                .size(11.0)
                .color(Color32::from_rgb(100, 110, 125)),
            );
            ui.add_space(6.0);
            ui.separator();
            let issues = check_preset(doc, &cur, lang);
            if issues.is_empty() {
                ui.colored_label(
                    Color32::from_rgb(22, 163, 74),
                    lang.pick(
                        "✓ Document matches all parameters of the selected standard",
                        "✓ Документ полностью соответствует выбранному стандарту",
                    ),
                );
            } else {
                ui.colored_label(
                    Color32::from_rgb(217, 119, 6),
                    match lang {
                        Lang::En => format!("Detected deviations ({}):", issues.len()),
                        Lang::Ru => format!("Обнаружены отклонения ({}):", issues.len()),
                    },
                );
                for iss in &issues {
                    ui.label(format!("  • {iss}"));
                }
            }
            ui.add_space(8.0);
            if ui.button(lang.pick("Apply standard to entire document", "Применить стандарт ко всему документу")).clicked() {
                apply_preset(doc, &cur);
                *layout_dirty = true;
                *status = match lang {
                    Lang::En => format!("Applied standard: {}", cur.name(lang)),
                    Lang::Ru => format!("Применён стандарт: {}", cur.name(lang)),
                };
            }
        });
    *open = still_open;
}
