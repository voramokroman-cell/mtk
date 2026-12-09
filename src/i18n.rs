#![allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

impl Lang { pub fn detect_system() -> Self { for k in ["LC_ALL", "LC_MESSAGES", "LANG"] { if let Ok(v) = std::env::var(k) { let l = v.to_lowercase(); if l.starts_with("ru") || l.starts_with("be") || l.starts_with("kk") || l.starts_with("uk") { return Lang::Ru; } if !l.is_empty() && l != "c" && l != "posix" { return Lang::En; } } } #[cfg(target_os = "windows")] { if let Ok(o) = std::process::Command::new("powershell").args(["-NoProfile","-Command","(Get-WinSystemLocale).Name"]).output() { let s = String::from_utf8_lossy(&o.stdout).trim().to_lowercase(); if s.starts_with("ru") || s.starts_with("be") || s.starts_with("kk") || s.starts_with("uk") { return Lang::Ru; } } } Lang::En }
    pub fn pick<'a>(self, en: &'a str, ru: &'a str) -> &'a str {
        match self {
            Lang::En => en,
            Lang::Ru => ru,
        }
    }

    pub fn app_title(self) -> &'static str {
        self.pick("Mtk — Document Editor & Security", "МТК — Редактор и защита документов")
    }
    pub fn hub_subtitle(self) -> &'static str {
        self.pick(
            "Local-first office editor, X-Ray sanitizer, redactor & standardizer",
            "Автономный офисный редактор, X-Ray санитизация, цензура и стандарты",
        )
    }
    pub fn fonts_folder_tip(self) -> &'static str {
        self.pick(
            "Drop .ttf/.otf fonts into ./fonts/ folder next to executable",
            "Положите шрифты .ttf/.otf в папку ./fonts/ рядом с программой",
        )
    }
    pub fn sec_create(self) -> &'static str { self.pick("CREATE & OPEN", "СОЗДАНИЕ И ОТКРЫТИЕ") }
    pub fn sec_security(self) -> &'static str { self.pick("SECURITY & BATCH", "БЕЗОПАСНОСТЬ И СБОРКА") }
    pub fn tile_new_title(self) -> &'static str { self.pick("New Blank Sheet", "Новый чистый лист") }
    pub fn tile_new_desc(self) -> &'static str { self.pick("Clean A4 document with embedded PT Astra fonts", "Создать документ A4 со встроенными шрифтами PT Astra") }
    pub fn tile_open_title(self) -> &'static str { self.pick("Open Document", "Открыть документ") }
    pub fn tile_open_desc(self) -> &'static str { self.pick("PDF, DOCX, ODT, RTF, DOC, CSV, FB2, EPUB, HTML, TXT, MTK", "PDF, DOCX, ODT, RTF, DOC, CSV, FB2, EPUB, HTML, TXT, MTK") }
    pub fn tile_scan_title(self) -> &'static str { self.pick("Redact & Export as Scan", "Цензура и экспорт «Как скан»") }
    pub fn tile_scan_desc(self) -> &'static str { self.pick("Burn sensitive data and flatten page into 150 DPI scan", "Выжечь ПДн и превратить страницу в растровый скан 150 DPI") }
    pub fn tile_merge_title(self) -> &'static str { self.pick("Merge Files to PDF", "Склеить в единый PDF") }
    pub fn tile_merge_desc(self) -> &'static str { self.pick("Combine multiple PDF, DOCX and text files into one PDF", "Объединить несколько PDF, DOCX и текстовых файлов в один PDF") }
    pub fn recent_title(self) -> &'static str { self.pick("Recent Documents", "Недавние документы") }
    pub fn no_recent(self) -> &'static str { self.pick("No recent files yet. Drag & drop any file here.", "Недавних файлов пока нет. Перетащите любой файл в окно.") }
    pub fn home(self) -> &'static str { self.pick("Hub", "Хаб") }
    pub fn open(self) -> &'static str { self.pick("Open", "Открыть") }
    pub fn new_doc(self) -> &'static str { self.pick("New", "Новый") }
    pub fn save_pdf(self) -> &'static str { self.pick("PDF", "PDF") }
    pub fn save_docx(self) -> &'static str { self.pick("DOCX", "DOCX") }
    pub fn save_mtk(self) -> &'static str { self.pick("MTK", "MTK") }
    pub fn tip_open(self) -> &'static str { self.pick("Open file (Ctrl+O)", "Открыть файл (Ctrl+O)") }
    pub fn tip_new(self) -> &'static str { self.pick("New blank tab", "Новая пустая вкладка") }
    pub fn tip_save_pdf(self) -> &'static str { self.pick("Export clean PDF", "Сохранить как чистый PDF") }
    pub fn tip_save_docx(self) -> &'static str { self.pick("Save as DOCX", "Сохранить как DOCX") }
    pub fn tip_save_mtk(self) -> &'static str { self.pick("Save native MTK project", "Сохранить проект в формате MTK") }
    pub fn tip_undo(self) -> &'static str { self.pick("Undo (Ctrl+Z)", "Отменить (Ctrl+Z)") }
    pub fn tip_cut(self) -> &'static str { self.pick("Cut (Ctrl+X)", "Вырезать (Ctrl+X)") }
    pub fn tip_copy(self) -> &'static str { self.pick("Copy (Ctrl+C)", "Копировать (Ctrl+C)") }
    pub fn tip_paste(self) -> &'static str { self.pick("Paste (Ctrl+V)", "Вставить (Ctrl+V)") }
    pub fn tip_bold(self) -> &'static str { self.pick("Bold", "Полужирный") }
    pub fn tip_italic(self) -> &'static str { self.pick("Italic", "Курсив") }
    pub fn tip_color(self) -> &'static str { self.pick("Text color", "Цвет текста") }
    pub fn tip_heading(self) -> &'static str { self.pick("Heading style", "Стиль заголовка") }
    pub fn tip_align_l(self) -> &'static str { self.pick("Align left", "По левому краю") }
    pub fn tip_align_c(self) -> &'static str { self.pick("Align center", "По центру") }
    pub fn tip_align_r(self) -> &'static str { self.pick("Align right", "По правому краю") }
    pub fn tip_align_j(self) -> &'static str { self.pick("Justify", "По ширине") }
    pub fn insert_table(self) -> &'static str { self.pick("Table", "Таблица") }
    pub fn tip_table(self) -> &'static str { self.pick("Insert 3x3 table", "Вставить таблицу 3×3") }
    pub fn insert_img(self) -> &'static str { self.pick("Image", "Картинка") }
    pub fn tip_img(self) -> &'static str { self.pick("Insert image", "Вставить изображение") }
    pub fn insert_stamp(self) -> &'static str { self.pick("Stamp", "Печать") }
    pub fn tip_stamp(self) -> &'static str { self.pick("Load stamp / signature", "Загрузить печать / подпись") }
    pub fn redact_mode(self) -> &'static str { self.pick("Redact", "Цензура") }
    pub fn tip_redact(self) -> &'static str { self.pick("Draw redaction boxes", "Выделить области цензуры") }
    pub fn burn_now(self) -> &'static str { self.pick("Burn", "Выжечь") }
    pub fn tip_burn(self) -> &'static str { self.pick("Permanently burn redactions", "Необратимо выжечь цензуру") }
    pub fn clear_redactions(self) -> &'static str { self.pick("Clear", "Сброс") }
    pub fn gost_std(self) -> &'static str { self.pick("Standards", "Стандарты") }
    pub fn tip_gost(self) -> &'static str { self.pick("Formatting standards (GOST / ISO / APA)", "Стандарты оформления (ГОСТ / ISO / APA)") }
    pub fn xray_audit(self) -> &'static str { self.pick("X-Ray", "Рентген") }
    pub fn tip_xray(self) -> &'static str { self.pick("Security audit & sanitize", "Рентген-аудит и санитизация") }
    pub fn xray_clean_hdr(self) -> &'static str { self.xray_clean() }
    pub fn xray_dirty_hdr(self) -> &'static str { self.xray_found() }
    pub fn btn_sanitize_docx(self) -> &'static str { self.xray_sanitize_docx() }
    pub fn btn_sanitize_pdf(self) -> &'static str { self.xray_sanitize_pdf() }
    pub fn tile_xray_title(self) -> &'static str { self.pick("X-Ray Audit & Clean", "Рентген-аудит и очистка") }
    pub fn tile_xray_desc(self) -> &'static str { self.pick("Inspect hidden layers, metadata, scripts & macros", "Проверка скрытых слоёв, метаданных, скриптов и макросов") }
    pub fn sec_recent(self) -> &'static str { self.recent_title() }

    pub fn search_hint(self) -> &'static str { self.pick("Find...", "Поиск...") }
    pub fn pages(self) -> &'static str { self.pick("Pages", "Страницы") }
    pub fn page_word(self) -> &'static str { self.pick("Page", "Стр.") }
    pub fn del_page(self) -> &'static str { self.pick("Delete page", "Удалить страницу") }
    pub fn rotate_page(self) -> &'static str { self.pick("Toggle Portrait / Landscape", "Книжная / Альбомная") }
    pub fn landscape(self) -> &'static str { self.pick("Landscape", "Альбомная") }
    pub fn portrait(self) -> &'static str { self.pick("Portrait", "Книжная") }
    pub fn page_break_here(self) -> &'static str { self.pick("Page break here", "Разрыв страницы здесь") }
    pub fn inspector(self) -> &'static str { self.pick("Inspector", "Инспектор") }
    pub fn stamp_panel(self) -> &'static str { self.pick("Image & Stamp", "Графика и печать") }
    pub fn brightness(self) -> &'static str { self.pick("Brightness", "Яркость") }
    pub fn contrast(self) -> &'static str { self.pick("Contrast", "Контраст") }
    pub fn opacity(self) -> &'static str { self.pick("Opacity", "Прозрачность") }
    pub fn blue_ink(self) -> &'static str { self.pick("Blue stamp ink", "Синие чернила печати") }
    pub fn strip_bg(self) -> &'static str { self.pick("Remove white bg", "Убрать белый фон") }
    pub fn rotate_90(self) -> &'static str { self.pick("Rotate 90°", "Повернуть на 90°") }
    pub fn compress_150(self) -> &'static str { self.pick("Compress to 150 DPI", "Сжать до 150 DPI") }
    pub fn page_setup(self) -> &'static str { self.pick("Page & Margins", "Страница и поля") }
    pub fn margins_mm(self) -> &'static str { self.pick("Margins:", "Поля:") }
    pub fn show_guides(self) -> &'static str { self.pick("Show margin guides", "Показывать направляющие полей") }
    pub fn security_audit(self) -> &'static str { self.pick("Audit & Standards", "Аудит и стандарты") }
    pub fn open_xray(self) -> &'static str { self.pick("X-Ray Audit & Sanitize", "Рентген-аудит и очистка") }
    pub fn open_gost(self) -> &'static str { self.pick("Standards (GOST / ISO / APA)", "Стандарты (ГОСТ / ISO / APA)") }
    pub fn export_sec(self) -> &'static str { self.pick("Export", "Экспорт") }
    pub fn export_pdf(self) -> &'static str { self.pick("Save as Clean PDF", "Сохранить как чистый PDF") }
    pub fn export_scan_clean(self) -> &'static str { self.pick("Flat PDF (150 DPI)", "Плоский PDF (150 DPI)") }
    pub fn export_scan_look(self) -> &'static str { self.pick("Export 'As Scan' (skew + grain)", "Экспорт «Как скан» (наклон + шум)") }
    pub fn export_docx(self) -> &'static str { self.pick("Save as DOCX", "Сохранить как DOCX") }
    pub fn export_mtk(self) -> &'static str { self.pick("Save Project (.mtk)", "Сохранить проект (.mtk)") }
    pub fn ready(self) -> &'static str { self.pick("Ready", "Готово") }
    pub fn saved_ok(self) -> &'static str { self.pick("Saved successfully", "Успешно сохранено") }
    pub fn merge_done(self) -> &'static str { self.pick("Merged into PDF", "Объединено в PDF") }
    pub fn quick_print(self) -> &'static str { self.pick("Print", "Печать") }
    pub fn burn_title(self) -> &'static str { self.pick("Permanent Redaction Burn", "Необратимое выжигание цензуры") }
    pub fn burn_warn(self) -> &'static str { self.pick("Redacted text, pixels and lines will be permanently destroyed and undo history cleared.", "Выделенный текст, пиксели и линии будут безвозвратно удалены, а история отмены очищена.") }
    pub fn burn_keep_layout(self) -> &'static str { self.pick("Keep layout width (replace with block chars)", "Сохранять ширину строк (заменять на █)") }
    pub fn burn_confirm(self) -> &'static str { self.pick("Burn Permanently", "Выжечь навсегда") }
    pub fn burn_done(self) -> &'static str { self.pick("Redactions burned permanently", "Цензура необратимо выжжена") }
    pub fn cancel(self) -> &'static str { self.pick("Cancel", "Отмена") }
    pub fn xray_title(self) -> &'static str { self.pick("X-Ray Document Security Audit", "Рентген-аудит безопасности документа") }
    pub fn xray_clean(self) -> &'static str { self.pick("No hidden threats or metadata found.", "Скрытых угроз и метаданных не обнаружено.") }
    pub fn xray_found(self) -> &'static str { self.pick("Found hidden items / metadata:", "Обнаружены скрытые элементы / метаданные:") }
    pub fn xray_format(self) -> &'static str { self.pick("Source format", "Исходный формат") }
    pub fn xray_author(self) -> &'static str { self.pick("Author", "Автор") }
    pub fn xray_company(self) -> &'static str { self.pick("Company / Org", "Организация") }
    pub fn xray_app(self) -> &'static str { self.pick("Generator app", "Программа создания") }
    pub fn xray_macros(self) -> &'static str { self.pick("Stripped VBA / ActiveX macros", "Обезврежено макросов VBA / ActiveX") }
    pub fn xray_hidden_txt(self) -> &'static str { self.pick("Hidden text runs (vanish / Tr 3 / occluded)", "Скрытые фрагменты текста (vanish / Tr 3 / перекрытые)") }
    pub fn xray_tracked(self) -> &'static str { self.pick("Tracked changes (ins / del)", "Непринятые правки (ins / del)") }
    pub fn xray_comments(self) -> &'static str { self.pick("Comments", "Примечания и комментарии") }
    pub fn xray_links(self) -> &'static str { self.pick("External hyperlinks", "Внешние гиперссылки") }
    pub fn xray_scripts(self) -> &'static str { self.pick("PDF scripts / actions / embeds", "Скрипты / автодействия / вложения PDF") }
    pub fn xray_remove_hidden(self) -> &'static str { self.pick("Remove all hidden text now", "Удалить весь скрытый текст сейчас") }
    pub fn xray_sanitize_docx(self) -> &'static str { self.pick("Save Sanitized DOCX", "Сохранить очищенный DOCX") }
    pub fn xray_sanitize_pdf(self) -> &'static str { self.pick("Save Sanitized PDF", "Сохранить очищенный PDF") }
    pub fn close(self) -> &'static str { self.pick("Close", "Закрыть") }
    pub fn gost_title(self) -> &'static str { self.pick("Document Formatting Standards", "Стандарты оформления документов") }
    pub fn gost_desc(self) -> &'static str { self.pick("Select standard to audit margins, font, size and indents:", "Выберите стандарт для проверки полей, шрифта, кегля и отступов:") }
    pub fn gost_check_ok(self) -> &'static str { self.pick("Document complies with selected standard.", "Документ соответствует выбранному стандарту.") }
    pub fn gost_issues(self) -> &'static str { self.pick("Deviations found:", "Найдены отклонения от стандарта:") }
    pub fn all_tools(self) -> &'static str { self.pick("All tools", "Все инструменты") }
    pub fn new_tab_tip(self) -> &'static str { self.pick("New tab", "Новая вкладка") }
    pub fn badge(self) -> &'static str { self.pick("EN", "RU") }
    pub fn mode_editor(self) -> &'static str { self.pick("Editor", "Редактор") }
    pub fn mode_redact(self) -> &'static str { self.pick("Redact & Scan", "Цензура и Скан") }
    pub fn mode_standards(self) -> &'static str { self.pick("Standards", "Стандарты") }
    pub fn tip_save(self) -> &'static str { self.pick("Save file", "Сохранить файл") }
    pub fn tip_clear(self) -> &'static str { self.pick("Clear sheet", "Очистить лист") }
    pub fn tip_merge(self) -> &'static str { self.pick("Merge files to PDF", "Склеить файлы в PDF") }
    pub fn tip_impose(self) -> &'static str { self.pick("2 pages per sheet", "2 страницы на лист") }
    pub fn tip_add_scan(self) -> &'static str { self.pick("Add image / scan", "Добавить картинку / скан") }
    pub fn tip_rotate(self) -> &'static str { self.pick("Rotate selected image 90°", "Повернуть картинку на 90°") }
    pub fn tip_scan_pdf(self) -> &'static str { self.pick("Export 'As Scan' PDF", "Экспорт PDF «Как скан»") }

    pub fn gost_apply(self) -> &'static str { self.pick("Normalize Document to Standard", "Привести документ к стандарту") }
    pub fn hub_title(self) -> &'static str { self.pick("Mtk — Document Studio", "МТК — Редактор и защита документов") }
    pub fn back_to_editor(self) -> &'static str { self.pick("← Back to Editor", "← Вернуться в редактор") }
    pub fn custom_fonts(self, n: usize) -> String {
        match self {
            Lang::En => format!("Custom fonts: {n}"),
            Lang::Ru => format!("Свои шрифты: {n}"),
        }
    }
    pub fn fonts_folder(self) -> &'static str { self.pick("Fonts folder", "Папка шрифтов") }
    pub fn tile_redact_title(self) -> &'static str { self.tile_scan_title() }
    pub fn tile_redact_desc(self) -> &'static str { self.tile_scan_desc() }
    pub fn tile_gost_title(self) -> &'static str { self.pick("GOST & Standards", "ГОСТ и стандарты") }
    pub fn tile_gost_desc(self) -> &'static str { self.pick("Audit and normalize margins, fonts and indents", "Проверка и приведение полей, шрифтов и отступов к стандарту") }
    pub fn clear_recent(self) -> &'static str { self.pick("Clear list", "Очистить список") }
    pub fn tip_add_stamp(self) -> &'static str { self.tip_stamp() }
    pub fn tip_wand(self) -> &'static str { self.pick("Remove white background", "Убрать белый фон") }
    pub fn tip_clear_red(self) -> &'static str { self.pick("Clear redaction boxes", "Очистить плашки цензуры") }
    pub fn tip_vec_pdf(self) -> &'static str { self.tip_save_pdf() }
    pub fn tip_presets(self) -> &'static str { self.tip_gost() }
    pub fn tip_print(self) -> &'static str { self.quick_print() }
    pub fn tip_text_color(self) -> &'static str { self.tip_color() }
    pub fn tip_reset_color(self) -> &'static str { self.pick("Reset text color", "Сбросить цвет текста") }
    pub fn tip_body(self) -> &'static str { self.pick("Normal body text", "Обычный текст") }
    pub fn tip_insert_img(self) -> &'static str { self.tip_img() }
    pub fn tip_insert_tbl(self) -> &'static str { self.tip_table() }
    pub fn tip_search(self) -> &'static str { self.pick("Find & Replace", "Поиск и замена") }
    pub fn lbl_find(self) -> &'static str { self.pick("Find:", "Найти:") }
    pub fn btn_next(self) -> &'static str { self.pick("Next", "Далее") }
    pub fn lbl_replace(self) -> &'static str { self.pick("Replace:", "Заменить:") }
    pub fn btn_replace(self) -> &'static str { self.pick("Replace all", "Заменить все") }
    pub fn lbl_rows(self) -> &'static str { self.pick("Rows:", "Строк:") }
    pub fn lbl_cols(self) -> &'static str { self.pick("Cols:", "Столбцов:") }
    pub fn chk_borders(self) -> &'static str { self.pick("Borders", "Границы") }
    pub fn btn_insert_tbl(self) -> &'static str { self.pick("Insert table", "Вставить таблицу") }
    pub fn burn_win_title(self) -> &'static str { self.burn_title() }
    pub fn burn_desc(self) -> &'static str { self.pick("Choose how to burn redacted areas:", "Выберите способ выжигания выделенных областей:") }
    pub fn burn_keep(self) -> &'static str { self.pick("Burn & keep layout (█)", "Выжечь с сохранением строк (█)") }
    pub fn burn_cut(self) -> &'static str { self.pick("Burn & delete text", "Выжечь и удалить текст") }
    pub fn btn_cancel(self) -> &'static str { self.cancel() }
    pub fn xray_win_title(self) -> &'static str { self.xray_title() }

    pub fn gost_warn_pdf(self) -> &'static str { self.pick("Note: Normalizing a fixed-layout PDF will reflow text into paragraphs.", "Внимание: нормализация PDF переведёт текст в потоковую вёрстку.") }
}

