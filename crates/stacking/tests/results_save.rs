//! Swift: `ProjectResultsTests`, plus the part of `StackVariantRunTests` that works on the folder alone (a result's frame report record
//! is a JSON file next to it; `ProjectStackRun` writes it, `project_stack_run.rs` and `pipeline_variant_run.rs` read it back, and
//! `results_report.rs` tests saving and choosing it).

mod common;
mod results_support;

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::path::Path;
use std::time::{Duration, SystemTime};

use common::TempDir;
use results_support::image;
use serde_json::json;
use stack_io::{FitsReader, ImageReader};
use stack_stacking::project_results::{ProjectResults, ResultFile, ResultName};
use stack_stacking::stack_variant::{StackVariantInfo, Uuid};

/// 2027-01-15 08:00:00 UTC.
const MOMENT: i64 = 1_800_000_000;

fn name(project: &str) -> ResultName<'_> {
    ResultName {
        project_name: project,
        ..ResultName::default()
    }
}

fn file_names(results: &ProjectResults) -> Vec<String> {
    results.files().iter().map(ResultFile::file_name).collect()
}

fn set_modified(path: &Path, seconds: u64) {
    OpenOptions::new()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}

#[test]
fn saves_a_stack_losslessly_under_the_project_name_and_time() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let mut stack = image(0.25);
    // Beyond 0...1 and a tiny step: FITS float keeps both as they are.
    stack.pixels_mut()[0] = 1.75;
    stack.pixels_mut()[1] = 0.000123;

    let saved = results.save(&stack, &name("M31: Nacht/2"), MOMENT).unwrap();

    assert_eq!(saved.path.extension().unwrap(), "fits");
    assert_eq!(saved.name(), "M31- Nacht-2-20270115-080000Z");
    assert!(saved.size > 0);
    let read = FitsReader.read(&saved.path).unwrap();
    assert_eq!(read.pixels(), stack.pixels());
    assert_eq!(read.metadata.exposure_time, Some(120.0));
    assert_eq!(
        read.metadata.header_cards.get("NCOMBINE"),
        Some(&"25".to_string())
    );
}

#[test]
fn a_second_stack_in_the_same_second_keeps_the_first() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));

    let first = results.save(&image(0.1), &name("M31"), MOMENT).unwrap();
    let second = results.save(&image(0.2), &name("M31"), MOMENT).unwrap();
    let third = results.save(&image(0.3), &name("M31"), MOMENT).unwrap();

    assert_ne!(first.path, second.path);
    assert_eq!(second.name(), format!("{}-2", first.name()));
    assert_eq!(third.name(), format!("{}-3", first.name()));
    assert_eq!(FitsReader.read(&first.path).unwrap().pixels()[0], 0.1);
}

#[test]
fn the_stack_of_one_filter_among_several_names_the_filter_behind_the_project() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let with_filter = |filter: Option<&'static str>| ResultName {
        project_name: "M31",
        filter,
        ..ResultName::default()
    };

    let clear = results
        .save(&image(0.1), &with_filter(Some("CL")), MOMENT)
        .unwrap();
    let blue = results
        .save(&image(0.2), &with_filter(Some("Ha 7nm/2")), MOMENT)
        .unwrap();
    let plain = results
        .save(&image(0.3), &with_filter(None), MOMENT)
        .unwrap();
    let blank = results
        .save(&image(0.4), &with_filter(Some("  ")), MOMENT)
        .unwrap();

    assert_eq!(clear.name(), "M31-CL-20270115-080000Z");
    assert_eq!(blue.name(), "M31-Ha 7nm-2-20270115-080000Z");
    // The same project name and time without a filter is today's name; a blank filter is none.
    assert_eq!(plain.name(), "M31-20270115-080000Z");
    assert_eq!(blank.name(), format!("{}-2", plain.name()));
    let paths: BTreeSet<_> = [&clear, &blue, &plain, &blank]
        .iter()
        .map(|file| file.path.clone())
        .collect();
    assert_eq!(paths.len(), 4);
}

