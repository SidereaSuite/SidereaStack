//! The hand-over of the open image to Siderea Viewer (SIDEREA-250). Tests write into a temp folder that stands for the iCloud folder;
//! the real iCloud Drive is never touched.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use stack_app_lib::viewer_handoff::{Input, folder_name, iso8601, update_current};

fn root(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-viewer-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn manifest(folder: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(folder.join("project.json")).unwrap()).unwrap()
}

#[test]
fn dates_are_written_the_way_the_swift_manifest_reads_them() {
    assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso8601(951_782_400 + 86_399), "2000-02-29T23:59:59Z");
    assert_eq!(iso8601(1_798_000_000), "2026-12-23T04:26:40Z");
}

#[test]
fn a_project_name_the_file_system_takes_keeps_its_folder_name_and_others_get_a_hash() {
    assert_eq!(folder_name("M31 Andromeda"), "M31 Andromeda");
    let first = folder_name("NGC/281");
    let second = folder_name("NGC-281");
    assert!(first.starts_with("NGC-281 ("), "{first}");
    assert_ne!(
        first, second,
        "two names that sanitize alike never share a folder"
    );
    // The hash is FNV-1a of the original text, the same for every launch (checked against an independent computation).
    assert_eq!(first, "NGC-281 (7fa8733d)");
}

#[test]
fn the_current_image_is_written_with_its_entry_and_replaced_by_the_next_one() {
    let root = root("current");
    let folder = update_current(
        &root,
        &Input {
            project_name: "M31",
            title: "M31 stretched",
        },
        b"JPEG-1",
        1_798_000_000,
    )
    .unwrap();
    assert_eq!(fs::read(folder.join("current.jpg")).unwrap(), b"JPEG-1");
    let first = manifest(&folder);
    assert_eq!(first["version"], 1);
    assert_eq!(first["name"], "M31");
    assert_eq!(first["results"][0]["fileName"], "current.jpg");
    assert_eq!(first["results"][0]["title"], "M31 stretched");
    assert_eq!(first["results"][0]["size"], 6);
    assert_eq!(first["date"], "2026-12-23T04:26:40Z");

    update_current(
        &root,
        &Input {
            project_name: "M31",
            title: "M31 again",
        },
        b"JPEG-22",
        1_798_000_100,
    )
    .unwrap();
    assert_eq!(fs::read(folder.join("current.jpg")).unwrap(), b"JPEG-22");
    let second = manifest(&folder);
    assert_eq!(
        second["results"].as_array().unwrap().len(),
        1,
        "one current state per project"
    );
    assert_eq!(second["results"][0]["title"], "M31 again");
}

#[test]
fn what_the_mac_does_not_own_stays_in_the_manifest() {
    let root = root("keeps");
    let folder = root.join("M42");
    fs::create_dir_all(&folder).unwrap();
    let existing = json!({
        "version": 1, "name": "M42", "objectName": "Orion", "futureKey": {"a": 1},
        "results": [
            {"fileName": "M42-stack.fits", "previewFileName": "M42-stack.jpg", "createdAt": "2026-12-30T10:00:00Z", "size": 5, "frameCount": 40},
            {"fileName": "current.jpg", "previewFileName": "current.jpg", "createdAt": "2020-01-01T00:00:00Z"}
        ],
        "hiddenFileNames": ["current.jpg", "old.fits"],
    });
    fs::write(
        folder.join("project.json"),
        serde_json::to_vec(&existing).unwrap(),
    )
    .unwrap();
    update_current(
        &root,
        &Input {
            project_name: "M42",
            title: "Now",
        },
        b"J",
        1_798_000_000,
    )
    .unwrap();
    let after = manifest(&folder);
    assert_eq!(after["objectName"], "Orion");
    assert_eq!(after["futureKey"], json!({"a": 1}));
    assert_eq!(
        after["hiddenFileNames"],
        json!(["old.fits"]),
        "a new picture is no longer hidden"
    );
    let names: Vec<&str> = after["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["fileName"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["M42-stack.fits", "current.jpg"], "newest first");
    assert_eq!(after["results"][0]["frameCount"], 40);
    assert_eq!(after["date"], "2026-12-30T10:00:00Z");
}

#[test]
fn a_manifest_of_a_newer_version_is_refused_and_left_alone() {
    let root = root("newer");
    let folder = root.join("M13");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("project.json"),
        br#"{"version": 9, "name": "M13"}"#,
    )
    .unwrap();
    let result = update_current(
        &root,
        &Input {
            project_name: "M13",
            title: "x",
        },
        b"J",
        1,
    );
    assert!(result.is_err());
    assert_eq!(
        fs::read(folder.join("project.json")).unwrap(),
        br#"{"version": 9, "name": "M13"}"#
    );
    assert!(!folder.join("current.jpg").exists());
}