pub struct Tr {
    pub home_btn: &'static str,
    pub new_doc: &'static str,
    pub saved_ok: &'static str,
    pub merge_done: &'static str,
    pub pages: &'static str,
    pub page_word: &'static str,
    pub del_page: &'static str,
    pub rotate_page: &'static str,
    pub landscape: &'static str,
    pub portrait: &'static str,
    pub page_break_here: &'static str,
    pub inspector: &'static str,
    pub stamp_panel: &'static str,
    pub brightness: &'static str,
    pub contrast: &'static str,
    pub opacity: &'static str,
    pub blue_ink: &'static str,
    pub strip_bg: &'static str,
    pub rotate_90: &'static str,
    pub compress_150: &'static str,
    pub page_setup: &'static str,
    pub margins_mm: &'static str,
    pub show_guides: &'static str,
    pub security_audit: &'static str,
    pub open_xray: &'static str,
    pub open_gost: &'static str,
    pub export_sec: &'static str,
    pub export_pdf: &'static str,
    pub export_scan_clean: &'static str,
    pub export_scan_look: &'static str,
    pub export_docx: &'static str,
    pub export_mtk: &'static str,
    pub ready: &'static str,
    pub quick_print: &'static str,
    pub burn_title: &'static str,
    pub burn_warn: &'static str,
    pub burn_keep_layout: &'static str,
    pub burn_confirm: &'static str,
    pub burn_done: &'static str,
    pub cancel: &'static str,
}

