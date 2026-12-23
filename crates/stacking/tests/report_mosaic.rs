//! Port of `FrameReportMosaicTests` (SIDEREA-156, ported with SIDEREA-254): the tiles of a mosaic in the record, the model and the CSV. The
//! print and screen HTML of the Swift tests is not ported (the Rust report has no HTML; its PDF is checked in `report_pdf.rs`), and the
//! German report is a localization matter (SIDEREA-252).

mod report_support;

use std::collections::BTreeMap;

use report_support::*;
use stack_stacking::mosaic::background::{BackgroundModel, Plane};
use stack_stacking::mosaic::composer::TilePlacement;
use stack_stacking::mosaic::grid::PixelRect;
use stack_stacking::mosaic::placement::SeamCorrection;
use stack_stacking::report::csv::csv;
use stack_stacking::report::field::FrameReportField;
use stack_stacking::report::model::DASH;
use stack_stacking::report::record::RecordSource;
use stack_stacking::report::{FrameReport, FrameReportRecord, ReportLevel};
use stack_stacking::{FrameGroup, MosaicInfo};

fn placement(
    id: &str,
    title: &str,
    reference: &str,
    frames: usize,
    seconds: f64,
    noise: f64,
    scale: f64,
) -> TilePlacement {
    TilePlacement {
        tile: id.to_string(),
        title: title.to_string(),
        reference: std::path::PathBuf::from(format!("/frames/{reference}")),
        frames,
        seconds,
        box_: PixelRect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        },
        correction: SeamCorrection::default(),
        background: BackgroundModel::new(scale, vec![Plane::default()], noise, 20, 10),
    }
}

/// The mosaic of `fixture()`: its first two lights are in "tile-1", the others in "tile-2", whose noise is twice as high (weights 80 / 20).
fn mosaic_info() -> (MosaicInfo, BTreeMap<std::path::PathBuf, String>) {
    let info = MosaicInfo {
        reference_tile: "tile-1".to_string(),
        placements: vec![
            placement("tile-1", "Tile 1", "la0.fits", 2, 120.0, 1.0, 1.0),
            placement("tile-2", "Kassiopeia West", "la2.fits", 2, 120.0, 2.0, 0.9),
        ],
        width: 20,
        height: 10,
    };
    let tile_of = [
        ("la0", "tile-1"),
        ("la1", "tile-1"),
        ("la2", "tile-2"),
        ("la3", "tile-2"),
    ]
    .into_iter()
    .map(|(name, tile)| (file_url(name), tile.to_string()))
    .collect();
    (info, tile_of)
}

fn mosaic_record_of(info: Option<&MosaicInfo>) -> FrameReportRecord {
    let all = fixture();
    let basis = first_basis(&all, &Default::default());
    let skipped = BTreeMap::new();
    let alignments = Default::default();
    let (_, tile_of) = mosaic_info();
    let mut source = RecordSource::new(
        &all,
        &basis,
        "NGC281-mosaic-20260421-120000.fits",
        &skipped,
        &alignments,
    );
    source.mosaic = info;
    source.tile_of = tile_of;
    source.created_at = CREATED_AT;
    FrameReportRecord::new(source)
}

fn mosaic_record() -> FrameReportRecord {
    let (info, _) = mosaic_info();
    let mut source_field = mosaic_record_of(Some(&info));
    source_field.field = Some(FrameReportField {
        center_right_ascension: 83.822_083,
        center_declination: -5.391_111,
        width_degrees: 2.1,
        height_degrees: 1.4,
        pixel_scale: 3.2,
        rotation_degrees: 12.5,
        is_mirrored: false,
        solved_from: "la0.fits".to_string(),
        objects: Vec::new(),
    });
    source_field
}

fn detailed(record: &FrameReportRecord) -> FrameReport {
    FrameReport::new(record, ReportLevel::Detailed)
}

