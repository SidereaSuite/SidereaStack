//! Swift: `FrameReport.csv(record:locale:)` (SIDEREA-112). The file list of a report as CSV. It always holds every file, whichever
//! level the PDF has: one row per frame with the values a spreadsheet wants as columns. UTF-8 with a byte order mark (Excel reads it as
//! UTF-8 then), RFC 4180 quoting, rows end in CRLF.
//!
//! The text is the Swift app's byte for byte in the en_GB locale: the separator is "," and numbers have a decimal point. A locale
//! with a decimal comma (";" as separator) comes with the localization (SIDEREA-252).

use std::collections::HashSet;

use super::model::{natural_precedes, session_title, status_text, zone_of};
use super::record::{File, FrameReportRecord};
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::time::{CaptureTime, Moment, Zone};

const SEPARATOR: &str = ",";

/// "yyyy-MM-dd HH:mm:ss" of a moment in a zone, and with the zone's offset ("+02:00") behind it where `with_offset`.
fn date_text(moment: Moment, zone: &Zone, with_offset: bool) -> String {
    let offset = zone.seconds_from_gmt(moment);
    let local = moment + i64::from(offset);
    let (year, month, day) = CaptureTime::civil_from_days(local.div_euclid(86_400));
    let second = local.rem_euclid(86_400);
    let mut text = format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        second / 3600,
        second % 3600 / 60,
        second % 60
    );
    if with_offset {
        let sign = if offset < 0 { '-' } else { '+' };
        let magnitude = offset.abs();
        text.push_str(&format!(
            "{sign}{:02}:{:02}",
            magnitude / 3600,
            magnitude % 3600 / 60
        ));
    }
    text
}

fn number(value: Option<f64>, decimals: usize) -> String {
    value.map_or_else(String::new, |value| format!("{value:.decimals$}"))
}

/// The CSV of the record's files.
pub fn csv(record: &FrameReportRecord) -> String {
    let zone = zone_of(record);
    let utc = Zone::utc();
    let exposure = |value: Option<f64>| {
        value
            .filter(|value| value.is_finite())
            .map_or_else(String::new, StackingSession::exposure_number)
    };
    let gain = |value: Option<f64>| {
        value
            .filter(|value| value.is_finite())
            .map_or_else(String::new, StackingSession::gain_text)
    };

    // SIDEREA-156: a mosaic's list ends in the tile of each light; an ordinary stack's stays as it was.
    let is_mosaic = record.tiles.is_some();
    let mut header: Vec<&str> = vec![
        "Frame type",
        "Night",
        "File",
        "Path",
        "Session",
        "Filter",
        "Exposure (s)",
        "Gain",
        "Temperature (°C)",
        "DATE-OBS",
        "Captured (UTC)",
        "Local time",
        "Camera clock",
        "Status",
        "Reason",
        "FWHM (px)",
        "Stars",
        "Score",
    ];
    if is_mosaic {
        header.push("Tile");
    }
    let mut rows: Vec<Vec<String>> = vec![header.into_iter().map(str::to_string).collect()];

    let order = |group: FrameGroup| match group {
        FrameGroup::Lights => 0,
        FrameGroup::Flats => 1,
        FrameGroup::Darks => 2,
        FrameGroup::Bias => 3,
        FrameGroup::Unsorted => 4,
    };
    let key = |file: &File| {
        (
            order(file.group),
            file.night.clone().unwrap_or_else(|| "9999".to_string()),
            file.sort_moment(&zone).unwrap_or(i64::MAX),
        )
    };
    let mut files: Vec<&File> = record.files.iter().collect();
    files.sort_by(|lhs, rhs| {
        key(lhs).cmp(&key(rhs)).then_with(|| {
            if natural_precedes(&lhs.name, &rhs.name) {
                std::cmp::Ordering::Less
            } else if natural_precedes(&rhs.name, &lhs.name) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    for file in files {
        // Text fields are made safe for a spreadsheet (`safe`); the numbers stay numbers, a negative temperature included.
        let mut row = vec![
            safe(file.group.name()),
            safe(file.night.as_deref().unwrap_or("")),
            safe(&file.name),
            safe(&file.path),
            safe(&session_title(record, &file.session)),
            safe(file.filter.as_deref().unwrap_or("")),
            exposure(file.exposure),
            gain(file.gain),
            number(file.temperature, 1),
            safe(file.date_obs.as_deref().unwrap_or("")),
            // A camera RAW frame's reading is the camera's wall clock, not UTC: it stands in the local column alone, without an offset.
            file.captured_at
                .filter(|_| !file.uses_camera_clock)
                .map_or_else(String::new, |moment| date_text(moment, &utc, false)),
            file.captured_at.map_or_else(String::new, |moment| {
                if file.uses_camera_clock {
                    date_text(moment, &utc, false)
                } else {
                    date_text(moment, &zone, true)
                }
            }),
            if file.uses_camera_clock { "Yes" } else { "" }.to_string(),
            safe(&status_text(file.status)),
            safe(file.reason.as_deref().unwrap_or("")),
            number(file.fwhm, 2),
            file.stars
                .map_or_else(String::new, |stars| stars.to_string()),
            number(file.score, 2),
        ];
        if is_mosaic {
            row.push(safe(file.tile.as_deref().unwrap_or("")));
        }
        rows.push(row);
    }
    rows.iter()
        .map(|row| {
            let mut line = row
                .iter()
                .map(|field| quoted(field, SEPARATOR))
                .collect::<Vec<_>>()
                .join(SEPARATOR);
            line.push_str("\r\n");
            line
        })
        .collect()
}

/// The CSV as the bytes of the file: the UTF-8 byte order mark, then the text.
pub fn csv_data(record: &FrameReportRecord) -> Vec<u8> {
    let mut data = vec![0xEF, 0xBB, 0xBF];
    data.extend_from_slice(csv(record).as_bytes());
    data
}

/// RFC 4180: a field that holds the separator, a quote or a line break is wrapped in quotes and its quotes are doubled.
pub fn quoted(field: &str, separator: &str) -> String {
    let special: HashSet<char> = separator.chars().chain(['"', '\r', '\n']).collect();
    if !field.chars().any(|c| special.contains(&c)) {
        return field.to_string();
    }
    format!("\"{}\"", field.replace('"', "\"\""))
}

/// A text that a spreadsheet would read as a formula (it starts with `=`, `+`, `-`, `@`, a tab or a carriage return) gets an apostrophe
/// in front, so a file name cannot run anything when the CSV is opened. Only for text fields; numbers are never changed.
pub fn safe(text: &str) -> String {
    match text.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{text}"),
        _ => text.to_string(),
    }
}
