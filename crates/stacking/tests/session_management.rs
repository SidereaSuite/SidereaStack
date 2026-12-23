//! Swift: `SessionManagementTests` (rename, merge, exclude, delete, lights without a flat) and `SessionNotesTests`
//! (`SessionNotesEditingTests`). The parts of those suites that read the calibration sets, the pipeline steps, the overview, the
//! frame listing or the warnings are the other agents' areas (calibration, checks, listing) and are not repeated here.

mod common;
mod session_support;

use std::collections::BTreeSet;

use session_support::*;
use stack_core::FrameType;
use stack_stacking::{
    CaptureScope, CaptureSession, FlatOverrideKey, FrameGroup, FrameProject, MasterChoice,
    MasterKind, MasterSlot, MissingFrame,
};

fn dark_slot(exposure: &str, session: Option<&str>) -> MasterSlot {
    MasterSlot::new(MasterKind::Dark, Some(exposure), session)
}

fn flat_slot(filter: &str, session: Option<&str>) -> MasterSlot {
    MasterSlot::new(MasterKind::Flat, Some(filter), session)
}

fn record(id: &str, night: Option<&str>, name: Option<&str>) -> CaptureSession {
    let mut session = CaptureSession::new(id);
    session.night = night.map(str::to_string);
    session.name = name.map(str::to_string);
    session
}

fn key(session: &str, filter: Option<&str>) -> FlatOverrideKey {
    FlatOverrideKey::new(session, filter)
}

// MARK: - Rename

#[test]
fn a_renamed_night_keeps_its_id_and_gets_the_name_as_title() {
    let mut sample = two_nights();
    let scopes_before = sample.capture_scope_map();
    sample.rename_session(NIGHT_A, Some("  Dark site  "));

    assert_eq!(
        sample.title_of(&CaptureScope::session(NIGHT_A)),
        "Dark site"
    );
    assert_eq!(sample.title_of(&CaptureScope::session(NIGHT_B)), TITLE_B);
    assert_eq!(ids_of(&sample), vec![NIGHT_A, NIGHT_B]);
    assert_eq!(sample.capture_scope_map(), scopes_before);
    assert_eq!(
        sample.capture_sessions,
        vec![record(NIGHT_A, Some("2026-04-20"), Some("Dark site"))]
    );
    // The stack reads the new title; the session behind it is the same.
    let stacked = sample.stacked_session();
    assert_eq!(
        stacked.session_map.titles.get(NIGHT_A).map(String::as_str),
        Some("Dark site")
    );
}

#[test]
fn an_empty_name_goes_back_to_the_date_and_drops_the_record() {
    let mut sample = two_nights();
    sample.rename_session(NIGHT_A, Some("Dark site"));
    assert_eq!(sample.capture_sessions.len(), 1);
    sample.rename_session(NIGHT_A, Some("   "));

    assert_eq!(sample.title_of(&CaptureScope::session(NIGHT_A)), TITLE_A);
    assert!(sample.capture_sessions.is_empty());

    sample.rename_session(NIGHT_A, Some("Again"));
    assert_eq!(sample.capture_sessions.len(), 1);
    sample.rename_session(NIGHT_A, None);
    assert!(sample.capture_sessions.is_empty());
}

#[test]
fn a_renamed_night_keeps_its_exclusion_record_when_the_name_is_reset() {
    let mut sample = two_nights();
    sample.set_session_excluded(NIGHT_A, true);
    sample.rename_session(NIGHT_A, Some("Dark site"));
    sample.rename_session(NIGHT_A, None);
    let mut expected = record(NIGHT_A, Some("2026-04-20"), None);
    expected.is_excluded = true;
    assert_eq!(sample.capture_sessions, vec![expected]);
}