pub fn strings(lang: Lang) -> Tr {
    Tr {
        home_btn: lang.home(),
        new_doc: lang.new_doc(),
        saved_ok: lang.saved_ok(),
        merge_done: lang.merge_done(),
        pages: lang.pages(),
        page_word: lang.page_word(),
        del_page: lang.del_page(),
        rotate_page: lang.rotate_page(),
        landscape: lang.landscape(),
        portrait: lang.portrait(),
        page_break_here: lang.page_break_here(),
        inspector: lang.inspector(),
        stamp_panel: lang.stamp_panel(),
        brightness: lang.brightness(),
        contrast: lang.contrast(),
        opacity: lang.opacity(),
        blue_ink: lang.blue_ink(),
        strip_bg: lang.strip_bg(),
        rotate_90: lang.rotate_90(),
        compress_150: lang.compress_150(),
        page_setup: lang.page_setup(),
        margins_mm: lang.margins_mm(),
        show_guides: lang.show_guides(),
        security_audit: lang.security_audit(),
        open_xray: lang.open_xray(),
        open_gost: lang.open_gost(),
        export_sec: lang.export_sec(),
        export_pdf: lang.export_pdf(),
        export_scan_clean: lang.export_scan_clean(),
        export_scan_look: lang.export_scan_look(),
        export_docx: lang.export_docx(),
        export_mtk: lang.export_mtk(),
        ready: lang.ready(),
        quick_print: lang.quick_print(),
        burn_title: lang.burn_title(),
        burn_warn: lang.burn_warn(),
        burn_keep_layout: lang.burn_keep_layout(),
        burn_confirm: lang.burn_confirm(),
        burn_done: lang.burn_done(),
        cancel: lang.cancel(),
    }
}
