//! Port of the calibration-set suites of `SessionSetsTests` (SIDEREA-105, SIDEREA-222): `SessionSetsTests`,
//! `SessionFilterSeparationTests`, `SessionMergedNightsTests`, `SessionSetNamingTests` and `SessionOverviewSetsTests`. Sessions come
//! from lights only; flats, darks and bias are for All Sessions unless the user assigns them to a set of light sessions; a master is
//! made per filter or exposure time for each such set, and filters are never mixed.
//!
//! Left out because they need the pipeline or the run log (SIDEREA-247/254): the `StackingPipeline.steps` list and
//! `MasterFrameStep.id` assertions of `theSlotStepsAndMastersOfASetCarryTheKey`, and `theLogNamesTheSessionsOfASetInItsGroupsAndMasters`
//! (`StackingLogHeader`). The label part of `theLabelUsesTheNamesTheUserGave...` is checked in English only.

mod calibration_support;

use std::collections::{BTreeMap, BTreeSet};

use calibration_support::*;
use stack_core::FrameType;
use stack_stacking::calibration_matrix::{Origin, built_master_slots};
use stack_stacking::time::Zone;
use stack_stacking::{
    CaptureScope, FrameGroup, FrameProject, MasterChoice, NoBookmarks, WarningSeverity,
};

fn join(parts: Vec<Frames>) -> Frames {
    parts.into_iter().flatten().collect()
}

fn set_ab() -> CaptureScope {
    scope_of(&[NIGHT_A, NIGHT_B])
}

fn restore(project: &mut FrameProject, frames: Frames) {
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
}

/// Three nights of CL lights and nothing else.
fn three_nights() -> FrameProject {
    project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        lights("lc", "2026-04-22"),
    ]))
}

fn undated_lights(filter: Option<&str>) -> Frames {
    (0..3)
        .map(|index| {
            (
                frame(
                    &format!("ln{index}"),
                    FrameType::Light,
                    filter,
                    Some(60.0),
                    None,
                ),
                FrameGroup::Lights,
            )
        })
        .collect()
}

fn warning_messages(project: &FrameProject) -> Vec<String> {
    project
        .stacked_session()
        .warnings()
        .into_iter()
        .map(|w| w.message)
        .collect()
}

fn sessions_of(sets: &[stack_stacking::FrameSet]) -> Vec<Vec<String>> {
    sets.iter().map(|set| set.sessions.clone()).collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

// MARK: - The sets

#[test]
fn a_flat_assigned_to_two_sessions_is_one_set_for_both_and_no_other_session_sees_it() {
    let mut project = three_nights();
    restore(&mut project, flats("f", "2026-04-20"));
    project.assign(&urls(&flats("f", "2026-04-20")), &set_ab());
    let sets = project.stacked_session().frame_sets();

    assert_eq!(sets.flats.len(), 1);
    assert_eq!(sets.flats[0].sessions, strings(&[NIGHT_A, NIGHT_B]));
    assert_eq!(
        sets.flats[0].session().as_deref(),
        Some("night-2026-04-20+night-2026-04-21")
    );
    let a = sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)).unwrap();
    assert_eq!(sets.flat_set_in_session(Some("CL"), Some(NIGHT_B)), Some(a));
    assert_eq!(sets.flat_set_in_session(Some("CL"), Some(NIGHT_C)), None);
}

#[test]
fn one_master_is_made_per_filter_and_per_set_of_sessions() {
    let mut project = three_nights();
    let ab = flats("fab", "2026-04-20");
    let c = flats("fc", "2026-04-22");
    let all = flats_filter("fall", "2026-04-19", Some("Ha"));
    restore(&mut project, join(vec![ab.clone(), c.clone(), all]));
    project.assign(&urls(&ab), &set_ab());
    project.assign(&urls(&c), &CaptureScope::session(NIGHT_C));
    let sets = project.stacked_session().frame_sets();

    let sessions: Vec<String> = sets
        .flats
        .iter()
        .map(|set| {
            format!(
                "{}:{}",
                set.label.as_deref().unwrap_or("-"),
                set.sessions.join("+")
            )
        })
        .collect();
    assert_eq!(
        sessions,
        vec![
            format!("CL:{NIGHT_A}+{NIGHT_B}"),
            format!("CL:{NIGHT_C}"),
            "Ha:".to_string()
        ]
    );
    // The Ha flats serve no light of this project, so only the two sets of CL are built.
    assert_eq!(
        built_master_slots(&project.stacked_session(), &BTreeSet::new()),
        vec![
            flat_in("CL", &format!("{NIGHT_A}+{NIGHT_B}")),
            flat_in("CL", NIGHT_C)
        ]
    );
}

#[test]
fn a_session_takes_every_frame_assigned_to_it_and_sessions_with_the_same_frames_share_a_master() {
    let mut project = three_nights();
    let both = flats_of("fab", "2026-04-20", 2, Some("CL"));
    let only_a = flats_of("fa", "2026-04-20", 1, Some("CL"));
    restore(&mut project, join(vec![both.clone(), only_a.clone()]));
    project.assign(&urls(&both), &set_ab());
    project.assign(&urls(&only_a), &CaptureScope::session(NIGHT_A));
    let sets = project.stacked_session().frame_sets();

    // A has both kinds of flats, B only the shared ones: two masters, one for A and one for B.
    let a = sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)).unwrap();
    let b = sets.flat_set_in_session(Some("CL"), Some(NIGHT_B)).unwrap();
    assert_ne!(a, b);
    assert!(sets.flats[a].sessions == strings(&[NIGHT_A]) && sets.flats[a].frames.len() == 3);
    assert!(sets.flats[b].sessions == strings(&[NIGHT_B]) && sets.flats[b].frames.len() == 2);
}

