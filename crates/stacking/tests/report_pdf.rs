//! Port of `FrameReportPDFTests` (SIDEREA-145, ported with SIDEREA-254). The PDF is written by krilla and read back with lopdf: the pages'
//! marked content with the position of every text run, the structure tree and the parent tree. Page breaks and tags are checked on the
//! produced file, not on the layout. English only (localization is SIDEREA-252), so the tests that ran in German are ported in English.

mod report_pdf_support;
mod report_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use lopdf::Object;
use report_pdf_support::{Marked, Node, PdfFile};
use report_support::*;
use stack_stacking::report::field::{FrameReportField, FrameReportObject};
use stack_stacking::report::record::TileRecord;
use stack_stacking::report::{FrameReport, FrameReportRecord, ReportLevel};

// MARK: Fixtures (Swift: `ReportPDFFixtures`)

/// Two nights, flats, darks and bias, one frame skipped for a reason, a reference.
fn small() -> FrameReportRecord {
    let project = fixture();
    let mut skipped = BTreeMap::new();
    skipped.insert(file_url("la1"), "Too few stars".to_string());
    record_with(
        &project,
        RecordParts {
            skipped,
            alignments: reference("la0"),
            matrix: Some(matrix_of(&project, &[])),
            ..RecordParts::default()
        },
    )
}

/// The small project as a mosaic of two tiles.
fn mosaic() -> FrameReportRecord {
    let mut made = small();
    made.tiles = Some(vec![
        TileRecord {
            title: "Tile 1".into(),
            lights: 2,
            seconds: 120.0,
            reference_file: "la0.fits".into(),
            brightness: 1.0,
            weight: 80.0,
        },
        TileRecord {
            title: "Cassiopeia West".into(),
            lights: 2,
            seconds: 120.0,
            reference_file: "la2.fits".into(),
            brightness: 0.9,
            weight: 20.0,
        },
    ]);
    for file in &mut made.files {
        match file.name.as_str() {
            "la0.fits" | "la1.fits" => file.tile = Some("Tile 1".into()),
            "la2.fits" | "la3.fits" => file.tile = Some("Cassiopeia West".into()),
            _ => {}
        }
    }
    made
}

/// A record with no frame at all, no assignments, no calibration matrix and no masters: the smallest report there is.
fn empty() -> FrameReportRecord {
    let mut empty = record(&fixture());
    empty.files = Vec::new();
    empty.assignments = Vec::new();
    empty.matrix = None;
    empty.masters = Vec::new();
    empty.reference_file = None;
    empty
}

fn orion_objects(count: usize) -> Vec<FrameReportObject> {
    (1..=count)
        .map(|number| FrameReportObject {
            id: format!("NGC {number}"),
            name_english: format!(
                "NGC {number} · The Extraordinarily Long Named Emission Nebula Around A Very Bright Star Number {number}"
            ),
            name_german: format!("NGC {number} · Der außergewöhnlich lange Name {number}"),
            kind: "emissionNebula".into(),
            magnitude: Some(6.0),
        })
        .collect()
}

/// Five objects with names of the longest kind and a file name of 90 characters.
fn stress_field() -> FrameReportField {
    FrameReportField {
        center_right_ascension: 83.8225,
        center_declination: -5.3911,
        width_degrees: 2.7,
        height_degrees: 1.8,
        pixel_scale: 3.24,
        rotation_degrees: 12.4,
        is_mirrored: false,
        solved_from: "Light_NGC281_Optolong-LeXtreme-7nm-Dualband_Gain100_Offset30_reference.fits"
            .into(),
        objects: orion_objects(5),
    }
}

const FILTER: &str = "Optolong L-eXtreme 7nm Dualband";
const STRESS_NAME: &str = "Light_NGC281_Optolong-LeXtreme-7nm-Dualband_Gain100_Offset30_";

fn refs(times: &[String]) -> Vec<&str> {
    times.iter().map(String::as_str).collect()
}

/// A project that stresses the page flow: 12 nights of 8 lights with 90-character file names and a long filter name, two exposure times,
/// flats, darks and bias, long session names, a few long reasons and a pile of long warnings. `wide_calibration`: ten more dark columns on
/// every row of the calibration table, so that it has to be split into blocks. `mosaic`: the lights are spread over four tiles with long
/// titles and 90-character reference files, which adds the table of tiles and a tile column to every file table.
fn stress(wide_calibration: bool, mosaic: bool) -> FrameReportRecord {
    let mut frames: Frames = Vec::new();
    for night in 1..=12 {
        let day = format!("2026-03-{night:02}");
        let times: Vec<String> = (0..8)
            .map(|index| format!("{day}T22:{:02}:00", index * 5))
            .collect();
        frames.extend(lights_of(
            &format!("{STRESS_NAME}n{night}-"),
            &refs(&times),
            Some(FILTER),
            if night % 2 == 0 { 300.0 } else { 180.0 },
        ));
        frames.extend(flats_of(
            &format!("flat{night}-"),
            &[&format!("{day}T18:00:00")],
            Some(FILTER),
        ));
    }
    frames.extend(darks_of(
        "dark-180-",
        &["2026-02-20T10:00:00", "2026-02-20T10:05:00"],
        180.0,
    ));
    frames.extend(darks_of(
        "dark-300-",
        &["2026-02-20T11:00:00", "2026-02-20T11:05:00"],
        300.0,
    ));
    frames.extend(bias_frames(
        "bias",
        &["2026-02-20T12:00:00", "2026-02-20T12:01:00"],
    ));
    let all = project(frames);
    let mut skipped = BTreeMap::new();
    for night in [1, 4, 7, 10] {
        skipped.insert(
            file_url(&format!("{STRESS_NAME}n{night}-3")),
            "Too few stars found, the alignment was discarded. ".repeat(6),
        );
    }
    let mut made = record_with(
        &all,
        RecordParts {
            skipped,
            matrix: Some(matrix_of(&all, &[])),
            ..RecordParts::default()
        },
    );
    if let Some(matrix) = made.matrix.as_mut() {
        matrix.warnings = (0..25)
            .map(|index| {
                format!(
                    "Warning {index}: The lights of a session with a very long name have no flat in the matching filter, so the calibration is incomplete."
                )
            })
            .collect();
    }
    for session in &mut made.sessions {
        session.name = Some(format!(
            "A very long session name for {} on the balcony",
            session.night.clone().unwrap_or_else(|| "–".into())
        ));
    }
    made.field = Some(stress_field());
    if mosaic {
        let titles: Vec<String> = (1..=4)
            .map(|number| {
                format!(
                    "Tile {number} in the north west of the North America Nebula with a long name"
                )
            })
            .collect();
        let mut index = 0;
        for file in &mut made.files {
            if file.group == stack_stacking::FrameGroup::Lights {
                file.tile = Some(titles[index % titles.len()].clone());
                index += 1;
            }
        }
        made.tiles = Some(
            titles
                .iter()
                .map(|title| TileRecord {
                    title: title.clone(),
                    lights: 24,
                    seconds: 24.0 * 240.0,
                    reference_file: format!(
                        "Light_NGC281_Optolong-LeXtreme-7nm-Dualband_Gain100_Offset30_reference_{}.fits",
                        title.chars().count()
                    ),
                    brightness: 0.97,
                    weight: 25.0,
                })
                .collect(),
        );
    }
    if wide_calibration && let Some(matrix) = made.matrix.as_mut() {
        for index in 0..10 {
            matrix
                .columns
                .push(stack_stacking::report::record::MatrixColumn {
                    id: format!("dark:extra{index}"),
                    kind: stack_stacking::MasterKind::Dark,
                    label: Some(format!("{}", 30 + index * 30)),
                });
        }
        for row in &mut matrix.rows {
            for _ in 0..10 {
                row.cells.push(stack_stacking::report::record::MatrixCell {
                    origin: "own".into(),
                    frame_count: 20,
                    warns: false,
                    master_name: None,
                    master_origin: None,
                });
            }
        }
    }
    made
}

