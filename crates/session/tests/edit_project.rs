//! The edit project package (SIDEREA-250, Swift: `EditProjectTests`, `EditProjectPaintedMaskTests`): what is written, what reads back,
//! what is refused, and that the steps replay to the same image.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use stack_core::{
    ImageBuffer, ImageReference, PaintedMask, ParameterValue, ParameterValues, StepMask,
    StepMaskKind,
};
use stack_io::{FitsReader, ImageReader};
use stack_session::{
    AppliedStep, EditProject, EditProjectFile, EditProjectFileError, EditSource, ReplayFailure,
};
use support::{Gate, brightness, image, session_with, standard_modules};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-edit-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn values(entries: &[(&str, ParameterValue)]) -> ParameterValues {
    let map: std::collections::BTreeMap<String, ParameterValue> = entries
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    ParameterValues::from(map)
}

fn step(id: &str, name: &str, amount: f64) -> AppliedStep {
    AppliedStep {
        module_id: id.to_owned(),
        module_name: name.to_owned(),
        parameters: values(&[("amount", ParameterValue::Number(amount))]),
        mask: StepMask::none(),
        group: None,
    }
}

fn file_source(path: &str) -> EditSource {
    EditSource::File {
        path: path.to_owned(),
        bookmark: None,
        raw_sensor_data: false,
    }
}

fn project_json(package: &Path) -> Value {
    serde_json::from_slice(&fs::read(package.join("project.json")).unwrap()).unwrap()
}

fn write_json(package: &Path, value: &Value) {
    fs::create_dir_all(package).unwrap();
    fs::write(
        package.join("project.json"),
        serde_json::to_vec(value).unwrap(),
    )
    .unwrap();
}

#[test]
fn a_file_source_round_trips_with_steps_of_every_parameter_kind() {
    let package = folder("round-trip").join("a.sidereaedit");
    let curve = stack_core::ToneCurveSet::s_curves(0.4, 0.5);
    let project = EditProject {
        source: EditSource::File {
            path: "/data/m31.fits".to_owned(),
            bookmark: Some(vec![1, 2, 3, 250]),
            raw_sensor_data: true,
        },
        steps: vec![AppliedStep {
            module_id: "builtin.all-kinds".to_owned(),
            module_name: "All kinds".to_owned(),
            parameters: values(&[
                ("n", ParameterValue::Number(1.5)),
                ("c", ParameterValue::Choice("rggb".to_owned())),
                ("t", ParameterValue::Toggle(true)),
                (
                    "i",
                    ParameterValue::Image(Some(ImageReference {
                        title: "Stack CL".to_owned(),
                        path: Some("/r/stack.fits".to_owned()),
                    })),
                ),
                ("none", ParameterValue::Image(None)),
                ("curve", ParameterValue::Curve(curve)),
                ("spectrum", ParameterValue::SpectralCurve(None)),
            ]),
            mask: StepMask::none(),
            group: None,
        }],
        painted_mask: None,
    };
    EditProjectFile::write(&project, None, &package).unwrap();
    assert_eq!(EditProjectFile::read(&package).unwrap(), project);
    // The keys are the Swift ones.
    let json = project_json(&package);
    assert_eq!(json["version"], 1);
    assert_eq!(json["steps"][0]["moduleID"], "builtin.all-kinds");
    assert_eq!(json["steps"][0]["moduleName"], "All kinds");
    assert_eq!(json["steps"][0]["parameters"]["n"], json!({"number": 1.5}));
    assert_eq!(
        json["steps"][0]["parameters"]["none"],
        json!({"image": null})
    );
    assert_eq!(json["source"]["kind"], "file");
    assert_eq!(json["source"]["bookmark"], "AQID+g==");
    assert_eq!(json["source"]["rawSensorData"], true);
    assert!(json["steps"][0].get("mask").is_none());
}

#[test]
fn an_embedded_source_keeps_the_original_inside_the_package_and_a_file_source_drops_it_again() {
    let package = folder("embedded").join("a.sidereaedit");
    let original = ImageBuffer::new(3, 2, 1, vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6]).unwrap();
    let project = EditProject {
        source: EditSource::Embedded,
        steps: vec![],
        painted_mask: None,
    };
    EditProjectFile::write(&project, Some(&original), &package).unwrap();
    let read = EditProjectFile::read(&package).unwrap();
    assert_eq!(read.source, EditSource::Embedded);
    let found = EditProjectFile::original_path(&read, &package, None).unwrap();
    assert_eq!(found, package.join("original.fits"));
    let back = FitsReader.read(&found).unwrap();
    assert_eq!(back.pixels(), original.pixels());

    let as_file = EditProject {
        source: file_source("/x/y.fits"),
        steps: vec![],
        painted_mask: None,
    };
    EditProjectFile::write(&as_file, None, &package).unwrap();
    assert!(!package.join("original.fits").exists());
}

