//! Swift: `FrameProjectFileTests`, `ProjectStackSettingsTests` (the manifest parts) and the manifest part of `FrameExclusionTests`.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use common::{FakeBookmarks, TempDir, add_frames, paths, read_json, write_typed_frame};
use serde_json::Value;
use stack_core::{BayerPattern, FrameType, SkyCoordinate};
use stack_stacking::stack_variant::{StackVariant, Uuid};
use stack_stacking::time::Zone;
use stack_stacking::{
    CaptureScope, CaptureSession, FlatOverrideKey, FrameGroup, FrameProject, FrameProjectFileError,
    MasterChoice, MasterKind, MasterSlot, MissingFrame, MosaicTile, NoBookmarks, ProjectFolder,
    ProjectStackSettings,
};

fn utc() -> Zone {
    Zone::utc()
}

fn open(
    folder: &ProjectFolder,
    bookmarks: &dyn stack_stacking::FileBookmarking,
) -> Result<FrameProject, FrameProjectFileError> {
    FrameProject::open(folder, bookmarks, &utc())
}

fn decode(text: &str) -> Result<FrameProject, FrameProjectFileError> {
    FrameProject::decode(text.as_bytes(), &NoBookmarks, &utc())
}

fn urls_in(project: &FrameProject, group: FrameGroup) -> Vec<PathBuf> {
    project
        .entries_in(group)
        .into_iter()
        .map(|entry| entry.url)
        .collect()
}

fn frames_of(json: &Value) -> &Vec<Value> {
    json["frames"].as_array().expect("frames")
}

#[test]
fn round_trip_keeps_name_version_and_manual_groups() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    let dark = write_typed_frame(root.path(), "dark.fits", FrameType::Dark);
    let flat = write_typed_frame(root.path(), "flat.fits", FrameType::Flat);

    let mut project = FrameProject::new("M31 Nacht 2");
    add_frames(
        &mut project.session,
        &[light.clone(), dark.clone(), flat.clone()],
    );
    // The header says flat, the user says dark.
    project
        .session
        .move_frames(&paths(&[&flat]), FrameGroup::Darks);

    let folder = ProjectFolder::new(root.join("M31"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = open(&folder, &NoBookmarks).unwrap();

    assert_eq!(loaded.name, "M31 Nacht 2");
    assert_eq!(urls_in(&loaded, FrameGroup::Lights), vec![light]);
    assert_eq!(urls_in(&loaded, FrameGroup::Darks), vec![dark, flat]);
    assert!(urls_in(&loaded, FrameGroup::Flats).is_empty());
    assert_eq!(
        loaded
            .entries()
            .iter()
            .map(|entry| entry.exposure_time)
            .collect::<Vec<_>>(),
        vec![Some(30.0); 3]
    );
    assert!(loaded.missing.is_empty());

    let json = read_json(&folder.manifest_url());
    assert_eq!(json["version"], FrameProject::CURRENT_FILE_VERSION);
    assert_eq!(json["name"], "M31 Nacht 2");
}

#[test]
fn stores_bookmark_and_path_of_every_frame() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    let mut project = FrameProject::new("Bookmarks");
    add_frames(&mut project.session, std::slice::from_ref(&light));

    let json: Value =
        serde_json::from_slice(&project.encoded(&FakeBookmarks::default()).unwrap()).unwrap();
    let frames = frames_of(&json);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0]["path"], light.to_string_lossy().as_ref());
    assert_eq!(frames[0]["group"], "lights");
    // base64 of the path, as Swift's `Data.base64EncodedString()`
    let expected = base64_of(light.to_string_lossy().as_bytes());
    assert_eq!(frames[0]["bookmark"], expected.as_str());

    let plain: Value = serde_json::from_slice(&project.encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(frames_of(&plain)[0].get("bookmark").is_none());
}

