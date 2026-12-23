//! Port of `SessionCalibrationTests` (SIDEREA-97): stacking reads the sessions. Every light is calibrated with the flat of ITS
//! session and filter, the dark and the bias of its own session or else of All Sessions. Since SIDEREA-105 a flat, dark or bias
//! belongs to a session only by assignment: `project` assigns the flats to the night they were taken in.
//!
//! Left out because they run the pipeline (`StackingPipeline.steps`, `StackingSettings`, `StackingRun`, SIDEREA-247): the step lists
//! in `SessionPlanTests`, `SessionCacheKeyTests` and `SessionRunTests`; their slot assertions are kept, with this crate's provisional
//! `built_master_slots`. English only: the German half of `SessionLabelTests` needs the locale the Rust port drops.

mod calibration_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use calibration_support::*;
use serde_json::Value;
use stack_core::FrameType;
use stack_stacking::calibration_matrix::{Origin, built_master_slots};
use stack_stacking::time::Zone;
use stack_stacking::{
    CaptureScope, FrameGroup, FrameProject, FrameSets, MasterChoice, MasterKind, MasterSlot,
    NoBookmarks, PremadeMasters, StackingSession, WarningSeverity,
};

fn project_of(frames: Frames) -> FrameProject {
    project_flats_of_their_night(frames)
}

/// Two nights of CL lights with a flat each and one set of darks that belongs to All Sessions.
fn two_nights() -> FrameProject {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(flats("fa", "2026-04-20"));
    frames.extend(flats("fb", "2026-04-21"));
    frames.extend(darks("d"));
    project_of(frames)
}

fn join(parts: Vec<Frames>) -> Frames {
    parts.into_iter().flatten().collect()
}

fn sets(project: &FrameProject) -> FrameSets {
    project.stacked_session().frame_sets()
}

fn bias_of_night(prefix: &str, night: &str) -> Frames {
    bias_of(prefix, night, 2)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn built(session: &StackingSession) -> Vec<MasterSlot> {
    built_master_slots(session, &BTreeSet::new())
}

// MARK: - Which master a session gets

#[test]
fn a_flat_of_all_sessions_serves_a_session_without_one() {
    let frames = join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fb", "2026-04-21"),
        flats("fall", "2026-04-19"),
    ]);
    let mut all = project_of(frames);
    all.assign(&urls(&flats("fall", "2026-04-19")), &CaptureScope::all());
    let sets = sets(&all);

    // Night B has a flat of its own; night A takes the one of All Sessions.
    let own = sets.flat_set_in_session(Some("CL"), Some(NIGHT_B));
    let shared = sets.flat_set_in_session(Some("CL"), Some(NIGHT_A));
    assert_eq!(
        own.and_then(|i| sets.flats[i].session()),
        Some(NIGHT_B.to_string())
    );
    assert_eq!(shared.map(|i| sets.flats[i].session()), Some(None));
    assert_ne!(shared, own);
}

#[test]
fn a_flat_of_another_session_is_not_used() {
    // Night A has no flat and All Sessions has none either: the flat of night B is not its flat.
    let sets = sets(&project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fb", "2026-04-21"),
    ])));
    assert_eq!(sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)), None);
    assert!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .is_some()
    );
}

#[test]
fn a_dark_of_the_own_session_beats_one_of_all_sessions() {
    let own = darks_of("down", 60.0, 3, "2026-04-20", None);
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        darks_of("dall", 60.0, 3, "2026-04-19", None),
        own.clone(),
    ]));
    project.assign(&urls(&own), &CaptureScope::session(NIGHT_A));
    let sets = sets(&project);

    let a = sets.dark_set_in_session(Some(60.0), Some(NIGHT_A)).unwrap();
    let b = sets.dark_set_in_session(Some(60.0), Some(NIGHT_B)).unwrap();
    assert_eq!(sets.darks[a.index].session(), Some(NIGHT_A.to_string()));
    assert!(a.matches);
    assert_eq!(sets.darks[b.index].session(), None);
    assert!(b.matches);
}

