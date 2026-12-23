//! The master pages of the Frames step without a window (SIDEREA-257): the library as a list, names and validity, import, what a delete
//! may touch, and the way a master goes from the project into the library. Temp folders and tiny synthetic masters only.

mod frames_support;

use std::path::PathBuf;

use frames_support::{Spec, TempDir, project, write_frame, write_master};
use stack_app_lib::frames::masters::{Transfer, ValidityDto};
use stack_core::FrameType;

fn names(state: &stack_app_lib::frames::FramesState, library: &str) -> Vec<String> {
    let view = state.library(Some(library)).unwrap();
    view.masters
        .sections
        .iter()
        .flat_map(|section| section.rows.iter().map(|row| row.name.clone()))
        .collect()
}

fn library_with_two(
    root: &TempDir,
) -> (
    PathBuf,
    String,
    std::sync::Arc<stack_app_lib::frames::FramesState>,
) {
    let (_, state) = project(root, "Project");
    let library = root.join("Library");
    let source = root.join("masters-in");
    let dark = write_master(&source, "dark.fits", FrameType::Dark, None);
    let flat = write_master(&source, "flat.fits", FrameType::Flat, Some("L"));
    let text = library.to_string_lossy().into_owned();
    let rejected = state.import_masters(Some(&text), &[dark, flat]);
    assert!(rejected.is_empty(), "both are masters: {rejected:?}");
    (library, text, state)
}

#[test]
fn the_library_lists_its_masters_by_kind() {
    let root = TempDir::new();
    let (_, text, state) = library_with_two(&root);
    let view = state.library(Some(&text)).unwrap();
    assert_eq!(view.masters.count, 2);
    let kinds: Vec<&str> = view
        .masters
        .sections
        .iter()
        .map(|section| section.kind)
        .collect();
    assert_eq!(
        kinds,
        ["dark", "flat"],
        "one section per kind that has masters, in the order of the lists"
    );
    assert!(view.holds_library);
    assert!(!view.is_default);
    assert!(
        view.default_folder.ends_with("DefaultMasters"),
        "{}",
        view.default_folder
    );
    assert!(!view.folder_is_missing);
}

#[test]
fn a_library_folder_that_is_not_there_is_called_missing() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let gone = root.join("Unplugged").to_string_lossy().into_owned();
    let view = state.library(Some(&gone)).unwrap();
    assert!(view.folder_is_missing);
    assert_eq!(view.masters.count, 0);
    let default = state.library(None).unwrap();
    assert!(default.is_default, "no chosen folder is the default one");
    assert!(
        !default.folder_is_missing,
        "the default folder is made when it is needed, so it is never called missing"
    );
}

#[test]
fn a_file_that_is_no_master_is_named_and_not_imported() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let library = root.join("Library").to_string_lossy().into_owned();
    let light = write_frame(&root.join("lights"), "l1.fits", &Spec::light());
    let rejected = state.import_masters(Some(&library), &[light]);
    assert_eq!(rejected.len(), 1);
    assert!(rejected[0].contains("l1.fits"), "{rejected:?}");
    assert_eq!(state.library(Some(&library)).unwrap().masters.count, 0);
}

#[test]
fn a_master_is_renamed_and_its_validity_is_checked_before_it_is_saved() {
    let root = TempDir::new();
    let (_, text, state) = library_with_two(&root);
    let id = state.library(Some(&text)).unwrap().masters.sections[0].rows[0]
        .id
        .clone();

    state
        .rename_library_master(Some(&text), &id, "Dark of April")
        .unwrap();
    assert!(names(&state, &text).contains(&"Dark of April".to_string()));

    let reversed = ValidityDto {
        from: Some("2026-05-01".into()),
        until: Some("2026-04-01".into()),
    };
    let error = state
        .set_library_validity(Some(&text), &id, Some(&reversed))
        .unwrap_err();
    assert!(error.0.contains("start is after the end"), "{}", error.0);
    let not_a_night = ValidityDto {
        from: Some("May".into()),
        until: None,
    };
    assert!(
        state
            .set_library_validity(Some(&text), &id, Some(&not_a_night))
            .is_err()
    );
    assert!(
        state.library(Some(&text)).unwrap().masters.sections[0].rows[0].validity_is_unlimited,
        "a refused validity changes nothing"
    );

    let april = ValidityDto {
        from: Some("2026-04-01".into()),
        until: Some("2026-04-30".into()),
    };
    state
        .set_library_validity(Some(&text), &id, Some(&april))
        .unwrap();
    let row = state.library(Some(&text)).unwrap().masters.sections[0].rows[0].clone();
    assert_eq!(
        (row.validity_from.as_deref(), row.validity_until.as_deref()),
        (Some("2026-04-01"), Some("2026-04-30"))
    );
    assert!(!row.validity_is_unlimited);

    state.set_library_validity(Some(&text), &id, None).unwrap();
    assert!(
        state.library(Some(&text)).unwrap().masters.sections[0].rows[0].validity_is_unlimited,
        "no validity is the standard again"
    );
}

