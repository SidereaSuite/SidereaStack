//! The rules of a project's workspace file (SIDEREA-250, Swift: `ProjectWorkspacePolicyTests`, `ProjectWorkspaceSessionFileTests`).

use std::fs;
use std::path::{Path, PathBuf};

use stack_core::ImageBuffer;
use stack_session::{
    CanvasRect, CanvasSessionFile, CanvasSessionWindow, CanvasWindow, EditProject, EditProjectFile,
    EditSource,
    ProjectWorkspaceAction::{Delete, Skip, Write},
    ProjectWorkspacePolicy, ProjectWorkspaceSource, SessionKind, ViewState,
};
use uuid::Uuid;

#[test]
fn a_manual_save_writes_the_windows() {
    let mut policy = ProjectWorkspacePolicy::new();
    assert_eq!(policy.decide(false, true, "frames"), Write);
}

#[test]
fn no_window_and_nothing_else_to_keep_deletes_the_file() {
    let mut policy = ProjectWorkspacePolicy::new();
    assert_eq!(policy.decide(true, false, "frames"), Delete);
    assert_eq!(policy.decide(false, false, "frames"), Delete);
}

#[test]
fn no_window_but_another_step_still_writes_so_the_step_comes_back() {
    let mut policy = ProjectWorkspacePolicy::new();
    assert_eq!(policy.decide(true, false, "stack"), Write);
}

#[test]
fn an_automatic_save_while_restoring_is_skipped_even_without_windows() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.begin_restore(SessionKind::ProjectWorkspace);
    assert_eq!(policy.decide(true, false, "frames"), Skip);
    assert_eq!(policy.decide(true, true, "linear"), Skip);
}

#[test]
fn attaching_to_a_project_with_a_workspace_file_holds_autosave_before_the_restore_starts() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.attach(true);
    assert_eq!(policy.decide(true, false, "frames"), Skip);
    policy.begin_restore(SessionKind::ProjectWorkspace);
    policy.end_restore(SessionKind::ProjectWorkspace, false);
    assert_eq!(policy.decide(true, false, "frames"), Delete);
}

#[test]
fn attaching_to_a_project_without_a_workspace_file_does_not_hold_autosave() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.attach(false);
    assert_eq!(policy.decide(true, true, "frames"), Write);
}

#[test]
fn a_restore_with_problems_keeps_autosave_off_until_a_manual_save() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.begin_restore(SessionKind::ProjectWorkspace);
    policy.end_restore(SessionKind::ProjectWorkspace, true);
    assert_eq!(policy.decide(true, true, "frames"), Skip);
    assert_eq!(policy.decide(true, false, "frames"), Skip);
    // The person saves the project themselves: that replaces the file and brings autosave back.
    assert_eq!(policy.decide(false, true, "frames"), Write);
    assert_eq!(policy.decide(true, true, "frames"), Write);
}

#[test]
fn a_workspace_that_cannot_be_read_keeps_autosave_off_and_ends_the_restore() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.attach(true);
    policy.read_failed(SessionKind::ProjectWorkspace);
    assert!(!policy.is_restoring());
    assert_eq!(policy.decide(true, false, "frames"), Skip);
    assert_eq!(policy.decide(false, false, "frames"), Delete);
}

#[test]
fn attaching_to_another_project_lifts_the_suspension_of_the_last_one() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.read_failed(SessionKind::ProjectWorkspace);
    policy.attach(false);
    assert_eq!(policy.decide(true, true, "frames"), Write);
}

#[test]
fn an_ordinary_session_never_holds_or_suspends_the_autosave_of_the_project() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.begin_restore(SessionKind::Ordinary);
    assert!(!policy.is_restoring());
    policy.end_restore(SessionKind::Ordinary, true);
    assert!(!policy.is_autosave_suspended());
    policy.read_failed(SessionKind::Ordinary);
    assert!(!policy.is_autosave_suspended());
    assert_eq!(policy.decide(true, true, "frames"), Write);
}

#[test]
fn an_ordinary_session_that_fails_during_a_project_restore_does_not_end_it() {
    let mut policy = ProjectWorkspacePolicy::new();
    policy.attach(true);
    policy.end_restore(SessionKind::Ordinary, false);
    policy.read_failed(SessionKind::Ordinary);
    assert!(policy.is_restoring());
    assert_eq!(policy.decide(true, false, "frames"), Skip);
}

#[test]
fn only_a_project_workspace_has_a_project_folder() {
    let workspace = Path::new("/tmp/M31/workspace.sidereasession");
    assert_eq!(
        SessionKind::ProjectWorkspace.project_folder_of(workspace),
        Some(PathBuf::from("/tmp/M31"))
    );
    assert_eq!(SessionKind::Ordinary.project_folder_of(workspace), None);
}

// MARK: Source

fn folder() -> &'static Path {
    Path::new("/tmp/M31")
}

fn file(path: &str, relative: Option<&str>) -> ProjectWorkspaceSource {
    ProjectWorkspaceSource::File {
        file: PathBuf::from(path),
        path: relative.unwrap_or(path).to_owned(),
        is_project_relative: relative.is_some(),
    }
}

