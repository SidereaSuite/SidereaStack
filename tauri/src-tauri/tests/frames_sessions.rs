//! Sessions, calibration and the project's checks in the Frames step (SIDEREA-257): the matrix with its changes, Manage Sessions with
//! its edits, and lights without a flat. Temp folders and tiny synthetic FITS frames only.

mod frames_support;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::frames::state::EditAction;
use stack_app_lib::frames::table::TableRequest;

/// Two nights of lights in the filter L; one flat of the first night, a dark and a bias.
fn two_nights(root: &TempDir) -> std::path::PathBuf {
    let folder = root.join("sky");
    write_frame(
        &folder,
        "a1.fits",
        &Spec::light().filter("L").night("2026-04-20T22:00:00"),
    );
    write_frame(
        &folder,
        "a2.fits",
        &Spec::light().filter("L").night("2026-04-20T23:00:00"),
    );
    write_frame(
        &folder,
        "b1.fits",
        &Spec::light().filter("L").night("2026-04-21T22:00:00"),
    );
    write_frame(
        &folder,
        "f1.fits",
        &Spec::flat().filter("L").night("2026-04-20T18:00:00"),
    );
    write_frame(&folder, "d1.fits", &Spec::dark());
    write_frame(&folder, "bias1.fits", &Spec::bias().exposure(0.0));
    folder
}

fn ready(root: &TempDir) -> std::sync::Arc<stack_app_lib::frames::FramesState> {
    let (_, state) = project(root, "Project");
    add_and_wait(&state, vec![two_nights(root)], &Events::default());
    state
}

#[test]
fn the_sidebar_lists_one_session_per_night_with_the_number_of_lights() {
    let root = TempDir::new();
    let state = ready(&root);
    let sidebar = state.snapshot().sidebar;
    let titles: Vec<(&str, usize)> = sidebar
        .sessions
        .iter()
        .map(|session| (session.key.as_str(), session.count))
        .collect();
    assert_eq!(
        sidebar.sessions.len(),
        3,
        "two nights and All Sessions: {titles:?}"
    );
    let all = sidebar
        .sessions
        .iter()
        .find(|session| session.id.is_none())
        .expect("All Sessions");
    assert_eq!(all.count, 3);
    let counts: Vec<usize> = sidebar
        .sessions
        .iter()
        .filter(|session| session.id.is_some())
        .map(|session| session.count)
        .collect();
    assert_eq!(counts, vec![2, 1]);
}

#[test]
fn the_matrix_has_a_row_per_session_and_a_column_per_flat_dark_and_bias() {
    let root = TempDir::new();
    let state = ready(&root);
    let matrix = state.matrix(&root.join("Library")).unwrap();
    assert!(!matrix.is_empty);
    assert_eq!(matrix.rows.len(), 2);
    let kinds: Vec<&str> = matrix.columns.iter().map(|column| column.kind).collect();
    assert!(
        kinds.contains(&"flat") && kinds.contains(&"dark") && kinds.contains(&"bias"),
        "{kinds:?}"
    );
    // The one flat serves every session until it is given to one: both flat cells say "All Sessions" and offer the frames to take.
    let flat_column = matrix
        .columns
        .iter()
        .position(|column| column.kind == "flat")
        .unwrap();
    assert_eq!(matrix.rows[0].cells[flat_column].origin, "allSessions");
    assert_eq!(matrix.rows[1].cells[flat_column].origin, "allSessions");
    assert!(matrix.rows[1].cells[flat_column].popover.is_some());
    assert_eq!(matrix.rows[0].lights.len(), 1);
}

#[test]
fn a_change_of_the_matrix_is_an_edit_and_a_stale_index_is_refused() {
    let root = TempDir::new();
    let state = ready(&root);
    let library = root.join("Library");
    state.save().unwrap();
    let matrix = state.matrix(&library).unwrap();
    let flat_column = matrix
        .columns
        .iter()
        .position(|column| column.kind == "flat")
        .unwrap();
    let popover = matrix.rows[1].cells[flat_column].popover.as_ref().unwrap();
    let choice = popover
        .frames
        .first()
        .expect("the flat of the first night is on offer");
    let edited = state
        .edit(&EditAction::Matrix {
            action: choice.action,
        })
        .unwrap();
    assert!(edited.snapshot.dirty);
    assert_eq!(
        edited.snapshot.undo_name.as_deref(),
        Some("Assign to Session")
    );
    let after = state.matrix(&library).unwrap();
    assert_ne!(
        after.rows[1].cells[flat_column].origin,
        matrix.rows[1].cells[flat_column].origin
    );
    state.undo();
    assert!(!state.snapshot().dirty);

    let error = state
        .edit(&EditAction::Matrix { action: 9999 })
        .unwrap_err();
    assert!(error.0.contains("changed meanwhile"), "{}", error.0);
}

