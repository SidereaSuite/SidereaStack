//! Port of `FrameReportModelTests`, `FrameReportTextTests` and the model parts of the edge, field and mosaic tests (SIDEREA-112,
//! SIDEREA-115, SIDEREA-156): the texts of the report made from a record. English only (localization is SIDEREA-252), so the tests
//! that ran in German in Swift are not ported.

mod report_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use report_support::*;
use stack_stacking::master_matching::PremadeMasters;
use stack_stacking::project_masters::MasterOrigin;
use stack_stacking::report::field::{FrameReportField, FrameReportObject};
use stack_stacking::report::model::StatusKind;
use stack_stacking::report::{
    FrameReport, FrameReportRecord, PremadeMasterInfo, RecordSource, ReportLevel,
};
use stack_stacking::time::Zone;
use stack_stacking::{MasterKind, MasterSlot, StackingSettings};

fn overview(record: &FrameReportRecord) -> FrameReport {
    FrameReport::new(record, ReportLevel::Overview)
}

fn detailed(record: &FrameReportRecord) -> FrameReport {
    FrameReport::new(record, ReportLevel::Detailed)
}

fn rows_of(report: &FrameReport) -> Vec<&stack_stacking::report::model::FileRow> {
    report
        .sections
        .iter()
        .flat_map(|section| &section.blocks)
        .flat_map(|block| &block.rows)
        .collect()
}

#[test]
fn nights_count_the_lights_and_calibration_frames_by_the_night_they_were_taken_in() {
    let report = overview(&record(&fixture()));

    // Night of the 18th: darks and bias taken at 10:00 on the 19th (before noon). Night of the 20th: two lights at 22:00 and 23:00,
    // the one at 03:00 on the 21st, and the flat at 18:00; the flat at 10:00 on the 21st also belongs to it. The light at 13:00 on
    // the 21st opens the next night.
    assert_eq!(
        report
            .nights
            .iter()
            .map(|night| night.id.as_str())
            .collect::<Vec<_>>(),
        vec!["2026-04-18", "2026-04-20", "2026-04-21"]
    );
    let twentieth = report.nights.iter().find(|n| n.id == "2026-04-20").unwrap();
    assert_eq!(twentieth.lights, vec!["CL 3 × 60 s".to_string()]);
    assert_eq!(twentieth.flats, "2");
    let twenty_first = report.nights.iter().find(|n| n.id == "2026-04-21").unwrap();
    assert_eq!(twenty_first.lights, vec!["CL 1 × 60 s".to_string()]);
    assert_eq!(twenty_first.flats, "–");
    let eighteenth = report.nights.iter().find(|n| n.id == "2026-04-18").unwrap();
    assert_eq!(eighteenth.darks, "3");
    assert_eq!(eighteenth.bias, "2");
    assert!(eighteenth.lights.is_empty());
}

#[test]
fn tiles_count_what_went_into_the_stack() {
    let mut all = fixture();
    all.set_excluded(&[file_url("la3")].into(), true);
    let report = overview(&record_with(
        &all,
        RecordParts {
            skipped: BTreeMap::from([(file_url("la1"), "x".to_string())]),
            ..RecordParts::default()
        },
    ));

    assert_eq!(
        report
            .tiles
            .iter()
            .map(|t| t.value.as_str())
            .collect::<Vec<_>>(),
        vec!["2", "2", "3", "2", "1"]
    );
    assert_eq!(
        report
            .tiles
            .iter()
            .map(|t| t.label.as_str())
            .collect::<Vec<_>>(),
        vec!["Lights", "Flats", "Darks", "Bias", "Night"]
    );
    assert_eq!(report.tiles[0].note.as_deref(), Some("2 left out"));
}