#[test]
fn a_dark_assigned_to_a_set_beats_the_dark_of_all_sessions_for_those_sessions_only() {
    let mut project = three_nights();
    let own = darks("dab");
    let shared = darks("dall");
    restore(&mut project, join(vec![own.clone(), shared]));
    project.assign(&urls(&own), &set_ab());
    let sets = project.stacked_session().frame_sets();

    let for_a = sets.dark_set_in_session(Some(60.0), Some(NIGHT_A)).unwrap();
    let for_c = sets.dark_set_in_session(Some(60.0), Some(NIGHT_C)).unwrap();
    assert_eq!(
        sets.darks[for_a.index].sessions,
        strings(&[NIGHT_A, NIGHT_B])
    );
    assert_eq!(
        sets.dark_set_in_session(Some(60.0), Some(NIGHT_B))
            .map(|d| d.index),
        Some(for_a.index)
    );
    assert!(sets.darks[for_c.index].sessions.is_empty());
}

#[test]
fn bias_follows_the_same_rule() {
    let mut project = three_nights();
    let own = bias_frames("bab");
    restore(&mut project, join(vec![own.clone(), bias_frames("ball")]));
    project.assign(&urls(&own), &set_ab());
    let sets = project.stacked_session().frame_sets();

    assert_eq!(sets.bias_set(Some(NIGHT_A)), sets.bias_set(Some(NIGHT_B)));
    assert_eq!(
        sets.bias_sets[sets.bias_set(Some(NIGHT_A)).unwrap()].sessions,
        strings(&[NIGHT_A, NIGHT_B])
    );
    assert!(
        sets.bias_sets[sets.bias_set(Some(NIGHT_C)).unwrap()]
            .sessions
            .is_empty()
    );
    // The master of a set is corrected with the bias that serves all its sessions.
    let of_a = sets.bias_set(Some(NIGHT_A));
    assert_eq!(
        sets.bias_set_for_sessions(&strings(&[NIGHT_A, NIGHT_B])),
        of_a
    );
    assert_eq!(
        sets.bias_set_for_sessions(&strings(&[NIGHT_A, NIGHT_C])),
        of_a
    );
    assert_eq!(
        sets.bias_set_for_sessions(&[]),
        sets.bias_set(Some(NIGHT_C))
    );
}

#[test]
fn the_map_is_only_needed_while_an_assignment_leaves_the_one_session_of_lights_out() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(flats_of("f", "2026-04-20", 1, Some("CL")));
    frames.extend(darks("d"));
    let mut project = project(frames);
    let flat_url = url("f0");
    let one = BTreeSet::from([flat_url]);
    // One session of lights and a flat assigned to it, or to it and another: the same as no assignment.
    project.assign(&one, &CaptureScope::session(NIGHT_A));
    assert!(project.stacked_session().session_map.is_empty());
    project.assign(&one, &set_ab());
    assert!(project.stacked_session().session_map.is_empty());
    // A flat assigned to a session without lights is not for these lights: the map is there and the flat is not used.
    project.assign(&one, &CaptureScope::session(NIGHT_C));
    let stacked = project.stacked_session();
    assert!(!stacked.session_map.is_empty() && stacked.session_map.order == strings(&[NIGHT_A]));
    assert_eq!(
        stacked
            .frame_sets()
            .flat_set_in_session(Some("CL"), Some(NIGHT_A)),
        None
    );
    assert!(warning_messages(&project).contains(&format!(
        "Flats (1) belong to {TITLE_C}, which has no light frames. They are not used."
    )));
}

#[test]
fn lights_in_several_sessions_always_need_the_map_and_every_light_is_in_it() {
    let project = three_nights();
    let map = project.stacked_session().session_map;
    assert_eq!(map.order, strings(&[NIGHT_A, NIGHT_B, NIGHT_C]));
    assert_eq!(map.scopes.len(), 9);
}

// MARK: - Filters are never mixed

#[test]
fn flats_of_another_filter_are_not_taken_though_they_are_assigned_to_the_session() {
    // DB flats in a session with CL lights only: no flat, a warning for the lights and an info for the flats.
    let db = flats_filter("fdb", "2026-04-20", Some("DB"));
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        db.clone(),
    ]));
    project.assign(&urls(&db), &CaptureScope::session(NIGHT_A));
    let sets = project.stacked_session().frame_sets();

    assert_eq!(sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)), None);
    let warnings = project.stacked_session().warnings();
    let missing: Vec<_> = warnings
        .iter()
        .filter(|w| w.severity == WarningSeverity::Warning && w.message.contains("no flats"))
        .collect();
    assert_eq!(missing.len(), 2);
    assert_eq!(
        missing[0].message,
        format!(
            "Lights (3) of {TITLE_A} with filter CL have no flats. They are calibrated without a flat."
        )
    );
    let unused: Vec<String> = warnings
        .iter()
        .filter(|w| w.severity == WarningSeverity::Info && w.message.starts_with("Flats"))
        .map(|w| w.message.clone())
        .collect();
    assert_eq!(
        unused,
        vec![format!(
            "Flats (2) of {TITLE_A} are for filter DB, which no light frame of that session has. They are not used."
        )]
    );
}

#[test]
fn flats_of_another_filter_in_all_sessions_are_not_taken_either() {
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats_filter("fdb", "2026-04-20", Some("DB")),
    ]));
    assert_eq!(
        project
            .stacked_session()
            .frame_sets()
            .flat_set_in_session(Some("CL"), Some(NIGHT_A)),
        None
    );
    let warnings = project.stacked_session().warnings();
    assert_eq!(
        warnings
            .iter()
            .filter(|w| w.severity == WarningSeverity::Warning && w.message.contains("no flats"))
            .count(),
        2
    );
    assert!(warnings.iter().any(|w| w.severity == WarningSeverity::Info
        && w.message
            == "Flats (2) are for filter DB, which no light frame has. They are not used."));
}

#[test]
fn a_plain_project_mixes_no_filters_either() {
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        flats_filter("fdb", "2026-04-20", Some("DB")),
    ]));
    assert!(project.stacked_session().session_map.is_empty());
    let warnings = project.stacked_session().warnings();
    assert!(warnings.iter().any(|w| w.severity == WarningSeverity::Warning
        && w.message == "Lights (3) with filter CL have no flats. They are calibrated without a flat."));
    assert!(warnings.iter().any(|w| w.severity == WarningSeverity::Info
        && w.message
            == "Flats (2) are for filter DB, which no light frame has. They are not used."));
}