fn choose(
    file: Option<&str>,
    result: Option<&str>,
    folder: Option<&Path>,
) -> ProjectWorkspaceSource {
    ProjectWorkspaceSource::choose(file.map(Path::new), result.map(Path::new), folder)
}

#[test]
fn a_window_with_a_file_keeps_that_file_with_its_absolute_path() {
    assert_eq!(
        choose(Some("/data/light.fits"), None, Some(folder())),
        file("/data/light.fits", None)
    );
}

#[test]
fn a_stack_result_inside_the_project_is_referenced_relative_to_the_project_folder() {
    assert_eq!(
        choose(None, Some("/tmp/M31/results/stack 1.fits"), Some(folder())),
        file(
            "/tmp/M31/results/stack 1.fits",
            Some("results/stack 1.fits")
        )
    );
    // A result opened from the results list has its file as the window's file: the same rule.
    assert_eq!(
        choose(Some("/tmp/M31/results/stack 1.fits"), None, Some(folder())),
        file(
            "/tmp/M31/results/stack 1.fits",
            Some("results/stack 1.fits")
        )
    );
}

#[test]
fn a_result_outside_or_without_a_project_folder_keeps_its_absolute_path() {
    let outside = "/tmp/M31-copy/results/stack.fits";
    assert_eq!(
        choose(None, Some(outside), Some(folder())),
        file(outside, None)
    );
    let inside = "/tmp/M31/results/stack.fits";
    assert_eq!(choose(None, Some(inside), None), file(inside, None));
    // A folder whose name only starts like the project folder is not inside it.
    let near = "/tmp/M31x/results/stack.fits";
    assert_eq!(choose(None, Some(near), Some(folder())), file(near, None));
}

#[test]
fn a_file_wins_over_a_result_file_and_an_image_with_neither_is_embedded() {
    assert_eq!(
        choose(
            Some("/data/light.fits"),
            Some("/tmp/M31/results/stack.fits"),
            Some(folder())
        ),
        file("/data/light.fits", None)
    );
    assert_eq!(
        choose(None, None, Some(folder())),
        ProjectWorkspaceSource::Embedded
    );
    assert!(ProjectWorkspaceSource::Embedded.embeds_pixels());
}

#[test]
fn a_restored_result_stays_relative_on_the_next_save() {
    let first = choose(None, Some("/tmp/M31/results/stack.fits"), Some(folder()));
    let ProjectWorkspaceSource::File { path, .. } = first else {
        panic!("expected a file source")
    };
    let restored = ProjectWorkspaceSource::absolute_path(&path, Some(folder())).unwrap();
    assert_eq!(
        choose(Some(&restored), None, Some(folder())),
        file("/tmp/M31/results/stack.fits", Some("results/stack.fits"))
    );
}

#[test]
fn relative_paths_resolve_against_the_project_folder_and_absolute_ones_stay() {
    let resolve =
        |path: &str, folder: Option<&Path>| ProjectWorkspaceSource::absolute_path(path, folder);
    // Joined with the separator of the system, so the paths are compared as paths.
    assert_eq!(
        resolve("results/a.fits", Some(folder())).map(PathBuf::from),
        Some(PathBuf::from("/tmp/M31/results/a.fits"))
    );
    assert_eq!(
        resolve("/data/a.fits", Some(folder())).as_deref(),
        Some("/data/a.fits")
    );
    assert_eq!(resolve("results/a.fits", None), None);
    // A path from a file someone else may have written never leaves the project folder.
    assert_eq!(resolve("../other/a.fits", Some(folder())), None);
}

#[cfg(not(windows))]
#[test]
fn a_colon_in_a_relative_name_does_not_make_the_path_absolute() {
    // The project "M42/43" is the folder "M42:43" in POSIX paths, so a result file name carries a colon.
    let chosen = choose(
        None,
        Some("/tmp/M31/results/M42:43-20261115-220000Z.fits"),
        Some(folder()),
    );
    let ProjectWorkspaceSource::File {
        path,
        is_project_relative,
        ..
    } = chosen
    else {
        panic!("expected a file source")
    };
    assert!(is_project_relative);
    assert_eq!(path, "results/M42:43-20261115-220000Z.fits");
    assert_eq!(
        ProjectWorkspaceSource::absolute_path(&path, Some(folder())).as_deref(),
        Some("/tmp/M31/results/M42:43-20261115-220000Z.fits")
    );
}

#[test]
fn absolute_paths_of_any_system_stay_as_they_are() {
    for path in [
        "/data/a.fits",
        "C:\\Astro\\a.fits",
        "c:/Astro/a.fits",
        "\\\\server\\share\\a.fits",
    ] {
        assert_eq!(
            ProjectWorkspaceSource::absolute_path(path, Some(folder())).as_deref(),
            Some(path)
        );
    }
}