#[test]
fn no_date_and_all_sessions_cannot_be_renamed_and_a_hand_made_session_keeps_its_name() {
    let mut sample = project(vec![(
        frame("nod", FrameType::Light, Some("CL"), Some(60.0), None),
        FrameGroup::Lights,
    )]);
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));

    assert!(!sample.can_rename_session(CaptureSession::NO_DATE_ID));
    assert!(!sample.can_rename_session("all"));
    assert!(sample.can_rename_session(&trip.id));
    assert!(sample.can_rename_session(NIGHT_A));

    sample.rename_session(CaptureSession::NO_DATE_ID, Some("Mystery"));
    sample.rename_session(&trip.id, Some(""));
    assert_eq!(sample.capture_sessions, vec![trip.clone()]);
    assert_eq!(
        sample.title_of(&CaptureScope::session(CaptureSession::NO_DATE_ID)),
        "No Date"
    );
    sample.rename_session(&trip.id, Some("Holiday"));
    assert_eq!(sample.title_of(&CaptureScope::session(&trip.id)), "Holiday");

    // A record that happens to carry the id of All Sessions does not make it a session of its own.
    let odd = sample.add_session("Odd", Some("all".to_string()));
    assert!(!sample.can_rename_session(&odd.id));
}

#[test]
fn a_night_without_lights_cannot_be_renamed_and_writes_no_record() {
    let mut sample = two_nights();
    // A late edit of a window that has lost the session writes nothing.
    sample.rename_session("night-2026-05-01", Some("Ghost"));
    assert!(sample.capture_sessions.is_empty());
}

// MARK: - Merge

#[test]
fn the_frames_of_all_groups_move_into_the_target_and_the_source_is_gone() {
    let mut sample = two_nights();
    sample.rename_session(NIGHT_A, Some("Dark site"));
    sample.merge_session(NIGHT_A, NIGHT_B);

    let scopes = sample.capture_scope_map();
    let moved: BTreeSet<_> = urls(&lights_cl("la", "2026-04-20"))
        .union(&urls(&flats_cl("fa", "2026-04-20")))
        .cloned()
        .collect();
    for url in &moved {
        assert_eq!(scopes[url], CaptureScope::session(NIGHT_B));
        assert_eq!(sample.capture_scopes[url], CaptureScope::session(NIGHT_B));
    }
    // The darks live in All Sessions and stay there; the groups did not change.
    for url in urls(&darks("d")) {
        assert_eq!(scopes[&url], CaptureScope::all());
    }
    assert_eq!(sample.session[FrameGroup::Lights].len(), 6);
    assert_eq!(sample.session[FrameGroup::Flats].len(), 4);
    assert_eq!(ids_of(&sample), vec![NIGHT_B]);
    // The renamed record of the source went with it.
    assert!(sample.capture_sessions.is_empty());
}

#[test]
fn a_hand_made_source_is_deleted_after_the_merge() {
    let mut sample = two_nights();
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.assign(
        &urls(&lights_cl("la", "2026-04-20")),
        &CaptureScope::session(trip.id.clone()),
    );
    sample.merge_session(&trip.id, NIGHT_B);

    assert!(sample.capture_sessions.is_empty());
    // Night A has no lights any more, and the flats assigned to it do not make it a session.
    assert_eq!(ids_of(&sample), vec![NIGHT_B]);
    assert_eq!(
        sample.scope_of_url(&url("la0")),
        Some(CaptureScope::session(NIGHT_B))
    );
}

#[test]
fn missing_frames_move_too() {
    let mut sample = two_nights();
    let ghost = url("ghost");
    sample
        .missing
        .push(MissingFrame::new(ghost.clone(), FrameGroup::Lights));
    sample.assign(&one(ghost.clone()), &CaptureScope::session(NIGHT_A));
    sample.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(
        sample.capture_scopes[&ghost],
        CaptureScope::session(NIGHT_B)
    );
}

