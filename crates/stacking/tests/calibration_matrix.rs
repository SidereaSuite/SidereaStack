//! Port of `CalibrationMatrixTests` (SIDEREA-107): the window "Sessions and Calibration". The matrix is pure logic over the project,
//! the masters and the checks; these tests pin what it says per cell, that it says what the pipeline takes, and that every change it
//! offers is the change the context menu or the Masters block makes.
//!
//! Left out (they need the pipeline, SIDEREA-247): `the_name_is_the_one_a_file_of_that_master_gets` (`StackingPipeline.libraryName`),
//! and `StackingPipeline.plannedCalibrations` / `builtMasterSlots` are replaced by `planned_calibrations` of the support module
//! (the same `FrameSets::calibration` lookup) and this crate's provisional `built_master_slots`.

mod calibration_support;

use std::collections::BTreeSet;

use calibration_support::*;
use stack_stacking::calibration_matrix::{Action, CalibrationMatrix, Origin};
use stack_stacking::project_masters::MasterOrigin;
use stack_stacking::{
    CaptureScope, FrameGroup, FrameProject, MasterKind, MasterSlot, StackingSession,
    WarningSeverity,
};

fn set_ab() -> CaptureScope {
    scope_of(&[NIGHT_A, NIGHT_B])
}

struct TwoNights {
    project: FrameProject,
    flat_cl: BTreeSet<std::path::PathBuf>,
    flat_db: BTreeSet<std::path::PathBuf>,
}

/// Two nights: CL lights on both, DB lights on the second; the CL flats are assigned to the first night, the DB flats and the darks
/// (60 s only) are All Sessions's, there is no bias.
fn two_nights() -> TwoNights {
    let flat_cl = flats("fc", "2026-04-20");
    let flat_db = flats_filter("fd", "2026-04-19", Some("DB"));
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(lights_of("lbd", "2026-04-21", 2, Some("DB"), 120.0, None));
    frames.extend(flat_cl.clone());
    frames.extend(flat_db.clone());
    frames.extend(darks("d"));
    let mut project = project(frames);
    project.assign(&urls(&flat_cl), &CaptureScope::session(NIGHT_A));
    TwoNights {
        project,
        flat_cl: urls(&flat_cl),
        flat_db: urls(&flat_db),
    }
}

fn restore(project: &mut FrameProject, frames: Frames) {
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
}

fn ids<T, F: Fn(&T) -> String>(items: &[T], key: F) -> Vec<String> {
    items.iter().map(key).collect()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn origins(cells: &[stack_stacking::calibration_matrix::Cell]) -> Vec<Origin> {
    cells.iter().map(|cell| cell.origin).collect()
}

// MARK: - One session

#[test]
fn a_project_of_one_night_has_one_row_and_the_cells_of_its_frames() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(flats("fa", "2026-04-20"));
    frames.extend(darks("d"));
    frames.extend(bias_frames("b"));
    let matrix = matrix_of(&project(frames));

    assert!(matrix.is_one_session);
    assert_eq!(ids(&matrix.rows, |r| r.id.clone()), strings(&[NIGHT_A]));
    assert_eq!(
        ids(&matrix.columns, |c| c.id.clone()),
        strings(&["flat:cl", "dark:60", "bias"])
    );
    assert_eq!(
        ids(&matrix.columns, |c| c.title.clone()),
        strings(&["Flat CL", "Dark 60 s", "Bias"])
    );
    let row = &matrix.rows[0];
    assert_eq!(row.title, "20 Apr 2026");
    assert_eq!(row.lights, strings(&["CL · 3 × 60 s"]));
    // With one session every set is its own and no origin word is added; the day the frames were taken is.
    assert_eq!(
        origins(&row.cells),
        vec![Origin::Own, Origin::Own, Origin::Own]
    );
    assert_eq!(
        ids(&row.cells, |c| c.text.clone()),
        strings(&["2 frames", "3 frames", "2 frames"])
    );
    assert_eq!(
        ids(&row.cells, |c| c.detail.clone()),
        strings(&["20 Apr 2026", "19 Apr 2026", "19 Apr 2026"])
    );
    assert_eq!(
        row.cells.iter().map(|c| c.slot.clone()).collect::<Vec<_>>(),
        vec![Some(flat("CL")), Some(dark("60")), Some(bias_slot())]
    );
    assert!(row.cells.iter().all(|cell| !cell.warns));
    // Assigning frames to sessions means nothing here; the window only decides about masters.
    assert!(
        row.cells
            .iter()
            .all(|cell| cell.popover.as_ref().is_some_and(|p| !p.assigns_frames))
    );
}

#[test]
fn a_project_without_lights_has_no_matrix() {
    let mut frames = flats("fa", "2026-04-20");
    frames.extend(darks("d"));
    let matrix = matrix_of(&project(frames));
    assert!(matrix.is_empty() && matrix.columns.is_empty());
}

#[test]
fn lights_without_a_flat_of_their_filter_are_missing_only_where_other_flats_exist() {
    let no_flats = matrix_of(&project(lights("la", "2026-04-20")));
    let none = &no_flats.rows[0].cells[0];
    // No flat at all is a choice: neither missing nor a warning.
    assert!(
        none.origin == Origin::NoneInProject
            && !none.warns
            && none.text == "None in project"
            && none.detail.is_empty()
    );

    let mut frames = lights("la", "2026-04-20");
    frames.extend(flats_filter("fd", "2026-04-20", Some("DB")));
    let other = matrix_of(&project(frames));
    let missing = &other.rows[0].cells[0];
    assert!(missing.origin == Origin::Missing && missing.warns);
}

#[test]
fn running_without_a_flat_is_a_choice_you_can_take_back() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(flats_filter("fd", "2026-04-20", Some("DB")));
    let mut project = project(frames);
    project.apply(&Action::RunWithoutFlat {
        on: true,
        filter: Some("CL".into()),
        session: NIGHT_A.into(),
    });
    let matrix = matrix_of(&project);
    let chosen = &matrix.rows[0].cells[0];
    assert!(chosen.origin == Origin::WithoutFlat && !chosen.warns && chosen.text == "Without flat");
    assert_eq!(
        chosen
            .popover
            .as_ref()
            .and_then(|p| p.without_flat.as_ref())
            .map(|w| w.is_on),
        Some(true)
    );
    // The popover's reset undoes exactly that.
    for action in chosen.popover.as_ref().unwrap().reset.clone() {
        project.apply(&action);
    }
    assert_eq!(matrix_of(&project).rows[0].cells[0].origin, Origin::Missing);
    assert!(project.flat_overrides.is_empty());
}

// MARK: - Several sessions

