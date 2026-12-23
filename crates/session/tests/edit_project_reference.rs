//! Cross-check with the Swift code (SIDEREA-250): the edit project packages Swift wrote (`session.edit.files`, `EditProjectCases.swift`)
//! read in Rust and give the same `project.json` and mask files when written again. The replay over the Rust modules is checked in
//! `tauri/src-tauri/tests/edit_project_reference.rs`, because this crate has no modules.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use stack_core::{ImageReference, ParameterValue, StepMaskKind};
use stack_io::{FitsReader, ImageReader, PaintedMaskCodec};
use stack_reference::{Case, ReferenceSet, ToleranceClass, compare_values};
use stack_session::{EditProject, EditProjectFile, EditProjectFileError, EditSource};

fn small_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/reference/small")
}

fn case(name: &str) -> Case {
    ReferenceSet::small()
        .expect("the committed reference set opens")
        .case(name)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-edit-reference-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// The same view as `packageView` in EditProjectCases.swift.
fn package_view(folder: &Path) -> Value {
    let json: Value =
        serde_json::from_slice(&fs::read(folder.join("project.json")).unwrap()).unwrap();
    let mut masks = Map::new();
    if let Ok(entries) = fs::read_dir(folder.join("masks")) {
        for entry in entries.flatten() {
            let mask = PaintedMaskCodec::decode(&fs::read(entry.path()).unwrap()).unwrap();
            masks.insert(
                entry.file_name().to_string_lossy().into_owned(),
                json!({"width": mask.width(), "height": mask.height(),
                       "values": mask.values().iter().map(|v| f64::from(*v)).collect::<Vec<_>>()}),
            );
        }
    }
    json!({"json": json, "masks": masks, "original": folder.join("original.fits").is_file()})
}

fn compare(operation: &str, actual: &Value, expected: &Value) {
    if let Err(error) = compare_values(
        operation,
        actual,
        expected,
        ToleranceClass::Exact.tolerance(),
    ) {
        panic!("{error}");
    }
}

fn error_name(error: &EditProjectFileError) -> String {
    match error {
        EditProjectFileError::UnsupportedVersion(version) => {
            format!("unsupportedVersion {version}")
        }
        EditProjectFileError::PaintedMaskMissing(file) => format!("paintedMaskMissing {file}"),
        EditProjectFileError::Unreadable => "unreadable".to_owned(),
        _ => "other".to_owned(),
    }
}

/// Reads a package, writes the project again into `target` (with the embedded original when there is one).
fn rewrite(from: &Path, target: &Path) -> EditProject {
    let project = EditProjectFile::read(from).unwrap_or_else(|error| panic!("{from:?}: {error}"));
    let original = match project.source {
        EditSource::Embedded => Some(FitsReader.read(&from.join("original.fits")).unwrap()),
        EditSource::File { .. } => None,
    };
    EditProjectFile::write(&project, original.as_ref(), target).unwrap();
    project
}

#[test]
fn packages_written_by_swift_read_and_write_back_to_the_same_files() {
    let case = case("session.edit.files");
    let base = small_root().join(case.parameters["folder"].as_str().expect("folder"));
    let values = case.values.as_ref().expect("values");
    for name in ["plain", "masked", "painted", "embedded", "legacy"] {
        let from = base.join(format!("{name}.sidereaedit"));
        // What Swift wrote is what the case says (the file is committed, the values are the proof it was read at generation time).
        compare(
            &format!("swift {name}"),
            &package_view(&from),
            &values[name],
        );
        if name == "legacy" {
            // Hand-written without the optional fields: the file written again has them, so only reading is compared.
            EditProjectFile::read(&from).unwrap();
            continue;
        }
        let target = scratch(name).join("again.sidereaedit");
        rewrite(&from, &target);
        compare(
            &format!("rust {name}"),
            &package_view(&target),
            &values[name],
        );
    }
}

#[test]
fn what_swift_reads_wrongly_is_refused_in_the_same_words() {
    let case = case("session.edit.files");
    let base = small_root().join(case.parameters["folder"].as_str().expect("folder"));
    let errors = case.values.as_ref().unwrap()["errors"]
        .as_object()
        .expect("errors");
    assert!(!errors.is_empty());
    for (name, expected) in errors {
        let result = EditProjectFile::read(&base.join(format!("{name}.sidereaedit")));
        let actual = match &result {
            Ok(_) => "read".to_owned(),
            Err(error) => error_name(error),
        };
        assert_eq!(&Value::String(actual), expected, "{name}");
    }
}

#[test]
fn the_steps_swift_wrote_arrive_with_their_values_and_masks() {
    let case = case("session.edit.files");
    let base = small_root().join(case.parameters["folder"].as_str().expect("folder"));
    let painted = EditProjectFile::read(&base.join("painted.sidereaedit")).unwrap();
    assert_eq!(painted.steps.len(), 6);
    assert_eq!(painted.steps[2].mask.kind(), StepMaskKind::OutsideStars);
    assert_eq!(painted.steps[3].mask.kind(), StepMaskKind::Painted);
    assert_eq!(painted.steps[4].mask.kind(), StepMaskKind::OutsidePainted);
    // The first two painted steps share one layer, the third has its own.
    let layer = |index: usize| painted.steps[index].mask.painted().cloned().unwrap();
    assert_eq!(layer(3).values(), layer(4).values());
    assert_ne!(layer(3).values(), layer(5).values());
    assert!(painted.painted_mask.is_some());
    let plain = EditProjectFile::read(&base.join("plain.sidereaedit")).unwrap();
    let all = &plain.steps[0];
    assert_eq!(
        all.parameters.get("number"),
        Some(&ParameterValue::Number(1.25))
    );
    assert_eq!(
        all.parameters.get("image"),
        Some(&ParameterValue::Image(Some(ImageReference {
            title: "Stack CL".to_owned(),
            path: Some("/results/stack.fits".to_owned())
        })))
    );
    assert_eq!(
        plain.source,
        EditSource::File {
            path: "/sky/m31.fits".to_owned(),
            bookmark: Some(vec![1, 2, 3, 250]),
            raw_sensor_data: true
        }
    );
}