#[test]
fn a_flat_without_a_filter_is_paired_with_one_filter_of_lights_but_not_with_two() {
    let unnamed = flats_filter("fn", "2026-04-20", None);
    let mut one = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        unnamed.clone(),
    ]));
    one.assign(&urls(&unnamed), &set_ab());
    let sets = one.stacked_session().frame_sets();
    assert!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_A))
            .is_some()
    );
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B)),
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_A))
    );

    // Two filters of lights in the session: the unnamed flat cannot tell which one it is for.
    let mut two = project(join(vec![
        lights("la", "2026-04-20"),
        lights_of("lad", "2026-04-20", 3, Some("DB"), 60.0, None),
        lights("lb", "2026-04-21"),
        unnamed.clone(),
    ]));
    two.assign(&urls(&unnamed), &set_ab());
    let two_sets = two.stacked_session().frame_sets();
    assert_eq!(
        two_sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)),
        None
    );
    assert_eq!(
        two_sets.flat_set_in_session(Some("DB"), Some(NIGHT_A)),
        None
    );
    // Night B has one filter only, so it pairs.
    assert!(
        two_sets
            .flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .is_some()
    );
}

#[test]
fn a_flat_without_a_filter_is_paired_in_a_plain_project_too() {
    let paired = project(join(vec![
        lights("la", "2026-04-20"),
        flats_filter("fn", "2026-04-20", None),
    ]));
    assert!(
        paired
            .stacked_session()
            .frame_sets()
            .flat_set_in_session(Some("CL"), None)
            .is_some()
    );
    let ambiguous = project(join(vec![
        lights("la", "2026-04-20"),
        lights_of("lad", "2026-04-20", 3, Some("DB"), 60.0, None),
        flats_filter("fn", "2026-04-20", None),
    ]));
    assert_eq!(
        ambiguous
            .stacked_session()
            .frame_sets()
            .flat_set_in_session(Some("CL"), None),
        None
    );
}

// MARK: - Flats of several nights in one master

#[test]
fn unassigned_flats_of_one_filter_from_two_nights_are_kept_apart_by_night() {
    // SIDEREA-222: two evenings of flats are two masters, and nothing is merged, so there is nothing to warn about.
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    assert!(
        warning_messages(&project)
            .iter()
            .all(|m| !m.contains("nights"))
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flats.len(), 2);
    assert_eq!(
        sessions_of(&sets.flats)
            .into_iter()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            strings(&["night-2026-04-19"]),
            strings(&["night-2026-04-21"])
        ])
    );
    assert!(sets.flats.iter().all(|set| set.frames.len() == 2));
    assert_eq!(
        project.stacked_session().session_map.auto_flat_nights,
        BTreeSet::from([
            "night-2026-04-19".to_string(),
            "night-2026-04-21".to_string()
        ])
    );
}

#[test]
fn lights_take_the_flat_of_their_night_else_the_nearest_earlier_then_the_next_later() {
    let project = project(join(vec![
        lights("la", "2026-04-18"),
        lights("lb", "2026-04-21"),
        lights("lc", "2026-04-23"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    let sets = project.stacked_session().frame_sets();
    let night_of = |session: &str| -> Option<String> {
        sets.flat_set_in_session(Some("CL"), Some(session))
            .and_then(|index| sets.flats[index].sessions.first().cloned())
    };
    assert_eq!(
        night_of("night-2026-04-21").as_deref(),
        Some("night-2026-04-21"),
        "its own night"
    );
    assert_eq!(
        night_of("night-2026-04-23").as_deref(),
        Some("night-2026-04-21"),
        "no flat that night: the nearest earlier"
    );
    assert_eq!(
        night_of("night-2026-04-18").as_deref(),
        Some("night-2026-04-19"),
        "nothing earlier: the next later"
    );
    assert_eq!(
        sets.flat_set_in_session(Some("Ha"), Some("night-2026-04-21")),
        None,
        "another filter is never taken"
    );
}

#[test]
fn a_flat_set_of_several_sessions_is_never_taken_as_the_flat_of_the_nearest_night() {
    // The CL flats of nights 19 and 21 are kept apart by night; the Ha flats are one set of both nights, assigned by hand.
    let ha = flats_filter("fha", "2026-04-19", Some("Ha"));
    let mut project = project(join(vec![
        lights("lc", "2026-04-21"),
        lights_of("lh", "2026-04-25", 3, Some("Ha"), 60.0, None),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
        ha.clone(),
    ]));
    project.assign(&urls(&ha), &set_of_nights());
    let stacked = project.stacked_session();
    assert_eq!(
        stacked.session_map.auto_flat_nights,
        BTreeSet::from([
            "night-2026-04-19".to_string(),
            "night-2026-04-21".to_string()
        ])
    );
    let sets = stacked.frame_sets();
    // Night 25 has no Ha flat of its own, and the set of two other nights is assigned only to them.
    assert_eq!(
        sets.flat_set_in_session(Some("Ha"), Some("night-2026-04-25")),
        None
    );
    // The CL flats of night 21 are still the nearest earlier ones for a CL night without flats.
    assert!(
        sets.flat_set_in_session(Some("CL"), Some("night-2026-04-21"))
            .is_some()
    );
}

fn set_of_nights() -> CaptureScope {
    scope_of(&["night-2026-04-19", "night-2026-04-21"])
}

#[test]
fn a_filter_the_person_started_to_assign_keeps_its_other_flats_in_all_sessions() {
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-25"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    project.assign(
        &urls(&flats("fa", "2026-04-19")),
        &CaptureScope::session(NIGHT_A),
    );
    // fb is the only flat left unassigned: it stays All Sessions, and what was assigned wins.
    assert!(
        project
            .stacked_session()
            .session_map
            .auto_flat_nights
            .is_empty()
    );
    assert!(
        project
            .stacked_session()
            .frame_sets()
            .flats
            .iter()
            .any(|set| set.sessions.is_empty() && set.frames.len() == 2)
    );
}

#[test]
fn flats_of_two_nights_stay_in_all_sessions_when_another_flat_of_their_filter_was_assigned_by_hand()
{
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-25"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
        flats("fc", "2026-04-23"),
    ]));
    project.assign(
        &urls(&flats("fa", "2026-04-19")),
        &CaptureScope::session(NIGHT_A),
    );
    // Without the assignment fb and fc would be kept apart by night; with it the person has started to decide, so the stack
    // splits nothing by itself and both stay All Sessions.
    let map = project.stacked_session().session_map;
    assert!(map.auto_flat_nights.is_empty());
    assert!(
        project
            .stacked_session()
            .frame_sets()
            .flats
            .iter()
            .any(|set| set.sessions.is_empty() && set.frames.len() == 4)
    );
}

