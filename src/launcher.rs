use crate::artist_v2::{ArtistV2, BASE_ZOOM};
use crate::docx_io::save_docx;
use crate::fonts::measure_glyph_mm;
use crate::gost::draw_gost_window;
use crate::home_hub::{draw_home_hub, HubAction};
use crate::i18n::{strings, Lang};
use crate::io_guard::{open_any, save_any};
use crate::io_mtk::{decode_zip_image, save_mtk};
use crate::model::{DocBlock, DocumentState, ImageLayer};
use crate::mtk_layout::build_mtk_sheets;
use crate::panels::{show_left_pages_panel, show_right_inspector_panel, PanelAction};
use crate::pdf_io::{export_sheets_to_pdf, save_pdf};
use crate::raster_ops::{
     burn_redactions_permanent, export_as_scan_pdf, impose_2up_a5_to_a4,
    rotate_image_90, strip_stamp_background,
};
use crate::toolbar::{draw_tabs, draw_toolbar, ToolbarState};
use crate::xray::draw_xray_window;
use eframe::egui::{self, Color32};
use std::path::{Path, PathBuf};

pub struct MtkApp {
    pub lang: Lang,
    pub show_hub: bool,
    pub mode: HubAction,
    pub tabs: Vec<DocumentState>,
    pub artists: Vec<ArtistV2>,
    pub active: usize,
    pub recent: Vec<PathBuf>,
    pub status: String,
    pub tb: ToolbarState,
    pub ui_init_done: bool,
}
impl MtkApp {
    pub fn new(cli_path: Option<PathBuf>) -> Self {
        let lang = Lang::detect_system();
        let mut recent = Vec::new();
        let mut tabs = vec![DocumentState::new_notepad()];
        let mut artists = vec![ArtistV2::default()];
        let mut show_hub = true;
        if let Some(p) = cli_path {
            if p.exists() {
                if let Ok(d) = open_any(&p, lang) {
                    recent.push(p);
                    tabs[0] = d;
                    artists[0].read_only_viewer = true;
                    artists[0].show_xray_overlay = true;
                    show_hub = false;
                }
            }
        }
        Self { lang, show_hub, mode: HubAction::OpenDoc, tabs, artists, active: 0, recent, status: lang.ready().into(), tb: ToolbarState::default(), ui_init_done: false }
    }

    fn open_file_dialog(&mut self, target_mode: Option<HubAction>) {
        let Some(p) = rfd::FileDialog::new()
            .add_filter("Documents", &["pdf", "docx", "mtk", "odt", "rtf", "doc", "csv", "tsv", "txt", "md", "fb2", "epub", "html", "xml", "json"])
            .pick_file()
        else { return; };
        self.open_path(p, target_mode);
    }
    fn open_path(&mut self, p: PathBuf, target_mode: Option<HubAction>) {
        match open_any(&p, self.lang) {
            Ok(doc) => {
                if !self.recent.contains(&p) { self.recent.insert(0, p); }
                self.recent.truncate(8);
                let mut art = ArtistV2::default();
           
                let m = target_mode.unwrap_or(HubAction::OpenDoc);
art.read_only_viewer = true;
art.show_xray_overlay = matches!(m, HubAction::Xray);
art.mark_dirty();
                self.mode = m;
                if matches!(m, HubAction::RedactScan) { art.redact_mode = true; }
                if matches!(m, HubAction::Gost) { self.tb.gost_open = true; }
                if self.show_hub {
                    self.tabs[0] = doc;
                    self.artists[0] = art;
                    self.active = 0;
                    self.show_hub = false;
                } else {
                    self.tabs.push(doc);
                    self.artists.push(art);
                    self.active = self.tabs.len() - 1;
                }
                self.status = self.lang.ready().into();
            }
            Err(e) => { self.status = format!("Error: {e}"); }
        }
    }