#[test]
fn merging_into_itself_or_into_all_changes_nothing() {
    let mut sample = two_nights();
    let before = sample.clone();
    sample.merge_session(NIGHT_A, NIGHT_A);
    sample.merge_session(NIGHT_A, "all");
    sample.merge_session("all", NIGHT_A);
    assert_eq!(sample, before);
}

#[test]
fn the_master_choices_of_a_merged_session_move_to_the_target_where_it_has_none() {
    let mut sample = two_nights();
    sample.master_choices = [
        (
            flat_slot("CL", Some(NIGHT_A)),
            MasterChoice::Accepted("lib-a".into()),
        ),
        (dark_slot("60", Some(NIGHT_A)), MasterChoice::Declined),
        (
            dark_slot("60", Some(NIGHT_B)),
            MasterChoice::Accepted("lib-dark-b".into()),
        ),
        (
            dark_slot("60", None),
            MasterChoice::Accepted("lib-dark-all".into()),
        ),
    ]
    .into_iter()
    .collect();
    sample.merge_session(NIGHT_A, NIGHT_B);

    // The flat choice goes with the lights; where the target has decided itself, its decision stays and the source's goes.
    let expected = [
        (
            flat_slot("CL", Some(NIGHT_B)),
            MasterChoice::Accepted("lib-a".into()),
        ),
        (
            dark_slot("60", Some(NIGHT_B)),
            MasterChoice::Accepted("lib-dark-b".into()),
        ),
        (
            dark_slot("60", None),
            MasterChoice::Accepted("lib-dark-all".into()),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(sample.master_choices, expected);
}

#[test]
fn a_run_without_a_flat_follows_the_merged_lights_to_a_target_that_has_no_flat() {
    // Night B has no flat for CL (the only flat is night C's), so the lights of A, which run without one, still do after the merge.
    let mut sample = three_nights_flat_in_c();
    sample.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    sample.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(
        sample.flat_overrides,
        BTreeSet::from([key(NIGHT_B, Some("CL"))])
    );

    // The choice of the target stays one choice when both had made it, even though the target has a flat of its own.
    let mut decided = flat_only_in_b();
    decided.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    decided.set_runs_without_flat(true, Some("CL"), NIGHT_B);
    decided.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(
        decided.flat_overrides,
        BTreeSet::from([key(NIGHT_B, Some("CL"))])
    );
}

#[test]
fn a_run_without_a_flat_is_dropped_where_the_target_has_a_flat() {
    // Night C has a flat, which the lights of A would now be divided by along with C's: the source's choice does not override it.
    let mut sample = three_nights_flat_in_c();
    sample.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    sample.merge_session(NIGHT_A, NIGHT_C);
    assert!(sample.flat_overrides.is_empty());

    // The same where the flat is night B's own, in a project of two nights.
    let mut pair = flat_only_in_b();
    pair.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    pair.merge_session(NIGHT_A, NIGHT_B);
    assert!(pair.flat_overrides.is_empty());
}

#[test]
fn the_targets_flat_is_looked_up_per_filter() {
    // Night B has a flat for Ha only: the choice for CL goes along, the one for Ha is dropped.
    let mut sample = project(
        [
            lights_cl("la", "2026-04-20"),
            lights_cl("lb", "2026-04-21"),
            lights("ha", "2026-04-20", 3, Some("Ha")),
            flats("fh", "2026-04-21", 2, Some("Ha")),
            darks("d"),
        ]
        .concat(),
    );
    sample.assign(
        &urls(&flats("fh", "2026-04-21", 2, Some("Ha"))),
        &CaptureScope::session(NIGHT_B),
    );
    sample.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    sample.set_runs_without_flat(true, Some("Ha"), NIGHT_A);
    sample.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(
        sample.flat_overrides,
        BTreeSet::from([key(NIGHT_B, Some("CL"))])
    );
}

// MARK: - Exclude

#[test]
fn an_excluded_session_leaves_the_stack_without_touching_the_frame_flags() {
    let mut sample = two_nights();
    sample.assign(&one(url("d0")), &CaptureScope::session(NIGHT_A));
    sample.set_session_excluded(NIGHT_A, true);

    assert!(sample.is_session_excluded(NIGHT_A) && !sample.is_session_excluded(NIGHT_B));
    assert!(sample.excluded.is_empty());
    let stacked = sample.stacked_session();
    let stacked_urls = |group| -> BTreeSet<_> {
        stacked[group]
            .iter()
            .map(|frame| frame.url.clone())
            .collect()
    };
    assert_eq!(
        stacked_urls(FrameGroup::Lights),
        urls(&lights_cl("lb", "2026-04-21"))
    );
    assert_eq!(
        stacked_urls(FrameGroup::Flats),
        urls(&flats_cl("fb", "2026-04-21"))
    );
    // Of the darks, the one assigned to night A went with it; the two of All Sessions are still there.
    assert_eq!(stacked[FrameGroup::Darks].len(), 2);
    // The frames are still in the project.
    assert_eq!(sample.session[FrameGroup::Lights].len(), 6);
    // One night of lights is left, so the stack looks like a project without sessions.
    assert!(stacked.session_map.is_empty());

    sample.set_session_excluded(NIGHT_A, false);
    assert_eq!(sample.stacked_session()[FrameGroup::Lights].len(), 6);
    assert!(sample.capture_sessions.is_empty());
}

#[test]
fn darks_of_all_sessions_still_calibrate_the_other_sessions() {
    let mut sample = two_nights();
    sample.set_session_excluded(NIGHT_B, true);
    assert_eq!(sample.stacked_session()[FrameGroup::Darks].len(), 3);
}

#[test]
fn a_night_without_date_can_be_excluded() {
    let mut sample = project(
        [
            lights_cl("la", "2026-04-20"),
            vec![(
                frame("nod", FrameType::Light, Some("CL"), Some(60.0), None),
                FrameGroup::Lights,
            )],
        ]
        .concat(),
    );
    sample.set_session_excluded(CaptureSession::NO_DATE_ID, true);
    let mut expected = CaptureSession::new(CaptureSession::NO_DATE_ID);
    expected.is_excluded = true;
    assert_eq!(sample.capture_sessions, vec![expected]);
    assert_eq!(sample.stacked_session()[FrameGroup::Lights].len(), 3);
}

#[test]
fn excluding_all_sessions_or_the_same_state_again_changes_nothing() {
    let mut sample = two_nights();
    let before = sample.clone();
    sample.set_session_excluded("all", true);
    sample.set_session_excluded(NIGHT_A, false);
    assert_eq!(sample, before);
    // A hand-made id without a record is not manageable either.
    sample.set_session_excluded("manual-nobody", true);
    assert_eq!(sample, before);
}

// MARK: - Delete

#[test]
fn only_an_empty_hand_made_session_can_be_deleted() {
    let mut sample = two_nights();
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));
    let busy = sample.add_session("Busy", Some("manual-busy".to_string()));
    sample.assign(
        &urls(&lights_cl("la", "2026-04-20")),
        &CaptureScope::session(busy.id.clone()),
    );

    assert!(sample.can_delete_session(&trip.id));
    assert!(!sample.can_delete_session(&busy.id));
    assert!(!sample.can_delete_session(NIGHT_A));
    assert!(!sample.can_delete_session("all"));

    sample.delete_session(&busy.id);
    sample.delete_session(NIGHT_A);
    assert_eq!(
        sample
            .capture_sessions
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec!["manual-trip", "manual-busy"]
    );
    sample.delete_session(&trip.id);
    assert_eq!(
        sample
            .capture_sessions
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec!["manual-busy"]
    );
}