#[test]
fn a_project_without_a_name_saves_its_stack_under_stack() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));

    let saved = results.save(&image(0.1), &name(""), MOMENT).unwrap();

    assert_eq!(saved.name(), "Stack-20270115-080000Z");
    assert_eq!(saved.path.extension().unwrap(), "fits");
    assert!(saved.path.exists());
}

#[test]
fn a_mosaic_and_a_variant_put_their_names_before_the_filter() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let named = |mosaic: bool, filter: Option<&'static str>, variant: Option<&'static str>| {
        results
            .save(
                &image(0.1),
                &ResultName {
                    project_name: "M31",
                    filter,
                    mosaic,
                    variant,
                },
                MOMENT,
            )
            .unwrap()
            .name()
    };

    assert_eq!(
        named(true, Some("Ha"), None),
        "M31-mosaic-Ha-20270115-080000Z"
    );
    assert_eq!(
        named(false, None, Some("Night-B-flats")),
        "M31-Night-B-flats-20270115-080000Z"
    );
    assert_eq!(
        named(false, Some("Ha"), Some("Night-B-flats")),
        "M31-Night-B-flats-Ha-20270115-080000Z"
    );
    assert_eq!(
        named(true, Some("Ha"), Some("v1")),
        "M31-mosaic-v1-Ha-20270115-080000Z"
    );
    // A blank variant is no variant part.
    assert_eq!(named(false, None, Some("  ")), "M31-20270115-080000Z");
}

#[test]
fn a_record_left_behind_by_a_deleted_result_does_not_belong_to_the_new_one() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    std::fs::create_dir_all(&results.url).unwrap();
    let stale = results.url.join("M31-20270115-080000Z.frames.json");
    std::fs::write(&stale, "{}").unwrap();
    let other = results.url.join("other.frames.json");
    std::fs::write(&other, "{}").unwrap();

    let saved = results.save(&image(0.1), &name("M31"), MOMENT).unwrap();

    assert_eq!(ProjectResults::report_path(&saved.path), stale);
    assert!(!stale.exists());
    assert!(other.exists());
}

#[test]
fn the_record_of_a_result_lies_next_to_it_named_after_it() {
    assert_eq!(
        ProjectResults::report_path(Path::new("/p/results/M31-20270115-080000Z.fits")),
        Path::new("/p/results/M31-20270115-080000Z.frames.json")
    );
    assert_eq!(
        ProjectResults::report_path(Path::new("/p/results/X.FITS")),
        Path::new("/p/results/X.frames.json")
    );
}

#[test]
fn lists_a_fits_file_whatever_the_case_of_its_extension() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    std::fs::create_dir_all(&results.url).unwrap();
    // Put there by another program or by hand.
    std::fs::write(results.url.join("X.FITS"), [0u8]).unwrap();
    std::fs::write(results.url.join("X.frames.json"), "{}").unwrap();

    assert_eq!(file_names(&results), vec!["X.FITS"]);
}

#[test]
fn lists_the_newest_first_and_deletes_only_its_own_files() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    assert!(results.files().is_empty());

    let older = results.save(&image(0.1), &name("A"), MOMENT).unwrap();
    let newer = results.save(&image(0.2), &name("B"), MOMENT + 100).unwrap();
    set_modified(&older.path, 1_000);
    set_modified(&newer.path, 2_000);
    // Something else in the folder is not a result.
    std::fs::write(results.url.join("notes.txt"), []).unwrap();
    // The record of a result goes with it.
    std::fs::write(ProjectResults::report_path(&older.path), "{}").unwrap();

    assert_eq!(
        file_names(&results),
        vec![newer.file_name(), older.file_name()]
    );

    results.delete(&older).unwrap();
    assert_eq!(file_names(&results), vec![newer.file_name()]);
    assert!(!ProjectResults::report_path(&older.path).exists());
    // A file from elsewhere stays.
    let outside = root.join("outside.fits");
    std::fs::write(&outside, []).unwrap();
    results
        .delete(&ResultFile {
            path: outside.clone(),
            modified: SystemTime::now(),
            size: 0,
        })
        .unwrap();
    assert!(outside.exists());
    // So does one of a folder that only looks like this one.
    let sneaky = results.url.join("..").join("outside.fits");
    assert!(
        results
            .delete(&ResultFile {
                path: sneaky,
                modified: SystemTime::now(),
                size: 0,
            })
            .is_ok()
    );
    assert!(outside.exists());
}