#[test]
fn a_flat_somebody_assigned_is_only_taken_where_it_was_assigned() {
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-25"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    let mut both = urls(&flats("fa", "2026-04-19"));
    both.extend(urls(&flats("fb", "2026-04-21")));
    project.assign(&both, &CaptureScope::session(NIGHT_A));
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some("night-2026-04-25")),
        None
    );
    assert!(
        project
            .stacked_session()
            .session_map
            .auto_flat_nights
            .is_empty()
    );
}

// SIDEREA-222, decision by Philipp: a filter with any lights outside a night session is not split by night.

#[test]
fn a_filter_with_lights_without_a_date_keeps_its_flats_in_all_sessions() {
    // Lights of CL are in night-04-21 (3) and in "nodate" (3); flats of CL are from 19 and 21 Apr (2 + 2). Nothing can say which night
    // the undated lights belong to, so the flats stay one master of All Sessions: 1 set of 4 frames, no auto night.
    let project = project(join(vec![
        undated_lights(Some("CL")),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    let map = project.stacked_session().session_map;
    assert!(map.auto_flat_nights.is_empty());
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        sets.flats
            .iter()
            .map(|s| s.frames.len())
            .collect::<Vec<_>>(),
        vec![4]
    );
    assert!(sets.flats.iter().all(|set| set.sessions.is_empty()));
    assert!(
        sets.flat_set_in_session(Some("CL"), Some("nodate"))
            .is_some(),
        "the undated lights keep the merged flat"
    );
    assert!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .is_some()
    );
    assert!(
        warning_messages(&project)
            .iter()
            .any(|m| m.contains("taken on 2 nights and are merged")),
        "the merge is told"
    );
}

#[test]
fn flats_without_a_filter_stay_together_when_the_lights_they_pair_with_are_undated() {
    // The flats name no filter and are paired with the one filter of the lights (CL). CL has undated lights, so the flats of 19 and 21
    // Apr stay one master of All Sessions (1 set of 4 frames) and the undated lights get it.
    let project = project(join(vec![
        undated_lights(Some("CL")),
        lights("lb", "2026-04-21"),
        flats_filter("fa", "2026-04-19", None),
        flats_filter("fb", "2026-04-21", None),
    ]));
    assert!(
        project
            .stacked_session()
            .session_map
            .auto_flat_nights
            .is_empty()
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        sets.flats
            .iter()
            .map(|s| s.frames.len())
            .collect::<Vec<_>>(),
        vec![4]
    );
    assert!(sets.flats.iter().all(|set| set.sessions.is_empty()));
    assert!(
        sets.flat_set_in_session(Some("CL"), Some("nodate"))
            .is_some()
    );
    assert!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .is_some()
    );
}

#[test]
fn flats_without_a_filter_are_kept_apart_by_night_and_night_lights_take_the_nearest() {
    // Lights of CL from 20 Apr only; flats without a filter from 19 and 21 Apr. Nothing is outside a night, so the flats are two sets
    // (one per night), and the lights of 20 Apr take the nearest earlier one (19 Apr), as they would for flats that name CL.
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        flats_filter("fa", "2026-04-19", None),
        flats_filter("fb", "2026-04-21", None),
    ]));
    assert_eq!(
        project.stacked_session().session_map.auto_flat_nights,
        BTreeSet::from([
            "night-2026-04-19".to_string(),
            "night-2026-04-21".to_string()
        ])
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flats.len(), 2);
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_A))
            .map(|i| sets.flats[i].sessions.clone()),
        Some(strings(&["night-2026-04-19"]))
    );
}

#[test]
fn flats_without_a_filter_are_not_taken_for_a_light_filter_when_two_filters_share_the_session() {
    // Two filters of lights in 20 Apr: an unnamed flat cannot tell which one it is for, so neither takes the nearest night's.
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        lights_of("lad", "2026-04-20", 3, Some("DB"), 60.0, None),
        flats_filter("fa", "2026-04-19", None),
        flats_filter("fb", "2026-04-21", None),
    ]));
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)), None);
    assert_eq!(sets.flat_set_in_session(Some("DB"), Some(NIGHT_A)), None);
}

// The other direction: the lights name no filter and the flats name one (CL).

