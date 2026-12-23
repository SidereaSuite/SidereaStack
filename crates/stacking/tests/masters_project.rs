//! Swift: `ProjectMastersTests` (SIDEREA-246). Not ported: the German assertions of
//! `aFixedFileNameIsListedInTheNumberFormatOfTheGivenLocale` (the Rust core writes English only; localization is SIDEREA-252). Its
//! English part, "without a locale the listing keeps the point", is ported as `a_fixed_file_name_is_listed_with_the_point`.

mod common;
mod masters_support;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::TempDir;
use masters_support::{MasterFile, moment, names_in};
use stack_core::FrameType;
use stack_stacking::{
    FrameProject, MasterKind, MasterLibrary, MasterMatchReference, MasterMatcher, MasterOrigin,
    MasterSlot, ProjectMasters,
};

/// 8 x 6, gain 120, `NCOMBINE` 12 (Swift: the private `writeMaster`).
fn write_master(
    name: &str,
    directory: &Path,
    frame_type: FrameType,
    exposure: Option<f64>,
    is_master: bool,
    date_obs: Option<&str>,
) -> PathBuf {
    let mut file = MasterFile::new(frame_type)
        .size(8, 6, 1)
        .exposure(exposure)
        .gain(Some(120.0))
        .temperature(None)
        .cards(&[("NCOMBINE", "12")]);
    if !is_master {
        file = file.not_master();
    }
    if let Some(date) = date_obs {
        file = file.date_obs(date);
    }
    file.write(directory, name)
}

fn dark(name: &str, directory: &Path) -> PathBuf {
    write_master(name, directory, FrameType::Dark, Some(60.0), true, None)
}

fn reference() -> MasterMatchReference {
    let mut reference = MasterMatchReference::new(8, 6, 1);
    reference.gain = Some(120.0);
    reference.exposure_time = Some(60.0);
    reference
}

