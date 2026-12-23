//! The mirror of a project's results in iCloud Drive (SIDEREA-259; Swift: `ProjectMirrorTests`). Everything runs in temp folders; the real
//! iCloud container is never touched.

mod stack_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Value, json};
use stack_app_lib::stack::mirror::{Input, ProjectMirror};
use stack_app_lib::viewer_handoff;
use stack_stacking::report::record::FrameReportRecord;
use stack_stacking::{ProjectResults, ResultFile};
use stack_support::TempDir;

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xD9];

fn input() -> Input {
    Input {
        project_name: "NGC 281".to_owned(),
        object_name: Some("Pacman".to_owned()),
    }
}

fn preview(_: &ResultFile) -> Result<Vec<u8>, String> {
    Ok(JPEG.to_vec())
}

/// A result file whose time is `seconds` after the epoch.
fn result(results: &Path, name: &str, seconds: u64) -> PathBuf {
    fs::create_dir_all(results).unwrap();
    let path = results.join(name);
    fs::write(&path, b"SIMPLE").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
    path
}

fn names(manifest: &serde_json::Map<String, Value>) -> Vec<String> {
    manifest["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["fileName"].as_str().unwrap().to_owned())
        .collect()
}

fn setup() -> (TempDir, TempDir) {
    (TempDir::new(), TempDir::new())
}

#[test]
fn a_result_gets_its_fits_its_preview_and_the_manifest() {
    let (root, project) = setup();
    let results = ProjectResults::new(project.path().join("results"));
    result(
        &project.path().join("results"),
        "NGC 281-20260412-120000Z.fits",
        1_776_000_000,
    );
    let mirror = ProjectMirror::new(root.path(), "NGC 281");

    let manifest = mirror.sync(&input(), &results, &[], &preview).unwrap();

    assert!(mirror.folder.join("NGC 281-20260412-120000Z.fits").exists());
    assert_eq!(
        fs::read(mirror.folder.join("NGC 281-20260412-120000Z.jpg")).unwrap(),
        JPEG
    );
    assert_eq!(names(&manifest), ["NGC 281-20260412-120000Z.fits"]);
    assert_eq!(
        manifest["results"][0]["previewFileName"],
        "NGC 281-20260412-120000Z.jpg"
    );
    assert!(manifest["results"][0].get("reportFileName").is_none());
    assert_eq!(manifest["objectName"], "Pacman");
    assert_eq!(
        manifest["results"][0]["createdAt"],
        viewer_handoff::iso8601(1_776_000_000)
    );
    let stored: Value =
        serde_json::from_slice(&fs::read(mirror.folder.join("project.json")).unwrap()).unwrap();
    assert_eq!(stored, Value::Object(manifest));
}

#[test]
fn a_result_carries_its_frames_exposure_and_sessions() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    let path = result(&folder, "NGC 281-20260412-120000Z.fits", 1_776_000_000);
    let light = |name: &str, session: &str, exposure: f64, status: &str| json!({"name": name, "path": name, "group": "lights", "session": session, "status": status, "exposure": exposure});
    let record = json!({
        "version": FrameReportRecord::CURRENT_VERSION, "projectName": "NGC 281", "resultFile": "NGC 281-20260412-120000Z.fits",
        "createdAt": "2026-04-12T12:00:00Z", "timeZone": "UTC", "totalExposure": 0.0,
        "files": [
            light("a", "night-2026-10-20", 300.0, "used"), light("b", "night-2026-10-20", 300.0, "used"),
            light("c", "night-2026-10-21", 180.0, "reference"), light("d", "night-2026-10-21", 180.0, "skipped"),
        ],
        "sessions": [{"id": "night-2026-10-20", "night": "2026-10-20"}, {"id": "night-2026-10-21", "name": "Clear night"}],
        "masters": [], "assignments": [],
    });
    fs::write(
        ProjectResults::report_path(&path),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
    let results = ProjectResults::new(&folder);
    assert!(
        results.report(&results.files()[0]).unwrap().is_some(),
        "the fixture is a record"
    );

    let manifest = ProjectMirror::new(root.path(), "NGC 281")
        .sync(&input(), &results, &[], &preview)
        .unwrap();

    let entry = &manifest["results"][0];
    assert_eq!(entry["frameCount"], 3, "the skipped light is not counted");
    assert_eq!(entry["totalExposure"], 780.0);
    let sessions = entry["sessions"].as_array().unwrap();
    assert_eq!(
        sessions
            .iter()
            .map(|s| s["frameCount"].clone())
            .collect::<Vec<_>>(),
        [json!(2), json!(1)]
    );
    assert_eq!(
        sessions
            .iter()
            .map(|s| s["exposure"].clone())
            .collect::<Vec<_>>(),
        [json!(600.0), json!(180.0)]
    );
    assert!(sessions[1]["title"].as_str().unwrap().contains("Clear"));
    assert_eq!(manifest["frameCount"], 3);
}

#[test]
fn a_result_the_viewer_deleted_is_not_mirrored_again_while_it_exists() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    result(&folder, "old.fits", 1_000);
    result(&folder, "new.fits", 2_000);
    let results = ProjectResults::new(&folder);
    let mirror = ProjectMirror::new(root.path(), "NGC 281");
    let first = mirror.sync(&input(), &results, &[], &preview).unwrap();
    assert_eq!(names(&first), ["new.fits", "old.fits"], "newest first");

    // The phone deletes the newer result: its name goes to the hidden list and its files go.
    let mut stored = mirror.read_manifest().unwrap();
    stored.insert("hiddenFileNames".into(), json!(["new.fits"]));
    fs::write(
        mirror.folder.join("project.json"),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();
    let _ = fs::remove_file(mirror.folder.join("new.fits"));

    let again = mirror.sync(&input(), &results, &[], &preview).unwrap();
    assert_eq!(names(&again), ["old.fits"]);
    assert_eq!(again["hiddenFileNames"], json!(["new.fits"]));
    assert!(!mirror.folder.join("new.fits").exists(), "not copied back");
    assert_eq!(again["date"], again["results"][0]["createdAt"]);

    // Once the Mac's result is gone too, the name is forgotten.
    fs::remove_file(folder.join("new.fits")).unwrap();
    let forgotten = mirror.sync(&input(), &results, &[], &preview).unwrap();
    assert_eq!(forgotten["hiddenFileNames"], json!([]));
}

#[test]
fn a_deleted_result_disappears_from_the_mirror_and_a_user_file_stays() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    let first = result(&folder, "first.fits", 1_000);
    result(&folder, "second.fits", 2_000);
    let results = ProjectResults::new(&folder);
    let mirror = ProjectMirror::new(root.path(), "NGC 281");
    mirror.sync(&input(), &results, &[], &preview).unwrap();
    fs::write(mirror.folder.join("notes.txt"), b"mine").unwrap();

    fs::remove_file(first).unwrap();
    let manifest = mirror.sync(&input(), &results, &[], &preview).unwrap();

    assert_eq!(names(&manifest), ["second.fits"]);
    assert!(!mirror.folder.join("first.fits").exists());
    assert!(!mirror.folder.join("first.jpg").exists());
    assert!(
        mirror.folder.join("notes.txt").exists(),
        "a file the user put there is left alone"
    );
}