#[test]
fn the_header_names_the_span_of_nights_and_the_total_exposure() {
    let times: Vec<String> = (0..31)
        .map(|index| format!("2026-04-{:02}T22:00:00", 12 + index % 10))
        .collect();
    let times: Vec<&str> = times.iter().map(String::as_str).collect();
    let report = overview(&record(&project(lights_of(
        "la",
        &times,
        Some("CL"),
        1_080.0,
    ))));

    assert_eq!(report.title, "NGC 281");
    assert_eq!(report.result_line, "Result NGC281-20260421-120000.fits");
    // 31 lights of 18 minutes: 9 h 18 min. The days, the month and the year are in the interval once each.
    assert_eq!(
        report.span_line,
        "12–21 Apr 2026 · 9 h 18 min exposure in the stack"
    );
    assert!(!report.span_line.contains("Apr 2026 –"));
    assert_eq!(report.created_line, "Created 12 Apr 2026 at 13:20");
}

#[test]
fn nights_in_two_months_or_years_are_written_in_full() {
    let report = overview(&record(&project(lights(
        "la",
        &["2026-04-30T22:00:00", "2026-05-02T22:00:00"],
    ))));
    assert!(
        report.span_line.starts_with("30 Apr – 2 May 2026"),
        "{}",
        report.span_line
    );
    let report = overview(&record(&project(lights(
        "la",
        &["2026-12-30T22:00:00", "2027-01-02T22:00:00"],
    ))));
    assert!(
        report.span_line.starts_with("30 Dec 2026 – 2 Jan 2027"),
        "{}",
        report.span_line
    );
}

#[test]
fn the_filter_of_a_stack_of_one_among_several_is_in_the_title() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(lights_of("lb", &["2026-04-20T22:10:00"], Some("DB"), 60.0));
    let all = project(frames);
    let basis = first_basis(&all, &StackingSettings::default());
    let skipped = BTreeMap::new();
    let alignments = Default::default();
    let mut source = RecordSource::new(&all, &basis, "x.fits", &skipped, &alignments);
    source.filter = basis.filter.clone();
    let made = FrameReportRecord::new(source);

    assert_eq!(
        overview(&made).title,
        format!("NGC 281 · {}", basis.filter.unwrap_or_default())
    );
}

#[test]
fn the_calibration_table_says_where_each_cell_comes_from() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(lights("lb", &["2026-04-21T22:00:00"]));
    frames.extend(flats("fc", &["2026-04-20T18:00:00", "2026-04-20T18:05:00"]));
    frames.extend(darks("d", &["2026-04-19T10:00:00"]));
    let all = project(frames);
    let library_dark = entry(MasterKind::Dark, "Library dark", "CL", Some(60.0));
    let matrix = matrix_of(&all, std::slice::from_ref(&library_dark));
    let mut chosen = all.clone();
    chosen.accept(
        &library_dark,
        &MasterSlot::new(MasterKind::Dark, Some("60"), None),
    );
    let with_master = matrix_of(&chosen, std::slice::from_ref(&library_dark));
    // The run found the chosen master and used it instead of the dark frames.
    let file = PathBuf::from("/library/Library dark.fits");
    let settings = StackingSettings {
        premade_masters: PremadeMasters::new(BTreeMap::from([(
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            file.clone(),
        )])),
        ..StackingSettings::default()
    };

    let plain = overview(&record_with(
        &all,
        RecordParts {
            matrix: Some(matrix),
            ..RecordParts::default()
        },
    ));
    let library = overview(&record_with(
        &chosen,
        RecordParts {
            matrix: Some(with_master.clone()),
            premade: BTreeMap::from([(
                file,
                PremadeMasterInfo {
                    name: "Library dark".to_string(),
                    origin: MasterOrigin::Library,
                },
            )]),
            settings,
            ..RecordParts::default()
        },
    ));
    // The matrix named a master, but the run built the dark from its frames (the master was gone by then): the report says what happened.
    let gone = overview(&record_with(
        &chosen,
        RecordParts {
            matrix: Some(with_master),
            ..RecordParts::default()
        },
    ));
    assert_eq!(
        gone.calibration.unwrap().rows[0].cells[1].text,
        "All Sessions (1)"
    );

    let table = plain.calibration.unwrap();
    assert_eq!(table.columns, vec!["Flat CL", "Dark 60 s", "Bias"]);
    assert_eq!(
        table
            .rows
            .iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        vec!["20 Apr 2026", "21 Apr 2026"]
    );
    assert_eq!(table.rows[0].cells[0].text, "All Sessions (2)");
    assert_eq!(table.rows[1].cells[1].text, "All Sessions (1)");
    assert_eq!(table.rows[0].cells[2].text, "None in project");
    assert_eq!(
        library.calibration.unwrap().rows[0].cells[1].text,
        "From library: Library dark"
    );
}