#[test]
fn every_session_shows_where_its_flat_dark_and_bias_come_from() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);

    assert!(!matrix.is_one_session);
    assert_eq!(
        ids(&matrix.rows, |r| r.id.clone()),
        strings(&[NIGHT_A, NIGHT_B])
    );
    assert_eq!(
        ids(&matrix.columns, |c| c.id.clone()),
        strings(&["flat:cl", "flat:db", "dark:60", "dark:120", "bias"])
    );
    let (a, b) = (&matrix.rows[0], &matrix.rows[1]);
    assert_eq!(a.lights, strings(&["CL · 3 × 60 s"]));
    assert_eq!(b.lights, strings(&["CL · 3 × 60 s", "DB · 2 × 120 s"]));

    // Night A: its own CL flat, no DB lights, the dark of All Sessions, no bias in the project.
    assert_eq!(
        origins(&a.cells),
        vec![
            Origin::Own,
            Origin::NotNeeded,
            Origin::AllSessions,
            Origin::NotNeeded,
            Origin::NoneInProject
        ]
    );
    assert_eq!(a.cells[0].detail, "20 Apr 2026 · Only this session");
    assert_eq!(a.cells[2].detail, "19 Apr 2026 · All Sessions");
    // Night B: no CL flat although DB flats exist; the DB flat from All Sessions; the 60 s dark has to do for the 120 s lights.
    assert_eq!(
        origins(&b.cells),
        vec![
            Origin::Missing,
            Origin::AllSessions,
            Origin::AllSessions,
            Origin::AllSessions,
            Origin::NoneInProject
        ]
    );
    assert_eq!(
        b.cells.iter().map(|c| c.warns).collect::<Vec<_>>(),
        vec![true, false, false, true, false]
    );
    assert!(b.cells[0].text == "No flat" && b.cells[0].detail == "Click to assign");
    assert!(b.cells[3].detail.ends_with("For lights of 120 s"));
}

#[test]
fn a_flat_assigned_to_several_sessions_is_shared_and_names_the_others() {
    let TwoNights {
        mut project,
        flat_cl,
        ..
    } = two_nights();
    project.assign(&flat_cl, &set_ab());
    let matrix = matrix_of(&project);
    let a = matrix.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap();
    let b = matrix.cell(&cell_id(NIGHT_B, "flat:cl")).unwrap();

    assert!(a.origin == Origin::Shared && b.origin == Origin::Shared);
    assert_eq!(a.detail, "20 Apr 2026 · Shared with 21 Apr 2026");
    assert_eq!(b.detail, "20 Apr 2026 · Shared with 20 Apr 2026");
    // It is one set, so one master for both.
    assert!(a.source_frames == b.source_frames && a.slot == b.slot);
    assert_eq!(
        a.slot.as_ref().and_then(|slot| slot.session.clone()),
        Some(set_ab().key())
    );
}

#[test]
fn a_session_without_lights_of_a_filter_or_exposure_needs_no_cell_there() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);
    let not_needed = matrix.cell(&cell_id(NIGHT_A, "flat:db")).unwrap();

    assert!(not_needed.origin == Origin::NotNeeded && not_needed.text == "Not needed");
    assert!(not_needed.slot.is_none() && not_needed.popover.is_none() && !not_needed.warns);
    assert_eq!(
        not_needed.accessibility_label,
        "20 Apr 2026, Flat DB, Not needed"
    );
}

#[test]
fn every_cell_is_read_as_session_column_origin_and_frames() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);
    let label = |session, column| {
        matrix
            .cell(&cell_id(session, column))
            .unwrap()
            .accessibility_label
            .clone()
    };
    assert_eq!(
        label(NIGHT_A, "flat:cl"),
        "20 Apr 2026, Flat CL, Only this session, 2 frames"
    );
    assert_eq!(
        label(NIGHT_B, "flat:db"),
        "21 Apr 2026, Flat DB, All Sessions, 2 frames, 19 Apr 2026"
    );
    assert_eq!(
        label(NIGHT_B, "flat:cl"),
        "Warning: 21 Apr 2026, Flat CL, Missing, Click to assign"
    );
}

#[test]
fn a_cell_label_carries_what_the_tile_shows_under_its_text() {
    let TwoNights {
        mut project,
        flat_cl,
        ..
    } = two_nights();
    project.assign(&flat_cl, &set_ab());
    let matrix = matrix_of(&project);
    // The day is the session's own title and the origin is said already; "Shared with" is new.
    assert_eq!(
        matrix
            .cell(&cell_id(NIGHT_A, "flat:cl"))
            .unwrap()
            .accessibility_label,
        "20 Apr 2026, Flat CL, Shared with other sessions, 2 frames, Shared with 21 Apr 2026"
    );
}

#[test]
fn a_cell_of_an_excluded_session_is_read_as_excluded() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(flats("fa", "2026-04-20"));
    frames.extend(darks("d"));
    let mut project = project(frames);
    project.set_session_excluded(NIGHT_B, true);
    let matrix = matrix_of(&project);
    let cell = matrix.cell(&cell_id(NIGHT_B, "dark:60")).unwrap();
    assert!(cell.accessibility_label.ends_with(", Excluded"));
    assert!(cell.masters_accessibility_label.ends_with(", Excluded"));
    let live = matrix.cell(&cell_id(NIGHT_A, "dark:60")).unwrap();
    assert!(!live.accessibility_label.contains("Excluded"));
}

#[test]
fn an_excluded_session_keeps_its_row_dimmed_and_out_of_the_result() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights_of("lb", "2026-04-21", 3, Some("DB"), 60.0, None));
    frames.extend(lights("ln", "2026-04-22"));
    frames.push((
        frame(
            "lnodate",
            stack_core::FrameType::Light,
            Some("CL"),
            Some(60.0),
            None,
        ),
        FrameGroup::Lights,
    ));
    frames.extend(flats("fa", "2026-04-20"));
    frames.extend(flats_filter("fb", "2026-04-21", Some("DB")));
    frames.extend(darks("d"));
    let mut project = project(frames);
    project.set_session_excluded(NIGHT_B, true);
    let matrix = matrix_of(&project);

    // Nights ascending, "No Date" last; the excluded night is listed, with its own filter's column.
    assert_eq!(
        ids(&matrix.rows, |r| r.id.clone()),
        strings(&[NIGHT_A, NIGHT_B, NIGHT_C, "nodate"])
    );
    assert_eq!(
        matrix
            .rows
            .iter()
            .map(|r| r.is_excluded)
            .collect::<Vec<_>>(),
        vec![false, true, false, false]
    );
    assert_eq!(matrix.rows[1].subtitle.as_deref(), Some("Excluded"));
    assert_eq!(matrix.rows[3].title, "No Date");
    assert_eq!(
        ids(&matrix.columns[..2], |c| c.id.clone()),
        strings(&["flat:cl", "flat:db"])
    );
    let excluded = matrix.cell(&cell_id(NIGHT_B, "flat:db")).unwrap();
    assert!(excluded.origin == Origin::AllSessions && !excluded.warns);
    // The result counts what is stacked: the CL lights only.
    assert!(matrix.result.stack_count == 1 && matrix.result.stacks.is_empty());
}

// MARK: - The dark frames a cell offers

