//! Swift: `CaptureSessionTests` (`CaptureSessionModelTests`), `SessionSetsTests` (`SessionsFromLightsTests`,
//! `SessionAssignmentTests`, `SessionEditingWithSetsTests`) and the portable parts of `CaptureClockTests` (`CaptureOrderTests`,
//! `CaptureTextTests`). The night/clock math of `CaptureNightTests` and `CaptureMomentTests` is tested in `time.rs`.

mod common;
mod session_support;

use std::collections::BTreeSet;
use std::path::PathBuf;

use session_support::*;
use stack_core::FrameType;
use stack_stacking::time::{TextStyle, Zone};
use stack_stacking::{
    CaptureScope, CaptureSession, FrameGroup, FrameProject, MasterChoice, MasterKind, MasterSlot,
    MissingFrame, SessionChoiceMode,
};

fn berlin() -> Zone {
    Zone::from_identifier("Europe/Berlin").expect("Berlin")
}

fn undated(name: &str, date_obs: Option<&str>) -> stack_stacking::SessionFrame {
    frame(name, FrameType::Light, None, Some(30.0), date_obs)
}

fn scopes_of(project: &FrameProject, group: FrameGroup) -> Vec<CaptureScope> {
    project
        .entries_in(group)
        .iter()
        .map(|entry| project.scope_of(entry))
        .collect()
}

fn flat_slot(filter: &str, session: Option<&str>) -> MasterSlot {
    MasterSlot::new(MasterKind::Flat, Some(filter), session)
}

// MARK: - CaptureSessionModelTests

#[test]
fn a_set_of_sessions_has_one_key_whatever_the_order_it_was_made_in() {
    let set = set_of(&[NIGHT_B, NIGHT_A]);
    assert_eq!(set, set_of(&[NIGHT_A, NIGHT_B]));
    assert_eq!(set.key(), "night-2026-04-20+night-2026-04-21");
    assert!(set.single_session().is_none() && !set.is_all());
    assert_eq!(CaptureScope::ids_of_key(&set.key()), vec![NIGHT_A, NIGHT_B]);
    assert_eq!(set.replacing(NIGHT_B, None), CaptureScope::session(NIGHT_A));
    assert_eq!(
        set.replacing(NIGHT_B, Some(NIGHT_A)),
        CaptureScope::session(NIGHT_A)
    );
}

#[test]
fn lights_and_unsorted_follow_their_night_flats_darks_and_bias_belong_to_all_sessions() {
    let sample = project(vec![
        (
            frame(
                "light",
                FrameType::Light,
                None,
                Some(30.0),
                Some("2026-04-20T22:00:00"),
            ),
            FrameGroup::Lights,
        ),
        (
            frame(
                "flat",
                FrameType::Flat,
                None,
                Some(30.0),
                Some("2026-04-21T03:00:00"),
            ),
            FrameGroup::Flats,
        ),
        (
            frame(
                "dark",
                FrameType::Dark,
                None,
                Some(30.0),
                Some("2026-04-20T22:00:00"),
            ),
            FrameGroup::Darks,
        ),
        (
            frame(
                "bias",
                FrameType::Bias,
                None,
                Some(30.0),
                Some("2026-04-20T22:00:00"),
            ),
            FrameGroup::Bias,
        ),
        (
            frame(
                "other",
                FrameType::Light,
                None,
                Some(30.0),
                Some("2026-04-22T20:00:00"),
            ),
            FrameGroup::Unsorted,
        ),
    ]);
    assert_eq!(
        scopes_of(&sample, FrameGroup::Lights),
        vec![CaptureScope::session(NIGHT_A)]
    );
    // A flat of another night is no session of its own (SIDEREA-105).
    assert_eq!(
        scopes_of(&sample, FrameGroup::Flats),
        vec![CaptureScope::all()]
    );
    assert_eq!(
        scopes_of(&sample, FrameGroup::Darks),
        vec![CaptureScope::all()]
    );
    assert_eq!(
        scopes_of(&sample, FrameGroup::Bias),
        vec![CaptureScope::all()]
    );
    assert_eq!(
        scopes_of(&sample, FrameGroup::Unsorted),
        vec![CaptureScope::session("night-2026-04-22")]
    );
}

#[test]
fn lights_without_a_readable_date_go_to_no_date_and_calibration_frames_to_all_sessions() {
    let sample = project(vec![
        (undated("light", None), FrameGroup::Lights),
        (
            frame(
                "broken",
                FrameType::Flat,
                None,
                Some(30.0),
                Some("last tuesday"),
            ),
            FrameGroup::Flats,
        ),
        (
            frame("dark", FrameType::Dark, None, Some(30.0), None),
            FrameGroup::Darks,
        ),
    ]);
    assert_eq!(
        scopes_of(&sample, FrameGroup::Lights),
        vec![CaptureScope::session("nodate")]
    );
    assert_eq!(
        scopes_of(&sample, FrameGroup::Flats),
        vec![CaptureScope::all()]
    );
    assert_eq!(
        scopes_of(&sample, FrameGroup::Darks),
        vec![CaptureScope::all()]
    );
}