    fn merge_files_dialog(&mut self) {
        let Some(files) = rfd::FileDialog::new().add_filter("Documents", &["pdf", "docx", "mtk", "odt", "rtf", "doc", "csv", "txt", "md", "fb2", "epub", "html"]).pick_files() else { return; };
        if files.is_empty() { return; }
        let Some(out) = rfd::FileDialog::new().set_file_name("merged.pdf").add_filter("PDF", &["pdf"]).save_file() else { return; };
        match merge_files_to_pdf(&files, &out, self.lang) {
            Ok(cnt) => self.status = format!("{} ({cnt})", self.lang.merge_done()),
            Err(e) => self.status = format!("Merge error: {e}"),
        }
    }
}
impl eframe::App for MtkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.ui_init_done {
            self.ui_init_done = true;
            ctx.style_mut(|s| {
                s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
                s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
                s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(13.0));
                s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(14.0));
                s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(df) = dropped.first() {
            if let Some(p) = &df.path { self.open_path(p.clone(), None); }
        }
        if self.show_hub {
            let mut act = HubAction::None;
            let mut open_rec: Option<PathBuf> = None;
            let mut toggle_lang = false;
            let has_open = self.tabs.len() > 1 || self.tabs.first().is_some_and(|d| d.source_path.is_some());
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(245, 247, 251))).show(ctx, |ui| {
                act = draw_home_hub(ui, &self.recent, has_open, &mut open_rec, self.lang, &mut toggle_lang);
            });
            if toggle_lang { self.lang = if self.lang == Lang::Ru { Lang::En } else { Lang::Ru }; self.status = self.lang.ready().into(); }
            if let Some(rp) = open_rec { self.open_path(rp, None); return; }
            match act {
                HubAction::None => {}
                HubAction::NewDoc => { self.tabs[0] = DocumentState::new_notepad(); self.artists[0] = ArtistV2::default(); self.active = 0; self.mode = HubAction::NewDoc; self.show_hub = false; }
                HubAction::OpenDoc => self.open_file_dialog(Some(HubAction::OpenDoc)),
                HubAction::RedactScan => self.open_file_dialog(Some(HubAction::RedactScan)),
                HubAction::Gost => self.open_file_dialog(Some(HubAction::Gost)),
                HubAction::Xray => { self.open_file_dialog(Some(HubAction::Xray)); if !self.show_hub { self.tb.xray_open = true; } }

                HubAction::Merge => self.merge_files_dialog(),
                HubAction::BackToEditor => { self.show_hub = false; }
            }
            return;
        }
        let (mut new_tab, mut close_tab, mut go_home, mut toggle_lang) = (false, None, false, false);
        let prev_mode = self.mode;
        egui::TopBottomPanel::top("mtk_tabs_bar").show(ctx, |ui| {
            draw_tabs(ui, &self.tabs, &mut self.active, &mut new_tab, &mut close_tab, &mut go_home, &mut self.mode, self.lang, &mut toggle_lang);
        });
        if toggle_lang { self.lang = if self.lang == Lang::Ru { Lang::En } else { Lang::Ru }; self.status = self.lang.ready().into(); }
        if go_home { self.show_hub = true; return; }
        if let Some(ci) = close_tab {
            if self.tabs.len() > 1 && ci < self.tabs.len() {
                self.tabs.remove(ci);
                self.artists.remove(ci);
                self.active = self.active.min(self.tabs.len().saturating_sub(1));
            }
        }
        if new_tab {
            self.tabs.push(DocumentState::new_notepad());
            self.artists.push(ArtistV2::default());
            self.active = self.tabs.len() - 1;
            self.mode = HubAction::NewDoc;
        }

        let tr = strings(self.lang);
        let idx = self.active.min(self.tabs.len().saturating_sub(1));
        if matches!(self.mode, HubAction::NewDoc) && !matches!(prev_mode, HubAction::NewDoc) {
            self.artists[idx].read_only_viewer = false;
            self.artists[idx].show_edit_warning = false;
        }
        let mut t_act = Default::default();
        egui::TopBottomPanel::top("mtk_toolbar_panel").show(ctx, |ui| {
            t_act = draw_toolbar(ui, self.mode, &mut self.tb, &mut self.tabs[idx], &mut self.artists[idx].redact_mode, self.lang);
        });
        if t_act.toggle_lang { self.lang = if self.lang == Lang::Ru { Lang::En } else { Lang::Ru }; self.status = self.lang.ready().into(); }
        if t_act.open_clicked { self.open_file_dialog(None); }
        let idx = self.active.min(self.tabs.len().saturating_sub(1));
        if t_act.save_clicked {
            if let Some(p) = rfd::FileDialog::new().set_file_name("document.pdf").add_filter("PDF", &["pdf"]).add_filter("DOCX", &["docx"]).add_filter("MTK", &["mtk"]).save_file() {
                self.status = match save_any(&self.tabs[idx], &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") };
            }
        }
        if t_act.clear_clicked {
            self.tabs[idx].push_undo();
            let saved_stack = std::mem::take(&mut self.tabs[idx].undo_stack);
            self.tabs[idx] = DocumentState::new_notepad();
            self.tabs[idx].undo_stack = saved_stack;
            self.artists[idx].read_only_viewer = false;
            self.artists[idx].mark_dirty();
        }
        if t_act.img_clicked || t_act.stamp_clicked {
            if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                if let Ok(bytes) = std::fs::read(&p) {
                    if let Some(DocBlock::Img(mut ib)) = decode_zip_image(&bytes, 35.0, 60.0, 140.0) {
                        ib.page = self.artists[idx].current_page;
                        if t_act.stamp_clicked { ib.layer = ImageLayer::OverlayStamp; strip_stamp_background(&mut ib); }
                        self.tabs[idx].push_undo();
                        self.tabs[idx].blocks.push(DocBlock::Img(ib));
                        self.artists[idx].selected_img = Some(self.tabs[idx].blocks.len() - 1);
                        self.artists[idx].mark_dirty();
                    }
                }
            }
        }
        if t_act.wand_clicked { if let Some(bi) = self.artists[idx].selected_img { if matches!(self.tabs[idx].blocks.get(bi), Some(DocBlock::Img(_))) { self.tabs[idx].push_undo(); if let Some(DocBlock::Img(im)) = self.tabs[idx].blocks.get_mut(bi) { strip_stamp_background(im); } self.artists[idx].mark_dirty(); } } }
        if t_act.rotate_clicked { if let Some(bi) = self.artists[idx].selected_img { if matches!(self.tabs[idx].blocks.get(bi), Some(DocBlock::Img(_))) { self.tabs[idx].push_undo(); if let Some(DocBlock::Img(im)) = self.tabs[idx].blocks.get_mut(bi) { rotate_image_90(im); } self.artists[idx].mark_dirty(); } } }
        if t_act.burn_keep || t_act.burn_cut { let sh = self.artists[idx].to_mtk_sheets(ctx, &self.tabs[idx]); burn_redactions_permanent(&mut self.tabs[idx], &sh, t_act.burn_keep, true); self.artists[idx].mark_dirty(); self.status = self.lang.burn_done().into(); }
        if t_act.clear_redactions { self.tabs[idx].push_undo(); self.tabs[idx].redactions.clear(); }
        if t_act.scan_pdf_clicked { if let Some(p) = rfd::FileDialog::new().set_file_name("scan.pdf").add_filter("PDF", &["pdf"]).save_file() { let sh = self.artists[idx].to_mtk_sheets(ctx, &self.tabs[idx]); self.status = match export_as_scan_pdf(&sh, &self.tabs[idx].redactions, true, &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
        if t_act.merge_clicked { self.merge_files_dialog(); }
        if t_act.impose_clicked { if let Some(p) = rfd::FileDialog::new().set_file_name("2up_a4.pdf").add_filter("PDF", &["pdf"]).save_file() { let sh = impose_2up_a5_to_a4(&self.artists[idx].to_mtk_sheets(ctx, &self.tabs[idx])); self.status = match export_sheets_to_pdf(&sh, &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
        if t_act.print_clicked { let tmp = std::env::temp_dir().join("mtk_quick_print.pdf"); if save_pdf(&self.tabs[idx], &tmp).is_ok() { open_in_os(&tmp); } }
        if t_act.layout_dirty { self.artists[idx].mark_dirty(); }
        let l_act = show_left_pages_panel(ctx, &self.tabs[idx], &mut self.artists[idx], self.lang, &tr);
        let r_act = show_right_inspector_panel(ctx, &mut self.tabs[idx], &mut self.artists[idx], self.lang, &tr);
        for act in [l_act, r_act] {
            match act {
                PanelAction::None => {}
                PanelAction::DeletePage(pi) => {
                    self.tabs[idx].push_undo();
                    self.tabs[idx].blocks.retain(|b| match b { DocBlock::Img(im) => im.page != pi, DocBlock::Para(p) if p.pos_mm.is_some() => p.page != pi, _ => true });
                    self.tabs[idx].pdf_lines.retain(|ln| ln.page != pi);
                    self.tabs[idx].landscape_pages.retain(|&p| p != pi);
                    for p in &mut self.tabs[idx].landscape_pages { if *p > pi { *p -= 1; } }
                    for r in &mut self.tabs[idx].redactions { if r.0 > pi { r.0 -= 1; } }
                    for b in &mut self.tabs[idx].blocks { match b { DocBlock::Para(p) if p.page > pi => p.page -= 1, DocBlock::Img(im) if im.page > pi => im.page -= 1, _ => {} } }
                    for ln in &mut self.tabs[idx].pdf_lines { if ln.page > pi { ln.page -= 1; } }
                    self.artists[idx].mark_dirty();
                }
                PanelAction::ToggleLandscape(pi) => { self.tabs[idx].push_undo(); if let Some(pos) = self.tabs[idx].landscape_pages.iter().position(|&x| x == pi) { self.tabs[idx].landscape_pages.remove(pos); } else { self.tabs[idx].landscape_pages.push(pi); } self.artists[idx].mark_dirty(); }
                PanelAction::PageBreakAtCursor => { self.tabs[idx].push_undo(); let (cb, cc) = (self.tabs[idx].cursor_block, self.tabs[idx].cursor_char); self.tabs[idx].page_breaks.push((cb, cc)); self.artists[idx].mark_dirty(); }
                PanelAction::SaveAsPdf => { if let Some(p) = rfd::FileDialog::new().set_file_name("export.pdf").add_filter("PDF", &["pdf"]).save_file() { self.status = match save_pdf(&self.tabs[idx], &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
                PanelAction::ExportScan(look) => { if let Some(p) = rfd::FileDialog::new().set_file_name("scan.pdf").add_filter("PDF", &["pdf"]).save_file() { let sh = self.artists[idx].to_mtk_sheets(ctx, &self.tabs[idx]); self.status = match export_as_scan_pdf(&sh, &self.tabs[idx].redactions, look, &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
                PanelAction::SaveAsDocx => { if let Some(p) = rfd::FileDialog::new().set_file_name("export.docx").add_filter("DOCX", &["docx"]).save_file() { self.status = match save_docx(&self.tabs[idx], &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
                PanelAction::SaveAsMtk => { if let Some(p) = rfd::FileDialog::new().set_file_name("project.mtk").add_filter("MTK", &["mtk"]).save_file() { self.status = match save_mtk(&self.tabs[idx], &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
                PanelAction::OpenGostWindow => self.tb.gost_open = true,
                PanelAction::OpenXrayWindow => self.tb.xray_open = true,
                PanelAction::SaveImposed2Up(sheets) => { if let Some(p) = rfd::FileDialog::new().set_file_name("2up_a4.pdf").add_filter("PDF", &["pdf"]).save_file() { self.status = match export_sheets_to_pdf(&sheets, &p) { Ok(()) => self.lang.saved_ok().into(), Err(e) => format!("Error: {e}") }; } }
            }
        }
        egui::TopBottomPanel::bottom("mtk_status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.status).size(14.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{}% | {} {} / {}", (self.artists[idx].zoom / BASE_ZOOM * 100.0).round(), self.lang.page_word(), self.artists[idx].current_page + 1, self.artists[idx].sheets.len().max(1))).size(14.0));
                    if ui.button(egui::RichText::new(self.lang.quick_print()).size(14.0)).clicked() { let tmp = std::env::temp_dir().join("mtk_quick_print.pdf"); if save_pdf(&self.tabs[idx], &tmp).is_ok() { open_in_os(&tmp); } }
                });
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(203, 213, 225))).show(ctx, |ui| { self.artists[idx].show(ui, &mut self.tabs[idx], self.lang); });
        draw_xray_window(ctx, &mut self.tb.xray_open, &mut self.tabs[idx], &mut self.status, self.lang);
        let mut gost_dirty = false;
        draw_gost_window(ctx, &mut self.tb.gost_open, &mut self.tb.gost_preset_idx, &mut self.tabs[idx], &mut gost_dirty, &mut self.status, self.lang);
        if gost_dirty { self.artists[idx].mark_dirty(); }
    }
}

fn merge_files_to_pdf(files: &[PathBuf], out: &Path, lang: Lang) -> Result<usize, String> {
    let mut all_sheets = Vec::new();
    let mut count = 0usize;
    for f in files { if let Ok(doc) = open_any(f, lang) { all_sheets.extend(build_mtk_sheets(&doc, &measure_glyph_mm)); count += 1; } }
    if all_sheets.is_empty() { return Err("No readable pages found".into()); }
    export_sheets_to_pdf(&all_sheets, out)?;
    Ok(count)
}

#[allow(unused_variables)]
fn open_in_os(path: &Path) {
    #[cfg(target_os = "windows")]
    { let _ = std::process::Command::new("cmd").args(["/C", "start", "", &path.to_string_lossy()]).spawn(); }
    #[cfg(target_os = "linux")]
    { let _ = std::process::Command::new("xdg-open").arg(path).spawn(); }
    #[cfg(target_os = "macos")]
    { let _ = std::process::Command::new("open").arg(path).spawn(); }
}