#[test]
fn the_darks_of_one_tolerance_set_are_one_choice_named_after_the_set() {
    // Lights of 60 s and 60.4 s in two sessions, darks of both times: one dark set "60.2" with four frames serves both rows.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights_exposed("lb", "2026-04-21", 60.4));
    frames.extend(darks_of("d", 60.0, 2, "2026-04-19", None));
    frames.extend(darks_of("e", 60.4, 2, "2026-04-19", None));
    let matrix = matrix_of(&project(frames));

    for session in [NIGHT_A, NIGHT_B] {
        let popover = matrix
            .cell(&cell_id(session, "dark:60.2"))
            .unwrap()
            .popover
            .as_ref()
            .unwrap();
        assert_eq!(
            ids(&popover.frames, |f| f.title.clone()),
            strings(&["Darks 60.2 s · 4 frames"]),
            "{session}"
        );
        assert_eq!(
            popover.frames.iter().map(|f| f.is_used).collect::<Vec<_>>(),
            vec![true],
            "{session}"
        );
    }
}

#[test]
fn a_session_offers_the_dark_set_its_cell_takes_not_the_one_all_sessions_would_take() {
    // Both nights took 60 s lights. All Sessions has darks of 59.8 s, the first night its own of 60.5 s (1.2 % apart: two sets). The
    // first night's cell takes its own set (a session's dark comes first), so its popover offers those frames and not the 59.8 s ones;
    // the second night, with none of its own, takes the 59.8 s set.
    let own = darks_of("o", 60.5, 2, "2026-04-19", None);
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(darks_exposed("d", 59.8));
    frames.extend(own.clone());
    let mut all = project(frames);
    all.assign(&urls(&own), &CaptureScope::session(NIGHT_A));
    let matrix = matrix_of(&all);

    let a = matrix.cell(&cell_id(NIGHT_A, "dark:60")).unwrap();
    assert_eq!(a.slot, Some(dark_in("60.5", NIGHT_A)));
    assert_eq!(
        ids(&a.popover.as_ref().unwrap().frames, |f| f.title.clone()),
        strings(&["Darks 60.5 s · 2 frames"])
    );
    let b = matrix.cell(&cell_id(NIGHT_B, "dark:60")).unwrap();
    assert_eq!(b.slot, Some(dark("59.8")));
    assert_eq!(
        ids(&b.popover.as_ref().unwrap().frames, |f| f.title.clone()),
        strings(&["Darks 59.8 s · 3 frames"])
    );
}

#[test]
fn a_dark_set_other_than_the_one_the_lights_take_is_not_offered() {
    // 59.6 s and 60.5 s are 1.5 % apart: two dark sets, two slots. The 60 s lights take the 59.6 s set (0.7 % off), so the cell offers
    // those frames; the 60.5 s darks belong to a slot of their own.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(darks_exposed("d", 59.6));
    frames.extend(darks_of("e", 60.5, 2, "2026-04-19", None));
    let matrix = matrix_of(&project(frames));

    let cell = matrix.cell(&cell_id(NIGHT_A, "dark:60")).unwrap();
    assert_eq!(cell.slot, Some(dark("59.6")));
    assert_eq!(
        ids(&cell.popover.as_ref().unwrap().frames, |f| f.title.clone()),
        strings(&["Darks 59.6 s · 3 frames"])
    );
}

// MARK: - The pipeline takes what the matrix shows

/// Compares every light group of the plan with the cells of its session: the slot of each master, the frames of the set it is built
/// from, and that a flat run without one is the cell's origin.
fn expect_agreement(project: &FrameProject) {
    let matrix = matrix_of(project);
    let plan = planned_calibrations(&project.stacked_session());
    assert!(!plan.is_empty());
    for group in plan {
        let session = group
            .session
            .clone()
            .or_else(|| matrix.rows.first().map(|row| row.id.clone()))
            .unwrap_or_default();
        let flat_cell = matrix
            .cell(&cell_id(
                &session,
                &CalibrationMatrix::flat_column_id(group.filter.as_deref()),
            ))
            .unwrap();
        let dark_cell = matrix
            .cell(&cell_id(
                &session,
                &CalibrationMatrix::dark_column_id(group.exposure_label.as_deref()),
            ))
            .unwrap();
        let bias_cell = matrix
            .cell(&cell_id(&session, CalibrationMatrix::BIAS_COLUMN_ID))
            .unwrap();
        assert_eq!(flat_cell.slot, Some(group.flat_slot.clone()));
        assert_eq!(dark_cell.slot, Some(group.dark_slot.clone()));
        assert_eq!(bias_cell.slot, Some(group.bias_slot.clone()));
        assert_eq!(
            flat_cell.source_frames,
            group.flat.clone().unwrap_or_default()
        );
        assert_eq!(
            dark_cell.source_frames,
            group.dark.clone().unwrap_or_default()
        );
        assert_eq!(
            bias_cell.source_frames,
            group.bias.clone().unwrap_or_default()
        );
        // A cell has frames exactly where the plan has a set, and says so.
        assert_eq!(
            group.flat.is_none(),
            [Origin::Missing, Origin::NoneInProject, Origin::WithoutFlat]
                .contains(&flat_cell.origin)
        );
        assert_eq!(
            group.dark.is_none(),
            [Origin::Missing, Origin::NoneInProject].contains(&dark_cell.origin)
        );
        assert_eq!(
            group.bias.is_none(),
            [Origin::Missing, Origin::NoneInProject].contains(&bias_cell.origin)
        );
    }
}

#[test]
fn several_sessions_with_shared_assigned_and_short_flats_and_darks() {
    let TwoNights {
        mut project,
        flat_cl,
        ..
    } = two_nights();
    expect_agreement(&project);

    // A flat for both nights, a dark and a bias of the second night only, a third night that borrows everything.
    project.assign(&flat_cl, &set_ab());
    let dark_b = darks_of("db", 120.0, 3, "2026-04-21", None);
    let bias_b = bias_of("bb", "2026-04-21", 2);
    let mut added = dark_b.clone();
    added.extend(bias_b.clone());
    added.extend(lights("lc", "2026-04-22"));
    added.extend(bias_frames("ba"));
    restore(&mut project, added);
    let mut both = urls(&dark_b);
    both.extend(urls(&bias_b));
    project.assign(&both, &CaptureScope::session(NIGHT_B));
    expect_agreement(&project);
}

