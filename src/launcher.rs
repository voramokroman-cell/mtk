use crate::artist::Artist;
use crate::gost::{apply_gost, draw_gost_window, GostKind, GostState};
use crate::home_hub::{draw_home_hub, HubAction};
use crate::io_guard::{open_any, save_any};
use crate::io_mtk::decode_zip_image;
use crate::model::{DocBlock, DocumentState, TableBlock};
use crate::mtk_layout::{build_mtk_sheets, MtkSheet};
use crate::panels::{draw_left_pages_panel, draw_right_inspector_panel, PanelCmd, PanelsState};
use crate::pdf_io::export_sheets_to_pdf;
use crate::toolbar::{draw_tabs, draw_toolbar, ToolCmd, ToolbarState};
use crate::xray::draw_xray_window;
use eframe::egui::{self, Color32, RichText};
use std::borrow::Cow;
use std::path::PathBuf;

pub struct MtkApp {
    pub screen_home: bool,
    pub mode: HubAction,
    pub docs: Vec<DocumentState>,
    pub active: usize,
    pub tb: ToolbarState,
    pub panels: PanelsState,
    pub gost: GostState,
    pub xray_open: bool,
    pub artist: Artist,
    pub status_msg: String,
    pub recent_files: Vec<PathBuf>,
    pub custom_fonts_count: usize,
}
impl MtkApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let custom_fonts_count = crate::fonts::install_fonts(&cc.egui_ctx);
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = Color32::from_rgb(245, 247, 250);
        cc.egui_ctx.set_visuals(visuals);
        Self {
            screen_home: true,
            mode: HubAction::NewDoc,
            docs: vec![DocumentState::new_notepad()],
            active: 0,
            tb: ToolbarState::default(),
            panels: PanelsState::default(),
            gost: GostState::default(),
            xray_open: false,
            artist: Artist::default(),
            status_msg: "Готов к работе • Все шрифты встроены в программу".into(),
            recent_files: Vec::new(),
            custom_fonts_count,
        }
    }

    fn push_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(8);
    }

    fn open_path(&mut self, path: PathBuf) -> bool {
        match open_any(&path) {
            Ok(mut d) => {
                if let Some(n) = path.file_name().and_then(|s| s.to_str()) {
                    d.title = n.into();
                }
                let findings = d.xray.findings_count();
                self.status_msg = if findings > 0 {
                    format!(
                        "Открыт: {} • 🔍 Рентген: найдено {} скрытых свойств",
                        path.display(),
                        findings
                    )
                } else {
                    format!("Открыт: {} • Документ чист", path.display())
                };
                self.push_recent(path);
                self.artist.reset_view();
                self.docs.push(d);
                self.active = self.docs.len() - 1;
                self.screen_home = false;
                true
            }
            Err(e) => {
                self.status_msg = format!("Ошибка: {e}");
                false
            }
        }
    }
    fn open_file_dialog(&mut self) -> bool {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(
                "Документы и таблицы",
                &[
                    "docx", "docm", "doc", "odt", "pdf", "rtf",
                    "csv", "tsv", "fb2", "epub", "html", "htm", "xml", "json",
                    "txt", "md", "mtk",
                ],
            )
            .pick_file()
        {
            return self.open_path(p);
        }
        false
    }

    fn merge_files_to_pdf(&mut self) -> bool {
        let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Документы и фото",
                &["docx", "docm", "doc", "odt", "pdf", "mtk", "txt", "png", "jpg", "jpeg"],
            )
            .pick_files()
        else {
            return false;
        };
        if files.is_empty() {
            return false;
        }
        let m_fn = |ch: char, pt: f32, bold: bool, _: bool, fname: &str| -> f32 {
            let base = if fname.contains("Mono") { 0.6 } else if ch.is_ascii() { 0.48 } else { 0.54 };
            pt * 0.3528 * base * if bold { 1.06 } else { 1.0 }
        };
        let mut all_sheets: Vec<MtkSheet> = Vec::new();
        let mut merged_count = 0usize;
        for f in &files {
            if let Ok(d) = open_any(f) {
                let shs = build_mtk_sheets(&d, &m_fn);
                all_sheets.extend(shs);
                merged_count += 1;
            }
        }
        if all_sheets.is_empty() {
            self.status_msg = "Не удалось прочитать выбранные файлы".into();
            return false;
        }
        if let Some(out) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("Merged_Document.pdf")
            .save_file()
        {
            match export_sheets_to_pdf(&all_sheets, &out) {
                Ok(_) => {
                    self.status_msg = format!(
                        "Объединено {} файлов ({} стр.) -> {}",
                        merged_count,
                        all_sheets.len(),
                        out.display()
                    );
                    return true;
                }
                Err(e) => self.status_msg = format!("Ошибка склейки: {e}"),
            }
        }
        false
    }
    fn prepare_clean_doc<'a>(&self, doc: &'a DocumentState) -> Cow<'a, DocumentState> {
        if doc.redactions.is_empty() {
            return Cow::Borrowed(doc);
        }
        let mut clean_clone = doc.clone();
        let m_fn = |ch: char, pt: f32, bold: bool, _: bool, fname: &str| -> f32 {
            let base = if fname.contains("Mono") { 0.6 } else if ch.is_ascii() { 0.48 } else { 0.54 };
            pt * 0.3528 * base * if bold { 1.06 } else { 1.0 }
        };
        let sheets = if self.artist.last_sheets.is_empty() {
            build_mtk_sheets(&clean_clone, &m_fn)
        } else {
            self.artist.last_sheets.clone()
        };
        crate::raster_ops::burn_redactions_permanent(&mut clean_clone, &sheets, true, true);
        Cow::Owned(clean_clone)
    }

    fn save_dialog(&mut self, pdf_only: bool) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let doc_to_save = self.prepare_clean_doc(doc);
        let dlg = if pdf_only {
            rfd::FileDialog::new()
                .add_filter("PDF документ", &["pdf"])
                .set_file_name("Safe_Document.pdf")
        } else {
            rfd::FileDialog::new()
                .add_filter("Word (DOCX)", &["docx"])
                .add_filter("PDF документ", &["pdf"])
                .add_filter("Проект (MTK)", &["mtk"])
                .set_file_name("Safe_Document.docx")
        };
        if let Some(p) = dlg.save_file() {
            match save_any(&doc_to_save, &p) {
                Ok(_) => self.status_msg = format!("Сохранено: {}", p.display()),
                Err(e) => self.status_msg = format!("Ошибка сохранения: {e}"),
            }
        }
    }

    fn insert_image_dialog(&mut self) {
        let Some(p) = rfd::FileDialog::new()
            .add_filter("Картинка / печать", &["png", "jpg", "jpeg"])
            .pick_file()
        else {
            return;
        };
        let Ok(bytes) = std::fs::read(&p) else { return };
        let Some(doc) = self.docs.get_mut(self.active) else { return };
        let pg = self.artist.active_page;
        if let Some(mut blk) = decode_zip_image(&bytes, 45.0, 75.0, 90.0) {
            if let DocBlock::Img(ref mut im) = blk {
                im.page = pg;
            }
            doc.push_undo();
            doc.blocks.push(blk);
            self.artist.selected_img = Some(doc.blocks.len() - 1);
            self.artist.invalidate_layout();
            self.status_msg = "Картинка добавлена и выделена. Перетащите её или уберите фон.".into();
        }
    }
    fn quick_print(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let doc_to_print = self.prepare_clean_doc(doc);
        let tmp = std::env::temp_dir().join("molotok_print_preview.pdf");
        if save_any(&doc_to_print, &tmp).is_ok() {
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &tmp.to_string_lossy()])
                    .spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("open").arg(&tmp).spawn();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("xdg-open").arg(&tmp).spawn();
            }
            self.status_msg = "Открыто в программе просмотра для печати".into();
        }
    }

    fn mode_label(m: HubAction) -> &'static str {
        match m {
            HubAction::NewDoc | HubAction::OpenFile | HubAction::OpenRecent(_) => "Редактор",
            HubAction::NewGost => "ГОСТ-мастер",
            HubAction::ImposeAndMerge => "Склейка и спуск полос",
            HubAction::XrayAudit => "Рентген и очистка",
            HubAction::StampCensorScan => "Печать, ПДн и «Как скан»",
        }
    }
}

