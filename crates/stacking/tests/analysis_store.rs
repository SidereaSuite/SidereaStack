//! Swift: `FrameAnalysisStoreTests` (SIDEREA-254), plus a record written exactly as the Swift app writes it.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use common::TempDir;
use stack_core::BayerPattern;
use stack_stacking::{
    AnalysisStamp, FrameAnalysis, FrameAnalysisOutcome, FrameAnalysisStore, FrameMeasurement,
    FrameMetrics, StarMark,
};

fn measurement() -> FrameMeasurement {
    FrameMeasurement {
        metrics: FrameMetrics {
            stars: 412,
            fwhm: Some(2.8),
            background: 0.07,
            roundness: Some(1.1),
            signal: Some(5400.0),
        },
        stars: vec![StarMark {
            x: 10.5,
            y: 20.25,
            fwhm: 2.7,
            elongation: 1.05,
        }],
    }
}

fn measured() -> FrameAnalysisOutcome {
    FrameAnalysisOutcome::Measured(measurement())
}

/// A project folder with a light file and a store in its `cache/analysis`.
fn fixture() -> (TempDir, PathBuf, FrameAnalysisStore) {
    let root = TempDir::new();
    let light = root.join("light.fits");
    fs::write(&light, [0u8; 4]).expect("a light file");
    let store = FrameAnalysisStore::new(root.join("cache/analysis"));
    (root, light, store)
}

fn record_file(store: &FrameAnalysisStore, light: &Path) -> PathBuf {
    store.folder.join(FrameAnalysisStore::file_name(light))
}

#[test]
fn a_saved_measurement_is_read_back() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();

    assert_eq!(store.outcome(&light, None), Some(measured()));
    assert_eq!(
        store.outcomes(std::slice::from_ref(&light), None),
        [(light.clone(), measured())].into_iter().collect()
    );
}

#[test]
fn many_lights_are_read_together_and_each_keeps_its_own_outcome() {
    // A regression pin for the parallel read: every result must land on its own light.
    let (root, _, store) = fixture();
    let metrics = |index: usize| FrameMeasurement {
        metrics: FrameMetrics {
            stars: index,
            fwhm: Some(2.0),
            background: 0.1,
            roundness: Some(1.0),
            signal: Some(1.0),
        },
        stars: vec![],
    };
    let mut lights = Vec::new();
    for index in 0..80 {
        let light = root.join(&format!("light-{index}.fits"));
        fs::write(&light, vec![0u8; 4 + index]).unwrap();
        lights.push(light.clone());
        match index % 3 {
            0 => store
                .save(
                    &FrameAnalysisOutcome::Measured(metrics(index)),
                    &light,
                    None,
                )
                .unwrap(),
            1 => store
                .save(
                    &FrameAnalysisOutcome::Failed(format!("failure {index}")),
                    &light,
                    None,
                )
                .unwrap(),
            _ => {}
        }
    }

    let found = store.outcomes(&lights, None);

    assert_eq!(found.len(), 54);
    for (index, light) in lights.iter().enumerate() {
        match index % 3 {
            0 => assert_eq!(
                found.get(light),
                Some(&FrameAnalysisOutcome::Measured(metrics(index)))
            ),
            1 => assert_eq!(
                found.get(light),
                Some(&FrameAnalysisOutcome::Failed(format!("failure {index}")))
            ),
            _ => assert_eq!(found.get(light), None),
        }
    }
}

#[test]
fn no_lights_read_as_no_outcomes() {
    let (_root, _, store) = fixture();
    assert!(store.outcomes(&[], None).is_empty());
    assert!(store.lights_with_record(&[]).is_empty());
}

#[test]
fn a_light_listed_twice_keeps_its_one_outcome() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();

    assert_eq!(
        store.outcomes(&[light.clone(), light.clone()], None),
        [(light, measured())].into_iter().collect()
    );
}

#[test]
fn the_lights_with_a_record_are_known_without_reading_it() {
    let (root, light, store) = fixture();
    let failed = root.join("failed.fits");
    let unmeasured = root.join("unmeasured.fits");
    for path in [&failed, &unmeasured] {
        fs::write(path, [0u8; 4]).unwrap();
    }
    store.save(&measured(), &light, None).unwrap();
    store
        .save(
            &FrameAnalysisOutcome::Failed("unreadable".into()),
            &failed,
            None,
        )
        .unwrap();

    let known =
        store.lights_with_record(&[light.clone(), failed.clone(), unmeasured, light.clone()]);
    assert_eq!(known, [light, failed].into_iter().collect());
}

