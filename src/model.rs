use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

static NEXT_IMG_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_image_id() -> u64 {
    NEXT_IMG_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockRole {
    Body,
    Heading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageLayer {
    Underlay,
    InlineFlow,
    OverlayStamp,
}

impl ImageLayer {
    pub fn blocks_flow(self) -> bool {
        matches!(self, Self::InlineFlow)
    }

    pub fn is_overlay(self) -> bool {
        matches!(self, Self::OverlayStamp)
    }
}

#[derive(Clone, Debug)]
pub struct TextRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub font_size_pt: f32,
    pub font_name: String,
    pub orig_font_name: Option<String>,
    pub color: Option<[u8; 3]>,
    pub hidden_layer: bool,
}
impl TextRun {
    pub fn default_plain(text: String) -> Self {
        Self {
            text,
            bold: false,
            italic: false,
            font_size_pt: 14.0,
            font_name: "PT Astra Serif".into(),
            orig_font_name: None,
            color: None,
            hidden_layer: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Paragraph {
    pub runs: Vec<TextRun>,
    pub align: TextAlign,
    pub role: BlockRole,
    pub first_line_mm: f32,
    pub left_indent_mm: f32,
    pub pos_mm: Option<(f32, f32)>,
    pub page: usize,
}

#[derive(Clone, Debug)]
pub struct ImageBlock {
    pub id: u64,
    pub width_px: usize,
    pub height_px: usize,
    pub w_mm: f32,
    pub h_mm: f32,
    pub rgba: Arc<Vec<u8>>,
    pub orig_rgba: Arc<Vec<u8>>,
    pub page: usize,
    pub x_mm: f32,
    pub y_mm: f32,
    pub layer: ImageLayer,
    pub brightness: f32,
    pub contrast: f32,
    pub opacity: f32,
    pub tint_blue: bool,
}
#[derive(Clone, Debug)]
pub struct PdfLine {
    pub page: usize,
    pub x0_mm: f32,
    pub y0_mm: f32,
    pub x1_mm: f32,
    pub y1_mm: f32,
    pub is_blue: bool,
}

#[derive(Clone, Debug)]
pub struct TableBlock {
    pub rows: Vec<Vec<String>>,
    pub col_widths_mm: Vec<f32>,
    pub borders: bool,
}

#[derive(Clone, Debug)]
pub enum DocBlock {
    Para(Paragraph),
    Img(ImageBlock),
    Table(TableBlock),
}

#[derive(Clone, Debug)]
pub struct PageGeometry {
    pub width_mm: f32,
    pub height_mm: f32,
    pub margin_top_mm: f32,
    pub margin_bottom_mm: f32,
    pub margin_left_mm: f32,
    pub margin_right_mm: f32,
}

impl PageGeometry {
    pub fn a4() -> Self {
        Self {
            width_mm: 210.0,
            height_mm: 297.0,
            margin_top_mm: 20.0,
            margin_bottom_mm: 20.0,
            margin_left_mm: 25.0,
            margin_right_mm: 15.0,
        }
    }

    pub fn for_page(&self, page: usize, landscape: &[usize]) -> Self {
        if landscape.contains(&page) {
            Self {
                width_mm: self.height_mm,
                height_mm: self.width_mm,
                ..self.clone()
            }
        } else {
            self.clone()
        }
    }
    pub fn canvas_w_mm(&self) -> f32 {
        (self.width_mm - self.margin_left_mm - self.margin_right_mm).max(20.0)
    }

    #[allow(dead_code)]
    pub fn canvas_h_mm(&self) -> f32 {
        (self.height_mm - self.margin_top_mm - self.margin_bottom_mm).max(20.0)
    }

    #[allow(dead_code)]
    #[allow(dead_code)]
    pub fn format_label(&self) -> String {
        format!("{}x{}", self.width_mm.round() as i32, self.height_mm.round() as i32)
    }
}

#[derive(Clone, Debug, Default)]
pub struct XrayReport {
    pub source_format: String,
    pub author: String,
    pub company: String,
    pub generator_app: String,
    pub stripped_macros: usize,
    pub hidden_text_runs: usize,
    pub tracked_changes: usize,
    pub comments_count: usize,
    pub external_links: usize,
    pub pdf_scripts_or_embeds: usize,
    pub notes: Vec<String>,
}

impl XrayReport {
    pub fn findings_count(&self) -> usize {
        let mut c = self.stripped_macros
            + self.hidden_text_runs
            + self.tracked_changes
            + self.comments_count
            + self.external_links
            + self.pdf_scripts_or_embeds;
        if !self.author.is_empty() { c += 1; }
        if !self.company.is_empty() { c += 1; }
        if !self.generator_app.is_empty() { c += 1; }
        c
    }
    pub fn clear_metadata(&mut self) {
        self.author.clear();
        self.company.clear();
        self.generator_app.clear();
        self.stripped_macros = 0;
        self.hidden_text_runs = 0;
        self.tracked_changes = 0;
        self.comments_count = 0;
        self.external_links = 0;
        self.pdf_scripts_or_embeds = 0;
        self.notes.clear();
    }
}

#[derive(Clone)]
pub struct DocumentState {
    pub title: String,
    pub source_path: Option<std::path::PathBuf>,
    pub geom: PageGeometry,
    pub blocks: Vec<DocBlock>,
    pub cursor_block: usize,
    pub cursor_char: usize,
    pub anchor: Option<(usize, usize)>,
    pub landscape_pages: Vec<usize>,
    pub page_breaks: Vec<(usize, usize)>,
    pub redactions: Vec<(usize, f32, f32, f32, f32)>,
    pub pdf_lines: Vec<PdfLine>,
    #[allow(dead_code)]
    pub pdf_underlays: Vec<ImageBlock>,
    pub undo_stack: Vec<(
        PageGeometry,
        Vec<DocBlock>,
        Vec<usize>,
        Vec<(usize, usize)>,
        Vec<(usize, f32, f32, f32, f32)>,
    )>,
    pub show_margin_guides: bool,
    #[allow(dead_code)]
    #[allow(dead_code)]
    pub show_layer_tint: bool,
    pub search_query: String,
    pub xray: XrayReport,
}
impl DocumentState {
    pub fn new_notepad() -> Self {
        Self {
            title: "Untitled.mtk".into(),
            source_path: None,
            geom: PageGeometry::a4(),
            blocks: vec![DocBlock::Para(Paragraph {
                runs: vec![TextRun::default_plain(String::new())],
                align: TextAlign::Left,
                role: BlockRole::Body,
                first_line_mm: 0.0,
                left_indent_mm: 0.0,
                pos_mm: None,
                page: 0,
            })],
            cursor_block: 0,
            cursor_char: 0,
            anchor: None,
            landscape_pages: Vec::new(),
            page_breaks: Vec::new(),
            redactions: Vec::new(),
            pdf_lines: Vec::new(),
            pdf_underlays: Vec::new(),
            undo_stack: Vec::new(),
            show_margin_guides: true,
            show_layer_tint: false,
            search_query: String::new(),
            xray: XrayReport::default(),
        }
    }

    pub fn ensure_text_cursor(&mut self) {
        if self.blocks.is_empty() {
            self.blocks.push(DocBlock::Para(Paragraph {
                runs: vec![TextRun::default_plain(String::new())],
                align: TextAlign::Left,
                role: BlockRole::Body,
                first_line_mm: 0.0,
                left_indent_mm: 0.0,
                pos_mm: None,
                page: 0,
            }));
            self.cursor_block = 0;
            self.cursor_char = 0;
            return;
        }
        self.cursor_block = self.cursor_block.min(self.blocks.len() - 1);
        if !matches!(self.blocks.get(self.cursor_block), Some(DocBlock::Para(_))) {
            if let Some(idx) = self.blocks.iter().position(|b| matches!(b, DocBlock::Para(_))) {
                self.cursor_block = idx;
                self.cursor_char = 0;
            } else {
                self.blocks.push(DocBlock::Para(Paragraph {
                    runs: vec![TextRun::default_plain(String::new())],
                    align: TextAlign::Left,
                    role: BlockRole::Body,
                    first_line_mm: 0.0,
                    left_indent_mm: 0.0,
                    pos_mm: None,
                    page: 0,
                }));
                self.cursor_block = self.blocks.len() - 1;
                self.cursor_char = 0;
            }
        }
    }

    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= 50 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push((
            self.geom.clone(),
            self.blocks.clone(),
            self.landscape_pages.clone(),
            self.page_breaks.clone(),
            self.redactions.clone(),
        ));
    }

    pub fn undo(&mut self) -> bool {
        if let Some((g, b, lp, pb, rd)) = self.undo_stack.pop() {
            self.redactions = rd;
            self.page_breaks = pb;
            self.landscape_pages = lp;
            self.geom = g;
            self.blocks = b;
            self.anchor = None;
            self.ensure_text_cursor();
            true
        } else {
            false
        }
    }
}