#[test]
fn a_dark_that_matches_the_exposure_beats_the_own_sessions_nearer_miss() {
    // Night A has only a 60 s dark of its own, the lights are 180 s; All Sessions has the 180 s dark.
    let own = darks_of("down", 60.0, 3, "2026-04-20", None);
    let mut project = project_of(join(vec![
        lights_exposed("la", "2026-04-20", 180.0),
        lights_exposed("lb", "2026-04-21", 180.0),
        own.clone(),
        darks_exposed("dall", 180.0),
    ]));
    project.assign(&urls(&own), &CaptureScope::session(NIGHT_A));
    let sets = sets(&project);

    // The 60 s dark is night A's own, the 180 s one belongs to All Sessions.
    assert_eq!(
        sets.darks.iter().map(|d| d.session()).collect::<Vec<_>>(),
        vec![Some(NIGHT_A.to_string()), None]
    );
    let a = sets
        .dark_set_in_session(Some(180.0), Some(NIGHT_A))
        .unwrap();
    assert!(sets.darks[a.index].session().is_none() && a.matches);
    // Nothing matches 120 s: the nearest is taken, the own session's first when two are as near.
    let near = sets
        .dark_set_in_session(Some(120.0), Some(NIGHT_A))
        .unwrap();
    assert!(!near.matches);
    assert_eq!(sets.darks[near.index].session(), Some(NIGHT_A.to_string()));
    // Closer than the own session's dark, the one of All Sessions wins.
    let nearer = sets
        .dark_set_in_session(Some(150.0), Some(NIGHT_A))
        .unwrap();
    assert!(!nearer.matches);
    assert_eq!(sets.darks[nearer.index].session(), None);
}

#[test]
fn a_session_takes_the_bias_of_its_own_otherwise_of_all_sessions() {
    let own = bias_of("ba", "2026-04-20", 2);
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        own.clone(),
        bias_of("ball", "2026-04-19", 2),
    ]));
    project.assign(&urls(&own), &CaptureScope::session(NIGHT_A));
    let sets = sets(&project);

    assert_eq!(sets.bias_sets.len(), 2);
    assert_eq!(
        sets.bias_set(Some(NIGHT_A))
            .and_then(|i| sets.bias_sets[i].session()),
        Some(NIGHT_A.to_string())
    );
    assert_eq!(
        sets.bias_set(Some(NIGHT_B))
            .map(|i| sets.bias_sets[i].session()),
        Some(None)
    );
}

// MARK: - What the project plans

#[test]
fn the_masters_to_build_are_per_session_slot() {
    let session = two_nights().stacked_session();
    assert_eq!(
        built(&session),
        vec![dark("60"), flat_in("CL", NIGHT_A), flat_in("CL", NIGHT_B)]
    );
    assert_eq!(
        session.title_of_slot(&flat_in("CL", NIGHT_A)),
        format!("Flat CL · {TITLE_A}")
    );
    assert_eq!(session.title_of_slot(&dark("60")), "Dark 60 s");
    // A finished master for one night leaves only the other night's flat to build.
    assert_eq!(
        built_master_slots(&session, &BTreeSet::from([flat_in("CL", NIGHT_A)])),
        vec![dark("60"), flat_in("CL", NIGHT_B)]
    );
}

#[test]
fn the_project_lists_a_slot_per_session_for_the_masters_it_needs() {
    let project = two_nights();
    assert_eq!(
        project.master_slots(),
        vec![
            bias_slot(),
            dark("60"),
            flat_in("CL", NIGHT_A),
            flat_in("CL", NIGHT_B)
        ]
    );

    // A dark of night A's own: night B keeps the dark of All Sessions, so both slots are there.
    let mut own = project.clone();
    let own_dark = frame(
        "dA",
        FrameType::Dark,
        None,
        Some(60.0),
        Some("2026-04-20T10:00:00"),
    );
    let own_url = own_dark.url.clone();
    own.session.restore(own_dark, FrameGroup::Darks);
    own.assign(&BTreeSet::from([own_url]), &CaptureScope::session(NIGHT_A));
    assert_eq!(
        own.master_slots(),
        vec![
            bias_slot(),
            dark("60"),
            dark_in("60", NIGHT_A),
            flat_in("CL", NIGHT_A),
            flat_in("CL", NIGHT_B)
        ]
    );
}

#[test]
fn a_session_without_a_flat_needs_one_of_its_own_flat_slot() {
    // No flat anywhere for night A: a finished flat can still be chosen for that night.
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fb", "2026-04-21"),
    ]));
    assert_eq!(
        project.master_slots(),
        vec![
            bias_slot(),
            dark("60"),
            flat_in("CL", NIGHT_A),
            flat_in("CL", NIGHT_B)
        ]
    );
}