/// A record with `count` lights on one night, a flat and a dark each, 60 s, at one-minute steps.
fn long(count: usize, notes: &BTreeMap<usize, String>) -> FrameReportRecord {
    let times: Vec<String> = (0..count)
        .map(|index| format!("2026-04-20T{:02}:{:02}:00", 20 + index / 60, index % 60))
        .collect();
    let mut frames = lights("light-with-a-long-name-", &refs(&times));
    frames.extend(flats("flat", &["2026-04-20T18:00:00"]));
    frames.extend(darks("dark", &["2026-04-19T10:00:00"]));
    let all = project(frames);
    let mut skipped: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (index, reason) in notes {
        skipped.insert(
            file_url(&format!("light-with-a-long-name-{index}")),
            reason.clone(),
        );
    }
    record_with(
        &all,
        RecordParts {
            skipped,
            ..RecordParts::default()
        },
    )
}

/// 150 lights of one night, a reason under every `step`th.
fn lights_with_reasons(count: usize, step: usize) -> FrameReportRecord {
    let notes = (0..count)
        .step_by(step)
        .map(|index| {
            (
                index,
                "The alignment found too few stars in this frame, so the run left it out."
                    .to_string(),
            )
        })
        .collect();
    long(count, &notes)
}

// MARK: The report, its PDF and the PDF read back

struct Made {
    report: FrameReport,
    page_count: usize,
    missing: BTreeSet<char>,
    data: Vec<u8>,
    file: PdfFile,
    tree: Node,
    /// Per page, by MCID.
    marked: Vec<BTreeMap<i64, Marked>>,
}

impl Made {
    fn new(record: &FrameReportRecord) -> Made {
        Made::with_level(record, ReportLevel::Detailed)
    }

    fn with_level(record: &FrameReportRecord, level: ReportLevel) -> Made {
        let report = FrameReport::new(record, level);
        let result = report
            .pdf_result(record.created_at)
            .expect("the PDF is written");
        let file = PdfFile::load(&result.data);
        let tree = file.structure().expect("a structure tree");
        let marked = (0..file.pages.len())
            .map(|page| {
                file.marked(page)
                    .0
                    .into_iter()
                    .filter_map(|sequence| sequence.mcid.map(|mcid| (mcid, sequence)))
                    .collect()
            })
            .collect();
        Made {
            report,
            page_count: result.page_count,
            missing: result.missing_characters,
            data: result.data,
            file,
            tree,
            marked,
        }
    }