#[test]
fn a_cell_that_warns_carries_the_marker() {
    // The lights of the second night have a flat nowhere, though a flat exists in the project for the first: that cell warns.
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.extend(lights("lb", &["2026-04-21T22:00:00"]));
    frames.extend(flats("fc", &["2026-04-20T18:00:00"]));
    let mut assigned = project(frames);
    assigned.assign(
        &[file_url("fc0")].into(),
        &stack_stacking::CaptureScope::session(NIGHT_A),
    );
    let matrix = matrix_of(&assigned, &[]);

    let report = overview(&record_with(
        &assigned,
        RecordParts {
            matrix: Some(matrix),
            ..RecordParts::default()
        },
    ));

    let table = report.calibration.unwrap();
    assert_eq!(table.rows[1].cells[0].text, "Missing");
    assert!(table.rows[1].cells[0].warns);
    assert!(!table.rows[0].cells[0].warns);
}

#[test]
fn the_overview_has_no_file_sections_and_the_detailed_report_has_them_by_night_and_type() {
    let overview = overview(&record(&fixture()));
    let detailed = detailed(&record(&fixture()));

    assert!(overview.sections.is_empty());
    assert_eq!(
        detailed
            .sections
            .iter()
            .map(|s| s.title.as_str())
            .collect::<Vec<_>>(),
        vec!["18 Apr 2026", "20 Apr 2026", "21 Apr 2026"]
    );
    let night = detailed
        .sections
        .iter()
        .find(|s| s.title == "20 Apr 2026")
        .unwrap();
    // The flats are of All Sessions, which is not the night's own session: the block says so.
    assert_eq!(
        night
            .blocks
            .iter()
            .map(|b| b.title.as_str())
            .collect::<Vec<_>>(),
        vec!["Lights (3)", "Flats (2) · All Sessions"]
    );
    let first = &night.blocks[0].rows[0];
    assert_eq!(first.name, "la0.fits");
    assert_eq!(first.utc, "22:00:00");
    assert_eq!(first.local, "22:00:00");
    assert_eq!(first.temperature, "–");
    assert_eq!(first.status, "Used");
    assert_eq!(first.status_kind, StatusKind::Used);
}

#[test]
fn the_local_time_follows_the_time_zone_of_the_project() {
    let mut all = fixture();
    all.time_zone = Zone::from_identifier("Europe/Berlin").unwrap(); // UTC+2 in April
    let report = detailed(&record(&all));

    let rows = rows_of(&report);
    let row = rows.iter().find(|row| row.name == "la0.fits").unwrap();
    // The date is the night's heading; a time on another calendar day than the night's evening says so.
    assert_eq!(row.utc, "22:00:00");
    assert_eq!(row.local, "00:00:00 +1d");
    assert!(
        report
            .footnotes
            .iter()
            .any(|note| note.starts_with("+1d and \u{2212}1d:"))
    );
}

#[test]
fn a_night_whose_captures_all_fall_on_its_evening_has_no_day_offset_footnote() {
    let report = detailed(&record(&project(lights(
        "la",
        &["2026-04-20T22:00:00", "2026-04-20T23:00:00"],
    ))));

    let rows = rows_of(&report);
    assert_eq!(
        rows.iter()
            .map(|row| row.local.as_str())
            .collect::<Vec<_>>(),
        vec!["22:00:00", "23:00:00"]
    );
    assert!(!report.footnotes.iter().any(|note| note.starts_with("+1d")));
    assert_eq!(report.footnotes.len(), 1);
    assert!(report.footnotes[0].starts_with("Local times are in the time zone"));
}