#[test]
fn flats_of_one_filter_stay_together_when_the_lights_without_a_filter_are_undated() {
    // Undated lights without a FILTER pair with the flats of CL, the only filter the flats name. They are outside a night, so the flats
    // of 19 and 21 Apr stay one master of All Sessions: 2 + 2 = 1 set of 4 frames, no auto night.
    let project = project(join(vec![
        undated_lights(None),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    assert!(
        project
            .stacked_session()
            .session_map
            .auto_flat_nights
            .is_empty()
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        sets.flats
            .iter()
            .map(|s| s.frames.len())
            .collect::<Vec<_>>(),
        vec![4]
    );
    assert!(sets.flats.iter().all(|set| set.sessions.is_empty()));
    // Staying together is only worth something if these lights then get that master. They are the only session of the stack, which then
    // counts as a plain one: they carry no session id (not "nodate").
    assert!(
        sets.lights
            .iter()
            .flat_map(|set| &set.groups)
            .all(|group| group.session().is_none())
    );
    assert_eq!(sets.flat_set_in_session(None, None), Some(0));
}

#[test]
fn lights_without_a_filter_take_the_nearest_earlier_night_flat_of_the_one_filter_there_is() {
    // Lights without a FILTER from 20 Apr only; flats of CL from 19 and 21 Apr. Nothing is outside a night, so the flats are two sets and
    // the lights, one filter and one named filter of flats, take the nearest earlier night: 19 Apr.
    let project = project(join(vec![
        lights_of("la", "2026-04-20", 3, None, 60.0, None),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    assert_eq!(
        project.stacked_session().session_map.auto_flat_nights,
        BTreeSet::from([
            "night-2026-04-19".to_string(),
            "night-2026-04-21".to_string()
        ])
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flats.len(), 2);
    assert_eq!(
        sets.flat_set_in_session(None, Some(NIGHT_A))
            .map(|i| sets.flats[i].sessions.clone()),
        Some(strings(&["night-2026-04-19"]))
    );
}

#[test]
fn lights_merged_into_a_hand_made_session_keep_the_flats_together() {
    // Lights la (20 Apr) and lb (21 Apr), flats of 19 and 21 Apr. Merging 20 Apr into a session made by hand puts la outside a night: the
    // flats of CL are one master of All Sessions that both sessions take.
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    assert_eq!(
        project.stacked_session().session_map.auto_flat_nights.len(),
        2,
        "split before the merge"
    );
    project.add_session("Trip", Some("manual-trip".to_string()));
    project.merge_session(NIGHT_A, "manual-trip");
    assert!(
        project
            .stacked_session()
            .session_map
            .auto_flat_nights
            .is_empty()
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        sets.flats
            .iter()
            .map(|s| s.frames.len())
            .collect::<Vec<_>>(),
        vec![4]
    );
    assert!(
        sets.flat_set_in_session(Some("CL"), Some("manual-trip"))
            .is_some()
    );
    assert!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .is_some()
    );
}

#[test]
fn lights_merged_into_a_night_stay_in_that_night_and_take_its_flat() {
    // Flats of 20 and 21 Apr, lights of both nights; before the merge each night takes its own flat. Merging 20 Apr into 21 Apr leaves
    // every light in a night, so the filter is still split, and all the lights are in 21 Apr and take its flat.
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-20"),
        flats("fb", "2026-04-21"),
    ]));
    let before = project.stacked_session().frame_sets();
    assert_eq!(
        before
            .flat_set_in_session(Some("CL"), Some(NIGHT_A))
            .map(|i| before.flats[i].sessions.clone()),
        Some(strings(&[NIGHT_A]))
    );
    project.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(
        project.stacked_session().session_map.auto_flat_nights,
        BTreeSet::from([NIGHT_A.to_string(), NIGHT_B.to_string()])
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flats.len(), 2);
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .map(|i| sets.flats[i].sessions.clone()),
        Some(strings(&[NIGHT_B]))
    );
    assert_eq!(
        sets.lights
            .iter()
            .flat_map(|set| &set.groups)
            .map(|group| group.session())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([Some(NIGHT_B.to_string())]),
        "the moved lights are in 21 Apr"
    );
}

#[test]
fn a_masters_only_run_builds_one_flat_master_per_night() {
    // No lights: nothing is outside a night session, so the flats of 19 and 21 Apr are two sets of 2.
    let project = project(join(vec![
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    assert_eq!(
        project
            .stacked_session()
            .frame_sets()
            .flats
            .iter()
            .map(|s| s.frames.len())
            .collect::<Vec<_>>(),
        vec![2, 2]
    );
}

#[test]
fn a_filter_with_lights_in_a_hand_made_session_keeps_its_flats_in_all_sessions() {
    // Lights la (night 20) and lb (night 21); lb is moved to a session made by hand. That one has no night, so no night flat can be
    // picked for it: the flats of 19 and 21 Apr stay one master that serves both sessions.
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    project.add_session("Trip", Some("manual-trip".to_string()));
    project.assign(
        &urls(&lights("lb", "2026-04-21")),
        &CaptureScope::session("manual-trip"),
    );
    assert!(
        project
            .stacked_session()
            .session_map
            .auto_flat_nights
            .is_empty()
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        sets.flats
            .iter()
            .map(|s| s.frames.len())
            .collect::<Vec<_>>(),
        vec![4]
    );
    assert!(
        sets.flat_set_in_session(Some("CL"), Some("manual-trip"))
            .is_some()
    );
    assert!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_A))
            .is_some()
    );
}

#[test]
fn a_filter_without_such_lights_is_still_split_next_to_one_that_is_not() {
    // CL has undated lights and is not split; Ha has only night lights and its flats from two nights are.
    let project = project(join(vec![
        undated_lights(Some("CL")),
        lights("la", "2026-04-20"),
        lights_of("ha", "2026-04-20", 3, Some("Ha"), 60.0, None),
        lights_of("hb", "2026-04-22", 3, Some("Ha"), 60.0, None),
        flats("ca", "2026-04-19"),
        flats("cb", "2026-04-21"),
        flats_filter("xa", "2026-04-19", Some("Ha")),
        flats_filter("xb", "2026-04-21", Some("Ha")),
    ]));
    let sets = project.stacked_session().frame_sets();
    assert_eq!(
        project.stacked_session().session_map.auto_flat_nights,
        BTreeSet::from([
            "night-2026-04-19".to_string(),
            "night-2026-04-21".to_string()
        ])
    );
    let cl: Vec<_> = sets
        .flats
        .iter()
        .filter(|s| s.label.as_deref() == Some("CL"))
        .collect();
    assert_eq!(
        cl.iter().map(|s| s.frames.len()).collect::<Vec<_>>(),
        vec![4]
    );
    assert!(cl.iter().all(|set| set.sessions.is_empty()));
    let ha: Vec<_> = sets
        .flats
        .iter()
        .filter(|s| s.label.as_deref() == Some("Ha"))
        .collect();
    assert_eq!(
        ha.iter()
            .map(|s| s.sessions.clone())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            strings(&["night-2026-04-19"]),
            strings(&["night-2026-04-21"])
        ])
    );
    assert_eq!(
        sets.flat_set_in_session(Some("Ha"), Some(NIGHT_A))
            .map(|i| sets.flats[i].sessions.clone()),
        Some(strings(&["night-2026-04-19"]))
    );
}

