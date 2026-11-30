use crate::clipboard::style_selection;
use crate::model::{DocBlock, DocumentState, TextAlign};
use crate::mtk_layout::MtkSheet;
use crate::raster_ops::{apply_image_color_fx, rotate_image_90, strip_stamp_background};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};

pub struct PanelsState {
    pub left_open: bool,
    pub right_open: bool,
    pub lock_aspect: bool,
}

impl Default for PanelsState {
    fn default() -> Self {
        Self {
            left_open: true,
            right_open: true,
            lock_aspect: true,
        }
    }
}

pub enum PanelCmd {
    None,
    JumpToPage(usize),
    AddFileMerge,
    AddStamp,
    ImposeA5,
    OpenXray,
}
pub fn draw_left_pages_panel(
    ctx: &egui::Context,
    st: &mut PanelsState,
    sheets: &[MtkSheet],
    active_page: usize,
) -> PanelCmd {
    let mut cmd = PanelCmd::None;
    if !st.left_open {
        egui::SidePanel::left("mtk_left_collapsed")
            .exact_width(28.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                if ui.button("»").on_hover_text("Показать ленту страниц").clicked() {
                    st.left_open = true;
                }
            });
        return cmd;
    }

    egui::SidePanel::left("mtk_left_pages")
        .default_width(165.0)
        .min_width(140.0)
        .max_width(240.0)
        .frame(egui::Frame::new().fill(Color32::from_rgb(248, 250, 252)).inner_margin(8.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let st_ui = ui.style_mut();
                st_ui.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
                st_ui.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
                st_ui.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.5));
                st_ui.spacing.button_padding = egui::vec2(8.0, 5.0);
                st_ui.spacing.item_spacing.y = 6.0;
                ui.label(RichText::new(format!("Страницы ({})", sheets.len())).size(16.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("«").on_hover_text("Свернуть панель").clicked() {
                        st.left_open = false;
                    }
                });
            });
            ui.add_space(4.0);
            if ui.button("Добавить скан / файл").clicked() {
                cmd = PanelCmd::AddFileMerge;
            }
            if ui.button("Спуск 2×А5 -> А4").clicked() {
                cmd = PanelCmd::ImposeA5;
            }
            ui.separator();

            egui::ScrollArea::vertical().id_salt("left_pages_scroll").show(ui, |ui| {
                for (si, sh) in sheets.iter().enumerate() {
                    let is_act = si == active_page;
                    let fill = if is_act { Color32::from_rgb(235, 243, 255) } else { Color32::WHITE };
                    let stroke = if is_act {
                        Stroke::new(1.5_f32, Color32::from_rgb(37, 99, 235))
                    } else {
                        Stroke::new(1.0_f32, Color32::from_rgb(215, 220, 228))
                    };
                    let resp = egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(6.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("Стр. {}", si + 1)).strong().size(12.0));
                                ui.label(RichText::new(sh.geom.format_label()).size(11.5).color(Color32::GRAY));
                            });
                            let preview: String = sh.boxes.iter().filter_map(|b| {
                                if let crate::mtk_layout::BoxContent::Text { text, .. } = &b.content {
                                    Some(text.as_str())
                                } else {
                                    None
                                }
                            }).take(2).collect::<Vec<_>>().join(" ");
                            let short: String = preview.chars().take(42).collect();
                            let lbl = if short.is_empty() { "[Пустой лист / скан]" } else { short.as_str() };
                            ui.label(RichText::new(lbl).size(10.5).color(Color32::from_rgb(90, 96, 108)));
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        cmd = PanelCmd::JumpToPage(si);
                    }
                    ui.add_space(6.0);
                }
            });
        });
    cmd
}
fn draw_xray_hub_card(ui: &mut egui::Ui, doc: &DocumentState) -> bool {
    let x = &doc.xray;
    let critical = x.stripped_macros + x.hidden_text_runs + x.tracked_changes + x.pdf_scripts_or_embeds;
    let total = x.findings_count();
    let (accent, badge, title, desc) = if critical > 0 {
        let mut items = Vec::new();
        if x.stripped_macros > 0 { items.push(format!("макросы ({})", x.stripped_macros)); }
        if x.hidden_text_runs > 0 { items.push(format!("скрытый текст ({})", x.hidden_text_runs)); }
        if x.tracked_changes > 0 { items.push(format!("правки ({})", x.tracked_changes)); }
        if x.pdf_scripts_or_embeds > 0 { items.push(format!("скрипты/вложения ({})", x.pdf_scripts_or_embeds)); }
        (
            Color32::from_rgb(220, 38, 38),
            "УГРОЗА БЕЗОПАСНОСТИ",
            "Найдены скрытые угрозы".to_string(),
            format!("Обнаружено: {}. Рекомендуется аудит перед отправкой.", items.join(", ")),
        )
    } else if total > 0 {
        let mut items = Vec::new();
        if !x.author.is_empty() { items.push("автор"); }
        if !x.company.is_empty() { items.push("организация"); }
        if !x.generator_app.is_empty() { items.push("ПО"); }
        if x.comments_count > 0 { items.push("комментарии"); }
        if x.external_links > 0 { items.push("внешние ссылки"); }
        (
            Color32::from_rgb(217, 119, 6),
            "МЕТАДАННЫЕ",
            format!("Найдены следы ({total})"),
            format!("В файле остались: {}. Нажмите, чтобы посмотреть или вычистить.", items.join(", ")),
        )
    } else {
        (
            Color32::from_rgb(22, 163, 74),
            "АУДИТ РЕНТГЕНА",
            "Документ чист".to_string(),
            "Макросов, скрытого текста и личных метаданных не найдено.".to_string(),
        )
    };

    let w = ui.available_width();
    let h = 114.0_f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hov = resp.hovered();
    let p = ui.painter();
    let border = if hov {
        Stroke::new(1.5_f32, accent)
    } else {
        Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140))
    };
    p.rect_filled(rect, CornerRadius::same(10), accent);
    let body_rect = Rect::from_min_max(Pos2::new(rect.min.x + 5.0, rect.min.y + 0.5), Pos2::new(rect.max.x - 0.5, rect.max.y - 0.5));
    let body_cr = CornerRadius { nw: 5, sw: 5, ne: 10, se: 10 };
    p.rect_filled(body_rect, body_cr, Color32::WHITE);

    let left_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), if hov { 45 } else { 26 });
    let right_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 0);
    let mut mesh = egui::Mesh::default();
    let gr = body_rect.shrink(1.5);
    mesh.colored_vertex(gr.left_top(), left_col);
    mesh.colored_vertex(gr.right_top(), right_col);
    mesh.colored_vertex(gr.right_bottom(), right_col);
    mesh.colored_vertex(gr.left_bottom(), left_col);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    p.rect_stroke(rect, CornerRadius::same(10), border, egui::StrokeKind::Inside);

    let badge_rect = Rect::from_min_size(rect.min + Vec2::new(13.0, 10.0), Vec2::new(142.0, 18.0));
    p.rect_filled(badge_rect, CornerRadius::same(4), accent);
    p.text(badge_rect.center(), egui::Align2::CENTER_CENTER, badge, egui::FontId::proportional(9.5), Color32::WHITE);
    p.text(rect.min + Vec2::new(13.0, 34.0), egui::Align2::LEFT_TOP, title, egui::FontId::proportional(14.0), Color32::from_rgb(18, 22, 32));
    let galley = p.layout(desc, egui::FontId::proportional(11.5), Color32::from_rgb(85, 92, 106), (w - 22.0).max(40.0));
    p.galley(rect.min + Vec2::new(13.0, 54.0), galley, Color32::GRAY);
    resp.on_hover_text("Нажмите, чтобы открыть окно Рентгена и очистки").clicked()
}
pub fn draw_right_inspector_panel(
    ctx: &egui::Context,
    st: &mut PanelsState,
    doc: &mut DocumentState,
    selected_img: &mut Option<usize>,
    active_page: usize,
) -> PanelCmd {
    let mut cmd = PanelCmd::None;
    if !st.right_open {
        egui::SidePanel::right("mtk_right_collapsed")
            .exact_width(28.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                if ui.button("«").on_hover_text("Показать инспектор свойств").clicked() {
                    st.right_open = true;
                }
            });
        return cmd;
    }

    egui::SidePanel::right("mtk_right_inspector")
        .exact_width(285.0)
        .min_width(210.0)
        .max_width(300.0)
        .frame(egui::Frame::new().fill(Color32::from_rgb(248, 250, 252)).inner_margin(10.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let st_ui = ui.style_mut();
                st_ui.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
                st_ui.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
                st_ui.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.5));
                st_ui.spacing.button_padding = egui::vec2(8.0, 5.0);
                st_ui.spacing.item_spacing.y = 6.0;
                ui.label(RichText::new("Инспектор").size(16.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("»").on_hover_text("Свернуть панель").clicked() {
                        st.right_open = false;
                    }
                });
            });
            ui.add_space(6.0);

            egui::ScrollArea::vertical().id_salt("right_insp_scroll").show(ui, |ui| {
                if let Some(bi) = *selected_img {
                    if let Some(DocBlock::Img(im)) = doc.blocks.get_mut(bi) {
                        ui.label(RichText::new(if im.is_stamp { "Свойства печати" } else { "Свойства картинки" }).strong());
                        ui.separator();
                        let mut changed = false;
                        ui.label("Яркость:");
                        changed |= ui.add(egui::Slider::new(&mut im.brightness, -80.0..=80.0)).changed();
                        ui.label("Контраст:");
                        changed |= ui.add(egui::Slider::new(&mut im.contrast, 0.4..=2.2)).changed();
                        ui.label("Прозрачность:");
                        changed |= ui.add(egui::Slider::new(&mut im.opacity, 0.15..=1.0)).changed();
                        changed |= ui.checkbox(&mut im.tint_blue, "Синие чернила (оттиск)").changed();
                        if changed {
                            apply_image_color_fx(im);
                        }
                        ui.add_space(6.0);
                        if ui.button("Убрать белый фон").clicked() {
                            strip_stamp_background(im);
                        }
                        if ui.button("Повернуть на 90°").clicked() {
                            rotate_image_90(im);
                        }
                        if ui.button("Сбросить цвет").clicked() {
                            im.brightness = 0.0;
                            im.contrast = 1.0;
                            im.opacity = 1.0;
                            im.tint_blue = false;
                            apply_image_color_fx(im);
                        }
                        ui.add_space(4.0);
                        ui.checkbox(&mut im.is_stamp, "Поверх текста (штамп)");
                        ui.add_space(6.0);
                        ui.label(RichText::new("Размер и масштаб").strong());
                        ui.separator();
                        let aspect = if im.height_px > 0 {
                            im.width_px as f32 / im.height_px as f32
                        } else if im.h_mm > 0.1 {
                            im.w_mm / im.h_mm
                        } else {
                            1.0
                        };
                        let base_w = (im.width_px as f32 * 0.264).clamp(15.0, 180.0);
                        let mut pct = (im.w_mm / base_w * 100.0).clamp(10.0, 250.0);
                        if ui.add(egui::Slider::new(&mut pct, 10.0..=250.0).suffix("%").text("Масштаб")).changed() {
                            let new_w = (base_w * pct / 100.0).clamp(10.0, 200.0);
                            im.w_mm = new_w;
                            if st.lock_aspect {
                                im.h_mm = (new_w / aspect.max(0.05)).clamp(10.0, 280.0);
                            }
                        }
                        ui.checkbox(&mut st.lock_aspect, "Сохранять пропорции");
                        ui.horizontal(|ui| {
                            ui.label("Ш:");
                            if ui.add(egui::DragValue::new(&mut im.w_mm).range(10.0..=200.0).speed(0.5).suffix(" мм")).changed() && st.lock_aspect {
                                im.h_mm = (im.w_mm / aspect.max(0.05)).clamp(10.0, 280.0);
                            }
                            ui.label("В:");
                            if ui.add(egui::DragValue::new(&mut im.h_mm).range(10.0..=280.0).speed(0.5).suffix(" мм")).changed() && st.lock_aspect {
                                im.w_mm = (im.h_mm * aspect).clamp(10.0, 200.0);
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(RichText::new("Сжать до DPI").strong());
                        ui.separator();
                        let cur_dpi = if im.w_mm > 0.1 { (im.width_px as f32 / (im.w_mm / 25.4)).round() as u32 } else { 0 };
                        ui.label(RichText::new(format!("Текущее: ~{} DPI ({}×{} px)", cur_dpi, im.width_px, im.height_px)).size(12.5).color(Color32::GRAY));
                        ui.horizontal(|ui| {
                            for target in [150u32, 96, 72] {
                                let can_shrink = cur_dpi > target + 2;
                                if ui.add_enabled(can_shrink, egui::Button::new(format!("⬇ {target} DPI"))).clicked() {
                                    crate::raster_ops::downsample_image_dpi(im, target as f32);
                                }
                            }
                        });
                    }
                } else {
                    ui.label(RichText::new("Текст и абзац").strong());
                    ui.separator();
                    let mut cur_pt = 14.0_f32;
                    let mut cur_font = "PT Astra Serif".to_string();
                    let mut cur_al = TextAlign::Left;
                    let mut cur_fl = 0.0_f32;
                    if let Some(DocBlock::Para(p)) = doc.blocks.get(doc.cursor_block) {
                        cur_al = p.align;
                        cur_fl = p.first_line_mm;
                        if let Some(r) = p.runs.first() {
                            cur_pt = r.font_size_pt;
                            cur_font = r.font_name.clone();
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label("Кегль:");
                        if ui.add(egui::DragValue::new(&mut cur_pt).range(8.0..=48.0).speed(0.5)).changed() {
                            doc.push_undo();
                            style_selection(doc, None, Some(cur_pt), false, false);
                        }
                        if ui.button("Ж").clicked() { doc.push_undo(); style_selection(doc, None, None, true, false); }
                        if ui.button("К").clicked() { doc.push_undo(); style_selection(doc, None, None, false, true); }
                    });
                    egui::ComboBox::from_id_salt("insp_font")
                        .selected_text(&cur_font)
                        .show_ui(ui, |ui| {
                            for fnm in ["PT Astra Serif", "PT Astra Sans", "PT Mono"] {
                                if ui.selectable_label(cur_font == fnm, fnm).clicked() {
                                    doc.push_undo();
                                    style_selection(doc, Some(fnm.to_string()), None, false, false);
                                }
                            }
                        });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.selectable_label(cur_al == TextAlign::Left, "Л").clicked() { doc.push_undo(); if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) { p.align = TextAlign::Left; } }
                        if ui.selectable_label(cur_al == TextAlign::Center, "Ц").clicked() { doc.push_undo(); if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) { p.align = TextAlign::Center; } }
                        if ui.selectable_label(cur_al == TextAlign::Right, "П").clicked() { doc.push_undo(); if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) { p.align = TextAlign::Right; } }
                        if ui.selectable_label(cur_al == TextAlign::Justify, "Ш").clicked() { doc.push_undo(); if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) { p.align = TextAlign::Justify; } }
                    });
                    let mut indent = cur_fl > 1.0;
                    if ui.checkbox(&mut indent, "Красная строка 12.5 мм").changed() {
                        doc.push_undo();
                        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) {
                            p.first_line_mm = if indent { 12.5 } else { 0.0 };
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(RichText::new("Страница").strong());
                    ui.separator();
                    let mut is_land = doc.landscape_pages.contains(&active_page);
                    if ui.checkbox(&mut is_land, "Альбомная ориентация").changed() {
                        doc.push_undo();
                        if is_land { doc.landscape_pages.push(active_page); } else { doc.landscape_pages.retain(|&p| p != active_page); }
                    }
                    ui.checkbox(&mut doc.show_margin_guides, "Показывать поля");
                    ui.add_space(6.0);
                    if ui.button("Загрузить печать / фото").clicked() {
                        cmd = PanelCmd::AddStamp;
                    }
                }
                ui.add_space(14.0);
                if draw_xray_hub_card(ui, doc) {
                    cmd = PanelCmd::OpenXray;
                }
            });
        });
    cmd
}
