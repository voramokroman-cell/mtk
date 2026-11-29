use crate::clipboard::{copy_selection, has_selection, paste_clipboard, set_role_for_selection, style_selection};
use crate::gost::GostKind;
use crate::home_hub::HubAction;
use crate::model::{BlockRole, DocBlock, DocumentState, TextAlign};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};

pub enum ToolCmd {
    None,
    GoHome,
    Open,
    SaveAs,
    QuickPrint,
    ExportPdf,
    AddImage,
    InsertTable,
    MergePdf,
    ToggleXray,
    ToggleGost,
    SwitchTab(usize),
    CloseTab(usize),
    NewDoc,
    CloseDoc,
    StripStampBg,
    RotateSelectedImg,
    ExportScanPdf,
    ImposeA5ToA4,
    ClearRedactions,
    BurnRedactionsKeep,
    BurnRedactionsCut,
}

pub struct ToolbarState {
    pub font_name: String,
    pub font_pt: f32,
    pub find_open: bool,
    pub replace_txt: String,
    pub find_cursor: usize,
    pub table_open: bool,
    pub tbl_rows: usize,
    pub tbl_cols: usize,
    pub tbl_borders: bool,
pub redact_mode: bool,
    pub burn_confirm_open: bool,
}
impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            font_name: "PT Astra Serif".into(),
            font_pt: 14.0,
            find_open: false,
            replace_txt: String::new(),
            find_cursor: 0,
            table_open: false,
            tbl_rows: 3,
            tbl_cols: 3,
            tbl_borders: true,