#[test]
fn deleting_the_library_removes_the_masters_and_the_index_and_nothing_else() {
    let root = TempDir::new();
    let (library, text, state) = library_with_two(&root);
    let other = library.join("notes.txt");
    std::fs::write(&other, "mine").unwrap();
    let subfolder = library.join("holiday");
    std::fs::create_dir_all(&subfolder).unwrap();
    std::fs::write(subfolder.join("photo.jpg"), "mine too").unwrap();

    let (removed, _) = state.remove_library(Some(&text)).unwrap();
    assert_eq!(removed, 2);
    assert_eq!(state.library(Some(&text)).unwrap().masters.count, 0);
    assert!(
        !state.library(Some(&text)).unwrap().holds_library,
        "the index is gone"
    );
    assert!(other.exists(), "other files in the folder stay");
    assert!(
        subfolder.join("photo.jpg").exists(),
        "so do the folders in it"
    );
    let left: Vec<String> = std::fs::read_dir(&library)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        left.iter()
            .all(|name| name == "notes.txt" || name == "holiday"),
        "no master file is left: {left:?}"
    );
}

#[test]
fn one_master_is_deleted_from_the_library() {
    let root = TempDir::new();
    let (_, text, state) = library_with_two(&root);
    let id = state.library(Some(&text)).unwrap().masters.sections[0].rows[0]
        .id
        .clone();
    state.remove_library_master(Some(&text), &id).unwrap();
    let view = state.library(Some(&text)).unwrap();
    assert_eq!(view.masters.count, 1);
    let left = view
        .masters
        .sections
        .iter()
        .flat_map(|section| section.rows.iter())
        .map(|row| row.id.clone())
        .collect::<Vec<_>>();
    assert!(!left.contains(&id), "the deleted one is not listed");
}

#[test]
fn a_project_master_is_copied_or_moved_into_the_library() {
    let root = TempDir::new();
    let (folder, state) = project(&root, "Project");
    write_master(&folder.join("masters"), "bias.fits", FrameType::Bias, None);
    let library = root.join("Library").to_string_lossy().into_owned();

    let listed = state.project_masters(Some(&library)).unwrap();
    assert_eq!(listed.count, 1);
    let id = listed.sections[0].rows[0].id.clone();
    assert!(!listed.sections[0].rows[0].in_library);

    state.copy_master_to_library(Some(&library), &id).unwrap();
    assert_eq!(state.library(Some(&library)).unwrap().masters.count, 1);
    assert!(
        state.project_masters(Some(&library)).unwrap().sections[0].rows[0].in_library,
        "the project's row is tagged"
    );
    state.copy_master_to_library(Some(&library), &id).unwrap();
    assert_eq!(
        state.library(Some(&library)).unwrap().masters.count,
        1,
        "a second copy adds nothing"
    );
    assert_eq!(
        state.project_masters(Some(&library)).unwrap().count,
        1,
        "the project keeps its own"
    );

    state.move_master_to_library(Some(&library), &id).unwrap();
    assert_eq!(
        state.project_masters(Some(&library)).unwrap().count,
        0,
        "a move takes it out of the project"
    );
    assert_eq!(state.library(Some(&library)).unwrap().masters.count, 1);
}

#[test]
fn a_project_master_is_deleted_from_the_project_only() {
    let root = TempDir::new();
    let (folder, state) = project(&root, "Project");
    write_master(&folder.join("masters"), "bias.fits", FrameType::Bias, None);
    let library = root.join("Library").to_string_lossy().into_owned();
    let id = state.project_masters(Some(&library)).unwrap().sections[0].rows[0]
        .id
        .clone();
    state.remove_project_master(&id).unwrap();
    assert_eq!(state.project_masters(Some(&library)).unwrap().count, 0);
    assert!(
        state.remove_project_master(&id).is_err(),
        "it is not in the project any more"
    );
}

#[test]
fn the_library_follows_another_folder_with_its_masters_or_without() {
    let root = TempDir::new();
    let (_, old, state) = library_with_two(&root);
    let copied = root.join("Copied").to_string_lossy().into_owned();
    state
        .change_library_folder(Some(&old), Some(&copied), Transfer::Copy)
        .unwrap();
    assert_eq!(state.library(Some(&copied)).unwrap().masters.count, 2);
    assert_eq!(
        state.library(Some(&old)).unwrap().masters.count,
        2,
        "a copy leaves the old ones"
    );

    let moved = root.join("Moved").to_string_lossy().into_owned();
    state
        .change_library_folder(Some(&old), Some(&moved), Transfer::Move)
        .unwrap();
    assert_eq!(state.library(Some(&moved)).unwrap().masters.count, 2);
    assert_eq!(
        state.library(Some(&old)).unwrap().masters.count,
        0,
        "a move takes them"
    );

    let empty = root.join("Empty").to_string_lossy().into_owned();
    state
        .change_library_folder(Some(&moved), Some(&empty), Transfer::None)
        .unwrap();
    assert_eq!(
        state.library(Some(&empty)).unwrap().masters.count,
        0,
        "a new, empty library"
    );
    assert_eq!(state.library(Some(&moved)).unwrap().masters.count, 2);
}
