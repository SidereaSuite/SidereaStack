//! Swift: `FrameReportChoiceTests`, `FrameReportFileTests` and `aDamagedSidecarIsAnErrorAndNotAMissingReport` (SIDEREA-112): the record
//! of what went into a result lies next to it in the `results` folder, is saved and read through `ProjectResults`, and goes when the
//! result does. `aReportThatOutlivedItsResult...` is in `results_save.rs`.

mod common;
mod report_support;
mod results_support;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use common::TempDir;
use report_support::{fixture, record};
use results_support::image;
use stack_stacking::project_results::{ProjectResults, ResultFile, ResultName};
use stack_stacking::report::FrameReportError;

/// 2027-01-15 08:00:00 UTC.
const MOMENT: i64 = 1_800_000_000;

fn name() -> ResultName<'static> {
    ResultName {
        project_name: "M31",
        ..ResultName::default()
    }
}

fn file(name: &str, age: u64) -> ResultFile {
    ResultFile {
        path: PathBuf::from(format!("/project/results/{name}.fits")),
        modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 - age),
        size: 1,
    }
}

#[test]
fn the_active_images_result_is_offered_when_it_has_a_report() {
    let newest = file("new", 0);
    let older = file("old", 100);
    let none = file("none", 200);
    // Newest first, as `files()` lists them.
    let files = vec![newest.clone(), older.clone(), none.clone()];
    let reported: BTreeSet<PathBuf> = [newest.path.clone(), older.path.clone()].into();

    assert_eq!(
        ProjectResults::report_candidate(&files, &reported, Some(&older.path)),
        Some(older.clone())
    );
    // Without a report the active image's result is no choice: the newest one with a report is.
    assert_eq!(
        ProjectResults::report_candidate(&files, &reported, Some(&none.path)),
        Some(newest.clone())
    );
    assert_eq!(
        ProjectResults::report_candidate(&files, &reported, None),
        Some(newest)
    );
    assert_eq!(
        ProjectResults::report_candidate(&files, &BTreeSet::new(), Some(&older.path)),
        None
    );
    assert_eq!(
        ProjectResults::report_candidate(&[], &BTreeSet::new(), None),
        None
    );
}

#[test]
fn a_path_with_a_parent_segment_still_finds_the_result_it_names() {
    let newest = file("new", 0);
    let older = file("old", 100);
    let files = vec![newest.clone(), older.clone()];
    let reported: BTreeSet<PathBuf> = [newest.path.clone(), older.path.clone()].into();

    let written_differently = PathBuf::from("/project/elsewhere/../results/old.fits");

    assert_eq!(
        ProjectResults::report_candidate(&files, &reported, Some(&written_differently)),
        Some(older)
    );
}

#[test]
fn the_record_lives_next_to_the_result_and_goes_when_the_result_does() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let saved = results.save(&image(0.5), &name(), MOMENT).unwrap();
    let made = record(&fixture());

    assert!(!results.has_report(&saved));
    assert_eq!(results.report(&saved).unwrap(), None);
    results.save_report(&made, &saved).unwrap();

    assert_eq!(
        ProjectResults::report_path(&saved.path)
            .file_name()
            .unwrap()
            .to_string_lossy(),
        format!("{}.frames.json", saved.name())
    );
    assert!(results.has_report(&saved));
    assert_eq!(results.report(&saved).unwrap(), Some(made));
    // The sidecar is no result.
    let listed: Vec<PathBuf> = results.files().into_iter().map(|file| file.path).collect();
    assert_eq!(listed, std::slice::from_ref(&saved.path));

    results.delete(&saved).unwrap();

    assert!(!ProjectResults::report_path(&saved.path).exists());
    assert!(!saved.path.exists());
}

#[test]
fn saving_a_record_again_replaces_it_and_leaves_no_temporary_file_behind() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let saved = results.save(&image(0.5), &name(), MOMENT).unwrap();
    let first = record(&fixture());
    let mut second = first.clone();
    second.project_name = "Another".to_string();

    results.save_report(&first, &saved).unwrap();
    results.save_report(&second, &saved).unwrap();

    assert_eq!(results.report(&saved).unwrap(), Some(second));
    let names: Vec<String> = std::fs::read_dir(&results.url)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn a_damaged_sidecar_is_an_error_and_not_a_missing_report() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let saved = results.save(&image(0.5), &name(), MOMENT).unwrap();
    std::fs::write(
        ProjectResults::report_path(&saved.path),
        "{\"version\": 1, \"files\": [",
    )
    .unwrap();

    assert!(results.has_report(&saved));
    assert!(matches!(
        results.report(&saved),
        Err(FrameReportError::Damaged(_))
    ));
}