#[test]
fn a_camera_raw_frames_clock_is_shown_as_it_is_in_both_columns() {
    let mut all = project(Vec::new());
    all.session.restore(
        raw_light("IMG_0001", "2026-04-21T11:00:00", 30.0),
        stack_stacking::FrameGroup::Lights,
    );
    all.time_zone = Zone::from_identifier("Europe/Berlin").unwrap();

    let made = record(&all);
    let report = detailed(&made);

    assert!(made.files[0].uses_camera_clock);
    // 11:00 on the 21st is the night of the 20th in UTC, but the evening of the 21st in Berlin (13:00): a camera RAW frame is read in UTC.
    assert_eq!(made.files[0].night.as_deref(), Some("2026-04-20"));
    let row = &report.sections[0].blocks[0].rows[0];
    assert!(row.uses_camera_clock);
    // The camera's reading is not UTC, so the UTC column does not claim it; the local column carries it as it is.
    assert_eq!(row.utc, "–");
    assert_eq!(row.local, "11:00:00 +1d");
    assert_eq!(report.footnotes.len(), 3); // camera clock, day offset, time zone
    assert!(report.footnotes[0].contains("Local column"));
}

#[test]
fn lights_of_the_same_exposure_label_share_a_line_whatever_their_doubles() {
    // 179.99999 s and 180 s are both "180 s" in the label; the table must not list them as two lines.
    let mut frames = lights_of(
        "la",
        &["2026-04-20T22:00:00", "2026-04-20T22:10:00"],
        Some("CL"),
        180.0,
    );
    frames.extend(lights_of(
        "lb",
        &["2026-04-20T22:20:00"],
        Some("CL"),
        179.99999,
    ));

    let report = overview(&record(&project(frames)));

    assert_eq!(report.nights[0].lights, vec!["CL 3 × 180 s".to_string()]);
}

#[test]
fn file_names_are_ordered_the_way_the_tables_in_the_app_order_them() {
    // img_2 before img_10, as in the app's tables; plain string order puts img_10 first.
    let mut frames = lights_of("img_", &[], Some("CL"), 60.0);
    for name in ["img_10", "img_2"] {
        frames.push((
            frame(
                name,
                stack_core::FrameType::Light,
                Some("CL"),
                Some(60.0),
                None,
                None,
            ),
            stack_stacking::FrameGroup::Lights,
        ));
    }
    for name in ["flat_10", "flat_2"] {
        frames.push((
            frame(
                name,
                stack_core::FrameType::Flat,
                Some("CL"),
                Some(1.0),
                None,
                None,
            ),
            stack_stacking::FrameGroup::Flats,
        ));
    }
    let made = record(&project(frames));
    let report = detailed(&made);

    assert_eq!(
        made.files
            .iter()
            .filter(|file| file.group == stack_stacking::FrameGroup::Flats)
            .map(|file| file.name.as_str())
            .collect::<Vec<_>>(),
        vec!["flat_2.fits", "flat_10.fits"]
    );
    let lights = report
        .sections
        .iter()
        .flat_map(|section| &section.blocks)
        .find(|block| block.title.starts_with("Lights"))
        .unwrap();
    assert_eq!(
        lights
            .rows
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        vec!["img_2.fits", "img_10.fits"]
    );
    let csv = stack_stacking::report::csv::csv(&made);
    let light_rows: Vec<&str> = csv
        .split("\r\n")
        .filter(|line| line.contains("img_"))
        .collect();
    assert_eq!(light_rows.len(), 2);
    assert!(light_rows[0].contains("img_2.fits"));
}

#[test]
fn measurements_appear_where_they_are_stored_and_a_dash_where_not() {
    let mut measured = record(&fixture());
    measured.files[0].fwhm = Some(2.84);
    measured.files[0].stars = Some(412);
    measured.files[0].score = Some(1.234);

    let report = detailed(&measured);
    let rows = rows_of(&report);
    let first = rows.iter().find(|row| row.name == "la0.fits").unwrap();
    let second = rows.iter().find(|row| row.name == "la1.fits").unwrap();

    assert_eq!(first.fwhm, "2.84");
    assert_eq!(first.stars, "412");
    assert_eq!(first.score, "1.23");
    assert_eq!(second.fwhm, "–");
}