#[test]
fn undated_flats_stay_together_and_serve_a_night_without_flats_before_the_nearest_night_flat() {
    // Flats of CL: 2 from 19 Apr, 2 from 21 Apr and 2 without a date. The undated ones stay one master of All Sessions (they are not a
    // night). Lights of 20 and 23 Apr have no flat of their own night: they take the shared undated master, which beats the nearest
    // night flat (the same rule as everywhere: All Sessions serves a session that has none of its own). Lights of 21 Apr take their own.
    let undated_flats: Frames = (0..2)
        .map(|index| {
            (
                frame(
                    &format!("fu{index}"),
                    FrameType::Flat,
                    Some("CL"),
                    Some(1.0),
                    None,
                ),
                FrameGroup::Flats,
            )
        })
        .collect();
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        lights("lc", "2026-04-23"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
        undated_flats.clone(),
    ]));
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flats.len(), 3);
    let shared: Vec<usize> = (0..sets.flats.len())
        .filter(|&index| sets.flats[index].sessions.is_empty())
        .collect();
    assert_eq!(shared.len(), 1);
    assert_eq!(sets.flats[shared[0]].frames.len(), 2);
    assert_eq!(
        sets.flats[shared[0]]
            .frames
            .iter()
            .map(|f| f.url.clone())
            .collect::<BTreeSet<_>>(),
        urls(&undated_flats)
    );
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_A)),
        Some(shared[0])
    );
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some("night-2026-04-23")),
        Some(shared[0])
    );
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_B))
            .map(|i| sets.flats[i].sessions.clone()),
        Some(strings(&["night-2026-04-21"]))
    );
}

#[test]
fn a_night_flat_that_lights_take_as_the_nearest_is_not_reported_as_unused() {
    // Flats of 19 and 21 Apr, lights only of 20 Apr: the lights take the 19 Apr flat (nearest earlier), so the Checks must not say it
    // has no light frames. The 21 Apr flat is taken by nobody, and that note stays.
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    let notes: Vec<String> = warning_messages(&project)
        .into_iter()
        .filter(|m| m.contains("not used"))
        .collect();
    assert_eq!(notes.len(), 1);
    assert!(
        notes
            .iter()
            .all(|m| !m.contains(TITLE_A) && !m.contains("19 Apr 2026"))
    );
    assert!(notes[0].contains("21 Apr 2026"));
}

#[test]
fn night_flats_that_lights_take_as_the_nearest_get_no_unused_note_at_all() {
    // Lights of 20 Apr take the 19 Apr flat, lights of 22 Apr the 21 Apr flat: both flat nights are used.
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lc", "2026-04-22"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    assert!(
        warning_messages(&project)
            .iter()
            .all(|m| !m.contains("not used"))
    );
}

#[test]
fn with_one_session_of_lights_the_info_gives_no_advice_to_assign() {
    // Assigning flats to sessions helps nothing while the lights are in one session, so the note leaves that out.
    let project = project(join(vec![
        lights("la", "2026-04-20"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    // Left unassigned they are kept apart by night (SIDEREA-222), so there is no note.
    assert!(
        warning_messages(&project)
            .iter()
            .all(|m| !m.contains("nights"))
    );
    let sets = project.stacked_session().frame_sets();
    assert_eq!(sets.flats.len(), 2);
    // The lights of 20 Apr have no flat of their night: the nearest earlier night's (19 Apr) is taken, not the later one.
    assert_eq!(
        sets.flat_set_in_session(Some("CL"), Some(NIGHT_A))
            .map(|i| sets.flats[i].sessions.clone()),
        Some(strings(&["night-2026-04-19"]))
    );

    // The same where the flats are assigned to the one session and another flat to a session without lights: the map has a session
    // then, but only one of lights.
    let mut assigned = project.clone();
    assigned.add_session("Trip", Some("manual-trip".to_string()));
    let mut to_a = urls(&flats("fa", "2026-04-19"));
    to_a.extend(urls(&flats("fb", "2026-04-21")));
    assigned.assign(&to_a, &CaptureScope::session(NIGHT_A));
    restore(&mut assigned, flats("ft", "2026-04-22"));
    assigned.assign(
        &urls(&flats("ft", "2026-04-22")),
        &CaptureScope::session("manual-trip"),
    );
    assert!(!assigned.stacked_session().session_map.is_empty());
    let notes: Vec<String> = warning_messages(&assigned)
        .into_iter()
        .filter(|m| m.contains("nights"))
        .collect();
    assert_eq!(
        notes,
        vec![
            "Flats (4) for filter CL were taken on 2 nights and are merged into one master."
                .to_string()
        ]
    );
}

#[test]
fn one_night_or_flats_kept_apart_by_assignment_get_no_info() {
    let one_night = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-19"),
    ]));
    assert!(
        warning_messages(&one_night)
            .iter()
            .all(|m| !m.contains("nights"))
    );

    let mut apart = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-21"),
    ]));
    apart.assign(
        &urls(&flats("fa", "2026-04-19")),
        &CaptureScope::session(NIGHT_A),
    );
    apart.assign(
        &urls(&flats("fb", "2026-04-21")),
        &CaptureScope::session(NIGHT_B),
    );
    assert!(
        warning_messages(&apart)
            .iter()
            .all(|m| !m.contains("nights"))
    );
}

#[test]
fn a_set_that_merges_two_nights_names_its_sessions() {
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
        lights("lc", "2026-04-22"),
        flats("fa", "2026-04-19"),
        flats("fb", "2026-04-20"),
    ]));
    let mut both = urls(&flats("fa", "2026-04-19"));
    both.extend(urls(&flats("fb", "2026-04-20")));
    project.assign(&both, &set_ab());
    let notes: Vec<String> = warning_messages(&project)
        .into_iter()
        .filter(|m| m.contains("nights"))
        .collect();
    assert_eq!(
        notes,
        vec![format!(
            "Flats (4) of {TITLE_A}, {TITLE_B} for filter CL were taken on 2 nights and are merged into one master. Assign them to sessions if they should not be."
        )]
    );
}

#[test]
fn the_night_of_a_flat_follows_the_projects_time_zone() {
    let mut project = project(join(vec![
        lights("la", "2026-04-20"),
        lights("lb", "2026-04-21"),
    ]));
    restore(
        &mut project,
        vec![
            (
                frame(
                    "fx0",
                    FrameType::Flat,
                    Some("CL"),
                    Some(1.0),
                    Some("2026-04-19T22:00:00"),
                ),
                FrameGroup::Flats,
            ),
            (
                frame(
                    "fx1",
                    FrameType::Flat,
                    Some("CL"),
                    Some(1.0),
                    Some("2026-04-20T01:00:00"),
                ),
                FrameGroup::Flats,
            ),
        ],
    );
    // In UTC both were taken before noon of the 20th: one night, one set.
    assert_eq!(project.stacked_session().frame_sets().flats.len(), 1);
    // At UTC+12 the first is at 10:00 on the 19th, still the night of the 18th, and the second at 13:00 on the 20th, the night of the
    // 20th.
    project.time_zone = Zone::from_identifier("Etc/GMT-12").unwrap_or_else(Zone::utc);
    assert_eq!(project.stacked_session().frame_sets().flats.len(), 2);
}