#[test]
fn a_deleted_session_takes_its_flat_choices_with_it() {
    let mut sample = flat_only_in_b();
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.set_runs_without_flat(true, Some("CL"), &trip.id);
    sample.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    assert_eq!(sample.flat_overrides.len(), 2);
    sample.delete_session(&trip.id);
    // Only the choice of the deleted session goes; the one of another session stays.
    assert_eq!(
        sample.flat_overrides,
        BTreeSet::from([key(NIGHT_A, Some("CL"))])
    );
}

#[test]
fn a_deleted_session_takes_its_master_choices_with_it() {
    let mut sample = two_nights();
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.master_choices = [
        (
            flat_slot("CL", Some(&trip.id)),
            MasterChoice::Accepted("lib-trip".into()),
        ),
        (dark_slot("60", Some(&trip.id)), MasterChoice::Declined),
        (
            flat_slot("CL", Some(NIGHT_A)),
            MasterChoice::Accepted("lib-a".into()),
        ),
        (
            dark_slot("60", None),
            MasterChoice::Accepted("lib-all".into()),
        ),
    ]
    .into_iter()
    .collect();
    sample.delete_session(&trip.id);
    let expected = [
        (
            flat_slot("CL", Some(NIGHT_A)),
            MasterChoice::Accepted("lib-a".into()),
        ),
        (
            dark_slot("60", None),
            MasterChoice::Accepted("lib-all".into()),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(sample.master_choices, expected);
}

// MARK: - Lights without a flat

#[test]
fn resetting_goes_back_to_the_automatic_flat() {
    let mut sample = flat_only_in_b();
    sample.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    assert_eq!(sample.flat_overrides.len(), 1);
    sample.set_runs_without_flat(false, Some("CL"), NIGHT_A);
    assert!(sample.flat_overrides.is_empty());
}

#[test]
fn a_flat_choice_compares_the_filter_trimmed_and_ignoring_case_and_all_sessions_has_none() {
    let mut sample = flat_only_in_b();
    sample.set_runs_without_flat(true, Some(" Cl "), NIGHT_A);
    sample.set_runs_without_flat(true, None, NIGHT_B);
    sample.set_runs_without_flat(true, Some("CL"), "all");
    assert_eq!(
        sample.flat_overrides,
        BTreeSet::from([key(NIGHT_A, Some("cl")), key(NIGHT_B, None)])
    );
    sample.set_runs_without_flat(false, Some("cL"), NIGHT_A);
    assert_eq!(sample.flat_overrides, BTreeSet::from([key(NIGHT_B, None)]));
}

#[test]
fn a_choice_for_a_session_the_stack_does_not_have_is_ignored() {
    let mut excluded = flat_only_in_b();
    excluded.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    excluded.set_session_excluded(NIGHT_A, true);
    assert!(
        excluded
            .stacked_session()
            .session_map
            .without_flat
            .is_empty()
    );
}

// MARK: - Notes (SIDEREA-109)

fn two_night_lights() -> FrameProject {
    project(vec![
        (
            frame(
                "la",
                FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-04-20T22:00:00"),
            ),
            FrameGroup::Lights,
        ),
        (
            frame(
                "lb",
                FrameType::Light,
                Some("CL"),
                Some(60.0),
                Some("2026-04-21T22:00:00"),
            ),
            FrameGroup::Lights,
        ),
    ])
}

fn noted(id: &str, night: Option<&str>, name: Option<&str>, notes: &str) -> CaptureSession {
    let mut session = record(id, night, name);
    session.notes = Some(notes.to_string());
    session
}

#[test]
fn a_note_on_a_night_without_a_record_makes_one_and_an_empty_note_takes_it_away() {
    let mut sample = two_night_lights();
    sample.set_session_notes(NIGHT_A, Some("  Haze after 02:00 \n"));
    assert_eq!(
        sample.capture_sessions,
        vec![noted(NIGHT_A, Some("2026-04-20"), None, "Haze after 02:00")]
    );
    assert_eq!(sample.session_notes(NIGHT_A), "Haze after 02:00");

    sample.set_session_notes(NIGHT_A, Some("   "));
    assert!(sample.capture_sessions.is_empty());
}

#[test]
fn a_record_that_says_something_else_survives_without_a_note() {
    let mut sample = two_night_lights();
    sample.rename_session(NIGHT_A, Some("Garden"));
    sample.set_session_notes(NIGHT_A, Some("Haze"));
    sample.set_session_notes(NIGHT_A, None);
    assert_eq!(
        sample.capture_sessions,
        vec![record(NIGHT_A, Some("2026-04-20"), Some("Garden"))]
    );

    sample.rename_session(NIGHT_A, None);
    sample.set_session_notes(NIGHT_A, Some("Haze"));
    sample.set_session_excluded(NIGHT_A, true);
    sample.set_session_notes(NIGHT_A, None);
    assert!(sample.is_session_excluded(NIGHT_A) && sample.capture_sessions.len() == 1);
}

#[test]
fn clearing_the_name_of_a_night_keeps_its_note() {
    let mut sample = two_night_lights();
    sample.rename_session(NIGHT_A, Some("Garden"));
    sample.set_session_notes(NIGHT_A, Some("Haze"));
    sample.rename_session(NIGHT_A, Some(""));
    assert_eq!(sample.session_name(NIGHT_A), None);
    assert_eq!(sample.session_notes(NIGHT_A), "Haze");
}

#[test]
fn renaming_keeps_the_note() {
    let mut sample = two_night_lights();
    sample.set_session_notes(NIGHT_A, Some("Haze"));
    sample.rename_session(NIGHT_A, Some("Garden"));
    assert_eq!(sample.session_notes(NIGHT_A), "Haze");
    assert_eq!(sample.session_name(NIGHT_A).as_deref(), Some("Garden"));
}

#[test]
fn merging_appends_the_note_of_the_source_in_front_of_the_targets() {
    let mut sample = two_night_lights();
    sample.set_session_notes(NIGHT_A, Some("From A"));
    sample.set_session_notes(NIGHT_B, Some("From B"));
    sample.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(sample.session_notes(NIGHT_B), "From A\n\nFrom B");
    assert!(sample.session_notes(NIGHT_A).is_empty());
    assert_eq!(
        sample
            .capture_sessions
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        vec![NIGHT_B]
    );
}

#[test]
fn merging_an_unnoted_source_leaves_the_targets_note_and_record_alone() {
    let mut sample = two_night_lights();
    sample.set_session_notes(NIGHT_B, Some("From B"));
    sample.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(sample.session_notes(NIGHT_B), "From B");

    let mut plain = two_night_lights();
    plain.merge_session(NIGHT_A, NIGHT_B);
    assert!(plain.capture_sessions.is_empty());
}

#[test]
fn merging_a_noted_source_into_an_unnoted_target_gives_it_the_note() {
    let mut sample = two_night_lights();
    sample.set_session_notes(NIGHT_A, Some("From A"));
    sample.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(
        sample.capture_sessions,
        vec![noted(NIGHT_B, Some("2026-04-21"), None, "From A")]
    );
}

#[test]
fn deleting_a_session_takes_its_note_along() {
    let mut sample = two_night_lights();
    sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.set_session_notes("manual-trip", Some("Borrowed lens"));
    sample.delete_session("manual-trip");
    assert!(sample.capture_sessions.is_empty());
    assert!(sample.session_notes("manual-trip").is_empty());
}

#[test]
fn a_note_for_a_session_that_does_not_exist_changes_nothing() {
    let mut sample = two_night_lights();
    let before = sample.clone();
    // All Sessions is no session, and an id nobody made is not one either.
    sample.set_session_notes(CaptureScope::ALL_VALUE, Some("All"));
    sample.set_session_notes("manual-nobody", Some("Ghost"));
    assert_eq!(sample, before);
    assert!(sample.session_notes("manual-nobody").is_empty());
}