#[test]
fn the_capture_date_of_a_session_slot_comes_from_its_own_frames() {
    let session = two_nights().stacked_session();
    assert_eq!(
        session
            .master_capture_date(&flat_in("CL", NIGHT_A))
            .as_deref(),
        Some("2026-04-20")
    );
    assert_eq!(
        session
            .master_capture_date(&flat_in("CL", NIGHT_B))
            .as_deref(),
        Some("2026-04-21")
    );
    assert_eq!(
        session.master_capture_date(&dark("60")).as_deref(),
        Some("2026-04-18")
    );
    let names = session.built_master_names(
        &built(&session),
        &BTreeMap::from([(flat_in("CL", NIGHT_B), "M31".to_string())]),
    );
    assert_eq!(
        names,
        BTreeMap::from([
            (dark("60"), "2026-04-18".to_string()),
            (flat_in("CL", NIGHT_A), "2026-04-20".to_string()),
            (flat_in("CL", NIGHT_B), "M31".to_string()),
        ])
    );
}

#[test]
fn a_premade_master_of_a_set_serves_every_session_and_an_exact_slot_beats_it() {
    let set_wide = PathBuf::from("/masters/flat-cl.fits");
    let for_a = PathBuf::from("/masters/flat-cl-a.fits");
    let premade = PremadeMasters::new(BTreeMap::from([
        (flat("CL"), set_wide.clone()),
        (flat_in("CL", NIGHT_A), for_a.clone()),
        (slot(MasterKind::Dark, None, None), set_wide.clone()),
    ]));
    assert_eq!(
        premade.file_for(&flat_in("CL", NIGHT_A), false),
        Some(&for_a)
    );
    assert_eq!(
        premade.file_for(&flat_in("CL", NIGHT_B), false),
        Some(&set_wide)
    );
    assert_eq!(premade.file_for(&flat_in("DB", NIGHT_B), false), None);
    assert_eq!(
        premade.file_for(&dark_in("60", NIGHT_B), true),
        Some(&set_wide)
    );

    // What the plan builds when the finished flat serves both nights, or only night A.
    let session = two_nights().stacked_session();
    let premade_slots = |premade: &PremadeMasters| -> BTreeSet<MasterSlot> {
        session
            .master_slots()
            .into_iter()
            .filter(|slot| premade.file_for(slot, false).is_some())
            .collect()
    };
    let both = PremadeMasters::new(BTreeMap::from([(flat("CL"), set_wide)]));
    assert_eq!(
        built_master_slots(&session, &premade_slots(&both)),
        vec![dark("60")]
    );
    let only_a = PremadeMasters::new(BTreeMap::from([(flat_in("CL", NIGHT_A), for_a)]));
    assert_eq!(
        built_master_slots(&session, &premade_slots(&only_a)),
        vec![dark("60"), flat_in("CL", NIGHT_B)]
    );
}

#[test]
fn without_lights_every_session_slot_is_built() {
    // Without lights there are no sessions; the flats the user assigned to some are built one master per set.
    let mut project = project_of(join(vec![
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        darks("d"),
        bias_of("b", "2026-04-19", 2),
    ]));
    project.assign(
        &urls(&flats("fa", "2026-04-20")),
        &CaptureScope::session(NIGHT_A),
    );
    project.assign(
        &urls(&flats("fb", "2026-04-21")),
        &CaptureScope::session(NIGHT_B),
    );
    let session = project.stacked_session();
    assert!(session.builds_masters_only());
    assert_eq!(
        built(&session),
        vec![
            bias_slot(),
            dark("60"),
            flat_in("CL", NIGHT_A),
            flat_in("CL", NIGHT_B)
        ]
    );
}

#[test]
fn the_bias_of_all_sessions_is_built_for_the_dark_even_when_every_night_has_a_bias_of_its_own() {
    // Both nights take the bias of their session, so no light uses the bias of All Sessions - but the dark of All Sessions is
    // corrected with it and needs it.
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        darks("d"),
        bias_frames("ball"),
        bias_of_night("ba", "2026-04-20"),
        bias_of_night("bb", "2026-04-21"),
    ]));
    project.assign(
        &urls(&bias_of_night("ba", "2026-04-20")),
        &CaptureScope::session(NIGHT_A),
    );
    project.assign(
        &urls(&bias_of_night("bb", "2026-04-21")),
        &CaptureScope::session(NIGHT_B),
    );
    let session = project.stacked_session();

    assert_eq!(
        built(&session),
        vec![
            bias_slot(),
            slot(MasterKind::Bias, None, Some(NIGHT_A)),
            slot(MasterKind::Bias, None, Some(NIGHT_B)),
            dark("60"),
        ]
    );
    // A finished bias (it serves every session of its set) replaces building any of them.
    assert_eq!(
        built_master_slots(&session, &BTreeSet::from([bias_slot()])),
        vec![dark("60")]
    );
}

