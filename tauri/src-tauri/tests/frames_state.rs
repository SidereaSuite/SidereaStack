//! The project of the Frames step without a window (SIDEREA-257): import with progress and cancel, edits with undo and redo, save and
//! reopen, locating missing frames, the table's filter and sort. Everything lives in temp folders with tiny synthetic FITS frames.

mod frames_support;

use std::path::PathBuf;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::frames::state::{EditAction, FramesEvent};
use stack_app_lib::frames::table::{FilterDto, SortDto, TableRequest};

fn urls(paths: &[&PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

fn groups_of(state: &stack_app_lib::frames::FramesState) -> Vec<(String, usize)> {
    state
        .snapshot()
        .sidebar
        .groups
        .iter()
        .map(|group| (group.group.to_string(), group.count))
        .collect()
}

fn count_of(state: &stack_app_lib::frames::FramesState, group: &str) -> usize {
    groups_of(state)
        .into_iter()
        .find(|(name, _)| name == group)
        .map_or(0, |(_, count)| count)
}

/// A folder with two lights, a dark, a flat and a bias, as the import finds them in one go.
fn sample_frames(root: &TempDir) -> PathBuf {
    let folder = root.join("sky");
    write_frame(
        &folder,
        "l1.fits",
        &Spec::light().filter("L").night("2026-04-20T22:00:00"),
    );
    write_frame(
        &folder,
        "l2.fits",
        &Spec::light()
            .filter("L")
            .exposure(60.0)
            .night("2026-04-20T22:30:00"),
    );
    write_frame(&folder, "d1.fits", &Spec::dark());
    write_frame(
        &folder,
        "f1.fits",
        &Spec::flat().filter("L").night("2026-04-20T18:00:00"),
    );
    write_frame(&folder, "b1.fits", &Spec::bias().exposure(0.0));
    folder
}

#[test]
fn import_sorts_frames_by_their_header_and_reports_progress() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let events = Events::default();
    add_and_wait(&state, vec![sample_frames(&root)], &events);

    let snapshot = state.snapshot();
    assert_eq!(snapshot.total, 5);
    assert_eq!(count_of(&state, "lights"), 2);
    assert_eq!(count_of(&state, "darks"), 1);
    assert_eq!(count_of(&state, "flats"), 1);
    assert_eq!(count_of(&state, "bias"), 1);
    assert!(snapshot.dirty, "an import is a change nobody saved");
    assert!(snapshot.importing.is_none());
    let all = events.all();
    assert!(
        all.iter()
            .any(|event| matches!(event, FramesEvent::Import { running: true, .. }))
    );
    assert!(
        all.iter()
            .any(|event| matches!(event, FramesEvent::Changed))
    );
    assert!(matches!(
        all.last(),
        Some(FramesEvent::ImportFinished { message: None })
    ));
}

#[test]
fn files_that_are_no_frames_are_named_and_known_frames_are_not_added_twice() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let folder = sample_frames(&root);
    std::fs::write(folder.join("notes.fits"), b"this is not a FITS file").unwrap();
    let events = Events::default();
    add_and_wait(&state, vec![folder.clone()], &events);
    let message = events
        .all()
        .into_iter()
        .find_map(|event| match event {
            FramesEvent::ImportFinished { message } => message,
            _ => None,
        })
        .expect("the import names the file it could not read");
    assert!(message.starts_with("Not added: notes.fits."), "{message}");

    add_and_wait(&state, vec![folder], &Events::default());
    assert_eq!(
        state.snapshot().total,
        5,
        "a second import adds nothing that is known"
    );
}