/// Standard base64 with padding, written out here so the test does not lean on the crate it checks.
fn base64_of(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let value = chunk.iter().enumerate().fold(0u32, |acc, (index, byte)| {
            acc | (u32::from(*byte) << (16 - 8 * index))
        });
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(ALPHABET[((value >> (18 - 6 * index)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[test]
fn marks_missing_frames_and_keeps_them_when_saved_again() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    let gone = write_typed_frame(root.path(), "gone.fits", FrameType::Dark);
    let mut project = FrameProject::new("Missing");
    add_frames(&mut project.session, &[light.clone(), gone.clone()]);
    project
        .session
        .move_frames(&paths(&[&gone]), FrameGroup::Flats);

    let folder = ProjectFolder::new(root.join("Missing"));
    project.write(&folder, &FakeBookmarks::default()).unwrap();
    let hidden = root.join("hidden.fits");
    std::fs::rename(&gone, &hidden).unwrap();

    let loaded = open(&folder, &FakeBookmarks::default()).unwrap();
    assert_eq!(
        loaded
            .entries()
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![light.clone()]
    );
    assert_eq!(
        loaded.missing,
        vec![MissingFrame {
            url: gone.clone(),
            group: FrameGroup::Flats,
            bookmark: Some(gone.to_string_lossy().as_bytes().to_vec()),
            loaded_before: Some(0)
        }]
    );

    // Saving the loaded project again keeps the reference; once the file is back it is a frame of its group again.
    loaded.write(&folder, &FakeBookmarks::default()).unwrap();
    std::fs::rename(&hidden, &gone).unwrap();
    let restored = open(&folder, &FakeBookmarks::default()).unwrap();
    assert!(restored.missing.is_empty());
    assert_eq!(urls_in(&restored, FrameGroup::Flats), vec![gone]);
    assert_eq!(urls_in(&restored, FrameGroup::Lights), vec![light]);
}

#[test]
fn a_file_that_exists_but_cannot_be_read_is_missing_and_the_others_load() {
    let root = TempDir::new();
    let first = write_typed_frame(root.path(), "a.fits", FrameType::Light);
    let broken = write_typed_frame(root.path(), "b.fits", FrameType::Light);
    let last = write_typed_frame(root.path(), "c.fits", FrameType::Light);
    let mut project = FrameProject::new("Broken");
    add_frames(
        &mut project.session,
        &[first.clone(), broken.clone(), last.clone()],
    );
    let folder = ProjectFolder::new(root.join("Broken"));
    project.write(&folder, &NoBookmarks).unwrap();
    // The file is still there, but it is no longer a FITS file.
    std::fs::write(&broken, b"this is not a FITS file").unwrap();

    let loaded = open(&folder, &NoBookmarks).unwrap();

    assert_eq!(urls_in(&loaded, FrameGroup::Lights), vec![first, last]);
    assert_eq!(
        loaded
            .missing
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![broken]
    );
    assert_eq!(
        loaded
            .missing
            .iter()
            .map(|frame| frame.group)
            .collect::<Vec<_>>(),
        vec![FrameGroup::Lights]
    );
}

#[test]
fn the_same_file_twice_in_the_manifest_is_one_frame() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    // The path goes through the JSON encoder: a Windows path holds backslashes, which a manifest escapes.
    let entry = format!(
        r#"{{"path": {}, "group": "lights"}}"#,
        serde_json::to_string(&light.to_string_lossy()).unwrap()
    );
    let manifest = format!(r#"{{"version": 1, "name": "Twice", "frames": [{entry}, {entry}]}}"#);

    let loaded = decode(&manifest).unwrap();

    assert_eq!(
        loaded
            .entries()
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![light]
    );
    assert!(loaded.missing.is_empty());
}

#[cfg(unix)]
#[test]
fn a_file_listed_under_its_path_and_through_a_link_is_one_frame() {
    let root = TempDir::new();
    let light = write_typed_frame(&root.join("Lights"), "light.fits", FrameType::Light);
    let link = root.join("link.fits");
    std::os::unix::fs::symlink(&light, &link).unwrap();
    let entries = [&light, &link]
        .iter()
        .map(|path| {
            format!(
                r#"{{"path": "{}", "group": "lights"}}"#,
                path.to_string_lossy()
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let manifest = format!(r#"{{"version": 1, "name": "Linked", "frames": [{entries}]}}"#);

    let loaded = decode(&manifest).unwrap();

    assert_eq!(
        loaded
            .entries()
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![light]
    );
}

#[test]
fn an_excluded_frame_stays_excluded_while_it_is_missing() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    let mut project = FrameProject::new("Excluded");
    add_frames(&mut project.session, std::slice::from_ref(&light));
    project.excluded = paths(&[&light]);
    let folder = ProjectFolder::new(root.join("Excluded"));
    project.write(&folder, &FakeBookmarks::default()).unwrap();
    let hidden = root.join("hidden.fits");
    std::fs::rename(&light, &hidden).unwrap();

    // Saved again while missing, then found again: still left out of the stack.
    open(&folder, &FakeBookmarks::default())
        .unwrap()
        .write(&folder, &FakeBookmarks::default())
        .unwrap();
    std::fs::rename(&hidden, &light).unwrap();
    let restored = open(&folder, &FakeBookmarks::default()).unwrap();

    assert_eq!(
        restored
            .entries()
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![light.clone()]
    );
    assert_eq!(restored.excluded, paths(&[&light]));
}

#[test]
fn the_manifest_keeps_excluded_frames() {
    // Swift: FrameExclusionTests.theManifestKeepsExcludedFrames
    let root = TempDir::new();
    let first = write_typed_frame(root.path(), "a.fits", FrameType::Light);
    let second = write_typed_frame(root.path(), "b.fits", FrameType::Light);
    let mut project = FrameProject::new("M42");
    add_frames(&mut project.session, &[first.clone(), second.clone()]);
    project.set_excluded(&paths(&[&second]), true);

    let folder = ProjectFolder::new(root.join("project"));
    project.write(&folder, &NoBookmarks).unwrap();
    let loaded = open(&folder, &NoBookmarks).unwrap();
    assert_eq!(
        urls_in(&loaded, FrameGroup::Lights),
        vec![first, second.clone()]
    );
    assert_eq!(loaded.excluded, paths(&[&second]));

    // Only excluded frames carry the key, so older manifests and unchanged frames stay as they were.
    let json = read_json(&folder.manifest_url());
    assert_eq!(
        frames_of(&json)
            .iter()
            .map(|frame| frame.get("excluded").cloned())
            .collect::<Vec<_>>(),
        vec![None, Some(Value::Bool(true))]
    );
}

#[test]
fn keep_is_written_only_for_kept_frames_and_read_back() {
    let root = TempDir::new();
    let first = write_typed_frame(root.path(), "l1.fits", FrameType::Light);
    let second = write_typed_frame(root.path(), "l2.fits", FrameType::Light);
    let mut project = FrameProject::new("Keep");
    add_frames(&mut project.session, &[first.clone(), second.clone()]);
    project.set_kept(&paths(&[&first]), true);
    let folder = ProjectFolder::new(root.join("Keep"));
    project.write(&folder, &NoBookmarks).unwrap();

    let json = read_json(&folder.manifest_url());
    let frames = frames_of(&json);
    let kept: Vec<&Value> = frames
        .iter()
        .filter(|frame| frame["keep"] == Value::Bool(true))
        .collect();
    assert!(kept.len() == 1 && kept[0]["path"] == first.to_string_lossy().as_ref());
    assert_eq!(
        frames
            .iter()
            .filter(|frame| frame.get("keep").is_some())
            .count(),
        1
    );
    assert_eq!(json["version"], FrameProject::CURRENT_FILE_VERSION);
    let restored = open(&folder, &NoBookmarks).unwrap();
    assert_eq!(restored.kept, paths(&[&first]));
    assert!(restored.is_kept(&first) && !restored.is_kept(&second));
}

#[test]
fn a_kept_frame_stays_kept_while_it_is_missing() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    let mut project = FrameProject::new("Kept");
    add_frames(&mut project.session, std::slice::from_ref(&light));
    project.set_kept(&paths(&[&light]), true);
    let folder = ProjectFolder::new(root.join("Kept"));
    project.write(&folder, &FakeBookmarks::default()).unwrap();
    let hidden = root.join("hidden.fits");
    std::fs::rename(&light, &hidden).unwrap();

    // Saved again while missing, then found again: still kept.
    open(&folder, &FakeBookmarks::default())
        .unwrap()
        .write(&folder, &FakeBookmarks::default())
        .unwrap();
    std::fs::rename(&hidden, &light).unwrap();
    assert_eq!(
        open(&folder, &FakeBookmarks::default()).unwrap().kept,
        paths(&[&light])
    );
}

#[test]
fn an_older_manifest_loads_with_nothing_kept() {
    let manifest = r#"{"version": 1, "name": "Old", "frames": [{"path": "/frames/a.fits", "group": "lights", "excluded": true}]}"#;
    let loaded = decode(manifest).unwrap();
    assert!(loaded.kept.is_empty());
    assert_eq!(
        loaded
            .missing
            .iter()
            .map(|frame| frame.url.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        vec!["/frames/a.fits"]
    );
    assert_eq!(loaded.excluded, paths(&["/frames/a.fits"]));
}

// MARK: Mosaic tiles (SIDEREA-156)

fn tiles() -> Vec<MosaicTile> {
    vec![
        MosaicTile {
            name: Some("Heart".into()),
            last_reference: Some(PathBuf::from("/frames/l1.fits")),
            ..MosaicTile::new("tile-1", 1, SkyCoordinate::new(150.25, 40.5))
        },
        MosaicTile::new("tile-3", 3, SkyCoordinate::new(151.0, -10.0)),
    ]
}

#[test]
fn tiles_overrides_and_the_mosaic_switch_come_back() {
    let root = TempDir::new();
    let first = write_typed_frame(root.path(), "l1.fits", FrameType::Light);
    let second = write_typed_frame(root.path(), "l2.fits", FrameType::Light);
    let mut project = FrameProject::new("Mosaic");
    add_frames(&mut project.session, &[first, second.clone()]);
    project.tiles = tiles();
    project
        .tile_overrides
        .insert(second.clone(), "tile-3".into());
    project.stack_settings.mosaic = true;
    let folder = ProjectFolder::new(root.join("Mosaic"));
    project.write(&folder, &NoBookmarks).unwrap();

    let json = read_json(&folder.manifest_url());
    assert_eq!(json["version"], 1);
    let stored = json["tiles"].as_array().unwrap();
    assert_eq!(
        stored
            .iter()
            .map(|tile| tile["id"].clone())
            .collect::<Vec<_>>(),
        vec!["tile-1", "tile-3"]
    );
    assert!(stored[0]["name"] == "Heart" && stored[1].get("name").is_none());
    assert!(
        stored[0]["lastReference"] == "/frames/l1.fits" && stored[1].get("lastReference").is_none()
    );
    assert!(stored[0]["ra"] == 150.25 && stored[1]["dec"] == -10.0);
    assert_eq!(
        frames_of(&json)
            .iter()
            .map(|frame| frame.get("tile").cloned())
            .collect::<Vec<_>>(),
        vec![None, Some(Value::from("tile-3"))]
    );
    assert_eq!(json["stackSettings"]["mosaic"], true);

    let restored = open(&folder, &NoBookmarks).unwrap();
    assert_eq!(restored.tiles, tiles());
    assert_eq!(
        restored.tile_overrides,
        BTreeMap::from([(second, "tile-3".to_string())])
    );
    assert!(restored.stack_settings.mosaic);
}

#[test]
fn a_manifest_without_the_mosaic_fields_loads_and_a_new_project_writes_none() {
    let old = r#"{"version": 1, "name": "Old", "frames": [{"path": "/frames/a.fits", "group": "lights"}]}"#;
    let loaded = decode(old).unwrap();
    assert!(loaded.tiles.is_empty());
    assert!(loaded.tile_overrides.is_empty());
    assert!(!loaded.stack_settings.mosaic);

    let mut fresh = FrameProject::new("Plain");
    fresh.stack_settings.low_sigma = 2.0;
    let json: Value = serde_json::from_slice(&fresh.encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(json.get("tiles").is_none());
    assert_eq!(json["version"], 1);
    assert!(json["stackSettings"].get("mosaic").is_none());
    // Not even the empty entry when nothing else differs.
    let bare: Value =
        serde_json::from_slice(&FrameProject::new("Bare").encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(bare.get("stackSettings").is_none() && bare.get("tiles").is_none());
}

#[test]
fn an_override_into_an_unknown_tile_or_on_a_frame_that_is_no_light_is_dropped() {
    let manifest = r#"
    {"version": 1, "name": "Odd", "tiles": [{"id": "tile-1", "number": 1, "ra": 10, "dec": 20}], "frames": [
      {"path": "/frames/a.fits", "group": "lights", "tile": "tile-1"},
      {"path": "/frames/b.fits", "group": "lights", "tile": "tile-8"},
      {"path": "/frames/c.fits", "group": "darks", "tile": "tile-1"}]}
    "#;

    let loaded = decode(manifest).unwrap();

    assert_eq!(
        loaded.tile_overrides,
        BTreeMap::from([(PathBuf::from("/frames/a.fits"), "tile-1".to_string())])
    );
    assert_eq!(
        loaded
            .tiles
            .iter()
            .map(|tile| tile.center)
            .collect::<Vec<_>>(),
        vec![SkyCoordinate::new(10.0, 20.0)]
    );
}

#[test]
fn a_missing_light_keeps_its_tile_override_when_the_project_is_saved_again() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "light.fits", FrameType::Light);
    let mut project = FrameProject::new("Gone");
    add_frames(&mut project.session, std::slice::from_ref(&light));
    project.tiles = tiles();
    project
        .tile_overrides
        .insert(light.clone(), "tile-1".into());
    let folder = ProjectFolder::new(root.join("Gone"));
    project.write(&folder, &FakeBookmarks::default()).unwrap();
    let hidden = root.join("hidden.fits");
    std::fs::rename(&light, &hidden).unwrap();

    open(&folder, &FakeBookmarks::default())
        .unwrap()
        .write(&folder, &FakeBookmarks::default())
        .unwrap();
    std::fs::rename(&hidden, &light).unwrap();

    assert_eq!(
        open(&folder, &FakeBookmarks::default())
            .unwrap()
            .tile_overrides,
        BTreeMap::from([(light, "tile-1".to_string())])
    );
}

#[test]
fn an_empty_project_survives_writing_and_reading_with_its_name() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.join("Empty"));
    FrameProject::new("Leeres Projekt")
        .write(&folder, &NoBookmarks)
        .unwrap();

    let loaded = open(&folder, &NoBookmarks).unwrap();

    assert_eq!(loaded.name, "Leeres Projekt");
    assert!(loaded.entries().is_empty());
    assert!(loaded.missing.is_empty());
    assert!(loaded.master_choices.is_empty());
}

#[test]
fn well_formed_json_of_the_wrong_shape_is_unreadable() {
    assert_eq!(decode("{}").err(), Some(FrameProjectFileError::Unreadable));
    assert_eq!(
        decode(r#"{"version": 1, "name": "No frames"}"#).err(),
        Some(FrameProjectFileError::Unreadable)
    );
}

#[test]
fn a_missing_frame_keeps_its_place_in_the_group_when_saved_again() {
    let root = TempDir::new();
    let first = write_typed_frame(root.path(), "a.fits", FrameType::Light);
    let middle = write_typed_frame(root.path(), "b.fits", FrameType::Light);
    let last = write_typed_frame(root.path(), "c.fits", FrameType::Light);
    let mut project = FrameProject::new("Order");
    add_frames(
        &mut project.session,
        &[first.clone(), middle.clone(), last.clone()],
    );
    let folder = ProjectFolder::new(root.join("Order"));
    project.write(&folder, &NoBookmarks).unwrap();
    let hidden = root.join("hidden.fits");
    std::fs::rename(&middle, &hidden).unwrap();

    let loaded = open(&folder, &NoBookmarks).unwrap();
    assert_eq!(
        urls_in(&loaded, FrameGroup::Lights),
        vec![first.clone(), last.clone()]
    );
    loaded.write(&folder, &NoBookmarks).unwrap();

    let paths_in_manifest = || -> Vec<String> {
        frames_of(&read_json(&folder.manifest_url()))
            .iter()
            .map(|frame| frame["path"].as_str().unwrap().to_string())
            .collect()
    };
    let expected: Vec<String> = [&first, &middle, &last]
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    assert_eq!(paths_in_manifest(), expected);

    // Back in place, the frame is in the middle again, and a second round trip changes nothing.
    std::fs::rename(&hidden, &middle).unwrap();
    let restored = open(&folder, &NoBookmarks).unwrap();
    assert_eq!(
        urls_in(&restored, FrameGroup::Lights),
        vec![first, middle, last]
    );
    restored.write(&folder, &NoBookmarks).unwrap();
    assert_eq!(paths_in_manifest(), expected);
}

#[test]
fn missing_frames_stay_between_their_neighbours_in_every_group() {
    let root = TempDir::new();
    let [a, b, c, d] = ["a.fits", "b.fits", "c.fits", "d.fits"]
        .map(|name| write_typed_frame(root.path(), name, FrameType::Dark));
    let mut project = FrameProject::new("Many");
    add_frames(
        &mut project.session,
        &[a.clone(), b.clone(), c.clone(), d.clone()],
    );
    let folder = ProjectFolder::new(root.join("Many"));
    project.write(&folder, &NoBookmarks).unwrap();
    // The first, the third and the last go missing; only the second stays.
    for url in [&a, &c, &d] {
        std::fs::remove_file(url).unwrap();
    }

    let loaded = open(&folder, &NoBookmarks).unwrap();
    loaded.write(&folder, &NoBookmarks).unwrap();
    for url in [&a, &c, &d] {
        std::fs::copy(&b, url).unwrap();
    }

    let restored = open(&folder, &NoBookmarks).unwrap();
    assert_eq!(urls_in(&restored, FrameGroup::Darks), vec![a, b, c, d]);
}

#[test]
fn finds_a_moved_file_through_its_bookmark() {
    let root = TempDir::new();
    let dark = write_typed_frame(root.path(), "dark.fits", FrameType::Dark);
    let mut project = FrameProject::new("Moved");
    add_frames(&mut project.session, std::slice::from_ref(&dark));
    let folder = ProjectFolder::new(root.join("Moved"));
    project.write(&folder, &FakeBookmarks::default()).unwrap();

    let new_home = root.join("archive");
    std::fs::create_dir_all(&new_home).unwrap();
    let moved = new_home.join("dark-renamed.fits");
    std::fs::rename(&dark, &moved).unwrap();

    // Without a bookmark the old path leads nowhere; with it the frame is found at its new place.
    assert_eq!(
        open(&folder, &NoBookmarks)
            .unwrap()
            .missing
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![dark.clone()]
    );
    let bookmarks = FakeBookmarks {
        moved: BTreeMap::from([(dark.to_string_lossy().into_owned(), moved.clone())]),
    };
    let loaded = open(&folder, &bookmarks).unwrap();
    assert!(loaded.missing.is_empty());
    assert_eq!(urls_in(&loaded, FrameGroup::Darks), vec![moved]);
}

#[test]
fn rejects_files_of_a_newer_version_and_garbage() {
    assert_eq!(
        decode(r#"{"version": 99, "name": "Future", "frames": []}"#).err(),
        Some(FrameProjectFileError::UnsupportedVersion(99))
    );
    assert_eq!(
        decode("not json").err(),
        Some(FrameProjectFileError::Unreadable)
    );
}

#[test]
fn create_makes_manifest_and_subfolders() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.join("Orion"));

    let created = FrameProject::create(&folder, "Orion", &NoBookmarks).unwrap();

    assert_eq!(created.name, "Orion");
    assert!(created.entries().is_empty());
    assert!(folder.manifest_url().exists());
    for subfolder in [
        folder.cache_url(),
        folder.masters_url(),
        folder.results_url(),
        folder.export_url(),
        folder.logs_url(),
    ] {
        assert!(subfolder.is_dir(), "{subfolder:?}");
    }
    assert_eq!(open(&folder, &NoBookmarks).unwrap().name, "Orion");

    // A second create would overwrite the first project.
    assert_eq!(
        FrameProject::create(&folder, "Again", &NoBookmarks).err(),
        Some(FrameProjectFileError::FolderAlreadyHoldsProject)
    );
}

#[test]
fn opening_pulls_in_missing_subfolders() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.join("Repair"));
    FrameProject::create(&folder, "Repair", &NoBookmarks).unwrap();
    for subfolder in [folder.masters_url(), folder.export_url(), folder.logs_url()] {
        std::fs::remove_dir_all(subfolder).unwrap();
    }

    open(&folder, &NoBookmarks).unwrap();

    assert!(
        folder.masters_url().exists() && folder.export_url().exists() && folder.logs_url().exists()
    );
}

#[test]
fn a_folder_with_an_unreadable_manifest_is_refused_and_stays_untouched() {
    let root = TempDir::new();
    let garbage = ProjectFolder::new(root.join("Garbage"));
    std::fs::create_dir_all(&garbage.url).unwrap();
    std::fs::write(garbage.manifest_url(), b"not json").unwrap();
    // A directory where the manifest should be exists, but cannot be read as a file.
    let directory = ProjectFolder::new(root.join("Directory"));
    std::fs::create_dir_all(directory.manifest_url()).unwrap();

    for folder in [garbage, directory] {
        assert_eq!(
            open(&folder, &NoBookmarks).err(),
            Some(FrameProjectFileError::Unreadable)
        );
        // Refusing a folder must not fill it with subfolders.
        for subfolder in [
            folder.cache_url(),
            folder.masters_url(),
            folder.results_url(),
            folder.export_url(),
        ] {
            assert!(!subfolder.exists());
        }
    }
}

#[test]
fn rejects_a_folder_without_a_manifest_or_with_a_newer_one() {
    let root = TempDir::new();
    let empty = ProjectFolder::new(root.join("Empty"));
    std::fs::create_dir_all(&empty.url).unwrap();
    assert_eq!(
        open(&empty, &NoBookmarks).err(),
        Some(FrameProjectFileError::NotAProjectFolder)
    );
    // Looking at a folder must not turn it into a project.
    assert!(!empty.cache_url().exists());

    let future = ProjectFolder::new(root.join("Future"));
    std::fs::create_dir_all(&future.url).unwrap();
    std::fs::write(
        future.manifest_url(),
        br#"{"version": 99, "name": "Future", "frames": []}"#,
    )
    .unwrap();
    assert_eq!(
        open(&future, &NoBookmarks).err(),
        Some(FrameProjectFileError::UnsupportedVersion(99))
    );
}

// MARK: Everything else the manifest carries

#[test]
fn sessions_choices_overrides_and_zone_survive_a_round_trip() {
    let root = TempDir::new();
    let light = write_typed_frame(root.path(), "l.fits", FrameType::Light);
    let flat = write_typed_frame(root.path(), "f.fits", FrameType::Flat);
    let dark = write_typed_frame(root.path(), "d.fits", FrameType::Dark);
    let mut project = FrameProject::new("Everything");
    project.time_zone = Zone::from_identifier("America/Chicago").unwrap();
    add_frames(
        &mut project.session,
        &[light.clone(), flat.clone(), dark.clone()],
    );
    project.capture_sessions = vec![
        CaptureSession {
            name: Some("Haze".into()),
            is_excluded: true,
            notes: Some("after 02:00".into()),
            ..CaptureSession::new("night-2026-04-20")
        },
        CaptureSession::new("manual-1"),
    ];
    project
        .capture_scopes
        .insert(light.clone(), CaptureScope::session("night-2026-04-20"));
    project.capture_scopes.insert(
        flat.clone(),
        CaptureScope::new(["manual-1".to_string(), "night-2026-04-20".to_string()].into()),
    );
    project
        .capture_scopes
        .insert(dark.clone(), CaptureScope::all());
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Flat, Some("L"), Some("night-2026-04-20")),
        MasterChoice::Accepted("lib-flat".into()),
    );
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Bias, None, None),
        MasterChoice::Declined,
    );
    project
        .flat_overrides
        .insert(FlatOverrideKey::new("night-2026-04-20", Some(" Ha ")));
    project.stack_settings = ProjectStackSettings {
        bayer_override: Some(BayerPattern::Gbrg),
        reference: Some(light.clone()),
        low_sigma: 2.5,
        high_sigma: 0.1,
        normalizes: false,
        makes_rejection_map: true,
        corrects_cosmetics: false,
        adds_masters_to_library: true,
        mirrors_results: false,
        mosaic: true,
        saves_disk_space: true,
    };
    project.export_overlay = serde_json::json!({"enabled": true, "overlay": {"blocks": []}});
    project.variants = vec![StackVariant::from_parts(
        Uuid::parse("6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A60").unwrap(),
        "Without flats",
        true,
        [],
        None,
    )];

    let data = project.encoded(&NoBookmarks).unwrap();
    let loaded = FrameProject::decode(&data, &NoBookmarks, &utc()).unwrap();

    assert_eq!(loaded.time_zone.identifier(), "America/Chicago");
    assert_eq!(loaded.capture_sessions, project.capture_sessions);
    assert_eq!(loaded.master_choices, project.master_choices);
    assert_eq!(loaded.flat_overrides, project.flat_overrides);
    assert_eq!(loaded.stack_settings, project.stack_settings);
    assert_eq!(loaded.export_overlay, project.export_overlay);
    assert_eq!(loaded.variants, project.variants);
    // The scope of a light is its one session; flats and darks keep sets and "all" (which is no entry in the project).
    assert_eq!(
        loaded.capture_scopes.get(&light),
        Some(&CaptureScope::session("night-2026-04-20"))
    );
    assert_eq!(
        loaded.capture_scopes.get(&flat),
        project.capture_scopes.get(&flat)
    );
    assert_eq!(loaded.capture_scopes.get(&dark), None);
    // Writing what was read gives the same bytes.
    // (An "all" assignment of a dark is the default, so loading drops it; from then on the bytes are stable.)
    let again = loaded.encoded(&NoBookmarks).unwrap();
    let reloaded = FrameProject::decode(&again, &NoBookmarks, &utc()).unwrap();
    assert_eq!(reloaded.encoded(&NoBookmarks).unwrap(), again);

    let json: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(json["timeZone"], "America/Chicago");
    let by_path = |path: &PathBuf| {
        frames_of(&json)
            .iter()
            .find(|frame| frame["path"] == path.to_string_lossy().as_ref())
            .unwrap()
            .clone()
    };
    assert_eq!(by_path(&light)["session"], "night-2026-04-20");
    assert_eq!(
        by_path(&flat)["sessions"],
        serde_json::json!(["manual-1", "night-2026-04-20"])
    );
    assert!(by_path(&flat).get("session").is_none());
    assert_eq!(by_path(&dark)["session"], "all");
    assert_eq!(json["flatOverrides"][0]["filter"], "ha");
    assert_eq!(json["flatOverrides"][0]["source"], "none");
    assert_eq!(json["sessions"][0]["excluded"], true);
    assert!(json["sessions"][1].get("excluded").is_none());
    let declined = json["masterChoices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["kind"] == "bias")
        .unwrap();
    assert!(declined.get("master").is_none() && declined.get("set").is_none());
}

