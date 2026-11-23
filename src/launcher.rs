use crate::artist::Artist;
use crate::fonts::EMBEDDED_FONTS;
use crate::gost::{draw_gost_window, GostState};
use crate::home_hub::{draw_home_hub, HubAction};
use crate::io_mtk::{open_document, save_document};
use crate::model::{BlockRole, DocBlock, DocumentState, ImageBlock, PageGeometry};
use crate::pdf_io::export_pdf;
use crate::toolbar::{draw_toolbar, ToolCmd, ToolbarState};
use eframe::egui;
use std::path::PathBuf;

struct TabDoc {
    doc: DocumentState,
    cur_path: Option<PathBuf>,
}

pub struct MtkApp {
    tabs: Vec<TabDoc>,
    active: usize,
    show_home: bool,
    recents: Vec<PathBuf>,
    artist: Artist,
    tb: ToolbarState,
    gost: GostState,
}
impl MtkApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        load_fonts(&cc.egui_ctx);
        Self {
            tabs: vec![TabDoc {
                doc: DocumentState::new_notepad(),
                cur_path: None,
            }],
            active: 0,
            show_home: true,
            recents: Vec::new(),
            artist: Artist::default(),
            tb: ToolbarState::default(),
            gost: GostState::default(),
        }
    }
    fn push_recent(&mut self, p: &PathBuf) {
        self.recents.retain(|x| x != p);
        self.recents.insert(0, p.clone());
        self.recents.truncate(5);
    }
    fn open_path(&mut self, p: PathBuf, pdf_mode: bool) {
        if let Ok(d) = open_document(&p) {
            self.push_recent(&p);
            self.tabs.push(TabDoc {
                doc: d,
                cur_path: Some(p),
            });
            self.active = self.tabs.len() - 1;
            self.show_home = false;
            self.tb.is_pdf_mode = pdf_mode;
            self.artist.tex_cache.clear();
        }
    }
    fn pick_and_open(&mut self, pdf_mode: bool) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Documents", &["mtk", "docx", "docm", "doc", "odt", "txt"])
            .pick_file()
        {
            self.open_path(p, pdf_mode);
        }
    }
    fn save_active(&mut self, save_as: bool) {
        let tab = &mut self.tabs[self.active];
        let base = tab.doc.title.split('.').next().unwrap_or("Document");
        let target = if save_as { None } else { tab.cur_path.clone() }.or_else(|| {
            rfd::FileDialog::new()
                .set_file_name(base)
                .add_filter("MTK", &["mtk"])
                .add_filter("Word DOCX", &["docx"])
                .add_filter("PDF Document", &["pdf"])
                .add_filter("Text TXT", &["txt"])
                .save_file()
        });
        if let Some(p) = target {
            if save_document(&tab.doc, &p).is_ok() {
                tab.doc.title = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Doc.mtk")
                    .into();
                tab.cur_path = Some(p);
            }
        }
    }
    fn merge_files_to_pdf(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Documents", &["docx", "doc", "odt", "mtk", "txt"])
            .pick_files()
        {
            let mut merged: Option<DocumentState> = None;
            for f in files {
                if let Ok(d) = open_document(&f) {
                    if let Some(ref mut m) = merged {
                        m.blocks.extend(d.blocks);
                    } else {
                        merged = Some(d);
                    }
                }
            }
            if let Some(m) = merged {
                if let Some(dst) = rfd::FileDialog::new()
                    .set_file_name("Merged")
                    .add_filter("PDF", &["pdf"])
                    .save_file()
                {
                    let _ = export_pdf(&m, &dst);
                }
            }
        }
    }
    fn export_active_pdf(&mut self) {
        let tab = &self.tabs[self.active];
        let base = tab.doc.title.split('.').next().unwrap_or("Document");
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(base)
            .add_filter("PDF Document", &["pdf"])
            .save_file()
        {
            let _ = export_pdf(&tab.doc, &p);
        }
    }
    fn insert_image(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("IMG", &["png", "jpg", "jpeg"])
            .pick_file()
        {
            if let Ok(img) = image::open(&path) {
                let rgba = img.to_rgba8();
                let (w, h) = (rgba.width() as usize, rgba.height() as usize);
                let w_mm = (w as f32 * 0.264).clamp(15.0, 110.0);
                let tab = &mut self.tabs[self.active];
                tab.doc.push_undo();
                tab.doc.blocks.push(DocBlock::Img(ImageBlock {
                    width_px: w,
                    height_px: h,
                    w_mm,
                    h_mm: w_mm * (h as f32 / w.max(1) as f32),
                    rgba: rgba.into_raw(),
                    page: self.artist.active_page,
                    x_mm: 85.0,
                    y_mm: 70.0,
                }));
            }
        }
    }
    fn run_hub(&mut self, act: HubAction) {
        match act {
            HubAction::NewDoc => {
                self.tabs.push(TabDoc {
                    doc: DocumentState::new_notepad(),
                    cur_path: None,
                });
                self.active = self.tabs.len() - 1;
                self.show_home = false;
                self.tb.is_pdf_mode = false;
            }
            HubAction::OpenFile => self.pick_and_open(false),
            HubAction::NewGost => {
                let mut d = DocumentState::new_notepad();
                d.geom = PageGeometry {
                    margin_left_mm: 30.0,
                    ..PageGeometry::a4()
                };
                d.title = "Документ ГОСТ.mtk".into();
                self.tabs.push(TabDoc {
                    doc: d,
                    cur_path: None,
                });
                self.active = self.tabs.len() - 1;
                self.show_home = false;
                self.tb.is_pdf_mode = false;
            }
            HubAction::ConvertToPdf => {
                if let Some(src) = rfd::FileDialog::new()
                    .add_filter("Documents", &["docx", "doc", "odt", "mtk", "txt"])
                    .pick_file()
                {
                    if let Ok(d) = open_document(&src) {
                        let base = src
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Document");
                        if let Some(dst) = rfd::FileDialog::new()
                            .set_file_name(base)
                            .add_filter("PDF", &["pdf"])
                            .save_file()
                        {
                            let _ = export_pdf(&d, &dst);
                        }
                    }
                }
            }
            HubAction::StampToPdf => self.pick_and_open(true),
            HubAction::MergeToPdf => self.merge_files_to_pdf(),
            HubAction::OpenRecent(i) => {
                if let Some(p) = self.recents.get(i).cloned() {
                    self.open_path(p, false);
                }
            }
        }
    }
}
impl eframe::App for MtkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.show_home {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    if let Some((act, back)) =
                        draw_home_hub(ui, &self.recents, !self.tabs.is_empty())
                    {
                        if back {
                            self.show_home = false;
                        } else {
                            self.run_hub(act);
                        }
                    }
                });
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::O)) {
            self.pick_and_open(self.tb.is_pdf_mode);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_active(false);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::N)) {
            self.run_hub(HubAction::NewDoc);
        }
        let titles: Vec<String> = self.tabs.iter().map(|t| t.doc.title.clone()).collect();
        if let Some(cmd) = draw_toolbar(
            ctx,
            &titles,
            self.active,
            &mut self.tabs[self.active].doc,
            &mut self.tb,
        ) {
            match cmd {
                ToolCmd::GoHome => self.show_home = true,
                ToolCmd::ToggleGost => self.gost.open = !self.gost.open,
                ToolCmd::RotateActivePage => {
                    let p = self.artist.active_page;
                    let d = &mut self.tabs[self.active].doc;
                    d.push_undo();
                    d.page_breaks.clear();
                    if let Some(pos) = d.landscape_pages.iter().position(|&x| x == p) {
                        d.landscape_pages.remove(pos);
                    } else {
                        d.landscape_pages.push(p);
                    }
                }
                ToolCmd::NewTab => self.run_hub(HubAction::NewDoc),
                ToolCmd::CloseTab(i) => {
                    if self.tabs.len() > 1 {
                        self.tabs.remove(i);
                        if self.active >= self.tabs.len() {
                            self.active = self.tabs.len() - 1;
                        }
                    }
                }
                ToolCmd::SwitchTab(i) => {
                    self.active = i;
                }
                ToolCmd::OpenFile => self.pick_and_open(self.tb.is_pdf_mode),
                ToolCmd::CloseDoc => {
                    self.tabs[self.active] = TabDoc {
                        doc: DocumentState::new_notepad(),
                        cur_path: None,
                    };
                }
                ToolCmd::Save => self.save_active(false),
                ToolCmd::SaveAs => self.save_active(true),
                ToolCmd::ExportPdf => self.export_active_pdf(),
                ToolCmd::MergeToPdf => self.merge_files_to_pdf(),
                ToolCmd::InsertImg => self.insert_image(),
                ToolCmd::TogglePdfMode(m) => {
                    self.tb.is_pdf_mode = m;
                }
            }
        }
        let doc = &mut self.tabs[self.active].doc;
        draw_gost_window(ctx, doc, &mut self.gost);
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            let chars: usize = doc
                .blocks
                .iter()
                .map(|b| match b {
                    DocBlock::Para(p) => p.runs.iter().map(|r| r.text.chars().count()).sum(),
                    _ => 0,
                })
                .sum();
            let role = match doc.blocks.get(doc.cursor_block) {
                Some(DocBlock::Para(p)) => {
                    if p.role == BlockRole::Heading {
                        "Заголовок"
                    } else {
                        "Обычный текст"
                    }
                }
                _ => "",
            };
            let ag = doc
                .geom
                .for_page(self.artist.active_page, &doc.landscape_pages);
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{}  |  Стр. {}, стл. {}  |  {} сим.  |  {}  |  Лист {} ({})  |  {}%",
                    doc.title,
                    doc.cursor_block + 1,
                    doc.cursor_char + 1,
                    chars,
                    role,
                    self.artist.active_page + 1,
                    ag.format_label(),
                    (self.artist.zoom * 100.0).round()
                ));
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.artist.draw_canvas(ui, doc));
    }
}

fn load_fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for ef in EMBEDDED_FONTS {
        f.font_data
            .insert(ef.key.into(), egui::FontData::from_static(ef.bytes).into());
        f.families
            .insert(egui::FontFamily::Name(ef.key.into()), vec![ef.key.into()]);
    }
    if let Some(p) = f.families.get_mut(&egui::FontFamily::Proportional) {
        p.insert(0, "sans_reg".into());
    }
    ctx.set_fonts(f);
}
