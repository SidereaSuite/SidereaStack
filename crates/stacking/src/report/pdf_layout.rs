//! Swift: `PDF/FrameReportPDF.swift` (`ReportPDFLayout`, SIDEREA-145). The page flow of the frame report PDF: A4, real text widths from the
//! embedded font, a table that runs over a page repeats its header row (as an artifact, so a reader does not read it twice) and a row is
//! never cut, unless it is taller than a page: then it, like a paragraph that long, is split line by line over the pages.
//!
//! The layout does not write a file: it makes the structure tree (`Node`s) and, for every page, the drawing operations (`Op`s) that the
//! writer (`pdf.rs`) replays on a krilla page. Coordinates are in points from the top left corner of the page.

use crate::l10n::{tr, trf};
use std::collections::BTreeSet;

use unicode_segmentation::UnicodeSegmentation;

use super::model::{FileRow, FrameReport, ReportLevel, StatusKind};
use super::paper::paper;
use super::pdf_text::PdfFace;
use crate::calibration_sets::MasterSlot;
use crate::frame_table::FrameStatus;
use crate::master_library::MasterKind;

pub(super) const PAGE_WIDTH: f64 = 595.276;
pub(super) const PAGE_HEIGHT: f64 = 841.890;

/// A colour as 0xRRGGBB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Color(pub u32);

impl Color {
    pub fn rgb(self) -> (u8, u8, u8) {
        (
            (self.0 >> 16 & 0xFF) as u8,
            (self.0 >> 8 & 0xFF) as u8,
            (self.0 & 0xFF) as u8,
        )
    }
}

// Page geometry in points, A4 with margins of 15 mm.
pub(super) const MARGIN_X: f64 = 42.5;
const MARGIN_TOP: f64 = 46.0;
const BOTTOM_LIMIT: f64 = PAGE_HEIGHT - 58.0;
const CONTENT_WIDTH: f64 = PAGE_WIDTH - 2.0 * MARGIN_X;
const CELL_PADDING_Y: f64 = 3.2;
/// The room a row taller than a page needs at the foot of a page to start there: below it, the row starts on the next page.
const MINIMUM_CHUNK: f64 = 40.0;

/// The structure types the report uses (all standard ones).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Role {
    Document,
    P,
    /// A heading; PDF/UA wants its text as the element's title.
    Heading {
        level: u16,
        title: String,
    },
    L,
    LI,
    Lbl,
    LBody,
    Sect,
    Table {
        summary: String,
    },
    THead,
    TBody,
    TR,
    ThColumn,
    ThRow,
    Td {
        col_span: Option<u32>,
    },
    Span,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Child {
    Node(usize),
    /// A marked content of a page; the number is its slot, the writer keeps the identifier krilla gave it there.
    Content(usize),
}

#[derive(Debug, Clone)]
pub(super) struct Node {
    pub role: Role,
    pub children: Vec<Child>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ArtifactKind {
    /// Boxes, rules and marks: decoration.
    Layout,
    /// The page footer.
    Footer,
    /// The header row of a table that goes on onto another page.
    RepeatedHeader,
}

#[derive(Debug, Clone)]
pub(super) enum Op {
    BeginContent {
        slot: usize,
        /// What a reader says the content is, when it is not what is drawn (a word cut over lines, the mark of a warning).
        actual_text: Option<String>,
    },
    EndContent,
    BeginArtifact(ArtifactKind),
    EndArtifact,
    Text {
        text: String,
        bold: bool,
        size: f64,
        color: Color,
        x: f64,
        baseline: f64,
    },
    Rect {
        x: f64,
        top: f64,
        width: f64,
        height: f64,
        color: Color,
    },
    Rule {
        x1: f64,
        x2: f64,
        y: f64,
        thickness: f64,
        color: Color,
    },
    Circle {
        center_x: f64,
        center_y: f64,
        radius: f64,
        color: Color,
    },
}

#[derive(Debug, Clone, Copy)]
struct Style {
    bold: bool,
    size: f64,
    color: Color,
}

impl Style {
    fn regular(size: f64, color: Color) -> Style {
        Style {
            bold: false,
            size,
            color,
        }
    }

    fn bold(size: f64, color: Color) -> Style {
        Style {
            bold: true,
            size,
            color,
        }
    }

    fn line_height(&self) -> f64 {
        self.size * 1.32
    }

    /// The baseline below the top of a line box: the font's ascent plus half of the line's leading.
    fn baseline_offset(&self) -> f64 {
        (self.line_height() - self.size * 1.3) / 2.0 + self.size * 1.025
    }
}

#[derive(Debug, Clone)]
struct TableColumn {
    width: f64,
    aligns_right: bool,
}

#[derive(Debug, Clone)]
struct CellLine {
    text: String,
    style: Style,
    /// The line goes on with a word the line before it cut off (a long file name), so a reader joins them without a space.
    continues_word: bool,
}

impl CellLine {
    fn new(text: impl Into<String>, style: Style) -> CellLine {
        CellLine {
            text: text.into(),
            style,
            continues_word: false,
        }
    }
}

#[derive(Debug, Clone)]
struct TableCell {
    lines: Vec<CellLine>,
    /// A cell that warns ends with a mark.
    warns: bool,
}

impl TableCell {
    fn new(lines: Vec<CellLine>) -> TableCell {
        TableCell {
            lines,
            warns: false,
        }
    }
}

#[derive(Debug, Clone)]
struct TableRow {
    cells: Vec<TableCell>,
    /// Under the row, over its full width: why the run left the frame out.
    note: Option<CellLine>,
}

#[derive(Debug, Clone)]
struct PlannedRow {
    cells: Vec<Vec<CellLine>>,
    warns: Vec<bool>,
    note: Vec<String>,
    note_style: Option<Style>,
    content_height: f64,
    note_height: f64,
    /// Set on the parts of a row taller than a page: this part goes on with the row of the part before it (the same TR and cells).
    continues: bool,
}

impl PlannedRow {
    fn height(&self) -> f64 {
        self.content_height + self.note_height
    }
}

struct TablePlan {
    columns: Vec<TableColumn>,
    header: Vec<Vec<String>>,
    header_height: f64,
    rows: Vec<PlannedRow>,
    style: Style,
    header_style: Style,
}

impl TablePlan {
    /// The room the header and the first two rows need; of a row taller than a page only the first lines have to fit (the rest goes on the
    /// next pages).
    fn minimum_height(&self) -> f64 {
        let page = BOTTOM_LIMIT - MARGIN_TOP - self.header_height;
        self.header_height
            + self
                .rows
                .iter()
                .take(2)
                .map(|row| {
                    if row.height() > page {
                        MINIMUM_CHUNK
                    } else {
                        row.height()
                    }
                })
                .sum::<f64>()
    }
}

/// The TR of a row, its cells and the cell of its note, which the parts of a row taller than a page share.
struct RowNodes {
    cells: Vec<usize>,
    note: Option<usize>,
}

/// A line of a wrapped text.
struct WrappedLine {
    text: String,
    continues_word: bool,
}

/// The space behind a cell's text: narrower in the small type of the file tables.
fn gap(style: &Style) -> f64 {
    if style.size < 8.0 { 4.0 } else { 6.0 }
}

/// The text of lines as a reader takes it: a space between lines, none where a line goes on with a word the line before it cut off. `None`
/// when that is what is drawn anyway.
fn joined_text(lines: &[(&str, bool)]) -> Option<String> {
    if !lines.iter().any(|(_, continues)| *continues) {
        return None;
    }
    let mut text = String::new();
    for (line, continues) in lines {
        if !text.is_empty() && !continues {
            text.push(' ');
        }
        text.push_str(line);
    }
    Some(text)
}

/// Where a heading was drawn, for the outline of the document (PDF/UA asks for one).
#[derive(Debug, Clone)]
pub(super) struct HeadingMark {
    pub level: u16,
    pub title: String,
    pub page: usize,
    pub top: f64,
}

pub(super) struct Layout<'a> {
    report: &'a FrameReport,
    regular: &'a PdfFace<'a>,
    bold: &'a PdfFace<'a>,
    pub nodes: Vec<Node>,
    pub pages: Vec<Vec<Op>>,
    pub slots: usize,
    pub headings: Vec<HeadingMark>,
    /// The distance from the top of the page to the next thing to draw.
    y: f64,
}