#[test]
fn cancel_keeps_the_frames_read_so_far_and_drops_the_rest() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let folder = root.join("many");
    for index in 0..400 {
        write_frame(
            &folder,
            &format!("l{index:04}.fits"),
            &Spec::light().size(4, 4),
        );
    }
    let events = Events::default();
    let cancelling = {
        let state = std::sync::Arc::clone(&state);
        let inner = events.sink();
        std::sync::Arc::new(move |event: FramesEvent| {
            if matches!(event, FramesEvent::Import { running: true, .. }) {
                state.cancel_import();
            }
            inner(event);
        })
    };
    state.add_frames(vec![folder], cancelling).unwrap();
    state.wait_for_import();

    let total = state.snapshot().total;
    assert!(
        total < 400,
        "the import stopped early, {total} of 400 were added"
    );
    assert!(state.snapshot().importing.is_none());
}

#[test]
fn edits_are_undone_and_redone_and_clean_up_after_a_save() {
    let root = TempDir::new();
    let (folder, state) = project(&root, "Project");
    add_and_wait(&state, vec![sample_frames(&root)], &Events::default());
    let saved = state.save().unwrap();
    assert!(!saved.dirty);
    assert!(!saved.can_undo || saved.undo_name.is_some());

    let request = TableRequest::default();
    let lights = state.urls(&request).unwrap();
    let first = lights[0].clone();
    let edited = state
        .edit(&EditAction::SetExcluded {
            urls: vec![first.clone()],
            excluded: true,
        })
        .unwrap();
    assert!(edited.snapshot.dirty);
    assert_eq!(edited.snapshot.undo_name.as_deref(), Some("Exclude Frames"));
    let rows = state.rows(&request, 0, 10).unwrap();
    assert!(rows.iter().any(|row| row.url == first && row.is_excluded));

    let undone = state.undo();
    assert!(
        !undone.dirty,
        "undoing back to the saved state is clean again"
    );
    assert!(undone.can_redo);
    let redone = state.redo();
    assert!(redone.dirty);

    // Saving writes the exclusion, and a state that opens the folder again sees it.
    state.save().unwrap();
    let again = std::sync::Arc::new(stack_app_lib::frames::FramesState::new(
        root.join("Elsewhere"),
        stack_stacking::time::Zone::utc(),
    ));
    again.follow(Some(&folder)).unwrap();
    let rows = again.rows(&request, 0, 10).unwrap();
    assert!(rows.iter().any(|row| row.url == first && row.is_excluded));
    assert!(!again.snapshot().dirty);
}

#[test]
fn moving_frames_to_another_group_and_removing_them_are_edits() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    add_and_wait(&state, vec![sample_frames(&root)], &Events::default());
    let request = TableRequest {
        filter: FilterDto {
            groups: vec!["darks".into()],
            ..FilterDto::default()
        },
        sort: None,
    };
    let dark = state.urls(&request).unwrap();
    assert_eq!(dark.len(), 1);

    state
        .edit(&EditAction::Move {
            urls: dark.clone(),
            group: "flats".into(),
        })
        .unwrap();
    assert_eq!(count_of(&state, "flats"), 2);
    assert_eq!(count_of(&state, "darks"), 0);
    state.edit(&EditAction::Remove { urls: dark }).unwrap();
    assert_eq!(state.snapshot().total, 4);
    state.undo();
    assert_eq!(state.snapshot().total, 5);
}

#[test]
fn the_table_filters_by_group_and_sorts_by_exposure() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    add_and_wait(&state, vec![sample_frames(&root)], &Events::default());
    let lights = TableRequest {
        filter: FilterDto {
            groups: vec!["lights".into()],
            ..FilterDto::default()
        },
        sort: Some(SortDto {
            key: "exposure".into(),
            ascending: false,
        }),
    };
    let table = state.table(&lights).unwrap();
    assert_eq!(table.count, 2);
    let rows = state.rows(&lights, 0, 2).unwrap();
    assert_eq!(
        rows[0].file_name, "l2.fits",
        "60 s first when sorted descending"
    );
    assert_eq!(rows[1].file_name, "l1.fits");
}