// MARK: - Master names, labels and slots of a set

fn two_sessions_with_a_shared_flat() -> FrameProject {
    let mut project = three_nights();
    restore(
        &mut project,
        join(vec![flats("f", "2026-04-20"), darks("d")]),
    );
    project.assign(
        &urls(&flats("f", "2026-04-20")),
        &scope_of(&[NIGHT_B, NIGHT_A]),
    );
    project
}

const KEY_AB: &str = "night-2026-04-20+night-2026-04-21";

#[test]
fn a_set_has_a_stable_key_a_title_and_a_label_whatever_the_order() {
    let map = two_sessions_with_a_shared_flat()
        .stacked_session()
        .session_map;
    assert_eq!(
        map.title_of_key(KEY_AB),
        Some(format!("{TITLE_A}, {TITLE_B}"))
    );
    assert_eq!(
        map.label_of_key(KEY_AB).as_deref(),
        Some("2026-04-20+2026-04-21")
    );
    // The key names the sessions in any order; the title follows the order of the sessions, the label sorts.
    assert_eq!(
        map.title_of_key("night-2026-04-21+night-2026-04-20"),
        Some(format!("{TITLE_A}, {TITLE_B}"))
    );
    assert_eq!(
        map.label_of_key("night-2026-04-21+night-2026-04-20")
            .as_deref(),
        Some("2026-04-20+2026-04-21")
    );
    assert_eq!(map.title_of_key(NIGHT_C).as_deref(), Some(TITLE_C));
    assert_eq!(map.label_of_key(NIGHT_C).as_deref(), Some("2026-04-22"));
    assert_eq!(map.title_of_key("night-1999-01-01"), None);
    assert_eq!(
        map.label_of_key(&format!("night-1999-01-01+{NIGHT_A}")),
        None
    );
}

#[test]
fn the_label_uses_the_names_the_user_gave() {
    let mut project = two_sessions_with_a_shared_flat();
    project.rename_session(NIGHT_B, Some("Dark site"));
    let map = project.stacked_session().session_map;
    assert_eq!(
        map.label_of_key(KEY_AB).as_deref(),
        Some("2026-04-20+Dark site")
    );
}

#[test]
fn the_slot_and_masters_of_a_set_carry_the_key() {
    let project = two_sessions_with_a_shared_flat();
    let session = project.stacked_session();
    assert_eq!(
        project.master_slots(),
        vec![
            bias_slot(),
            dark("60"),
            flat_in("CL", KEY_AB),
            flat_in("CL", NIGHT_C)
        ]
    );
    assert_eq!(
        session.title_of_slot(&flat_in("CL", KEY_AB)),
        format!("Flat CL · {TITLE_A}, {TITLE_B}")
    );
    assert_eq!(
        built_master_slots(&session, &BTreeSet::new()),
        vec![dark("60"), flat_in("CL", KEY_AB)]
    );
}

#[test]
fn slots_of_a_set_stand_where_its_first_session_stands() {
    let order = strings(&[NIGHT_A, NIGHT_B, NIGHT_C]);
    let mut slots = vec![
        flat_in("CL", NIGHT_C),
        flat_in("CL", &format!("{NIGHT_A}+{NIGHT_B}")),
        flat_in("CL", NIGHT_B),
        flat_in("CL", NIGHT_A),
        flat("CL"),
    ];
    // A hand-written insertion sort on `precedes`, the order the Swift test sorts by.
    let mut sorted = Vec::new();
    while !slots.is_empty() {
        let mut first = 0;
        for index in 1..slots.len() {
            if slots[index].precedes(&slots[first], &order) {
                first = index;
            }
        }
        sorted.push(slots.remove(first));
    }
    assert_eq!(
        sorted.iter().map(|s| s.session.clone()).collect::<Vec<_>>(),
        vec![
            None,
            Some(NIGHT_A.to_string()),
            Some(format!("{NIGHT_A}+{NIGHT_B}")),
            Some(NIGHT_B.to_string()),
            Some(NIGHT_C.to_string()),
        ]
    );
}

#[test]
fn the_capture_date_of_a_set_comes_from_its_own_frames() {
    let session = two_sessions_with_a_shared_flat().stacked_session();
    assert_eq!(
        session
            .master_capture_date(&flat_in("CL", KEY_AB))
            .as_deref(),
        Some("2026-04-20")
    );
    let names = session.built_master_names(
        &built_master_slots(&session, &BTreeSet::new()),
        &BTreeMap::new(),
    );
    assert_eq!(
        names,
        BTreeMap::from([
            (dark("60"), "2026-04-18".to_string()),
            (flat_in("CL", KEY_AB), "2026-04-20".to_string()),
        ])
    );
}

#[test]
fn a_master_choice_of_a_set_is_stored_with_its_key() {
    let mut project = two_sessions_with_a_shared_flat();
    project.master_choices =
        BTreeMap::from([(flat_in("CL", KEY_AB), MasterChoice::Accepted("lib".into()))]);
    let data = project.encoded(&NoBookmarks).unwrap();
    let loaded = FrameProject::decode(&data, &NoBookmarks, &Zone::utc()).unwrap();
    assert_eq!(loaded.master_choices, project.master_choices);
    assert_eq!(
        project.master_choice(&flat_in("CL", KEY_AB)),
        Some(MasterChoice::Accepted("lib".into()))
    );
}

