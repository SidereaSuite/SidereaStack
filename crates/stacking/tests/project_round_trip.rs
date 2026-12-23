//! A project with a bit of everything the manifest carries, and a master library, written by this crate and read back by it
//! (SIDEREA-246). Once these files were also opened by the Swift core; the Swift side is gone (SIDEREA-260), the committed
//! reference data covers that direction.

mod common;
mod masters_support;

use std::collections::BTreeSet;

use common::project_view::{CaseRoot, compare_views, library_view, manifest_view};
use common::{FrameSpec, add_frames, write_frame};
use serde_json::json;
use stack_core::{BayerPattern, SkyCoordinate};
use stack_stacking::stack_variant::{StackVariant, Uuid};
use stack_stacking::time::{TextStyle, Zone};
use stack_stacking::{
    CaptureScope, CaptureSession, FlatOverrideKey, FrameGroup, FrameProject, MasterChoice,
    MasterKind, MasterLibrary, MasterSlot, MasterValidity, MissingFrame, MosaicTile, NoBookmarks,
    ProjectFolder, ProjectStackSettings,
};

/// A master library of a bias, a dark, two flats (one with a validity set by hand, one from camera RAW frames) and a master of the
/// project's own kind of names, written below `dir/masters` by this crate. Returns the library.
fn build_library(dir: &std::path::Path) -> MasterLibrary {
    let folder = dir.join("masters");
    let scratch = dir.join("master-sources");
    let library = MasterLibrary::new(&folder);
    let bias = masters_support::MasterFile::bias()
        .exposure(None)
        .temperature(None)
        .date_obs("2026-04-19T09:30:00")
        .cards(&[("INSTRUME", "'ASI294'"), ("STACKCNT", "50")])
        .write(&scratch, "bias.fits");
    let dark = masters_support::MasterFile::dark()
        .date_obs("2026-04-19T10:00:00")
        .cards(&[("INSTRUME", "'ASI294'"), ("STACKCNT", "30")])
        .write(&scratch, "dark.fits");
    let flat = masters_support::MasterFile::flat()
        .exposure(Some(2.0))
        .temperature(None)
        .date_obs("2026-04-20T17:00:00")
        .cards(&[("INSTRUME", "'ASI294'"), ("STACKCNT", "20")])
        .write(&scratch, "flat.fits");
    let raw_flat = masters_support::MasterFile::flat()
        .exposure(Some(1.0))
        .gain(None)
        .temperature(None)
        .filter(Some("Ha"))
        .date_obs("2026-04-22T19:30:00")
        .cards(&[("INSTRUME", "'Canon'"), ("TIMESYS", "'LOCAL'")])
        .write(&scratch, "raw-flat.fits");
    library.add(&bias, Some("Bias")).expect("a bias");
    library.add(&dark, Some("Dark 120 s")).expect("a dark");
    let flat = library.add(&flat, Some("Flat L")).expect("a flat");
    library
        .add(&raw_flat, None)
        .expect("a flat from RAW frames");
    library
        .set_validity(
            &flat.id,
            Some(MasterValidity::new(Some("2026-04-20"), Some("2026-04-23"))),
        )
        .expect("a validity");
    let _ = std::fs::remove_dir_all(&scratch);
    library
}