#[test]
fn a_failure_is_stored_so_it_is_not_retried_on_open() {
    let (_root, light, store) = fixture();
    store
        .save(
            &FrameAnalysisOutcome::Failed("unreadable".into()),
            &light,
            None,
        )
        .unwrap();
    assert_eq!(
        store.outcome(&light, None),
        Some(FrameAnalysisOutcome::Failed("unreadable".into()))
    );
}

#[test]
fn a_changed_file_is_not_reused() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();

    fs::write(&light, [1u8; 10]).unwrap();

    assert_eq!(store.outcome(&light, None), None);
    assert!(
        store
            .outcomes(std::slice::from_ref(&light), None)
            .is_empty()
    );
}

#[test]
fn a_record_of_another_version_is_ignored() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();
    let record = record_file(&store, &light);
    let text = fs::read_to_string(&record).unwrap();
    let current = format!("\"version\":{}", FrameAnalysis::VERSION);
    assert!(text.contains(&current));
    fs::write(&record, text.replace(&current, "\"version\":0")).unwrap();

    assert_eq!(store.outcome(&light, None), None);
}

#[test]
fn a_record_of_the_first_version_is_ignored() {
    // Version 1 measured a mono frame without BAYERPAT as it was, whatever the stack's Bayer override said.
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();
    let record = record_file(&store, &light);
    let text = fs::read_to_string(&record).unwrap();
    let current = format!("\"version\":{}", FrameAnalysis::VERSION);
    fs::write(&record, text.replace(&current, "\"version\":1")).unwrap();

    assert_eq!(store.outcome(&light, None), None);
    const { assert!(FrameAnalysis::VERSION > 1) };
}

#[test]
fn a_measurement_is_only_read_back_for_the_override_it_was_made_with() {
    let (_root, light, store) = fixture();
    store
        .save(&measured(), &light, Some(BayerPattern::Rggb))
        .unwrap();

    assert_eq!(
        store.outcome(&light, Some(BayerPattern::Rggb)),
        Some(measured())
    );
    assert_eq!(store.outcome(&light, None), None);
    assert_eq!(store.outcome(&light, Some(BayerPattern::Bggr)), None);
    assert_eq!(
        store
            .outcomes(std::slice::from_ref(&light), Some(BayerPattern::Rggb))
            .len(),
        1
    );
    assert!(
        store
            .outcomes(std::slice::from_ref(&light), None)
            .is_empty()
    );
}

#[test]
fn a_measurement_without_an_override_is_not_read_back_for_one() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();

    assert_eq!(store.outcome(&light, None), Some(measured()));
    assert_eq!(store.outcome(&light, Some(BayerPattern::Rggb)), None);
}

#[test]
fn a_missing_file_has_no_outcome() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();

    fs::remove_file(&light).unwrap();

    assert_eq!(store.outcome(&light, None), None);
}

#[test]
fn a_corrupt_record_has_no_outcome() {
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();
    fs::write(record_file(&store, &light), "not json").unwrap();

    assert_eq!(store.outcome(&light, None), None);
}

#[test]
fn a_record_of_another_path_is_ignored() {
    // Two paths with the same file name hash (a collision) must not read each other's record.
    let (root, light, store) = fixture();
    let other = root.join("other.fits");
    fs::write(&other, [0u8; 4]).unwrap();
    store.save(&measured(), &light, None).unwrap();
    fs::copy(record_file(&store, &light), record_file(&store, &other)).unwrap();

    assert_eq!(store.outcome(&other, None), None);
    assert_eq!(store.outcome(&light, None), Some(measured()));
}

#[test]
fn file_names_are_stable_hex_of_the_path() {
    let name = FrameAnalysisStore::file_name(Path::new("/a/b.fits"));
    assert_eq!(name, FrameAnalysisStore::file_name(Path::new("/a/b.fits")));
    assert_eq!(name.len(), 21);
    assert!(name.ends_with(".json"));
    assert!(
        name[..16]
            .chars()
            .all(|letter| "0123456789abcdef".contains(letter))
    );
    assert_ne!(name, FrameAnalysisStore::file_name(Path::new("/a/c.fits")));
    // FNV-1a 64 of "abc"; a fixed value pins the hash across runs and platforms.
    assert_eq!(FrameAnalysisStore::fnv1a64(b"abc"), 0xe71f_a219_0541_574b);
}

