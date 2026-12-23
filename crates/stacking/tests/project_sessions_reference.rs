//! Swift cross-check of the project manifest and session cases (SIDEREA-246): every case `stacking.project.*` of the committed
//! reference set that carries `parameters.projects` is opened here from the files Swift wrote and the `manifest` and `sessions`
//! blocks of its view are compared with the ones Swift stored (schema: the header of `StackingProjectCases.swift`).
//!
//! The cases were written by the Swift reference (tag v0.9.1). While the set has none, the tests say so and pass.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use common::project_view::{CaseRoot, compare_views, manifest_view, sessions_view};
use serde_json::{Value, json};
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks};

fn set_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/small")
}

/// The case files `cases/stacking.project.<prefix>*.json`, sorted.
fn case_files(prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(set_dir().join("cases")) else {
        return Vec::new();
    };
    let wanted = format!("stacking.project.{prefix}");
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&wanted) && name.ends_with(".json"))
        })
        .collect();
    files.sort();
    files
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

/// Opens every project of the case in a temporary copy and compares the blocks `blocks` of its view and, when the case holds
/// `reencoded`, the manifest Rust writes for it. Returns the number of projects compared.
fn check_case(file: &Path, blocks: &[&str]) -> usize {
    let case: Value = serde_json::from_slice(&std::fs::read(file).expect("a case")).expect("JSON");
    let Some(projects) = case["parameters"]["projects"].as_array() else {
        return 0;
    };
    let id = case["id"].as_str().unwrap_or("case");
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
    let replacement = folder.to_string_lossy().to_string();
    place_manifests(&folder, &replacement);
    let root = CaseRoot(&folder);

    for entry in projects {
        let name = entry["name"].as_str().expect("a project name");
        let fallback = entry["fallback_time_zone"].as_str().unwrap_or("UTC");
        let zone = Zone::from_identifier(fallback).expect("a zone");
        let data = std::fs::read(folder.join(entry["manifest"].as_str().expect("a manifest")))
            .expect("a manifest");
        let project = FrameProject::decode(&data, &NoBookmarks, &zone)
            .unwrap_or_else(|error| panic!("{id}/{name}: {error}"));
        let expected = &case["values"]["projects"][name];
        let view = json!({
            "manifest": manifest_view(&project, &data, &root),
            "sessions": sessions_view(&project, &root),
        });
        for block in blocks {
            if let Err(difference) = compare_views(&view[*block], &expected[*block], &[]) {
                panic!("{id}/{name}: the {block} block differs: {difference}");
            }
        }
        if let Some(text) = case["values"]["reencoded"][name].as_str() {
            let written = String::from_utf8(project.encoded(&NoBookmarks).expect("a manifest"))
                .expect("UTF-8")
                .replace(&replacement, "@CASE@");
            let (rust, mut swift): (Value, Value) = (
                serde_json::from_str(&written).expect("JSON"),
                serde_json::from_str(text).expect("JSON"),
            );
            // Foundation on Apple names UTC "GMT"; both read back as UTC.
            if swift["timeZone"] == "GMT" {
                swift["timeZone"] = json!("UTC");
            }
            // The pass-through blocks of other tickets differ by design: `exportOverlay` (SIDEREA-254) is kept as read here, Swift
            // keeps only an overlay it can decode (the case's `{"enabled": true}` is none); `lightSessions` of a variant
            // (SIDEREA-247) is a Swift `Set`, which it writes sorted, here the order of the file.
            if let Err(difference) =
                compare_views(&rust, &swift, &["exportOverlay", "lightSessions"])
            {
                panic!("{id}/{name}: the manifest Rust writes differs: {difference}");
            }
        }
    }
    projects.len()
}

fn run(prefix: &str, blocks: &[&str]) {
    let files = case_files(prefix);
    if files.is_empty() {
        eprintln!(
            "no case stacking.project.{prefix}* in testdata/reference/small: the committed set lacks it"
        );
        return;
    }
    let compared: usize = files.iter().map(|file| check_case(file, blocks)).sum();
    assert!(compared > 0, "the cases hold no project");
}

#[test]
fn the_manifest_cases_read_like_swift() {
    run("manifest.", &["manifest", "sessions"]);
}

#[test]
fn the_legacy_manifests_migrate_like_swift() {
    // legacy_v1_flat_sources and no_timezone are manifest cases too; this names them so that a missing one is noticed.
    for name in ["legacy_v1_flat_sources", "sessions", "no_timezone"] {
        let present = !case_files(&format!("manifest.{name}")).is_empty();
        if !case_files("manifest.").is_empty() {
            assert!(
                present,
                "the case stacking.project.manifest.{name} is missing from the reference set"
            );
        }
    }
}

#[test]
fn the_session_view_cases_read_like_swift() {
    run("sessions.view", &["manifest", "sessions"]);
}