#[test]
fn slots_of_sessions_follow_the_order_of_the_sessions_not_their_ids() {
    // "manual-trip" sorts before "night-..." as text, but a session made by hand comes after the nights.
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        darks("d"),
        lights("lt", "2026-04-22"),
        flats("ft", "2026-04-22"),
    ]));
    project.add_session("Trip", Some("manual-trip".to_string()));
    let mut trip = urls(&lights("lt", "2026-04-22"));
    trip.extend(urls(&flats("ft", "2026-04-22")));
    project.assign(&trip, &CaptureScope::session("manual-trip"));

    assert_eq!(
        project.master_slots(),
        vec![
            bias_slot(),
            dark("60"),
            flat_in("CL", NIGHT_A),
            flat_in("CL", NIGHT_B),
            flat_in("CL", "manual-trip"),
        ]
    );
}

#[test]
fn two_filters_over_two_nights_get_a_master_and_a_calibration_per_night_and_filter() {
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        lights_of("lad", "2026-04-20", 3, Some("DB"), 60.0, None),
        lights_of("lbd", "2026-04-21", 3, Some("DB"), 60.0, None),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        flats_filter("fad", "2026-04-20", Some("DB")),
        flats_filter("fbd", "2026-04-21", Some("DB")),
        darks("d"),
    ]));
    assert_eq!(
        built(&project.stacked_session()),
        vec![
            dark("60"),
            flat_in("CL", NIGHT_A),
            flat_in("CL", NIGHT_B),
            flat_in("DB", NIGHT_A),
            flat_in("DB", NIGHT_B),
        ]
    );
}

#[test]
fn one_night_of_lights_looks_exactly_like_a_project_without_sessions() {
    // Lights and flats from one night and darks in All Sessions: nothing says "session". (Flats of another night of the same filter are
    // kept apart by night since SIDEREA-222, which does say so.)
    let frames = join(vec![
        lights("la", "2026-04-20"),
        flats("fa", "2026-04-20"),
        darks("d"),
    ]);
    let single = project(frames.clone());
    assert_eq!(
        single
            .session_list()
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>(),
        strings(&[NIGHT_A])
    );
    assert!(single.stacked_session().session_map.is_empty());
    assert_eq!(
        single.master_slots(),
        vec![bias_slot(), dark("60"), flat("CL")]
    );
    assert_eq!(
        built(&single.stacked_session()),
        vec![dark("60"), flat("CL")]
    );
    assert_eq!(
        single.stacked_session().title_of_slot(&flat("CL")),
        "Flat CL"
    );
    assert!(single.session_overview().rows.is_empty());
    assert_eq!(
        single
            .stacked_session()
            .frame_sets()
            .flats
            .iter()
            .map(|set| set.frames.len())
            .collect::<Vec<_>>(),
        vec![2]
    );

    // Flats assigned to the one session of lights change nothing either: still one session, the same names.
    let assigned = project_of(frames);
    assert!(assigned.stacked_session().session_map.is_empty());
    assert_eq!(
        assigned.master_slots(),
        vec![bias_slot(), dark("60"), flat("CL")]
    );
}

fn library_flat(id: &str) -> stack_stacking::MasterEntry {
    entry(MasterKind::Flat, id, "CL", None)
}

#[test]
fn a_master_choice_of_before_sessions_serves_every_session_of_its_set() {
    let mut project = two_nights();
    project.master_choices = BTreeMap::from([
        (flat("CL"), MasterChoice::Accepted("lib-flat".into())),
        (dark("60"), MasterChoice::Declined),
    ]);
    assert_eq!(
        project.master_choice(&flat_in("CL", NIGHT_A)),
        Some(MasterChoice::Accepted("lib-flat".into()))
    );
    assert_eq!(
        project.master_choice(&flat_in("CL", NIGHT_B)),
        Some(MasterChoice::Accepted("lib-flat".into()))
    );
    assert_eq!(
        project.master_choice(&dark("60")),
        Some(MasterChoice::Declined)
    );

    // A master chosen for one night is that night's alone; the old choice stays with the other.
    project.accept(&library_flat("lib-a"), &flat_in("CL", NIGHT_A));
    assert_eq!(
        project.master_choice(&flat_in("CL", NIGHT_A)),
        Some(MasterChoice::Accepted("lib-a".into()))
    );
    assert_eq!(
        project.master_choice(&flat_in("CL", NIGHT_B)),
        Some(MasterChoice::Accepted("lib-flat".into()))
    );
    assert!(!project.master_choices.contains_key(&flat("CL")));
}

