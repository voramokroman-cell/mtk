use crate::clipboard::{
    copy_selection, delete_selection, paste_clipboard, set_role_for_selection, style_selection,
};
use crate::gost::{apply_gost, GostKind, ALL_STANDARDS};
use crate::model::{BlockRole, DocumentState, PageGeometry, TextAlign};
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
pub fn draw_toolbar(
    ctx: &egui::Context,
    tabs: &[String],
    active_tab: usize,
    doc: &mut DocumentState,
    st: &mut ToolbarState,
) -> Option<ToolCmd> {
    let mut cmd = None;
    egui::TopBottomPanel::top("tabs_bar").frame(egui::Frame::NONE.fill(Color32::from_rgb(240,242,245)).inner_margin(egui::Margin::symmetric(8,4))).show(ctx,|ui|{ui.horizontal(|ui|{if ui.button("\u{2302}").on_hover_text("\u{041D}\u{0430} \u{0441}\u{0442}\u{0430}\u{0440}\u{0442}\u{043E}\u{0432}\u{044B}\u{0439} \u{044D}\u{043A}\u{0440}\u{0430}\u{043D}").clicked(){cmd=Some(ToolCmd::GoHome);}ui.add_space(4.0);for(i,title)in tabs.iter().enumerate(){let act=i==active_tab;let fill=if act{Color32::WHITE}else{Color32::TRANSPARENT};let stroke=if act{Stroke::new(1.0,Color32::from_rgb(215,220,228))}else{Stroke::NONE};egui::Frame::NONE.fill(fill).stroke(stroke).corner_radius(CornerRadius::same(6)).inner_margin(egui::Margin::symmetric(8,3)).show(ui,|ui|{ui.horizontal(|ui|{if ui.selectable_label(act,title).clicked(){cmd=Some(ToolCmd::SwitchTab(i));}if tabs.len()>1&&ui.small_button("\u{00D7}").clicked(){cmd=Some(ToolCmd::CloseTab(i));}});});}if ui.button("+").on_hover_text("\u{041D}\u{043E}\u{0432}\u{0430}\u{044F} \u{0432}\u{043A}\u{043B}\u{0430}\u{0434}\u{043A}\u{0430}").clicked(){cmd=Some(ToolCmd::NewTab);}});});
    egui::TopBottomPanel::top("menu_bar").frame(egui::Frame::NONE.fill(Color32::WHITE).stroke(Stroke::new(1.0,Color32::from_rgb(225,228,234))).inner_margin(egui::Margin::symmetric(10,5))).show(ctx,|ui|{ui.horizontal_wrapped(|ui|{ui.menu_button("\u{0424}\u{0430}\u{0439}\u{043B}",|ui|{if ui.button("\u{041D}\u{043E}\u{0432}\u{0430}\u{044F} \u{0432}\u{043A}\u{043B}\u{0430}\u{0434}\u{043A}\u{0430} (Ctrl+N)").clicked(){cmd=Some(ToolCmd::NewTab);ui.close_menu();}if ui.button("\u{041E}\u{0442}\u{043A}\u{0440}\u{044B}\u{0442}\u{044C}... (Ctrl+O)").clicked(){cmd=Some(ToolCmd::OpenFile);ui.close_menu();}if ui.button("\u{0417}\u{0430}\u{043A}\u{0440}\u{044B}\u{0442}\u{044C} \u{0434}\u{043E}\u{043A}\u{0443}\u{043C}\u{0435}\u{043D}\u{0442}").clicked(){cmd=Some(ToolCmd::CloseDoc);ui.close_menu();}ui.separator();if ui.button("\u{0421}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0438}\u{0442}\u{044C} (Ctrl+S)").clicked(){cmd=Some(ToolCmd::Save);ui.close_menu();}if ui.button("\u{0421}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0438}\u{0442}\u{044C} \u{043A}\u{0430}\u{043A}...").clicked(){cmd=Some(ToolCmd::SaveAs);ui.close_menu();}if ui.button("\u{042D}\u{043A}\u{0441}\u{043F}\u{043E}\u{0440}\u{0442} \u{0432} PDF...").clicked(){cmd=Some(ToolCmd::ExportPdf);ui.close_menu();}ui.separator();if ui.button("\u{0412}\u{0441}\u{0442}\u{0430}\u{0432}\u{0438}\u{0442}\u{044C} \u{043A}\u{0430}\u{0440}\u{0442}\u{0438}\u{043D}\u{043A}\u{0443}...").clicked(){cmd=Some(ToolCmd::InsertImg);ui.close_menu();}});ui.menu_button("\u{0418}\u{0437}\u{043C}\u{0435}\u{043D}\u{0438}\u{0442}\u{044C}",|ui|{if ui.button("\u{041E}\u{0442}\u{043C}\u{0435}\u{043D}\u{0438}\u{0442}\u{044C} (Ctrl+Z)").clicked(){doc.undo();ui.close_menu();}if ui.button("\u{0412}\u{044B}\u{0440}\u{0435}\u{0437}\u{0430}\u{0442}\u{044C} (Ctrl+X)").clicked(){copy_selection(doc);delete_selection(doc);ui.close_menu();}if ui.button("\u{041A}\u{043E}\u{043F}\u{0438}\u{0440}\u{043E}\u{0432}\u{0430}\u{0442}\u{044C} (Ctrl+C)").clicked(){copy_selection(doc);ui.close_menu();}if ui.button("\u{0412}\u{0441}\u{0442}\u{0430}\u{0432}\u{0438}\u{0442}\u{044C} (Ctrl+V)").clicked(){paste_clipboard(doc);ui.close_menu();}});ui.menu_button("\u{041F}\u{0440}\u{043E}\u{0441}\u{043C}\u{043E}\u{0442}\u{0440}",|ui|{ui.checkbox(&mut doc.show_margin_guides,"\u{041F}\u{043E}\u{043A}\u{0430}\u{0437}\u{044B}\u{0432}\u{0430}\u{0442}\u{044C} \u{043F}\u{043E}\u{043B}\u{044F} \u{043B}\u{0438}\u{0441}\u{0442}\u{0430}");if ui.button("\u{041D}\u{0430} \u{0441}\u{0442}\u{0430}\u{0440}\u{0442}\u{043E}\u{0432}\u{044B}\u{0439} \u{044D}\u{043A}\u{0440}\u{0430}\u{043D}").clicked(){cmd=Some(ToolCmd::GoHome);ui.close_menu();}});ui.separator();
if !st.is_pdf_mode{egui::ComboBox::from_id_salt("fnt").selected_text(FONTS[st.font_idx]).width(120.0).show_ui(ui,|ui|{for(i,&f)in FONTS.iter().enumerate(){if ui.selectable_value(&mut st.font_idx,i,f).changed(){style_selection(doc,Some(f.into()),None,false,false);}}});egui::ComboBox::from_id_salt("sz").selected_text(format!("{} pt",st.size_pt)).width(58.0).show_ui(ui,|ui|{for &s in SIZES{if ui.selectable_value(&mut st.size_pt,s,format!("{} pt",s)).changed(){style_selection(doc,None,Some(s),false,false);}}});if ui.button(egui::RichText::new("B").strong()).clicked(){style_selection(doc,None,None,true,false);}if ui.button(egui::RichText::new("I").italics()).clicked(){style_selection(doc,None,None,false,true);}if ui.button("H1").clicked(){set_role_for_selection(doc,BlockRole::Heading,TextAlign::Center);}if ui.button("\u{0422}").clicked(){set_role_for_selection(doc,BlockRole::Body,TextAlign::Left);}if ui.button("\u{0421}\u{043B}\u{0435}\u{0432}\u{0430}").clicked(){set_role_for_selection(doc,BlockRole::Body,TextAlign::Left);}if ui.button("\u{0426}\u{0435}\u{043D}\u{0442}\u{0440}").clicked(){set_role_for_selection(doc,BlockRole::Body,TextAlign::Center);}if ui.button("\u{0421}\u{043F}\u{0440}\u{0430}\u{0432}\u{0430}").clicked(){set_role_for_selection(doc,BlockRole::Body,TextAlign::Right);}ui.menu_button(egui::RichText::new("\u{0413}\u{041E}\u{0421}\u{0422} / ISO").color(Color32::from_rgb(25,115,210)),|ui|{for &k in ALL_STANDARDS{if ui.button(k.title()).clicked(){apply_gost(doc,k);ui.close_menu();}}ui.separator();if ui.button("\u{041F}\u{0440}\u{043E}\u{0432}\u{0435}\u{0440}\u{043A}\u{0430} \u{0441}\u{0442}\u{0430}\u{043D}\u{0434}\u{0430}\u{0440}\u{0442}\u{0430}...").clicked(){cmd=Some(ToolCmd::ToggleGost);ui.close_menu();}});if ui.button("\u{041A}\u{0430}\u{0440}\u{0442}\u{0438}\u{043D}\u{043A}\u{0430}").clicked(){cmd=Some(ToolCmd::InsertImg);}if ui.button("↻ Поворот листа").on_hover_text("Нажмите на лист, затем нажмите сюда — лист мгновенно сменит ориентацию (Книжная ↔ Альбомная)").clicked(){cmd=Some(ToolCmd::RotateActivePage);}ui.separator();let tip="\u{0414}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{043D}\u{043E} \u{0432} \u{0440}\u{0435}\u{0436}\u{0438}\u{043C}\u{0435} PDF";dim_btn(ui,"\u{0421}\u{0431}\u{043E}\u{0440}\u{043A}\u{0430} PDF",tip);dim_btn(ui,"\u{0428}\u{0442}\u{0430}\u{043C}\u{043F} \u{0432} PDF",tip);}else{let tip="\u{0414}\u{043E}\u{0441}\u{0442}\u{0443}\u{043F}\u{043D}\u{043E} \u{0432} \u{0440}\u{0435}\u{0436}\u{0438}\u{043C}\u{0435} \u{0420}\u{0435}\u{0434}\u{0430}\u{043A}\u{0442}\u{043E}\u{0440}\u{0430}";dim_btn(ui,FONTS[st.font_idx],tip);dim_btn(ui,"B",tip);dim_btn(ui,"I",tip);ui.separator();if ui.button("\u{0428}\u{0442}\u{0430}\u{043C}\u{043F} / \u{041F}\u{0435}\u{0447}\u{0430}\u{0442}\u{044C}").clicked(){cmd=Some(ToolCmd::InsertImg);}if ui.button(egui::RichText::new("\u{0421}\u{043E}\u{0445}\u{0440}\u{0430}\u{043D}\u{0438}\u{0442}\u{044C} \u{0432} PDF").strong().color(Color32::from_rgb(200,55,40))).clicked(){cmd=Some(ToolCmd::ExportPdf);}}ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.button("\u{2699}").clicked(){st.show_settings=!st.show_settings;}if ui.selectable_label(st.is_pdf_mode,"PDF").clicked(){cmd=Some(ToolCmd::TogglePdfMode(true));}if ui.selectable_label(!st.is_pdf_mode,"\u{0420}\u{0435}\u{0434}\u{0430}\u{043A}\u{0442}\u{043E}\u{0440}").clicked(){cmd=Some(ToolCmd::TogglePdfMode(false));}});});});
    if st.show_settings {
        egui::Window::new("\u{041F}\u{0430}\u{0440}\u{0430}\u{043C}\u{0435}\u{0442}\u{0440}\u{044B} \u{043B}\u{0438}\u{0441}\u{0442}\u{0430}").open(&mut st.show_settings).resizable(false).show(ctx,|ui|{for &k in ALL_STANDARDS{if ui.button(k.title()).clicked(){apply_gost(doc,k);}}ui.checkbox(&mut doc.show_margin_guides,"\u{041F}\u{043E}\u{043A}\u{0430}\u{0437}\u{044B}\u{0432}\u{0430}\u{0442}\u{044C} \u{043B}\u{0438}\u{043D}\u{0438}\u{0438} \u{043F}\u{043E}\u{043B}\u{0435}\u{0439}");});
    }
    cmd
}