#[test]
fn the_project_folder_opens_the_store_in_its_cache() {
    let project = stack_stacking::ProjectFolder::new("/tmp/p");
    let store = project.analysis();
    assert_eq!(store.folder.file_name().unwrap(), "analysis");
    assert!(store.folder.starts_with(project.cache_url()));
}

#[test]
fn a_record_is_written_in_the_form_the_swift_app_writes() {
    // Swift writes sorted keys, no whitespace, `/` as `\/` (the store's encoder has no `.withoutEscapingSlashes`), `modified` as
    // seconds since 2001-01-01 and Floats as their shortest text.
    let (_root, light, store) = fixture();
    store.save(&measured(), &light, None).unwrap();
    let text = fs::read_to_string(record_file(&store, &light)).unwrap();
    let stamp = AnalysisStamp::of(&light);
    let expected = format!(
        "{{\"measurement\":{{\"metrics\":{{\"background\":0.07,\"fwhm\":2.8,\"roundness\":1.1,\"signal\":5400,\"stars\":412}},\
         \"stars\":[{{\"elongation\":1.05,\"fwhm\":2.7,\"x\":10.5,\"y\":20.25}}]}},\
         \"stamp\":{{\"modified\":{},\"path\":{},\"size\":4}},\"version\":2}}",
        number_text(stamp.modified),
        serde_json::to_string(&light.to_string_lossy())
            .unwrap()
            .replace('/', "\\/"),
    );
    assert_eq!(text, expected);
}

fn number_text(value: f64) -> String {
    serde_json::to_string(&value).unwrap()
}

/// A path as the text of a JSON string the way Swift writes it: escaped (a Windows path holds backslashes), slashes as `\/`.
fn swift_path_text(path: &Path) -> String {
    serde_json::to_string(&path.to_string_lossy())
        .unwrap()
        .trim_matches('"')
        .replace('/', "\\/")
}

#[test]
fn a_record_as_the_swift_app_wrote_it_is_read() {
    // The text is what `JSONEncoder` with sorted keys writes for a light of 4 bytes modified 800 000 000.5 s after 2001-01-01; the
    // light's modification time is set to that moment, so the stamp matches.
    let (root, light, store) = fixture();
    let file = fs::File::options().write(true).open(&light).unwrap();
    let unix = 800_000_000.5 + 978_307_200.0;
    file.set_modified(UNIX_EPOCH + Duration::from_secs_f64(unix))
        .unwrap();
    drop(file);
    let path = swift_path_text(&light);
    let text = format!(
        "{{\"bayerOverride\":\"rggb\",\"measurement\":{{\"metrics\":{{\"background\":0.07,\"fwhm\":2.8,\"roundness\":1.1,\"signal\":5400,\"stars\":412}},\
         \"stars\":[{{\"elongation\":1.05,\"fwhm\":2.7,\"x\":10.5,\"y\":20.25}}]}},\
         \"stamp\":{{\"modified\":800000000.5,\"path\":\"{path}\",\"size\":4}},\"version\":2}}"
    );
    fs::create_dir_all(&store.folder).unwrap();
    fs::write(record_file(&store, &light), text).unwrap();

    assert_eq!(
        store.outcome(&light, Some(BayerPattern::Rggb)),
        Some(measured())
    );
    assert_eq!(store.outcome(&light, None), None);

    // A failure record of Swift, without a measurement and without an override.
    let failed = root.join("failed.fits");
    fs::write(&failed, [0u8; 4]).unwrap();
    let file = fs::File::options().write(true).open(&failed).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs_f64(unix))
        .unwrap();
    drop(file);
    let path = swift_path_text(&failed);
    let text = format!(
        "{{\"failure\":\"The file could not be read.\",\"stamp\":{{\"modified\":800000000.5,\"path\":\"{path}\",\"size\":4}},\"version\":2}}"
    );
    fs::write(record_file(&store, &failed), text).unwrap();
    assert_eq!(
        store.outcome(&failed, None),
        Some(FrameAnalysisOutcome::Failed(
            "The file could not be read.".into()
        ))
    );
}