#[test]
fn the_night_follows_the_projects_time_zone() {
    let morning = undated("light", Some("2026-04-20T09:30:00"));
    let in_utc = project_in(vec![(morning.clone(), FrameGroup::Lights)], Zone::utc());
    assert_eq!(
        scopes_of(&in_utc, FrameGroup::Lights),
        vec![CaptureScope::session("night-2026-04-19")]
    );
    let in_berlin = project_in(vec![(morning, FrameGroup::Lights)], berlin());
    assert_eq!(
        scopes_of(&in_berlin, FrameGroup::Lights),
        vec![CaptureScope::session("night-2026-04-19")]
    );
    // 10:30Z is 12:30 in Berlin: after noon, so the night of that evening.
    let late = undated("late", Some("2026-04-20T10:30:00"));
    let late_berlin = project_in(vec![(late.clone(), FrameGroup::Lights)], berlin());
    assert_eq!(
        scopes_of(&late_berlin, FrameGroup::Lights),
        vec![CaptureScope::session("night-2026-04-20")]
    );
    let late_utc = project_in(vec![(late, FrameGroup::Lights)], Zone::utc());
    assert_eq!(
        scopes_of(&late_utc, FrameGroup::Lights),
        vec![CaptureScope::session("night-2026-04-19")]
    );
}

#[test]
fn a_raw_frames_date_obs_is_the_cameras_wall_clock_so_no_zone_is_applied() {
    // 22:00 on the camera is 22:00, whatever zone the project is in; a FITS frame's 22:00 is UTC.
    let raw = |name: &str, date: &str| {
        frame_with_extension(name, "cr2", FrameType::Light, None, Some(30.0), Some(date))
    };
    let evening = project_in(
        vec![(raw("IMG_0001", "2026-04-20T22:00:00"), FrameGroup::Lights)],
        berlin(),
    );
    assert_eq!(
        scopes_of(&evening, FrameGroup::Lights),
        vec![CaptureScope::session(NIGHT_A)]
    );
    assert!(evening.entries()[0].uses_camera_clock);
    let early = project_in(
        vec![(raw("IMG_0002", "2026-04-20T11:00:00"), FrameGroup::Lights)],
        berlin(),
    );
    assert_eq!(
        scopes_of(&early, FrameGroup::Lights),
        vec![CaptureScope::session("night-2026-04-19")]
    );
    let fits = project_in(
        vec![(
            undated("light", Some("2026-04-20T11:00:00")),
            FrameGroup::Lights,
        )],
        berlin(),
    );
    assert_eq!(
        scopes_of(&fits, FrameGroup::Lights),
        vec![CaptureScope::session(NIGHT_A)]
    );
    assert!(!fits.entries()[0].uses_camera_clock);
}

#[test]
fn assigning_and_going_back_to_the_night_of_capture() {
    let mut sample = project(vec![
        (
            undated("a", Some("2026-04-20T22:00:00")),
            FrameGroup::Lights,
        ),
        (
            undated("b", Some("2026-04-20T23:00:00")),
            FrameGroup::Lights,
        ),
    ]);
    let (a, b) = (url("a"), url("b"));

    sample.assign(&one(a.clone()), &CaptureScope::session("manual-2"));
    assert_eq!(
        sample.scope_of_url(&a),
        Some(CaptureScope::session("manual-2"))
    );
    assert_eq!(
        sample.scope_of_url(&b),
        Some(CaptureScope::session(NIGHT_A))
    );

    sample.assign(
        &BTreeSet::from([a.clone(), b.clone()]),
        &CaptureScope::session("manual-1"),
    );
    assert_eq!(
        sample.scope_of_url(&b),
        Some(CaptureScope::session("manual-1"))
    );

    sample.use_night_of_capture(&one(a.clone()));
    assert_eq!(
        sample.scope_of_url(&a),
        Some(CaptureScope::session(NIGHT_A))
    );
    assert_eq!(
        sample.scope_of_url(&b),
        Some(CaptureScope::session("manual-1"))
    );
    assert_eq!(sample.scope_of_url(&url("unknown")), None);
}

#[test]
fn an_assignment_survives_moving_the_frame_to_another_group_and_ends_with_removing() {
    let mut sample = project(vec![(
        undated("a", Some("2026-04-20T22:00:00")),
        FrameGroup::Lights,
    )]);
    let a = url("a");
    sample.assign(&one(a.clone()), &CaptureScope::session("manual-1"));

    sample.move_frames(&one(a.clone()), FrameGroup::Flats);
    assert_eq!(
        sample.scope_of_url(&a),
        Some(CaptureScope::session("manual-1"))
    );

    sample.remove(&one(a.clone()));
    assert!(sample.capture_scopes.is_empty());
    assert_eq!(sample.scope_of_url(&a), None);
}

#[test]
fn a_missing_frame_keeps_an_assignment_and_otherwise_follows_its_group() {
    let kept = MissingFrame::new("/gone/kept.fits", FrameGroup::Lights);
    let plain = MissingFrame::new("/gone/plain.fits", FrameGroup::Lights);
    let dark = MissingFrame::new("/gone/dark.fits", FrameGroup::Darks);
    let mut sample = FrameProject::new("Gone");
    sample.missing = vec![kept.clone(), plain.clone(), dark.clone()];
    sample.assign(&one(kept.url.clone()), &CaptureScope::session("manual-1"));

    assert_eq!(
        sample.scope_of_url(&kept.url),
        Some(CaptureScope::session("manual-1"))
    );
    assert_eq!(
        sample.scope_of_url(&plain.url),
        Some(CaptureScope::session("nodate"))
    );
    assert_eq!(sample.scope_of_url(&dark.url), Some(CaptureScope::all()));
}

