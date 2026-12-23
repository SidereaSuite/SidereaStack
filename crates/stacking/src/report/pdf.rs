//! Swift: `PDF/FrameReportPDF.swift` (`FrameReport.pdf(createdAt:)`) and `PDF/PDFDocument.swift` (SIDEREA-145). The frame report as a tagged
//! PDF (A4, PDF/UA-1), made by krilla, the same file on every platform. The page flow is `pdf_layout.rs`; this file replays its
//! operations on krilla pages, builds the structure tree from its nodes and sets the document's title, language and producer. The text is
//! shaped by harfrust in the bundled IBM Plex Sans (`pdf_text.rs`); krilla's own shaping feature, which pulls rustybuzz, is not used.

use std::collections::BTreeSet;
use std::fmt;
use std::num::{NonZeroU16, NonZeroU32};

use harfrust::Font as ShapingFont;
use krilla::Document;
use krilla::SerializeSettings;
use krilla::color::rgb;
use krilla::configure::{Accessibility, ConfigurationBuilder};
use krilla::destination::XyzDestination;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::metadata::{DateTime, Metadata};
use krilla::num::NormalizedF32;
use krilla::outline::{Outline, OutlineNode};
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::surface::Surface;
use krilla::tagging::{
    Artifact, ArtifactType, ContentTag, Identifier, ListNumbering, Node, SpanTag, TableHeaderScope,
    Tag, TagGroup, TagTree,
};
use krilla::text::{Font, GlyphId, KrillaGlyph};
use stack_io::export::overlay::{PLEX_SANS_BOLD, PLEX_SANS_REGULAR};

use super::model::FrameReport;
use super::pdf_layout::{
    ArtifactKind, Child, Color, HeadingMark, Layout, MARGIN_X, Op, PAGE_HEIGHT, PAGE_WIDTH, Role,
};
use super::pdf_text::PdfFace;
use crate::time::CaptureTime;

/// Why the PDF could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameReportPdfError {
    /// A bundled font could not be read (it cannot happen for the files the app carries).
    FontUnavailable(String),
    /// krilla refused to write the file.
    Write(String),
}

impl fmt::Display for FrameReportPdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameReportPdfError::FontUnavailable(name) => {
                write!(f, "The font {name} for the PDF is missing from the app.")
            }
            FrameReportPdfError::Write(message) => {
                write!(f, "The PDF could not be written: {message}")
            }
        }
    }
}

impl std::error::Error for FrameReportPdfError {}

/// The file and what the layout found out on the way.
#[derive(Debug, Clone)]
pub struct FrameReportPdf {
    pub data: Vec<u8>,
    pub page_count: usize,
    /// Characters the font has no glyph for and no stand-in; the PDF shows a question mark for them.
    pub missing_characters: BTreeSet<char>,
}

impl FrameReport {
    /// The report as a tagged PDF (A4, PDF/UA-1), created at `created_at` (seconds since 1970; the time the record of the stack was
    /// made).
    pub fn pdf(&self, created_at: i64) -> Result<Vec<u8>, FrameReportPdfError> {
        Ok(self.pdf_result(created_at)?.data)
    }

    /// The same with the number of pages and the characters the font lacks.
    pub fn pdf_result(&self, created_at: i64) -> Result<FrameReportPdf, FrameReportPdfError> {
        let regular_font = shaping_font(PLEX_SANS_REGULAR, "IBMPlexSans-Regular")?;
        let bold_font = shaping_font(PLEX_SANS_BOLD, "IBMPlexSans-Bold")?;
        let regular_face = PdfFace::new(&regular_font);
        let bold_face = PdfFace::new(&bold_font);
        let mut layout = Layout::new(self, &regular_face, &bold_face);
        layout.compose();

        let regular = krilla_font(PLEX_SANS_REGULAR, "IBMPlexSans-Regular")?;
        let bold = krilla_font(PLEX_SANS_BOLD, "IBMPlexSans-Bold")?;
        let title = format!("{} – Frame report", self.title);
        let writer = Writer {
            regular: &regular,
            bold: &bold,
            regular_face: &regular_face,
            bold_face: &bold_face,
        };
        let data = writer.write(&layout, &title, &self.language_code, created_at)?;
        Ok(FrameReportPdf {
            data,
            page_count: layout.pages.len(),
            missing_characters: layout.missing_characters(),
        })
    }
}

fn shaping_font(bytes: &'static [u8], name: &str) -> Result<ShapingFont, FrameReportPdfError> {
    ShapingFont::new(bytes, 0).ok_or_else(|| FrameReportPdfError::FontUnavailable(name.to_string()))
}

fn krilla_font(bytes: &'static [u8], name: &str) -> Result<Font, FrameReportPdfError> {
    Font::new(bytes.to_vec().into(), 0)
        .ok_or_else(|| FrameReportPdfError::FontUnavailable(name.to_string()))
}