#[test]
fn a_master_choice_of_a_session_is_stored_with_its_session_and_old_manifests_still_load() {
    let mut project = two_nights();
    project.master_choices = BTreeMap::from([
        (
            flat_in("CL", NIGHT_A),
            MasterChoice::Accepted("lib-a".into()),
        ),
        (dark("60"), MasterChoice::Declined),
    ]);
    let data = project.encoded(&NoBookmarks).unwrap();
    let json: Value = serde_json::from_slice(&data).unwrap();
    let entries = json["masterChoices"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let of_kind = |kind: &str| {
        entries
            .iter()
            .find(|entry| entry["kind"] == kind)
            .unwrap()
            .clone()
    };
    assert_eq!(of_kind("flat")["session"], NIGHT_A);
    assert!(of_kind("dark").get("session").is_none_or(Value::is_null));

    let loaded = FrameProject::decode(&data, &NoBookmarks, &Zone::utc()).unwrap();
    assert_eq!(loaded.master_choices, project.master_choices);

    // A manifest from before sessions has no `session` on a choice.
    let old = br#"{"version":1,"name":"Old","frames":[],"masterChoices":[{"kind":"flat","set":"CL","master":"x"},{"kind":"bias"}]}"#;
    let legacy = FrameProject::decode(old, &NoBookmarks, &Zone::utc()).unwrap();
    assert_eq!(
        legacy.master_choices,
        BTreeMap::from([
            (flat("CL"), MasterChoice::Accepted("x".into())),
            (bias_slot(), MasterChoice::Declined),
        ])
    );
}

#[test]
fn suggestions_are_made_per_session_slot() {
    let library = library_flat("lib");
    let mut project = two_nights();
    project.accept(&library, &flat_in("CL", NIGHT_B));
    let suggestions = project.master_suggestions(std::slice::from_ref(&library));
    assert_eq!(
        suggestions
            .iter()
            .map(|s| s.slot.clone())
            .collect::<Vec<_>>(),
        project.master_slots()
    );
    assert_eq!(
        suggestions
            .iter()
            .find(|s| s.slot == flat_in("CL", NIGHT_A))
            .and_then(|s| s.proposal())
            .map(|m| m.entry.id.clone()),
        Some("lib".to_string())
    );
    assert_eq!(
        suggestions
            .iter()
            .find(|s| s.slot == flat_in("CL", NIGHT_B))
            .and_then(|s| s.choice.clone()),
        Some(MasterChoice::Accepted("lib".into()))
    );
}

// MARK: - Checks

#[test]
fn a_session_without_a_flat_is_named_in_the_warning() {
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fb", "2026-04-21"),
        darks("d"),
    ]));
    let warnings = project.stacked_session().warnings();
    let missing: Vec<_> = warnings
        .iter()
        .filter(|w| w.severity == WarningSeverity::Warning && w.message.contains("no flats"))
        .collect();
    assert_eq!(missing.len(), 1);
    assert!(missing[0].message.contains(TITLE_A));
    assert!(!missing[0].message.contains(TITLE_B));
    assert_eq!(
        missing[0].frames.iter().cloned().collect::<BTreeSet<_>>(),
        urls(&lights("la", "2026-04-20"))
    );
}

#[test]
fn a_flat_of_all_sessions_makes_the_warning_go_away() {
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fall", "2026-04-19"),
        darks("d"),
    ]));
    project.assign(&urls(&flats("fall", "2026-04-19")), &CaptureScope::all());
    assert!(
        project
            .stacked_session()
            .warnings()
            .iter()
            .all(|w| !w.message.contains("no flats"))
    );
}

#[test]
fn a_dark_that_does_not_fit_a_sessions_lights_names_the_session() {
    // Night B shoots 180 s; the only darks are 60 s and are in All Sessions.
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights_exposed("lb", "2026-04-21", 180.0),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        darks("d"),
    ]));
    let warnings = project.stacked_session().warnings();
    let exposure: Vec<_> = warnings
        .iter()
        .filter(|w| w.message.starts_with("Darks (3) were exposed") && w.message.contains("lights"))
        .collect();
    assert_eq!(exposure.len(), 1);
    assert!(exposure[0].message.contains(TITLE_B));
}