#[test]
fn a_new_session_is_empty_and_listed() {
    let mut sample = project(vec![(
        undated("a", Some("2026-04-20T22:00:00")),
        FrameGroup::Lights,
    )]);
    let created = sample.add_session("  Holiday  ", Some("manual-x".to_string()));

    let mut expected = CaptureSession::new("manual-x");
    expected.name = Some("Holiday".into());
    assert_eq!(created, expected);
    assert_eq!(sample.capture_sessions, vec![created]);
    assert_eq!(ids_of(&sample), vec![NIGHT_A, "manual-x"]);
}

#[test]
fn a_session_made_without_an_id_gets_one_of_its_own_and_a_blank_name_makes_none() {
    let mut sample = FrameProject::new("New");
    assert_eq!(sample.new_session("   "), None);
    assert!(sample.capture_sessions.is_empty());
    let first = sample.new_session("Trip").expect("an id");
    let second = sample.new_session("Trip").expect("an id");
    assert!(first.starts_with("manual-") && first == first.to_lowercase());
    // "manual-" and a UUID: 8-4-4-4-12 hexadecimal digits.
    let parts: Vec<usize> = first["manual-".len()..].split('-').map(str::len).collect();
    assert_eq!(parts, vec![8, 4, 4, 4, 12]);
    assert_ne!(first, second);
    // Version 4 layout: a 4 opens the third group, 8, 9, a or b the fourth, and everything is hexadecimal.
    let groups: Vec<&str> = first["manual-".len()..].split('-').collect();
    assert!(groups[2].starts_with('4'), "{first}");
    assert!(groups[3].starts_with(['8', '9', 'a', 'b']), "{first}");
    assert!(
        groups
            .iter()
            .all(|group| group.chars().all(|c| c.is_ascii_hexdigit()))
    );
}

#[test]
fn the_session_list_holds_the_nights_in_use_in_order_with_no_date_last() {
    let mut sample = project(vec![
        (
            undated("late", Some("2026-04-22T22:00:00")),
            FrameGroup::Lights,
        ),
        (
            undated("early", Some("2026-04-20T22:00:00")),
            FrameGroup::Lights,
        ),
        (
            undated("mid", Some("2026-04-21T22:00:00")),
            FrameGroup::Lights,
        ),
        (
            frame(
                "flat",
                FrameType::Flat,
                None,
                Some(30.0),
                Some("2026-04-23T22:00:00"),
            ),
            FrameGroup::Flats,
        ),
        (undated("none", None), FrameGroup::Lights),
        (
            frame(
                "dark",
                FrameType::Dark,
                None,
                Some(30.0),
                Some("2026-04-01T22:00:00"),
            ),
            FrameGroup::Darks,
        ),
    ]);
    sample.add_session("Trip", Some("manual-x".to_string()));
    // The dark is in All Sessions, which is no session of its own, and neither is the night of the flat.
    assert_eq!(
        ids_of(&sample),
        vec![NIGHT_A, NIGHT_B, NIGHT_C, "manual-x", "nodate"]
    );
}

#[test]
fn a_stored_record_names_a_derived_night() {
    let mut sample = project(vec![(
        undated("a", Some("2026-04-20T22:00:00")),
        FrameGroup::Lights,
    )]);
    let mut record = CaptureSession::new(NIGHT_A);
    record.night = Some("2026-04-20".into());
    record.name = Some("First light".into());
    sample.capture_sessions = vec![record];

    assert_eq!(
        sample
            .session_list()
            .iter()
            .map(CaptureSession::title)
            .collect::<Vec<_>>(),
        vec!["First light"]
    );
    assert_eq!(
        sample.title_of(&CaptureScope::session(NIGHT_A)),
        "First light"
    );
    assert_eq!(sample.title_of(&CaptureScope::all()), "All Sessions");
    assert_eq!(sample.title_of(&CaptureScope::session("nodate")), "No Date");
    assert_eq!(
        sample.title_of(&CaptureScope::session("night-2026-05-01")),
        "1 May 2026"
    );
}

#[test]
fn a_set_of_sessions_is_titled_by_its_sessions_in_list_order() {
    let mut sample = three_nights();
    sample.renaming_for_test(NIGHT_C, "Cabin");
    assert_eq!(
        sample.title_of(&set_of(&[NIGHT_C, NIGHT_A])),
        "20 Apr 2026, Cabin"
    );
    assert_eq!(
        sample.session_ids_of(&set_of(&[NIGHT_C, NIGHT_B, NIGHT_A])),
        vec![NIGHT_A, NIGHT_B, NIGHT_C]
    );
}

/// Names a night through its record, the way the manifest holds it (no listing check).
trait Renaming {
    fn renaming_for_test(&mut self, id: &str, name: &str);
}

impl Renaming for FrameProject {
    fn renaming_for_test(&mut self, id: &str, name: &str) {
        self.rename_session(id, Some(name));
    }
}

#[test]
fn the_sort_key_puts_all_first_then_nights_then_hand_made_then_no_date_then_sets() {
    let mut sample = project(
        [
            lights_cl("la", "2026-04-20"),
            lights_cl("lb", "2026-04-21"),
            vec![(undated("none", None), FrameGroup::Lights)],
        ]
        .concat(),
    );
    sample.add_session("First", Some("manual-1".to_string()));
    sample.add_session("Second", Some("manual-2".to_string()));
    let mut keys = vec![
        CaptureScope::session("nodate"),
        set_of(&[NIGHT_A, NIGHT_B]),
        CaptureScope::session("manual-2"),
        CaptureScope::session(NIGHT_B),
        CaptureScope::session("manual-1"),
        CaptureScope::session(NIGHT_A),
        CaptureScope::all(),
    ];
    keys.sort_by_key(|scope| sample.sort_key_of(scope));
    assert_eq!(
        keys,
        vec![
            CaptureScope::all(),
            CaptureScope::session(NIGHT_A),
            CaptureScope::session(NIGHT_B),
            CaptureScope::session("manual-1"),
            CaptureScope::session("manual-2"),
            CaptureScope::session("nodate"),
            set_of(&[NIGHT_A, NIGHT_B]),
        ]
    );
}

