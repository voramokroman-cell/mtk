#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlockRole {
    Body,
    Heading,
}

#[derive(Clone, Debug)]
pub struct TextRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub font_size_pt: f32,
    pub font_name: String,
}

#[derive(Clone, Debug)]
pub struct Paragraph {
    pub runs: Vec<TextRun>,
    pub align: TextAlign,
    pub role: BlockRole,
    pub first_line_mm: f32,
}

#[derive(Clone, Debug)]
pub struct ImageBlock {
    pub width_px: usize,
    pub height_px: usize,
    pub w_mm: f32,
    pub h_mm: f32,
    pub rgba: Vec<u8>,
    pub page: usize,
    pub x_mm: f32,
    pub y_mm: f32,
}
#[derive(Clone, Debug)]
pub enum DocBlock {
    Para(Paragraph),
    Img(ImageBlock),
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
    pub fn format_label(&self) -> String {
        format!(
            "{}x{}",
            self.width_mm.round() as i32,
            self.height_mm.round() as i32
        )
    }
}

pub struct DocumentState {
    pub title: String,
    pub geom: PageGeometry,
    pub blocks: Vec<DocBlock>,
    pub cursor_block: usize,
    pub cursor_char: usize,
    pub anchor: Option<(usize, usize)>,
    pub landscape_pages: Vec<usize>,
    pub page_breaks: Vec<(usize, usize)>,
    pub undo_stack: Vec<(PageGeometry, Vec<DocBlock>, Vec<usize>, Vec<(usize, usize)>)>,
    pub show_margin_guides: bool,
}

impl DocumentState {
    pub fn new_notepad() -> Self {
        Self {
            title: "New.mtk".into(),
            geom: PageGeometry::a4(),
            blocks: vec![DocBlock::Para(Paragraph {
                runs: vec![TextRun {
                    text: "MTK".into(),
                    bold: false,
                    italic: false,
                    font_size_pt: 14.0,
                    font_name: "PT Astra Serif".into(),
                }],
                align: TextAlign::Left,
                role: BlockRole::Body,
                first_line_mm: 0.0,
            })],
            cursor_block: 0,
            cursor_char: 0,
            anchor: None,
            landscape_pages: Vec::new(),
            page_breaks: Vec::new(),
            undo_stack: Vec::new(),
            show_margin_guides: true,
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
        ));
    }
    pub fn undo(&mut self) -> bool {
        if let Some((g, b, lp, pb)) = self.undo_stack.pop() {
            self.page_breaks = pb;
            self.landscape_pages = lp;
            self.geom = g;
            self.blocks = b;
            self.anchor = None;
            true
        } else {
            false
        }
    }
}