#[test]
fn a_relative_path_that_leaves_the_folder_or_is_malformed_is_rejected() {
    for path in [
        "",
        ".",
        "./a.fits",
        "a//b.fits",
        "a/../../b.fits",
        "a/b/",
        "a\\b.fits",
        "a\0b.fits",
    ] {
        assert_eq!(
            ProjectWorkspaceSource::absolute_path(path, Some(folder())),
            None,
            "{path:?}"
        );
    }
}

// MARK: Session file

fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-workspace-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn window(title: Option<&str>) -> CanvasSessionWindow {
    CanvasSessionWindow {
        window: CanvasWindow::new(Uuid::new_v4(), CanvasRect::new(0.0, 0.0, 320.0, 240.0)),
        view: ViewState {
            magnification: 1.0,
            is_fit: true,
            center_x: 0.5,
            center_y: 0.5,
        },
        title: title.map(str::to_owned),
        desktop: 0,
    }
}

fn write_workspace(
    root: &Path,
    windows: &[CanvasSessionWindow],
    sources: &[(EditSource, Option<ImageBuffer>)],
    active_step: Option<&str>,
) -> PathBuf {
    let url = root.join("workspace.sidereasession");
    CanvasSessionFile::write(
        windows,
        None,
        1,
        0,
        &[],
        active_step,
        &url,
        |index, _, folder| {
            let (source, original) = &sources[index];
            let project = EditProject {
                source: source.clone(),
                steps: vec![],
                painted_mask: None,
            };
            EditProjectFile::write(&project, original.as_ref(), folder)
                .map_err(|error| std::io::Error::other(error.to_string()))
        },
    )
    .unwrap();
    url
}

#[test]
fn a_window_that_refers_to_a_result_file_round_trips_without_embedded_pixels() {
    let root = scratch("result");
    let chosen =
        ProjectWorkspaceSource::choose(None, Some(&root.join("results/stack.fits")), Some(&root));
    assert!(!chosen.embeds_pixels());
    let source = EditProject::source_from(&chosen, false);
    let url = write_workspace(&root, &[window(Some("Stack 1"))], &[(source, None)], None);
    let read = CanvasSessionFile::read(&url).unwrap();
    let placement = &read.placements[0];
    assert_eq!(placement.title.as_deref(), Some("Stack 1"));
    let project = EditProjectFile::read(&placement.edit_project_path).unwrap();
    assert_eq!(
        project.source,
        EditSource::File {
            path: "results/stack.fits".to_owned(),
            bookmark: None,
            raw_sensor_data: false
        }
    );
    assert!(!placement.edit_project_path.join("original.fits").exists());
}

#[test]
fn a_window_without_any_file_embeds_its_pixels_in_the_session() {
    let root = scratch("embedded");
    let chosen = ProjectWorkspaceSource::choose(None, None, Some(&root));
    assert!(chosen.embeds_pixels());
    let pixels = ImageBuffer::filled(1, 1, 1, 0.5).unwrap();
    let url = write_workspace(
        &root,
        &[window(None)],
        &[(EditProject::source_from(&chosen, false), Some(pixels))],
        None,
    );
    let placement = &CanvasSessionFile::read(&url).unwrap().placements[0];
    assert_eq!(
        EditProjectFile::read(&placement.edit_project_path)
            .unwrap()
            .source,
        EditSource::Embedded
    );
    assert!(placement.edit_project_path.join("original.fits").is_file());
}

#[test]
fn a_relative_result_path_follows_the_project_folder_to_where_it_was_copied() {
    let root = scratch("copied");
    let original_folder = root.join("M31");
    let copy = root.join("M31 copy");
    let result = copy.join("results/stack.fits");
    fs::create_dir_all(result.parent().unwrap()).unwrap();
    fs::write(&result, b"x").unwrap();
    // Saved in the original project; the folder was then copied (Save Project As) and the original removed.
    let chosen = ProjectWorkspaceSource::choose(
        None,
        Some(&original_folder.join("results/stack.fits")),
        Some(&original_folder),
    );
    let source = EditProject::source_from(&chosen, false);
    fs::create_dir_all(&copy).unwrap();
    let url = write_workspace(&copy, &[window(None)], &[(source, None)], None);
    let placement = &CanvasSessionFile::read(&url).unwrap().placements[0];
    let project = EditProjectFile::read(&placement.edit_project_path).unwrap();
    let found = EditProjectFile::original_path(&project, &placement.edit_project_path, Some(&copy))
        .unwrap();
    assert_eq!(found, result);
}

#[test]
fn the_active_step_is_written_and_read_back_and_a_session_without_windows_can_carry_it() {
    let root = scratch("step");
    let url = write_workspace(&root, &[], &[], Some("stretch"));
    let read = CanvasSessionFile::read(&url).unwrap();
    assert_eq!(read.active_step.as_deref(), Some("stretch"));
    assert!(read.placements.is_empty());
    let without = write_workspace(&scratch("no-step"), &[], &[], None);
    assert_eq!(CanvasSessionFile::read(&without).unwrap().active_step, None);
}
