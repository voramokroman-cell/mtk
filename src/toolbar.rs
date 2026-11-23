use crate::clipboard::{
    copy_selection, delete_selection, paste_clipboard, selection_bounds, set_role_for_selection,
    style_selection,
};
use crate::gost::{apply_gost, ALL_STANDARDS};
use crate::model::{BlockRole, DocBlock, DocumentState, TextAlign};
use eframe::egui::{self, Color32, CornerRadius, Stroke};

const FONTS: &[&str] = &["PT Astra Serif", "PT Astra Sans", "PT Mono"];
const SIZES: &[f32] = &[10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolCmd {
    GoHome,
    NewTab,
    CloseTab(usize),
    SwitchTab(usize),
    OpenFile,
    CloseDoc,
    Save,
    SaveAs,
    ExportPdf,
    InsertImg,
    TogglePdfMode(bool),
    ToggleGost,
    RotateActivePage,
    MergeToPdf,
}

pub struct ToolbarState {
    pub font_idx: usize,
    pub size_pt: f32,
    pub is_pdf_mode: bool,
    pub show_settings: bool,
}
impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            font_idx: 0,
            size_pt: 14.0,
            is_pdf_mode: false,
            show_settings: false,
        }
    }
}
fn dim_btn(ui: &mut egui::Ui, label: &str, tip: &str) {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(Color32::from_gray(165)))
            .fill(Color32::from_rgb(245, 246, 248))
            .stroke(Stroke::new(1.0, Color32::from_rgb(225, 228, 233))),
    )
    .on_hover_text(tip);
}