impl<'a> Layout<'a> {
    pub fn new(report: &'a FrameReport, regular: &'a PdfFace<'a>, bold: &'a PdfFace<'a>) -> Self {
        Layout {
            report,
            regular,
            bold,
            nodes: vec![Node {
                role: Role::Document,
                children: Vec::new(),
            }],
            pages: vec![Vec::new()],
            slots: 0,
            headings: Vec::new(),
            y: MARGIN_TOP,
        }
    }

    // MARK: Nodes and operations

    fn add(&mut self, parent: usize, role: Role) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            role,
            children: Vec::new(),
        });
        self.nodes[parent].children.push(Child::Node(id));
        id
    }

    fn push(&mut self, op: Op) {
        if let Some(page) = self.pages.last_mut() {
            page.push(op);
        }
    }

    fn begin_content(&mut self, node: usize, actual_text: Option<String>) {
        let slot = self.slots;
        self.slots += 1;
        self.nodes[node].children.push(Child::Content(slot));
        self.push(Op::BeginContent { slot, actual_text });
    }

    fn end_content(&mut self) {
        self.push(Op::EndContent);
    }

    fn begin_artifact(&mut self, kind: ArtifactKind) {
        self.push(Op::BeginArtifact(kind));
    }

    fn end_artifact(&mut self) {
        self.push(Op::EndArtifact);
    }

    fn text(&mut self, text: &str, style: &Style, x: f64, baseline: f64) {
        self.push(Op::Text {
            text: text.to_string(),
            bold: style.bold,
            size: style.size,
            color: style.color,
            x,
            baseline,
        });
    }

    fn rule(&mut self, x1: f64, x2: f64, y: f64, thickness: f64, color: Color) {
        self.push(Op::Rule {
            x1,
            x2,
            y,
            thickness,
            color,
        });
    }

    fn rectangle(&mut self, x: f64, top: f64, width: f64, height: f64, color: Color) {
        self.push(Op::Rect {
            x,
            top,
            width,
            height,
            color,
        });
    }

    // MARK: Styles

    fn body() -> Style {
        Style::regular(10.0, paper().ink)
    }

    fn small() -> Style {
        Style::regular(8.5, paper().ink)
    }

    /// The file tables have up to twelve columns, so their type is the smallest.
    fn file_text(&self) -> Style {
        Style::regular(
            if self.report.mosaic_tiles.is_empty() {
                7.5
            } else {
                7.0
            },
            paper().ink,
        )
    }

    fn face(&self, style: &Style) -> &PdfFace<'a> {
        if style.bold { self.bold } else { self.regular }
    }

    fn width(&self, text: &str, style: &Style) -> f64 {
        self.face(style).width(text, style.size)
    }

    // MARK: Composition

    pub fn compose(&mut self) {
        let document = 0;
        self.masthead(document);
        self.tiles(document);
        self.nights(document);
        self.mosaic_tiles(document);
        self.calibration(document);
        if self.report.level == ReportLevel::Detailed {
            self.assignments(document);
            self.files(document);
        }
        self.footers();
    }

    fn masthead(&mut self, parent: usize) {
        self.begin_artifact(ArtifactKind::Layout);
        self.rectangle(MARGIN_X, self.y - 10.0, CONTENT_WIDTH, 3.0, paper().accent);
        self.end_artifact();
        let report = self.report;
        self.paragraph(
            "Siderea Stack · Frame report",
            Role::P,
            Style::bold(9.0, paper().muted),
            parent,
            0.0,
            2.0,
        );
        self.paragraph(
            &report.title,
            Role::Heading {
                level: 1,
                title: String::new(),
            },
            Style::bold(20.0, paper().ink),
            parent,
            0.0,
            3.0,
        );
        self.paragraph(
            &report.result_line,
            Role::P,
            Style::regular(10.0, paper().muted),
            parent,
            0.0,
            6.0,
        );
        if !report.span_line.is_empty() {
            self.paragraph(
                &report.span_line,
                Role::P,
                Style::bold(13.0, paper().ink),
                parent,
                0.0,
                2.0,
            );
        }
        self.paragraph(
            &report.created_line,
            Role::P,
            Style::regular(10.0, paper().muted),
            parent,
            0.0,
            2.0,
        );
        if let Some(field) = &report.field {
            self.paragraph(&field.line, Role::P, Self::body(), parent, 0.0, 2.0);
            if let Some(objects) = &field.objects_line {
                self.paragraph(objects, Role::P, Self::body(), parent, 0.0, 2.0);
            }
            self.paragraph(
                &field.source_line,
                Role::P,
                Style::regular(8.5, paper().muted),
                parent,
                0.0,
                2.0,
            );
        }
        self.y += 8.0;
    }

    fn tiles(&mut self, parent: usize) {
        let report = self.report;
        if report.tiles.is_empty() {
            return;
        }
        let count = report.tiles.len() as f64;
        let (gap, padding) = (8.0, 7.0);
        let tile_width = (CONTENT_WIDTH - gap * (count - 1.0)) / count;
        let inner = tile_width - 2.0 * padding - 3.0;
        let value_style = Style::bold(16.0, paper().ink);
        let label_style = Style::bold(8.5, paper().ink);
        let note_style = Style::regular(7.5, paper().muted);
        struct Laid {
            value: String,
            label: Vec<String>,
            note: Vec<String>,
        }
        let laid: Vec<Laid> = report
            .tiles
            .iter()
            .map(|tile| Laid {
                value: tile.value.clone(),
                label: self.wrap(&tile.label, &label_style, inner),
                note: tile
                    .note
                    .as_ref()
                    .map(|note| self.wrap(note, &note_style, inner))
                    .unwrap_or_default(),
            })
            .collect();
        let height = padding * 2.0
            + value_style.size * 1.2
            + 3.0
            + laid.iter().map(|tile| tile.label.len()).max().unwrap_or(1) as f64
                * label_style.line_height()
            + laid.iter().map(|tile| tile.note.len()).max().unwrap_or(0) as f64
                * note_style.line_height();
        self.ensure(height + 6.0);
        // The boxes are decoration: they are drawn first, as artifacts, and the texts on them are content.
        self.begin_artifact(ArtifactKind::Layout);
        for index in 0..laid.len() {
            let x = MARGIN_X + index as f64 * (tile_width + gap);
            self.rectangle(x, self.y, tile_width, height, paper().panel);
            self.rectangle(x, self.y, 3.0, height, paper().accent);
        }
        self.end_artifact();
        let list = self.add(parent, Role::L);
        for (index, tile) in laid.iter().enumerate() {
            let x = MARGIN_X + index as f64 * (tile_width + gap) + 3.0 + padding;
            let item = self.add(list, Role::LI);
            let mut top = self.y + padding;
            let label = self.add(item, Role::Lbl);
            self.begin_content(label, None);
            self.text(&tile.value, &value_style, x, top + value_style.size);
            self.end_content();
            top += value_style.size * 1.2 + 3.0;
            let body = self.add(item, Role::LBody);
            self.begin_content(body, None);
            for line in &tile.label {
                self.text(line, &label_style, x, top + label_style.baseline_offset());
                top += label_style.line_height();
            }
            for line in &tile.note {
                self.text(line, &note_style, x, top + note_style.baseline_offset());
                top += note_style.line_height();
            }
            self.end_content();
        }
        self.y += height + 6.0;
    }

    // MARK: Sections

    fn nights(&mut self, parent: usize) {
        let report = self.report;
        if report.nights.is_empty() {
            return;
        }
        let small = Self::small();
        let headings = &report.headings;
        let rows: Vec<TableRow> = report
            .nights
            .iter()
            .map(|night| {
                let mut lines: Vec<CellLine> = night
                    .lights
                    .iter()
                    .map(|text| CellLine::new(text.as_str(), small))
                    .collect();
                if let Some(out) = &night.left_out {
                    lines.push(CellLine::new(
                        out.as_str(),
                        Style::regular(small.size, paper().muted),
                    ));
                }
                if lines.is_empty() {
                    lines.push(CellLine::new(
                        super::model::DASH,
                        Style::regular(small.size, paper().muted),
                    ));
                }
                TableRow {
                    cells: vec![
                        TableCell::new(vec![CellLine::new(
                            night.title.as_str(),
                            Style::bold(small.size, paper().ink),
                        )]),
                        TableCell::new(lines),
                        Self::number(&night.flats),
                        Self::number(&night.darks),
                        Self::number(&night.bias),
                    ],
                    note: None,
                }
            })
            .collect();
        let header = vec![
            headings.night.clone(),
            headings.lights.clone(),
            headings.flats.clone(),
            headings.darks.clone(),
            headings.bias.clone(),
        ];
        self.table_section(
            &report.section_titles.nights,
            &header,
            &rows,
            &[2, 3, 4],
            Some(1),
            parent,
        );
    }

    fn mosaic_tiles(&mut self, parent: usize) {
        let report = self.report;
        if report.mosaic_tiles.is_empty() {
            return;
        }
        let small = Self::small();
        let headings = &report.headings;
        let rows: Vec<TableRow> = report
            .mosaic_tiles
            .iter()
            .map(|tile| TableRow {
                cells: vec![
                    TableCell::new(vec![CellLine::new(
                        tile.title.as_str(),
                        Style::bold(small.size, paper().ink),
                    )]),
                    Self::number(&tile.lights),
                    Self::number(&tile.exposure),
                    TableCell::new(vec![CellLine::new(tile.reference.as_str(), small)]),
                    Self::number(&tile.weight),
                ],
                note: None,
            })
            .collect();
        let header = vec![
            headings.tile.clone(),
            headings.light_group.clone(),
            headings.exposure_total.clone(),
            headings.reference.clone(),
            headings.weight.clone(),
        ];
        self.table_section(
            &report.section_titles.tiles,
            &header,
            &rows,
            &[1, 2, 4],
            Some(3),
            parent,
        );
    }

    fn calibration(&mut self, parent: usize) {
        let report = self.report;
        let Some(calibration) = &report.calibration else {
            return;
        };
        let small = Self::small();
        let excluded = FrameStatus::Excluded.text();
        let muted_small = Style::regular(small.size, paper().muted);
        // The columns go into several tables of about the same size when they would get narrower than `minimum_column_width`; every table
        // repeats the session column.
        let minimum_column_width = 56.0;
        let widest_title = calibration
            .rows
            .iter()
            .map(|row| self.width(&row.title, &Style::bold(small.size, paper().ink)))
            .fold(0.0, f64::max);
        let first = (widest_title + 8.0).clamp(60.0, CONTENT_WIDTH * 0.34);
        let fitting = (((CONTENT_WIDTH - first) / minimum_column_width).floor() as usize).max(1);
        let block_count = calibration.columns.len().div_ceil(fitting).max(1);
        let block_size = calibration.columns.len().div_ceil(block_count).max(1);
        let title = &report.section_titles.calibration;
        let section = self.add(parent, Role::Sect);
        for block_index in 0..block_count {
            let start = (block_index * block_size).min(calibration.columns.len());
            let end = ((block_index + 1) * block_size).min(calibration.columns.len());
            let columns = &calibration.columns[start..end];
            let rows: Vec<TableRow> =
                calibration
                    .rows
                    .iter()
                    .map(|row| {
                        let mut row_header = vec![CellLine::new(
                            row.title.as_str(),
                            Style::bold(
                                small.size,
                                if row.is_excluded {
                                    paper().muted
                                } else {
                                    paper().ink
                                },
                            ),
                        )];
                        if row.is_excluded {
                            row_header.push(CellLine::new(excluded.as_str(), muted_small));
                        }
                        let mut cells = vec![TableCell::new(row_header)];
                        cells.extend(row.cells.iter().skip(start).take(columns.len()).map(
                            |cell| TableCell {
                                lines: vec![CellLine::new(
                                    cell.text.as_str(),
                                    if row.is_excluded { muted_small } else { small },
                                )],
                                warns: cell.warns,
                            },
                        ));
                        TableRow { cells, note: None }
                    })
                    .collect();
            let heading = if block_count > 1 {
                trf(
                    "%@ (%lld of %lld)",
                    &[&title, &(block_index + 1), &block_count],
                )
            } else {
                title.clone()
            };
            let mut header = vec![report.headings.session.clone()];
            header.extend(columns.iter().cloned());
            let fixed = self.fit_columns(&header, &rows, &[], None, Some(first), &[], None);
            let plan = self.table_plan(&header, &rows, fixed, None);
            self.heading2(&heading, section, plan.minimum_height());
            self.draw(&plan, &heading, section, None);
        }
        for text in &calibration.warnings {
            self.warning_paragraph(text, &tr("Warning"), section);
        }
    }

    fn assignments(&mut self, parent: usize) {
        let report = self.report;
        if report.assignments.is_empty() {
            return;
        }
        let small = Self::small();
        let slot_title = |kind| MasterSlot::new(kind, None, None).title();
        let rows: Vec<TableRow> = report
            .assignments
            .iter()
            .map(|row| TableRow {
                cells: vec![
                    TableCell::new(vec![CellLine::new(
                        row.session.as_str(),
                        Style::bold(small.size, paper().ink),
                    )]),
                    Self::number(&row.lights),
                    Self::number(&row.flat),
                    Self::number(&row.dark),
                    Self::number(&row.bias),
                ],
                note: None,
            })
            .collect();
        let header = vec![
            report.headings.session.clone(),
            report.headings.light_group.clone(),
            slot_title(MasterKind::Flat),
            slot_title(MasterKind::Dark),
            slot_title(MasterKind::Bias),
        ];
        self.table_section(
            &report.section_titles.calibration_per_group,
            &header,
            &rows,
            &[],
            None,
            parent,
        );
    }

    fn files(&mut self, parent: usize) {
        let report = self.report;
        let headings = &report.headings;
        let mut header = vec![
            headings.file.clone(),
            headings.utc.clone(),
            headings.local.clone(),
            headings.exposure.clone(),
            headings.filter.clone(),
            headings.gain.clone(),
            headings.temperature.clone(),
            headings.fwhm.clone(),
            headings.stars.clone(),
            headings.score.clone(),
            headings.status.clone(),
        ];
        if !report.mosaic_tiles.is_empty() {
            header.push(headings.tile.clone());
        }
        let right_aligned = [1usize, 2, 3, 5, 6, 7, 8, 9];
        let section = self.add(parent, Role::Sect);
        self.heading2(&report.section_titles.files, section, 150.0);

        // The columns are the same in every table of the section, so the tables line up from block to block.
        let file_text = self.file_text();
        let all: Vec<TableRow> = report
            .sections
            .iter()
            .flat_map(|section| section.blocks.iter())
            .flat_map(|block| block.rows.iter())
            .map(|row| self.file_row(row))
            .collect();
        let columns = self.fit_columns(
            &header,
            &all,
            &right_aligned,
            Some(0),
            None,
            &[1, 2],
            Some(file_text),
        );
        drop(all);

        for night in &report.sections {
            self.heading(
                3,
                &night.title,
                Style::bold(13.0, paper().ink),
                section,
                12.0,
                2.0,
                80.0,
            );
            for block in &night.blocks {
                let rows: Vec<TableRow> = block.rows.iter().map(|row| self.file_row(row)).collect();
                let block_plan = self.table_plan(&header, &rows, columns.clone(), Some(file_text));
                self.heading(
                    4,
                    &block.title,
                    Style::bold(10.0, paper().muted),
                    section,
                    8.0,
                    2.0,
                    block_plan.minimum_height(),
                );
                self.draw(
                    &block_plan,
                    &format!("{} – {}", night.title, block.title),
                    section,
                    None,
                );
            }
        }
        for note in &report.footnotes {
            self.paragraph(
                note,
                Role::P,
                Style::regular(8.0, paper().muted),
                section,
                6.0,
                0.0,
            );
        }
    }

    fn file_row(&self, row: &FileRow) -> TableRow {
        let text = self.file_text();
        let status_style = match row.status_kind {
            StatusKind::Used => text,
            StatusKind::Reference => Style::bold(text.size, paper().accent_text),
            StatusKind::Skipped => Style::bold(text.size, paper().warning_text),
            StatusKind::Left => Style::regular(text.size, paper().muted),
        };
        let cell = |value: &str, style: Option<Style>| {
            TableCell::new(vec![CellLine::new(value, style.unwrap_or(text))])
        };
        let local = format!(
            "{}{}",
            row.local,
            if row.uses_camera_clock { " †" } else { "" }
        );
        let mut cells = vec![
            TableCell::new(vec![CellLine::new(
                row.name.as_str(),
                Style::bold(text.size, paper().ink),
            )]),
            cell(&row.utc, None),
            cell(&local, None),
            cell(&row.exposure, None),
            cell(&row.filter, None),
            cell(&row.gain, None),
            cell(&row.temperature, None),
            cell(&row.fwhm, None),
            cell(&row.stars, None),
            cell(&row.score, None),
            cell(&row.status, Some(status_style)),
        ];
        if let Some(tile) = &row.tile {
            cells.push(cell(tile, None));
        }
        TableRow {
            cells,
            note: row.note.as_ref().map(|note| {
                CellLine::new(
                    note.as_str(),
                    Style::regular(text.size, paper().warning_text),
                )
            }),
        }
    }

    fn number(value: &str) -> TableCell {
        TableCell::new(vec![CellLine::new(value, Self::small())])
    }

    // MARK: Text blocks

    fn wrap(&self, text: &str, style: &Style, max_width: f64) -> Vec<String> {
        self.wrap_lines(text, style, max_width)
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    /// The lines of `text` within `max_width`; `continues_word` marks a line that goes on with a word the line before it cut off.
    fn wrap_lines(&self, text: &str, style: &Style, max_width: f64) -> Vec<WrappedLine> {
        let face = self.face(style);
        let fits = |candidate: &str| face.width(candidate, style.size) <= max_width + 0.01;
        let mut lines: Vec<WrappedLine> = Vec::new();
        for paragraph in text.split('\n') {
            let mut current = String::new();
            let mut current_continues = false;
            for word in paragraph.split(' ').filter(|word| !word.is_empty()) {
                let candidate = if current.is_empty() {
                    word.to_string()
                } else {
                    format!("{current} {word}")
                };
                if fits(&candidate) {
                    current = candidate;
                    continue;
                }
                if !current.is_empty() {
                    lines.push(WrappedLine {
                        text: std::mem::take(&mut current),
                        continues_word: current_continues,
                    });
                    current_continues = false;
                }
                let mut rest: Vec<&str> = word.graphemes(true).collect();
                let mut continues = false;
                while !rest.is_empty() {
                    let whole = rest.concat();
                    if fits(&whole) {
                        current = whole;
                        current_continues = continues;
                        break;
                    }
                    let piece = Self::prefix_of(&rest, &fits);
                    lines.push(WrappedLine {
                        text: rest[..piece].concat(),
                        continues_word: continues,
                    });
                    continues = true;
                    rest.drain(..piece);
                }
            }
            lines.push(WrappedLine {
                text: current,
                continues_word: current_continues,
            });
        }
        if lines.is_empty() {
            lines.push(WrappedLine {
                text: String::new(),
                continues_word: false,
            });
        }
        lines
    }

    /// How many characters of `word` fit on a line: up to the last natural break (after _ - . / ,) in the second half when there is one.
    fn prefix_of(word: &[&str], fits: &dyn Fn(&str) -> bool) -> usize {
        let mut count = 1;
        while count < word.len() && fits(&word[..=count].concat()) {
            count += 1;
        }
        if let Some(break_at) = word[..count]
            .iter()
            .rposition(|character| matches!(*character, "_" | "-" | "." | "/" | ","))
            && break_at + 1 > count / 2
            && break_at + 1 < word.len()
        {
            return break_at + 1;
        }
        count
    }

    fn ensure(&mut self, height: f64) {
        if self.y > MARGIN_TOP && self.y + height > BOTTOM_LIMIT {
            self.new_page();
        }
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = MARGIN_TOP;
    }

    /// A paragraph or heading: one marked-content sequence with all its lines, kept together on one page. One that is taller than a page is
    /// split line by line: it goes on on the next page as another sequence of the same element.
    fn paragraph(
        &mut self,
        text: &str,
        role: Role,
        style: Style,
        parent: usize,
        before: f64,
        after: f64,
    ) -> usize {
        self.paragraph_indented(text, role, style, parent, before, after, 0.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn paragraph_indented(
        &mut self,
        text: &str,
        role: Role,
        style: Style,
        parent: usize,
        before: f64,
        after: f64,
        indent: f64,
    ) -> usize {
        let lines = self.wrap_lines(text, &style, CONTENT_WIDTH - indent);
        let level = match &role {
            Role::Heading { level, .. } => Some(*level),
            _ => None,
        };
        let role = match role {
            Role::Heading { level, .. } => Role::Heading {
                level,
                title: text.to_string(),
            },
            other => other,
        };
        let node = self.add(parent, role);
        let mark = level.map(|level| (level, text));
        self.lines_into(&lines, node, &style, before, after, indent, mark);
        node
    }

    #[allow(clippy::too_many_arguments)]
    fn lines_into(
        &mut self,
        lines: &[WrappedLine],
        node: usize,
        style: &Style,
        before: f64,
        after: f64,
        indent: f64,
        heading: Option<(u16, &str)>,
    ) {
        let height = lines.len() as f64 * style.line_height();
        let whole = before + height + after;
        if whole <= BOTTOM_LIMIT - MARGIN_TOP {
            self.ensure(whole);
        } else {
            // It will not fit on any page: it starts where there is room for a few lines.
            self.ensure(before + MINIMUM_CHUNK);
        }
        if self.y > MARGIN_TOP {
            self.y += before;
        }
        let mut remaining = lines;
        let mut marked = heading.is_none();
        while !remaining.is_empty() {
            let mut room = ((BOTTOM_LIMIT - self.y) / style.line_height()).floor() as i64;
            if room < 1 && self.y > MARGIN_TOP {
                self.new_page();
                room = ((BOTTOM_LIMIT - self.y) / style.line_height()).floor() as i64;
            }
            if !marked && let Some((level, title)) = heading {
                self.headings.push(HeadingMark {
                    level,
                    title: title.to_string(),
                    page: self.pages.len() - 1,
                    top: self.y,
                });
                marked = true;
            }
            let take = (room.max(1) as usize).min(remaining.len());
            let (chunk, rest) = remaining.split_at(take);
            let parts: Vec<(&str, bool)> = chunk
                .iter()
                .map(|line| (line.text.as_str(), line.continues_word))
                .collect();
            self.begin_content(node, joined_text(&parts));
            for line in chunk {
                self.text(
                    &line.text,
                    style,
                    MARGIN_X + indent,
                    self.y + style.baseline_offset(),
                );
                self.y += style.line_height();
            }
            self.end_content();
            remaining = rest;
            if !remaining.is_empty() {
                self.new_page();
            }
        }
        self.y += after;
    }

    /// A heading of `level`; `following` is the room the first thing after it needs, which has to be on the same page.
    #[allow(clippy::too_many_arguments)]
    fn heading(
        &mut self,
        level: u16,
        text: &str,
        style: Style,
        parent: usize,
        before: f64,
        after: f64,
        following: f64,
    ) {
        let lines = self.wrap(text, &style, CONTENT_WIDTH);
        self.ensure(before + lines.len() as f64 * style.line_height() + after + following);
        self.paragraph(
            text,
            Role::Heading {
                level,
                title: String::new(),
            },
            style,
            parent,
            before,
            after,
        );
    }

    fn heading2(&mut self, text: &str, parent: usize, following: f64) {
        let style = Style::bold(11.0, paper().ink);
        self.heading(2, text, style, parent, 18.0, 0.0, following + 8.0);
        self.begin_artifact(ArtifactKind::Layout);
        self.rule(
            MARGIN_X,
            MARGIN_X + CONTENT_WIDTH,
            self.y + 1.5,
            1.0,
            paper().accent,
        );
        self.end_artifact();
        self.y += 7.0;
    }

    /// An H2 section (`Sect`) that holds one table.
    fn table_section(
        &mut self,
        title: &str,
        header: &[String],
        rows: &[TableRow],
        right_aligned: &[usize],
        flexible: Option<usize>,
        parent: usize,
    ) {
        let node = self.add(parent, Role::Sect);
        let fixed = self.fit_columns(header, rows, right_aligned, flexible, None, &[], None);
        let plan = self.table_plan(header, rows, fixed, None);
        self.draw(&plan, title, node, Some(title));
    }

    fn warning_paragraph(&mut self, text: &str, word: &str, parent: usize) {
        let style = Style::regular(9.0, paper().ink);
        let indent = 16.0;
        let lines = self.wrap_lines(text, &style, CONTENT_WIDTH - indent);
        let height = lines.len() as f64 * style.line_height();
        self.ensure(height + 6.0);
        self.y += 6.0;
        let node = self.add(parent, Role::P);
        let mark = self.add(node, Role::Span);
        self.warn_mark(
            mark,
            &format!("{word}:"),
            MARGIN_X + 5.0,
            self.y + style.line_height() / 2.0,
        );
        let parts: Vec<(&str, bool)> = lines
            .iter()
            .map(|line| (line.text.as_str(), line.continues_word))
            .collect();
        self.begin_content(node, joined_text(&parts));
        for line in &lines {
            self.text(
                &line.text,
                &style,
                MARGIN_X + indent,
                self.y + style.baseline_offset(),
            );
            self.y += style.line_height();
        }
        self.end_content();
    }

    /// The round "!" mark of a warning: the disc is decoration, the "!" is content that reads as `actual_text`: "Warning:" before a warning
    /// paragraph, which goes on with the sentence, and "Warning" in a table cell, where the cell's own words follow.
    fn warn_mark(&mut self, span: usize, actual_text: &str, x: f64, center_y: f64) {
        let radius = 5.0;
        self.begin_artifact(ArtifactKind::Layout);
        self.push(Op::Circle {
            center_x: x,
            center_y,
            radius,
            color: paper().warning_text,
        });
        self.end_artifact();
        self.begin_content(span, Some(actual_text.to_string()));
        let mark_width = self.bold.width("!", 8.0);
        self.text(
            "!",
            &Style::bold(8.0, paper().paper),
            x - mark_width / 2.0,
            center_y + 2.8,
        );
        self.end_content();
    }

    // MARK: Tables

    /// Column widths from the content: every column as wide as its widest cell (a column that wraps keeps its widest word), the remaining
    /// width to the `flexible` column or shared out by the widths; too wide a table shrinks the columns that can wrap.
    #[allow(clippy::too_many_arguments)]
    fn fit_columns(
        &self,
        header: &[String],
        rows: &[TableRow],
        right_aligned: &[usize],
        flexible: Option<usize>,
        first_column: Option<f64>,
        wrappable: &[usize],
        style: Option<Style>,
    ) -> Vec<TableColumn> {
        let style = style.unwrap_or_else(Self::small);
        let header_style = Style::bold(style.size, paper().muted);
        let count = header.len();
        let gap = gap(&style);
        let mut natural: Vec<f64> = header
            .iter()
            .map(|text| self.width(text, &header_style) + gap)
            .collect();
        let mut minimum: Vec<f64> = header
            .iter()
            .map(|text| {
                text.split(' ')
                    .filter(|word| !word.is_empty())
                    .map(|word| self.width(word, &header_style))
                    .fold(0.0, f64::max)
                    + gap
            })
            .collect();
        for row in rows {
            for (index, cell) in row.cells.iter().enumerate().take(count) {
                let mark = if cell.warns { 14.0 } else { 0.0 };
                for line in &cell.lines {
                    natural[index] =
                        natural[index].max(self.width(&line.text, &line.style) + gap + mark);
                    let widest = line
                        .text
                        .split(' ')
                        .filter(|word| !word.is_empty())
                        .map(|word| self.width(word, &line.style))
                        .fold(0.0, f64::max);
                    minimum[index] = minimum[index].max(widest + gap + mark);
                }
            }
        }
        if let Some(first) = first_column {
            natural[0] = first;
        }
        // Columns of numbers never wrap; text columns keep their widest word, but not less than 54 pt (or what they need, if that is less).
        for column in 0..count {
            minimum[column] = if right_aligned.contains(&column) && !wrappable.contains(&column) {
                natural[column]
            } else if wrappable.contains(&column) {
                natural[column].min(minimum[column])
            } else {
                natural[column].min(minimum[column].max(54.0))
            };
        }
        if let Some(flexible) = flexible
            && flexible < count
        {
            minimum[flexible] = natural[flexible].min(if flexible == 0 { 90.0 } else { 60.0 });
        }
        Self::distribute(&natural, &minimum, flexible, right_aligned)
            .into_iter()
            .enumerate()
            .map(|(index, width)| TableColumn {
                width,
                aligns_right: right_aligned.contains(&index),
            })
            .collect()
    }

    fn distribute(
        natural: &[f64],
        minimum: &[f64],
        flexible: Option<usize>,
        fixed: &[usize],
    ) -> Vec<f64> {
        let available = CONTENT_WIDTH;
        let total: f64 = natural.iter().sum();
        if total <= available {
            // The extra width goes to the flexible column, or is shared by the text columns in proportion to their widths; columns of
            // numbers keep theirs.
            let mut widths = natural.to_vec();
            let extra = available - total;
            if let Some(flexible) = flexible.filter(|flexible| *flexible < natural.len()) {
                widths[flexible] += extra;
            } else {
                let sharing: Vec<usize> = (0..natural.len())
                    .filter(|index| !fixed.contains(index))
                    .collect();
                let base: f64 = sharing.iter().map(|index| natural[*index]).sum();
                if base > 0.0 {
                    for index in sharing {
                        widths[index] += extra * natural[index] / base;
                    }
                } else {
                    widths = natural
                        .iter()
                        .map(|width| width * available / total)
                        .collect();
                }
            }
            return widths;
        }
        // Too wide: columns shrink towards their minimum, in proportion to what they can give up.
        let slack: Vec<f64> = natural
            .iter()
            .zip(minimum)
            .map(|(natural, minimum)| (natural - minimum).max(0.0))
            .collect();
        let give: f64 = slack.iter().sum();
        let needed = total - available;
        if give >= needed {
            return natural
                .iter()
                .zip(&slack)
                .map(|(natural, slack)| natural - slack * needed / give)
                .collect();
        }
        // Even the minimum is too wide: everything shares what there is.
        let minimum_total: f64 = minimum.iter().sum();
        minimum
            .iter()
            .map(|minimum| minimum * available / minimum_total)
            .collect()
    }

    fn table_plan(
        &self,
        header: &[String],
        rows: &[TableRow],
        columns: Vec<TableColumn>,
        style: Option<Style>,
    ) -> TablePlan {
        let style = style.unwrap_or_else(Self::small);
        let header_style = Style::bold(style.size, paper().muted);
        let count = header.len();
        let gap = gap(&style);
        // Header texts wrap too.
        let header_lines: Vec<Vec<String>> = (0..count)
            .map(|index| {
                self.wrap(
                    &header[index],
                    &header_style,
                    (columns[index].width - if index == count - 1 { 0.0 } else { gap }).max(8.0),
                )
            })
            .collect();
        let header_height = header_lines.iter().map(Vec::len).max().unwrap_or(1) as f64
            * header_style.line_height()
            + 2.0 * CELL_PADDING_Y
            + 1.0;
        let mut planned = Vec::with_capacity(rows.len());
        for row in rows {
            let mut cells: Vec<Vec<CellLine>> = Vec::new();
            let mut warns = Vec::new();
            let mut content_height = 0.0f64;
            for (index, cell) in row.cells.iter().enumerate() {
                let available =
                    columns[index].width - if index == columns.len() - 1 { 0.0 } else { gap };
                let mut lines: Vec<CellLine> = Vec::new();
                for line in &cell.lines {
                    for piece in self.wrap_lines(&line.text, &line.style, available) {
                        lines.push(CellLine {
                            text: piece.text,
                            style: line.style,
                            continues_word: piece.continues_word,
                        });
                    }
                }
                let mut height: f64 = lines.iter().map(|line| line.style.line_height()).sum();
                // The mark of a warning sits behind the last line, or on a line of its own when that is full.
                if cell.warns
                    && let Some(last) = lines.last()
                    && self.width(&last.text, &last.style) + 14.0 > available
                {
                    height += last.style.line_height();
                }
                content_height = content_height.max(height);
                cells.push(lines);
                warns.push(cell.warns);
            }
            let mut note = Vec::new();
            let mut note_height = 0.0;
            if let Some(line) = &row.note {
                note = self.wrap(&line.text, &line.style, CONTENT_WIDTH - 12.0);
                note_height = note.len() as f64 * line.style.line_height() + 2.0;
            }
            planned.push(PlannedRow {
                cells,
                warns,
                note,
                note_style: row.note.as_ref().map(|line| line.style),
                content_height: content_height + 2.0 * CELL_PADDING_Y,
                note_height,
                continues: false,
            });
        }
        TablePlan {
            columns,
            header: header_lines,
            header_height,
            rows: planned,
            style,
            header_style,
        }
    }

    fn draw(&mut self, plan: &TablePlan, summary: &str, parent: usize, heading_text: Option<&str>) {
        match heading_text {
            Some(text) => self.heading2(text, parent, plan.minimum_height()),
            None => self.ensure(plan.minimum_height()),
        }
        let table = self.add(
            parent,
            Role::Table {
                summary: summary.to_string(),
            },
        );
        let head = self.add(table, Role::THead);
        let head_row = self.add(head, Role::TR);
        self.draw_header(plan, Some(head_row));
        let body = self.add(table, Role::TBody);
        // What is below the repeated header of a page.
        let page_room = BOTTOM_LIMIT - MARGIN_TOP - plan.header_height;
        let mut nodes: Option<RowNodes> = None;
        for row in &plan.rows {
            if row.height() > page_room {
                // A row taller than a page: it is split line by line, the first part into what is left of this page.
                if BOTTOM_LIMIT - self.y < MINIMUM_CHUNK {
                    self.new_page();
                    self.draw_header(plan, None);
                }
                for part in self.split(row, plan, BOTTOM_LIMIT - self.y, page_room) {
                    if part.continues {
                        self.new_page();
                        self.draw_header(plan, None);
                    }
                    self.draw_row(&part, plan, body, &mut nodes);
                }
                continue;
            }
            if self.y + row.height() > BOTTOM_LIMIT {
                self.new_page();
                self.draw_header(plan, None);
            }
            self.draw_row(row, plan, body, &mut nodes);
        }
        self.y += 4.0;
    }

    /// A row taller than a page as parts that each fit the room they are given: `first_room` for the first, `page_room` for the others. The
    /// lines of every cell are taken in order until the room is used up (at least one, so the row always goes on); the lines of the note
    /// come after the last line of the last cell. The parts share one TR and one set of cells (`continues`).
    fn split(
        &self,
        row: &PlannedRow,
        plan: &TablePlan,
        first_room: f64,
        page_room: f64,
    ) -> Vec<PlannedRow> {
        let count = row.cells.len();
        let gap = gap(&plan.style);
        let mut cursors = vec![0usize; count];
        let mut note_cursor = 0usize;
        let mut parts: Vec<PlannedRow> = Vec::new();
        loop {
            let has_cell_lines = (0..count).any(|index| cursors[index] < row.cells[index].len());
            if !(has_cell_lines || note_cursor < row.note.len()) {
                break;
            }
            let room = if parts.is_empty() {
                first_room
            } else {
                page_room
            };
            let with_cells = has_cell_lines;
            let cell_room = room
                - if with_cells {
                    2.0 * CELL_PADDING_Y
                } else {
                    0.0
                };
            let mut cells: Vec<Vec<CellLine>> = Vec::new();
            let mut warns = Vec::new();
            let mut tallest = 0.0f64;
            for index in 0..count {
                let lines = &row.cells[index];
                let available =
                    plan.columns[index].width - if index == count - 1 { 0.0 } else { gap };
                let mut taken: Vec<CellLine> = Vec::new();
                let mut height = 0.0;
                while cursors[index] < lines.len() {
                    let line = &lines[cursors[index]];
                    // The mark of a warning sits behind the last line, or on a line of its own when that is full.
                    let is_last = cursors[index] == lines.len() - 1;
                    let mark = if is_last
                        && row.warns[index]
                        && self.width(&line.text, &line.style) + 14.0 > available
                    {
                        line.style.line_height()
                    } else {
                        0.0
                    };
                    if !taken.is_empty() && height + line.style.line_height() + mark > cell_room {
                        break;
                    }
                    taken.push(line.clone());
                    height += line.style.line_height() + mark;
                    cursors[index] += 1;
                }
                warns.push(row.warns[index] && !taken.is_empty() && cursors[index] == lines.len());
                cells.push(taken);
                tallest = tallest.max(height);
            }
            let content_height = if with_cells {
                tallest + 2.0 * CELL_PADDING_Y
            } else {
                0.0
            };
            let still_cell_lines = (0..count).any(|index| cursors[index] < row.cells[index].len());
            let mut note: Vec<String> = Vec::new();
            let mut note_height = 0.0;
            if !still_cell_lines
                && note_cursor < row.note.len()
                && let Some(style) = row.note_style
            {
                while note_cursor < row.note.len() {
                    let next = (note.len() + 1) as f64 * style.line_height() + 2.0;
                    if (with_cells || !note.is_empty()) && content_height + next > room {
                        break;
                    }
                    note.push(row.note[note_cursor].clone());
                    note_cursor += 1;
                    note_height = next;
                }
            }
            let continues = !parts.is_empty();
            parts.push(PlannedRow {
                cells,
                warns,
                note,
                note_style: row.note_style,
                content_height,
                note_height,
                continues,
            });
        }
        parts
    }

    /// The header row. On the first page it is the table's THead; where a table goes on onto another page it is repeated as an artifact.
    fn draw_header(&mut self, plan: &TablePlan, row: Option<usize>) {
        let top = self.y;
        let mut x = MARGIN_X;
        if row.is_none() {
            self.begin_artifact(ArtifactKind::RepeatedHeader);
        }
        for (index, lines) in plan.header.iter().enumerate() {
            let column = &plan.columns[index];
            let node = row.map(|row| self.add(row, Role::ThColumn));
            if let Some(node) = node {
                self.begin_content(node, None);
            }
            let available = column.width
                - if index == plan.columns.len() - 1 {
                    0.0
                } else {
                    gap(&plan.style)
                };
            for (line_index, line) in lines.iter().enumerate() {
                let text_width = self.bold.width(line, plan.header_style.size);
                self.text(
                    line,
                    &plan.header_style,
                    if column.aligns_right {
                        x + available - text_width
                    } else {
                        x
                    },
                    top + CELL_PADDING_Y
                        + line_index as f64 * plan.header_style.line_height()
                        + plan.header_style.baseline_offset(),
                );
            }
            if node.is_some() {
                self.end_content();
            }
            x += column.width;
        }
        if row.is_some() {
            self.begin_artifact(ArtifactKind::Layout);
        }
        self.rule(
            MARGIN_X,
            MARGIN_X + CONTENT_WIDTH,
            top + plan.header_height - 0.5,
            1.0,
            paper().ink,
        );
        self.end_artifact();
        self.y = top + plan.header_height;
    }

    fn draw_row(
        &mut self,
        row: &PlannedRow,
        plan: &TablePlan,
        body: usize,
        nodes: &mut Option<RowNodes>,
    ) {
        let top = self.y;
        if !row.continues || nodes.is_none() {
            let tr = self.add(body, Role::TR);
            let cells = (0..row.cells.len())
                .map(|index| {
                    self.add(
                        tr,
                        if index == 0 {
                            Role::ThRow
                        } else {
                            Role::Td { col_span: None }
                        },
                    )
                })
                .collect();
            *nodes = Some(RowNodes { cells, note: None });
        }
        let cell_nodes = nodes.as_ref().map(|nodes| nodes.cells.clone());
        let mut x = MARGIN_X;
        for (index, lines) in row.cells.iter().enumerate() {
            let column = &plan.columns[index];
            let is_last = index == plan.columns.len() - 1;
            let available = column.width - if is_last { 0.0 } else { gap(&plan.style) };
            let node = cell_nodes.as_ref().map_or(body, |cells| cells[index]);
            let mut line_top = top + CELL_PADDING_Y;
            let mut last_width = 0.0;
            let mut last_top = line_top;
            // A cell of a row taller than a page can be used up before the row ends: it has no content in the later parts.
            if !lines.is_empty() {
                let parts: Vec<(&str, bool)> = lines
                    .iter()
                    .map(|line| (line.text.as_str(), line.continues_word))
                    .collect();
                self.begin_content(node, joined_text(&parts));
            }
            for line in lines {
                let text_width = self.face(&line.style).width(&line.text, line.style.size);
                self.text(
                    &line.text,
                    &line.style,
                    if column.aligns_right {
                        x + available - text_width
                    } else {
                        x
                    },
                    line_top + line.style.baseline_offset(),
                );
                last_width = text_width;
                last_top = line_top;
                line_top += line.style.line_height();
            }
            if !lines.is_empty() {
                self.end_content();
            }
            if row.warns[index]
                && let Some(last) = lines.last()
            {
                let (mut mark_x, mut mark_top) = (x + last_width + 9.0, last_top);
                if last_width + 14.0 > available {
                    mark_x = x + 5.0;
                    mark_top = line_top;
                }
                // In a cell the mark is read as the word, and the cell's own words follow: no colon, unlike before a warning paragraph.
                let span = self.add(node, Role::Span);
                self.warn_mark(
                    span,
                    &tr("Warning"),
                    mark_x,
                    mark_top + last.style.line_height() / 2.0,
                );
            }
            x += column.width;
        }
        let mut bottom = top + row.content_height;
        if !row.note.is_empty()
            && let Some(style) = row.note_style
        {
            if nodes.as_ref().is_some_and(|nodes| nodes.note.is_none()) {
                let tr = self.add(body, Role::TR);
                let cell = self.add(
                    tr,
                    Role::Td {
                        col_span: Some(plan.columns.len() as u32),
                    },
                );
                if let Some(nodes) = nodes.as_mut() {
                    nodes.note = Some(cell);
                }
            }
            if let Some(cell) = nodes.as_ref().and_then(|nodes| nodes.note) {
                self.begin_content(cell, None);
            }
            let mut line_top = if row.content_height > 0.0 {
                bottom - 2.0
            } else {
                top + 1.0
            };
            for line in &row.note {
                self.text(
                    line,
                    &style,
                    MARGIN_X + 12.0,
                    line_top + style.baseline_offset(),
                );
                line_top += style.line_height();
            }
            self.end_content();
            bottom += row.note_height;
        }
        self.begin_artifact(ArtifactKind::Layout);
        self.rule(
            MARGIN_X,
            MARGIN_X + CONTENT_WIDTH,
            bottom - 0.25,
            0.5,
            paper().line,
        );
        self.end_artifact();
        self.y = bottom;
    }

    // MARK: Footer

    /// "Page 2 of 5" and the title on every page: decoration for the reader, so artifacts.
    fn footers(&mut self) {
        let style = Style::regular(8.0, paper().muted);
        let total = self.pages.len();
        let report = self.report;
        for index in 0..total {
            let baseline = PAGE_HEIGHT - 34.0;
            let right = trf("Page %lld of %lld", &[&(index + 1), &total]);
            let right_width = self.regular.width(&right, style.size);
            let mut title: Vec<char> = report.title.chars().collect();
            let room = CONTENT_WIDTH - right_width - 16.0;
            let as_text = |characters: &[char]| characters.iter().collect::<String>();
            if self.regular.width(&report.title, style.size) > room {
                while title.len() > 1
                    && self
                        .regular
                        .width(&format!("{}…", as_text(&title)), style.size)
                        > room
                {
                    title.pop();
                }
                title.push('…');
            }
            let title = as_text(&title);
            let ops = [
                Op::BeginArtifact(ArtifactKind::Footer),
                Op::Rule {
                    x1: MARGIN_X,
                    x2: MARGIN_X + CONTENT_WIDTH,
                    y: baseline - 11.0,
                    thickness: 0.5,
                    color: paper().line,
                },
                Op::Text {
                    text: title,
                    bold: false,
                    size: style.size,
                    color: style.color,
                    x: MARGIN_X,
                    baseline,
                },
                Op::Text {
                    text: right,
                    bold: false,
                    size: style.size,
                    color: style.color,
                    x: MARGIN_X + CONTENT_WIDTH - right_width,
                    baseline,
                },
                Op::EndArtifact,
            ];
            self.pages[index].extend(ops);
        }
    }

    /// The characters neither face has a glyph for (drawn as a question mark).
    pub fn missing_characters(&self) -> BTreeSet<char> {
        let mut missing = self.regular.missing_characters();
        missing.extend(self.bold.missing_characters());
        missing
    }
}