#[test]
fn embedding_without_an_original_fails_and_leaves_no_new_package_behind() {
    let package = folder("no-original").join("a.sidereaedit");
    let project = EditProject {
        source: EditSource::Embedded,
        steps: vec![],
        painted_mask: None,
    };
    assert!(EditProjectFile::write(&project, None, &package).is_err());
    assert!(!package.exists());
}

#[test]
fn a_failed_save_keeps_an_earlier_package() {
    let package = folder("failed-save").join("a.sidereaedit");
    let good = EditProject {
        source: file_source("/x/y.fits"),
        steps: vec![step("builtin.add", "Add", 0.1)],
        painted_mask: None,
    };
    EditProjectFile::write(&good, None, &package).unwrap();
    let embedded = EditProject {
        source: EditSource::Embedded,
        steps: vec![],
        painted_mask: None,
    };
    assert!(EditProjectFile::write(&embedded, None, &package).is_err());
    assert_eq!(EditProjectFile::read(&package).unwrap(), good);
}

#[test]
fn a_project_that_is_no_json_or_a_missing_folder_is_unreadable() {
    let package = folder("broken").join("a.sidereaedit");
    fs::create_dir_all(&package).unwrap();
    assert!(matches!(
        EditProjectFile::read(&package),
        Err(EditProjectFileError::Unreadable)
    ));
    fs::write(package.join("project.json"), b"not json").unwrap();
    assert!(matches!(
        EditProjectFile::read(&package),
        Err(EditProjectFileError::Unreadable)
    ));
    assert!(matches!(
        EditProjectFile::read(&package.join("missing")),
        Err(EditProjectFileError::Unreadable)
    ));
}

#[test]
fn damaged_contents_are_unreadable() {
    let package = folder("damaged").join("a.sidereaedit");
    let cases = [
        json!({"version": 1, "source": {"kind": "teleport"}, "steps": []}),
        json!({"version": 1, "source": {"kind": "file"}, "steps": []}),
        json!({"version": 1, "source": {"kind": "embedded"}, "steps": [
            {"moduleID": "m", "moduleName": "M", "parameters": {"x": {"colour": 1}}}]}),
        json!({"version": 2, "source": {"kind": "embedded"}, "steps": [
            {"moduleID": "m", "moduleName": "M", "parameters": {}, "mask": {"kind": "wizard"}}]}),
    ];
    for case in cases {
        write_json(&package, &case);
        assert!(
            matches!(
                EditProjectFile::read(&package),
                Err(EditProjectFileError::Unreadable)
            ),
            "{case}"
        );
    }
}

#[test]
fn a_file_source_without_the_optional_fields_reads_with_defaults() {
    let package = folder("defaults").join("a.sidereaedit");
    write_json(
        &package,
        &json!({"version": 1, "source": {"kind": "file", "path": "/a.fits"}, "steps": [
            {"moduleID": "m", "moduleName": "M", "parameters": {"a": {"toggle": false}}}]}),
    );
    let project = EditProjectFile::read(&package).unwrap();
    assert_eq!(project.source, file_source("/a.fits"));
    assert_eq!(project.steps[0].mask, StepMask::none());
    assert_eq!(project.painted_mask, None);
}

#[test]
fn a_newer_format_version_is_refused_by_name() {
    let package = folder("newer").join("a.sidereaedit");
    write_json(
        &package,
        &json!({"version": 99, "source": {"kind": "embedded"}, "steps": []}),
    );
    match EditProjectFile::read(&package) {
        Err(EditProjectFileError::UnsupportedVersion(99)) => {}
        other => panic!("{other:?}"),
    }
    let message = EditProjectFileError::UnsupportedVersion(99).to_string();
    assert!(message.contains("file format 99"), "{message}");
}