#[test]
fn calibration_frames_of_a_session_without_lights_get_a_note() {
    // A session made by hand that nobody shot lights in: the flats assigned to it calibrate nothing.
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        flats("fc", "2026-04-22"),
        darks("d"),
    ]));
    project.add_session("Flat day", Some("manual-flats".to_string()));
    project.assign(
        &urls(&flats("fc", "2026-04-22")),
        &CaptureScope::session("manual-flats"),
    );
    let warnings = project.stacked_session().warnings();
    let notes: Vec<_> = warnings
        .iter()
        .filter(|w| w.severity == WarningSeverity::Info && w.message.contains("Flat day"))
        .collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(
        notes[0].message,
        "Flats (2) belong to Flat day, which has no light frames. They are not used."
    );
    assert_eq!(
        notes[0].frames.iter().cloned().collect::<BTreeSet<_>>(),
        urls(&flats("fc", "2026-04-22"))
    );
    // ... and it is no missing flat of anybody.
    assert!(warnings.iter().all(|w| !w.message.contains("no flats")));
    // A night in which only flats were taken is no session, so there is nothing to note about it.
    assert_eq!(
        project
            .session_list()
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>(),
        strings(&[NIGHT_A, NIGHT_B, "manual-flats"])
    );
}

#[test]
fn a_dark_of_all_sessions_cannot_be_scaled_when_the_bias_is_only_in_one_session() {
    // Lights of 180 s, the dark of All Sessions 60 s. The bias is night A's alone, so the dark of All Sessions is built without it -
    // "scaled to the light exposure" would be wrong for it.
    let own_bias = bias_of_night("ba", "2026-04-20");
    let mut project = project_of(join(vec![
        lights_exposed("la", "2026-04-20", 180.0),
        lights_exposed("lb", "2026-04-21", 180.0),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        darks("d"),
        own_bias.clone(),
    ]));
    project.assign(&urls(&own_bias), &CaptureScope::session(NIGHT_A));
    let unscalable = "Without bias frames it cannot be scaled, so it is subtracted as it is.";
    let exposure: Vec<_> = project
        .stacked_session()
        .warnings()
        .into_iter()
        .filter(|w| w.message.starts_with("Darks (3) were exposed 60 s"))
        .collect();
    assert_eq!(exposure.len(), 2);
    assert!(
        exposure
            .iter()
            .all(|w| w.severity == WarningSeverity::Warning && w.message.ends_with(unscalable))
    );

    // With a bias in All Sessions the same dark is scaled.
    let mut shared = project.clone();
    for (frame, group) in bias_frames("ball") {
        shared.session.restore(frame, group);
    }
    let scaled: Vec<_> = shared
        .stacked_session()
        .warnings()
        .into_iter()
        .filter(|w| w.message.starts_with("Darks (3) were exposed 60 s"))
        .collect();
    assert_eq!(scaled.len(), 2);
    assert!(scaled.iter().all(|w| {
        w.message
            .ends_with("The master dark is scaled to the light exposure.")
    }));
}

#[test]
fn a_dark_is_compared_with_the_lights_of_each_session_on_its_own() {
    // Night A shot at -10 C, night B at 0 C, the dark of All Sessions was taken at -5 C. Averaged over both nights it looks fine, but
    // it fits neither.
    let dark_frames = darks_of("d", 60.0, 3, "2026-04-19", Some(-5.0));
    let project = project_of(join(vec![
        lights_of("la", "2026-04-20", 3, Some("CL"), 60.0, Some(-10.0)),
        lights_of("lb", "2026-04-21", 3, Some("CL"), 60.0, Some(0.0)),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        dark_frames.clone(),
    ]));
    let warnings = project.stacked_session().warnings();
    let temperature: Vec<_> = warnings
        .iter()
        .filter(|w| w.message.starts_with("Darks were taken at"))
        .collect();
    assert_eq!(
        temperature
            .iter()
            .map(|w| w.message.clone())
            .collect::<Vec<_>>(),
        vec![
            format!("Darks were taken at −5 °C, the lights of {TITLE_A} at −10 °C"),
            format!("Darks were taken at −5 °C, the lights of {TITLE_B} at 0 °C"),
        ]
    );
    assert!(temperature.iter().all(|w| {
        w.severity == WarningSeverity::Warning
            && w.frames.iter().cloned().collect::<BTreeSet<_>>() == urls(&dark_frames)
    }));
}

#[test]
fn darks_of_a_session_that_no_light_needs_name_the_session() {
    let extra = darks_of("dx", 300.0, 3, "2026-04-20", None);
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        darks("d"),
        extra.clone(),
    ]));
    project.assign(&urls(&extra), &CaptureScope::session(NIGHT_A));
    let warnings = project.stacked_session().warnings();
    let notes: Vec<_> = warnings
        .iter()
        .filter(|w| w.message.contains("300 s"))
        .collect();
    assert_eq!(
        notes.iter().map(|w| w.message.clone()).collect::<Vec<_>>(),
        vec![format!(
            "Darks (3) of {TITLE_A} were exposed 300 s, no light frame has this exposure. They are not used."
        )]
    );
    assert_eq!(notes[0].severity, WarningSeverity::Info);
    assert_eq!(
        notes[0].frames.iter().cloned().collect::<BTreeSet<_>>(),
        urls(&extra)
    );
}