// MARK: - SessionsFromLightsTests

#[test]
fn a_night_with_only_calibration_frames_is_no_session() {
    let sample = project(
        [
            lights_cl("la", "2026-04-20"),
            flats_cl("fx", "2026-04-25"),
            darks_of("d", 60.0, 3, "2026-04-26"),
            bias_frames("b", "2026-04-27", 2),
        ]
        .concat(),
    );
    assert_eq!(ids_of(&sample), vec![NIGHT_A]);
}

#[test]
fn unsorted_frames_and_empty_night_records_make_no_session_either() {
    let mut sample = project(
        [
            lights_cl("la", "2026-04-20"),
            vec![(
                frame(
                    "u",
                    FrameType::Light,
                    None,
                    None,
                    Some("2026-04-23T22:00:00"),
                ),
                FrameGroup::Unsorted,
            )],
        ]
        .concat(),
    );
    // A night nobody shot lights in keeps its name for the day lights come back, but is not listed.
    let mut renamed = CaptureSession::new(NIGHT_B);
    renamed.night = Some("2026-04-21".into());
    renamed.name = Some("Renamed".into());
    let mut excluded = CaptureSession::new(NIGHT_C);
    excluded.night = Some("2026-04-22".into());
    excluded.is_excluded = true;
    sample.capture_sessions = vec![renamed, excluded];
    // The unsorted frame defaults to its night, so its night is listed only through lights: it is no light.
    assert_eq!(ids_of(&sample), vec![NIGHT_A]);

    // Sessions made by hand stay in the list, empty or not.
    sample.add_session("Trip", Some("manual-trip".to_string()));
    assert_eq!(ids_of(&sample), vec![NIGHT_A, "manual-trip"]);
    sample.assign(
        &urls(&lights_cl("la", "2026-04-20")),
        &CaptureScope::session(NIGHT_B),
    );
    assert_eq!(ids_of(&sample), vec![NIGHT_B, "manual-trip"]);
    assert_eq!(
        sample
            .capture_sessions
            .iter()
            .find(|session| session.id == NIGHT_B)
            .and_then(|session| session.name.as_deref()),
        Some("Renamed")
    );
}

#[test]
fn a_flat_of_another_night_is_used_with_one_night_of_lights() {
    // The review of SIDEREA-97/98: the sessions of all groups were counted, so the flat of another night was ignored.
    let sample = project(
        [
            lights_cl("la", "2026-04-20"),
            flats_cl("fb", "2026-04-21"),
            darks("d"),
        ]
        .concat(),
    );
    assert!(sample.stacked_session().session_map.is_empty());
}

#[test]
fn default_scopes_are_the_night_for_lights_and_all_sessions_for_the_rest() {
    let sample = project(
        [
            lights("la", "2026-04-20", 1, Some("CL")),
            flats("fa", "2026-04-20", 1, Some("CL")),
            darks_of("d", 60.0, 1, "2026-04-19"),
            bias_frames("b", "2026-04-19", 1),
        ]
        .concat(),
    );
    let assigned: Vec<CaptureScope> = sample
        .capture_scope_map()
        .into_values()
        .filter(|scope| !scope.is_all())
        .collect();
    assert_eq!(assigned, vec![CaptureScope::session(NIGHT_A)]);
    assert!(sample.capture_scopes.is_empty());
}

// MARK: - SessionAssignmentTests

fn flat_frame(name: &str) -> stack_stacking::SessionFrame {
    frame(name, FrameType::Flat, Some("CL"), None, None)
}

#[test]
fn a_light_takes_exactly_one_session() {
    let mut sample = three_nights();
    let light = url("la0");
    sample.assign(&one(light.clone()), &CaptureScope::all());
    sample.assign(&one(light.clone()), &set_of(&[NIGHT_A, NIGHT_B]));
    // Neither is valid for a light: it keeps its night.
    assert_eq!(
        sample.scope_of_url(&light),
        Some(CaptureScope::session(NIGHT_A))
    );
    assert!(!sample.capture_scopes.contains_key(&light));
    sample.assign(&one(light.clone()), &CaptureScope::session(NIGHT_B));
    assert_eq!(
        sample.scope_of_url(&light),
        Some(CaptureScope::session(NIGHT_B))
    );
}

#[test]
fn a_flat_takes_all_sessions_one_session_or_a_set_and_all_sessions_is_no_assignment() {
    let mut sample = three_nights();
    sample.session.restore(flat_frame("f0"), FrameGroup::Flats);
    let flat = url("f0");
    sample.assign(&one(flat.clone()), &set_of(&[NIGHT_A, NIGHT_B]));
    assert_eq!(
        sample.scope_of_url(&flat),
        Some(set_of(&[NIGHT_A, NIGHT_B]))
    );
    sample.assign(&one(flat.clone()), &CaptureScope::session(NIGHT_C));
    assert_eq!(
        sample.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_C))
    );
    sample.assign(&one(flat.clone()), &CaptureScope::all());
    assert_eq!(sample.scope_of_url(&flat), Some(CaptureScope::all()));
    assert!(!sample.capture_scopes.contains_key(&flat));
}