#[test]
fn the_text_is_written_like_swift_writes_it() {
    let mut project = FrameProject::new("Plain");
    project.time_zone = Zone::utc();
    let text = String::from_utf8(project.encoded(&NoBookmarks).unwrap()).unwrap();
    assert_eq!(
        text,
        "{\n  \"frames\" : [\n\n  ],\n  \"name\" : \"Plain\",\n  \"timeZone\" : \"UTC\",\n  \"version\" : 1\n}"
    );
}

#[test]
fn a_bookmark_that_is_no_base64_makes_the_manifest_unreadable_and_an_unknown_group_too() {
    assert_eq!(
        decode(r#"{"version": 1, "name": "x", "frames": [{"path": "/a.fits", "group": "lights", "bookmark": "!!"}]}"#).err(),
        Some(FrameProjectFileError::Unreadable)
    );
    assert_eq!(
        decode(r#"{"version": 1, "name": "x", "frames": [{"path": "/a.fits", "group": "stars"}]}"#)
            .err(),
        Some(FrameProjectFileError::Unreadable)
    );
}

#[test]
fn an_unknown_master_kind_and_a_second_tile_or_variant_with_the_same_id_are_dropped() {
    let manifest = r#"{"version": 1, "name": "x", "frames": [],
        "masterChoices": [{"kind": "light", "set": "1"}, {"kind": "dark", "set": "60", "master": "m1"}],
        "tiles": [{"id": "t", "number": 2, "ra": 1, "dec": 2}, {"id": "t", "number": 1, "ra": 3, "dec": 4}],
        "variants": [{"id": "6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A60", "name": "A"}, {"id": "6f2b7c9e-4a55-4b0e-9e9b-5d1d3c4b5a60", "name": "B"}, {"id": "nope", "name": "C"}]}"#;

    let loaded = decode(manifest).unwrap();

    assert_eq!(loaded.master_choices.len(), 1);
    assert_eq!(
        loaded
            .master_choices
            .get(&MasterSlot::new(MasterKind::Dark, Some("60"), None)),
        Some(&MasterChoice::Accepted("m1".into()))
    );
    assert_eq!(loaded.tiles.len(), 1);
    assert_eq!(loaded.tiles[0].number, 2);
    assert_eq!(loaded.variants.len(), 1);
    assert_eq!(loaded.variants[0].name, "A");
}

#[test]
fn the_stored_zone_wins_over_the_given_one_and_an_unknown_zone_does_not() {
    let stored =
        decode(r#"{"version": 1, "name": "x", "frames": [], "timeZone": "Europe/Berlin"}"#)
            .unwrap();
    assert_eq!(stored.time_zone.identifier(), "Europe/Berlin");
    let unknown = FrameProject::decode(
        br#"{"version": 1, "name": "x", "frames": [], "timeZone": "Mars/Olympus"}"#,
        &NoBookmarks,
        &Zone::from_identifier("Asia/Tokyo").unwrap(),
    )
    .unwrap();
    assert_eq!(unknown.time_zone.identifier(), "Asia/Tokyo");
}

#[test]
fn the_light_count_of_a_manifest_needs_no_frame_file() {
    let manifest = br#"{"version": 1, "name": "x", "frames": [
        {"path": "/a.fits", "group": "lights"}, {"path": "/b.fits", "group": "lights", "excluded": true},
        {"path": "/c.fits", "group": "darks"}, {"path": "/d.fits", "group": "lights"}]}"#;
    assert_eq!(
        FrameProject::stacked_light_count_in_manifest(manifest),
        Some(2)
    );
    assert_eq!(
        FrameProject::stacked_light_count_in_manifest(
            br#"{"version": 2, "name": "x", "frames": []}"#
        ),
        None
    );
    assert_eq!(FrameProject::stacked_light_count_in_manifest(b"nope"), None);
}

