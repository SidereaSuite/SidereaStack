//! Swift: `FrameRelinkTests`. Locate… for frames whose folder moved (SIDEREA-131).

mod common;

use std::path::{Path, PathBuf};

use common::{FrameSpec, TempDir, add_frames, paths, write_frame};
use stack_core::FrameType;
use stack_io::ImageFormatRegistry;
use stack_stacking::time::Zone;
use stack_stacking::{
    CaptureScope, FrameGroup, FrameProject, FrameRelink, MissingFrame, NoBookmarks, ProjectFolder,
    RelinkMatch,
};

fn url(path: &str) -> PathBuf {
    PathBuf::from(path)
}

fn matches(missing: &[&str], candidates: &[&str]) -> Vec<RelinkMatch> {
    let missing: Vec<PathBuf> = missing.iter().map(|path| url(path)).collect();
    let candidates: Vec<PathBuf> = candidates.iter().map(|path| url(path)).collect();
    FrameRelink::matches(&missing, &candidates)
}

fn find(project: &FrameProject, folder: &Path) -> Vec<stack_stacking::RelinkFound> {
    FrameRelink::find(
        &project.missing,
        folder,
        &ImageFormatRegistry::portable(),
        &|| false,
    )
}

fn write(name: &str, directory: &Path, frame_type: FrameType) -> PathBuf {
    write_frame(
        directory,
        name,
        &FrameSpec::new(Some(frame_type)).exposure(30.0),
    )
}

// MARK: Matching

#[test]
fn matches_by_file_name_in_another_folder() {
    assert_eq!(
        matches(
            &["/old/disk/M31/light-001.fits"],
            &["/Volumes/New/M31/light-001.fits"]
        ),
        [RelinkMatch {
            missing: url("/old/disk/M31/light-001.fits"),
            found: url("/Volumes/New/M31/light-001.fits")
        }]
    );
}

#[test]
fn prefers_the_candidate_with_the_longest_shared_folder_path() {
    let found = matches(
        &["/old/M31/darks/frame1.fits"],
        &[
            "/new/M31/lights/frame1.fits",
            "/new/M31/darks/frame1.fits",
            "/new/frame1.fits",
        ],
    );
    assert_eq!(
        found.iter().map(|m| m.found.clone()).collect::<Vec<_>>(),
        [url("/new/M31/darks/frame1.fits")]
    );
}

#[test]
fn leaves_a_frame_missing_when_two_candidates_fit_equally_well() {
    assert!(
        matches(
            &["/old/frame1.fits"],
            &["/new/a/frame1.fits", "/new/b/frame1.fits"]
        )
        .is_empty()
    );
}

#[test]
fn a_file_replaces_only_one_missing_frame() {
    // Both frames were named alike in different folders; one candidate cannot serve both.
    let found = matches(
        &["/old/a/frame1.fits", "/old/b/frame1.fits"],
        &["/new/a/frame1.fits"],
    );
    assert_eq!(
        found.iter().map(|m| m.missing.clone()).collect::<Vec<_>>(),
        [url("/old/a/frame1.fits")]
    );
}

#[test]
fn ignores_candidates_with_another_name() {
    assert!(matches(&["/old/a.fits"], &["/new/b.fits"]).is_empty());
}

// MARK: On disk