#[test]
fn assigning_a_url_that_is_not_in_the_project_is_ignored() {
    let mut sample = three_nights();
    sample.assign(&one(url("nobody")), &CaptureScope::session(NIGHT_B));
    assert!(sample.capture_scopes.is_empty());
}

#[test]
fn moving_frames_with_a_set_into_the_lights_drops_the_set_only() {
    let mut sample = three_nights();
    sample.session.restore(flat_frame("f0"), FrameGroup::Flats);
    sample.session.restore(
        frame(
            "f1",
            FrameType::Flat,
            Some("CL"),
            Some(1.0),
            Some("2026-04-20T18:00:00"),
        ),
        FrameGroup::Flats,
    );
    sample.assign(&one(url("f0")), &set_of(&[NIGHT_A, NIGHT_B]));
    sample.assign(&one(url("f1")), &CaptureScope::session(NIGHT_A));
    sample.move_frames(&BTreeSet::from([url("f0"), url("f1")]), FrameGroup::Lights);
    assert!(!sample.capture_scopes.contains_key(&url("f0")));
    assert_eq!(
        sample.scope_of_url(&url("f1")),
        Some(CaptureScope::session(NIGHT_A))
    );
}

#[test]
fn clicking_a_session_for_flats_adds_it_and_takes_it_out_again() {
    let mut sample = three_nights();
    sample.session.restore(flat_frame("f0"), FrameGroup::Flats);
    sample.session.restore(flat_frame("f1"), FrameGroup::Flats);
    let (f0, f1) = (url("f0"), url("f1"));
    let both = BTreeSet::from([f0.clone(), f1.clone()]);
    assert_eq!(sample.choice_mode(&both), SessionChoiceMode::Several);

    sample.choose(NIGHT_A, &both);
    assert_eq!(
        sample.scope_of_url(&f0),
        Some(CaptureScope::session(NIGHT_A))
    );
    assert_eq!(
        sample.scope_of_url(&f1),
        Some(CaptureScope::session(NIGHT_A))
    );
    sample.choose(NIGHT_B, &one(f0.clone()));
    assert_eq!(sample.scope_of_url(&f0), Some(set_of(&[NIGHT_A, NIGHT_B])));
    assert_eq!(
        sample.scope_of_url(&f1),
        Some(CaptureScope::session(NIGHT_A))
    );
    // Every frame has A in its set now, so A leaves all of them.
    sample.choose(NIGHT_A, &both);
    assert_eq!(
        sample.scope_of_url(&f0),
        Some(CaptureScope::session(NIGHT_B))
    );
    assert_eq!(sample.scope_of_url(&f1), Some(CaptureScope::all()));
    // A set that loses its last session is All Sessions again.
    assert!(!sample.capture_scopes.contains_key(&f1));
}

#[test]
fn clicking_a_session_for_a_mixed_selection_adds_it_to_the_frames_that_lack_it() {
    let mut sample = three_nights();
    sample.session.restore(flat_frame("f0"), FrameGroup::Flats);
    sample.session.restore(flat_frame("f1"), FrameGroup::Flats);
    let (f0, f1) = (url("f0"), url("f1"));
    sample.assign(&one(f0.clone()), &CaptureScope::session(NIGHT_A));

    sample.choose(NIGHT_A, &BTreeSet::from([f0.clone(), f1.clone()]));
    assert_eq!(
        sample.scope_of_url(&f0),
        Some(CaptureScope::session(NIGHT_A))
    );
    assert_eq!(
        sample.scope_of_url(&f1),
        Some(CaptureScope::session(NIGHT_A))
    );
}

#[test]
fn clicking_a_session_for_lights_replaces_their_session() {
    let mut sample = three_nights();
    let light = url("la0");
    sample.session.restore(flat_frame("f0"), FrameGroup::Flats);
    let flat = url("f0");
    assert_eq!(
        sample.choice_mode(&one(light.clone())),
        SessionChoiceMode::Single
    );
    // A selection with a light in it is a choice of one session for all of it.
    assert_eq!(
        sample.choice_mode(&BTreeSet::from([light.clone(), flat.clone()])),
        SessionChoiceMode::Single
    );
    sample.choose(NIGHT_C, &BTreeSet::from([light.clone(), flat.clone()]));
    assert_eq!(
        sample.scope_of_url(&light),
        Some(CaptureScope::session(NIGHT_C))
    );
    assert_eq!(
        sample.scope_of_url(&flat),
        Some(CaptureScope::session(NIGHT_C))
    );
}

// MARK: - SessionEditingWithSetsTests

fn project_with_sets() -> FrameProject {
    let mut sample = three_nights();
    for (frame, group) in [
        flats("f", "2026-04-20", 2, Some("CL")),
        flats("g", "2026-04-20", 2, Some("CL")),
    ]
    .concat()
    {
        sample.session.restore(frame, group);
    }
    sample.assign(
        &urls(&flats("f", "2026-04-20", 2, Some("CL"))),
        &set_of(&[NIGHT_A, NIGHT_B]),
    );
    sample.assign(
        &urls(&flats("g", "2026-04-20", 2, Some("CL"))),
        &set_of(&[NIGHT_A, NIGHT_C]),
    );
    sample
}