#[test]
fn a_result_whose_preview_fails_is_still_mirrored() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    result(&folder, "a.fits", 1_000);
    let manifest = ProjectMirror::new(root.path(), "NGC 281")
        .sync(&input(), &ProjectResults::new(&folder), &[], &|_| {
            Err("no codec".to_owned())
        })
        .unwrap();
    assert_eq!(names(&manifest), ["a.fits"]);
    assert!(manifest["results"][0].get("previewFileName").is_none());
}

#[test]
fn a_project_without_results_gets_an_empty_manifest() {
    let (root, project) = setup();
    let manifest = ProjectMirror::new(root.path(), "NGC 281")
        .sync(
            &input(),
            &ProjectResults::new(project.path().join("results")),
            &[],
            &preview,
        )
        .unwrap();
    assert!(names(&manifest).is_empty());
    assert!(manifest.get("date").is_none());
}

#[test]
fn projects_whose_names_sanitize_to_the_same_folder_do_not_share_one() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    result(&folder, "a.fits", 1_000);
    let results = ProjectResults::new(&folder);
    let slash = ProjectMirror::new(root.path(), "NGC/281");
    let dash = ProjectMirror::new(root.path(), "NGC-281");
    assert_ne!(slash.folder, dash.folder);
    for (mirror, name) in [(&slash, "NGC/281"), (&dash, "NGC-281")] {
        let input = Input {
            project_name: name.to_owned(),
            object_name: None,
        };
        mirror.sync(&input, &results, &[], &preview).unwrap();
    }
    assert!(slash.folder.join("a.fits").exists() && dash.folder.join("a.fits").exists());
    assert_eq!(
        slash.folder.file_name().unwrap().to_string_lossy(),
        "NGC-281 (7fa8733d)"
    );
    assert_eq!(
        ProjectMirror::new(root.path(), "NGC 281")
            .folder
            .file_name()
            .unwrap()
            .to_string_lossy(),
        "NGC 281"
    );
}