/// A project with a bit of everything the manifest carries, its frames written below `dir/frames`.
fn build_project(dir: &std::path::Path) -> FrameProject {
    let frames = dir.join("frames");
    let light = |name: &str, exposure: f64, date: &str| {
        write_frame(
            &frames,
            name,
            &FrameSpec::light()
                .exposure(exposure)
                .filter("L")
                .date_obs(date)
                .bayer(BayerPattern::Rggb)
                .gain(100.0),
        )
    };
    let light1 = light("light1.fits", 180.0, "2026-04-20T22:15:03");
    let light2 = light("light2.fits", 180.0, "2026-04-20T22:19:03");
    let light3 = light("light3.fits", 60.0, "2026-04-21T21:00:00");
    let dark = write_frame(
        &frames,
        "dark.fits",
        &FrameSpec::dark()
            .exposure(180.0)
            .gain(100.0)
            .temperature(-10.0),
    );
    let flat = write_frame(
        &frames,
        "flat.fits",
        &FrameSpec::flat()
            .exposure(2.0)
            .filter("L")
            .date_obs("2026-04-20T20:00:00"),
    );
    let bias = write_frame(&frames, "bias.fits", &FrameSpec::bias());

    let mut project = FrameProject::new("Cross check");
    project.time_zone = Zone::from_identifier("Europe/Berlin").unwrap();
    add_frames(
        &mut project.session,
        &[
            light1.clone(),
            light2.clone(),
            light3.clone(),
            dark,
            flat.clone(),
            bias,
        ],
    );
    project.missing = vec![
        MissingFrame {
            bookmark: Some(vec![1, 2, 3]),
            loaded_before: Some(1),
            ..MissingFrame::new(frames.join("gone-light.fits"), FrameGroup::Lights)
        },
        MissingFrame::new(frames.join("gone-dark.fits"), FrameGroup::Darks),
    ];
    project.excluded.insert(light2);
    project.kept.insert(light3.clone());
    project.capture_sessions = vec![
        CaptureSession {
            name: Some("First night".into()),
            notes: Some("clear sky".into()),
            ..CaptureSession::new("night-2026-04-20")
        },
        CaptureSession {
            is_excluded: true,
            ..CaptureSession::new("manual-1")
        },
    ];
    project
        .capture_scopes
        .insert(light3.clone(), CaptureScope::session("night-2026-04-21"));
    project.capture_scopes.insert(
        flat,
        CaptureScope::new(
            [
                "night-2026-04-20".to_string(),
                "night-2026-04-21".to_string(),
            ]
            .into(),
        ),
    );
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Dark, Some("180"), None),
        MasterChoice::Accepted("lib-dark-1".into()),
    );
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Flat, Some("L"), Some("night-2026-04-20")),
        MasterChoice::Declined,
    );
    project.master_choices.insert(
        MasterSlot::new(MasterKind::Bias, None, None),
        MasterChoice::Accepted("project:bias".into()),
    );
    project
        .flat_overrides
        .insert(FlatOverrideKey::new("night-2026-04-21", Some("L")));
    project.stack_settings = ProjectStackSettings {
        bayer_override: Some(BayerPattern::Bggr),
        reference: Some(light3.clone()),
        low_sigma: 2.5,
        high_sigma: 3.5,
        normalizes: false,
        makes_rejection_map: true,
        corrects_cosmetics: true,
        adds_masters_to_library: true,
        mirrors_results: false,
        mosaic: true,
        saves_disk_space: true,
    };
    project.tiles = vec![
        MosaicTile {
            name: Some("Heart".into()),
            last_reference: Some(light3.clone()),
            ..MosaicTile::new("tile-1", 1, SkyCoordinate::new(150.25, 40.5))
        },
        MosaicTile::new("tile-2", 2, SkyCoordinate::new(151.0, -10.0)),
    ];
    project.tile_overrides.insert(light3, "tile-2".into());
    project.variants = vec![StackVariant::from_parts(
        Uuid::parse("6F2B7C9E-4A55-4B0E-9E9B-5D1D3C4B5A60").unwrap(),
        "Without flats",
        true,
        [],
        Some(BTreeSet::from([
            "night-2026-04-21".to_string(),
            "night-2026-04-20".to_string(),
        ])),
    )];
    project
}

/// The project survives Rust's own round trip.
#[test]
fn the_project_survives_a_rust_round_trip() {
    let root = common::TempDir::new();
    let folder = ProjectFolder::new(root.join("project"));
    let project = build_project(root.path());
    project.write(&folder, &NoBookmarks).unwrap();
    let manifest = std::fs::read(folder.manifest_url()).unwrap();
    let reopened = FrameProject::open(&folder, &NoBookmarks, &Zone::utc()).unwrap();
    let case = CaseRoot(root.path());
    let view = manifest_view(&reopened, &manifest, &case);

    assert_eq!(view["name"], "Cross check");
    assert_eq!(view["timeZone"], "Europe/Berlin");
    assert_eq!(view["stackedLightCount"], 3); // light2 is excluded; the missing light counts
    assert_eq!(view["frames"].as_array().unwrap().len(), 8);
    assert_eq!(view["tiles"][0]["name"], "Heart");
    assert_eq!(
        view["variants"][0]["lightSessions"],
        json!(["night-2026-04-20", "night-2026-04-21"])
    );
    // Every path of the view is below the case folder.
    assert!(view["frames"].as_array().unwrap().iter().all(|frame| {
        frame["path"]
            .as_str()
            .unwrap()
            .starts_with("@CASE@/frames/")
    }));
    // Writing what was read changes nothing.
    assert_eq!(reopened.encoded(&NoBookmarks).unwrap(), manifest);
}

#[test]
fn views_compare_numerically_and_name_the_first_difference() {
    assert!(
        compare_views(
            &json!({"a": [1, {"b": 2.0}]}),
            &json!({"a": [1.0, {"b": 2}]}),
            &[]
        )
        .is_ok()
    );
    let error = compare_views(
        &json!({"a": [1, {"b": 2}]}),
        &json!({"a": [1, {"b": 3}]}),
        &[],
    )
    .unwrap_err();
    assert!(error.starts_with("$.a[1].b"), "{error}");
    assert!(compare_views(&json!({"scope": "x"}), &json!({"scope": "y"}), &["scope"]).is_ok());
}

#[test]
fn times_are_written_in_utc_to_the_second() {
    assert_eq!(common::project_view::time_text(0), "1970-01-01T00:00:00Z");
    assert_eq!(
        common::project_view::time_text(1_776_723_303),
        "2026-04-20T22:15:03Z"
    );
}

/// The library reads back with what was written into it.
#[test]
fn the_library_reads_back() {
    let root = common::TempDir::new();
    let library = build_library(root.path());
    let masters = library.masters().unwrap();

    assert_eq!(masters.len(), 4);
    let view = library_view(
        library.folder(),
        &masters,
        &Zone::from_identifier("Europe/Berlin").unwrap(),
        TextStyle::Gb,
    );
    assert_eq!(view["holdsLibrary"], true);
    assert_eq!(view["sections"].as_array().unwrap().len(), 3);
    let flat = masters.iter().find(|entry| entry.name == "Flat L").unwrap();
    assert_eq!(
        flat.validity,
        Some(MasterValidity::new(Some("2026-04-20"), Some("2026-04-23")))
    );
    assert!(masters.iter().any(|entry| entry.uses_camera_clock));
}