#[test]
fn a_skipped_frame_without_reason_has_no_note_and_one_with_a_reason_has_it_in_full() {
    let long = "Too few stars matched the reference: 3 of 40 stars found a partner within the tolerance of the transform";
    let made = record_with(
        &fixture(),
        RecordParts {
            skipped: BTreeMap::from([
                (file_url("la0"), long.to_string()),
                (file_url("la1"), "  ".to_string()),
            ]),
            ..RecordParts::default()
        },
    );
    let report = detailed(&made);
    let rows = rows_of(&report);

    let with_reason = rows.iter().find(|row| row.name == "la0.fits").unwrap();
    let without = rows.iter().find(|row| row.name == "la1.fits").unwrap();
    assert_eq!(with_reason.status, "Skipped");
    assert_eq!(with_reason.note.as_deref(), Some(long));
    assert_eq!(without.status, "Skipped");
    assert_eq!(without.note, None);
}

#[test]
fn the_exposure_of_a_group_of_lights_and_a_gain_are_written_without_rounding() {
    let all = project(lights_of("la", &["2026-04-20T22:00:00"], Some("CL"), 0.05));
    let mut made = record(&all);
    assert!(detailed(&made).assignments[0].lights.contains("0.05 s"));
    made.files[0].gain = Some(100.5);
    let report = detailed(&made);
    assert_eq!(rows_of(&report)[0].gain, "100.5");
}

#[test]
fn lights_without_a_capture_date_make_a_night_called_no_date_at_the_end() {
    let mut frames = lights("la", &["2026-04-20T22:00:00"]);
    frames.push((
        frame(
            "undated",
            stack_core::FrameType::Light,
            Some("CL"),
            Some(60.0),
            None,
            None,
        ),
        stack_stacking::FrameGroup::Lights,
    ));
    let report = detailed(&record(&project(frames)));

    assert_eq!(
        report
            .nights
            .iter()
            .map(|night| night.id.as_str())
            .collect::<Vec<_>>(),
        vec!["2026-04-20", "nodate"]
    );
    assert_eq!(report.nights[1].title, "No Date");
    assert_eq!(
        report.sections.last().map(|s| s.title.as_str()),
        Some("No Date")
    );
    // Two nights of lights, and the undated one counts as one more.
    assert_eq!(
        report.tiles.last().map(|tile| tile.value.as_str()),
        Some("2")
    );
}

#[test]
fn a_record_without_files_assignments_or_matrix_still_makes_a_report() {
    let mut empty = record(&fixture());
    empty.files.clear();
    empty.assignments.clear();
    empty.matrix = None;
    empty.masters.clear();
    empty.reference_file = None;

    for level in [ReportLevel::Overview, ReportLevel::Detailed] {
        let report = FrameReport::new(&empty, level);
        assert!(report.nights.is_empty());
        assert!(report.sections.is_empty());
        assert_eq!(
            report
                .tiles
                .iter()
                .map(|t| t.value.as_str())
                .collect::<Vec<_>>(),
            vec!["0", "–", "–", "–", "0"]
        );
    }
    let csv = stack_stacking::report::csv::csv(&empty);
    let lines: Vec<&str> = csv.split("\r\n").filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("Frame type"));
}

#[test]
fn a_damaged_sidecar_is_an_error_and_not_a_missing_report() {
    assert!(FrameReportRecord::decoding(b"{ not json").is_err());
    assert!(FrameReportRecord::decoding(b"{}").is_err());
}

#[test]
fn a_record_without_the_optional_blocks_decodes() {
    let made = record(&fixture());
    let mut value: serde_json::Value = serde_json::from_str(&made.encoded()).unwrap();
    let object = value.as_object_mut().unwrap();
    for key in ["matrix", "field", "tiles", "variant", "runID"] {
        object.remove(key);
    }
    for assignment in object["assignments"].as_array_mut().unwrap() {
        let assignment = assignment.as_object_mut().unwrap();
        assignment.remove("flatBias");
        assignment.remove("darkBias");
    }

    let decoded = FrameReportRecord::decoding(value.to_string().as_bytes()).unwrap();

    assert!(decoded.matrix.is_none());
    assert!(decoded.field.is_none());
    assert!(decoded.tiles.is_none());
    assert_eq!(decoded.files, made.files);
}