impl eframe::App for MtkApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(f) = dropped.first() {
            if let Some(p) = &f.path {
                self.open_path(p.clone());
            }
        }
        if self.screen_home {
            let has_tabs = !self.docs.is_empty();
            let mut chosen = None;
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::from_rgb(245, 247, 250)).inner_margin(0.0))
                .show(ctx, |ui| {
                    chosen = draw_home_hub(ui, &self.recent_files, has_tabs, self.custom_fonts_count);
                });
            if let Some((act, back, open_fonts)) = chosen {
                if open_fonts {
                    let dir = crate::fonts::custom_fonts_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    #[cfg(target_os = "windows")]
                    { let _ = std::process::Command::new("explorer").arg(&dir).spawn(); }
                    #[cfg(target_os = "macos")]
                    { let _ = std::process::Command::new("open").arg(&dir).spawn(); }
                    #[cfg(target_os = "linux")]
                    { let _ = std::process::Command::new("xdg-open").arg(&dir).spawn(); }
                    return;
                }
                if back {
                    self.screen_home = false;
                    return;
                }
                self.mode = act;
                self.artist.reset_view();
                match act {
                    HubAction::NewDoc => {
                        self.docs.push(DocumentState::new_notepad());
                        self.active = self.docs.len() - 1;
                        self.screen_home = false;
                    }
                    HubAction::OpenFile => { self.open_file_dialog(); }
                    HubAction::NewGost => {
                        let mut d = DocumentState::new_notepad();
                        apply_gost(&mut d, GostKind::R7097);
                        self.docs.push(d);
                        self.active = self.docs.len() - 1;
                        self.gost.open = true;
                        self.screen_home = false;
                    }
                    HubAction::ImposeAndMerge => { self.merge_files_to_pdf(); }
                    HubAction::XrayAudit => {
                        if self.open_file_dialog() { self.xray_open = true; }
                    }
                    HubAction::StampCensorScan => { self.open_file_dialog(); }
                    HubAction::OpenRecent(idx) => {
                        if let Some(p) = self.recent_files.get(idx).cloned() {
                            self.open_path(p);
                        }
                    }
                }
            }
            return;
        }
        if self.docs.is_empty() {
            self.docs.push(DocumentState::new_notepad());
            self.active = 0;
        }
        let titles: Vec<String> = self.docs.iter().map(|d| d.title.clone()).collect();
        match draw_tabs(ctx, &titles, self.active) {
            ToolCmd::GoHome => { self.screen_home = true; return; }
            ToolCmd::SwitchTab(i) => { self.active = i; self.artist.reset_view(); }
            ToolCmd::CloseTab(i) => {
                if self.docs.len() > 1 {
                    self.docs.remove(i);
                    self.active = self.active.min(self.docs.len() - 1);
                    self.artist.reset_view();
                }
            }
            ToolCmd::NewDoc => {
                self.docs.push(DocumentState::new_notepad());
                self.active = self.docs.len() - 1;
                self.artist.reset_view();
            }
            _ => {}
        }

        let undo_before = self.docs[self.active].undo_stack.len();
        let cmd = draw_toolbar(
            ctx,
            self.mode,
            &mut self.docs[self.active],
            &mut self.tb,
            self.gost.kind,
            self.artist.active_page,
        );
        if self.docs[self.active].undo_stack.len() != undo_before || !matches!(cmd, ToolCmd::None) {
            self.artist.invalidate_layout();
        }
        if !matches!(cmd, ToolCmd::None) {
            self.artist.drag_img = None;
            self.artist.drag_margin = None;
        }

        match cmd {
            ToolCmd::Open => { self.open_file_dialog(); }
            ToolCmd::SaveAs => self.save_dialog(false),
            ToolCmd::ExportPdf => self.save_dialog(true),
            ToolCmd::QuickPrint => self.quick_print(),
            ToolCmd::AddImage => self.insert_image_dialog(),
            ToolCmd::MergePdf => { self.merge_files_to_pdf(); }
            ToolCmd::ToggleXray => self.xray_open = !self.xray_open,
            ToolCmd::ToggleGost => self.gost.open = !self.gost.open,
            ToolCmd::CloseDoc => {
                self.docs[self.active] = DocumentState::new_notepad();
                self.artist.reset_view();
                self.status_msg = "Документ закрыт • Открыт чистый лист".into();
            }
            ToolCmd::InsertTable => {
                let d = &mut self.docs[self.active];
                d.push_undo();
                let (r, c) = (self.tb.tbl_rows, self.tb.tbl_cols);
                let cw = (d.geom.width_mm - d.geom.margin_left_mm - d.geom.margin_right_mm) / c.max(1) as f32;
                d.blocks.push(DocBlock::Table(TableBlock {
                    rows: vec![vec![String::new(); c]; r],
                    col_widths_mm: vec![cw; c],
                    borders: self.tb.tbl_borders,
                }));
                self.artist.invalidate_layout();
            }
            ToolCmd::StripStampBg => {
                let d = &mut self.docs[self.active];
                let tid = self.artist.selected_img.or_else(|| d.blocks.iter().rposition(|b| matches!(b, DocBlock::Img(_))));
                if let Some(bi) = tid {
                    d.push_undo();
                    if let Some(DocBlock::Img(im)) = d.blocks.get_mut(bi) {
                        crate::raster_ops::strip_stamp_background(im);
                        self.artist.selected_img = Some(bi);
                        self.artist.invalidate_layout();
                        self.status_msg = "Фон печати удалён (сделан прозрачным)".into();
                    }
                } else {
                    self.status_msg = "Сначала добавьте или выберите картинку печати".into();
                }
            }
            ToolCmd::RotateSelectedImg => {
                let d = &mut self.docs[self.active];
                let tid = self.artist.selected_img.or_else(|| d.blocks.iter().rposition(|b| matches!(b, DocBlock::Img(_))));
                if let Some(bi) = tid {
                    d.push_undo();
                    if let Some(DocBlock::Img(im)) = d.blocks.get_mut(bi) {
                        crate::raster_ops::rotate_image_90(im);
                        self.artist.selected_img = Some(bi);
                        self.artist.invalidate_layout();
                        self.status_msg = "Картинка повёрнута на 90°".into();
                    }
                } else {
                    self.status_msg = "Выберите картинку или скан для поворота".into();
                }
            }
            ToolCmd::ClearRedactions => {
                if let Some(d) = self.docs.get_mut(self.active) {
                    d.push_undo();
                    d.redactions.clear();
                }
                self.status_msg = "Все плашки цензуры очищены".into();
            }
            ToolCmd::BurnRedactionsKeep | ToolCmd::BurnRedactionsCut => {
                let keep = matches!(cmd, ToolCmd::BurnRedactionsKeep);
                if let Some(doc) = self.docs.get_mut(self.active) {
                    let sheets = self.artist.ensure_sheets(ctx, doc).to_vec();
                    crate::raster_ops::burn_redactions_permanent(doc, &sheets, keep, true);
                    self.artist.invalidate_layout();
                    self.status_msg = "Данные необратимо выжжены • История отмены очищена".into();
                }
            }
            ToolCmd::ExportScanPdf => {
                if let Some(doc) = self.docs.get(self.active) {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF скан", &["pdf"]).set_file_name("Scanned_Document.pdf").save_file() {
                        let sheets = self.artist.ensure_sheets(ctx, doc);
                        match crate::raster_ops::export_as_scan_pdf(sheets, &doc.redactions, true, &p) {
                            Ok(_) => self.status_msg = format!("Сохранено «Как скан»: {}", p.display()),
                            Err(e) => self.status_msg = format!("Ошибка экспорта скана: {e}"),
                        }
                    }
                }
            }
            ToolCmd::ImposeA5ToA4 => {
                if let Some(doc) = self.docs.get(self.active) {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF А4 (2×А5)", &["pdf"]).set_file_name("Imposed_2xA5_A4.pdf").save_file() {
                        let sheets = self.artist.ensure_sheets(ctx, doc);
                        let imposed = crate::raster_ops::impose_2up_a5_to_a4(sheets);
                        match export_sheets_to_pdf(&imposed, &p) {
                            Ok(_) => self.status_msg = format!("Спуск полос 2×А5 -> А4 сохранён: {}", p.display()),
                            Err(e) => self.status_msg = format!("Ошибка спуска полос: {e}"),
                        }
                    }
                }
            }
            _ => {}
        }
        if let Some(d) = self.docs.get_mut(self.active) {
            let undo_gost = d.undo_stack.len();
            draw_gost_window(ctx, d, &mut self.gost);
            if d.undo_stack.len() != undo_gost {
                self.artist.invalidate_layout();
            }
            draw_xray_window(ctx, d, &mut self.xray_open, &mut self.status_msg);
        }

        let mode_title = Self::mode_label(self.mode);
        egui::TopBottomPanel::bottom("mtk_status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Режим: {mode_title}")).strong());
                ui.separator();
                if let Some(d) = self.docs.get(self.active) {
                    let w: usize = d.blocks.iter().map(|b| match b {
                        DocBlock::Para(p) => p.runs.iter().map(|r| r.text.split_whitespace().count()).sum(),
                        DocBlock::Table(tb) => tb.rows.iter().flat_map(|row| row.iter()).map(|c| c.split_whitespace().count()).sum(),
                        DocBlock::Img(_) => 0,
                    }).sum();
                    ui.label(format!(
                        "Стр.: {} • Слов: {w} • Формат: {} мм",
                        self.artist.active_page + 1,
                        d.geom.format_label()
                    ));
                    let xc = d.xray.findings_count();
                    if xc > 0 {
                        ui.separator();
                        if ui.link(RichText::new(format!("🔍 Рентген: {xc}")).color(Color32::from_rgb(190, 95, 10))).clicked() {
                            self.xray_open = true;
                        }
                    }
                }
                ui.separator();
                ui.label(&self.status_msg);
            });
        });

        if self.docs.get(self.active).is_some() {
            let left_cmd = {
                let act_pg = self.artist.active_page;
                let sheets_preview = self.artist.ensure_sheets(ctx, &self.docs[self.active]);
                draw_left_pages_panel(ctx, &mut self.panels, sheets_preview, act_pg)
            };
            match left_cmd {
                PanelCmd::JumpToPage(pg) => {
                    self.artist.active_page = pg;
                    self.artist.scroll_to_page = Some(pg);
                }
                PanelCmd::AddFileMerge => { self.merge_files_to_pdf(); }
                PanelCmd::ImposeA5 => {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF А4 (2×А5)", &["pdf"]).set_file_name("Imposed_2xA5_A4.pdf").save_file() {
                        let sheets = self.artist.ensure_sheets(ctx, &self.docs[self.active]);
                        let imposed = crate::raster_ops::impose_2up_a5_to_a4(sheets);
                        if export_sheets_to_pdf(&imposed, &p).is_ok() {
                            self.status_msg = format!("Спуск 2×А5 -> А4 сохранён: {}", p.display());
                        }
                    }
                }
                _ => {}
            }
            if let Some(d) = self.docs.get_mut(self.active) {
                let undo_panel = d.undo_stack.len();
                let pcmd = draw_right_inspector_panel(
                    ctx,
                    &mut self.panels,
                    d,
                    &mut self.artist.selected_img,
                    self.artist.active_page,
                );
                if d.undo_stack.len() != undo_panel {
                    self.artist.invalidate_layout();
                }
                match pcmd {
                    PanelCmd::AddStamp => self.insert_image_dialog(),
                    PanelCmd::OpenXray => self.xray_open = true,
                    _ => {}
                }
            }
            if let Some(d) = self.docs.get_mut(self.active) {
                self.artist.draw_canvas(ctx, d, self.tb.redact_mode);
            }
        }
    }
}