#[test]
fn relinks_a_project_after_its_frames_moved_and_keeps_what_it_knew_about_them() {
    let root = TempDir::new();
    let old = root.join("old");
    let light = write("light-1.fits", &old.join("lights"), FrameType::Light);
    let dark = write("dark-1.fits", &old.join("darks"), FrameType::Dark);
    let mut project = FrameProject::new("Moved");
    add_frames(&mut project.session, &[light.clone(), dark.clone()]);
    // The user moved the dark to the flats and left the light out of the stack.
    project
        .session
        .move_frames(&paths(&[&dark]), FrameGroup::Flats);
    project.set_excluded(&paths(&[&light]), true);

    let folder = ProjectFolder::new(root.join("project"));
    project.write(&folder, &NoBookmarks).unwrap();
    let moved = root.join("new");
    std::fs::rename(&old, &moved).unwrap();

    let mut reopened = FrameProject::open(&folder, &NoBookmarks, &Zone::utc()).unwrap();
    assert_eq!(reopened.missing.len(), 2);

    let found = find(&reopened, &moved);
    assert_eq!(reopened.relink(&found), 2);

    assert!(reopened.missing.is_empty());
    let new_light = moved.join("lights/light-1.fits");
    assert_eq!(
        common::urls_of(&reopened.session, FrameGroup::Lights),
        std::slice::from_ref(&new_light)
    );
    assert_eq!(
        common::urls_of(&reopened.session, FrameGroup::Flats),
        [moved.join("darks/dark-1.fits")]
    );
    assert!(reopened.is_excluded(&new_light));
    assert!(!reopened.is_excluded(&light));
}

#[test]
fn a_frame_nobody_finds_stays_missing() {
    let root = TempDir::new();
    let light = write("light-1.fits", &root.join("old"), FrameType::Light);
    let mut project = FrameProject::new("Gone");
    add_frames(&mut project.session, std::slice::from_ref(&light));
    let folder = ProjectFolder::new(root.join("project"));
    project.write(&folder, &NoBookmarks).unwrap();
    std::fs::remove_file(&light).unwrap();

    let mut reopened = FrameProject::open(&folder, &NoBookmarks, &Zone::utc()).unwrap();
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let found = find(&reopened, &empty);
    assert_eq!(reopened.relink(&found), 0);
    assert_eq!(reopened.missing.len(), 1);
}

#[test]
fn relink_moves_the_keep_mark_and_the_session_assignment_to_the_new_file() {
    let root = TempDir::new();
    let moved = root.join("new");
    write("light-1.fits", &moved, FrameType::Light);
    let old = url("/gone/light-1.fits");
    let mut project = FrameProject::new("Scoped");
    project.missing = vec![MissingFrame::new(&old, FrameGroup::Lights)];
    project.kept = paths(&[&old]);
    project
        .capture_scopes
        .insert(old.clone(), CaptureScope::session("manual-x"));

    let found = find(&project, &moved);
    let new = found[0].frame.url.clone();
    assert_eq!(project.relink(&found), 1);

    assert_eq!(
        common::urls_of(&project.session, FrameGroup::Lights),
        std::slice::from_ref(&new)
    );
    assert!(project.is_kept(&new) && !project.is_kept(&old));
    assert_eq!(
        project.capture_scopes.get(&new),
        Some(&CaptureScope::session("manual-x"))
    );
    assert_eq!(project.capture_scopes.get(&old), None);
}

#[test]
fn relink_skips_a_file_that_is_a_loaded_frame_already() {
    let root = TempDir::new();
    let moved = root.join("new");
    let loaded = write("light-1.fits", &moved, FrameType::Light);
    let old = url("/gone/light-1.fits");
    let mut project = FrameProject::new("Twice");
    project.missing = vec![MissingFrame::new(&old, FrameGroup::Lights)];
    project.kept = paths(&[&old]);
    project
        .capture_scopes
        .insert(old.clone(), CaptureScope::session("manual-x"));
    add_frames(&mut project.session, &[loaded]);

    let found = find(&project, &moved);
    assert_eq!(found.len(), 1);
    assert_eq!(project.relink(&found), 0);

    // The missing frame stays missing with what the project knew about it, and the loaded frame is not doubled.
    assert_eq!(
        project
            .missing
            .iter()
            .map(|f| f.url.clone())
            .collect::<Vec<_>>(),
        std::slice::from_ref(&old)
    );
    assert_eq!(project.session[FrameGroup::Lights].len(), 1);
    assert!(project.is_kept(&old));
    assert_eq!(
        project.capture_scopes.get(&old),
        Some(&CaptureScope::session("manual-x"))
    );
}
