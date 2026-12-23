//! Swift cross-check of the frame import and the frame listing (SIDEREA-246): the cases `stacking.project.import.folder` and
//! `stacking.project.listing.tree` of the committed reference set (schema: the header of `StackingProjectCases.swift`). While the
//! set has none, the tests say so and pass.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::TempDir;
use common::project_view::{CaseRoot, compare_views, import_view, listing_view};
use serde_json::Value;
use stack_io::ImageFormatRegistry;
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks, StackingSession, UnrecognizedFrames};

fn set_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/small")
}

fn load_case(id: &str) -> Option<Value> {
    let bytes = std::fs::read(set_dir().join("cases").join(format!("{id}.json"))).ok()?;
    Some(serde_json::from_slice(&bytes).expect("a case file"))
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

/// A fresh copy of the case folder (the manifests with their paths put in place) and the folder's path.
fn copy_case(case: &Value, temporary: &TempDir) -> PathBuf {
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
    folder
}

#[test]
fn the_folder_import_sorts_like_swift() {
    let Some(case) = load_case("stacking.project.import.folder") else {
        eprintln!("no case stacking.project.import.folder: the committed set lacks it");
        return;
    };
    let temporary = TempDir::new();
    let folder = copy_case(&case, &temporary);
    let root = CaseRoot(&folder);
    let paths = |key: &str| -> Vec<PathBuf> {
        case["parameters"][key]
            .as_array()
            .expect("a list")
            .iter()
            .map(|path| folder.join(path.as_str().expect("a path")))
            .collect()
    };
    let urls = paths("urls");
    let known: BTreeSet<PathBuf> = paths("known").into_iter().collect();
    let formats = ImageFormatRegistry::portable();
    for (name, unrecognized) in [
        ("unsorted", UnrecognizedFrames::Unsorted),
        ("asLight", UnrecognizedFrames::AsLight),
    ] {
        let result = StackingSession::scan(&urls, &known, unrecognized, &formats);
        let view = import_view(&result, &root);
        if let Err(difference) = compare_views(&view, &case["values"][name], &[]) {
            panic!("import.folder/{name} differs from Swift: {difference}");
        }
    }
}

#[test]
fn the_listing_tree_is_built_like_swift() {
    let Some(case) = load_case("stacking.project.listing.tree") else {
        eprintln!("no case stacking.project.listing.tree: the committed set lacks it");
        return;
    };
    let temporary = TempDir::new();
    let folder = copy_case(&case, &temporary);
    let root = CaseRoot(&folder);
    let projects = case["parameters"]["projects"].as_array().expect("projects");
    assert!(!projects.is_empty());
    for entry in projects {
        let name = entry["name"].as_str().expect("a project name");
        let zone = Zone::from_identifier(entry["fallback_time_zone"].as_str().unwrap_or("UTC"))
            .expect("a zone");
        let data = std::fs::read(folder.join(entry["manifest"].as_str().expect("a manifest")))
            .expect("a manifest");
        let project = FrameProject::decode(&data, &NoBookmarks, &zone)
            .unwrap_or_else(|error| panic!("listing.tree/{name}: {error}"));
        let view = listing_view(&project, &root);
        if let Err(difference) =
            compare_views(&view, &case["values"]["projects"][name]["listing"], &[])
        {
            panic!("listing.tree/{name}: the listing block differs from Swift: {difference}");
        }
    }
}
