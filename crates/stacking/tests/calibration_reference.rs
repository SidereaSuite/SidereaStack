//! Swift cross-check of the calibration matrix (SIDEREA-246): the case `stacking.project.calibration.matrix` of the committed
//! reference set, from the files Swift wrote (schema: the header of `StackingProjectCases.swift`). The `matrix` block of every
//! project of the case is compared with the one Swift stored; the masters of the matrix are the library `masters/` of the case.
//!
//! The matrix names the masters a run would build with this crate's provisional `built_master_slots` (the plan belongs to the
//! pipeline, SIDEREA-247), so the case also checks that stand-in against Swift's `StackingPipeline.builtMasterSlots`.
//!
//! The cases were written by the Swift reference (tag v0.9.1). While the set has none, the test says so and passes.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use common::project_view::{CaseRoot, compare_views, matrix_view};
use serde_json::Value;
use stack_stacking::calibration_matrix::built_master_slots;
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, MasterLibrary, NoBookmarks};

fn set_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/small")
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
fn the_matrix_of_the_case_reads_like_swift() {
    let file = set_dir()
        .join("cases")
        .join("stacking.project.calibration.matrix.json");
    if !file.exists() {
        eprintln!(
            "no case stacking.project.calibration.matrix in testdata/reference/small: the committed set lacks it"
        );
        return;
    }
    let case: Value = serde_json::from_slice(&std::fs::read(&file).expect("a case")).expect("JSON");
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
    // Reading the library repairs its index, which the copy absorbs.
    let masters = if folder.join("masters").is_dir() {
        MasterLibrary::new(folder.join("masters"))
            .masters()
            .expect("the library")
    } else {
        Vec::new()
    };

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
        let warnings = project.warnings();
        let matrix = project.calibration_matrix(&masters, &warnings, &built_master_slots);
        let view = matrix_view(&matrix, &root);
        if let Err(difference) =
            compare_views(&view, &case["values"]["projects"][name]["matrix"], &[])
        {
            panic!("{name}: the matrix block differs: {difference}");
        }
    }
}