#[test]
fn the_frames_of_a_slot_are_those_assigned_to_any_of_its_sessions() {
    let mut project = three_nights();
    let g = flats_of("g", "2026-04-22", 1, Some("CL"));
    restore(
        &mut project,
        join(vec![flats("f", "2026-04-20"), g.clone()]),
    );
    project.assign(&urls(&flats("f", "2026-04-20")), &set_ab());
    project.assign(&urls(&g), &CaptureScope::session(NIGHT_C));
    let session = project.stacked_session();

    assert!(
        session.frames_in(FrameGroup::Lights, Some(KEY_AB)).len() == 6
            && session.frames_in(FrameGroup::Flats, Some(KEY_AB)).len() == 2
    );
    assert!(
        session.frames_in(FrameGroup::Lights, Some(NIGHT_C)).len() == 3
            && session.frames_in(FrameGroup::Flats, Some(NIGHT_C)).len() == 1
    );
    assert_eq!(session.frames_in(FrameGroup::Lights, None).len(), 9);
}

// MARK: - The overview

fn overview_project() -> FrameProject {
    let mut project = three_nights();
    let f = flats_of("f", "2026-04-20", 2, Some("CL"));
    let g = flats_of("g", "2026-04-22", 3, Some("CL"));
    restore(&mut project, join(vec![f.clone(), g.clone(), darks("d")]));
    project.assign(&urls(&f), &set_ab());
    project.assign(&urls(&g), &CaptureScope::session(NIGHT_C));
    project
}

#[test]
fn every_flat_cell_of_a_session_has_the_menu_for_its_flats() {
    let overview = overview_project().session_overview();
    let rows = &overview.rows;
    assert_eq!(
        rows.iter().map(|r| r.title.clone()).collect::<Vec<_>>(),
        strings(&["All Sessions", TITLE_A, TITLE_B, TITLE_C])
    );
    let a = rows[1].flats.first().unwrap();
    let c = rows[3].flats.first().unwrap();
    assert!(
        a.text == format!("CL · 2 frames (shared with {TITLE_B})") && a.origin == Origin::Shared
    );
    let pick = a.pick.as_ref().unwrap();
    assert_eq!(
        pick.flats,
        urls(&flats_of("f", "2026-04-20", 2, Some("CL")))
    );
    assert!(pick.session == NIGHT_A && pick.filter_name == "CL");
    assert_eq!(
        rows[2].flats.first().map(|cell| cell.text.clone()),
        Some(format!("CL · 2 frames (shared with {TITLE_A})"))
    );
    assert!(c.text == "CL · 3 frames" && c.origin == Origin::Own);
    assert_eq!(
        c.pick.as_ref().map(|p| p.flats.clone()),
        Some(urls(&flats_of("g", "2026-04-22", 3, Some("CL"))))
    );
    // The row of All Sessions has no menu: it is no session.
    assert!(rows[0].flats.iter().all(|cell| cell.pick.is_none()));
    // The flats of All Sessions show up in a session's row with the name of All Sessions and the menu to assign them.
    let mut lights_ha = overview_project();
    restore(
        &mut lights_ha,
        join(vec![
            flats_filter("fall", "2026-04-19", Some("Ha")),
            lights_of("lha", "2026-04-20", 3, Some("Ha"), 60.0, None),
        ]),
    );
    let overview = lights_ha.session_overview();
    let cell = overview.rows[1].flats.last().unwrap();
    assert!(
        cell.text == "Ha · 2 frames (All Sessions)"
            && cell.origin == Origin::AllSessions
            && cell.pick.as_ref().map(|p| p.filter_name.as_str()) == Some("Ha")
    );
}

#[test]
fn a_session_without_a_flat_offers_the_flats_of_the_filter_there_are() {
    let mut project = overview_project();
    project.assign(
        &urls(&flats_of("g", "2026-04-22", 3, Some("CL"))),
        &CaptureScope::session(NIGHT_B),
    );
    let overview = project.session_overview();
    let c = overview.rows[3].flats.first().unwrap();
    assert!(c.origin == Origin::Missing && c.warns);
    // The only flats of the filter are the ones of A, B and the one assigned to B: all of them can be assigned from here.
    let mut expected = urls(&flats_of("f", "2026-04-20", 2, Some("CL")));
    expected.extend(urls(&flats_of("g", "2026-04-22", 3, Some("CL"))));
    assert_eq!(c.pick.as_ref().map(|p| p.flats.clone()), Some(expected));
}

#[test]
fn a_session_without_flats_of_its_filter_at_all_has_nothing_to_assign() {
    let mut project = three_nights();
    restore(&mut project, flats_filter("fdb", "2026-04-20", Some("DB")));
    let overview = project.session_overview();
    let cell = overview.rows[1].flats.first().unwrap();
    assert_eq!(cell.origin, Origin::Missing);
    assert!(cell.pick.as_ref().is_some_and(|p| p.flats.is_empty()));
    project.set_runs_without_flat(true, Some("CL"), NIGHT_A);
    assert_eq!(
        project.session_overview().rows[1]
            .flats
            .first()
            .map(|c| c.origin),
        Some(Origin::WithoutFlat)
    );
}

#[test]
fn the_cells_of_darks_and_bias_name_the_sessions_they_are_shared_with() {
    let mut project = three_nights();
    let d = darks_of("d", 60.0, 3, "2026-04-19", None);
    let b = bias_of("b", "2026-04-19", 2);
    restore(&mut project, join(vec![d.clone(), b.clone()]));
    project.assign(&urls(&d), &set_ab());
    project.assign(&urls(&b), &set_ab());
    // The row of All Sessions is left out while it has nothing to show.
    let overview = project.session_overview();
    let rows = &overview.rows;
    assert_eq!(
        rows.iter().map(|r| r.title.clone()).collect::<Vec<_>>(),
        strings(&[TITLE_A, TITLE_B, TITLE_C])
    );
    assert_eq!(
        rows[0].darks.first().map(|c| c.text.clone()),
        Some(format!("60 s · 3 frames (shared with {TITLE_B})"))
    );
    assert_eq!(
        rows[0].bias.as_ref().map(|c| c.text.clone()),
        Some(format!("2 frames (shared with {TITLE_B})"))
    );
    assert_eq!(
        rows[1].darks.first().map(|c| c.text.clone()),
        Some(format!("60 s · 3 frames (shared with {TITLE_A})"))
    );
    // C has neither.
    assert!(rows[2].darks.is_empty() && rows[2].bias.is_none());
}