struct Writer<'a> {
    regular: &'a Font,
    bold: &'a Font,
    regular_face: &'a PdfFace<'a>,
    bold_face: &'a PdfFace<'a>,
}

fn write_error(error: impl fmt::Debug) -> FrameReportPdfError {
    FrameReportPdfError::Write(format!("{error:?}"))
}

fn fill_of(color: Color) -> Fill {
    let (red, green, blue) = color.rgb();
    Fill {
        paint: rgb::Color::new(red, green, blue).into(),
        opacity: NormalizedF32::ONE,
        rule: Default::default(),
    }
}

impl Writer<'_> {
    fn write(
        &self,
        layout: &Layout<'_>,
        title: &str,
        language: &str,
        created_at: i64,
    ) -> Result<Vec<u8>, FrameReportPdfError> {
        let configuration = ConfigurationBuilder::new()
            .with_accessibility_validator(Accessibility::UA1)
            .finish()
            .map_err(write_error)?;
        let mut document = Document::new_with(SerializeSettings {
            configuration,
            ..SerializeSettings::default()
        });
        let mut identifiers: Vec<Option<Identifier>> = vec![None; layout.slots];
        for ops in &layout.pages {
            let settings = PageSettings::from_wh(PAGE_WIDTH as f32, PAGE_HEIGHT as f32)
                .ok_or_else(|| FrameReportPdfError::Write("the page has no size".to_string()))?;
            let mut page = document.start_page_with(settings);
            let mut surface = page.surface();
            for op in ops {
                self.replay(op, &mut surface, &mut identifiers);
            }
            surface.finish();
            page.finish();
        }
        document.set_outline(outline(layout));
        document.set_metadata(metadata(title, language, created_at));
        document.set_tag_tree(tag_tree(layout, &identifiers));
        document.finish().map_err(write_error)
    }

    fn replay(&self, op: &Op, surface: &mut Surface<'_>, identifiers: &mut [Option<Identifier>]) {
        match op {
            Op::BeginContent { slot, actual_text } => {
                let tag = SpanTag::empty().with_actual_text(actual_text.as_deref());
                identifiers[*slot] = Some(surface.start_tagged(ContentTag::Span(tag)));
            }
            Op::BeginArtifact(kind) => {
                let kind = match kind {
                    ArtifactKind::Layout => ArtifactType::Layout,
                    ArtifactKind::Footer => ArtifactType::Footer,
                    ArtifactKind::RepeatedHeader => ArtifactType::Other,
                };
                surface.start_tagged(ContentTag::Artifact(Artifact::with_kind(kind)));
            }
            Op::EndContent | Op::EndArtifact => surface.end_tagged(),
            Op::Text {
                text,
                bold,
                size,
                color,
                x,
                baseline,
            } => {
                let (font, face) = if *bold {
                    (self.bold, self.bold_face)
                } else {
                    (self.regular, self.regular_face)
                };
                let shaped = face.shape(text);
                if shaped.glyphs.is_empty() {
                    return;
                }
                let em = face.units_per_em() as f32;
                let glyphs: Vec<KrillaGlyph> = shaped
                    .glyphs
                    .iter()
                    .map(|glyph| {
                        KrillaGlyph::new(
                            GlyphId::new(glyph.id),
                            glyph.x_advance as f32 / em,
                            glyph.x_offset as f32 / em,
                            glyph.y_offset as f32 / em,
                            0.0,
                            glyph.text_range.clone(),
                            None,
                        )
                    })
                    .collect();
                surface.set_fill(Some(fill_of(*color)));
                // Control characters in the text make krilla wrap the glyph in marked content of its own; the layout has drawn them as spaces
                // anyway (one byte each, so the glyphs' ranges still fit).
                let written: String = text
                    .chars()
                    .map(|character| {
                        if character.is_ascii_control() {
                            ' '
                        } else {
                            character
                        }
                    })
                    .collect();
                surface.draw_glyphs(
                    Point::from_xy(*x as f32, *baseline as f32),
                    &glyphs,
                    font.clone(),
                    &written,
                    *size as f32,
                    false,
                );
            }
            Op::Rect {
                x,
                top,
                width,
                height,
                color,
            } => fill_rectangle(surface, *x, *top, *width, *height, *color),
            Op::Rule {
                x1,
                x2,
                y,
                thickness,
                color,
            } => fill_rectangle(
                surface,
                *x1,
                y - thickness / 2.0,
                x2 - x1,
                *thickness,
                *color,
            ),
            Op::Circle {
                center_x,
                center_y,
                radius,
                color,
            } => {
                let (cx, cy, r) = (*center_x as f32, *center_y as f32, *radius as f32);
                let k = 0.552_285 * r;
                let mut path = PathBuilder::new();
                path.move_to(cx + r, cy);
                path.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
                path.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
                path.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
                path.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
                path.close();
                if let Some(path) = path.finish() {
                    surface.set_fill(Some(fill_of(*color)));
                    surface.draw_path(&path);
                }
            }
        }
    }
}