redact_mode: false,
            burn_confirm_open: false,
        }
    }
}
pub fn draw_tabs(ctx: &egui::Context, titles: &[String], active: usize) -> ToolCmd {
    let mut cmd = ToolCmd::None;
    egui::TopBottomPanel::top("mtk_tabs")
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgb(241, 243, 247))
                .inner_margin(egui::Margin::symmetric(8, 4)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button(RichText::new("🏠 Все инструменты").strong()).clicked() {
                    cmd = ToolCmd::GoHome;
                }
                ui.separator();
                for (i, t) in titles.iter().enumerate() {
                    let act = i == active;
                    let fill = if act { Color32::WHITE } else { Color32::from_rgb(230, 233, 239) };
                    egui::Frame::new()
                        .fill(fill)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let lbl = RichText::new(t).size(12.5).color(if act {
                                    Color32::from_rgb(20, 25, 35)
                                } else {
                                    Color32::from_rgb(90, 95, 105)
                                });
                                if ui.add(egui::Button::new(lbl).frame(false)).clicked() {
                                    cmd = ToolCmd::SwitchTab(i);
                                }
                                if titles.len() > 1 && ui.small_button("×").clicked() {
                                    cmd = ToolCmd::CloseTab(i);
                                }
                            });
                        });
                }
                if ui.button("+").on_hover_text("Новая вкладка").clicked() {
                    cmd = ToolCmd::NewDoc;
                }
            });
        });
    cmd

}
pub fn draw_toolbar(
    ctx: &egui::Context,
    mode: HubAction,
    doc: &mut DocumentState,
    st: &mut ToolbarState,
    gost_kind: GostKind,
    active_page: usize,
) -> ToolCmd {
    let mut cmd = ToolCmd::None;
    egui::TopBottomPanel::top("mtk_ribbon")
        .frame(
            egui::Frame::new()
                .fill(Color32::WHITE)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(225, 228, 235)))
                .inner_margin(egui::Margin::symmetric(10, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                if ui.button("📂 Открыть").clicked() { cmd = ToolCmd::Open; }
                if ui.button("💾 Сохранить как").clicked() { cmd = ToolCmd::SaveAs; }
                if ui.button("🗑 Очистить").on_hover_text("Закрыть документ и начать с чистого листа").clicked() {
                    cmd = ToolCmd::CloseDoc;
                }
                ui.separator();

                                if mode == HubAction::ImposeAndMerge {
                    if ui.button(RichText::new("📎 Склеить файлы в PDF").strong()).clicked() {
                        cmd = ToolCmd::MergePdf;
                    }
                    if ui.button(RichText::new("📖 Спуск 2×А5 -> А4 (PDF)").strong()).clicked() {
                        cmd = ToolCmd::ImposeA5ToA4;
                    }
                    if ui.button("🖼 Добавить скан").clicked() {
                        cmd = ToolCmd::AddImage;
                    }
                    if ui.button("↻ Повернуть на 90°").clicked() {
                        cmd = ToolCmd::RotateSelectedImg;
                    }
                    ui.separator();
                    let xray_cnt = doc.xray.findings_count();
                    let xray_lbl = if xray_cnt > 0 { format!("🔍 Рентген ({xray_cnt})") } else { "🔍 Рентген".into() };
                    if ui.button(RichText::new(xray_lbl).color(Color32::from_rgb(15, 110, 145))).clicked() {
                        cmd = ToolCmd::ToggleXray;
                    }
                    return;
                }

                if mode == HubAction::StampCensorScan {
                    if ui.button(RichText::new("🖼 Загрузить печать").strong()).clicked() {
                        cmd = ToolCmd::AddImage;
                    }
                    if ui.button("✨ Убрать фон").on_hover_text("Выделить печать и сделать белый/серый фон прозрачным").clicked() {
                        cmd = ToolCmd::StripStampBg;
                    }
                    if ui.button("↻ 90°").clicked() {
                        cmd = ToolCmd::RotateSelectedImg;
                    }
                    ui.separator();
                    let red_lbl = if st.redact_mode { "⬛ Цензура ПДн: ВКЛ" } else { "⬛ Замазать ПДн" };
                    if ui.selectable_label(st.redact_mode, RichText::new(red_lbl).strong()).clicked() {
                        st.redact_mode = !st.redact_mode;
                    }
                    let has_red = !doc.redactions.is_empty();
                    if ui.add_enabled(has_red, egui::Button::new(RichText::new("🔥 Выжечь").strong().color(Color32::from_rgb(200, 40, 30)))).clicked() {
                        st.burn_confirm_open = true;
                    }
                    if ui.add_enabled(has_red, egui::Button::new("Очистить плашки")).clicked() {
                        cmd = ToolCmd::ClearRedactions;
                    }
                    ui.separator();
                    if ui.button(RichText::new("🖨 Сохранить «Как скан» (PDF)").strong().color(Color32::from_rgb(190, 30, 65))).clicked() {
                        cmd = ToolCmd::ExportScanPdf;
                    }
                    if ui.button("📕 Обычный PDF").clicked() {
                        cmd = ToolCmd::ExportPdf;
                    }
                    return;
                }


                let is_land = doc.landscape_pages.contains(&active_page);
                let ori_lbl = if is_land { format!("📄 Лист {}: Альбом", active_page + 1) } else { format!("📄 Лист {}: Книга", active_page + 1) };
                if ui.button(ori_lbl).on_hover_text("Повернуть только текущую страницу").clicked() {
                    doc.push_undo();
                    if let Some(pos) = doc.landscape_pages.iter().position(|&p| p == active_page) {
                        doc.landscape_pages.remove(pos);
                    } else {
                        doc.landscape_pages.push(active_page);
                    }
                }
                ui.separator();

                let sel = has_selection(doc);
                if ui.add_enabled(sel, egui::Button::new("Копировать")).clicked() { copy_selection(doc); }
                if ui.button("Вставить").clicked() { paste_clipboard(doc); }
                if ui.add_enabled(!doc.undo_stack.is_empty(), egui::Button::new("↶ Отмена")).clicked() { doc.undo(); }
                ui.separator();
                let fonts = ["PT Astra Serif", "PT Astra Sans", "PT Mono"];
                egui::ComboBox::from_id_salt("f_sel")
                    .selected_text(&st.font_name)
                    .width(125.0)
                    .show_ui(ui, |ui| {
                        for f in fonts {
                            if ui.selectable_value(&mut st.font_name, f.into(), f).clicked() {
                                style_selection(doc, Some(f.into()), None, false, false);
                            }
                        }
                    });
                let sizes = [10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0];
                egui::ComboBox::from_id_salt("s_sel")
                    .selected_text(format!("{} pt", st.font_pt as i32))
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for sz in sizes {
                            if ui.selectable_value(&mut st.font_pt, sz, format!("{} pt", sz as i32)).clicked() {
                                style_selection(doc, None, Some(sz), false, false);
                            }
                        }
                    });
                if ui.button(RichText::new("Ж").strong()).clicked() { style_selection(doc, None, None, true, false); }
                if ui.button(RichText::new("К").italics()).clicked() { style_selection(doc, None, None, false, true); }

                ui.separator();
                let cur_al = doc.blocks.get(doc.cursor_block).and_then(|b| if let DocBlock::Para(p) = b { Some(p.align) } else { None }).unwrap_or(TextAlign::Left);
                for (al, lbl) in [(TextAlign::Left, "⬅"), (TextAlign::Center, "⬌"), (TextAlign::Right, "➡"), (TextAlign::Justify, "☰")] {
                    if ui.selectable_label(cur_al == al, lbl).clicked() {
                        doc.push_undo();
                        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) { p.align = al; }
                    }
                }
                if ui.button("Заголовок").clicked() { set_role_for_selection(doc, BlockRole::Heading, TextAlign::Center); }
                if ui.button("Текст").clicked() { set_role_for_selection(doc, BlockRole::Body, TextAlign::Left); }
                ui.separator();
                if ui.button("🖼 Картинка").clicked() { cmd = ToolCmd::AddImage; }
                if ui.button("⊞ Таблица").clicked() { st.table_open = !st.table_open; }

                ui.separator();
                let xray_cnt = doc.xray.findings_count();
                let xray_lbl = if xray_cnt > 0 { format!("🔍 Рентген ({xray_cnt})") } else { "🔍 Рентген".into() };
                if ui.button(RichText::new(xray_lbl).color(Color32::from_rgb(15, 110, 145))).clicked() {
                    cmd = ToolCmd::ToggleXray;
                }
                if mode == HubAction::NewGost {
                    if ui.button(RichText::new(format!("📐 {}", gost_kind.title())).strong()).clicked() { cmd = ToolCmd::ToggleGost; }
                } else if ui.button("📐 ГОСТ").clicked() {
                    cmd = ToolCmd::ToggleGost;
                }
                if ui.button("🔍 Поиск").clicked() { st.find_open = !st.find_open; }
                if ui.button("🖨 Печать").clicked() { cmd = ToolCmd::QuickPrint; }
                if ui.button(RichText::new("📕 PDF").strong()).clicked() { cmd = ToolCmd::ExportPdf; }
            });

            if st.find_open {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Найти:");
                    let r = ui.add(egui::TextEdit::singleline(&mut doc.search_query).desired_width(140.0));
                    if r.changed() { st.find_cursor = 0; }
                    let matches = find_matches(doc);
                    ui.label(RichText::new(format!("({})", matches.len())).color(Color32::GRAY));
                    if ui.button("Далее").clicked() && !matches.is_empty() {
                        let idx = st.find_cursor % matches.len();
                        let (bi, cs, ce) = matches.get(idx).copied().unwrap_or((0, 0, 0));
                        doc.anchor = Some((bi, cs));
                        doc.cursor_block = bi;
                        doc.cursor_char = ce;
                        st.find_cursor = idx + 1;
                    }
                    ui.label("Заменить на:");
                    ui.add(egui::TextEdit::singleline(&mut st.replace_txt).desired_width(120.0));
                    if ui.button("Заменить").clicked() && !matches.is_empty() {
                        let cur_idx = if st.find_cursor == 0 { 0 } else { (st.find_cursor - 1) % matches.len() };
                        let (bi, cs, ce) = matches.get(cur_idx).copied().unwrap_or((0, 0, 0));
                        doc.anchor = Some((bi, cs));
                        doc.cursor_block = bi;
                        doc.cursor_char = ce;
                        doc.push_undo();
                        crate::clipboard::delete_selection(doc);
                        crate::clipboard::insert_text(doc, &st.replace_txt);
                    }
                });
            }
            if st.table_open {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Строк:");
                    ui.add(egui::DragValue::new(&mut st.tbl_rows).range(1..=30));
                    ui.label("Столбцов:");
                    ui.add(egui::DragValue::new(&mut st.tbl_cols).range(1..=12));
                    ui.checkbox(&mut st.tbl_borders, "Видимые границы");
                    if ui.button("Вставить таблицу").clicked() {
                        st.table_open = false;
                        cmd = ToolCmd::InsertTable;
                    }
                });
            }
        });
    if st.burn_confirm_open {
        let mut open = st.burn_confirm_open;
        egui::Window::new("🔥 Необратимое выжигание данных")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Выделенные области будут физически удалены из текста и закрашены на картинках.");
                ui.colored_label(Color32::from_rgb(190, 45, 45), "Внимание: отменить это действие через Ctrl+Z будет невозможно!");
                ui.add_space(10.0);
                if ui.button(RichText::new("⬛ Заменить на █ (сохранить вёрстку)").strong()).clicked() {
                    st.burn_confirm_open = false;
                    cmd = ToolCmd::BurnRedactionsKeep;
                }
                if ui.button("✂ Вырезать полностью (сдвинуть текст)").clicked() {
                    st.burn_confirm_open = false;
                    cmd = ToolCmd::BurnRedactionsCut;
                }
                if ui.button("Отмена").clicked() {
                    st.burn_confirm_open = false;
                }
            });
        st.burn_confirm_open = open;
    }
    cmd
}

fn find_matches(doc: &DocumentState) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let q_chars: Vec<char> = doc.search_query.to_lowercase().chars().collect();
    if q_chars.is_empty() { return out; }
    for (bi, b) in doc.blocks.iter().enumerate() {
        if let DocBlock::Para(p) = b {
            let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
            let t_chars: Vec<char> = text.to_lowercase().chars().collect();
            if t_chars.len() >= q_chars.len() {
                for i in 0..=(t_chars.len() - q_chars.len()) {
                    if t_chars.get(i..i + q_chars.len()) == Some(q_chars.as_slice()) {
                        out.push((bi, i, i + q_chars.len()));
                    }
                }
            }
        }
    }
    out
}