#[test]
fn error_messages_are_the_english_texts_of_the_app() {
    assert_eq!(
        FrameProjectFileError::UnsupportedVersion(99).to_string(),
        "This project was saved by a newer version of Siderea Stack (file format 99). Update Siderea Stack to open it."
    );
    assert!(
        FrameProjectFileError::Unreadable
            .to_string()
            .starts_with("This folder's project.siderea is not a valid Siderea Stack project")
    );
    assert!(
        FrameProjectFileError::NotAProjectFolder
            .to_string()
            .ends_with("the one that contains project.siderea.")
    );
    assert!(
        FrameProjectFileError::FolderAlreadyHoldsProject
            .to_string()
            .ends_with("or open that project instead.")
    );
}

// MARK: ProjectStackSettingsTests

fn chosen() -> ProjectStackSettings {
    ProjectStackSettings {
        bayer_override: Some(BayerPattern::Gbrg),
        reference: Some(PathBuf::from("/data/M31/light-007.fits")),
        low_sigma: 2.5,
        high_sigma: 3.5,
        normalizes: false,
        makes_rejection_map: true,
        corrects_cosmetics: false,
        adds_masters_to_library: true,
        ..ProjectStackSettings::default()
    }
}

fn round_trip(project: &FrameProject) -> FrameProject {
    FrameProject::decode(
        &project.encoded(&NoBookmarks).unwrap(),
        &NoBookmarks,
        &utc(),
    )
    .unwrap()
}

