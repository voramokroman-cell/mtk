use crate::clipboard::{copy_selection, has_selection, paste_clipboard, set_role_for_selection, style_selection};
use crate::gost::GostKind;
use crate::home_hub::HubAction;
use crate::model::{BlockRole, DocBlock, DocumentState, TextAlign};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};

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
#[derive(Clone, Copy)]
enum LayerTone {
    Neutral,
    TextBlue,
    MediaRed,
}

#[derive(Clone, Copy)]
enum VecIcon {
    Open,
    Save,
    Clear,
    PageOri,
    Copy,
    Paste,
    Undo,
    AlignL,
    AlignC,
    AlignR,
    AlignJ,
    Heading,
    BodyText,
    Image,
    Table,
    Search,
    Print,
    Pdf,
    Wand,
    Rotate,
    Redact,
    Burn,
    Scan,
    Merge,
    Impose,
}

fn vec_icon_btn(ui: &mut egui::Ui, icon: VecIcon, tone: LayerTone, active: bool, enabled: bool, tip: &str) -> bool {
    let sz = Vec2::new(28.0, 26.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(sz, sense);
    let hov = enabled && resp.hovered();
    let accent = match tone {
        LayerTone::Neutral => Color32::from_rgb(20, 25, 35),
        LayerTone::TextBlue => Color32::from_rgb(37, 99, 235),
        LayerTone::MediaRed => Color32::from_rgb(220, 38, 38),
    };
    let fg = if !enabled {
        Color32::from_rgb(175, 180, 190)
    } else if active || hov {
        accent
    } else {
        Color32::from_rgb(72, 79, 92)
    };
    let p = ui.painter();
    if active {
        p.rect_filled(rect, CornerRadius::same(5), Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26));
        p.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0_f32, accent), egui::StrokeKind::Inside);
    } else if hov {
        p.rect_filled(rect, CornerRadius::same(5), Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 16));
    }
    let c = rect.center();
    let st = Stroke::new(1.45_f32, fg);
    let thin = Stroke::new(1.1_f32, fg);
    paint_vec_glyph(p, c, icon, st, thin, fg);
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}
fn paint_vec_glyph(p: &egui::Painter, c: Pos2, icon: VecIcon, st: Stroke, thin: Stroke, fg: Color32) {
    match icon {
        VecIcon::Open => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(13.0, 9.0)), 1.5, st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-6.5, -3.0), c + Vec2::new(-2.0, -3.0)], st);
            p.line_segment([c + Vec2::new(-2.0, -3.0), c + Vec2::new(0.0, -5.0)], st);
            p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(6.0, -5.0)], st);
        }
        VecIcon::Save => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(12.0, 12.0)), 1.5, st, egui::StrokeKind::Inside);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, -3.2), Vec2::new(6.5, 4.0)), 0.5, thin, egui::StrokeKind::Inside);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 3.0), Vec2::new(7.5, 4.5)), 0.5, thin, egui::StrokeKind::Inside);
        }
        VecIcon::Clear => {
            p.line_segment([c + Vec2::new(-5.5, -4.0), c + Vec2::new(5.5, -4.0)], st);
            p.line_segment([c + Vec2::new(-2.0, -6.0), c + Vec2::new(2.0, -6.0)], st);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(9.0, 10.0)), 1.0, st, egui::StrokeKind::Inside);
        }
        VecIcon::PageOri => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(10.0, 13.0)), 1.0, st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-2.5, 0.0), c + Vec2::new(2.5, 0.0)], thin);
            p.line_segment([c + Vec2::new(0.0, -2.5), c + Vec2::new(0.0, 2.5)], thin);
        }
        VecIcon::Copy => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-1.5, -1.5), Vec2::new(8.5, 9.5)), 1.0, thin, egui::StrokeKind::Inside);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(2.0, 2.0), Vec2::new(8.5, 9.5)), 1.0, st, egui::StrokeKind::Inside);
        }
        VecIcon::Paste => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(10.0, 11.5)), 1.2, st, egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, -5.0), Vec2::new(5.0, 2.5)), 1.0, fg);
        }
        VecIcon::Undo => {
            p.line_segment([c + Vec2::new(-5.0, -1.0), c + Vec2::new(3.0, -1.0)], st);
            p.line_segment([c + Vec2::new(3.0, -1.0), c + Vec2::new(5.0, 1.5)], st);
            p.line_segment([c + Vec2::new(5.0, 1.5), c + Vec2::new(2.5, 4.5)], st);
            p.line_segment([c + Vec2::new(-5.0, -1.0), c + Vec2::new(-2.0, -4.0)], st);
            p.line_segment([c + Vec2::new(-5.0, -1.0), c + Vec2::new(-2.0, 2.0)], st);
        }
        VecIcon::AlignL | VecIcon::AlignC | VecIcon::AlignR | VecIcon::AlignJ => {
            for (i, dy) in [-4.5_f32, -1.5, 1.5, 4.5].iter().enumerate() {
                let (x0, x1) = match icon {
                    VecIcon::AlignL => (-6.0, if i % 2 == 0 { 6.0 } else { 2.5 }),
                    VecIcon::AlignC => (if i % 2 == 0 { -6.0 } else { -3.5 }, if i % 2 == 0 { 6.0 } else { 3.5 }),
                    VecIcon::AlignR => (if i % 2 == 0 { -6.0 } else { -2.5 }, 6.0),
                    _ => (-6.0, 6.0),
                };
                p.line_segment([c + Vec2::new(x0, *dy), c + Vec2::new(x1, *dy)], st);
            }
        }
        VecIcon::Heading => {
            p.line_segment([c + Vec2::new(-4.5, -5.0), c + Vec2::new(-4.5, 5.0)], st);
            p.line_segment([c + Vec2::new(1.5, -5.0), c + Vec2::new(1.5, 5.0)], st);
            p.line_segment([c + Vec2::new(-4.5, 0.0), c + Vec2::new(1.5, 0.0)], st);
            p.text(c + Vec2::new(4.5, 2.5), egui::Align2::CENTER_CENTER, "1", egui::FontId::proportional(9.5), fg);
        }
        VecIcon::BodyText => {
            p.line_segment([c + Vec2::new(-5.0, -4.5), c + Vec2::new(5.0, -4.5)], st);
            p.line_segment([c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 5.0)], st);
        }
        VecIcon::Image => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(13.0, 10.5)), 1.5, st, egui::StrokeKind::Inside);
            p.circle_filled(c + Vec2::new(-3.0, -2.0), 1.4, fg);
            p.line_segment([c + Vec2::new(-5.0, 3.5), c + Vec2::new(-1.0, 0.0)], thin);
            p.line_segment([c + Vec2::new(-1.0, 0.0), c + Vec2::new(1.5, 2.0)], thin);
            p.line_segment([c + Vec2::new(1.5, 2.0), c + Vec2::new(4.5, -1.0)], thin);
        }
        VecIcon::Table => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(12.5, 10.5)), 1.0, st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-6.0, -1.5), c + Vec2::new(6.0, -1.5)], thin);
            p.line_segment([c + Vec2::new(-6.0, 2.0), c + Vec2::new(6.0, 2.0)], thin);
            p.line_segment([c + Vec2::new(-2.0, -5.0), c + Vec2::new(-2.0, 5.0)], thin);
            p.line_segment([c + Vec2::new(2.0, -5.0), c + Vec2::new(2.0, 5.0)], thin);
        }
        VecIcon::Search => {
            p.circle_stroke(c + Vec2::new(-1.5, -1.5), 4.5, st);
            p.line_segment([c + Vec2::new(2.0, 2.0), c + Vec2::new(5.5, 5.5)], st);
        }
        VecIcon::Print => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 0.5), Vec2::new(13.0, 6.5)), 1.0, st, egui::StrokeKind::Inside);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, -4.0), Vec2::new(8.0, 3.5)), 0.5, thin, egui::StrokeKind::Inside);
            p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 3.5), Vec2::new(7.5, 3.5)), 0.5, fg);
        }
        VecIcon::Pdf => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(11.0, 13.5)), 1.5, st, egui::StrokeKind::Inside);
            p.text(c + Vec2::new(0.0, 1.0), egui::Align2::CENTER_CENTER, "PDF", egui::FontId::proportional(7.5), fg);
        }
        VecIcon::Wand => {
            p.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(3.5, -3.5)], st);
            p.circle_filled(c + Vec2::new(4.5, -4.5), 1.5, fg);
            p.circle_filled(c + Vec2::new(0.0, -5.5), 1.0, fg);
            p.circle_filled(c + Vec2::new(5.5, 0.0), 1.0, fg);
        }
        VecIcon::Rotate => {
            p.circle_stroke(c, 5.0, st);
            p.line_segment([c + Vec2::new(3.5, -3.5), c + Vec2::new(6.0, -1.0)], st);
            p.line_segment([c + Vec2::new(3.5, -3.5), c + Vec2::new(1.0, -1.0)], st);
        }
        VecIcon::Redact => {
            p.rect_filled(Rect::from_center_size(c, Vec2::new(12.5, 7.0)), 1.0, fg);
        }
        VecIcon::Burn => {
            p.circle_stroke(c + Vec2::new(0.0, 1.5), 4.5, st);
            p.line_segment([c + Vec2::new(-2.0, -1.0), c + Vec2::new(0.0, -5.5)], st);
            p.line_segment([c + Vec2::new(0.0, -5.5), c + Vec2::new(2.5, -1.0)], st);
        }
        VecIcon::Scan => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(12.0, 12.0)), 1.5, st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-6.5, 0.0), c + Vec2::new(6.5, 0.0)], st);
        }
        VecIcon::Merge => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-2.5, -1.5), Vec2::new(8.0, 10.0)), 1.0, thin, egui::StrokeKind::Inside);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(2.5, 1.5), Vec2::new(8.0, 10.0)), 1.0, st, egui::StrokeKind::Inside);
        }
        VecIcon::Impose => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(13.5, 9.5)), 1.0, st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 4.5)], thin);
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
                if ui.button(RichText::new("Все инструменты").strong()).clicked() {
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
                .inner_margin(egui::Margin::symmetric(10, 5)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                if vec_icon_btn(ui, VecIcon::Open, LayerTone::Neutral, false, true, "Открыть документ (Ctrl+O)") { cmd = ToolCmd::Open; }
                if vec_icon_btn(ui, VecIcon::Save, LayerTone::Neutral, false, true, "Сохранить как... (Ctrl+S)") { cmd = ToolCmd::SaveAs; }
                if vec_icon_btn(ui, VecIcon::Clear, LayerTone::Neutral, false, true, "Очистить лист и начать заново") { cmd = ToolCmd::CloseDoc; }
                ui.separator();

                if mode == HubAction::ImposeAndMerge {
                    if vec_icon_btn(ui, VecIcon::Merge, LayerTone::MediaRed, false, true, "Склеить несколько файлов в один PDF") { cmd = ToolCmd::MergePdf; }
                    if vec_icon_btn(ui, VecIcon::Impose, LayerTone::MediaRed, false, true, "Спуск полос: 2 стр. А5 на лист А4 (PDF)") { cmd = ToolCmd::ImposeA5ToA4; }
                    if vec_icon_btn(ui, VecIcon::Image, LayerTone::MediaRed, false, true, "Добавить скан или картинку") { cmd = ToolCmd::AddImage; }
                    if vec_icon_btn(ui, VecIcon::Rotate, LayerTone::MediaRed, false, true, "Повернуть выбранную картинку на 90°") { cmd = ToolCmd::RotateSelectedImg; }
                    ui.separator();
                    let xray_cnt = doc.xray.findings_count();
                    let xray_lbl = if xray_cnt > 0 { format!("Рентген ({xray_cnt})") } else { "Рентген".into() };
                    if ui.button(RichText::new(xray_lbl).color(Color32::from_rgb(15, 110, 145))).clicked() { cmd = ToolCmd::ToggleXray; }
                    return;
                }

                if mode == HubAction::StampCensorScan {
                    if vec_icon_btn(ui, VecIcon::Image, LayerTone::MediaRed, false, true, "Загрузить картинку печати или подписи") { cmd = ToolCmd::AddImage; }
                    if vec_icon_btn(ui, VecIcon::Wand, LayerTone::MediaRed, false, true, "Убрать белый/серый фон со скана печати") { cmd = ToolCmd::StripStampBg; }
                    if vec_icon_btn(ui, VecIcon::Rotate, LayerTone::MediaRed, false, true, "Повернуть выбранную картинку на 90°") { cmd = ToolCmd::RotateSelectedImg; }
                    ui.separator();
                    if vec_icon_btn(ui, VecIcon::Redact, LayerTone::MediaRed, st.redact_mode, true, "Режим разметки плашек цензуры ПДн") {
                        st.redact_mode = !st.redact_mode;
                    }
                    let has_red = !doc.redactions.is_empty();
                    if vec_icon_btn(ui, VecIcon::Burn, LayerTone::MediaRed, false, has_red, "Необратимо выжечь выделенные данные") {
                        st.burn_confirm_open = true;
                    }
                    if vec_icon_btn(ui, VecIcon::Clear, LayerTone::MediaRed, false, has_red, "Снять все плашки цензуры") {
                        cmd = ToolCmd::ClearRedactions;
                    }
                    ui.separator();
                    if vec_icon_btn(ui, VecIcon::Scan, LayerTone::MediaRed, false, true, "Сохранить «Как скан» (растровый PDF)") { cmd = ToolCmd::ExportScanPdf; }
                    if vec_icon_btn(ui, VecIcon::Pdf, LayerTone::Neutral, false, true, "Экспортировать в векторный PDF") { cmd = ToolCmd::ExportPdf; }
                    return;
                }
                let is_land = doc.landscape_pages.contains(&active_page);
                let ori_tip = if is_land {
                    format!("Лист {}: Альбомная (нажмите для Книжной)", active_page + 1)
                } else {
                    format!("Лист {}: Книжная (нажмите для Альбомной)", active_page + 1)
                };
                if vec_icon_btn(ui, VecIcon::PageOri, LayerTone::Neutral, is_land, true, &ori_tip) {
                    doc.push_undo();
                    if let Some(pos) = doc.landscape_pages.iter().position(|&p| p == active_page) {
                        doc.landscape_pages.remove(pos);
                    } else {
                        doc.landscape_pages.push(active_page);
                    }
                }
                ui.separator();

                let sel = has_selection(doc);
                if vec_icon_btn(ui, VecIcon::Copy, LayerTone::TextBlue, false, sel, "Копировать выделенный текст (Ctrl+C)") { copy_selection(doc); }
                if vec_icon_btn(ui, VecIcon::Paste, LayerTone::TextBlue, false, true, "Вставить из буфера обмена (Ctrl+V)") { paste_clipboard(doc); }
                if vec_icon_btn(ui, VecIcon::Undo, LayerTone::Neutral, false, !doc.undo_stack.is_empty(), "Отменить действие (Ctrl+Z)") { doc.undo(); }
                ui.separator();

                let fonts = ["PT Astra Serif", "PT Astra Sans", "PT Mono"];
                egui::ComboBox::from_id_salt("f_sel")
                    .selected_text(&st.font_name)
                    .width(120.0)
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
                    .width(60.0)
                    .show_ui(ui, |ui| {
                        for sz in sizes {
                            if ui.selectable_value(&mut st.font_pt, sz, format!("{} pt", sz as i32)).clicked() {
                                style_selection(doc, None, Some(sz), false, false);
                            }
                        }
                    });
                if ui.add_sized([26.0, 26.0], egui::Button::new(RichText::new("Ж").strong())).on_hover_text("Полужирный (Ctrl+B)").clicked() {
                    style_selection(doc, None, None, true, false);
                }
                if ui.add_sized([26.0, 26.0], egui::Button::new(RichText::new("К").italics())).on_hover_text("Курсив (Ctrl+I)").clicked() {
                    style_selection(doc, None, None, false, true);
                }
                ui.separator();

                let cur_al = doc.blocks.get(doc.cursor_block).and_then(|b| if let DocBlock::Para(p) = b { Some(p.align) } else { None }).unwrap_or(TextAlign::Left);
                for (al, ic, tip) in [
                    (TextAlign::Left, VecIcon::AlignL, "По левому краю"),
                    (TextAlign::Center, VecIcon::AlignC, "По центру"),
                    (TextAlign::Right, VecIcon::AlignR, "По правому краю"),
                    (TextAlign::Justify, VecIcon::AlignJ, "По ширине"),
                ] {
                    if vec_icon_btn(ui, ic, LayerTone::TextBlue, cur_al == al, true, tip) {
                        doc.push_undo();
                        if let Some(DocBlock::Para(p)) = doc.blocks.get_mut(doc.cursor_block) { p.align = al; }
                    }
                }
                if vec_icon_btn(ui, VecIcon::Heading, LayerTone::TextBlue, false, true, "Оформить как заголовок") {
                    set_role_for_selection(doc, BlockRole::Heading, TextAlign::Center);
                }
                if vec_icon_btn(ui, VecIcon::BodyText, LayerTone::TextBlue, false, true, "Обычный текст абзаца") {
                    set_role_for_selection(doc, BlockRole::Body, TextAlign::Left);
                }
                ui.separator();

                if vec_icon_btn(ui, VecIcon::Image, LayerTone::MediaRed, false, true, "Вставить картинку или скан печати") { cmd = ToolCmd::AddImage; }
                if vec_icon_btn(ui, VecIcon::Table, LayerTone::TextBlue, st.table_open, true, "Вставить таблицу") { st.table_open = !st.table_open; }
                ui.separator();

                let xray_cnt = doc.xray.findings_count();
                let xray_lbl = if xray_cnt > 0 { format!("Рентген ({xray_cnt})") } else { "Рентген".into() };
                if ui.button(RichText::new(xray_lbl).color(if xray_cnt > 0 { Color32::from_rgb(190, 60, 20) } else { Color32::from_rgb(15, 110, 145) }))
                    .on_hover_text("Аудит скрытых метаданных, макросов и стерильный экспорт")
                    .clicked()
                {
                    cmd = ToolCmd::ToggleXray;
                }
                let gost_lbl = if mode == HubAction::NewGost { gost_kind.title() } else { "ГОСТ" };
                if ui.button(gost_lbl).on_hover_text("Проверка и выравнивание полей/шрифта по ГОСТ, ISO, APA, MLA").clicked() {
                    cmd = ToolCmd::ToggleGost;
                }
                ui.separator();

                if vec_icon_btn(ui, VecIcon::Search, LayerTone::TextBlue, st.find_open, true, "Найти и заменить (Ctrl+F)") { st.find_open = !st.find_open; }
                if vec_icon_btn(ui, VecIcon::Print, LayerTone::Neutral, false, true, "Быстрая печать (Ctrl+P)") { cmd = ToolCmd::QuickPrint; }
                if vec_icon_btn(ui, VecIcon::Pdf, LayerTone::Neutral, false, true, "Экспортировать в PDF") { cmd = ToolCmd::ExportPdf; }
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
        egui::Window::new("Необратимое выжигание данных")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Выделенные области будут физически удалены из текста, таблиц и картинок.");
                ui.colored_label(Color32::from_rgb(190, 45, 45), "Внимание: отменить это действие через Ctrl+Z будет невозможно!");
                ui.add_space(10.0);
                if ui.button(RichText::new("Заменить на █ (сохранить вёрстку)").strong()).clicked() {
                    st.burn_confirm_open = false;
                    cmd = ToolCmd::BurnRedactionsKeep;
                }
                ui.add_space(4.0);
                if ui.button("Вырезать полностью (сдвинуть текст)").clicked() {
                    st.burn_confirm_open = false;
                    cmd = ToolCmd::BurnRedactionsCut;
                }
                ui.add_space(4.0);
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
    let q_chars: Vec<_> = doc.search_query.to_lowercase().chars().collect();
    if q_chars.is_empty() {
        return out;
    }
    for (bi, b) in doc.blocks.iter().enumerate() {
        if let DocBlock::Para(p) = b {
            let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
            let t_chars: Vec<_> = text.to_lowercase().chars().collect();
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
