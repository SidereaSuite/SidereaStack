//! Swift cross-check of the checks (SIDEREA-246): the cases `stacking.project.checks.warnings` (the fit checks of loaded projects)
//! and `stacking.project.checks.blockers` (`StackStartBlocker`) of the committed reference set, from the files Swift wrote (schema:
//! the header of `StackingProjectCases.swift`) and `stacking.project.space.estimate` (the disk space check of a run, from the plan
//! of the stacking pipeline, SIDEREA-247).
//!
//! The cases were written by the Swift reference (tag v0.9.1). While the set has none, the tests say so and pass.

mod common;
mod pipeline_support;

use std::path::{Path, PathBuf};

use common::TempDir;
use common::project_view::{CaseRoot, compare_views, warnings_view};
use serde_json::Value;
use stack_core::BayerPattern;
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::stacking_space::{FixedVolumeSpace, StackingSpace, VolumeSpace};
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks, StackStartBlocker};

fn set_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/small")
}

fn case_file(name: &str) -> Option<PathBuf> {
    let file = set_dir()
        .join("cases")
        .join(format!("stacking.project.{name}.json"));
    file.exists().then_some(file)
}

fn read_case(file: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(file).expect("a case")).expect("JSON")
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a case folder").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a copy");
        }
    }
}

/// Replaces `@CASE@` by the folder in every manifest below it.
fn place_manifests(folder: &Path, replacement: &str) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            place_manifests(&path, replacement);
        } else if path.extension().is_some_and(|ext| ext == "siderea") {
            let text = std::fs::read_to_string(&path).expect("a manifest");
            std::fs::write(&path, text.replace("@CASE@", replacement)).expect("a manifest");
        }
    }
}

#[test]
fn the_warnings_of_the_cases_read_like_swift() {
    let Some(file) = case_file("checks.warnings") else {
        eprintln!(
            "no case stacking.project.checks.warnings in testdata/reference/small: the committed set lacks it"
        );
        return;
    };
    let case = read_case(&file);
    let temporary = TempDir::new();
    let folder = temporary
        .path()
        .canonicalize()
        .expect("a temporary folder")
        .join("case");
    copy_folder(
        &set_dir().join(case["parameters"]["root"].as_str().expect("a case root")),
        &folder,
    );
    place_manifests(&folder, &folder.to_string_lossy());
    let root = CaseRoot(&folder);

    let projects = case["parameters"]["projects"].as_array().expect("projects");
    assert!(!projects.is_empty(), "the case holds no project");
    for entry in projects {
        let name = entry["name"].as_str().expect("a project name");
        let zone = Zone::from_identifier(entry["fallback_time_zone"].as_str().unwrap_or("UTC"))
            .expect("a zone");
        let data = std::fs::read(folder.join(entry["manifest"].as_str().expect("a manifest")))
            .expect("a manifest");
        let project = FrameProject::decode(&data, &NoBookmarks, &zone)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let expected = &case["values"]["projects"][name];

        let variants = [
            ("warnings", project.warnings()),
            ("warnings_not_keeping", project.warnings_with(None, false)),
            (
                "warnings_bayer_rggb",
                project.warnings_with(Some(BayerPattern::Rggb), true),
            ),
        ];
        for (key, warnings) in variants {
            let view = warnings_view(&warnings, &root);
            if let Err(difference) = compare_views(&view, &expected[key], &[]) {
                panic!("{name}: the {key} block differs: {difference}");
            }
        }
    }
}

#[test]
fn the_start_blockers_of_the_case_read_like_swift() {
    let Some(file) = case_file("checks.blockers") else {
        eprintln!(
            "no case stacking.project.checks.blockers in testdata/reference/small: the committed set lacks it"
        );
        return;
    };
    let case = read_case(&file);
    let inputs = case["parameters"]["inputs"].as_array().expect("inputs");
    let reasons = case["values"]["reasons"].as_array().expect("reasons");
    assert_eq!(inputs.len(), reasons.len());
    assert!(!inputs.is_empty());
    for (input, expected) in inputs.iter().zip(reasons) {
        let blocker = StackStartBlocker::reason(
            input["isRunning"].as_bool().expect("a flag"),
            input["isImporting"].as_bool().expect("a flag"),
            input["stackedFrameCount"].as_u64().expect("a count") as usize,
            input["hasWork"].as_bool().expect("a flag"),
            input["mosaicError"].as_str(),
        );
        assert_eq!(
            blocker.as_ref().map(StackStartBlocker::raw_value),
            expected["reason"].as_str(),
            "the reason for {input}"
        );
        assert_eq!(
            blocker.as_ref().map(StackStartBlocker::message).as_deref(),
            expected["message"].as_str(),
            "the message for {input}"
        );
    }
}

#[test]
fn the_space_check_of_the_case_reads_like_swift() {
    let Some(file) = case_file("space.estimate") else {
        eprintln!(
            "no case stacking.project.space.estimate in testdata/reference/small: the committed set lacks it"
        );
        return;
    };
    let case = read_case(&file);
    let root = set_dir().join(case["parameters"]["root"].as_str().expect("a case root"));
    let files: Vec<PathBuf> = case["parameters"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .map(|name| root.join(name.as_str().expect("a frame name")))
        .collect();
    let session = pipeline_support::session_of(&files);
    let results = case["values"]["results"].as_array().expect("results");
    assert!(!results.is_empty());
    for expected in results {
        let settings = StackingSettings {
            saves_disk_space: expected["savesDiskSpace"].as_bool().expect("a flag"),
            ..StackingSettings::default()
        };
        let available = expected["availableBytes"].as_i64().expect("a size");
        let volumes = FixedVolumeSpace(Some(VolumeSpace::new(available, Some("Test Disk"))));
        let warning = StackingSpace::check(&session, &settings, &volumes);
        assert_eq!(
            warning.as_ref().map(|warning| warning.severity.raw_value()),
            expected["warning"]["severity"].as_str(),
            "the severity for {expected}"
        );
        assert_eq!(
            warning.as_ref().map(|warning| warning.message.as_str()),
            expected["warning"]["message"].as_str(),
            "the message for {expected}"
        );
    }
}