#[test]
fn missing_frames_are_found_again_in_another_folder_as_one_undo_step() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let folder = sample_frames(&root);
    add_and_wait(&state, vec![folder.clone()], &Events::default());
    state.save().unwrap();

    // The files move away; the project then opened from its manifest knows them as missing.
    let moved = root.join("moved");
    std::fs::rename(&folder, &moved).unwrap();
    let project_folder = root.join("Project");
    let reopened = std::sync::Arc::new(stack_app_lib::frames::FramesState::new(
        root.join("Elsewhere"),
        stack_stacking::time::Zone::utc(),
    ));
    reopened.follow(Some(&project_folder)).unwrap();
    assert_eq!(reopened.snapshot().missing_count, 5);

    let found = reopened.locate(root.path()).unwrap();
    assert_eq!(found.missing_count, 0);
    assert_eq!(
        found.relink_note.as_deref(),
        Some("All missing frames were found again.")
    );
    assert_eq!(found.undo_name.as_deref(), Some("Locate Missing Frames"));
    assert_eq!(reopened.undo().missing_count, 5);

    let empty = TempDir::new();
    let error = reopened.locate(empty.path()).unwrap_err();
    assert!(
        error.0.starts_with("None of the 5 missing frames"),
        "{}",
        error.0
    );
}

#[test]
fn frames_are_listed_by_url_for_select_all() {
    let root = TempDir::new();
    let (_, state) = project(&root, "Project");
    let folder = sample_frames(&root);
    add_and_wait(&state, vec![folder.clone()], &Events::default());
    let all = state.urls(&TableRequest::default()).unwrap();
    assert_eq!(all.len(), 5);
    assert!(all.contains(&urls(&[&folder.join("d1.fits")])[0]));
}

// MARK: Time zone

/// One light at 23:30 UTC on 21 April: a night runs from local noon to local noon, so it is the night of the 21st in UTC, of the 22nd
/// in Kiritimati (UTC+14: 13:30 on the 22nd) and of the 20th at UTC-12 (11:30 on the 21st).
fn night_of_the_light(zone: &str) -> Vec<String> {
    let root = TempDir::new();
    let zone = stack_stacking::time::Zone::from_identifier(zone).expect("a bundled zone");
    let (_, state) = frames_support::project_in(&root, "Project", zone);
    let folder = root.join("frames");
    write_frame(
        &folder,
        "light.fits",
        &Spec::light().filter("L").night("2026-04-21T23:30:00"),
    );
    add_and_wait(&state, vec![folder], &Events::default());
    state
        .snapshot()
        .sidebar
        .sessions
        .iter()
        .filter_map(|session| session.id.clone())
        .collect()
}

#[test]
fn a_project_without_a_zone_is_read_in_the_zone_the_app_passes() {
    assert_eq!(night_of_the_light("UTC"), ["night-2026-04-21"]);
    assert_eq!(
        night_of_the_light("Pacific/Kiritimati"),
        ["night-2026-04-22"]
    );
    assert_eq!(night_of_the_light("Etc/GMT+12"), ["night-2026-04-20"]);
}

#[test]
fn a_zone_the_manifest_names_wins_over_the_one_the_app_passes() {
    let root = TempDir::new();
    let berlin = stack_stacking::time::Zone::from_identifier("Europe/Berlin").unwrap();
    let (folder, state) = frames_support::project_in(&root, "Project", berlin);
    assert_eq!(state.snapshot().time_zone, "Europe/Berlin");
    state
        .edit(&EditAction::SetTimeZone {
            identifier: "Asia/Tokyo".to_owned(),
        })
        .unwrap();
    state.save().unwrap();

    let tokyo_zone = stack_stacking::time::Zone::from_identifier("Pacific/Kiritimati").unwrap();
    let again = std::sync::Arc::new(stack_app_lib::frames::FramesState::new(
        root.join("Elsewhere"),
        tokyo_zone,
    ));
    again.follow(Some(&folder)).unwrap();
    assert_eq!(again.snapshot().time_zone, "Asia/Tokyo");
}