fn name_set(masters: &ProjectMasters) -> BTreeSet<String> {
    masters
        .masters()
        .into_iter()
        .map(|found| found.name)
        .collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn removing_all_deletes_the_masters_and_leaves_other_files() {
    let root = TempDir::new();
    let folder = root.join("masters");
    dark("master-dark.fits", &folder);
    dark("April \u{2013} Dark 60 s.fits", &folder);
    write_master(
        "notes-frame.fits",
        &folder,
        FrameType::Dark,
        Some(60.0),
        false,
        None,
    );
    std::fs::write(folder.join("readme.txt"), [0u8; 5]).unwrap();

    ProjectMasters::new(&folder).remove_all().unwrap();

    assert!(ProjectMasters::new(&folder).masters().is_empty());
    assert!(folder.join("notes-frame.fits").exists());
    assert!(folder.join("readme.txt").exists());
}

#[test]
fn removing_all_from_a_missing_or_empty_folder_does_not_fail() {
    let root = TempDir::new();
    let missing = root.join("masters");
    ProjectMasters::new(&missing).remove_all().unwrap();
    assert!(!missing.exists());

    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    ProjectMasters::new(&empty).remove_all().unwrap();
    assert!(names_in(&empty).is_empty());
}

#[test]
fn named_sets_are_listed_under_their_file_name_and_fixed_files_under_their_kind() {
    let root = TempDir::new();
    let folder = root.join("masters");
    dark("master-dark.fits", &folder);
    dark("April \u{2013} Dark 60 s.fits", &folder);
    dark("May \u{2013} Dark 60 s.fits", &folder);

    assert_eq!(
        name_set(&ProjectMasters::new(&folder)),
        set(&[
            "Dark 60 s",
            "April \u{2013} Dark 60 s",
            "May \u{2013} Dark 60 s"
        ])
    );
}

#[test]
fn a_fixed_file_name_is_listed_with_the_point() {
    let root = TempDir::new();
    let folder = root.join("masters");
    write_master(
        "master-dark.fits",
        &folder,
        FrameType::Dark,
        Some(0.05),
        true,
        None,
    );
    write_master(
        "April \u{2013} Dark 0.05 s.fits",
        &folder,
        FrameType::Dark,
        Some(0.05),
        true,
        None,
    );

    // The listing keeps the point, so ids and matching never depend on the display language.
    assert_eq!(
        name_set(&ProjectMasters::new(&folder)),
        set(&["Dark 0.05 s", "April \u{2013} Dark 0.05 s"])
    );
}

#[test]
fn a_project_master_carries_the_capture_date_of_its_header() {
    let root = TempDir::new();
    let folder = root.join("masters");
    write_master(
        "2026-04-20 \u{2013} Dark 60 s.fits",
        &folder,
        FrameType::Dark,
        Some(60.0),
        true,
        Some("2026-04-20T22:15:03.250"),
    );
    write_master(
        "master-flat.fits",
        &folder,
        FrameType::Flat,
        None,
        true,
        None,
    );

    let masters = ProjectMasters::new(&folder).masters();

    let dark = masters
        .iter()
        .find(|found| found.kind == MasterKind::Dark)
        .unwrap();
    assert_eq!(dark.origin, MasterOrigin::Project);
    assert_eq!(dark.captured_at, Some(moment("2026-04-20T22:15:03Z")));
    let flat = masters
        .iter()
        .find(|found| found.kind == MasterKind::Flat)
        .unwrap();
    assert_eq!(flat.origin, MasterOrigin::Project);
    assert_eq!(flat.captured_at, None);
}

#[test]
fn a_name_that_starts_with_master_is_not_mistaken_for_a_fixed_file_name() {
    let root = TempDir::new();
    let folder = root.join("masters");
    dark("master-april \u{2013} Dark 60 s.fits", &folder);
    dark("master-dark.fits", &folder);
    // An unnamed set of a run with several filters or sessions keeps a fixed name with the set behind the kind.
    dark("master-dark-60.fits", &folder);

    let masters = ProjectMasters::new(&folder).masters();

    assert_eq!(
        masters
            .iter()
            .map(|found| found.name.clone())
            .collect::<BTreeSet<_>>(),
        set(&["master-april \u{2013} Dark 60 s", "Dark 60 s"])
    );
    assert_eq!(masters.len(), 3);
}

#[test]
fn a_named_master_whose_name_looks_like_a_fixed_file_keeps_its_name() {
    let root = TempDir::new();
    let folder = root.join("masters");
    // Typed "master-dark-april": the file starts like a fixed `master-dark-<set>` name but carries the kind behind " – ".
    dark("master-dark-april \u{2013} Dark 60 s.fits", &folder);
    write_master(
        "master-flat \u{2013} Flat CL.fits",
        &folder,
        FrameType::Flat,
        None,
        true,
        None,
    );
    // The fixed names, with a set and a session, are still told by their kind.
    dark("master-dark-60s-night-2026-04-20.fits", &folder);

    assert_eq!(
        name_set(&ProjectMasters::new(&folder)),
        set(&[
            "master-dark-april \u{2013} Dark 60 s",
            "master-flat \u{2013} Flat CL",
            "Dark 60 s"
        ])
    );
}

#[test]
fn lists_the_master_files_of_the_folder_with_their_origin() {
    let root = TempDir::new();
    let folder = root.join("masters");
    write_master(
        "master-flat.fits",
        &folder,
        FrameType::Flat,
        None,
        true,
        None,
    );
    dark("master-dark.fits", &folder);
    // A plain frame and a text file are not masters.
    write_master(
        "light.fits",
        &folder,
        FrameType::Light,
        Some(60.0),
        false,
        None,
    );
    std::fs::write(folder.join("notes.txt"), []).unwrap();
    let project_masters = ProjectMasters::new(&folder);

    let masters = project_masters.masters();

    assert_eq!(
        masters.iter().map(|found| found.kind).collect::<Vec<_>>(),
        vec![MasterKind::Dark, MasterKind::Flat]
    );
    assert_eq!(
        masters
            .iter()
            .map(|found| found.id.as_str())
            .collect::<Vec<_>>(),
        vec!["project:master-dark", "project:master-flat"]
    );
    assert!(
        masters
            .iter()
            .all(|found| found.origin == MasterOrigin::Project)
    );
    assert!(masters[0].exposure_time == Some(60.0) && masters[0].source_frame_count == Some(12));
    assert_eq!(
        project_masters
            .url_for(&masters[0])
            .file_name()
            .and_then(|name| name.to_str()),
        Some("master-dark.fits")
    );
    assert!(
        ProjectMasters::new(root.join("nothing"))
            .masters()
            .is_empty()
    );

    project_masters.remove(&masters[0]).unwrap();
    assert_eq!(
        project_masters
            .masters()
            .iter()
            .map(|found| found.kind)
            .collect::<Vec<_>>(),
        vec![MasterKind::Flat]
    );
}

#[test]
fn only_a_master_of_the_folder_itself_can_be_removed() {
    let root = TempDir::new();
    let folder = root.join("masters");
    let file = dark("master-dark.fits", &folder);
    let project_masters = ProjectMasters::new(&folder);
    let mut entry = project_masters.masters().remove(0);
    // The same name as a master of the library, which this folder must never touch.
    entry.origin = MasterOrigin::Library;

    project_masters.remove(&entry).unwrap();

    assert!(file.exists());
    assert_eq!(project_masters.masters().len(), 1);
}

#[test]
fn a_master_with_an_uppercase_extension_keeps_its_real_file_name() {
    let root = TempDir::new();
    let folder = root.join("masters");
    dark("master-dark.FITS", &folder);
    let project_masters = ProjectMasters::new(&folder);
    let entry = project_masters.masters().remove(0);

    // Exactly the file in the folder, not a rebuilt ".fits" name (the volume may be case-sensitive).
    assert_eq!(
        project_masters
            .url_for(&entry)
            .file_name()
            .and_then(|name| name.to_str()),
        Some("master-dark.FITS")
    );

    project_masters.remove(&entry).unwrap();
    assert!(project_masters.masters().is_empty());
    assert!(
        names_in(&folder).is_empty(),
        "remaining = {:?}",
        names_in(&folder)
    );
}

#[test]
fn a_broken_fits_file_is_skipped_while_the_others_are_listed() {
    let root = TempDir::new();
    let folder = root.join("masters");
    write_master(
        "master-bias.fits",
        &folder,
        FrameType::Bias,
        None,
        true,
        None,
    );
    std::fs::write(folder.join("master-dark.fits"), b"this is not a FITS file").unwrap();
    std::fs::write(folder.join("master-flat.FITS"), []).unwrap();

    let masters = ProjectMasters::new(&folder).masters();

    assert_eq!(
        masters
            .iter()
            .map(|found| found.id.as_str())
            .collect::<Vec<_>>(),
        vec!["project:master-bias"]
    );
}

#[test]
fn the_matcher_sees_both_places_and_says_where_a_master_is_from() {
    let root = TempDir::new();
    let project_masters = ProjectMasters::new(root.join("masters"));
    dark("master-dark.fits", &project_masters.url);
    let library = MasterLibrary::new(root.join("library"));
    let source = write_master(
        "lib-dark.fits",
        &root.join("source"),
        FrameType::Dark,
        Some(30.0),
        true,
        None,
    );
    library.add(&source, None).unwrap();

    let mut all = project_masters.masters();
    all.extend(library.masters().unwrap());
    let suggestion = MasterMatcher::suggestion(
        &MasterSlot::new(MasterKind::Dark, None, None),
        &all,
        &reference(),
        false,
        None,
    );

    // The project's dark has the lights' exposure, the library's one has not.
    assert_eq!(
        suggestion
            .matches
            .iter()
            .map(|found| found.entry.origin)
            .collect::<Vec<_>>(),
        vec![MasterOrigin::Project]
    );
    assert_eq!(
        suggestion
            .rejected
            .iter()
            .map(|found| found.entry.origin)
            .collect::<Vec<_>>(),
        vec![MasterOrigin::Library]
    );
    assert_eq!(
        suggestion.proposal().map(|found| found.entry.id.as_str()),
        Some("project:master-dark")
    );
    assert!(
        library
            .masters()
            .unwrap()
            .iter()
            .all(|found| found.origin == MasterOrigin::Library)
    );
}

#[test]
fn an_accepted_master_is_found_in_its_own_place() {
    let root = TempDir::new();
    let project_masters = ProjectMasters::new(root.join("masters"));
    let project_dark = dark("master-dark.fits", &project_masters.url);
    let library = MasterLibrary::new(root.join("library"));
    let library_flat = library
        .add(
            &write_master(
                "flat.fits",
                &root.join("source"),
                FrameType::Flat,
                None,
                true,
                None,
            ),
            None,
        )
        .unwrap();

    let slot = |kind| MasterSlot::new(kind, None, None);
    let mut project = FrameProject::new("Test");
    project.accept(
        &project_masters.masters().remove(0),
        &slot(MasterKind::Dark),
    );
    project.accept(&library_flat, &slot(MasterKind::Flat));
    let premade = project
        .premade_masters(&library, Some(&project_masters))
        .unwrap();

    assert_eq!(
        premade
            .file_for(&slot(MasterKind::Dark), true)
            .and_then(|file| file.file_name())
            .map(|name| name.to_os_string()),
        project_dark.file_name().map(|name| name.to_os_string())
    );
    assert_eq!(
        premade.file_for(&slot(MasterKind::Flat), true),
        Some(&library.url_for(&library_flat))
    );
    assert_eq!(premade.file_for(&slot(MasterKind::Bias), true), None);
    // Without the project's folder an accepted project master is simply not found.
    assert_eq!(
        project
            .premade_masters(&library, None)
            .unwrap()
            .file_for(&slot(MasterKind::Dark), true),
        None
    );
}
