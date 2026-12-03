use crate::clipboard::{
    copy_selection, paste_clipboard, set_align_for_selection, set_role_for_selection,
    style_selection, style_selection_ex,
};
use crate::fonts::available_font_families;
use crate::home_hub::HubAction;
use crate::i18n::Lang;
use crate::model::{BlockRole, DocBlock, DocumentState, TableBlock, TextAlign};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy)]
enum Glyph {
    Open,
    Save,
    Clear,
    Copy,
    Paste,
    Undo,
    Bold,
    Italic,
    ResetColor,
    AlignL,
    AlignC,
    AlignR,
    AlignJ,
    Heading,
    Body,
    Img,
    Table,
    Xray,
    Gost,
    Search,
    Print,
    Redact,
    Burn,
    Wand,
    Merge,
    Impose,
    Rotate,
    ScanPdf,
    VecPdf,
}
#[derive(Default)]
pub struct ToolbarActions {
    pub open_clicked: bool,
    pub save_clicked: bool,
    pub clear_clicked: bool,
    pub img_clicked: bool,
    pub stamp_clicked: bool,
    pub wand_clicked: bool,
    pub rotate_clicked: bool,
    pub burn_keep: bool,
    pub burn_cut: bool,
    pub clear_redactions: bool,
    pub scan_pdf_clicked: bool,
    pub merge_clicked: bool,
    pub impose_clicked: bool,
    pub print_clicked: bool,
    pub layout_dirty: bool,
    pub toggle_lang: bool,
}

pub struct ToolbarState {
    pub font_name: String,
    pub font_pt: f32,
    pub text_rgb: [u8; 3],
    pub show_find: bool,
    pub find_text: String,
    pub repl_text: String,
    pub show_tbl_pop: bool,
    pub tbl_rows: usize,
    pub tbl_cols: usize,
    pub tbl_borders: bool,
    pub xray_open: bool,
    pub gost_open: bool,
    pub gost_preset_idx: usize,
    pub burn_confirm_open: bool,
}

impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            font_name: "PT Astra Serif".into(),
            font_pt: 14.0,
            text_rgb: [18, 20, 26],
            show_find: false,
            find_text: String::new(),
            repl_text: String::new(),
            show_tbl_pop: false,
            tbl_rows: 3,
            tbl_cols: 3,
            tbl_borders: true,
            xray_open: false,
            gost_open: false,
            gost_preset_idx: 0,
            burn_confirm_open: false,
        }
    }
}
fn icon_btn(ui: &mut egui::Ui, g: Glyph, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), egui::Sense::click());
    let bg = if active {
        Color32::from_rgb(219, 234, 254)
    } else if resp.hovered() {
        Color32::from_rgb(226, 232, 240)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        Color32::from_rgb(29, 78, 216)
    } else {
        Color32::from_rgb(51, 65, 85)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    let p = ui.painter();
    let c = rect.center();
    let s = Stroke::new(1.5_f32, fg);
    match g {
        Glyph::Open => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(13.0, 9.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 6.0, c.y - 3.0), Pos2::new(c.x - 2.0, c.y - 5.0)], s);
        }
        Glyph::Save => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(12.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
            p.rect_filled(Rect::from_center_size(c - Vec2::new(0.0, 3.0), Vec2::new(6.0, 4.0)), CornerRadius::ZERO, fg);
        }
        Glyph::Clear => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(9.0, 10.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x - 6.0, c.y - 4.0), Pos2::new(c.x + 6.0, c.y - 4.0)], s);
        }
        Glyph::Copy => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(-1.5, -1.5), Vec2::new(8.0, 9.0)), CornerRadius::ZERO, s, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(2.0, 2.0), Vec2::new(8.0, 9.0)), CornerRadius::ZERO, s, egui::StrokeKind::Middle);
        }
        Glyph::Paste => {
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(10.0, 11.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
            p.rect_filled(Rect::from_center_size(c - Vec2::new(0.0, 5.0), Vec2::new(5.0, 2.5)), CornerRadius::ZERO, fg);
        }
        Glyph::Undo => {
            p.line_segment([Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 4.0, c.y)], s);
            p.line_segment([Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x - 1.5, c.y - 3.5)], s);
            p.line_segment([Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x - 1.5, c.y + 3.5)], s);
        }
        Glyph::Bold => { p.text(c, egui::Align2::CENTER_CENTER, "B", egui::FontId::proportional(14.0), fg); }
        Glyph::Italic => { p.text(c, egui::Align2::CENTER_CENTER, "I", egui::FontId::proportional(14.0), fg); }
        Glyph::ResetColor => { p.text(c, egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(13.0), Color32::from_rgb(20, 20, 24)); }
        Glyph::AlignL | Glyph::AlignC | Glyph::AlignR | Glyph::AlignJ => {
            for (i, dy) in [-4.0, -1.3, 1.4, 4.1].iter().enumerate() {
                let w = if matches!(g, Glyph::AlignJ) || i % 2 == 0 { 12.0 } else { 8.0 };
                let x0 = match g {
                    Glyph::AlignC => c.x - w * 0.5,
                    Glyph::AlignR => c.x + 6.0 - w,
                    _ => c.x - 6.0,
                };
                p.line_segment([Pos2::new(x0, c.y + dy), Pos2::new(x0 + w, c.y + dy)], s);
            }
        }
        Glyph::Heading => { p.text(c, egui::Align2::CENTER_CENTER, "H1", egui::FontId::proportional(11.5), fg); }
        Glyph::Body => { p.text(c, egui::Align2::CENTER_CENTER, "T", egui::FontId::proportional(13.0), fg); }
        Glyph::Img => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(13.0, 10.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
            p.circle_filled(c + Vec2::new(-3.0, -2.0), 1.5, fg);
        }
        Glyph::Table => {
            let r = Rect::from_center_size(c, Vec2::new(12.0, 10.0));
            p.rect_stroke(r, CornerRadius::ZERO, s, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)], s);
            p.line_segment([Pos2::new(r.min.x, c.y), Pos2::new(r.max.x, c.y)], s);
        }
        Glyph::Xray => {
            p.circle_stroke(c, 5.5, Stroke::new(1.5_f32, Color32::from_rgb(220, 38, 38)));
            p.line_segment([Pos2::new(c.x, c.y - 2.5), Pos2::new(c.x, c.y + 2.5)], Stroke::new(1.5_f32, Color32::from_rgb(220, 38, 38)));
        }
        Glyph::Gost => { p.text(c, egui::Align2::CENTER_CENTER, "STD", egui::FontId::proportional(9.5), fg); }
        Glyph::Search => {
            p.circle_stroke(c - Vec2::new(1.5, 1.5), 4.0, s);
            p.line_segment([Pos2::new(c.x + 1.5, c.y + 1.5), Pos2::new(c.x + 5.5, c.y + 5.5)], s);
        }
        Glyph::Print => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::new(12.0, 7.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
            p.rect_filled(Rect::from_center_size(c - Vec2::new(0.0, 4.5), Vec2::new(8.0, 3.0)), CornerRadius::ZERO, fg);
        }
        Glyph::Redact => { p.rect_filled(Rect::from_center_size(c, Vec2::new(13.0, 8.0)), CornerRadius::same(1), Color32::from_rgb(15, 15, 18)); }
        Glyph::Burn => {
            p.circle_filled(c + Vec2::new(0.0, 1.5), 4.5, Color32::from_rgb(220, 38, 38));
            p.line_segment([Pos2::new(c.x, c.y - 5.5), Pos2::new(c.x, c.y + 2.0)], Stroke::new(2.0_f32, Color32::from_rgb(249, 115, 22)));
        }
        Glyph::Wand => {
            p.line_segment([Pos2::new(c.x - 5.0, c.y + 5.0), Pos2::new(c.x + 3.0, c.y - 3.0)], s);
            p.circle_filled(c + Vec2::new(4.0, -4.0), 1.8, Color32::from_rgb(37, 99, 235));
        }
        Glyph::Merge => {
            p.rect_stroke(Rect::from_center_size(c - Vec2::new(2.5, 1.5), Vec2::new(7.0, 9.0)), CornerRadius::ZERO, s, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(2.5, 1.5), Vec2::new(7.0, 9.0)), CornerRadius::ZERO, s, egui::StrokeKind::Middle);
        }
        Glyph::Impose => {
            let r = Rect::from_center_size(c, Vec2::new(13.0, 9.0));
            p.rect_stroke(r, CornerRadius::ZERO, s, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)], s);
        }
        Glyph::Rotate => {
            p.circle_stroke(c, 4.5, s);
            p.line_segment([Pos2::new(c.x + 2.5, c.y - 5.0), Pos2::new(c.x + 5.0, c.y - 2.0)], s);
        }
        Glyph::ScanPdf => { p.text(c, egui::Align2::CENTER_CENTER, "SCN", egui::FontId::proportional(9.5), fg); }
        Glyph::VecPdf => { p.text(c, egui::Align2::CENTER_CENTER, "PDF", egui::FontId::proportional(9.5), fg); }
    }
    resp.on_hover_text(tip).clicked()
}
#[allow(clippy::too_many_arguments)]
pub fn draw_tabs(
    ui: &mut egui::Ui,
    tabs: &[DocumentState],
    active: &mut usize,
    new_tab: &mut bool,
    close_tab: &mut Option<usize>,
    go_home: &mut bool,
    mode: &mut HubAction,
    lang: Lang,
    toggle_lang: &mut bool,
) {
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(egui::RichText::new(format!("⌂ {}", lang.all_tools())).size(11.5))
                    .fill(Color32::from_rgb(241, 245, 249)),
            )
            .clicked()
        {
            *go_home = true;
        }
        ui.separator();
        for (i, d) in tabs.iter().enumerate() {
            let sel = i == *active;
            if ui.selectable_label(sel, d.title.as_str()).clicked() {
                *active = i;
            }
            if tabs.len() > 1 && ui.small_button("×").clicked() {
                *close_tab = Some(i);
            }
            ui.add_space(4.0);
        }
        if ui.button("+").on_hover_text(lang.new_tab_tip()).clicked() {
            *new_tab = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(lang.badge()).strong().size(11.0))
                        .fill(Color32::from_rgb(226, 232, 240)),
                )
                .on_hover_text("Switch language (EN / RU)")
                .clicked()
            {
                *toggle_lang = true;
            }
            ui.separator();
            let is_std = matches!(*mode, HubAction::Gost | HubAction::Merge);
            let is_red = matches!(*mode, HubAction::RedactScan);
            let is_ed = !is_std && !is_red;
            if ui.selectable_label(is_std, lang.mode_standards()).clicked() {
                *mode = HubAction::Gost;
            }
            if ui.selectable_label(is_red, lang.mode_redact()).clicked() {
                *mode = HubAction::RedactScan;
            }
            if ui.selectable_label(is_ed, lang.mode_editor()).clicked() {
                *mode = HubAction::NewDoc;
            }
        });
    });
}
pub fn draw_toolbar(
    ui: &mut egui::Ui,
    mode: HubAction,
    st: &mut ToolbarState,
    doc: &mut DocumentState,
    redact_mode: &mut bool,
    lang: Lang,
) -> ToolbarActions {
    let mut act = ToolbarActions::default();
    if let Some(DocBlock::Para(p)) = doc.blocks.get(doc.cursor_block) {
        if let Some(r) = p.runs.first() {
            st.font_name = r.font_name.clone();
            st.font_pt = r.font_size_pt;
            st.text_rgb = r.color.unwrap_or([18, 20, 26]);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        act.open_clicked = icon_btn(ui, Glyph::Open, false, lang.tip_open());
        act.save_clicked = icon_btn(ui, Glyph::Save, false, lang.tip_save());
        act.clear_clicked = icon_btn(ui, Glyph::Clear, false, lang.tip_clear());
        ui.separator();

        match mode {
            HubAction::Merge => {
                act.merge_clicked = icon_btn(ui, Glyph::Merge, false, lang.tip_merge());
                act.impose_clicked = icon_btn(ui, Glyph::Impose, false, lang.tip_impose());
                act.img_clicked = icon_btn(ui, Glyph::Img, false, lang.tip_add_scan());
                act.rotate_clicked = icon_btn(ui, Glyph::Rotate, false, lang.tip_rotate());
                ui.separator();
                act.scan_pdf_clicked = icon_btn(ui, Glyph::ScanPdf, false, lang.tip_scan_pdf());
            }
            HubAction::RedactScan => {
                act.stamp_clicked = icon_btn(ui, Glyph::Img, false, lang.tip_add_stamp());
                act.wand_clicked = icon_btn(ui, Glyph::Wand, false, lang.tip_wand());
                act.rotate_clicked = icon_btn(ui, Glyph::Rotate, false, lang.tip_rotate());
                ui.separator();
                if icon_btn(ui, Glyph::Redact, *redact_mode, lang.tip_redact()) {
                    *redact_mode = !*redact_mode;
                }
                if icon_btn(ui, Glyph::Burn, !doc.redactions.is_empty(), lang.tip_burn()) && !doc.redactions.is_empty() {
                    st.burn_confirm_open = true;
                }
                if !doc.redactions.is_empty() && icon_btn(ui, Glyph::Clear, false, lang.tip_clear_red()) {
                    act.clear_redactions = true;
                }
                ui.separator();
                act.scan_pdf_clicked = icon_btn(ui, Glyph::ScanPdf, false, lang.tip_scan_pdf());
                act.save_clicked |= icon_btn(ui, Glyph::VecPdf, false, lang.tip_vec_pdf());
            }
            HubAction::Gost => {
                if icon_btn(ui, Glyph::Gost, st.gost_open, lang.tip_presets()) {
                    st.gost_open = !st.gost_open;
                }
                ui.separator();
                act.merge_clicked = icon_btn(ui, Glyph::Merge, false, lang.tip_merge());
                act.impose_clicked = icon_btn(ui, Glyph::Impose, false, lang.tip_impose());
                ui.separator();
                if icon_btn(ui, Glyph::Xray, st.xray_open, lang.tip_xray()) {
                    st.xray_open = !st.xray_open;
                }
                act.print_clicked = icon_btn(ui, Glyph::Print, false, lang.tip_print());
            }
            _ => {
                if icon_btn(ui, Glyph::Copy, false, lang.tip_copy()) { copy_selection(doc); }
                if icon_btn(ui, Glyph::Paste, false, lang.tip_paste()) { paste_clipboard(doc); act.layout_dirty = true; }
                if icon_btn(ui, Glyph::Undo, false, lang.tip_undo()) && doc.undo() { act.layout_dirty = true; }
                ui.separator();
                let families = available_font_families();
                let mut f_sel = st.font_name.clone();
                egui::ComboBox::from_id_salt("mtk_font").selected_text(&f_sel).width(118.0).show_ui(ui, |ui| {
                    for f in &families { ui.selectable_value(&mut f_sel, f.clone(), f); }
                });
                if f_sel != st.font_name {
                    doc.push_undo();
                    st.font_name = f_sel.clone();
                    style_selection(doc, Some(f_sel), None, false, false);
                    act.layout_dirty = true;
                }
                let mut s_sel = st.font_pt;
                egui::ComboBox::from_id_salt("mtk_size").selected_text(format!("{} pt", s_sel as i32)).width(58.0).show_ui(ui, |ui| {
                    for sz in [10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 22.0] {
                        ui.selectable_value(&mut s_sel, sz, format!("{} pt", sz as i32));
                    }
                });
                if (s_sel - st.font_pt).abs() > 0.1 {
                    doc.push_undo();
                    st.font_pt = s_sel;
                    style_selection(doc, None, Some(s_sel), false, false);
                    act.layout_dirty = true;
                }
                if icon_btn(ui, Glyph::Bold, false, lang.tip_bold()) {
                    doc.push_undo(); style_selection(doc, None, None, true, false); act.layout_dirty = true;
                }
                if icon_btn(ui, Glyph::Italic, false, lang.tip_italic()) {
                    doc.push_undo(); style_selection(doc, None, None, false, true); act.layout_dirty = true;
                }
                if ui.color_edit_button_srgb(&mut st.text_rgb).on_hover_text(lang.tip_text_color()).changed() {
                    style_selection_ex(doc, None, None, false, false, Some(Some(st.text_rgb)));
                    act.layout_dirty = true;
                }
                if icon_btn(ui, Glyph::ResetColor, false, lang.tip_reset_color()) {
                    st.text_rgb = [18, 20, 26];
                    style_selection_ex(doc, None, None, false, false, Some(None));
                    act.layout_dirty = true;
                }
                ui.separator();
                if icon_btn(ui, Glyph::AlignL, false, lang.tip_align_l()) { set_align_for_selection(doc, TextAlign::Left); act.layout_dirty = true; }
                if icon_btn(ui, Glyph::AlignC, false, lang.tip_align_c()) { set_align_for_selection(doc, TextAlign::Center); act.layout_dirty = true; }
                if icon_btn(ui, Glyph::AlignR, false, lang.tip_align_r()) { set_align_for_selection(doc, TextAlign::Right); act.layout_dirty = true; }
                if icon_btn(ui, Glyph::AlignJ, false, lang.tip_align_j()) { set_align_for_selection(doc, TextAlign::Justify); act.layout_dirty = true; }
                ui.separator();
                if icon_btn(ui, Glyph::Heading, false, lang.tip_heading()) {
                    set_role_for_selection(doc, BlockRole::Heading, TextAlign::Center);
                    style_selection(doc, None, Some(16.0), false, false);
                    act.layout_dirty = true;
                }
                if icon_btn(ui, Glyph::Body, false, lang.tip_body()) {
                    set_role_for_selection(doc, BlockRole::Body, TextAlign::Left);
                    style_selection(doc, None, Some(14.0), false, false);
                    act.layout_dirty = true;
                }
                ui.separator();
                act.img_clicked = icon_btn(ui, Glyph::Img, false, lang.tip_insert_img());
                if icon_btn(ui, Glyph::Table, st.show_tbl_pop, lang.tip_insert_tbl()) { st.show_tbl_pop = !st.show_tbl_pop; }
                ui.separator();
                if icon_btn(ui, Glyph::Xray, st.xray_open, lang.tip_xray()) { st.xray_open = !st.xray_open; }
                if icon_btn(ui, Glyph::Gost, st.gost_open, lang.tip_presets()) { st.gost_open = !st.gost_open; }
                if icon_btn(ui, Glyph::Search, st.show_find, lang.tip_search()) { st.show_find = !st.show_find; }
                act.print_clicked = icon_btn(ui, Glyph::Print, false, lang.tip_print());
            }
        }
    });
    if st.show_find {
        ui.horizontal(|ui| {
            ui.label(lang.lbl_find());
            if ui.text_edit_singleline(&mut st.find_text).changed() {
                doc.search_query = st.find_text.clone();
            }
            if ui.button(lang.btn_next()).clicked() && !st.find_text.is_empty() {
                let q = st.find_text.to_lowercase();
                let n = doc.blocks.len();
                for step in 1..=n {
                    let bi = (doc.cursor_block + step) % n;
                    if let Some(DocBlock::Para(p)) = doc.blocks.get(bi) {
                        let full: String = p.runs.iter().map(|r| r.text.as_str()).collect();
                        if let Some(byte_pos) = full.to_lowercase().find(&q) {
                            let c0 = full.get(..byte_pos).unwrap_or("").chars().count();
                            let c1 = c0 + st.find_text.chars().count();
                            doc.anchor = Some((bi, c0));
                            doc.cursor_block = bi;
                            doc.cursor_char = c1;
                            break;
                        }
                    }
                }
            }
            ui.label(lang.lbl_replace());
            ui.text_edit_singleline(&mut st.repl_text);
            if ui.button(lang.btn_replace()).clicked() && !st.find_text.is_empty() {
                doc.push_undo();
                for b in &mut doc.blocks {
                    if let DocBlock::Para(p) = b {
                        for r in &mut p.runs {
                            if r.text.contains(&st.find_text) {
                                r.text = r.text.replace(&st.find_text, &st.repl_text);
                            }
                        }
                    }
                }
                act.layout_dirty = true;
            }
        });
    }
    if st.show_tbl_pop {
        ui.horizontal(|ui| {
            ui.label(lang.lbl_rows());
            ui.add(egui::DragValue::new(&mut st.tbl_rows).range(1..=20));
            ui.label(lang.lbl_cols());
            ui.add(egui::DragValue::new(&mut st.tbl_cols).range(1..=10));
            ui.checkbox(&mut st.tbl_borders, lang.chk_borders());
            if ui.button(lang.btn_insert_tbl()).clicked() {
                doc.push_undo();
                let cw = doc.geom.canvas_w_mm() / st.tbl_cols.max(1) as f32;
                doc.blocks.insert(
                    (doc.cursor_block + 1).min(doc.blocks.len()),
                    DocBlock::Table(TableBlock {
                        rows: vec![vec![String::new(); st.tbl_cols]; st.tbl_rows],
                        col_widths_mm: vec![cw; st.tbl_cols],
                        borders: st.tbl_borders,
                    }),
                );
                st.show_tbl_pop = false;
                act.layout_dirty = true;
            }
        });
    }
    if st.burn_confirm_open {
        let mut open = st.burn_confirm_open;
        egui::Window::new(lang.burn_win_title())
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                ui.label(lang.burn_desc());
                ui.colored_label(Color32::from_rgb(220, 38, 38), lang.burn_warn());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(lang.burn_keep()).clicked() {
                        act.burn_keep = true;
                        st.burn_confirm_open = false;
                    }
                    if ui.button(lang.burn_cut()).clicked() {
                        act.burn_cut = true;
                        st.burn_confirm_open = false;
                    }
                    if ui.button(lang.btn_cancel()).clicked() {
                        st.burn_confirm_open = false;
                    }
                });
            });
        st.burn_confirm_open = open;
    }
    act
}