#[test]
fn merging_a_session_replaces_it_in_every_set_and_an_emptied_set_collapses() {
    let mut merged = project_with_sets();
    merged.merge_session(NIGHT_A, NIGHT_B);
    // {A,B} held the target already, {A,C} now holds B instead of A.
    assert_eq!(
        merged.scope_of_url(&url("f0")),
        Some(CaptureScope::session(NIGHT_B))
    );
    assert_eq!(
        merged.scope_of_url(&url("g0")),
        Some(set_of(&[NIGHT_B, NIGHT_C]))
    );
    // The lights of A went along.
    assert_eq!(
        merged.scope_of_url(&url("la0")),
        Some(CaptureScope::session(NIGHT_B))
    );
    assert_eq!(ids_of(&merged), vec![NIGHT_B, NIGHT_C]);
}

#[test]
fn deleting_a_hand_made_session_takes_it_out_of_every_set() {
    let mut sample = project_with_sets();
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.assign(
        &urls(&flats("f", "2026-04-20", 2, Some("CL"))),
        &set_of(&[NIGHT_A, &trip.id]),
    );
    sample.assign(
        &urls(&flats("g", "2026-04-20", 2, Some("CL"))),
        &CaptureScope::session(trip.id.clone()),
    );
    sample.master_choices.insert(
        flat_slot("CL", Some(&set_of(&[NIGHT_A, &trip.id]).key())),
        MasterChoice::Accepted("x".into()),
    );
    sample
        .master_choices
        .insert(flat_slot("CL", Some(&trip.id)), MasterChoice::Declined);

    // Flats assigned to it do not keep a session from being deleted; lights do.
    assert!(sample.can_delete_session(&trip.id));
    sample.delete_session(&trip.id);
    assert!(sample.capture_sessions.is_empty());
    assert_eq!(
        sample.scope_of_url(&url("f0")),
        Some(CaptureScope::session(NIGHT_A))
    );
    // A set left without a session is All Sessions again.
    assert_eq!(sample.scope_of_url(&url("g0")), Some(CaptureScope::all()));
    assert!(!sample.capture_scopes.contains_key(&url("g0")));
    assert!(sample.master_choices.is_empty());
}

#[test]
fn a_session_with_lights_cannot_be_deleted_and_an_unsorted_frame_keeps_it_too() {
    let mut sample = project_with_sets();
    let trip = sample.add_session("Trip", Some("manual-trip".to_string()));
    sample.session.restore(
        frame(
            "u0",
            FrameType::Light,
            None,
            Some(60.0),
            Some("2026-04-20T22:00:00"),
        ),
        FrameGroup::Unsorted,
    );
    sample.assign(&one(url("u0")), &CaptureScope::session(trip.id.clone()));
    assert!(!sample.can_delete_session(&trip.id));
    sample.assign(&one(url("u0")), &CaptureScope::session(NIGHT_A));
    assert!(sample.can_delete_session(&trip.id));
}

#[test]
fn excluding_a_session_takes_the_calibration_frames_only_it_has_out_of_the_stack() {
    let mut sample = project_with_sets();
    sample.set_session_excluded(NIGHT_A, true);
    let stacked = sample.stacked_session();
    // f is for A and B, g for A and C: both stay, because B and C are stacked. The lights of A leave.
    let flats_stacked: BTreeSet<PathBuf> = stacked[FrameGroup::Flats]
        .iter()
        .map(|frame| frame.url.clone())
        .collect();
    let mut expected = urls(&flats("f", "2026-04-20", 2, Some("CL")));
    expected.extend(urls(&flats("g", "2026-04-20", 2, Some("CL"))));
    assert_eq!(flats_stacked, expected);
    assert_eq!(stacked[FrameGroup::Lights].len(), 6);
}

#[test]
fn a_flat_assigned_only_to_an_excluded_session_leaves_with_it_and_comes_back() {
    let mut sample = three_nights();
    sample.session.restore(flat_frame("h0"), FrameGroup::Flats);
    let flat = url("h0");
    sample.assign(&one(flat.clone()), &CaptureScope::session(NIGHT_A));
    assert_eq!(
        sample.stacked_session()[FrameGroup::Flats]
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![flat.clone()]
    );
    sample.set_session_excluded(NIGHT_A, true);
    assert!(sample.stacked_session()[FrameGroup::Flats].is_empty());
    // Including the session again gives it back, and the frames' own flags were never touched.
    sample.set_session_excluded(NIGHT_A, false);
    assert_eq!(
        sample.stacked_session()[FrameGroup::Flats]
            .iter()
            .map(|frame| frame.url.clone())
            .collect::<Vec<_>>(),
        vec![flat]
    );
    assert!(sample.excluded.is_empty());
}

