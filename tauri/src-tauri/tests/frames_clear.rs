//! Clear Project of the File menu (SIDEREA-147, SIDEREA-274): what the question lists, what the clearing takes out and what it leaves
//! alone. Temp folders and tiny synthetic frames only.

mod frames_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame, write_master};
use stack_app_lib::frames::FramesState;
use stack_core::FrameType;
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder};

/// A project with two lights and a dark, one master of its own, and a cache with stacking steps, measurements and an undo history.
fn filled(root: &TempDir) -> (PathBuf, Arc<FramesState>, PathBuf) {
    let (folder, state) = project(root, "Project");
    let frames = root.join("frames");
    write_frame(&frames, "light-1.fits", &Spec::light().filter("L"));
    write_frame(&frames, "light-2.fits", &Spec::light().filter("L"));
    write_frame(&frames, "dark-1.fits", &Spec::dark());
    add_and_wait(&state, vec![frames.clone()], &Events::default());
    let project_folder = ProjectFolder::new(&folder);
    write_master(
        &project_folder.masters_url(),
        "dark.fits",
        FrameType::Dark,
        None,
    );
    for (name, bytes) in [
        ("cache/stack-rust/align/a.bin", 1000),
        ("cache/analysis/m.json", 500),
        ("cache/history/keep.bin", 4000),
    ] {
        let file = folder.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, vec![0u8; bytes]).unwrap();
    }
    let result = folder.join("results").join("stack.fits");
    std::fs::create_dir_all(result.parent().unwrap()).unwrap();
    std::fs::write(&result, b"a finished stack").unwrap();
    (folder, state, result)
}

fn reopened(folder: &Path) -> FrameProject {
    FrameProject::open(
        &ProjectFolder::new(folder),
        &NoBookmarks,
        &stack_stacking::time::Zone::utc(),
    )
    .expect("the manifest opens")
}

#[test]
fn the_question_lists_the_frames_per_group_the_masters_and_the_cache_without_the_history() {
    let root = TempDir::new();
    let (_, state, _) = filled(&root);
    let summary = state.clear_summary().unwrap();
    let frames: Vec<(&str, usize)> = summary
        .frames
        .iter()
        .map(|group| (group.name.as_str(), group.count))
        .collect();
    assert_eq!(frames, [("Lights", 2), ("Darks", 1)]);
    assert_eq!(summary.masters, 1);
    assert_eq!(
        summary.cache_bytes, 1500,
        "the stacking steps and the measurements, not the undo history of the image windows"
    );
}

#[test]
fn clearing_empties_the_project_and_deletes_masters_and_cache_but_keeps_the_history_the_frame_files_and_the_results()
 {
    let root = TempDir::new();
    let (folder, state, result) = filled(&root);

    let snapshot = state.clear_project().unwrap();

    assert_eq!(snapshot.total, 0, "no frame is left in the project");
    assert!(state.clear_summary().unwrap().frames.is_empty());
    assert!(
        !folder.join("masters/dark.fits").exists(),
        "the project's master is deleted"
    );
    assert!(!folder.join("cache/stack-rust").exists());
    assert!(!folder.join("cache/analysis").exists());
    assert!(
        folder.join("cache/history/keep.bin").exists(),
        "the undo history of the image windows stays"
    );
    assert!(
        root.join("frames/light-1.fits").exists(),
        "the frame files stay where they are"
    );
    assert!(result.exists(), "the results stay");
    assert_eq!(snapshot.name, "Project", "the name stays");
}

#[test]
fn the_cleared_project_is_saved_and_cannot_be_undone() {
    let root = TempDir::new();
    let (folder, state, _) = filled(&root);
    assert!(state.snapshot().can_undo, "adding the frames was an edit");

    let snapshot = state.clear_project().unwrap();

    assert!(
        !snapshot.can_undo,
        "deleting files cannot be taken back, so the earlier edits go"
    );
    assert!(!snapshot.dirty, "the manifest and the folder agree");
    assert_eq!(reopened(&folder).session.total_count(), 0);
}

#[test]
fn clearing_without_a_project_says_so() {
    let root = TempDir::new();
    let state = FramesState::new(root.join("Masters"), stack_stacking::time::Zone::utc());
    assert!(state.clear_project().is_err());
    assert!(state.clear_summary().is_err());
}