fn fill_rectangle(
    surface: &mut Surface<'_>,
    x: f64,
    top: f64,
    width: f64,
    height: f64,
    color: Color,
) {
    let Some(rect) = Rect::from_xywh(x as f32, top as f32, width as f32, height as f32) else {
        return;
    };
    let mut path = PathBuilder::new();
    path.push_rect(rect);
    if let Some(path) = path.finish() {
        surface.set_fill(Some(fill_of(color)));
        surface.draw_path(&path);
    }
}

/// The headings as the bookmarks of the document: an H2 is below the H1 before it, an H3 below its H2.
fn outline(layout: &Layout<'_>) -> Outline {
    fn nest(headings: &[HeadingMark], next: &mut usize, level: u16) -> Vec<OutlineNode> {
        let mut nodes = Vec::new();
        while let Some(heading) = headings.get(*next) {
            if heading.level < level {
                break;
            }
            *next += 1;
            let mut node = OutlineNode::new(
                heading.title.clone(),
                XyzDestination::new(
                    heading.page,
                    Point::from_xy(MARGIN_X as f32, heading.top as f32),
                ),
            );
            for child in nest(headings, next, heading.level + 1) {
                node.push_child(child);
            }
            nodes.push(node);
        }
        nodes
    }
    let mut outline = Outline::new();
    let mut next = 0;
    for node in nest(&layout.headings, &mut next, 1) {
        outline.push_child(node);
    }
    outline
}

/// Title, language, producer and the date the record was made.
fn metadata(title: &str, language: &str, created_at: i64) -> Metadata {
    let days = created_at.div_euclid(86_400);
    let seconds = created_at.rem_euclid(86_400);
    let (year, month, day) = CaptureTime::civil_from_days(days);
    let date = DateTime::new(year.clamp(0, 9999) as u16)
        .month(month as u8)
        .day(day as u8)
        .hour((seconds / 3600) as u8)
        .minute((seconds % 3600 / 60) as u8)
        .second((seconds % 60) as u8)
        .utc_offset_hour(0)
        .utc_offset_minute(0);
    Metadata::new()
        .title(title.to_string())
        .language(language.to_string())
        .producer("Siderea Stack".to_string())
        .creation_date(date)
}

/// The structure tree of the layout's nodes; every marked content of the pages is the child it was made for.
fn tag_tree(layout: &Layout<'_>, identifiers: &[Option<Identifier>]) -> TagTree {
    let mut tree = TagTree::new();
    for child in &layout.nodes[0].children {
        if let Some(node) = child_node(layout, identifiers, *child) {
            tree.push(node);
        }
    }
    tree
}

fn child_node(
    layout: &Layout<'_>,
    identifiers: &[Option<Identifier>],
    child: Child,
) -> Option<Node> {
    match child {
        Child::Content(slot) => identifiers[slot].map(Node::from),
        Child::Node(index) => {
            let node = &layout.nodes[index];
            let mut group = TagGroup::new(kind_of(&node.role));
            for child in &node.children {
                if let Some(node) = child_node(layout, identifiers, *child) {
                    group.push(node);
                }
            }
            Some(Node::from(group))
        }
    }
}

fn kind_of(role: &Role) -> krilla::tagging::TagKind {
    match role {
        // The Document element is made by krilla around the tree.
        Role::Document | Role::Sect => Tag::Section.into(),
        Role::P => Tag::P.into(),
        Role::Heading { level, title } => Tag::Hn(
            NonZeroU16::new(*level).unwrap_or(NonZeroU16::MIN),
            Some(title.clone()),
        )
        .into(),
        Role::L => Tag::L(ListNumbering::None).into(),
        Role::LI => Tag::LI.into(),
        Role::Lbl => Tag::Lbl.into(),
        Role::LBody => Tag::LBody.into(),
        Role::Table { summary } => Tag::Table.with_summary(Some(summary.clone())).into(),
        Role::THead => Tag::THead.into(),
        Role::TBody => Tag::TBody.into(),
        Role::TR => Tag::TR.into(),
        Role::ThColumn => Tag::TH(TableHeaderScope::Column).into(),
        Role::ThRow => Tag::TH(TableHeaderScope::Row).into(),
        Role::Td { col_span } => Tag::TD
            .with_col_span(col_span.and_then(NonZeroU32::new))
            .into(),
        Role::Span => Tag::Span.into(),
    }
}
