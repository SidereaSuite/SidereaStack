//! Port of `FrameReportCSVTests` and `FrameReportCSVSafetyTests` (SIDEREA-112): the file list as CSV. English (en_GB) only; the German
//! separator and decimal comma come with SIDEREA-252.

mod report_support;

use std::collections::BTreeMap;

use report_support::*;
use stack_stacking::FrameGroup;
use stack_stacking::report::csv::{csv, csv_data, quoted, safe};
use stack_stacking::time::Zone;

fn rows(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.split("\r\n").map(str::to_string).collect();
    lines.pop();
    lines
}

/// The cells of the columns `names` in the first line of `text` that contains `marker`.
fn cells(text: &str, marker: &str, names: &[&str]) -> Vec<String> {
    let lines = rows(text);
    let header: Vec<&str> = lines[0].split(',').collect();
    let line = lines
        .iter()
        .find(|line| line.contains(marker))
        .expect("a row");
    let fields: Vec<&str> = line.split(',').collect();
    names
        .iter()
        .map(|name| {
            let index = header
                .iter()
                .position(|column| column == name)
                .expect("a column");
            fields[index].to_string()
        })
        .collect()
}

#[test]
fn a_camera_raw_frames_clock_is_not_written_in_the_utc_column() {
    let mut all = project(Vec::new());
    all.session.restore(
        raw_light("IMG_0001", "2026-07-01T22:00:00", 30.0),
        FrameGroup::Lights,
    );
    all.time_zone = Zone::from_identifier("Europe/Berlin").unwrap();

    let text = csv(&record(&all));

    // The reading is the camera's wall clock: no UTC, and the column that says so is the only one that holds it.
    assert_eq!(
        cells(
            &text,
            "IMG_0001",
            &["Captured (UTC)", "Local time", "Camera clock"]
        ),
        vec!["", "2026-07-01 22:00:00", "Yes"]
    );
}

#[test]
fn the_local_time_carries_its_offset_so_the_repeated_hour_is_told() {
    // The night the clocks go back in Berlin: 00:30Z and 01:30Z are both 02:30 on the wall.
    let mut all = project(vec![
        (
            frame(
                "a",
                stack_core::FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-10-25T00:30:00"),
                None,
            ),
            FrameGroup::Lights,
        ),
        (
            frame(
                "b",
                stack_core::FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-10-25T01:30:00"),
                None,
            ),
            FrameGroup::Lights,
        ),
    ]);
    all.time_zone = Zone::from_identifier("Europe/Berlin").unwrap();

    let text = csv(&record(&all));

    assert_eq!(
        cells(&text, "a.fits", &["Captured (UTC)", "Local time"]),
        vec!["2026-10-25 00:30:00", "2026-10-25 02:30:00+02:00"]
    );
    assert_eq!(
        cells(&text, "b.fits", &["Captured (UTC)", "Local time"]),
        vec!["2026-10-25 01:30:00", "2026-10-25 02:30:00+01:00"]
    );
}

#[test]
fn the_file_starts_with_the_byte_order_mark_and_holds_every_file() {
    let made = record(&fixture());
    let data = csv_data(&made);

    assert_eq!(&data[..3], &[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8(data[3..].to_vec()).unwrap();
    assert_eq!(rows(&text).len(), made.files.len() + 1);
    assert!(text.ends_with("\r\n"));
}

#[test]
fn numbers_are_written_with_the_point_and_the_separator_is_a_comma() {
    let mut made = record(&fixture());
    made.files[0].exposure = Some(0.05);
    made.files[0].fwhm = Some(2.5);
    made.files[0].gain = Some(100.5);

    let lines = rows(&csv(&made));

    assert!(lines[1].split(',').count() >= 18);
    assert!(lines[1].contains(",0.05,100.5,"));
    assert!(lines[1].contains(",2.50,"));
    assert!(!lines[1].contains(';'));
}

#[test]
fn a_field_with_the_separator_a_quote_or_a_line_break_is_quoted_with_its_quotes_doubled() {
    assert_eq!(quoted("plain", ","), "plain");
    assert_eq!(quoted("a,b", ","), "\"a,b\"");
    assert_eq!(quoted("a;b", ","), "a;b");
    assert_eq!(quoted("a;b", ";"), "\"a;b\"");
    assert_eq!(quoted("say \"hi\"", ","), "\"say \"\"hi\"\"\"");
    assert_eq!(quoted("two\nlines", ","), "\"two\nlines\"");
    assert_eq!(quoted("a\r\nb", ","), "\"a\r\nb\"");
    assert_eq!(quoted("a\rb", ";"), "\"a\rb\"");
}

#[test]
fn a_file_name_with_a_quote_and_a_comma() {
    let mut made = record(&fixture());
    made.files[0].name = "M31, \"part\" 1.fits".to_string();

    assert!(csv(&made).contains(",\"M31, \"\"part\"\" 1.fits\","));
}

#[test]
fn skipped_frames_carry_their_reason_in_their_own_column() {
    let made = record_with(
        &fixture(),
        RecordParts {
            skipped: BTreeMap::from([(file_url("la1"), "Too few stars, try again".to_string())]),
            ..RecordParts::default()
        },
    );

    let text = csv(&made);
    let line = rows(&text)
        .into_iter()
        .find(|line| line.contains("la1.fits"))
        .unwrap();

    assert!(line.contains(",Skipped,\"Too few stars, try again\","));
}

#[test]
fn text_that_looks_like_a_formula_is_defused_and_numbers_are_not() {
    let mut made = record(&fixture());
    made.files[0].name = "=HYPERLINK(\"http://x\").fits".to_string();
    made.files[0].filter = Some("+CL".to_string());
    made.files[0].temperature = Some(-10.0);
    made.files[0].reason = Some("@SUM(1)".to_string());
    made.files[1].name = "-minus.fits".to_string();

    let text = csv(&made);
    let lines: Vec<&str> = text.split("\r\n").collect();

    assert!(lines[1].contains("\"'=HYPERLINK(\"\"http://x\"\").fits\""));
    assert!(lines[1].contains(",'+CL,"));
    assert!(lines[1].contains(",-10.0,")); // a negative temperature stays a number
    assert!(lines[2].contains(",'-minus.fits,"));
    assert_eq!(safe("plain"), "plain");
    assert_eq!(safe("\tx"), "'\tx");
    assert_eq!(safe(""), "");
}

#[test]
fn the_header_has_a_tile_column_only_for_a_mosaic() {
    let mut made = record(&fixture());
    assert!(rows(&csv(&made))[0].ends_with(",Score"));
    made.tiles = Some(Vec::new());
    made.files[0].tile = Some("Kassiopeia, West".to_string());
    let text = csv(&made);
    let lines = rows(&text);
    assert!(lines[0].ends_with(",Tile"));
    assert!(lines[1].ends_with(",\"Kassiopeia, West\""));
    made.files[0].tile = Some("=SUM(1)".to_string());
    assert!(rows(&csv(&made))[1].ends_with(",'=SUM(1)"));
}