#[test]
fn the_master_choices_of_a_set_follow_a_merge() {
    let mut sample = project_with_sets();
    let ac = format!("{NIGHT_A}+{NIGHT_C}");
    let ab = format!("{NIGHT_A}+{NIGHT_B}");
    sample.master_choices.insert(
        flat_slot("CL", Some(&ac)),
        MasterChoice::Accepted("lib-ac".into()),
    );
    sample.master_choices.insert(
        flat_slot("CL", Some(&ab)),
        MasterChoice::Accepted("lib-ab".into()),
    );
    sample.merge_session(NIGHT_A, NIGHT_B);
    let expected = [
        (
            flat_slot("CL", Some(&format!("{NIGHT_B}+{NIGHT_C}"))),
            MasterChoice::Accepted("lib-ac".into()),
        ),
        (
            flat_slot("CL", Some(NIGHT_B)),
            MasterChoice::Accepted("lib-ab".into()),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(sample.master_choices, expected);
}

#[test]
fn a_frame_is_in_the_set_of_sessions_it_was_assigned_to_and_the_excluded_frames_follow() {
    let mut sample = project_with_sets();
    sample.set_session_excluded(NIGHT_A, true);
    sample.set_session_excluded(NIGHT_B, true);
    // f (A and B) is out only now that both are; g (A and C) stays because C is stacked.
    let out = sample.frames_of_excluded_sessions();
    assert!(out.contains(&url("f0")) && out.contains(&url("f1")));
    assert!(!out.contains(&url("g0")));
    assert!(out.contains(&url("la0")) && out.contains(&url("lb0")) && !out.contains(&url("lc0")));
    assert_eq!(
        sample.frames_of_sessions_left_out(&BTreeSet::new()),
        BTreeSet::new()
    );
}

// MARK: - CaptureOrderTests, CaptureTextTests (the portable parts)

fn raw(name: &str, date_obs: &str) -> stack_stacking::SessionFrame {
    frame_with_extension(
        name,
        "cr2",
        FrameType::Light,
        Some("CL"),
        Some(180.0),
        Some(date_obs),
    )
}

fn fits(name: &str, date_obs: &str, frame_type: FrameType) -> stack_stacking::SessionFrame {
    frame(
        name,
        frame_type,
        Some("CL"),
        Some(if frame_type == FrameType::Light {
            180.0
        } else {
            1.0
        }),
        Some(date_obs),
    )
}

fn berlin_project(frames: Frames) -> FrameProject {
    project_in(frames, berlin())
}

/// Berlin in summer: the camera's 22:00 is 20:00Z, the FITS frame at 21:30Z is 23:30 local. The RAW frame was taken first.
fn summer_project() -> FrameProject {
    berlin_project(vec![
        (
            fits("fits", "2026-06-10T21:30:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (raw("IMG_1", "2026-06-10T22:00:00"), FrameGroup::Lights),
    ])
}

#[test]
fn a_raw_frame_taken_before_a_fits_frame_sorts_before_it() {
    let sample = summer_project();
    let mut entries = sample.entries();
    entries.sort_by_key(|entry| sample.sort_moment_of(entry));
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.url.clone())
            .collect::<Vec<_>>(),
        vec![PathBuf::from("/frames/IMG_1.cr2"), url("fits")]
    );
    // The reading itself stays the wall clock: 22:00 is later than 21:30 as numbers, which is why the lists must not use it.
    assert!(entries[0].captured_at > entries[1].captured_at);
    assert_eq!(sample.sort_moment_of(&entries[0]), Some(1_781_121_600));
}

#[test]
fn a_raw_time_carries_the_camera_clock_mark() {
    let sample = summer_project();
    let entries = sample.entries();
    let raw_entry = entries
        .iter()
        .find(|entry| entry.uses_camera_clock)
        .expect("raw");
    let fits_entry = entries
        .iter()
        .find(|entry| !entry.uses_camera_clock)
        .expect("fits");
    let scope = |entry| sample.scope_of(entry);
    assert_eq!(
        sample
            .capture_text_of(raw_entry, &scope(raw_entry), TextStyle::Gb)
            .as_deref(),
        Some("22:00 \u{2020}")
    );
    assert_eq!(
        sample
            .capture_text_of(fits_entry, &scope(fits_entry), TextStyle::Gb)
            .as_deref(),
        Some("23:30")
    );
    assert_eq!(FrameProject::CAMERA_CLOCK_MARK, "\u{2020}");
}

#[test]
fn two_frames_in_the_repeated_hour_do_not_look_alike() {
    let sample = berlin_project(vec![
        (
            fits("a", "2026-10-25T00:40:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-10-25T01:40:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("c", "2026-10-25T04:00:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let texts: Vec<Option<String>> = sample
        .entries()
        .iter()
        .map(|entry| sample.capture_text_of(entry, &sample.scope_of(entry), TextStyle::Gb))
        .collect();
    // Both are 02:40 on the clock; 03:00 CET comes after the repeated hour.
    assert_eq!(
        texts,
        vec![
            Some("02:40 CEST".to_string()),
            Some("02:40 CET".to_string()),
            Some("05:00".to_string())
        ]
    );
}

#[test]
fn a_span_in_the_repeated_hour_reads_forward_with_its_offsets() {
    let sample = berlin_project(vec![
        (
            fits("a", "2026-10-25T00:40:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-10-25T01:10:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("02:40 CEST \u{2013} 02:10 CET")
    );
}

#[test]
fn a_span_that_crosses_the_change_carries_both_offsets() {
    let sample = berlin_project(vec![
        (
            fits("a", "2026-10-24T20:00:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-10-25T04:00:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("22:00 CEST \u{2013} 05:00 CET")
    );
    // The nights of the two ends differ here only through the dates the caller passes: each end then carries its date.
    assert_eq!(
        sample
            .capture_span_text(
                &entries[0],
                &entries[1],
                Some(("24 Oct 2026", "25 Oct 2026")),
                TextStyle::Gb
            )
            .as_deref(),
        Some("24 Oct 2026 22:00 CEST \u{2013} 25 Oct 2026 05:00 CET")
    );
    // An ordinary night has no offsets.
    let plain = berlin_project(vec![
        (
            fits("a", "2026-06-10T19:00:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-06-10T22:30:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let entries = plain.entries();
    assert_eq!(
        plain
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("21:00 \u{2013} 00:30")
    );
}

#[test]
fn a_span_is_written_in_the_style_it_is_asked_for_not_the_projects() {
    let sample = berlin_project(vec![
        (
            fits("a", "2026-06-10T19:14:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-06-11T01:52:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("21:14 \u{2013} 03:52")
    );
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Us)
            .as_deref(),
        Some("9:14 PM \u{2013} 3:52 AM")
    );
}

#[test]
fn a_span_with_a_raw_end_marks_it_and_never_gives_it_an_offset() {
    let sample = summer_project();
    let mut entries = sample.entries();
    entries.sort_by_key(|entry| sample.sort_moment_of(entry));
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("22:00 \u{2020} \u{2013} 23:30")
    );
    // Without a readable DATE-OBS there is no text.
    let undated_entry = project(vec![(undated("n", None), FrameGroup::Lights)])
        .entries()
        .remove(0);
    assert_eq!(
        sample.capture_span_text(&undated_entry, &entries[0], None, TextStyle::Gb),
        None
    );
}

#[test]
fn calibration_frames_of_all_sessions_carry_their_date() {
    let mut sample = berlin_project(vec![
        (
            fits("l", "2026-04-20T20:00:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("flatAll", "2026-04-19T16:00:00", FrameType::Flat),
            FrameGroup::Flats,
        ),
        (
            fits("flatOwn", "2026-04-20T16:00:00", FrameType::Flat),
            FrameGroup::Flats,
        ),
        (
            fits("dark", "2026-04-18T10:15:00", FrameType::Dark),
            FrameGroup::Darks,
        ),
    ]);
    sample.assign(&one(url("flatOwn")), &CaptureScope::session(NIGHT_A));
    let text = |name: &str| {
        let entries = sample.entries();
        let entry = entries
            .iter()
            .find(|entry| entry.url == url(name))
            .expect("frame");
        sample.capture_text_of(entry, &sample.scope_of(entry), TextStyle::Gb)
    };
    assert_eq!(text("l").as_deref(), Some("22:00"));
    assert_eq!(text("flatOwn").as_deref(), Some("18:00"));
    assert_eq!(text("flatAll").as_deref(), Some("19 Apr 2026 18:00"));
    assert_eq!(text("dark").as_deref(), Some("18 Apr 2026 12:15"));
}

#[test]
fn a_span_inside_the_repeated_hour_carries_the_offset_on_both_ends() {
    // Both ends are in the first pass through the repeated hour: the offset does not change between them, but "02:10 – 02:40"
    // alone would not say which of the two 02:xx hours it is.
    let sample = berlin_project(vec![
        (
            fits("a", "2026-10-25T00:10:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-10-25T00:40:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("02:10 CEST \u{2013} 02:40 CEST")
    );
}

#[test]
fn a_span_with_only_one_end_in_the_repeated_hour_still_carries_the_offset_on_both() {
    // 01:30 is no ambiguous reading, 02:30 (the first pass through the repeated hour) is: one such end is enough to name the offsets.
    let sample = berlin_project(vec![
        (
            fits("a", "2026-10-24T23:30:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (
            fits("b", "2026-10-25T00:30:00", FrameType::Light),
            FrameGroup::Lights,
        ),
    ]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("01:30 CEST \u{2013} 02:30 CEST")
    );
}

#[test]
fn a_span_of_one_time_is_written_once() {
    let sample = berlin_project(vec![(
        fits("a", "2026-06-10T19:14:00", FrameType::Light),
        FrameGroup::Lights,
    )]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_span_text(&entries[0], &entries[0], None, TextStyle::Gb)
            .as_deref(),
        Some("21:14")
    );
}

#[test]
fn a_raw_end_neither_decides_the_offsets_of_a_span_nor_gets_one() {
    // The camera clock reading 04:00 would be CET if it were a UTC moment, the FITS end is CEST: only the FITS ends count for the
    // change of offset, so a plain span stays plain.
    let plain = berlin_project(vec![
        (
            fits("a", "2026-10-24T20:00:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (raw("IMG_1", "2026-10-25T04:00:00"), FrameGroup::Lights),
    ]);
    let entries = plain.entries();
    assert_eq!(
        plain
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("22:00 \u{2013} 04:00 \u{2020}")
    );
    // A FITS end in the repeated hour marks the offsets, but the camera clock end has none to show.
    let repeated = berlin_project(vec![
        (
            fits("a", "2026-10-25T00:40:00", FrameType::Light),
            FrameGroup::Lights,
        ),
        (raw("IMG_1", "2026-10-25T05:00:00"), FrameGroup::Lights),
    ]);
    let entries = repeated.entries();
    assert_eq!(
        repeated
            .capture_span_text(&entries[0], &entries[1], None, TextStyle::Gb)
            .as_deref(),
        Some("02:40 CEST \u{2013} 05:00 \u{2020}")
    );
}

#[test]
fn a_light_carries_no_date_whatever_scope_the_caller_passes() {
    let sample = berlin_project(vec![(
        fits("l", "2026-04-20T20:00:00", FrameType::Light),
        FrameGroup::Lights,
    )]);
    let entries = sample.entries();
    assert_eq!(
        sample
            .capture_text_of(&entries[0], &CaptureScope::all(), TextStyle::Gb)
            .as_deref(),
        Some("22:00")
    );
}