    /// The text of the marked content directly in `node`, in the order of the structure.
    fn own_text(&self, node: &Node) -> String {
        node.content
            .iter()
            .map(|(page, mcid)| {
                self.marked[*page]
                    .get(mcid)
                    .map(Marked::text)
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The text of the node and everything below it, in structure order.
    fn text(&self, node: &Node) -> String {
        let mut parts = vec![self.own_text(node)];
        parts.extend(node.children.iter().map(|child| self.text(child)));
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn nodes(&self, role: &str) -> Vec<&Node> {
        self.tree
            .descendants()
            .into_iter()
            .filter(|node| node.role == role)
            .collect()
    }
}

fn stripped(text: &str) -> String {
    text.replace(' ', "")
}

fn words(count: usize, stem: &str) -> String {
    (0..count)
        .map(|index| format!("{stem}{index}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn first_content_page(node: &Node) -> Option<usize> {
    node.content.first().map(|(page, _)| *page)
}

/// Every marked content of every page is in the structure tree exactly once, in the order drawn, and the parent tree names its owner.
fn expect_sound_structure(made: &Made) {
    let parents = made.file.parent_tree();
    // Every MCID the structure tree names: page → mcid → the element.
    let mut named: BTreeMap<usize, BTreeMap<i64, lopdf::ObjectId>> = BTreeMap::new();
    let mut all = made.tree.descendants();
    all.push(&made.tree);
    for node in all {
        for (page, mcid) in &node.content {
            let previous = named.entry(*page).or_default().insert(*mcid, node.number);
            assert!(
                previous.is_none(),
                "MCID {mcid} on page {page} belongs to two elements"
            );
        }
    }
    for page in 0..made.file.pages.len() {
        let stream_ids: Vec<i64> = made
            .file
            .marked(page)
            .0
            .iter()
            .filter_map(|sequence| sequence.mcid)
            .collect();
        // The MCIDs of a page are 0, 1, 2 … in the order drawn, each used once.
        assert_eq!(stream_ids, (0..stream_ids.len() as i64).collect::<Vec<_>>());
        let named_here: BTreeSet<i64> = named
            .get(&page)
            .map(|map| map.keys().copied().collect())
            .unwrap_or_default();
        assert_eq!(
            named_here,
            stream_ids.iter().copied().collect::<BTreeSet<_>>()
        );
        // The parent tree answers, for each MCID, the element that holds it.
        let entry = parents.get(&page).cloned().unwrap_or_default();
        assert_eq!(entry.len(), stream_ids.len());
        for mcid in &stream_ids {
            assert_eq!(
                Some(&entry[*mcid as usize]),
                named.get(&page).and_then(|map| map.get(mcid))
            );
        }
        assert_eq!(
            made.file
                .page(page)
                .get(b"StructParents")
                .ok()
                .and_then(|value| value.as_i64().ok()),
            Some(page as i64)
        );
    }
}

/// No structure element is empty: each has marked content or a child, and the tree has one H1 and never skips a heading level.
fn expect_no_empty_elements_and_one_h1(made: &Made) {
    let mut all = made.tree.descendants();
    all.push(&made.tree);
    for node in all {
        assert!(
            !node.children.is_empty() || !node.content.is_empty(),
            "an empty {} element",
            node.role
        );
    }
    let levels = heading_levels(made);
    assert_eq!(levels.first(), Some(&1));
    assert_eq!(levels.iter().filter(|level| **level == 1).count(), 1);
    for pair in levels.windows(2) {
        assert!(pair[1] <= pair[0] + 1);
    }
}

fn heading_levels(made: &Made) -> Vec<u32> {
    made.tree
        .descendants()
        .iter()
        .filter_map(|node| match node.role.as_str() {
            "H1" => Some(1),
            "H2" => Some(2),
            "H3" => Some(3),
            "H4" => Some(4),
            _ => None,
        })
        .collect()
}

// MARK: The file

#[test]
fn the_file_is_a_pdf_with_a_valid_cross_reference_table_and_the_trailer_names_its_parts() {
    let made = Made::new(&small());
    assert!(made.data.starts_with(b"%PDF-1.7\n"));
    assert!(
        String::from_utf8_lossy(&made.data[made.data.len().saturating_sub(8)..]).contains("%%EOF")
    );
    // lopdf reads every object at the offset the table gives and fails otherwise.
    assert!(made.file.doc.objects.len() > 10);
    assert!(
        made.file
            .doc
            .trailer
            .get(b"Root")
            .and_then(Object::as_reference)
            .is_ok()
    );
    assert!(
        made.file
            .doc
            .trailer
            .get(b"Info")
            .and_then(Object::as_reference)
            .is_ok()
    );
    assert_eq!(
        made.file
            .doc
            .trailer
            .get(b"ID")
            .and_then(Object::as_array)
            .map(Vec::len)
            .ok(),
        Some(2)
    );
}

#[test]
fn the_same_report_gives_the_same_file() {
    let one = Made::new(&small()).data;
    let two = Made::new(&small()).data;
    assert!(one == two);
}

#[test]
fn the_pages_are_a4_and_tab_through_the_structure() {
    let made = Made::new(&small());
    for index in 0..made.file.pages.len() {
        let page = made.file.page(index);
        let sizes: Vec<f64> = page
            .get(b"MediaBox")
            .and_then(Object::as_array)
            .expect("a media box")
            .iter()
            .map(|value| match value {
                Object::Real(real) => *real,
                other => other.as_i64().unwrap_or(-1) as f64,
            })
            .collect();
        assert!((sizes[2] - 595.276).abs() < 0.01 && (sizes[3] - 841.89).abs() < 0.01);
        assert_eq!(
            page.get(b"Tabs").and_then(Object::as_name).ok(),
            Some(&b"S"[..])
        );
    }
}

// MARK: Accessibility

#[test]
fn the_catalog_marks_the_file_as_tagged_and_names_its_language_and_title() {
    let made = Made::new(&small());
    let catalog = made.file.catalog();
    assert_eq!(
        catalog
            .get(b"Lang")
            .ok()
            .and_then(|lang| lang.as_str().ok()),
        Some(&b"en"[..])
    );
    let mark_info = made
        .file
        .dictionary_of(catalog.get(b"MarkInfo").expect("MarkInfo"))
        .expect("a dictionary");
    assert_eq!(
        mark_info.get(b"Marked").and_then(Object::as_bool).ok(),
        Some(true)
    );
    let preferences = made
        .file
        .dictionary_of(
            catalog
                .get(b"ViewerPreferences")
                .expect("ViewerPreferences"),
        )
        .expect("a dictionary");
    assert_eq!(
        preferences
            .get(b"DisplayDocTitle")
            .and_then(Object::as_bool)
            .ok(),
        Some(true)
    );
    let title = made.file.info_title().expect("a title");
    assert!(title.starts_with(&made.report.title));
    assert!(title.contains("Frame report"));
    assert_eq!(title, format!("{} – Frame report", made.report.title));
}

#[test]
fn the_metadata_identifies_pdf_ua_and_repeats_the_title() {
    let made = Made::new(&small());
    let xmp = made.file.xmp().expect("an XMP packet");
    assert!(
        xmp.contains("pdfuaid:part>1<") || xmp.contains("pdfuaid:part=\"1\""),
        "{xmp}"
    );
    assert!(xmp.contains("http://www.aiim.org/pdfua/ns/id/"));
    let title = made.file.info_title().expect("a title");
    assert!(xmp.contains(&title), "the XMP names the title {title}");
}

#[test]
fn the_structure_tree_uses_standard_types_only() {
    let made = Made::new(&stress(false, true));
    let standard: BTreeSet<&str> = [
        "Sect", "H1", "H2", "H3", "H4", "P", "Span", "L", "LI", "Lbl", "LBody", "Table", "THead",
        "TBody", "TR", "TH", "TD",
    ]
    .into_iter()
    .collect();
    let used: BTreeSet<&str> = made
        .tree
        .descendants()
        .iter()
        .map(|node| node.role.as_str())
        .collect();
    assert!(
        used.is_subset(&standard),
        "{:?}",
        used.difference(&standard).collect::<Vec<_>>()
    );
    assert_eq!(made.tree.role, "Document");
}

#[test]
fn the_headings_start_with_one_h1_and_never_skip_a_level() {
    let made = Made::new(&stress(false, true));
    let levels = heading_levels(&made);
    assert_eq!(levels.first(), Some(&1));
    assert_eq!(levels.iter().filter(|level| **level == 1).count(), 1);
    for pair in levels.windows(2) {
        assert!(pair[1] <= pair[0] + 1);
    }
    assert_eq!(made.own_text(made.nodes("H1")[0]), made.report.title);
    assert_eq!(
        levels.iter().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([1, 2, 3, 4])
    );
    // Every heading names itself (PDF/UA), and the bookmarks of the document follow them.
    for heading in made
        .tree
        .descendants()
        .iter()
        .filter(|node| node.role.starts_with('H') && node.role.len() == 2)
    {
        assert_eq!(
            heading.title.as_deref().map(stripped),
            Some(stripped(&made.own_text(heading)))
        );
    }
    assert!(made.file.catalog().get(b"Outlines").is_ok());
}

#[test]
fn every_marked_content_of_every_page_is_in_the_structure_and_the_parent_tree_names_its_owner() {
    expect_sound_structure(&Made::new(&stress(false, true)));
}

#[test]
fn nothing_is_drawn_outside_marked_content_and_the_decoration_is_artifacts() {
    let made = Made::new(&stress(false, true));
    let mut artifacts = 0;
    for page in 0..made.file.pages.len() {
        let (sequences, unmarked) = made.file.marked(page);
        assert!(
            unmarked.is_empty(),
            "page {page}: {:?}",
            &unmarked[..unmarked.len().min(2)]
        );
        artifacts += sequences
            .iter()
            .filter(|sequence| sequence.is_artifact)
            .count();
        // Content has an MCID, artifacts have none.
        assert!(
            sequences
                .iter()
                .all(|sequence| sequence.is_artifact == sequence.mcid.is_none())
        );
    }
    assert!(artifacts > 0);
    // The footer is pagination.
    assert!(made.file.marked(0).0.iter().any(|sequence| {
        sequence.artifact_type.as_deref() == Some("Pagination")
            && sequence.artifact_subtype.as_deref() == Some("Footer")
    }));
}

#[test]
fn every_table_has_header_cells_with_a_scope_and_every_row_starts_with_a_row_header() {
    let made = Made::new(&stress(false, true));
    let tables = made.nodes("Table");
    assert!(tables.len() > 5);
    for table in tables {
        assert_eq!(
            table
                .children
                .iter()
                .map(|child| child.role.as_str())
                .collect::<Vec<_>>(),
            ["THead", "TBody"]
        );
        let (head, body) = (&table.children[0], &table.children[1]);
        assert_eq!(head.children.len(), 1);
        for cell in &head.children[0].children {
            assert_eq!(cell.role, "TH");
            assert_eq!(cell.scope().as_deref(), Some("Column"));
        }
        let columns = head.children[0].children.len() as i64;
        for row in &body.children {
            let first = &row.children[0];
            if first.col_span().is_some() {
                // A reason under a file row spans the whole table.
                assert!(
                    first.role == "TD"
                        && first.col_span() == Some(columns)
                        && row.children.len() == 1
                );
            } else {
                assert!(first.role == "TH" && first.scope().as_deref() == Some("Row"));
                assert_eq!(row.children.len() as i64, columns);
                assert!(row.children.iter().skip(1).all(|cell| cell.role == "TD"));
            }
        }
        assert!(
            table
                .attributes
                .get("Summary")
                .is_some_and(|summary| !summary.as_str().unwrap_or_default().is_empty())
        );
    }
}

#[test]
fn a_warning_mark_reads_as_the_word_warning() {
    // Before a warning paragraph the mark is followed by the text, so it reads "Warning:" (the stress report has 25 such paragraphs).
    let stressed = Made::new(&stress(false, false));
    let in_paragraphs: Vec<&Node> = stressed
        .nodes("P")
        .iter()
        .flat_map(|node| node.children.iter().filter(|child| child.role == "Span"))
        .collect();
    assert!(stressed.nodes("Span").len() >= 25);
    assert_eq!(in_paragraphs.len(), stressed.nodes("Span").len());
    // In a table cell it reads "Warning" before the cell's own words, with no colon: the cell does not continue with a sentence.
    let mut record = small();
    let matrix = record.matrix.as_mut().expect("a matrix");
    for row in &mut matrix.rows {
        row.cells[0].warns = true;
    }
    let warning_cells = matrix
        .rows
        .iter()
        .flat_map(|row| &row.cells)
        .filter(|cell| cell.warns)
        .count();
    let cells = Made::new(&record);
    let in_cells: Vec<&Node> = cells
        .nodes("TD")
        .iter()
        .chain(cells.nodes("TH").iter())
        .flat_map(|node| node.children.iter().filter(|child| child.role == "Span"))
        .collect();
    assert!(
        warning_cells >= 2
            && in_cells.len() == warning_cells
            && cells.nodes("Span").len() == warning_cells
    );

    for (made, group, expected) in [
        (&stressed, &in_paragraphs, "Warning:"),
        (&cells, &in_cells, "Warning"),
    ] {
        for span in group {
            assert_eq!(span.content.len(), 1);
            let (page, mcid) = span.content[0];
            let marked = &made.marked[page][&mcid];
            assert_eq!(marked.drawn_text(), "!");
            // The marked content of the mark carries the ActualText.
            assert_eq!(marked.actual_text.as_deref(), Some(expected));
        }
    }
    // A paragraph of a warning: the mark first, then the text.
    let paragraph = stressed
        .nodes("P")
        .into_iter()
        .find(|node| {
            node.children
                .first()
                .is_some_and(|child| child.role == "Span")
        })
        .expect("a warning paragraph");
    assert!(stressed.own_text(paragraph).starts_with("Warning 0:"));
}

#[test]
fn every_font_is_embedded_as_a_subset_with_a_to_unicode_map_and_widths() {
    let made = Made::new(&stress(false, false));
    let page = made.file.page(0);
    let resources = made
        .file
        .dictionary_of(page.get(b"Resources").expect("resources"))
        .expect("a dictionary");
    let fonts = made
        .file
        .dictionary_of(resources.get(b"Font").expect("fonts"))
        .expect("a dictionary");
    assert_eq!(fonts.len(), 2);
    for (_, reference) in fonts.iter() {
        let font = made.file.dictionary_of(reference).expect("a font");
        assert_eq!(
            font.get(b"Subtype").and_then(Object::as_name).ok(),
            Some(&b"Type0"[..])
        );
        assert_eq!(
            font.get(b"Encoding").and_then(Object::as_name).ok(),
            Some(&b"Identity-H"[..])
        );
        let to_unicode = made
            .file
            .doc
            .get_object(
                font.get(b"ToUnicode")
                    .and_then(Object::as_reference)
                    .expect("ToUnicode"),
            )
            .expect("an object");
        assert!(!to_unicode.as_stream().expect("a stream").content.is_empty());
        let descendant = made
            .file
            .dictionary_of(
                &font
                    .get(b"DescendantFonts")
                    .and_then(Object::as_array)
                    .expect("descendants")[0],
            )
            .expect("a descendant");
        assert_eq!(
            descendant.get(b"Subtype").and_then(Object::as_name).ok(),
            Some(&b"CIDFontType2"[..])
        );
        let descriptor = made
            .file
            .dictionary_of(descendant.get(b"FontDescriptor").expect("a descriptor"))
            .expect("a dictionary");
        let name = String::from_utf8_lossy(
            descriptor
                .get(b"FontName")
                .and_then(Object::as_name)
                .expect("a name"),
        )
        .into_owned();
        // A subset: the tag, then the font's name.
        let (tag, rest) = name.split_once('+').expect("a subset tag");
        assert!(
            tag.len() == 6 && tag.chars().all(|letter| letter.is_ascii_uppercase()),
            "{name}"
        );
        assert!(rest.starts_with("IBMPlexSans"), "{name}");
        let program = made
            .file
            .doc
            .get_object(
                descriptor
                    .get(b"FontFile2")
                    .and_then(Object::as_reference)
                    .expect("a font file"),
            )
            .expect("an object");
        // Much smaller than the font file (200 kB).
        assert!(program.as_stream().expect("a stream").content.len() < 120_000);
    }
}

// MARK: Text

#[test]
fn the_text_of_the_structure_is_the_text_of_the_report_in_reading_order() {
    let made = Made::new(&small());
    let report = &made.report;
    let roles: Vec<&str> = made
        .tree
        .children
        .iter()
        .take(5)
        .map(|node| node.role.as_str())
        .collect();
    assert_eq!(roles, ["P", "H1", "P", "P", "P"]);
    assert_eq!(made.own_text(&made.tree.children[1]), report.title);
    assert_eq!(made.own_text(&made.tree.children[2]), report.result_line);
    assert_eq!(made.own_text(&made.tree.children[3]), report.span_line);
    assert_eq!(made.own_text(&made.tree.children[4]), report.created_line);
    // The tiles: value, label, note.
    let list = made
        .tree
        .children
        .iter()
        .find(|node| node.role == "L")
        .expect("a list");
    assert_eq!(list.children.len(), report.tiles.len());
    for (item, tile) in list.children.iter().zip(&report.tiles) {
        let expected = format!(
            "{}{}{}",
            tile.value,
            tile.label,
            tile.note.clone().unwrap_or_default()
        );
        assert_eq!(stripped(&made.text(item)), stripped(&expected));
    }
    // The sections in the order of the screen layout.
    let headings: Vec<String> = made
        .nodes("H2")
        .iter()
        .map(|node| made.own_text(node))
        .collect();
    let titles = &report.section_titles;
    assert_eq!(
        headings,
        [
            titles.nights.clone(),
            titles.calibration.clone(),
            titles.calibration_per_group.clone(),
            titles.files.clone()
        ]
    );
}

// SIDEREA-210: the masthead names the app, "Siderea Stack", not the umbrella brand.
#[test]
fn the_masthead_names_the_app() {
    let made = Made::new(&small());
    assert_eq!(
        made.own_text(&made.tree.children[0]),
        "Siderea Stack · Frame report"
    );
}

#[test]
fn the_nights_table_holds_every_night_with_its_lights_and_the_counts_of_its_calibration_frames() {
    let made = Made::new(&small());
    let table = made.nodes("Table")[0];
    let headings = &made.report.headings;
    let head: Vec<String> = made.nodes("THead")[0].children[0]
        .children
        .iter()
        .map(|cell| made.own_text(cell))
        .collect();
    assert_eq!(
        head,
        [
            headings.night.clone(),
            headings.lights.clone(),
            headings.flats.clone(),
            headings.darks.clone(),
            headings.bias.clone()
        ]
    );
    let body = &table.children[1];
    assert_eq!(body.children.len(), made.report.nights.len());
    for (row, night) in body.children.iter().zip(&made.report.nights) {
        let cells: Vec<String> = row
            .children
            .iter()
            .map(|cell| made.own_text(cell))
            .collect();
        assert_eq!(cells[0], night.title);
        for line in &night.lights {
            assert!(cells[1].contains(line.as_str()));
        }
        assert_eq!(
            cells[2..],
            [night.flats.clone(), night.darks.clone(), night.bias.clone()]
        );
    }
}

#[test]
fn every_file_of_the_report_is_a_row_of_a_files_table_in_the_order_of_the_report() {
    let made = Made::new(&stress(false, true));
    let section = made
        .nodes("Sect")
        .into_iter()
        .find(|node| made.own_text(&node.children[0]) == made.report.section_titles.files)
        .expect("the files section");
    let tables: Vec<&Node> = section
        .children
        .iter()
        .filter(|node| node.role == "Table")
        .collect();
    let names: Vec<String> = tables
        .iter()
        .flat_map(|table| table.children[1].children.iter())
        .filter(|row| row.children[0].role == "TH")
        .map(|row| stripped(&made.own_text(&row.children[0])))
        .collect();
    // A wrapped name is written in several lines; the reading order is checked by what is left of them without the spaces.
    let expected: Vec<String> = made
        .report
        .sections
        .iter()
        .flat_map(|night| {
            night
                .blocks
                .iter()
                .flat_map(|block| block.rows.iter().map(|row| stripped(&row.name)))
        })
        .collect();
    assert_eq!(names, expected);
    assert_eq!(
        tables.len(),
        made.report
            .sections
            .iter()
            .map(|night| night.blocks.len())
            .sum::<usize>()
    );
    // Headings in the order of the screen layout: night (H3), then its blocks (H4).
    let outline: Vec<String> = section
        .children
        .iter()
        .filter(|node| node.role == "H3" || node.role == "H4")
        .map(|node| made.own_text(node))
        .collect();
    let wanted: Vec<String> = made
        .report
        .sections
        .iter()
        .flat_map(|night| {
            std::iter::once(night.title.clone())
                .chain(night.blocks.iter().map(|block| block.title.clone()))
        })
        .collect();
    assert_eq!(outline, wanted);
}

#[test]
fn the_columns_of_the_files_table_are_the_headings_of_the_report_and_a_mosaic_adds_the_tile_column()
{
    let plain = Made::new(&small());
    let h = &plain.report.headings;
    let columns: Vec<String> = [
        &h.file,
        &h.utc,
        &h.local,
        &h.exposure,
        &h.filter,
        &h.gain,
        &h.temperature,
        &h.fwhm,
        &h.stars,
        &h.score,
        &h.status,
    ]
    .iter()
    .map(|text| (*text).clone())
    .collect();
    let header_of = |made: &Made| -> Vec<String> {
        made.nodes("Table").last().expect("a table").children[0].children[0]
            .children
            .iter()
            .map(|cell| made.own_text(cell))
            .collect()
    };
    assert_eq!(header_of(&plain), columns);
    let tiled = Made::new(&mosaic());
    let mut with_tile = columns.clone();
    with_tile.push(h.tile.clone());
    assert_eq!(header_of(&tiled), with_tile);
    assert!(
        tiled
            .nodes("H2")
            .iter()
            .any(|node| tiled.own_text(node) == tiled.report.section_titles.tiles)
    );
}

#[test]
fn a_long_file_name_is_wrapped_within_its_column_and_only_there() {
    let made = Made::new(&stress(false, false));
    let row = made
        .nodes("Table")
        .into_iter()
        .flat_map(|table| table.children[1].children.iter())
        .find(|row| row.children.len() > 1 && made.own_text(&row.children[0]).chars().count() >= 60)
        .expect("a row with a long name");
    let (page, mcid) = row.children[0].content[0];
    let runs = &made.marked[page][&mcid].runs;
    assert!(runs.len() >= 2);
    let first_x = runs[0].x;
    assert!(runs.iter().all(|run| (run.x - first_x).abs() < 0.01));
    // The next column starts to the right of the name's column: the name's lines do not reach it.
    let (next_page, next_mcid) = row.children[1].content[0];
    let next_x = made.marked[next_page][&next_mcid].runs[0].x;
    assert!(next_x > first_x + 100.0);
    // The name is one word to a reader, whatever the lines.
    let marked = &made.marked[page][&mcid];
    assert!(marked.actual_text.is_some());
}

#[test]
fn a_skipped_frames_reason_is_full_width_under_its_row_and_on_the_same_page() {
    let made = Made::new(&small());
    let rows: Vec<&Node> = made
        .nodes("Table")
        .into_iter()
        .flat_map(|table| table.children[1].children.iter())
        .collect();
    let index = rows
        .iter()
        .position(|row| row.children.len() == 1)
        .expect("a row with a reason");
    assert_eq!(made.own_text(&rows[index].children[0]), "Too few stars");
    assert_eq!(
        first_content_page(&rows[index].children[0]),
        first_content_page(&rows[index - 1].children[0])
    );
}

#[test]
fn the_overview_has_no_files_and_no_calibration_per_group() {
    let made = Made::with_level(&small(), ReportLevel::Overview);
    let headings: Vec<String> = made
        .nodes("H2")
        .iter()
        .map(|node| made.own_text(node))
        .collect();
    assert_eq!(
        headings,
        [
            made.report.section_titles.nights.clone(),
            made.report.section_titles.calibration.clone()
        ]
    );
    assert!(made.nodes("H3").is_empty());
}

#[test]
fn a_dagger_and_the_day_offset_and_the_minus_sign_are_drawn_as_written() {
    let made = Made::new(&small());
    let all: String = made
        .marked
        .iter()
        .flat_map(|page| page.values().map(Marked::drawn_text))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(all.contains("+1d"));
    assert!(all.contains('–'));
}

#[test]
fn the_footer_names_the_page_and_the_page_count() {
    let made = Made::new(&stress(false, false));
    let count = made.file.pages.len();
    assert!(count > 3);
    for page in 0..count {
        let footer: String = made
            .file
            .marked(page)
            .0
            .iter()
            .filter(|sequence| sequence.is_artifact)
            .map(Marked::drawn_text)
            .collect::<Vec<_>>()
            .join("|");
        assert!(
            footer.contains(&format!("Page {} of {count}", page + 1)),
            "{footer}"
        );
    }
}

// MARK: Pagination

#[test]
fn a_long_table_runs_over_several_pages_without_losing_a_row() {
    let made = Made::new(&lights_with_reasons(150, 2));
    assert!(made.file.pages.len() >= 3);
    let file_heading = made.report.headings.file.clone();
    let file_tables: Vec<&Node> = made
        .nodes("Table")
        .into_iter()
        .filter(|table| made.own_text(&table.children[0].children[0].children[0]) == file_heading)
        .collect();
    let names: Vec<String> = file_tables
        .iter()
        .flat_map(|table| table.children[1].children.iter())
        .filter(|row| row.children[0].col_span().is_none())
        .map(|row| made.own_text(&row.children[0]))
        .collect();
    let expected: Vec<String> = made
        .report
        .sections
        .iter()
        .flat_map(|night| {
            night
                .blocks
                .iter()
                .flat_map(|block| block.rows.iter().map(|row| row.name.clone()))
        })
        .collect();
    // The 150 lights of the night, its flat and its dark: every file is a row, once and in the order of the report.
    assert!(
        expected.iter().collect::<BTreeSet<_>>().len() == expected.len() && expected.len() == 152
    );
    assert_eq!(names, expected);
    let lights_table = made
        .nodes("Table")
        .into_iter()
        .find(|table| table.children[1].children.len() >= 150)
        .expect("the lights");
    let lights: Vec<&Node> = lights_table.children[1]
        .children
        .iter()
        .filter(|row| row.children.len() > 1)
        .collect();
    assert_eq!(lights.len(), 150);
    assert_eq!(
        lights
            .iter()
            .map(|row| made.own_text(&row.children[0]))
            .collect::<BTreeSet<_>>()
            .len(),
        150
    );
    // The table spans pages: its rows are on more than one.
    assert!(
        lights
            .iter()
            .filter_map(|row| first_content_page(&row.children[0]))
            .collect::<BTreeSet<_>>()
            .len()
            >= 3
    );
}

#[test]
fn the_header_row_of_a_table_is_repeated_on_every_following_page_as_an_artifact_and_read_once() {
    let made = Made::new(&lights_with_reasons(150, 2));
    let lights_table = made
        .nodes("Table")
        .into_iter()
        .find(|table| table.children[1].children.len() >= 150)
        .expect("the lights");
    let pages: BTreeSet<usize> = lights_table.children[1]
        .children
        .iter()
        .flat_map(|row| {
            row.children
                .iter()
                .flat_map(|cell| cell.content.iter().map(|(page, _)| *page))
        })
        .collect();
    let header_page = first_content_page(&lights_table.children[0].children[0].children[0])
        .expect("a header page");
    assert!(pages.len() >= 3);
    let headings = &made.report.headings;
    let wanted = format!("{} {} {}", headings.file, headings.utc, headings.local);
    for page in pages.iter().filter(|page| **page != header_page) {
        let artifacts: Vec<String> = made
            .file
            .marked(*page)
            .0
            .iter()
            .filter(|sequence| sequence.is_artifact)
            .map(Marked::drawn_text)
            .collect();
        assert!(
            artifacts.iter().any(|text| text.starts_with(&wanted)),
            "page {page} has no repeated header: {artifacts:?}"
        );
    }
    // Read once: the header text is content only where the THead is.
    let second = *pages.iter().nth(1).expect("a second page");
    let sequences = made.file.marked(second).0;
    assert!(
        !sequences
            .iter()
            .any(|sequence| !sequence.is_artifact && sequence.drawn_text() == headings.file)
    );
}

#[test]
fn no_row_is_cut_by_the_page_edge_and_no_text_leaves_the_content_area() {
    // Several lengths, so that a row with its reason falls at the foot of a page in some of them.
    for step in [2, 3, 4, 5, 7] {
        let made = Made::new(&lights_with_reasons(150, step));
        for page in 0..made.file.pages.len() {
            for sequence in made.file.marked(page).0 {
                for run in &sequence.runs {
                    // The footer is at 34 pt from the bottom; everything else is above the bottom margin and below the top one.
                    if sequence.is_artifact && run.y > 800.0 {
                        continue;
                    }
                    assert!(
                        run.y > 46.0
                            && run.y < 841.89 - 58.0
                            && run.x >= 42.0
                            && run.x < 595.276 - 42.0,
                        "a reason under every {step}. light, page {page}: {run:?}"
                    );
                }
            }
        }
        // The cells of a row are on one page: every TH/TD of a row has its marked content on the page of the row's header cell.
        for row in made.nodes("TR") {
            let pages: BTreeSet<usize> = row
                .children
                .iter()
                .flat_map(|cell| cell.content.iter().map(|(page, _)| *page))
                .collect();
            assert!(pages.len() <= 1);
        }
    }
}

#[test]
fn a_reason_stays_on_the_page_of_its_file() {
    let made = Made::new(&lights_with_reasons(150, 2));
    assert!(made.file.pages.len() >= 5);
    let rows = &made
        .nodes("Table")
        .into_iter()
        .find(|table| table.children[1].children.len() >= 150)
        .expect("the lights")
        .children[1]
        .children;
    let notes: Vec<(usize, &Node)> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.children.len() == 1)
        .collect();
    assert_eq!(notes.len(), 75);
    for (index, row) in notes {
        assert_eq!(
            first_content_page(&row.children[0]),
            first_content_page(&rows[index - 1].children[0])
        );
    }
}

#[test]
fn a_heading_is_never_alone_at_the_bottom_of_a_page() {
    let made = Made::new(&stress(false, true));
    for section in made.nodes("Sect") {
        for (index, child) in section.children.iter().enumerate() {
            if !["H2", "H3", "H4"].contains(&child.role.as_str())
                || index + 1 >= section.children.len()
            {
                continue;
            }
            let next = &section.children[index + 1];
            let next_page = if next.role == "Table" {
                first_content_page(&next.children[0].children[0].children[0])
            } else {
                first_content_page(next)
            };
            assert_eq!(
                first_content_page(child),
                next_page,
                "{} is on another page than what follows it",
                made.own_text(child)
            );
        }
    }
}

#[test]
fn a_calibration_table_with_many_columns_is_split_and_every_block_repeats_the_session_column() {
    let made = Made::new(&stress(true, false));
    let title = made.report.section_titles.calibration.clone();
    let parts: Vec<String> = made
        .nodes("H2")
        .iter()
        .map(|node| made.own_text(node))
        .filter(|text| text.starts_with(&format!("{title} (")))
        .collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(
        parts,
        (1..=3)
            .map(|part| format!("{title} ({part} of 3)"))
            .collect::<Vec<_>>()
    );
    let calibration = made.report.calibration.as_ref().expect("a matrix");
    let mut columns: Vec<String> = Vec::new();
    for table in made.nodes("Table") {
        if made.own_text(&table.children[0].children[0].children[0]) != made.report.headings.session
        {
            continue;
        }
        let header: Vec<String> = table.children[0].children[0]
            .children
            .iter()
            .map(|cell| stripped(&made.own_text(cell)))
            .collect();
        let known: BTreeSet<String> = calibration
            .columns
            .iter()
            .map(|column| stripped(column))
            .collect();
        if header.len() > 1 && header[1..].iter().all(|column| known.contains(column)) {
            columns.extend(header[1..].iter().cloned());
        }
    }
    assert_eq!(
        columns,
        calibration
            .columns
            .iter()
            .map(|column| stripped(column))
            .collect::<Vec<_>>()
    );
}

// MARK: Edge

#[test]
fn a_report_without_nights_calibration_or_files_is_one_page_with_one_heading_and_a_sound_structure()
{
    for level in [ReportLevel::Overview, ReportLevel::Detailed] {
        let made = Made::with_level(&empty(), level);
        assert!(made.file.pages.len() == 1 && made.page_count == 1);
        assert_eq!(made.nodes("H1").len(), 1);
        assert_eq!(made.own_text(made.nodes("H1")[0]), made.report.title);
        // Nothing to tabulate: no table, no section heading; the tiles (all zero) are all there is.
        assert!(
            made.report.nights.is_empty()
                && made.report.sections.is_empty()
                && made.report.calibration.is_none()
        );
        assert!(made.nodes("Table").is_empty());
        let headings: Vec<String> = made
            .nodes("H2")
            .iter()
            .map(|node| made.own_text(node))
            .collect();
        let wanted = if level == ReportLevel::Detailed {
            vec![made.report.section_titles.files.clone()]
        } else {
            Vec::new()
        };
        assert_eq!(headings, wanted);
        assert_eq!(made.nodes("L").len(), 1);
        expect_no_empty_elements_and_one_h1(&made);
        expect_sound_structure(&made);
        // The page has its footer and the catalog still names language and title.
        assert_eq!(
            made.file
                .catalog()
                .get(b"Lang")
                .ok()
                .and_then(|lang| lang.as_str().ok()),
            Some(&b"en"[..])
        );
        assert!(
            made.file
                .marked(0)
                .0
                .iter()
                .any(|sequence| sequence.is_artifact && sequence.drawn_text().contains('1'))
        );
    }
}

// MARK: Overlong content

/// Where the content area ends: a baseline below this has been drawn past the bottom limit.
const BOTTOM: f64 = 841.89 - 58.0;
const TOP: f64 = 46.0;

/// Nothing but the footer is drawn below the bottom limit, above the top margin or outside the side margins. Every line of text lies inside
/// the content area with its descenders, not only with its baseline: IBM Plex Sans reaches 0.275 em below the baseline.
fn expect_inside_the_content_area(made: &Made) {
    for page in 0..made.file.pages.len() {
        for sequence in made
            .file
            .marked(page)
            .0
            .iter()
            .filter(|sequence| !sequence.is_artifact)
        {
            for run in &sequence.runs {
                assert!(run.size > 0.0, "page {page}: {run:?}");
                assert!(
                    run.y + 0.275 * run.size <= BOTTOM + 0.01,
                    "page {page}: {run:?} runs below the bottom limit"
                );
                assert!(
                    run.y >= TOP && run.x >= 42.0 && run.x < 595.276 - 42.0,
                    "page {page}: {run:?}"
                );
            }
        }
    }
}

#[test]
fn a_table_cell_taller_than_a_page_is_split_line_by_line_over_pages_and_keeps_its_text() {
    let name: String = (0..6_000)
        .map(|index| b"abcdefghijklmnopqrstuvwxyz0123456789"[index * 7 % 36] as char)
        .collect();
    let mut record = small();
    for file in &mut record.files {
        if file.name == "la2.fits" {
            file.name = name.clone();
        }
    }
    let made = Made::new(&record);
    expect_inside_the_content_area(&made);
    let rows: Vec<&Node> = made
        .nodes("Table")
        .into_iter()
        .flat_map(|table| table.children[1].children.iter())
        .collect();
    let row = rows
        .iter()
        .find(|row| stripped(&made.own_text(&row.children[0])) == name)
        .expect("the row");
    // One row, one header cell, its text on several pages and complete.
    assert!(row.children[0].page_set().len() >= 2);
    assert!(row.children.len() == 11 && row.children[0].role == "TH");
    // The other cells of the row are there too, and the TR is one element.
    assert!(
        row.children
            .iter()
            .skip(1)
            .all(|cell| cell.role == "TD" && !cell.content.is_empty())
    );
    assert_eq!(
        made.nodes("TR")
            .iter()
            .filter(|candidate| candidate.number == row.number)
            .count(),
        1
    );
    expect_no_empty_elements_and_one_h1(&made);
    expect_sound_structure(&made);
}

#[test]
fn a_reason_taller_than_a_page_is_split_line_by_line_and_keeps_its_text() {
    let reason = words(2_500, "reason");
    let mut record = small();
    for file in &mut record.files {
        if file.name == "la1.fits" {
            file.reason = Some(reason.clone());
        }
    }
    let made = Made::new(&record);
    expect_inside_the_content_area(&made);
    let rows: Vec<&Node> = made
        .nodes("Table")
        .into_iter()
        .flat_map(|table| table.children[1].children.iter())
        .collect();
    let note = rows
        .iter()
        .find(|row| {
            row.children.len() == 1
                && stripped(&made.own_text(&row.children[0])) == stripped(&reason)
        })
        .expect("the reason");
    assert!(note.children[0].page_set().len() >= 2);
    expect_no_empty_elements_and_one_h1(&made);
    expect_sound_structure(&made);
}

#[test]
fn a_paragraph_taller_than_a_page_is_split_line_by_line_and_keeps_its_text() {
    let title = words(400, "Nebula");
    let mut record = small();
    record.project_name = title.clone();
    let made = Made::new(&record);
    expect_inside_the_content_area(&made);
    assert_eq!(made.nodes("H1").len(), 1);
    let heading = made.nodes("H1")[0];
    assert!(made.file.pages.len() >= 3);
    assert!(heading.page_set().len() >= 3);
    assert_eq!(stripped(&made.own_text(heading)), stripped(&title));
    expect_no_empty_elements_and_one_h1(&made);
    expect_sound_structure(&made);
}

// MARK: Fonts

#[test]
fn every_character_the_report_model_writes_is_in_the_font() {
    // The tool reports what the font lacks: none of the stress records needs a stand-in.
    for record in [
        stress(false, false),
        stress(true, false),
        stress(false, true),
        small(),
        mosaic(),
    ] {
        let made = Made::new(&record);
        assert!(made.missing.is_empty(), "{:?}", made.missing);
    }
}

#[test]
fn a_character_the_font_lacks_is_reported_and_a_stand_in_is_not_an_error() {
    // U+00A0 has a stand-in in the font; a Hangul syllable has none and is drawn as a question mark (looked at in the sample PDF).
    let mut record = small();
    record.project_name = "NGC\u{00A0}281 \u{AC00}".into();
    let made = Made::new(&record);
    assert_eq!(made.missing, BTreeSet::from(['\u{AC00}']));
    // A reader still gets the text as it was written: the ToUnicode map names the original character, not the question mark.
    let title = made.own_text(made.nodes("H1")[0]);
    assert!(title.contains('\u{AC00}'), "{title}");
    expect_sound_structure(&made);

    let mut plain = small();
    plain.project_name = "NGC\u{00A0}281 \u{2212}\u{2009}5".into();
    assert!(Made::new(&plain).missing.is_empty());

    // Format characters are not drawn and not missing; a tab and a line break are a space.
    let mut invisible = small();
    invisible.project_name = "NGC\u{200B}\u{00AD}\u{FEFF}281\t5\n6".into();
    let made = Made::new(&invisible);
    assert!(made.missing.is_empty(), "{:?}", made.missing);
    assert_eq!(
        stripped(&made.own_text(made.nodes("H1")[0])),
        "NGC281 5 6".replace(' ', "")
    );
}

#[test]
fn a_replaced_character_in_a_wrapped_name_leaves_the_name_whole_in_its_actual_text() {
    let name = format!("{}\u{AC00}{}", "a".repeat(60), "b".repeat(60));
    let mut record = small();
    for file in &mut record.files {
        if file.name == "la0.fits" {
            file.name = name.clone();
        }
    }
    let made = Made::new(&record);
    assert_eq!(made.missing, BTreeSet::from(['\u{AC00}']));
    let row = made
        .nodes("TR")
        .into_iter()
        .find(|row| {
            row.children.len() > 1
                && stripped(&made.own_text(&row.children[0])).contains(&"a".repeat(60))
        })
        .expect("the row");
    let (page, mcid) = row.children[0].content[0];
    let marked = &made.marked[page][&mcid];
    // The name is wrapped in several lines, and a reader gets it as one word, whole.
    assert!(marked.runs.len() >= 2);
    assert_eq!(marked.actual_text.as_deref(), Some(name.as_str()));
}

// MARK: Stress

/// A tool, not a test of the package: it runs only with `SIDEREA_PDF_DIR` set, writes the reports there, to be looked at and run through a
/// validator, and checks that each file is there and is a PDF.
#[test]
fn the_stress_reports_can_be_written_for_a_validator() {
    let Ok(directory) = std::env::var("SIDEREA_PDF_DIR") else {
        return;
    };
    std::fs::create_dir_all(&directory).expect("the folder");
    for (name, record) in [
        ("small", small()),
        ("characters", {
            let mut record = small();
            record.project_name = "NGC\u{00A0}281 \u{AC00} \u{2212}5\u{2009}°".into();
            record
        }),
        ("lights-150", lights_with_reasons(150, 2)),
        ("stress", stress(false, false)),
        ("stress-wide", stress(true, false)),
        ("stress-mosaic", stress(false, true)),
    ] {
        let report = FrameReport::new(&record, ReportLevel::Detailed);
        let data = report.pdf(record.created_at).expect("the PDF");
        let path = PathBuf::from(&directory).join(format!("{name}.pdf"));
        std::fs::write(&path, &data).expect("the file");
        let written = std::fs::read(&path).expect("read back");
        assert!(
            written.starts_with(b"%PDF-"),
            "{name}.pdf does not start with %PDF-"
        );
    }
}

#[test]
fn a_hundred_and_fifty_lights_stay_fast_and_small() {
    let start = std::time::Instant::now();
    let made = Made::new(&long(150, &BTreeMap::new()));
    assert!(made.file.pages.len() >= 3);
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
    // Streams that are no longer compressed, or fonts that are no longer cut down to a subset, are above the bound.
    assert!(made.data.len() < 400_000, "{} bytes", made.data.len());
}