#[test]
fn the_record_lists_the_tiles_with_their_share_of_the_blend_and_names_the_tile_of_every_light() {
    let made = mosaic_record();

    let tiles = made.tiles.as_ref().expect("tiles");
    assert_eq!(
        tiles
            .iter()
            .map(|tile| tile.title.as_str())
            .collect::<Vec<_>>(),
        ["Tile 1", "Kassiopeia West"]
    );
    assert_eq!(
        tiles.iter().map(|tile| tile.lights).collect::<Vec<_>>(),
        [2, 2]
    );
    assert_eq!(
        tiles.iter().map(|tile| tile.seconds).collect::<Vec<_>>(),
        [120.0, 120.0]
    );
    assert_eq!(
        tiles
            .iter()
            .map(|tile| tile.reference_file.as_str())
            .collect::<Vec<_>>(),
        ["la0.fits", "la2.fits"]
    );
    assert_eq!(
        tiles.iter().map(|tile| tile.brightness).collect::<Vec<_>>(),
        [1.0, 0.9]
    );
    // Noise 1 and 2: the weights are 1 and 1/4, so 80 % and 20 %.
    assert!((tiles[0].weight - 80.0).abs() < 1e-9 && (tiles[1].weight - 20.0).abs() < 1e-9);
    let lights: Vec<_> = made
        .files
        .iter()
        .filter(|file| file.group == FrameGroup::Lights)
        .collect();
    assert_eq!(
        lights
            .iter()
            .map(|file| file.tile.as_deref())
            .collect::<Vec<_>>(),
        [
            Some("Tile 1"),
            Some("Tile 1"),
            Some("Kassiopeia West"),
            Some("Kassiopeia West")
        ]
    );
    // A calibration frame belongs to no tile.
    assert!(
        made.files
            .iter()
            .filter(|file| file.group != FrameGroup::Lights)
            .all(|file| file.tile.is_none())
    );
}

#[test]
fn the_tiles_survive_the_round_trip_through_json_and_the_version_stays() {
    let made = mosaic_record();

    let decoded = FrameReportRecord::decoding(made.encoded().as_bytes()).unwrap();

    assert_eq!(decoded, made);
    assert_eq!(decoded.tiles.as_ref().map(Vec::len), Some(2));
    assert_eq!(decoded.version, 1);
}

#[test]
fn a_sidecar_of_an_earlier_version_of_the_app_loads_without_tiles() {
    let made = mosaic_record();
    let mut json: serde_json::Value = serde_json::from_str(&made.encoded()).unwrap();
    json.as_object_mut().unwrap().remove("tiles");
    for file in json["files"].as_array_mut().unwrap() {
        file.as_object_mut().unwrap().remove("tile");
    }

    let decoded = FrameReportRecord::decoding(json.to_string().as_bytes()).unwrap();

    assert!(decoded.tiles.is_none());
    assert!(decoded.files.iter().all(|file| file.tile.is_none()));
    assert!(detailed(&decoded).mosaic_tiles.is_empty());
}

#[test]
fn an_ordinary_stack_writes_neither_tiles_nor_a_tile_per_file() {
    let json = record(&fixture()).encoded();

    assert!(!json.contains("\"tiles\""));
    assert!(!json.contains("\"tile\""));
}

#[test]
fn a_mosaic_without_placements_writes_no_tiles() {
    let empty = MosaicInfo {
        reference_tile: "tile-1".to_string(),
        placements: Vec::new(),
        width: 10,
        height: 10,
    };

    let made = mosaic_record_of(Some(&empty));

    assert!(made.tiles.is_none());
    assert!(made.files.iter().all(|file| file.tile.is_none()));
}

#[test]
fn the_model_has_one_row_per_tile_with_the_numbers_of_the_locale() {
    let english = detailed(&mosaic_record());

    assert_eq!(
        english
            .mosaic_tiles
            .iter()
            .map(|tile| tile.title.as_str())
            .collect::<Vec<_>>(),
        ["Tile 1", "Kassiopeia West"]
    );
    assert_eq!(
        english
            .mosaic_tiles
            .iter()
            .map(|tile| tile.lights.as_str())
            .collect::<Vec<_>>(),
        ["2", "2"]
    );
    assert_eq!(
        english
            .mosaic_tiles
            .iter()
            .map(|tile| tile.reference.as_str())
            .collect::<Vec<_>>(),
        ["la0.fits", "la2.fits"]
    );
    assert_eq!(
        english
            .mosaic_tiles
            .iter()
            .map(|tile| tile.weight.as_str())
            .collect::<Vec<_>>(),
        ["80.0\u{00A0}%", "20.0\u{00A0}%"]
    );
    assert_eq!(english.section_titles.tiles, "Tiles");
    assert!(
        english
            .field
            .as_ref()
            .unwrap()
            .source_line
            .ends_with("Mosaic of 2 tiles")
    );
    let ordinary = detailed(&record(&fixture()));
    assert!(ordinary.mosaic_tiles.is_empty());
    assert!(ordinary.field.is_none());
}