#[test]
fn a_jpeg_export_is_copied_and_a_tiff_export_is_mirrored_as_its_preview_only() {
    let (root, project) = setup();
    let results = ProjectResults::new(project.path().join("results"));
    let exports = project.path().join("exports");
    fs::create_dir_all(&exports).unwrap();
    fs::write(exports.join("M31 final.jpg"), [9, 9]).unwrap();
    fs::write(exports.join("M31.tif"), [1, 2, 3]).unwrap();
    fs::write(exports.join("notes.txt"), b"no image").unwrap();
    let list = vec![
        exports.join("M31 final.jpg"),
        exports.join("M31.tif"),
        exports.join("notes.txt"),
    ];
    let mirror = ProjectMirror::new(root.path(), "NGC 281");

    let manifest = mirror.sync(&input(), &results, &list, &preview).unwrap();

    let mut listed = names(&manifest);
    listed.sort();
    assert_eq!(listed, ["export-M31 final.jpg", "export-M31.tif.jpg"]);
    assert_eq!(
        fs::read(mirror.folder.join("export-M31 final.jpg")).unwrap(),
        [9, 9],
        "copied as it is"
    );
    assert_eq!(
        fs::read(mirror.folder.join("export-M31.tif.jpg")).unwrap(),
        JPEG
    );
    assert!(
        !mirror.folder.join("M31.tif").exists(),
        "never the file itself"
    );

    // A deleted export goes from the mirror.
    fs::remove_file(exports.join("M31.tif")).unwrap();
    let after = mirror
        .sync(&input(), &results, &[list[0].clone()], &preview)
        .unwrap();
    assert_eq!(names(&after), ["export-M31 final.jpg"]);
    assert!(!mirror.folder.join("export-M31.tif.jpg").exists());
}

#[test]
fn the_current_state_and_unknown_keys_stay_through_a_sync() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    result(&folder, "a.fits", 1_000);
    let results = ProjectResults::new(&folder);
    let mirror = ProjectMirror::new(root.path(), "NGC 281");
    viewer_handoff::update_current(
        root.path(),
        &viewer_handoff::Input {
            project_name: "NGC 281",
            title: "Edit",
        },
        &[4, 5],
        5_000,
    )
    .unwrap();
    let mut stored = mirror.read_manifest().unwrap();
    stored.insert("somethingNew".into(), json!({"from": "a later version"}));
    stored.insert(
        "field".into(),
        json!({"fileName": "field.jpg", "source": "x"}),
    );
    fs::write(mirror.folder.join("field.jpg"), [7]).unwrap();
    fs::write(
        mirror.folder.join("project.json"),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();

    let manifest = mirror.sync(&input(), &results, &[], &preview).unwrap();

    assert_eq!(
        names(&manifest),
        ["current.jpg", "a.fits"],
        "the current state is newer"
    );
    assert_eq!(manifest["results"][0]["title"], "Edit");
    assert!(mirror.folder.join("current.jpg").exists() && mirror.folder.join("field.jpg").exists());
    assert_eq!(manifest["somethingNew"], json!({"from": "a later version"}));
    assert_eq!(manifest["field"]["fileName"], "field.jpg");
}

#[test]
fn a_manifest_of_a_newer_version_is_refused_and_left_as_it_is() {
    let (root, project) = setup();
    let mirror = ProjectMirror::new(root.path(), "NGC 281");
    fs::create_dir_all(&mirror.folder).unwrap();
    fs::write(
        mirror.folder.join("project.json"),
        br#"{"version":2,"name":"x"}"#,
    )
    .unwrap();
    let error = mirror
        .sync(
            &input(),
            &ProjectResults::new(project.path().join("results")),
            &[],
            &preview,
        )
        .unwrap_err();
    assert!(error.to_string().contains("newer version"));
    assert_eq!(
        fs::read(mirror.folder.join("project.json")).unwrap(),
        br#"{"version":2,"name":"x"}"#
    );
}

#[test]
fn syncs_of_one_folder_at_the_same_time_do_not_lose_each_others_manifest() {
    let (root, project) = setup();
    let folder = project.path().join("results");
    result(&folder, "a.fits", 1_000);
    let results = ProjectResults::new(&folder);
    let mirror = ProjectMirror::new(root.path(), "NGC 281");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| mirror.sync(&input(), &results, &[], &preview).unwrap());
        }
    });
    let stored = mirror.read_manifest().expect("a manifest that reads whole");
    assert_eq!(names(&stored), ["a.fits"]);
}