#[test]
fn settings_come_back_when_the_project_opens_again() {
    let mut project = FrameProject::new("M31");
    project.stack_settings = chosen();
    assert_eq!(round_trip(&project).stack_settings, chosen());
}

#[test]
fn the_disk_space_switch_is_saved_with_the_project() {
    let mut project = FrameProject::new("M31");
    project.stack_settings = ProjectStackSettings {
        saves_disk_space: true,
        ..ProjectStackSettings::default()
    };
    assert!(round_trip(&project).stack_settings.saves_disk_space);
    // Off by default, also for a manifest that does not name it.
    assert!(!ProjectStackSettings::default().saves_disk_space);
}

#[test]
fn the_mirror_switch_is_saved_with_the_project() {
    let mut project = FrameProject::new("M31");
    project.stack_settings = ProjectStackSettings {
        mirrors_results: false,
        ..ProjectStackSettings::default()
    };
    assert!(!round_trip(&project).stack_settings.mirrors_results);
    // Older manifests have no entry for it: the results are mirrored.
    assert!(ProjectStackSettings::default().mirrors_results);
}

#[test]
fn a_manifest_from_before_the_field_loads_with_defaults() {
    let loaded = decode(r#"{"version":1,"name":"Old","frames":[]}"#).unwrap();
    assert_eq!(loaded.stack_settings, ProjectStackSettings::default());
}

#[test]
fn a_partial_entry_keeps_the_defaults_for_the_rest() {
    let loaded = decode(r#"{"version":1,"name":"P","frames":[],"stackSettings":{"normalizes":false,"bayerOverride":"nonsense"}}"#).unwrap();
    assert_eq!(
        loaded.stack_settings,
        ProjectStackSettings {
            normalizes: false,
            ..ProjectStackSettings::default()
        }
    );
}

#[test]
fn default_settings_are_not_written_so_older_versions_still_read_the_file() {
    let json: Value =
        serde_json::from_slice(&FrameProject::new("Plain").encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(json.get("stackSettings").is_none());
}

#[test]
fn sigma_values_are_written_in_their_shortest_form() {
    let mut project = FrameProject::new("Sigma");
    project.stack_settings.low_sigma = 0.1;
    let text = String::from_utf8(project.encoded(&NoBookmarks).unwrap()).unwrap();
    assert!(text.contains("\"lowSigma\" : 0.1,"), "{text}");
    assert!(text.contains("\"highSigma\" : 3,"), "{text}");
    assert_eq!(round_trip(&project).stack_settings.low_sigma, 0.1);
}