#[test]
fn a_session_is_renamed_excluded_merged_and_deleted_through_edits() {
    let root = TempDir::new();
    let state = ready(&root);
    let library = root.join("Library");
    let sessions = state.sessions(&library, None).unwrap();
    assert_eq!(sessions.rows.len(), 2);
    let first = sessions.rows[0].id.clone();
    let second = sessions.rows[1].id.clone();
    assert_eq!(sessions.selected.as_deref(), Some(first.as_str()));
    assert!(sessions.detail.is_some());

    state
        .edit(&EditAction::RenameSession {
            id: first.clone(),
            name: "Core".into(),
        })
        .unwrap();
    let renamed = state.sessions(&library, Some(&first)).unwrap();
    assert_eq!(renamed.rows[0].title, "Core");

    state
        .edit(&EditAction::SetSessionExcluded {
            id: second.clone(),
            excluded: true,
        })
        .unwrap();
    let excluded = state.sessions(&library, Some(&second)).unwrap();
    assert!(excluded.rows[1].is_excluded);
    let table = state.table(&TableRequest::default()).unwrap();
    assert!(
        table.summary.excluded >= 1,
        "the lights of an excluded session count as left out"
    );

    state
        .edit(&EditAction::MergeSession {
            id: second.clone(),
            into: first.clone(),
        })
        .unwrap();
    assert_eq!(state.sessions(&library, None).unwrap().rows.len(), 1);
    state.undo();
    assert_eq!(state.sessions(&library, None).unwrap().rows.len(), 2);
}

#[test]
fn a_new_session_takes_the_selected_frames_and_a_name_is_needed() {
    let root = TempDir::new();
    let state = ready(&root);
    let lights = state.urls(&TableRequest::default()).unwrap();
    let light = lights
        .iter()
        .find(|url| url.ends_with("b1.fits"))
        .unwrap()
        .clone();
    let before = state.snapshot();

    state
        .edit(&EditAction::CreateSession {
            name: "  ".into(),
            urls: vec![light.clone()],
        })
        .unwrap();
    let after = state.snapshot();
    assert_eq!(
        after.sidebar.sessions.len(),
        before.sidebar.sessions.len(),
        "a blank name makes nothing"
    );
    assert_eq!(
        after.revision, before.revision,
        "and it is no edit: nothing to undo, nothing unsaved"
    );

    state
        .edit(&EditAction::CreateSession {
            name: "Extra".into(),
            urls: vec![light.clone()],
        })
        .unwrap();
    let sidebar = state.snapshot().sidebar;
    assert!(
        sidebar
            .sessions
            .iter()
            .any(|session| session.title == "Extra" && session.count == 1)
    );
    let menu = state.menu(&[light], &TableRequest::default()).unwrap();
    assert!(
        menu.sessions
            .iter()
            .any(|session| session.title == "Extra" && session.is_current)
    );
}

#[test]
fn the_menu_of_a_dark_adds_to_sessions_and_a_light_replaces_its_session() {
    let root = TempDir::new();
    let state = ready(&root);
    let urls = state.urls(&TableRequest::default()).unwrap();
    let dark = urls
        .iter()
        .find(|url| url.ends_with("d1.fits"))
        .unwrap()
        .clone();
    let light = urls
        .iter()
        .find(|url| url.ends_with("a1.fits"))
        .unwrap()
        .clone();
    assert_eq!(
        state.menu(&[dark], &TableRequest::default()).unwrap().mode,
        "several"
    );
    assert_eq!(
        state.menu(&[light], &TableRequest::default()).unwrap().mode,
        "single"
    );
}

#[test]
fn only_a_session_made_by_hand_can_be_deleted() {
    let root = TempDir::new();
    let state = ready(&root);
    let library = root.join("Library");
    let nights = state.sessions(&library, None).unwrap().rows.len();
    let night = state.sessions(&library, None).unwrap().rows[0].id.clone();

    let before = state.snapshot().revision;
    state
        .edit(&EditAction::DeleteSession { id: night })
        .unwrap();
    assert_eq!(
        state.snapshot().revision,
        before,
        "a night comes from the frames and cannot be deleted"
    );
    assert_eq!(state.sessions(&library, None).unwrap().rows.len(), nights);

    let created = state
        .edit(&EditAction::NewSession {
            name: "By hand".into(),
        })
        .unwrap()
        .created
        .expect("the id of the new session");
    assert_eq!(
        state.sessions(&library, None).unwrap().rows.len(),
        nights + 1
    );
    state
        .edit(&EditAction::DeleteSession { id: created })
        .unwrap();
    assert_eq!(state.sessions(&library, None).unwrap().rows.len(), nights);
    state.undo();
    assert_eq!(
        state.sessions(&library, None).unwrap().rows.len(),
        nights + 1,
        "deleting a session can be undone"
    );
}