#[test]
fn flats_of_a_session_for_a_filter_its_lights_do_not_have_are_not_used() {
    // Night A shot CL only, but took flats of DB as well.
    let spare = flats_filter("fx", "2026-04-20", Some("DB"));
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        spare.clone(),
        darks("d"),
    ]));
    let warnings = project.stacked_session().warnings();
    let notes: Vec<_> = warnings
        .iter()
        .filter(|w| w.message.starts_with("Flats"))
        .collect();
    assert_eq!(
        notes.iter().map(|w| w.message.clone()).collect::<Vec<_>>(),
        vec![format!(
            "Flats (2) of {TITLE_A} are for filter DB, which no light frame of that session has. They are not used."
        )]
    );
    assert_eq!(notes[0].severity, WarningSeverity::Info);
    assert_eq!(
        notes[0].frames.iter().cloned().collect::<BTreeSet<_>>(),
        urls(&spare)
    );
}

#[test]
fn flats_of_all_sessions_are_not_used_when_every_session_has_its_own() {
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
        flats("fall", "2026-04-19"),
        darks("d"),
    ]));
    let shared = flats("fall", "2026-04-19");
    project.assign(&urls(&shared), &CaptureScope::all());
    let warnings = project.stacked_session().warnings();
    let notes: Vec<_> = warnings
        .iter()
        .filter(|w| w.message.starts_with("Flats"))
        .collect();
    assert_eq!(
        notes.iter().map(|w| w.message.clone()).collect::<Vec<_>>(),
        vec!["Flats (2) for filter CL are not used: every session with lights of this filter has flats of its own.".to_string()]
    );
    assert_eq!(notes[0].severity, WarningSeverity::Info);
    assert_eq!(
        notes[0].frames.iter().cloned().collect::<BTreeSet<_>>(),
        urls(&shared)
    );
}

#[test]
fn one_night_keeps_the_old_messages() {
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        flats_filter("fa", "2026-04-20", Some("DB")),
        darks("d"),
    ]));
    let messages: Vec<String> = project
        .stacked_session()
        .warnings()
        .into_iter()
        .map(|w| w.message)
        .collect();
    assert!(messages.contains(
        &"Lights (3) with filter CL have no flats. They are calibrated without a flat.".to_string()
    ));
}

// MARK: - Overview

#[test]
fn lists_what_each_session_has_and_where_it_comes_from() {
    let mut project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        lights_of("lbd", "2026-04-21", 2, Some("DB"), 120.0, None),
        flats("fa", "2026-04-20"),
        flats_filter("fall", "2026-04-19", Some("DB")),
        darks("d"),
    ]));
    project.assign(
        &urls(&flats_filter("fall", "2026-04-19", Some("DB"))),
        &CaptureScope::all(),
    );

    let overview = project.session_overview();
    let rows = &overview.rows;
    assert_eq!(
        rows.iter().map(|r| r.title.clone()).collect::<Vec<_>>(),
        strings(&["All Sessions", TITLE_A, TITLE_B])
    );
    assert_eq!(
        rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        vec![
            CaptureScope::all(),
            CaptureScope::session(NIGHT_A),
            CaptureScope::session(NIGHT_B)
        ]
    );
    assert_eq!(rows.len(), 3);
    let (all, a, b) = (&rows[0], &rows[1], &rows[2]);
    let texts = |cells: &[stack_stacking::session_calibration::OverviewCell]| {
        cells.iter().map(|c| c.text.clone()).collect::<Vec<_>>()
    };
    let origins = |cells: &[stack_stacking::session_calibration::OverviewCell]| {
        cells.iter().map(|c| c.origin).collect::<Vec<_>>()
    };
    assert!(all.lights.is_empty());
    assert_eq!(texts(&all.flats), strings(&["DB · 2 frames"]));
    assert_eq!(origins(&all.flats), vec![Origin::Own]);
    assert_eq!(texts(&all.darks), strings(&["60 s · 3 frames"]));

    assert_eq!(a.lights, strings(&["CL · 3 × 60 s"]));
    assert_eq!(texts(&a.flats), strings(&["CL · 2 frames"]));
    assert_eq!(origins(&a.flats), vec![Origin::Own]);
    assert_eq!(
        texts(&a.darks),
        strings(&["60 s · 3 frames (All Sessions)"])
    );
    assert_eq!(origins(&a.darks), vec![Origin::AllSessions]);

    assert_eq!(b.lights, strings(&["CL · 3 × 60 s", "DB · 2 × 120 s"]));
    // Night B has no CL flat, but DB's comes from All Sessions.
    assert_eq!(
        texts(&b.flats),
        strings(&["CL · no flat", "DB · 2 frames (All Sessions)"])
    );
    assert_eq!(
        origins(&b.flats),
        vec![Origin::Missing, Origin::AllSessions]
    );
    assert_eq!(
        b.flats.iter().map(|c| c.warns).collect::<Vec<_>>(),
        vec![true, false]
    );
    // The 120 s lights get the 60 s dark, which is not their exposure.
    assert_eq!(
        b.darks.iter().map(|c| c.warns).collect::<Vec<_>>(),
        vec![false, true]
    );
    assert!(a.bias.is_none());
}