fn toggle_first_line_indent(doc: &mut DocumentState) {
    doc.push_undo();
    let (b0, b1) = selection_bounds(doc)
        .map(|((a, _), (b, _))| (a, b))
        .unwrap_or((doc.cursor_block, doc.cursor_block));
    let next = match doc.blocks.get(b0) {
        Some(DocBlock::Para(p)) if p.first_line_mm > 0.5 => 0.0,
        _ => 12.5,
    };
    for idx in b0..=b1 {
        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(idx) {
            p.first_line_mm = next;
        }
    }
}
pub fn draw_toolbar(
    ctx: &egui::Context,
    tabs: &[String],
    active_tab: usize,
    doc: &mut DocumentState,
    st: &mut ToolbarState,
) -> Option<ToolCmd> {
    let mut cmd = None;
    egui::TopBottomPanel::top("tabs_bar")
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(240, 242, 245))
                .inner_margin(egui::Margin::symmetric(8, 4)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("⌂").on_hover_text("На стартовый экран").clicked() {
                    cmd = Some(ToolCmd::GoHome);
                }
                ui.add_space(4.0);
                for (i, title) in tabs.iter().enumerate() {
                    let act = i == active_tab;
                    let fill = if act {
                        Color32::WHITE
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if act {
                        Stroke::new(1.0, Color32::from_rgb(215, 220, 228))
                    } else {
                        Stroke::NONE
                    };
                    egui::Frame::NONE
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.selectable_label(act, title).clicked() {
                                    cmd = Some(ToolCmd::SwitchTab(i));
                                }
                                if tabs.len() > 1 && ui.small_button("×").clicked() {
                                    cmd = Some(ToolCmd::CloseTab(i));
                                }
                            });
                        });
                }
                if ui.button("+").on_hover_text("Новая вкладка").clicked() {
                    cmd = Some(ToolCmd::NewTab);
                }
            });
        });
    egui::TopBottomPanel::top("menu_bar").frame(egui::Frame::NONE.fill(Color32::WHITE).stroke(Stroke::new(1.0, Color32::from_rgb(225, 228, 234))).inner_margin(egui::Margin::symmetric(10, 5))).show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Файл", |ui| {
                if ui.button("Новая вкладка (Ctrl+N)").clicked() { cmd = Some(ToolCmd::NewTab); ui.close_menu(); }
                if ui.button("Открыть... (Ctrl+O)").clicked() { cmd = Some(ToolCmd::OpenFile); ui.close_menu(); }
                if ui.button("Закрыть документ").clicked() { cmd = Some(ToolCmd::CloseDoc); ui.close_menu(); }
                ui.separator();
                if ui.button("Сохранить (Ctrl+S)").clicked() { cmd = Some(ToolCmd::Save); ui.close_menu(); }
                if ui.button("Сохранить как...").clicked() { cmd = Some(ToolCmd::SaveAs); ui.close_menu(); }
                if ui.button("Экспорт в PDF...").clicked() { cmd = Some(ToolCmd::ExportPdf); ui.close_menu(); }
                ui.separator();
                if ui.button("Вставить картинку...").clicked() { cmd = Some(ToolCmd::InsertImg); ui.close_menu(); }
            });
            ui.menu_button("Изменить", |ui| {
                if ui.button("Отменить (Ctrl+Z)").clicked() { doc.undo(); ui.close_menu(); }
                if ui.button("Вырезать (Ctrl+X)").clicked() { copy_selection(doc); delete_selection(doc); ui.close_menu(); }
                if ui.button("Копировать (Ctrl+C)").clicked() { copy_selection(doc); ui.close_menu(); }
                if ui.button("Вставить (Ctrl+V)").clicked() { paste_clipboard(doc); ui.close_menu(); }
            });
            ui.menu_button("Просмотр", |ui| {
                ui.checkbox(&mut doc.show_margin_guides, "Показывать поля листа");
                if ui.button("На стартовый экран").clicked() { cmd = Some(ToolCmd::GoHome); ui.close_menu(); }
            });
            ui.separator();
            if !st.is_pdf_mode {
                egui::ComboBox::from_id_salt("fnt").selected_text(FONTS[st.font_idx]).width(120.0).show_ui(ui, |ui| { for (i, &f) in FONTS.iter().enumerate() { if ui.selectable_value(&mut st.font_idx, i, f).changed() { style_selection(doc, Some(f.into()), None, false, false); } } });
                egui::ComboBox::from_id_salt("sz").selected_text(format!("{} pt", st.size_pt)).width(58.0).show_ui(ui, |ui| { for &s in SIZES { if ui.selectable_value(&mut st.size_pt, s, format!("{} pt", s)).changed() { style_selection(doc, None, Some(s), false, false); } } });
                if ui.button(egui::RichText::new("B").strong()).clicked() { style_selection(doc, None, None, true, false); }
                if ui.button(egui::RichText::new("I").italics()).clicked() { style_selection(doc, None, None, false, true); }
                if ui.button("H1").clicked() { set_role_for_selection(doc, BlockRole::Heading, TextAlign::Center); }
                if ui.button("Т").clicked() { set_role_for_selection(doc, BlockRole::Body, TextAlign::Left); }
                if ui.button("Слева").clicked() { set_role_for_selection(doc, BlockRole::Body, TextAlign::Left); }
                if ui.button("Центр").clicked() { set_role_for_selection(doc, BlockRole::Body, TextAlign::Center); }
                if ui.button("Справа").clicked() { set_role_for_selection(doc, BlockRole::Body, TextAlign::Right); }
                if ui.button("Ширина").on_hover_text("Выравнивание по ширине (ГОСТ)").clicked() { set_role_for_selection(doc, BlockRole::Body, TextAlign::Justify); }
                if ui.button("Красная 12.5").on_hover_text("Отступ первой строки 12.5 мм по ГОСТ").clicked() { toggle_first_line_indent(doc); }
                ui.menu_button(egui::RichText::new("ГОСТ / ISO").color(Color32::from_rgb(25, 115, 210)), |ui| {
                    for &k in ALL_STANDARDS { if ui.button(k.title()).clicked() { apply_gost(doc, k); ui.close_menu(); } }
                    ui.separator();
                    if ui.button("Проверка стандарта...").clicked() { cmd = Some(ToolCmd::ToggleGost); ui.close_menu(); }
                });
                if ui.button("Картинка").clicked() { cmd = Some(ToolCmd::InsertImg); }
                if ui.button("↻ Поворот листа").on_hover_text("Нажмите на лист, затем нажмите сюда — лист мгновенно сменит ориентацию (Книжная ↔ Альбомная)").clicked() { cmd = Some(ToolCmd::RotateActivePage); }
                ui.separator();
                let tip = "Доступно в режиме PDF";
                dim_btn(ui, "Сборка PDF", tip); dim_btn(ui, "Штамп в PDF", tip);
            } else {
                let tip = "Доступно в режиме Редактора";
                dim_btn(ui, FONTS[st.font_idx], tip); dim_btn(ui, "B", tip); dim_btn(ui, "I", tip);
                ui.separator();
                if ui.button("Штамп / Печать").clicked() { cmd = Some(ToolCmd::InsertImg); }
                if ui.button(egui::RichText::new("Сохранить в PDF").strong().color(Color32::from_rgb(200, 55, 40))).clicked() { cmd = Some(ToolCmd::ExportPdf); }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⚙").clicked() { st.show_settings = !st.show_settings; }
                if ui.selectable_label(st.is_pdf_mode, "PDF").clicked() { cmd = Some(ToolCmd::TogglePdfMode(true)); }
                if ui.selectable_label(!st.is_pdf_mode, "Редактор").clicked() { cmd = Some(ToolCmd::TogglePdfMode(false)); }
            });
        });
    });
    if st.show_settings {
        egui::Window::new("Параметры листа")
            .open(&mut st.show_settings)
            .resizable(false)
            .show(ctx, |ui| {
                for &k in ALL_STANDARDS {
                    if ui.button(k.title()).clicked() {
                        apply_gost(doc, k);
                    }
                }
                ui.checkbox(&mut doc.show_margin_guides, "Показывать линии полей");
            });
    }
    cmd
}