// MARK: - The field (SIDEREA-115)

fn orion_field(mirrored: bool, objects: Vec<FrameReportObject>) -> FrameReportField {
    FrameReportField {
        center_right_ascension: 83.822_083,
        center_declination: -5.391_111,
        width_degrees: 2.1,
        height_degrees: 1.4,
        pixel_scale: 3.2,
        rotation_degrees: 12.5,
        is_mirrored: mirrored,
        solved_from: "IMG_0001.fits".to_string(),
        objects,
    }
}

fn orion_objects() -> Vec<FrameReportObject> {
    vec![
        FrameReportObject {
            id: "NGC 1976".to_string(),
            name_english: "M 42 · Orion Nebula".to_string(),
            name_german: "M 42 · Orionnebel".to_string(),
            kind: "emissionNebula".to_string(),
            magnitude: Some(4.0),
        },
        FrameReportObject {
            id: "star:alnitak".to_string(),
            name_english: "Alnitak · ζ Ori".to_string(),
            name_german: "Alnitak · ζ Ori".to_string(),
            kind: "star".to_string(),
            magnitude: None,
        },
    ]
}

#[test]
fn the_field_survives_the_round_trip_through_json_and_the_version_stays() {
    let mut made = record(&fixture());
    made.field = Some(orion_field(true, orion_objects()));

    let decoded = FrameReportRecord::decoding(made.encoded().as_bytes()).unwrap();

    assert_eq!(decoded.field, made.field);
    assert_eq!(decoded.version, 1);
}

#[test]
fn a_record_made_without_a_field_writes_none() {
    assert!(!record(&fixture()).encoded().contains("\"field\""));
}

#[test]
fn the_masthead_names_centre_size_and_scale_with_the_point_of_english_numbers() {
    let mut made = record(&fixture());
    made.field = Some(orion_field(false, orion_objects()));

    let field = overview(&made).field.unwrap();

    assert_eq!(
        field.line,
        "Field: 05h35m17.3s  \u{2212}05°23′28″ · 2.1° × 1.4° · 3.2″/px"
    );
    assert_eq!(
        field.objects_line.as_deref(),
        Some("Main objects: M 42 · Orion Nebula, Alnitak · ζ Ori")
    );
    assert_eq!(
        field.source_line,
        "Solved from the reference frame IMG_0001.fits"
    );
}

#[test]
fn a_mirrored_field_says_so_and_a_field_without_objects_has_no_objects_line() {
    let mut made = record(&fixture());
    made.field = Some(orion_field(true, Vec::new()));

    let field = overview(&made).field.unwrap();

    assert!(field.line.ends_with(" · Mirrored"));
    assert_eq!(field.objects_line, None);
}

#[test]
fn a_stack_whose_reference_was_not_solved_has_no_field_line() {
    assert!(overview(&record(&fixture())).field.is_none());
}

#[test]
fn the_names_follow_the_language() {
    let field = orion_field(false, orion_objects());
    assert_eq!(field.name_of(&field.objects[0], "de"), "M 42 · Orionnebel");
    assert_eq!(
        field.name_of(&field.objects[0], "en"),
        "M 42 · Orion Nebula"
    );
}

// MARK: - Mosaic (SIDEREA-156)

#[test]
fn an_ordinary_stack_writes_neither_tiles_nor_a_tile_per_file() {
    let made = record(&fixture());

    assert!(made.tiles.is_none());
    assert!(made.files.iter().all(|file| file.tile.is_none()));
    assert!(!made.encoded().contains("\"tiles\""));
    let report = detailed(&made);
    assert!(report.mosaic_tiles.is_empty());
    assert!(rows_of(&report).iter().all(|row| row.tile.is_none()));
    assert!(!report.field.is_some());
}