#[test]
fn a_missing_original_is_named_with_its_path() {
    let package = folder("missing-original");
    let project = EditProject {
        source: file_source("/definitely/not/here.fits"),
        steps: vec![],
        painted_mask: None,
    };
    match EditProjectFile::original_path(&project, &package, None) {
        Err(EditProjectFileError::OriginalMissing(path)) => {
            assert_eq!(path, "/definitely/not/here.fits")
        }
        other => panic!("{other:?}"),
    }
    let embedded = EditProject {
        source: EditSource::Embedded,
        steps: vec![],
        painted_mask: None,
    };
    match EditProjectFile::original_path(&embedded, &package, None) {
        Err(EditProjectFileError::OriginalMissing(path)) => {
            assert!(path.ends_with("original.fits"))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_relative_result_path_is_found_below_the_project_folder_and_never_outside() {
    let root = folder("relative");
    let results = root.join("M31").join("results");
    fs::create_dir_all(&results).unwrap();
    fs::write(results.join("stack.fits"), b"x").unwrap();
    let package = root.join("a.sidereaedit");
    let relative = EditProject {
        source: file_source("results/stack.fits"),
        steps: vec![],
        painted_mask: None,
    };
    assert_eq!(
        EditProjectFile::original_path(&relative, &package, Some(&root.join("M31"))).unwrap(),
        results.join("stack.fits")
    );
    // Without a project folder a relative path means nothing, and `..` never leaves it.
    assert!(EditProjectFile::original_path(&relative, &package, None).is_err());
    let escaping = EditProject {
        source: file_source("../x.fits"),
        steps: vec![],
        painted_mask: None,
    };
    assert!(EditProjectFile::original_path(&escaping, &package, Some(&root.join("M31"))).is_err());
}

// MARK: Masks

fn star_mask() -> StepMask {
    StepMask::new(StepMaskKind::Stars, 3.0, 0.25, None)
}

#[test]
fn the_mask_of_a_step_round_trips_and_the_version_follows_the_content() {
    let package = folder("mask").join("a.sidereaedit");
    let mut masked = step("builtin.add", "Add", 0.1);
    masked.mask = star_mask();
    let project = EditProject {
        source: file_source("/a.fits"),
        steps: vec![step("builtin.add", "Add", 0.2), masked],
        painted_mask: None,
    };
    EditProjectFile::write(&project, None, &package).unwrap();
    assert_eq!(EditProjectFile::read(&package).unwrap(), project);
    let json = project_json(&package);
    assert_eq!(json["version"], 2);
    assert!(json["steps"][0].get("mask").is_none());
    assert_eq!(
        json["steps"][1]["mask"],
        json!({"kind": "stars", "growth": 3.0, "softness": 0.25})
    );

    let plain = EditProject {
        steps: vec![step("builtin.add", "Add", 0.2)],
        ..project
    };
    EditProjectFile::write(&plain, None, &package).unwrap();
    assert_eq!(project_json(&package)["version"], 1);
}

#[test]
fn a_star_mask_without_its_settings_takes_the_defaults() {
    let package = folder("star-defaults").join("a.sidereaedit");
    write_json(
        &package,
        &json!({"version": 2, "source": {"kind": "embedded"}, "steps": [
            {"moduleID": "m", "moduleName": "M", "parameters": {}, "mask": {"kind": "outsideStars"}}]}),
    );
    let mask = EditProjectFile::read(&package).unwrap().steps[0]
        .mask
        .clone();
    assert_eq!(mask.kind(), StepMaskKind::OutsideStars);
    assert_eq!(mask.growth(), StepMask::DEFAULT_GROWTH);
    assert_eq!(mask.softness(), stack_core::StarMask::DEFAULT_SOFTNESS);
}

#[test]
fn the_painted_masks_of_the_steps_and_the_image_are_files_of_their_own_and_shared_ones_are_written_once()
 {
    let package = folder("painted").join("a.sidereaedit");
    let first = PaintedMask::new(4, 3, 0.0).unwrap();
    let second = PaintedMask::new(4, 3, 1.0).unwrap();
    let mut a = step("builtin.add", "Add", 0.1);
    a.mask = StepMask::new(StepMaskKind::Painted, 2.0, 0.5, Some(first.clone()));
    let mut b = step("builtin.add", "Add", 0.2);
    // The same layer again: one file.
    b.mask = StepMask::new(StepMaskKind::OutsidePainted, 2.0, 0.5, Some(first.clone()));
    let project = EditProject {
        source: file_source("/a.fits"),
        steps: vec![a, b],
        painted_mask: Some(second.clone()),
    };
    EditProjectFile::write(&project, None, &package).unwrap();

    let mut names: Vec<String> = fs::read_dir(package.join("masks"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["mask-1.sdmask", "mask-2.sdmask"]);
    let json = project_json(&package);
    assert_eq!(json["version"], 3);
    assert_eq!(json["steps"][0]["mask"]["file"], "mask-1.sdmask");
    assert_eq!(json["steps"][1]["mask"]["file"], "mask-1.sdmask");
    assert_eq!(json["paintedMask"], "mask-2.sdmask");
    // Painted kinds carry no star settings.
    assert!(json["steps"][0]["mask"].get("growth").is_none());

    let read = EditProjectFile::read(&package).unwrap();
    assert_eq!(
        read.steps[0].mask.painted().unwrap().values(),
        first.values()
    );
    assert_eq!(read.painted_mask.unwrap().values(), second.values());
}

#[test]
fn a_mask_only_on_the_image_is_a_version_three_project_and_saving_again_replaces_the_mask_files() {
    let package = folder("image-mask").join("a.sidereaedit");
    let project = EditProject {
        source: file_source("/a.fits"),
        steps: vec![],
        painted_mask: Some(PaintedMask::new(2, 2, 1.0).unwrap()),
    };
    EditProjectFile::write(&project, None, &package).unwrap();
    assert_eq!(project_json(&package)["version"], 3);
    assert!(package.join("masks/mask-1.sdmask").is_file());

    let without = EditProject {
        painted_mask: None,
        ..project
    };
    EditProjectFile::write(&without, None, &package).unwrap();
    assert_eq!(project_json(&package)["version"], 1);
    assert!(!package.join("masks").exists());
}

#[test]
fn a_missing_damaged_or_path_like_mask_file_is_named_in_the_error() {
    let package = folder("bad-mask").join("a.sidereaedit");
    let layer = PaintedMask::new(2, 2, 0.5).unwrap();
    let mut painted = step("builtin.add", "Add", 0.1);
    painted.mask = StepMask::new(StepMaskKind::Painted, 2.0, 0.5, Some(layer));
    let project = EditProject {
        source: file_source("/a.fits"),
        steps: vec![painted],
        painted_mask: None,
    };
    EditProjectFile::write(&project, None, &package).unwrap();
    let mask_file = package.join("masks/mask-1.sdmask");

    fs::write(&mask_file, b"damaged").unwrap();
    match EditProjectFile::read(&package) {
        Err(EditProjectFileError::PaintedMaskMissing(name)) => assert_eq!(name, "mask-1.sdmask"),
        other => panic!("{other:?}"),
    }
    fs::remove_file(&mask_file).unwrap();
    assert!(matches!(
        EditProjectFile::read(&package),
        Err(EditProjectFileError::PaintedMaskMissing(_))
    ));

    // A name that is a path is never followed.
    let mut json = project_json(&package);
    json["steps"][0]["mask"]["file"] = json!("../../etc/mask-1.sdmask");
    fs::write(
        package.join("project.json"),
        serde_json::to_vec(&json).unwrap(),
    )
    .unwrap();
    match EditProjectFile::read(&package) {
        Err(EditProjectFileError::PaintedMaskMissing(name)) => {
            assert_eq!(name, "../../etc/mask-1.sdmask")
        }
        other => panic!("{other:?}"),
    }
}

// MARK: Replay

#[test]
fn replaying_the_saved_steps_rebuilds_the_same_result() {
    let gate = Gate::new();
    let live = support::session(&gate);
    live.apply(
        "test.add",
        values(&[("amount", ParameterValue::Number(0.1))]),
    )
    .unwrap()
    .wait();
    live.apply(
        "test.add",
        values(&[("amount", ParameterValue::Number(0.2))]),
    )
    .unwrap()
    .wait();
    let package = folder("replay").join("a.sidereaedit");
    let project = EditProject {
        source: EditSource::Embedded,
        steps: live.applied_steps(),
        painted_mask: None,
    };
    EditProjectFile::write(&project, Some(&image(4, 4, 0.0)), &package).unwrap();

    let read = EditProjectFile::read(&package).unwrap();
    let reopened = session_with(standard_modules(&gate), Duration::from_millis(10));
    reopened.start(image(4, 4, 0.0));
    assert_eq!(reopened.replay(&read.steps), Ok(()));
    assert_eq!(
        brightness(&reopened.current_image().unwrap()),
        brightness(&live.current_image().unwrap())
    );
    assert_eq!(reopened.history().len(), 2);
}

#[test]
fn a_step_another_program_made_stops_the_replay_with_a_message_of_its_own() {
    let gate = Gate::new();
    let session = support::session(&gate);
    let steps = [AppliedStep {
        module_id: "external.graxpert".to_owned(),
        module_name: "GraXpert".to_owned(),
        parameters: ParameterValues::new(),
        mask: StepMask::none(),
        group: None,
    }];
    let failure = session.replay(&steps).unwrap_err();
    assert_eq!(
        failure,
        ReplayFailure::ExternalStep {
            position: 1,
            name: "GraXpert".to_owned()
        }
    );
    assert!(failure.to_string().contains("another program"));
    assert!(session.history().is_empty());
}