#[test]
fn lights_of_several_sessions_within_the_tolerance_are_named_like_the_plan_names_them() {
    // 60 s in the first session, 60.4 s in the second: the plan builds one exposure set over both and names it "60.2" (SIDEREA-119).
    let mut lights_of_both = lights("la", "2026-04-20");
    lights_of_both.extend(lights_exposed("lb", "2026-04-21", 60.4));
    let mut with_darks_frames = lights_of_both.clone();
    with_darks_frames.extend(flats("fa", "2026-04-20"));
    with_darks_frames.extend(darks("d"));
    with_darks_frames.extend(darks_exposed("e", 60.4));
    let with_darks = project(with_darks_frames);
    let plan = planned_calibrations(&with_darks.stacked_session());
    assert_eq!(
        plan.iter()
            .map(|g| g.exposure_label.clone())
            .collect::<Vec<_>>(),
        vec![Some("60.2".to_string()), Some("60.2".to_string())]
    );
    expect_agreement(&with_darks);

    let matrix = matrix_of(&with_darks);
    assert_eq!(
        ids(&matrix.columns, |c| c.id.clone()),
        strings(&["flat:cl", "dark:60.2", "bias"])
    );
    assert_eq!(
        matrix
            .rows
            .iter()
            .map(|r| r.lights.clone())
            .collect::<Vec<_>>(),
        vec![strings(&["CL · 3 × 60.2 s"]), strings(&["CL · 3 × 60.2 s"])]
    );
    assert!(
        matrix
            .rows
            .iter()
            .flat_map(|row| &row.cells)
            .filter(|cell| cell.id.column == "dark:60.2")
            .all(|cell| cell.origin == Origin::AllSessions)
    );

    // Without darks the lights' label names the empty slot; the matrix and the plan name the same one.
    let mut without_frames = lights_of_both;
    without_frames.extend(flats("fa", "2026-04-20"));
    let without_darks = project(without_frames);
    expect_agreement(&without_darks);
    let empty = matrix_of(&without_darks);
    assert_eq!(
        empty
            .rows
            .iter()
            .flat_map(|row| &row.cells)
            .filter(|cell| cell.id.column == "dark:60.2")
            .map(|cell| cell.slot.clone())
            .collect::<Vec<_>>(),
        vec![Some(dark("60.2")); 2]
    );
    assert!(without_darks.master_slots().contains(&dark("60.2")));
}

#[test]
fn an_excluded_session_adds_no_dark_column_the_run_does_not_know() {
    // 60 s and 60.4 s in the stacked sessions are the plan's set "60.2". The excluded night took 60.4 s too and 120 s: its 60.4 s
    // lights fall into the stacked set "60.2" (no column "60.4"), its 120 s lights match no stacked set and add no column either.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights_exposed("lb", "2026-04-21", 60.4));
    frames.extend(lights_exposed("lc", "2026-04-22", 60.4));
    frames.extend(lights_of("ld", "2026-04-22", 2, Some("CL"), 120.0, None));
    frames.extend(flats("fa", "2026-04-20"));
    frames.extend(darks("d"));
    frames.extend(darks_exposed("e", 60.4));
    let mut all = project(frames);
    all.set_session_excluded(NIGHT_C, true);
    assert_eq!(
        planned_calibrations(&all.stacked_session())
            .iter()
            .map(|g| g.exposure_label.clone())
            .collect::<Vec<_>>(),
        vec![Some("60.2".to_string()), Some("60.2".to_string())]
    );

    let matrix = matrix_of(&all);
    assert_eq!(
        ids(&matrix.columns, |c| c.id.clone()),
        strings(&["flat:cl", "dark:60.2", "bias"])
    );
    let excluded = matrix.rows.iter().find(|row| row.id == NIGHT_C).unwrap();
    assert_eq!(
        excluded.lights,
        strings(&["CL · 3 × 60.2 s", "CL · 2 × 120 s"])
    );
    let cell = matrix.cell(&cell_id(NIGHT_C, "dark:60.2")).unwrap();
    assert!(cell.origin == Origin::AllSessions && cell.slot == Some(dark("60.2")));
    assert_eq!(cell.light_frames.len(), 3);
    // The stacked rows are what they were.
    expect_agreement(&all);
}

#[test]
fn lights_that_run_without_a_flat_take_none() {
    let TwoNights { mut project, .. } = two_nights();
    project.set_runs_without_flat(true, Some("DB"), NIGHT_B);
    expect_agreement(&project);
    assert_eq!(
        matrix_of(&project)
            .cell(&cell_id(NIGHT_B, "flat:db"))
            .unwrap()
            .origin,
        Origin::WithoutFlat
    );
}

#[test]
fn a_project_of_one_session() {
    let mut first = lights("la", "2026-04-20");
    first.extend(flats("fa", "2026-04-20"));
    first.extend(darks("d"));
    first.extend(bias_frames("b"));
    expect_agreement(&project(first));
    let mut second = lights("la", "2026-04-20");
    second.extend(flats_filter("fd", "2026-04-20", Some("DB")));
    second.extend(darks_exposed("d", 90.0));
    expect_agreement(&project(second));
}

#[test]
fn a_session_without_a_date_is_calibrated_like_any_other() {
    let TwoNights { mut project, .. } = two_nights();
    let undated: Frames = (0..3)
        .map(|index| {
            (
                frame(
                    &format!("lundated{index}"),
                    stack_core::FrameType::Light,
                    Some("CL"),
                    Some(60.0),
                    None,
                ),
                FrameGroup::Lights,
            )
        })
        .collect();
    restore(&mut project, undated);
    expect_agreement(&project);
    let matrix = matrix_of(&project);
    assert_eq!(matrix.rows.last().map(|r| r.id.as_str()), Some("nodate"));
    // The CL flat is assigned to night A alone, so the undated lights have none; the dark is All Sessions's.
    assert_eq!(
        matrix.cell(&cell_id("nodate", "flat:cl")).unwrap().origin,
        Origin::Missing
    );
    assert_eq!(
        matrix.cell(&cell_id("nodate", "dark:60")).unwrap().origin,
        Origin::AllSessions
    );
}

#[test]
fn an_excluded_session_next_to_a_stacked_one_leaves_the_plan_as_it_was() {
    let TwoNights { mut project, .. } = two_nights();
    project.set_session_excluded(NIGHT_B, true);
    expect_agreement(&project);
    // The matrix still has the excluded row, with the same cells it would have had.
    assert_eq!(
        ids(&matrix_of(&project).rows, |r| r.id.clone()),
        strings(&[NIGHT_A, NIGHT_B])
    );
}

#[test]
fn a_flat_without_a_filter_in_a_project_of_several_sessions() {
    // The lone unnamed flat is paired with the lone filter of lights only where its session has it.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(flats_filter("fu", "2026-04-20", None));
    frames.extend(darks("d"));
    let mut project = project(frames);
    expect_agreement(&project);
    let unnamed = urls(&flats_filter("fu", "2026-04-20", None));
    project.assign(&unnamed, &CaptureScope::session(NIGHT_A));
    expect_agreement(&project);
    project.assign(&unnamed, &set_ab());
    expect_agreement(&project);
}

#[test]
fn a_project_without_bias_or_darks_agrees_too() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(flats("fa", "2026-04-20"));
    expect_agreement(&project(frames));
}

#[test]
fn a_lone_unnamed_flat_is_paired_with_the_lone_filter_of_the_lights() {
    // The existing pairing rule: capture programs often write FILTER into one kind of frame only.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(flats_filter("fa", "2026-04-20", None));
    let paired = project(frames);
    expect_agreement(&paired);
    assert_eq!(matrix_of(&paired).rows[0].cells[0].origin, Origin::Own);
}

// MARK: - The popover