#[test]
fn the_source_line_of_an_ordinary_stack_stays_as_it_was() {
    let mut made = record(&fixture());
    made.field = mosaic_record().field;
    made.field.as_mut().unwrap().solved_from = "light0.fits".to_string();

    let report = FrameReport::new(&made, ReportLevel::Overview);

    assert_eq!(
        report.field.unwrap().source_line,
        "Solved from the reference frame light0.fits"
    );
}

#[test]
fn every_file_row_of_the_detailed_report_names_its_tile() {
    let report = detailed(&mosaic_record());
    let rows: Vec<(&str, &stack_stacking::report::model::FileRow)> = report
        .sections
        .iter()
        .flat_map(|section| &section.blocks)
        .flat_map(|block| block.rows.iter().map(|row| (block.title.as_str(), row)))
        .collect();

    let lights: Vec<_> = rows
        .iter()
        .filter(|row| row.0.starts_with("Lights"))
        .map(|row| row.1)
        .collect();
    assert_eq!(lights.len(), 4);
    let mut names: Vec<&str> = lights
        .iter()
        .map(|row| row.tile.as_deref().unwrap_or(""))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["Kassiopeia West", "Kassiopeia West", "Tile 1", "Tile 1"]
    );
    // The calibration frames have a tile cell too (a dash), so every row has the same columns.
    assert!(
        rows.iter()
            .filter(|row| !row.0.starts_with("Lights"))
            .all(|row| row.1.tile.as_deref() == Some(DASH))
    );
    let plain = detailed(&record(&fixture()));
    assert!(
        plain
            .sections
            .iter()
            .flat_map(|section| &section.blocks)
            .flat_map(|block| &block.rows)
            .all(|row| row.tile.is_none())
    );
}

#[test]
fn the_overview_names_the_tiles_but_lists_no_files() {
    let report = FrameReport::new(&mosaic_record(), ReportLevel::Overview);

    assert_eq!(report.mosaic_tiles.len(), 2);
    assert!(report.sections.is_empty());
}

#[test]
fn the_csv_adds_a_tile_column_only_for_a_mosaic() {
    let plain = csv(&record(&fixture()));
    let mosaic = csv(&mosaic_record());

    let plain_header = plain.split("\r\n").next().unwrap();
    let lines: Vec<&str> = mosaic.split("\r\n").collect();
    assert!(!plain_header.contains("Tile"));
    assert_eq!(lines[0], format!("{plain_header},Tile"));
    let lights: Vec<&&str> = lines.iter().filter(|line| line.contains(",la")).collect();
    assert_eq!(lights.len(), 4);
    let mut tiles: Vec<&str> = lights
        .iter()
        .map(|line| line.rsplit(',').next().unwrap())
        .collect();
    tiles.sort_unstable();
    assert_eq!(
        tiles,
        ["Kassiopeia West", "Kassiopeia West", "Tile 1", "Tile 1"]
    );
    // A calibration frame's tile cell is empty, and every row has as many fields as the header.
    let flat = lines
        .iter()
        .find(|line| line.contains(",fc0"))
        .expect("a flat");
    assert!(flat.ends_with(','));
    let columns = plain_header.split(',').count() + 1;
    for line in &lines[..lines.len() - 1] {
        assert_eq!(line.split(',').count(), columns, "{line}");
    }
    // An ordinary report's rows are unchanged: no column, no trailing field.
    assert!(
        plain
            .split("\r\n")
            .filter(|line| !line.is_empty())
            .all(|line| line.split(',').count() == plain_header.split(',').count())
    );
}

#[test]
fn a_tile_title_that_looks_like_a_formula_is_made_safe_in_the_csv() {
    let mut made = mosaic_record();
    for file in &mut made.files {
        if file.tile.is_some() {
            file.tile = Some("=SUM(A1)".to_string());
        }
    }

    let text = csv(&made);

    assert!(text.contains(",'=SUM(A1)\r\n"));
    assert!(!text.contains(",=SUM(A1)"));
}
