//! Comparison with the Swift core (SIDEREA-232, SIDEREA-254): the `stacking.report.*` cases written by `ReportCases.swift`. Swift decodes
//! two records the Rust port wrote and builds the report of each (English, en_GB): the record written again, the CSV bytes and every text
//! of the model must be the same here.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use stack_reference::ReferenceSet;
use stack_stacking::report::csv::csv_data;
use stack_stacking::report::model::FileRow;
use stack_stacking::report::{FrameReport, FrameReportRecord, ReportLevel};

fn set() -> ReferenceSet {
    ReferenceSet::small().expect("small reference set")
}

fn values(id: &str) -> Value {
    set()
        .case(id)
        .expect("the case")
        .values
        .clone()
        .expect("values")
}

fn record_named(name: &str) -> FrameReportRecord {
    let records = values("stacking.report.record");
    let entry = records["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == name)
        .expect("a record of that name");
    FrameReportRecord::decoding(entry["encoded"].as_str().unwrap().as_bytes())
        .expect("Rust reads what Swift wrote")
}

#[test]
fn the_reference_set_holds_the_report_cases() {
    let set = set();
    let found: Vec<&String> = set
        .case_ids()
        .iter()
        .filter(|id| id.starts_with("stacking.report."))
        .collect();
    assert_eq!(
        found,
        [
            "stacking.report.csv",
            "stacking.report.model",
            "stacking.report.record"
        ]
    );
}

#[test]
fn a_record_swift_wrote_is_written_by_rust_byte_for_byte() {
    for entry in values("stacking.report.record")["records"]
        .as_array()
        .unwrap()
    {
        let text = entry["encoded"].as_str().unwrap();
        let record = FrameReportRecord::decoding(text.as_bytes()).unwrap();
        assert_eq!(record.encoded(), text, "record {}", entry["name"]);
    }
}

#[test]
fn the_csv_is_the_same_bytes() {
    let cases = values("stacking.report.csv");
    let entries = cases["csv"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    for entry in entries {
        let name = entry["name"].as_str().unwrap();
        let expected = STANDARD.decode(entry["data"].as_str().unwrap()).unwrap();
        let made = csv_data(&record_named(name));
        assert_eq!(
            String::from_utf8_lossy(&made),
            String::from_utf8_lossy(&expected),
            "csv of {name}"
        );
        assert!(made == expected, "csv of {name}");
    }
}

fn optional(text: &Option<String>) -> Value {
    text.as_ref().map_or(Value::Null, |text| json!(text))
}

fn row(row: &FileRow) -> Value {
    json!({
        "name": row.name, "utc": row.utc, "local": row.local, "usesCameraClock": row.uses_camera_clock, "exposure": row.exposure,
        "filter": row.filter, "gain": row.gain, "temperature": row.temperature, "fwhm": row.fwhm, "stars": row.stars, "score": row.score,
        "status": row.status, "statusKind": format!("{:?}", row.status_kind).to_lowercase(), "tile": optional(&row.tile), "note": optional(&row.note),
    })
}

fn dump(report: &FrameReport) -> Value {
    let calibration = report.calibration.as_ref().map_or(Value::Null, |table| {
        json!({
            "columns": table.columns, "warnings": table.warnings,
            "rows": table.rows.iter().map(|row| json!({
                "title": row.title, "isExcluded": row.is_excluded,
                "cells": row.cells.iter().map(|cell| json!({"text": cell.text, "warns": cell.warns})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    });
    let field = report.field.as_ref().map_or(Value::Null, |field| {
        json!({"line": field.line, "objectsLine": optional(&field.objects_line), "sourceLine": field.source_line})
    });
    let h = &report.headings;
    let titles = &report.section_titles;
    json!({
        "languageCode": report.language_code, "title": report.title, "resultLine": report.result_line, "spanLine": report.span_line,
        "createdLine": report.created_line, "field": field,
        "tiles": report.tiles.iter().map(|tile| json!({"value": tile.value, "label": tile.label, "note": optional(&tile.note)})).collect::<Vec<_>>(),
        "mosaicTiles": report.mosaic_tiles.iter().map(|tile| json!({
            "title": tile.title, "lights": tile.lights, "exposure": tile.exposure, "reference": tile.reference, "weight": tile.weight,
        })).collect::<Vec<_>>(),
        "nights": report.nights.iter().map(|night| json!({
            "id": night.id, "title": night.title, "lights": night.lights, "leftOut": optional(&night.left_out),
            "flats": night.flats, "darks": night.darks, "bias": night.bias,
        })).collect::<Vec<_>>(),
        "calibration": calibration,
        "assignments": report.assignments.iter().map(|row| json!({
            "session": row.session, "lights": row.lights, "flat": row.flat, "dark": row.dark, "bias": row.bias,
        })).collect::<Vec<_>>(),
        "headings": {
            "night": h.night, "lights": h.lights, "flats": h.flats, "darks": h.darks, "bias": h.bias, "file": h.file, "utc": h.utc,
            "local": h.local, "exposure": h.exposure, "filter": h.filter, "gain": h.gain, "temperature": h.temperature, "fwhm": h.fwhm,
            "stars": h.stars, "score": h.score, "status": h.status, "session": h.session, "lightGroup": h.light_group, "tile": h.tile,
            "exposureTotal": h.exposure_total, "reference": h.reference, "weight": h.weight,
        },
        "sections": report.sections.iter().map(|section| json!({
            "title": section.title,
            "blocks": section.blocks.iter().map(|block| json!({"title": block.title, "rows": block.rows.iter().map(row).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "footnotes": report.footnotes,
        "sectionTitles": {
            "nights": titles.nights, "calibration": titles.calibration, "calibrationPerGroup": titles.calibration_per_group,
            "files": titles.files, "tiles": titles.tiles,
        },
    })
}

#[test]
fn every_text_of_the_report_model_is_the_same() {
    let cases = values("stacking.report.model");
    let entries = cases["models"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    for entry in entries {
        let name = entry["name"].as_str().unwrap();
        let level = match entry["level"].as_str().unwrap() {
            "overview" => ReportLevel::Overview,
            _ => ReportLevel::Detailed,
        };
        let made = dump(&FrameReport::new(&record_named(name), level));
        let expected = &entry["model"];
        // Section by section first, so that a difference names its place.
        for key in expected.as_object().unwrap().keys() {
            assert_eq!(made[key], expected[key], "{name} {}: {key}", entry["level"]);
        }
        assert_eq!(&made, expected);
    }
}