#[test]
fn one_frame_is_not_plural() {
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats_of("fa", "2026-04-20", 1, Some("CL")),
        bias_of("b", "2026-04-19", 1),
        darks_of("d", 60.0, 1, "2026-04-19", None),
    ]));
    let overview = project.session_overview();
    let rows = &overview.rows;
    let all = rows.iter().find(|r| r.id == CaptureScope::all()).unwrap();
    let a = rows
        .iter()
        .find(|r| r.id == CaptureScope::session(NIGHT_A))
        .unwrap();
    assert_eq!(all.bias.as_ref().map(|c| c.text.as_str()), Some("1 frame"));
    assert_eq!(
        a.bias.as_ref().map(|c| c.text.as_str()),
        Some("1 frame (All Sessions)")
    );
    assert_eq!(
        a.flats.iter().map(|c| c.text.clone()).collect::<Vec<_>>(),
        strings(&["CL · 1 frame"])
    );
    assert_eq!(
        a.darks.iter().map(|c| c.text.clone()).collect::<Vec<_>>(),
        strings(&["60 s · 1 frame (All Sessions)"])
    );
}

#[test]
fn is_empty_while_the_project_is_one_session() {
    assert!(
        project_of(join(vec![
            lights("la", "2026-04-20"),
            flats("fa", "2026-04-20"),
            darks("d")
        ]))
        .session_overview()
        .rows
        .is_empty()
    );
}

#[test]
fn shows_a_bias_of_own_or_of_all_sessions() {
    let project = project_of(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        bias_of("b", "2026-04-19", 2),
    ]));
    let overview = project.session_overview();
    let rows = &overview.rows;
    assert_eq!(
        rows.first()
            .and_then(|r| r.bias.as_ref())
            .map(|c| c.text.as_str()),
        Some("2 frames")
    );
    assert_eq!(
        rows.iter()
            .skip(1)
            .map(|r| r.bias.as_ref().map(|c| c.text.clone()))
            .collect::<Vec<_>>(),
        vec![
            Some("2 frames (All Sessions)".to_string()),
            Some("2 frames (All Sessions)".to_string())
        ]
    );
}

// MARK: - Names that outlive a run

#[test]
fn a_session_is_labelled_by_its_name_else_its_night_else_no_date() {
    let frames = join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        lights("lt", "2026-04-22"),
        vec![(
            frame("ln0", FrameType::Light, Some("CL"), Some(60.0), None),
            FrameGroup::Lights,
        )],
        flats("fa", "2026-04-20"),
    ]);
    let mut project = project(frames);
    project.rename_session(NIGHT_A, Some("Dark site"));
    project.add_session("Trip", Some("manual-trip".to_string()));
    project.assign(
        &urls(&lights("lt", "2026-04-22")),
        &CaptureScope::session("manual-trip"),
    );
    let map = project.stacked_session().session_map;

    assert_eq!(
        map.order,
        strings(&[NIGHT_A, NIGHT_B, "manual-trip", "nodate"])
    );
    assert_eq!(
        map.labels,
        BTreeMap::from([
            (NIGHT_A.to_string(), "Dark site".to_string()),
            (NIGHT_B.to_string(), "2026-04-21".to_string()),
            ("manual-trip".to_string(), "Trip".to_string()),
            ("nodate".to_string(), "No Date".to_string()),
        ])
    );
    // The titles on the screen are the ones in the project's language.
    assert!(map.titles[NIGHT_A] == "Dark site" && map.titles["manual-trip"] == "Trip");
}