#[test]
fn files_of_the_same_time_are_listed_by_name() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    let first = results.save(&image(0.1), &name("B"), MOMENT).unwrap();
    let second = results.save(&image(0.1), &name("A"), MOMENT).unwrap();
    set_modified(&first.path, 500);
    set_modified(&second.path, 500);

    assert_eq!(
        file_names(&results),
        vec![second.file_name(), first.file_name()]
    );
}

// MARK: Stack variants

/// A result file with the bits of its report that tell which results belong together (`StackVariantRunTests`).
fn result(
    results: &ProjectResults,
    name: &str,
    filter: &str,
    variant: Option<&StackVariantInfo>,
    run: Option<&Uuid>,
) -> ResultFile {
    let path = results.url.join(format!("{name}.fits"));
    std::fs::write(&path, [0u8]).unwrap();
    let mut record = json!({ "filter": filter });
    if let Some(run) = run {
        record["runID"] = json!(run.as_str());
    }
    if let Some(variant) = variant {
        record["variant"] = json!({ "id": variant.id.as_str(), "name": variant.name });
    }
    std::fs::write(
        ProjectResults::report_path(&path),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
    results.file_at(&path)
}

fn info(name: &str) -> StackVariantInfo {
    StackVariantInfo {
        id: Uuid::generate(),
        name: name.to_string(),
    }
}

#[test]
fn discarding_other_variants_keeps_the_projects_own_stack_and_the_variant_in_use_in_every_filter() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    std::fs::create_dir_all(&results.url).unwrap();
    let (run, other) = (Uuid::generate(), Uuid::generate());
    let (flats, darks) = (info("Flats B"), info("Darks B"));
    let project_l = result(&results, "p-L", "L", None, Some(&run));
    let project_r = result(&results, "p-R", "R", None, Some(&run));
    let flats_l = result(&results, "f-L", "L", Some(&flats), Some(&run));
    let flats_r = result(&results, "f-R", "R", Some(&flats), Some(&run));
    let darks_l = result(&results, "d-L", "L", Some(&darks), Some(&run));
    let darks_r = result(&results, "d-R", "R", Some(&darks), Some(&run));
    let earlier = result(&results, "e-L", "L", Some(&flats), Some(&other));

    // After the flats variant was adopted: the other variant's results go, in both filters; the project's stack, the variant's and
    // the results of an earlier run stay.
    let discarded: BTreeSet<_> = results
        .other_variant_results(&flats_l)
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(
        discarded,
        BTreeSet::from([darks_l.path.clone(), darks_r.path.clone()])
    );
    assert!(!discarded.contains(&project_l.path) && !discarded.contains(&project_r.path));
    assert!(!discarded.contains(&flats_r.path) && !discarded.contains(&earlier.path));
    // The same from the variant's result of the other filter.
    let from_r: BTreeSet<_> = results
        .other_variant_results(&flats_r)
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(from_r, discarded);
    // "Open with Its Variants" is offered for the results that have a sibling; the one of the earlier run has none.
    let wanted: BTreeSet<_> = [
        &project_l, &project_r, &flats_l, &flats_r, &darks_l, &darks_r,
    ]
    .iter()
    .map(|file| file.path.clone())
    .collect();
    assert_eq!(results.compared_files(), wanted);
    assert!(!results.has_comparison(&earlier));
}