#[test]
fn a_flat_column_offers_only_the_flats_of_its_filter() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);
    let popover = matrix
        .cell(&cell_id(NIGHT_B, "flat:cl"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap();

    assert_eq!(popover.title, "Flat CL for “21 Apr 2026”");
    assert_eq!(
        ids(&popover.frames, |f| f.title.clone()),
        strings(&["Flats CL · 2 frames"])
    );
    assert_eq!(
        popover.frames.iter().map(|f| f.is_on).collect::<Vec<_>>(),
        vec![false]
    );
    // The DB column offers the DB flats, which are All Sessions's and used by night B.
    let db = matrix
        .cell(&cell_id(NIGHT_B, "flat:db"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap();
    assert_eq!(
        ids(&db.frames, |f| f.title.clone()),
        strings(&["Flats DB · 2 frames"])
    );
    assert_eq!(
        db.frames.iter().map(|f| f.is_used).collect::<Vec<_>>(),
        vec![true]
    );
    assert_eq!(
        db.frames.iter().map(|f| f.is_on).collect::<Vec<_>>(),
        vec![false]
    );
    assert_eq!(db.frames[0].detail, "19 Apr 2026 · All Sessions");
}

#[test]
fn an_unnamed_flat_is_offered_only_where_the_pairing_rule_would_take_it() {
    // One filter of lights and one kind of flat: the unnamed flat is the CL flat.
    let mut one_frames = lights("la", "2026-04-20");
    one_frames.extend(flats_filter("fu", "2026-04-20", None));
    let one = matrix_of(&project(one_frames));
    assert_eq!(
        ids(
            &one.rows[0].cells[0].popover.as_ref().unwrap().frames,
            |f| f.title.clone()
        ),
        vec![format!(
            "Flats {} · 2 frames",
            StackingSession::NO_FILTER_NAME
        )]
    );

    // Two filters of lights: it would be a guess which one it is, so neither column offers it, and neither takes it.
    let mut two_frames = lights("la", "2026-04-20");
    two_frames.extend(lights_of("ld", "2026-04-20", 3, Some("DB"), 60.0, None));
    two_frames.extend(flats_filter("fu", "2026-04-20", None));
    let two = matrix_of(&project(two_frames));
    let cells = &two.rows[0].cells[..2];
    assert_eq!(origins(cells), vec![Origin::Missing, Origin::Missing]);
    assert!(
        cells
            .iter()
            .all(|cell| cell.popover.as_ref().is_some_and(|p| p.frames.is_empty()))
    );
}

#[test]
fn a_set_only_stays_on_its_session_until_it_is_assigned() {
    let TwoNights {
        mut project,
        flat_db,
        ..
    } = two_nights();
    let matrix = matrix_of(&project);
    let choice = matrix
        .cell(&cell_id(NIGHT_B, "flat:db"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap()
        .frames[0]
        .clone();
    assert_eq!(
        choice.action,
        Action::ChooseSession {
            session: NIGHT_B.into(),
            urls: flat_db
        }
    );

    project.apply(&choice.action);
    let after = matrix_of(&project);
    let after_cell = after.cell(&cell_id(NIGHT_B, "flat:db")).unwrap();
    assert_eq!(after_cell.origin, Origin::Own);
    assert!(after_cell.popover.as_ref().unwrap().frames[0].is_on);
    // Clicking it again takes the session out, and the flat is All Sessions's again.
    let again = after_cell.popover.as_ref().unwrap().frames[0]
        .action
        .clone();
    project.apply(&again);
    assert_eq!(
        matrix_of(&project)
            .cell(&cell_id(NIGHT_B, "flat:db"))
            .unwrap()
            .origin,
        Origin::AllSessions
    );
}

#[test]
fn every_action_is_the_change_the_context_menu_or_the_masters_block_makes() {
    let TwoNights {
        project, flat_db, ..
    } = two_nights();
    let flat_master = entry(MasterKind::Flat, "lib-flat-db", "DB", Some(60.0));
    let masters = [flat_master.clone()];
    let matrix = matrix_with(&project, &masters, &[]);
    let id = cell_id(NIGHT_B, "flat:db");
    let popover = matrix.cell(&id).unwrap().popover.clone().unwrap();
    let slot = matrix.cell(&id).unwrap().slot.clone().unwrap();

    // Frames: the context menu's Session(s) submenu.
    let mut via_popover = project.clone();
    let mut via_menu = project.clone();
    via_popover.apply(&popover.frames[0].action);
    via_menu.choose(NIGHT_B, &flat_db);
    assert_eq!(via_popover, via_menu);

    // Finished masters: Use, Decline and Reset of the Masters block.
    let used_option = &popover.masters[0];
    assert!(
        used_option.action
            == Action::AcceptMaster {
                master: Box::new(flat_master.clone()),
                slot: slot.clone()
            }
            && !used_option.is_on
    );
    via_popover = project.clone();
    via_menu = project.clone();
    via_popover.apply(&used_option.action);
    via_menu.accept(&flat_master, &slot);
    assert_eq!(via_popover, via_menu);
    let used = matrix_with(&via_popover, &masters, &[])
        .cell(&id)
        .unwrap()
        .popover
        .clone()
        .unwrap();
    assert_eq!(
        used.masters.iter().map(|m| m.is_on).collect::<Vec<_>>(),
        vec![true]
    );
    assert_eq!(used.masters[0].action, Action::ResetMaster(slot.clone()));

    let build = popover.build_from_frames.clone().unwrap();
    via_popover = project.clone();
    via_menu = project.clone();
    via_popover.apply(&build.action);
    via_menu.decline_master(&slot);
    assert_eq!(via_popover, via_menu);
    assert_eq!(
        matrix_with(&via_popover, &masters, &[])
            .cell(&id)
            .unwrap()
            .popover
            .as_ref()
            .and_then(|p| p.build_from_frames.as_ref())
            .map(|b| b.is_on),
        Some(true)
    );

    via_popover.apply(&Action::ResetMaster(slot.clone()));
    via_menu.reset_master_choice(&slot);
    assert!(via_popover == via_menu && via_popover.master_choices.is_empty());

    // Run without a flat.
    let without = popover.without_flat.clone().unwrap();
    assert!(!without.is_on);
    via_popover = project.clone();
    via_menu = project.clone();
    via_popover.apply(&without.action);
    via_menu.set_runs_without_flat(true, Some("DB"), NIGHT_B);
    assert_eq!(via_popover, via_menu);
}

#[test]
fn reset_puts_the_cell_back_to_what_all_sessions_give_it() {
    let TwoNights {
        mut project,
        flat_db,
        ..
    } = two_nights();
    let flat_master = entry(MasterKind::Flat, "lib-flat-db", "DB", Some(60.0));
    let masters = [flat_master.clone()];
    project.assign(&flat_db, &CaptureScope::session(NIGHT_B));
    let slot = flat_in("DB", NIGHT_B);
    project.accept(&flat_master, &slot);
    project.set_runs_without_flat(true, Some("DB"), NIGHT_B);

    let before = matrix_with(&project, &masters, &[]);
    let reset = before
        .cell(&cell_id(NIGHT_B, "flat:db"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap()
        .reset
        .clone();
    assert_eq!(reset.len(), 3);
    for action in &reset {
        project.apply(action);
    }

    let after_matrix = matrix_with(&project, &masters, &[]);
    let after = after_matrix.cell(&cell_id(NIGHT_B, "flat:db")).unwrap();
    assert_eq!(after.origin, Origin::AllSessions);
    assert!(project.flat_overrides.is_empty() && project.master_choices.is_empty());
    // Nothing left to reset.
    assert!(after.popover.as_ref().unwrap().reset.is_empty());
}

#[test]
fn a_master_that_does_not_fit_the_lights_is_not_offered() {
    let TwoNights { project, .. } = two_nights();
    let mut wrong_size = entry(MasterKind::Flat, "big", "DB", Some(1.0));
    wrong_size.width = 20;
    wrong_size.height = 20;
    let matrix = matrix_with(
        &project,
        &[
            wrong_size,
            entry(MasterKind::Flat, "wrong-filter", "CL", Some(60.0)),
        ],
        &[],
    );
    let popover = matrix
        .cell(&cell_id(NIGHT_B, "flat:db"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap();
    assert!(popover.masters.is_empty() && popover.build_from_frames.is_none());
}

// MARK: - Frames and masters

#[test]
fn the_masters_view_names_the_master_the_cell_builds_like_the_library_does() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);
    let flat_cell = matrix.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap();

    assert_eq!(flat_cell.masters_text, "Flat CL · 2026-04-20");
    assert_eq!(flat_cell.masters_detail, "Built from 2 frames");
    assert_eq!(
        matrix
            .cell(&cell_id(NIGHT_B, "flat:db"))
            .unwrap()
            .masters_text,
        "Flat DB"
    );
    assert_eq!(
        matrix
            .cell(&cell_id(NIGHT_A, "flat:db"))
            .unwrap()
            .masters_text,
        "—"
    );
    assert_eq!(
        matrix
            .cell(&cell_id(NIGHT_B, "flat:cl"))
            .unwrap()
            .masters_detail,
        "Nothing to build it from"
    );
    assert_eq!(
        flat_cell.masters_accessibility_label,
        "20 Apr 2026, Flat CL, Flat CL · 2026-04-20, Built from 2 frames"
    );
}

#[test]
fn a_chosen_master_replaces_the_built_one() {
    let TwoNights { mut project, .. } = two_nights();
    let master = entry(MasterKind::Flat, "lib-flat-cl", "CL", Some(60.0));
    let slot = matrix_of(&project)
        .cell(&cell_id(NIGHT_A, "flat:cl"))
        .unwrap()
        .slot
        .clone()
        .unwrap();
    project.accept(&master, &slot);
    let matrix = matrix_with(&project, std::slice::from_ref(&master), &[]);
    let cell = matrix.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap();

    assert_eq!(
        cell.masters_text,
        MasterOrigin::Library.named("lib-flat-cl")
    );
    assert_eq!(cell.masters_detail, "Chosen master");
    // The Frames view still shows the frames that would be used otherwise.
    assert!(cell.origin == Origin::Own && cell.text == "2 frames");
}

#[test]
fn a_project_with_a_finished_master_file_says_so() {
    let mut master = frame(
        "flat-master",
        stack_core::FrameType::Flat,
        Some("CL"),
        None,
        None,
    );
    master
        .info
        .metadata
        .header_cards
        .insert("MASTER".into(), "T".into());
    let mut frames = lights("la", "2026-04-20");
    frames.push((master, FrameGroup::Flats));
    let matrix = matrix_of(&project(frames));
    assert_eq!(
        matrix.rows[0].cells[0].masters_detail,
        "Finished master, used as it is"
    );
}

// MARK: - Checks and result

#[test]
fn a_check_points_at_the_cells_it_is_about() {
    let TwoNights { project, .. } = two_nights();
    let mut with_unsorted = project.clone();
    with_unsorted.session.restore(
        frame("odd", stack_core::FrameType::Light, None, None, None),
        FrameGroup::Unsorted,
    );
    let warnings = with_unsorted.stacked_session().warnings();
    let matrix = matrix_with(&with_unsorted, &[], &warnings);

    // "Lights of 21 Apr 2026 with filter CL have no flats": the flat cell of that session and filter, and no other.
    let no_flats = matrix
        .checks
        .iter()
        .find(|c| c.message.contains("have no flats"))
        .unwrap();
    assert_eq!(no_flats.severity, WarningSeverity::Warning);
    assert_eq!(no_flats.cells, vec![cell_id(NIGHT_B, "flat:cl")]);
    // The dark that is exposed for another time than the lights: the dark cell it is used in.
    let dark_check = matrix
        .checks
        .iter()
        .find(|c| c.message.starts_with("Darks (3) were exposed 60 s"))
        .unwrap();
    assert_eq!(dark_check.cells, vec![cell_id(NIGHT_B, "dark:120")]);
    // The cells know their checks and warn.
    let flat_cell = matrix.cell(&cell_id(NIGHT_B, "flat:cl")).unwrap();
    assert!(flat_cell.checks == vec![no_flats.id] && flat_cell.warns);
    assert!(
        matrix
            .cell(&cell_id(NIGHT_A, "flat:cl"))
            .unwrap()
            .checks
            .is_empty()
    );
    // The index is the warning's place in the list the window was given.
    assert_eq!(warnings[no_flats.id].message, no_flats.message);
    // A check about something else (unsorted frames) is not the matrix's business.
    assert!(
        !matrix
            .checks
            .iter()
            .any(|c| c.message.starts_with("Unsorted"))
    );
}

#[test]
fn a_note_about_flats_from_several_nights_points_at_every_cell_that_takes_them() {
    let TwoNights { mut project, .. } = two_nights();
    let second = flats("fx", "2026-04-22");
    restore(&mut project, second.clone());
    project.assign(&urls(&second), &CaptureScope::session(NIGHT_A));
    let warnings = project.stacked_session().warnings();
    let matrix = matrix_with(&project, &[], &warnings);
    let merged = matrix
        .checks
        .iter()
        .find(|c| c.message.contains("merged into one master"))
        .unwrap();
    assert_eq!(merged.severity, WarningSeverity::Info);
    assert_eq!(merged.cells, vec![cell_id(NIGHT_A, "flat:cl")]);
    // An info marks nothing as warning.
    assert!(!matrix.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap().warns);
}

#[test]
fn the_result_line_is_what_a_run_would_build_and_take_from_the_library() {
    let TwoNights {
        mut project,
        flat_cl,
        ..
    } = two_nights();
    project.assign(&flat_cl, &set_ab());
    let flat_master = entry(MasterKind::Flat, "lib-flat", "DB", Some(60.0));
    let flat_slot = flat("DB");
    project.accept(&flat_master, &flat_slot);

    let stacked = project.stacked_session();
    let matrix = matrix_with(&project, std::slice::from_ref(&flat_master), &[]);
    // Built are the CL flat of both nights and the 60 s dark; the DB flat is the library's.
    let premade = BTreeSet::from([flat_slot.clone()]);
    assert_eq!(
        matrix.result.built,
        stack_stacking::calibration_matrix::built_master_slots(&stacked, &premade)
    );
    assert!(!matrix.result.built.contains(&flat_slot));
    assert!(matrix.result.from_library == 1 && matrix.result.from_project == 0);
    assert!(matrix.result.stack_count == 2 && matrix.result.stacks == strings(&["CL", "DB"]));
    assert_eq!(
        matrix.result.text,
        "2 stacks (CL, DB) · 2 masters are built · 1 master from the library"
    );

    // A chosen master that is gone is built after all.
    let gone = matrix_with(&project, &[], &[]);
    assert_eq!(
        gone.result.built,
        stack_stacking::calibration_matrix::built_master_slots(&stacked, &BTreeSet::new())
    );
    assert_eq!(gone.result.from_library, 0);
    assert_eq!(gone.result.text, "2 stacks (CL, DB) · 3 masters are built");
}

#[test]
fn a_master_of_the_project_is_counted_as_such() {
    let TwoNights { mut project, .. } = two_nights();
    let mut flat_master = entry(
        MasterKind::Flat,
        "project:master-flat-db.fits",
        "DB",
        Some(60.0),
    );
    flat_master.origin = MasterOrigin::Project;
    project.accept(&flat_master, &flat("DB"));

    let matrix = matrix_with(&project, &[flat_master], &[]);
    assert!(matrix.result.from_project == 1 && matrix.result.from_library == 0);
    assert_eq!(
        matrix.result.text,
        "2 stacks (CL, DB) · 2 masters are built · 1 master from the project"
    );
}

#[test]
fn one_stack_and_one_master_are_worded_in_the_singular() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(darks("d"));
    let matrix = matrix_of(&project(frames));
    assert_eq!(matrix.result.text, "1 stack · 1 master is built");
}

// MARK: - Nothing of a kind in the project

#[test]
fn a_stack_without_bias_or_darks_is_not_missing_anything() {
    // A one-shot colour camera stack: flats only. The bias and dark cells are a choice, not a mistake.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(flats("fa", "2026-04-20"));
    let matrix = matrix_of(&project(frames));
    for row in &matrix.rows {
        let dark = row.cells.iter().find(|c| c.id.column == "dark:60").unwrap();
        let bias = row.cells.iter().find(|c| c.id.column == "bias").unwrap();
        assert!(dark.origin == Origin::NoneInProject && bias.origin == Origin::NoneInProject);
        assert!(!dark.warns && !bias.warns);
        assert!(bias.text == "None in project" && bias.detail.is_empty());
        assert_eq!(
            bias.accessibility_label,
            format!("{}, Bias, None in project", row.title)
        );
        // The cell can still take a finished master.
        assert!(bias.popover.is_some());
    }
}

#[test]
fn frames_of_the_kind_that_serve_other_sessions_only_make_it_missing() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(bias_frames("b"));
    frames.extend(darks("d"));
    let mut project = project(frames);
    project.assign(&urls(&bias_frames("b")), &CaptureScope::session(NIGHT_A));
    project.assign(&urls(&darks("d")), &CaptureScope::session(NIGHT_A));
    let matrix = matrix_of(&project);

    let bias = matrix.cell(&cell_id(NIGHT_B, "bias")).unwrap();
    assert!(bias.origin == Origin::Missing && bias.warns);
    // The same project, the other session: its own.
    assert_eq!(
        matrix.cell(&cell_id(NIGHT_A, "bias")).unwrap().origin,
        Origin::Own
    );
    // A dark falls back to the nearest one of the sessions it may use, so night B finds none here either.
    let dark_cell = matrix.cell(&cell_id(NIGHT_B, "dark:60")).unwrap();
    assert!(dark_cell.origin == Origin::Missing && dark_cell.warns);
}

#[test]
fn a_missing_cell_of_an_excluded_session_does_not_warn() {
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    frames.extend(lights("lc", "2026-04-22"));
    frames.extend(bias_frames("b"));
    let mut project = project(frames);
    project.assign(&urls(&bias_frames("b")), &CaptureScope::session(NIGHT_A));
    let before = matrix_of(&project);
    let before_cell = before.cell(&cell_id(NIGHT_C, "bias")).unwrap();
    assert!(before_cell.origin == Origin::Missing && before_cell.warns);

    project.set_session_excluded(NIGHT_C, true);
    let after = matrix_of(&project);
    let bias = after.cell(&cell_id(NIGHT_C, "bias")).unwrap();
    assert!(bias.origin == Origin::Missing && !bias.warns);
}

#[test]
fn a_missing_flat_of_an_excluded_session_does_not_warn() {
    // Three nights: with two stacked ones the flat assigned to night A stays night A's alone.
    let TwoNights { mut project, .. } = two_nights();
    restore(&mut project, lights("lc", "2026-04-22"));
    let before = matrix_of(&project);
    let before_cell = before.cell(&cell_id(NIGHT_C, "flat:cl")).unwrap();
    assert!(before_cell.origin == Origin::Missing && before_cell.warns);

    project.set_session_excluded(NIGHT_C, true);
    let after = matrix_of(&project);
    let flat_cell = after.cell(&cell_id(NIGHT_C, "flat:cl")).unwrap();
    assert!(flat_cell.origin == Origin::Missing && !flat_cell.warns);
}

#[test]
fn the_session_overview_takes_origin_and_warning_from_the_matrix() {
    let TwoNights { mut project, .. } = two_nights();
    restore(&mut project, bias_frames("b"));
    let matrix = matrix_of(&project);
    let overview = project.session_overview();
    let mut compared = 0;
    for row in &overview.rows {
        let cells = row.flats.iter().chain(&row.darks).chain(row.bias.iter());
        for cell in cells {
            let Some(id) = &cell.matrix_cell else {
                continue;
            };
            let Some(matrix_cell) = matrix.cell(id) else {
                continue;
            };
            assert!(cell.origin == matrix_cell.origin && cell.warns == matrix_cell.warns);
            compared += 1;
        }
    }
    assert!(compared >= 4);
    // The missing CL flat of night B is among them, and warns in both.
    let missing = overview
        .rows
        .iter()
        .flat_map(|row| &row.flats)
        .find(|cell| cell.origin == Origin::Missing)
        .unwrap();
    assert!(missing.warns && missing.matrix_cell == Some(cell_id(NIGHT_B, "flat:cl")));
}

// MARK: - VoiceOver

#[test]
fn a_cell_that_warns_is_read_as_a_warning_in_both_views() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);

    // A missing flat although other flats exist.
    let missing = matrix.cell(&cell_id(NIGHT_B, "flat:cl")).unwrap();
    assert!(missing.warns);
    assert_eq!(
        missing.accessibility_label,
        "Warning: 21 Apr 2026, Flat CL, Missing, Click to assign"
    );
    assert_eq!(
        missing.masters_accessibility_label,
        "Warning: 21 Apr 2026, Flat CL, —, Nothing to build it from"
    );
    // A dark for another exposure time.
    let dark_cell = matrix.cell(&cell_id(NIGHT_B, "dark:120")).unwrap();
    assert!(
        dark_cell.warns
            && dark_cell
                .accessibility_label
                .starts_with("Warning: 21 Apr 2026, Dark 120 s, All Sessions")
    );
    assert!(
        dark_cell
            .masters_accessibility_label
            .starts_with("Warning: ")
    );
    // A cell that does not warn has no such word.
    let fine = matrix.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap();
    assert!(
        !fine.warns
            && fine.accessibility_label == "20 Apr 2026, Flat CL, Only this session, 2 frames"
    );
    assert!(!fine.masters_accessibility_label.contains("Warning"));
}

#[test]
fn a_cell_that_only_warns_because_of_a_check_is_read_as_a_warning() {
    // Flats at another gain than the lights are a warning of the checks; the cell itself has its frames.
    fn gained(
        name: &str,
        frame_type: stack_core::FrameType,
        group: FrameGroup,
        gain: f64,
    ) -> (stack_stacking::SessionFrame, FrameGroup) {
        let mut frame = frame(
            name,
            frame_type,
            Some("CL"),
            Some(if frame_type == stack_core::FrameType::Light {
                60.0
            } else {
                1.0
            }),
            Some("2026-04-20T18:00:00"),
        );
        frame.info.metadata.gain = Some(gain);
        (frame, group)
    }
    let project = project(vec![
        gained(
            "l0",
            stack_core::FrameType::Light,
            FrameGroup::Lights,
            100.0,
        ),
        gained("f0", stack_core::FrameType::Flat, FrameGroup::Flats, 99.0),
    ]);
    let plain = matrix_of(&project);
    let own = plain.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap();
    assert!(!own.warns && !own.accessibility_label.contains("Warning"));

    let warnings = project.stacked_session().warnings();
    let matrix = matrix_with(&project, &[], &warnings);
    let cell = matrix.cell(&cell_id(NIGHT_A, "flat:cl")).unwrap();
    assert!(!cell.checks.is_empty() && cell.warns);
    assert!(cell.accessibility_label.starts_with("Warning: "));
    assert!(cell.masters_accessibility_label.starts_with("Warning: "));
}

// MARK: - Popover notes and sessions that are left out

#[test]
fn reset_of_a_shared_set_says_it_changes_the_others_too() {
    let TwoNights {
        mut project,
        flat_cl,
        ..
    } = two_nights();
    project.assign(&flat_cl, &set_ab());
    let matrix = matrix_of(&project);

    let shared = matrix
        .cell(&cell_id(NIGHT_A, "flat:cl"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap();
    assert!(!shared.reset.is_empty());
    assert_eq!(
        shared.note.as_deref(),
        Some("These frames are shared with 21 Apr 2026. Reset changes what they get too.")
    );
    // The other side names this session.
    assert_eq!(
        matrix
            .cell(&cell_id(NIGHT_B, "flat:cl"))
            .unwrap()
            .popover
            .as_ref()
            .unwrap()
            .note
            .as_deref(),
        Some("These frames are shared with 20 Apr 2026. Reset changes what they get too.")
    );
    // Nothing to reset, nothing to warn about; and a set of this session alone has no note either.
    assert_eq!(
        matrix
            .cell(&cell_id(NIGHT_A, "dark:60"))
            .unwrap()
            .popover
            .as_ref()
            .unwrap()
            .note,
        None
    );
    let own = two_nights().project;
    assert_eq!(
        matrix_of(&own)
            .cell(&cell_id(NIGHT_A, "flat:cl"))
            .unwrap()
            .popover
            .as_ref()
            .unwrap()
            .note,
        None
    );
}

#[test]
fn an_excluded_session_only_shows_its_cells() {
    // Three nights, the third left out: two stay, so assigning frames means something for them.
    let TwoNights { mut project, .. } = two_nights();
    restore(&mut project, lights("lc", "2026-04-22"));
    project.set_session_excluded(NIGHT_C, true);
    let masters = [entry(MasterKind::Flat, "lib-flat-cl", "CL", Some(60.0))];
    let matrix = matrix_with(&project, &masters, &[]);
    let popover = matrix
        .cell(&cell_id(NIGHT_C, "flat:cl"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap();

    assert!(popover.is_read_only && !popover.assigns_frames);
    assert!(popover.reset.is_empty());
    // It still lists what the cell could take, so the cell can be read.
    assert_eq!(
        ids(&popover.frames, |f| f.title.clone()),
        strings(&["Flats CL · 2 frames"])
    );
    assert_eq!(
        popover.note.as_deref(),
        Some("This session is left out of the stack. Its cells are shown, not changed.")
    );
    // A choice made earlier is not offered for taking back from a row that counts for nothing.
    project.accept(&masters[0], &flat_in("CL", NIGHT_C));
    project.set_runs_without_flat(true, Some("CL"), NIGHT_C);
    let again = matrix_with(&project, &masters, &[]);
    assert!(
        again
            .cell(&cell_id(NIGHT_C, "flat:cl"))
            .unwrap()
            .popover
            .as_ref()
            .unwrap()
            .reset
            .is_empty()
    );

    // A session that is stacked keeps all of it.
    let stacked = again
        .cell(&cell_id(NIGHT_A, "flat:cl"))
        .unwrap()
        .popover
        .as_ref()
        .unwrap();
    assert!(!stacked.is_read_only && stacked.assigns_frames && stacked.note.is_none());
    assert_eq!(
        stacked.frames.iter().map(|f| f.is_on).collect::<Vec<_>>(),
        vec![true]
    );
    assert!(!stacked.reset.is_empty());
}

// MARK: - Opening the window

#[test]
fn the_window_has_something_to_show_exactly_when_the_project_has_lights() {
    assert!(!project(Vec::new()).has_calibration_matrix());
    let mut calibration_only = flats("fa", "2026-04-20");
    calibration_only.extend(darks("d"));
    assert!(!project(calibration_only).has_calibration_matrix());
    let lit = project(lights("la", "2026-04-20"));
    assert!(lit.has_calibration_matrix() && !matrix_of(&lit).is_empty());

    // Lights of a session that is left out are shown, so the window opens although nothing is stacked.
    let mut frames = lights("la", "2026-04-20");
    frames.extend(lights("lb", "2026-04-21"));
    let mut excluded = project(frames);
    excluded.set_session_excluded(NIGHT_A, true);
    excluded.set_session_excluded(NIGHT_B, true);
    assert!(excluded.stacked_session()[FrameGroup::Lights].is_empty());
    assert!(excluded.has_calibration_matrix() && !matrix_of(&excluded).is_empty());
}

#[test]
fn manage_sessions_opens_on_the_first_marked_session_in_the_order_of_the_rows() {
    let TwoNights { project, .. } = two_nights();
    let matrix = matrix_of(&project);
    let late = cell_id(NIGHT_B, "flat:db");
    let early = cell_id(NIGHT_A, "dark:60");

    // A set has no order of its own; the rows decide.
    assert_eq!(
        matrix.first_session(&BTreeSet::from([late.clone(), early])),
        Some(NIGHT_A)
    );
    assert_eq!(matrix.first_session(&BTreeSet::from([late])), Some(NIGHT_B));
    assert_eq!(matrix.first_session(&BTreeSet::new()), None);
    assert_eq!(
        matrix.first_session(&BTreeSet::from([cell_id("night-1999-01-01", "bias")])),
        None
    );
}

// Keep the slot constructor in use for readers of this file.
#[allow(dead_code)]
fn _slot_type_check(_: &MasterSlot) {}