#[test]
fn the_comparison_lists_the_projects_result_first_from_either_file() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    std::fs::create_dir_all(&results.url).unwrap();
    let run = Uuid::generate();
    let variant = info("Night B flats");
    // The variant's file is the older one: the comparison still starts with the project's own.
    let own = result(&results, "own", "L", None, Some(&run));
    let other = result(&results, "other", "L", Some(&variant), Some(&run));
    let elsewhere = result(&results, "elsewhere", "R", None, Some(&run));
    set_modified(&other.path, 1_000);
    set_modified(&own.path, 2_000);
    set_modified(&elsewhere.path, 3_000);

    for file in [&own, &other] {
        let found = results.comparison_of(&results.file_at(&file.path));
        let paths: Vec<_> = found
            .iter()
            .map(|result| result.file.path.clone())
            .collect();
        assert_eq!(paths, vec![own.path.clone(), other.path.clone()]);
        assert_eq!(
            found
                .iter()
                .map(|result| result.variant.clone())
                .collect::<Vec<_>>(),
            vec![None, Some(variant.clone())]
        );
    }
    assert!(results.has_comparison(&own));
    assert_eq!(results.variant_of(&other), Some(variant));
    assert_eq!(results.variant_of(&own), None);
    // Discarding after adopting the variant takes no other variant's result here, and never the project's own stack.
    assert!(results.other_variant_results(&other).is_empty());
}

#[test]
fn a_result_without_a_readable_record_or_a_run_is_compared_with_nothing() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    std::fs::create_dir_all(&results.url).unwrap();
    let run = Uuid::generate();
    let variant = info("V");
    // No record at all; a record without a run; a record that is not JSON; a variant whose id is no UUID.
    let bare = results.url.join("bare.fits");
    std::fs::write(&bare, [0u8]).unwrap();
    let without_run = result(&results, "old", "L", Some(&variant), None);
    let broken = results.url.join("broken.fits");
    std::fs::write(&broken, [0u8]).unwrap();
    std::fs::write(ProjectResults::report_path(&broken), "{ nope").unwrap();
    let odd = results.url.join("odd.fits");
    std::fs::write(&odd, [0u8]).unwrap();
    std::fs::write(
        ProjectResults::report_path(&odd),
        format!(
            r#"{{"runID": "{}", "variant": {{"id": "x", "name": "N"}}}}"#,
            run.as_str()
        ),
    )
    .unwrap();

    for path in [&bare, &without_run.path, &broken, &odd] {
        let file = results.file_at(path);
        let found = results.comparison_of(&file);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].file, file);
        assert_eq!(found[0].variant, None);
        assert!(!results.has_comparison(&file));
        assert!(results.other_variant_results(&file).is_empty());
    }
    assert_eq!(results.variant_of(&results.file_at(&bare)), None);
    assert_eq!(results.variant_of(&without_run), Some(variant));
    assert_eq!(results.variant_of(&results.file_at(&odd)), None);
    assert!(results.compared_files().is_empty());
}

#[test]
fn a_run_id_is_the_same_whatever_the_case_it_was_written_in() {
    let root = TempDir::new();
    let results = ProjectResults::new(root.join("results"));
    std::fs::create_dir_all(&results.url).unwrap();
    let write = |name: &str, run: &str| {
        let path = results.url.join(format!("{name}.fits"));
        std::fs::write(&path, [0u8]).unwrap();
        std::fs::write(
            ProjectResults::report_path(&path),
            format!(r#"{{"runID": "{run}", "filter": "L"}}"#),
        )
        .unwrap();
        results.file_at(&path)
    };
    let upper = write("a", "0A1B2C3D-0000-4000-8000-000000000001");
    write("b", "0a1b2c3d-0000-4000-8000-000000000001");

    assert!(results.has_comparison(&upper));
    assert_eq!(results.compared_files().len(), 2);
}
