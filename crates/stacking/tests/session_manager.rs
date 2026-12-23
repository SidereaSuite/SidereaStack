//! Swift: `SessionManagerTests` (SIDEREA-109, the window "Manage Sessions"). The manager is pure logic over the project, the review's
//! measurements and the calibration matrix; these tests pin what it says per session with literal values, that its calibration lines
//! are the matrix's cells, that every change it offers is the change the Frames step's session menu makes, and that nothing changes
//! the project when it changes nothing.
//!
//! Not ported: `theStarWidthIsWrittenInTheProjectsLanguage` (the Rust port writes English only; localization is SIDEREA-252).

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::calibration_matrix::{Action, CellId, built_master_slots};
use stack_stacking::frame_table::{
    FrameTableAssessment, FrameTableMetrics, TableMark, TableMetric,
};
use stack_stacking::time::Zone;
use stack_stacking::{
    CalibrationMatrix, CaptureScope, CaptureSession, FrameGroup, FrameInfo, FrameListing,
    FrameProject, FrameTableInputs, MasterEntry, MasterKind, Origin, SessionAction,
    SessionChoiceMode, SessionDetail, SessionFrame, SessionKind, SessionManager, TileId,
};

const NIGHT_A: &str = "night-2026-04-20";
const NIGHT_B: &str = "night-2026-04-21";
const TRIP: &str = "manual-trip";
const NO_DATE: &str = CaptureSession::NO_DATE_ID;

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn urls(names: &[&str]) -> BTreeSet<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn frame(
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
    temperature: Option<f64>,
) -> SessionFrame {
    frame_in(
        &format!("{name}.fits"),
        frame_type,
        filter,
        exposure,
        date_obs,
        temperature,
    )
}

fn frame_in(
    file: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
    temperature: Option<f64>,
) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{file}")),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: exposure,
                frame_type: Some(frame_type),
                sensor_temperature: temperature,
                filter: filter.map(str::to_string),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

fn light(name: &str, at: Option<&str>) -> (SessionFrame, FrameGroup) {
    light_at(name, at, -10.0)
}

fn light_at(name: &str, at: Option<&str>, temperature: f64) -> (SessionFrame, FrameGroup) {
    (
        frame(
            name,
            FrameType::Light,
            Some("CL"),
            Some(180.0),
            at,
            Some(temperature),
        ),
        FrameGroup::Lights,
    )
}

fn flat(name: &str, filter: &str, at: &str) -> (SessionFrame, FrameGroup) {
    (
        frame(
            name,
            FrameType::Flat,
            Some(filter),
            Some(1.0),
            Some(at),
            None,
        ),
        FrameGroup::Flats,
    )
}

fn dark(
    name: &str,
    exposure: f64,
    at: &str,
    temperature: Option<f64>,
) -> (SessionFrame, FrameGroup) {
    (
        frame(
            name,
            FrameType::Dark,
            None,
            Some(exposure),
            Some(at),
            temperature,
        ),
        FrameGroup::Darks,
    )
}

fn empty_project(name: &str) -> FrameProject {
    let mut project = FrameProject::new(name);
    project.time_zone = Zone::utc();
    project
}

fn restore(project: &mut FrameProject, frames: Vec<(SessionFrame, FrameGroup)>) {
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
}

fn master_dark(temperature: Option<f64>) -> MasterEntry {
    let mut entry = MasterEntry::new("lib-dark-180", MasterKind::Dark);
    entry.name = "lib-dark".to_string();
    entry.temperature = temperature;
    entry.exposure_time = Some(180.0);
    entry.width = 10;
    entry.height = 10;
    entry.created_at = 1_000_000;
    entry
}

/// Night A: four CL lights of 180 s from 21:14 to 03:52 at -10 C. Night B: two at -3 C. One light without a date. A session made by
/// hand. Two flats taken on the 20th are assigned to night A alone; three 180 s darks at -10 C and two 300 s darks are All Sessions's.
fn fixture() -> FrameProject {
    let mut project = empty_project("Manager");
    restore(
        &mut project,
        vec![
            light("la0", Some("2026-04-20T21:14:00")),
            light("la1", Some("2026-04-20T22:30:00")),
            light("la2", Some("2026-04-21T01:10:00")),
            light("la3", Some("2026-04-21T03:52:00")),
            light_at("lb0", Some("2026-04-21T22:00:00"), -3.0),
            light_at("lb1", Some("2026-04-21T23:00:00"), -3.0),
            light("ln0", None),
            flat("fa0", "CL", "2026-04-20T18:00:00"),
            flat("fa1", "CL", "2026-04-20T18:01:00"),
            dark("d0", 180.0, "2026-04-19T10:00:00", Some(-10.0)),
            dark("d1", 180.0, "2026-04-19T10:01:00", Some(-10.0)),
            dark("d2", 180.0, "2026-04-19T10:02:00", Some(-10.0)),
            dark("e0", 300.0, "2026-04-19T11:00:00", Some(-10.0)),
            dark("e1", 300.0, "2026-04-19T11:01:00", Some(-10.0)),
        ],
    );
    project.assign(&urls(&["fa0", "fa1"]), &CaptureScope::session(NIGHT_A));
    project.add_session("Trip", Some(TRIP.to_string()));
    project
}

/// Star widths of night A (3, 3, 4, 7 px) and night B (5, 5 px); la3 stands out against the median of all six (4.5 px).
fn measurements() -> FrameTableInputs {
    let mut inputs = FrameTableInputs::default();
    for (name, fwhm) in [
        ("la0", 3.0),
        ("la1", 3.0),
        ("la2", 4.0),
        ("la3", 7.0),
        ("lb0", 5.0),
        ("lb1", 5.0),
    ] {
        inputs.metrics.insert(url(name), metrics(fwhm));
    }
    // The analysis is not ported yet (frame review): its verdict is filled in by hand, as the frame table's tests do.
    inputs.assessments.insert(
        url("la3"),
        FrameTableAssessment {
            reasons: vec![TableMark::new(TableMetric::Fwhm, "FWHM 7.0 px")],
            ..FrameTableAssessment::default()
        },
    );
    inputs
}

fn metrics(fwhm: f64) -> FrameTableMetrics {
    FrameTableMetrics {
        stars: 100,
        fwhm: Some(fwhm),
        background: 0.1,
        roundness: None,
    }
}

fn matrix_of(project: &FrameProject, masters: &[MasterEntry]) -> CalibrationMatrix {
    project.calibration_matrix(masters, &[], &built_master_slots)
}

fn manager(project: &FrameProject) -> SessionManager {
    manager_with(project, &FrameTableInputs::default())
}

fn manager_with(project: &FrameProject, inputs: &FrameTableInputs) -> SessionManager {
    project.session_manager(&matrix_of(project, &[]), inputs)
}

fn detail(manager: &SessionManager, id: &str) -> SessionDetail {
    manager.detail_of(Some(id)).expect("the session is listed")
}

fn tiles(detail: &SessionDetail) -> Vec<String> {
    detail
        .tiles
        .iter()
        .map(|tile| format!("{}|{}|{}", tile.label, tile.value, tile.hint))
        .collect()
}

// MARK: - The list

#[test]
fn the_list_has_the_sessions_in_the_order_of_the_session_list_with_their_numbers() {
    let project = fixture();
    let manager = manager(&project);

    let rows = &manager.rows;
    assert_eq!(
        rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>(),
        project
            .session_list()
            .iter()
            .map(|s| s.id.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        [NIGHT_A, NIGHT_B, TRIP, NO_DATE]
    );
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["20 Apr 2026", "21 Apr 2026", "Trip", "No Date"]
    );
    assert_eq!(
        rows.iter().map(|row| row.count_text()).collect::<Vec<_>>(),
        ["4", "2", "0", "1"]
    );
    assert_eq!(
        rows.iter().map(|row| row.kind).collect::<Vec<_>>(),
        [
            SessionKind::Night,
            SessionKind::Night,
            SessionKind::Manual,
            SessionKind::NoDate
        ]
    );
    // A named session shows its night first; a night's title is the date already.
    assert_eq!(
        rows.iter().map(|row| row.meta.as_str()).collect::<Vec<_>>(),
        [
            "CL 4 × 180 s",
            "CL 2 × 180 s",
            "No lights yet",
            "CL 1 × 180 s"
        ]
    );
    assert!(
        rows.iter()
            .all(|row| !row.is_excluded && row.excluded_mark().is_none())
    );
    assert_eq!(
        rows[0].accessibility_label,
        "20 Apr 2026, 4 lights, CL 4 × 180 s"
    );
    assert_eq!(rows[2].accessibility_label, "Trip, 0 lights, No lights yet");
    assert_eq!(
        rows[3].accessibility_label,
        "No Date, 1 light, CL 1 × 180 s"
    );
}

#[test]
fn a_renamed_night_shows_its_date_in_the_meta_line() {
    let mut project = fixture();
    project.rename_session(NIGHT_A, Some("Garden"));
    let manager = manager(&project);
    assert_eq!(manager.rows[0].title, "Garden");
    assert_eq!(manager.rows[0].meta, "20 Apr 2026 · CL 4 × 180 s");
}

#[test]
fn an_excluded_session_is_marked_in_words_and_spoken_as_such() {
    let mut project = fixture();
    project.set_session_excluded(NIGHT_B, true);
    let manager = manager(&project);
    let row = manager.rows.iter().find(|row| row.id == NIGHT_B).unwrap();

    assert!(row.is_excluded && row.excluded_mark() == Some("Excluded"));
    assert_eq!(
        row.accessibility_label,
        "21 Apr 2026, 2 lights, CL 2 × 180 s, Excluded"
    );
    assert_eq!(manager.rows.iter().filter(|row| row.is_excluded).count(), 1);
}

#[test]
fn the_summary_counts_nights_lights_and_exposure() {
    assert_eq!(
        manager(&fixture()).summary,
        "2 automatic sessions · 1 without date · 1 made by hand · 7 lights · 21 min exposure"
    );

    let mut project = fixture();
    project.set_session_excluded(NIGHT_B, true);
    assert_eq!(
        manager(&project).summary,
        "2 automatic sessions · 1 without date · 1 made by hand · 7 lights · 15 min exposure · Sessions excluded: 1"
    );
}

#[test]
fn a_single_automatic_session_says_one_session_and_the_exposure_in_hours() {
    let mut project = empty_project("One");
    for index in 0..40 {
        let at = format!("2026-04-20T22:{index:02}:00");
        let (frame, group) = (
            frame(
                &format!("x{index}"),
                FrameType::Light,
                Some("CL"),
                Some(180.0),
                Some(&at),
                None,
            ),
            FrameGroup::Lights,
        );
        project.session.restore(frame, group);
    }
    // 40 × 180 s = 2 h.
    assert_eq!(
        manager(&project).summary,
        "1 automatic session · 40 lights · 2 h exposure"
    );
    project.session.restore(
        frame(
            "y",
            FrameType::Light,
            Some("CL"),
            Some(90.0),
            Some("2026-04-20T23:30:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    assert_eq!(
        manager(&project).summary,
        "1 automatic session · 41 lights · 2 h 2 min exposure"
    );
}

#[test]
fn a_project_without_sessions_has_an_empty_manager() {
    let manager = manager(&empty_project("Empty"));
    assert!(manager.is_empty() && manager.details().is_empty());
    assert_eq!(manager.summary, "No sessions yet");
    assert_eq!(manager.selection(None), None);
}

#[test]
fn the_selection_stays_on_the_session_or_falls_back_to_the_first_and_a_merged_one_hands_over_to_its_neighbour()
 {
    let manager = manager(&fixture());
    assert_eq!(manager.selection(Some(NIGHT_B)).as_deref(), Some(NIGHT_B));
    assert_eq!(
        manager.selection(Some("night-1999-01-01")).as_deref(),
        Some(NIGHT_A)
    );
    assert_eq!(manager.selection(None).as_deref(), Some(NIGHT_A));
    assert_eq!(manager.neighbor_of(NIGHT_A).as_deref(), Some(NIGHT_B));
    assert_eq!(manager.neighbor_of(NO_DATE).as_deref(), Some(TRIP));
    assert_eq!(manager.neighbor_of("unknown").as_deref(), Some(NIGHT_A));
}

// MARK: - The details

#[test]
fn the_tiles_of_a_night_count_lights_exposure_star_width_and_temperature() {
    let mut project = fixture();
    project.set_excluded(&urls(&["la1"]), true);
    let manager = manager_with(&project, &measurements());
    let detail = detail(&manager, NIGHT_A);
    // The list counts every light of the session, also the one left out by hand.
    assert_eq!(manager.rows[0].light_count, 4);

    // 4 lights, one left out by hand, la3 stands out against the median FWHM of 4.5 px; 3 stacked × 180 s = 9 min.
    assert_eq!(
        tiles(&detail),
        [
            "Lights|4|1 excluded, 1 marked",
            "Exposure|9 min|CL 3 × 180 s",
            "FWHM (median)|4.0 px|Project: 5.0 px",
            "Sensor|−10 °C|Darks: −10 °C",
        ]
    );
    assert_eq!(
        detail
            .tiles
            .iter()
            .map(|tile| tile.warns)
            .collect::<Vec<_>>(),
        [false, false, false, false]
    );
    assert_eq!(
        detail.tiles.iter().map(|tile| tile.id).collect::<Vec<_>>(),
        [
            TileId::Lights,
            TileId::Exposure,
            TileId::Fwhm,
            TileId::Sensor
        ]
    );
    assert_eq!(
        detail.tiles[0].accessibility_label,
        "Lights, 4, 1 excluded, 1 marked"
    );
}

#[test]
fn the_sensor_tile_warns_where_the_darks_are_more_than_the_check_allows_apart() {
    let detail = detail(&manager(&fixture()), NIGHT_B);
    assert!(detail.tiles[3].value == "−3 °C" && detail.tiles[3].hint == "Darks: −10 °C");
    assert!(detail.tiles[3].warns);
    assert_eq!(
        detail.tiles[3].accessibility_label,
        "Warning: Sensor, −3 °C, Darks: −10 °C"
    );
}

#[test]
fn a_session_without_measurements_has_no_star_width() {
    let manager = manager(&fixture());
    let plain = detail(&manager, NIGHT_B);
    assert!(plain.tiles[2].value == "—" && plain.tiles[2].hint == "Not measured yet");
    // One session measured, the other not: the measured one still compares with the project's stack.
    let mut inputs = FrameTableInputs::default();
    inputs.metrics.insert(url("la0"), metrics(2.5));
    let partly_manager = manager_with(&fixture(), &inputs);
    let partly = detail(&partly_manager, NIGHT_A);
    assert!(partly.tiles[2].value == "2.5 px" && partly.tiles[2].hint == "Project: 2.5 px");
    assert_eq!(detail(&partly_manager, NIGHT_B).tiles[2].value, "—");
}

#[test]
fn the_night_shows_its_date_and_the_time_the_first_and_last_light_were_taken() {
    let manager = manager(&fixture());
    assert_eq!(
        detail(&manager, NIGHT_A).night,
        "20 Apr 2026 · 21:14 – 03:52"
    );
    assert_eq!(
        detail(&manager, NIGHT_B).night,
        "21 Apr 2026 · 22:00 – 23:00"
    );
    let a = detail(&manager, NIGHT_A);
    assert!(a.name.is_empty() && a.placeholder == "20 Apr 2026" && a.can_rename);
}

#[test]
fn a_single_light_has_one_time_not_a_range() {
    let mut project = empty_project("One");
    project.session.restore(
        frame(
            "x",
            FrameType::Light,
            Some("CL"),
            Some(60.0),
            Some("2026-04-20T22:05:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    assert_eq!(
        detail(&manager(&project), NIGHT_A).night,
        "20 Apr 2026 · 22:05"
    );
}

#[test]
fn the_lights_without_a_date_are_only_shown_and_cannot_be_renamed() {
    let manager = manager(&fixture());
    let detail = detail(&manager, NO_DATE);
    assert!(detail.night == "No Date" && !detail.can_rename);
    assert!(detail.name.is_empty() && detail.placeholder == "No Date");
    // No clock, no star width, but the sensor and the lights are there.
    assert_eq!(
        tiles(&detail),
        [
            "Lights|1|",
            "Exposure|3 min|CL 1 × 180 s",
            "FWHM (median)|—|Not measured yet",
            "Sensor|−10 °C|Darks: −10 °C",
        ]
    );
}

#[test]
fn a_session_made_by_hand_without_lights_is_empty_but_manageable() {
    let project = fixture();
    let detail = detail(&manager(&project), TRIP);

    assert!(detail.title == "Trip" && detail.name == "Trip" && detail.can_rename);
    assert_eq!(detail.night, "Made by hand");
    assert_eq!(
        tiles(&detail),
        [
            "Lights|0|No lights yet",
            "Exposure|—|",
            "FWHM (median)|—|Not measured yet",
            "Sensor|—|No darks",
        ]
    );
    assert!(detail.calibration.is_empty());
    assert_eq!(
        detail.calibration_note.as_deref(),
        Some("No lights to calibrate yet.")
    );
    assert!(detail.can_delete);
    // The darks of All Sessions count for it too, but none of its lights needs them.
    assert_eq!(
        detail
            .frame_sets
            .iter()
            .map(|set| set.scope.as_str())
            .collect::<Vec<_>>(),
        [
            "All Sessions (not needed here)",
            "All Sessions (not needed here)"
        ]
    );
    assert!(detail.frame_sets.iter().all(|set| set.can_assign));
}

#[test]
fn a_session_made_by_hand_with_lights_shows_their_times() {
    let mut project = fixture();
    project.assign(&urls(&["lb0", "lb1"]), &CaptureScope::session(TRIP));
    let manager = manager(&project);
    let detail = detail(&manager, TRIP);
    assert_eq!(detail.night, "22:00 – 23:00");
    assert!(!detail.can_delete);
    assert_eq!(
        manager
            .rows
            .iter()
            .find(|row| row.id == TRIP)
            .map(|row| row.meta.as_str()),
        Some("CL 2 × 180 s")
    );
}

#[test]
fn the_merge_targets_are_the_other_sessions_in_the_order_of_the_list() {
    let manager = manager(&fixture());
    let targets = |id: &str| -> Vec<String> {
        detail(&manager, id)
            .merge_targets
            .iter()
            .map(|t| t.id.clone())
            .collect()
    };
    assert_eq!(targets(NIGHT_A), [NIGHT_B, TRIP, NO_DATE]);
    assert_eq!(
        detail(&manager, NIGHT_B)
            .merge_targets
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["20 Apr 2026", "Trip", "No Date"]
    );
    assert_eq!(targets(NO_DATE), [NIGHT_A, NIGHT_B, TRIP]);
    for detail in manager.details() {
        assert!(
            !detail
                .merge_targets
                .iter()
                .any(|target| target.id == detail.id)
        );
    }
}

#[test]
fn only_a_session_made_by_hand_without_lights_can_be_deleted() {
    let manager = manager(&fixture());
    assert_eq!(
        manager
            .details()
            .iter()
            .map(|detail| detail.can_delete)
            .collect::<Vec<_>>(),
        [false, false, true, false]
    );
    assert_eq!(
        SessionManager::delete_hint(),
        "Automatic sessions come from the lights; only sessions you made yourself can be deleted."
    );
}

#[test]
fn the_note_is_the_sessions_note() {
    let mut project = fixture();
    project.set_session_notes(NIGHT_A, Some("Haze after 02:00"));
    let manager = manager(&project);
    assert_eq!(detail(&manager, NIGHT_A).notes, "Haze after 02:00");
    assert!(detail(&manager, NIGHT_B).notes.is_empty());
}

// MARK: - Review

#[test]
fn an_excluded_sessions_exposure_is_shown_as_not_stacked_and_is_not_in_the_total() {
    let mut project = fixture();
    project.set_session_excluded(NIGHT_B, true);
    let manager = manager(&project);
    let excluded = detail(&manager, NIGHT_B);
    assert!(
        excluded.tiles[1].value == "6 min"
            && excluded.tiles[1].hint == "Not stacked · CL 2 × 180 s"
    );
    assert!(manager.summary.contains("15 min exposure"));
    // A session that is stacked says nothing of the kind.
    assert_eq!(detail(&manager, NIGHT_A).tiles[1].hint, "CL 4 × 180 s");
}

#[test]
fn a_chosen_master_dark_without_dark_frames_gives_its_own_temperature() {
    let mut project = empty_project("Master");
    project.session.restore(
        light_at("la0", Some("2026-04-20T21:14:00"), -3.0).0,
        FrameGroup::Lights,
    );
    let none = detail(&manager(&project), NIGHT_A);
    assert!(none.tiles[3].hint == "No darks" && !none.tiles[3].warns);

    let master = master_dark(Some(-10.0));
    let slot = matrix_of(&project, &[])
        .cell(&CellId {
            session: NIGHT_A.to_string(),
            column: "dark:180".to_string(),
        })
        .and_then(|cell| cell.slot.clone())
        .expect("the cell has a slot");
    project.accept(&master, &slot);
    let chosen_matrix = matrix_of(&project, std::slice::from_ref(&master));
    let chosen = detail(
        &project.session_manager(&chosen_matrix, &FrameTableInputs::default()),
        NIGHT_A,
    );
    assert!(
        chosen.tiles[3].value == "−3 °C"
            && chosen.tiles[3].hint == "Darks: −10 °C"
            && chosen.tiles[3].warns
    );

    // A master that is gone from the project and the library is not applied, so the lights have no dark again.
    let gone = detail(&manager(&project), NIGHT_A);
    assert_eq!(gone.tiles[3].hint, "No darks");
}

#[test]
fn a_master_without_a_temperature_says_so_instead_of_no_darks() {
    let mut project = empty_project("Master");
    project.session.restore(
        light("la0", Some("2026-04-20T21:14:00")).0,
        FrameGroup::Lights,
    );
    let master = master_dark(None);
    let slot = matrix_of(&project, &[])
        .cell(&CellId {
            session: NIGHT_A.to_string(),
            column: "dark:180".to_string(),
        })
        .and_then(|cell| cell.slot.clone())
        .expect("the cell has a slot");
    project.accept(&master, &slot);
    let matrix = matrix_of(&project, std::slice::from_ref(&master));
    let manager = project.session_manager(&matrix, &FrameTableInputs::default());
    let tile = &detail(&manager, NIGHT_A).tiles[3];
    assert!(tile.hint == "Darks: —" && !tile.warns);
}

#[test]
fn each_dark_set_is_compared_on_its_own_not_through_the_mean_of_all_darks() {
    // The lights are at -3 C. The 180 s darks are at -6 C and the 300 s darks at 0 C: both are off by 3 C, although all darks
    // together average -3.6 C, which would pass.
    let mut project = empty_project("Sets");
    restore(
        &mut project,
        vec![
            (
                frame(
                    "l0",
                    FrameType::Light,
                    Some("CL"),
                    Some(180.0),
                    Some("2026-04-20T21:00:00"),
                    Some(-3.0),
                ),
                FrameGroup::Lights,
            ),
            (
                frame(
                    "l1",
                    FrameType::Light,
                    Some("CL"),
                    Some(300.0),
                    Some("2026-04-20T22:00:00"),
                    Some(-3.0),
                ),
                FrameGroup::Lights,
            ),
            dark("d0", 180.0, "2026-04-19T10:00:00", Some(-6.0)),
            dark("d1", 180.0, "2026-04-19T10:01:00", Some(-6.0)),
            dark("d2", 180.0, "2026-04-19T10:02:00", Some(-6.0)),
            dark("e0", 300.0, "2026-04-19T11:00:00", Some(0.0)),
            dark("e1", 300.0, "2026-04-19T11:01:00", Some(0.0)),
        ],
    );
    let tile = detail(&manager(&project), NIGHT_A).tiles[3].clone();
    assert!(tile.value == "−3 °C" && tile.hint == "Darks: −6 °C, 0 °C" && tile.warns);

    // One set that fits and one that does not: the tile warns for the one.
    restore(
        &mut project,
        vec![
            dark("e2", 300.0, "2026-04-19T11:02:00", Some(-3.0)),
            dark("e3", 300.0, "2026-04-19T11:03:00", Some(-3.0)),
            dark("e4", 300.0, "2026-04-19T11:04:00", Some(-6.0)),
        ],
    );
    let mixed = detail(&manager(&project), NIGHT_A).tiles[3].clone();
    assert!(mixed.warns && mixed.hint == "Darks: −6 °C, −2.4 °C");
}

#[test]
fn a_dark_set_that_fits_does_not_warn_and_a_set_that_does_not_is_warned_about_in_the_checks_too() {
    let project = fixture();
    // Night B (-3 C) gets the darks at -10 C: the tile warns where the project's check does.
    assert!(detail(&manager(&project), NIGHT_B).tiles[3].warns);
    assert!(
        project
            .stacked_session()
            .warnings()
            .iter()
            .any(|warning| warning.message.contains("−10") || warning.message.contains("-10"))
    );
    assert!(!detail(&manager(&project), NIGHT_A).tiles[3].warns);
}

#[test]
fn the_frames_of_one_set_on_two_days_are_one_line_with_the_days_as_a_range() {
    let mut project = fixture();
    let (frame, group) = flat("fa2", "CL", "2026-04-21T18:00:00");
    project.session.restore(frame, group);
    project.assign(&urls(&["fa2"]), &CaptureScope::session(NIGHT_A));
    let detail = detail(&manager(&project), NIGHT_A);
    let sets: Vec<_> = detail
        .frame_sets
        .iter()
        .filter(|set| set.group == FrameGroup::Flats)
        .collect();
    assert_eq!(sets.len(), 1);
    assert_eq!(
        sets[0].title,
        "Flats CL · 3 frames · 20 Apr 2026 – 21 Apr 2026"
    );
    assert_eq!(sets[0].urls, urls(&["fa0", "fa1", "fa2"]));
}

#[test]
fn a_set_around_midnight_utc_is_one_line_and_its_menu_assigns_all_of_it() {
    let mut project = empty_project("Midnight");
    restore(
        &mut project,
        vec![
            light("la0", Some("2026-04-20T21:14:00")),
            flat("f0", "CL", "2026-04-19T23:59:30"),
            flat("f1", "cl ", "2026-04-20T00:00:30"),
        ],
    );
    let sets = detail(&manager(&project), NIGHT_A).frame_sets;
    assert!(sets.len() == 1 && sets[0].title == "Flats CL · 2 frames · 19 Apr 2026 – 20 Apr 2026");
    assert_eq!(sets[0].urls, urls(&["f0", "f1"]));
}

#[test]
fn lights_of_several_nights_in_a_session_made_by_hand_name_the_nights() {
    let mut project = fixture();
    project.assign(&urls(&["la0", "lb1"]), &CaptureScope::session(TRIP));
    // The first light is at 21:14 on the 20th, the last at 23:00 on the 21st.
    assert_eq!(
        detail(&manager(&project), TRIP).night,
        "20 Apr 2026 21:14 – 21 Apr 2026 23:00"
    );
    // A night that runs past midnight is one night: the date stays in front, the times behind it.
    assert_eq!(
        detail(&manager(&project), NIGHT_A).night,
        "20 Apr 2026 · 22:30 – 03:52"
    );
}

#[test]
fn lights_of_one_night_in_a_session_made_by_hand_show_the_times_alone() {
    let mut project = fixture();
    project.assign(&urls(&["la0", "la3"]), &CaptureScope::session(TRIP));
    assert_eq!(detail(&manager(&project), TRIP).night, "21:14 – 03:52");
}

#[test]
fn a_camera_raw_lights_clock_is_read_as_it_is_and_a_fits_lights_in_the_projects_zone() {
    let berlin = Zone::from_identifier("Europe/Berlin").expect("the zone exists");
    let mut project = empty_project("Zones");
    project.time_zone = berlin.clone();
    // 20:00 UTC is 22:00 in Berlin (summer time); the camera's 22:30 is 22:30 wherever the Mac is.
    project.session.restore(
        frame(
            "fits",
            FrameType::Light,
            Some("CL"),
            Some(180.0),
            Some("2026-04-20T20:00:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    project.session.restore(
        frame_in(
            "IMG_0001.cr2",
            FrameType::Light,
            Some("CL"),
            Some(180.0),
            Some("2026-04-20T22:30:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    let manager = manager(&project);
    assert_eq!(
        manager
            .rows
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        [NIGHT_A]
    );
    assert_eq!(
        detail(&manager, NIGHT_A).night,
        "20 Apr 2026 · 22:00 – 22:30 †"
    );

    // The raw light alone: its time is not moved into the zone.
    let mut raw = empty_project("Raw");
    raw.time_zone = berlin;
    raw.session.restore(
        frame_in(
            "IMG_0002.cr2",
            FrameType::Light,
            Some("CL"),
            Some(180.0),
            Some("2026-04-20T22:30:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    assert_eq!(
        detail(&crate::manager(&raw), NIGHT_A).night,
        "20 Apr 2026 · 22:30 †"
    );
}

#[test]
fn a_set_shared_by_three_or_more_sessions_names_the_others_in_the_order_of_the_list() {
    let mut project = fixture();
    project.assign(
        &urls(&["fa0", "fa1"]),
        &CaptureScope::new(
            [NO_DATE, TRIP, NIGHT_B, NIGHT_A]
                .iter()
                .map(|id| id.to_string())
                .collect(),
        ),
    );
    let manager = manager(&project);
    // The ids sort as manual-trip, night-…, nodate; the list has the nights, then sessions made by hand, then "No Date".
    let first_scope = |id: &str| detail(&manager, id).frame_sets[0].scope.clone();
    assert_eq!(
        first_scope(NIGHT_A),
        "Shared with 21 Apr 2026, Trip, No Date"
    );
    assert_eq!(
        first_scope(NIGHT_B),
        "Shared with 20 Apr 2026, Trip, No Date"
    );
    assert_eq!(
        first_scope(NO_DATE),
        "Shared with 20 Apr 2026, 21 Apr 2026, Trip"
    );
}

#[test]
fn the_detail_of_one_session_is_the_one_of_the_list_of_all() {
    let manager = manager_with(&fixture(), &measurements());
    let details = manager.details();
    assert_eq!(
        details.iter().map(|d| d.id.clone()).collect::<Vec<_>>(),
        manager
            .rows
            .iter()
            .map(|row| row.id.clone())
            .collect::<Vec<_>>()
    );
    for detail in &details {
        assert_eq!(manager.detail_of(Some(&detail.id)).as_ref(), Some(detail));
    }
    assert!(
        manager.detail_of(Some("night-1999-01-01")).is_none() && manager.detail_of(None).is_none()
    );
}

// MARK: - A late edit of a session that is gone

const GHOST: &str = "night-2026-04-22";

fn apply(project: &mut FrameProject, action: SessionAction) {
    project.apply_session_action(&action);
}

fn set_notes(id: &str, text: &str) -> SessionAction {
    SessionAction::SetNotes {
        id: id.to_string(),
        text: text.to_string(),
    }
}

fn rename(id: &str, to: &str) -> SessionAction {
    SessionAction::Rename {
        id: id.to_string(),
        to: to.to_string(),
    }
}

fn merge(id: &str, into: &str) -> SessionAction {
    SessionAction::Merge {
        id: id.to_string(),
        into: into.to_string(),
    }
}

fn set_excluded(id: &str, is_excluded: bool) -> SessionAction {
    SessionAction::SetExcluded {
        id: id.to_string(),
        is_excluded,
    }
}

fn delete(id: &str) -> SessionAction {
    SessionAction::Delete(id.to_string())
}

#[test]
fn a_night_without_lights_gets_neither_a_note_nor_a_name() {
    let mut project = fixture();
    let before = project.clone();
    project.set_session_notes(GHOST, Some("Left over"));
    project.rename_session(GHOST, Some("Left over"));
    apply(&mut project, set_notes(GHOST, "Left over"));
    apply(&mut project, rename(GHOST, "Left over"));
    assert_eq!(project, before);
    assert!(
        !project
            .capture_sessions
            .iter()
            .any(|session| session.id == GHOST)
    );
}

#[test]
fn a_night_with_lights_and_a_session_made_by_hand_still_take_notes_and_names() {
    let mut project = fixture();
    apply(&mut project, set_notes(NIGHT_A, "Haze"));
    apply(&mut project, rename(NIGHT_B, "Clear"));
    apply(&mut project, set_notes(TRIP, "Borrowed lens"));
    apply(&mut project, rename(TRIP, "Trip 2"));
    assert_eq!(project.session_notes(NIGHT_A), "Haze");
    assert_eq!(project.session_name(NIGHT_B).as_deref(), Some("Clear"));
    assert_eq!(project.session_notes(TRIP), "Borrowed lens");
    assert_eq!(project.session_name(TRIP).as_deref(), Some("Trip 2"));
}

#[test]
fn the_draft_handed_over_before_a_merge_arrives_at_the_target_and_one_handed_over_after_it_writes_nothing()
 {
    let mut project = fixture();
    apply(&mut project, set_notes(NIGHT_B, "Clear"));
    // The window hands the open note over first, then merges.
    apply(&mut project, set_notes(NIGHT_A, "Haze"));
    apply(&mut project, merge(NIGHT_A, NIGHT_B));
    assert_eq!(project.session_notes(NIGHT_B), "Haze\n\nClear");

    // The detail view that is gone hands its text over once more: the session is not in the list any more.
    let merged = project.clone();
    apply(&mut project, set_notes(NIGHT_A, "Haze"));
    apply(&mut project, rename(NIGHT_A, "Garden"));
    assert_eq!(project, merged);
    assert!(
        !project
            .capture_sessions
            .iter()
            .any(|session| session.id == NIGHT_A)
    );
}

#[test]
fn a_draft_that_came_after_the_merge_never_reaches_the_target() {
    let mut project = fixture();
    apply(&mut project, merge(NIGHT_A, NIGHT_B));
    apply(&mut project, set_notes(NIGHT_A, "Too late"));
    assert!(project.session_notes(NIGHT_B).is_empty());
    assert!(
        !project
            .capture_sessions
            .iter()
            .any(|session| session.id == NIGHT_A)
    );
}

// MARK: - Calibration

#[test]
fn the_calibration_lines_are_the_cells_of_the_matrix() {
    let mut project = fixture();
    project.set_session_excluded(NO_DATE, true);
    project.set_runs_without_flat(true, Some("CL"), NIGHT_B);
    let matrix = matrix_of(&project, &[]);
    let manager = project.session_manager(&matrix, &FrameTableInputs::default());

    for row in &matrix.rows {
        let detail = detail(&manager, &row.id);
        assert!(!detail.calibration.is_empty());
        for line in &detail.calibration {
            let mut parts = vec![&line.flat];
            parts.extend(line.darks.iter());
            parts.extend(line.bias.iter());
            for part in parts {
                let cell = matrix.cell(&part.cell).expect("the cell exists");
                assert!(
                    part.text == cell.text
                        && part.origin == cell.origin
                        && part.warns == cell.warns
                );
                assert!(part.origin_text == cell.origin.title() && part.cell.session == row.id);
            }
            assert_eq!(
                line.flat.cell,
                CellId {
                    session: row.id.clone(),
                    column: "flat:cl".to_string()
                }
            );
            assert_eq!(
                line.bias.as_ref().map(|bias| bias.cell.clone()),
                Some(CellId {
                    session: row.id.clone(),
                    column: "bias".to_string()
                })
            );
        }
    }
}

#[test]
fn the_lines_hold_every_cell_the_lights_need_and_no_other_cell() {
    let mut project = fixture();
    restore(
        &mut project,
        vec![
            (
                frame(
                    "lb2",
                    FrameType::Light,
                    Some("CL"),
                    Some(300.0),
                    Some("2026-04-21T23:30:00"),
                    Some(-3.0),
                ),
                FrameGroup::Lights,
            ),
            (
                frame(
                    "lb3",
                    FrameType::Light,
                    Some("Ha"),
                    Some(180.0),
                    Some("2026-04-21T23:40:00"),
                    None,
                ),
                FrameGroup::Lights,
            ),
            flat("fh", "Ha", "2026-04-20T18:00:00"),
        ],
    );
    let matrix = matrix_of(&project, &[]);
    let manager = project.session_manager(&matrix, &FrameTableInputs::default());

    for row in &matrix.rows {
        let needed: BTreeSet<(String, String)> = row
            .cells
            .iter()
            .filter(|cell| cell.origin != Origin::NotNeeded)
            .map(|cell| (cell.id.session.clone(), cell.id.column.clone()))
            .collect();
        let detail = detail(&manager, &row.id);
        let mut shown: BTreeSet<(String, String)> = BTreeSet::new();
        for line in &detail.calibration {
            let mut cells = vec![&line.flat.cell];
            cells.extend(line.darks.iter().map(|dark| &dark.cell));
            cells.extend(line.bias.iter().map(|bias| &bias.cell));
            for cell in cells {
                shown.insert((cell.session.clone(), cell.column.clone()));
            }
        }
        assert_eq!(shown, needed, "session {}", row.id);
    }
    // Night B has two filters and two exposure times: its flats, both darks and the bias.
    let b = matrix.rows.iter().find(|row| row.id == NIGHT_B).unwrap();
    assert_eq!(
        b.cells
            .iter()
            .filter(|cell| cell.origin != Origin::NotNeeded)
            .count(),
        5
    );
}

#[test]
fn night_a_gets_its_own_flat_and_the_dark_of_all_sessions_and_night_b_lacks_a_flat() {
    let manager = manager(&fixture());
    let a_detail = detail(&manager, NIGHT_A);
    let a = a_detail.calibration.first().expect("night A has a line");
    assert!(a.filter == "CL" && a.lights == "4 × 180 s");
    assert!(a.flat.title == "Flat CL" && a.flat.text == "2 frames");
    assert!(a.flat.origin == Origin::Own && a.flat.origin_text == "Only this session");
    assert_eq!(
        a.darks.iter().map(|d| d.title.as_str()).collect::<Vec<_>>(),
        ["Dark 180 s"]
    );
    assert_eq!(
        a.darks.iter().map(|d| d.text.as_str()).collect::<Vec<_>>(),
        ["3 frames"]
    );
    assert_eq!(
        a.darks.iter().map(|d| d.origin).collect::<Vec<_>>(),
        [Origin::AllSessions]
    );
    let bias = a.bias.as_ref().expect("a bias part");
    assert!(bias.origin == Origin::NoneInProject && bias.text == "None in project");
    assert_eq!(
        a.flat.accessibility_label,
        "Flat CL, 2 frames, Only this session"
    );
    // A dark and the bias sit in a line of the filter's table; their label names the filter, as the line's first column does.
    assert_eq!(
        a.darks[0].accessibility_label,
        "CL, Dark 180 s, 3 frames, All Sessions"
    );
    assert!(bias.accessibility_label.starts_with("CL, Bias, "));

    let b_detail = detail(&manager, NIGHT_B);
    let b = b_detail.calibration.first().expect("night B has a line");
    assert!(b.flat.origin == Origin::Missing && b.flat.text == "No flat" && b.flat.warns);
    assert_eq!(
        b.flat.accessibility_label,
        "Warning: Flat CL, No flat, Missing"
    );
}

#[test]
fn the_switch_without_flat_is_the_matrix_action_and_off_for_an_excluded_session() {
    let mut project = fixture();
    let manager = manager(&project);
    let a = detail(&manager, NIGHT_A).calibration[0]
        .without_flat
        .clone()
        .expect("a switch");
    assert!(
        !a.is_on
            && !a.is_read_only
            && a.action
                == Action::RunWithoutFlat {
                    on: true,
                    filter: Some("CL".to_string()),
                    session: NIGHT_A.to_string()
                }
    );

    project.set_runs_without_flat(true, Some("CL"), NIGHT_B);
    let on_detail = detail(&crate::manager(&project), NIGHT_B);
    let on = on_detail.calibration[0]
        .without_flat
        .clone()
        .expect("a switch");
    assert!(
        on.is_on
            && on.action
                == Action::RunWithoutFlat {
                    on: false,
                    filter: Some("CL".to_string()),
                    session: NIGHT_B.to_string()
                }
    );
    assert_eq!(on_detail.calibration[0].flat.origin, Origin::WithoutFlat);

    project.set_session_excluded(NIGHT_B, true);
    assert_eq!(
        detail(&crate::manager(&project), NIGHT_B).calibration[0]
            .without_flat
            .as_ref()
            .map(|switch| switch.is_read_only),
        Some(true)
    );
}

#[test]
fn a_line_has_one_dark_per_exposure_time_of_its_filter() {
    let mut project = fixture();
    project.session.restore(
        frame(
            "lb2",
            FrameType::Light,
            Some("CL"),
            Some(300.0),
            Some("2026-04-21T23:30:00"),
            Some(-3.0),
        ),
        FrameGroup::Lights,
    );
    let detail = detail(&manager(&project), NIGHT_B);
    let line = &detail.calibration[0];
    assert_eq!(line.lights, "2 × 180 s, 1 × 300 s");
    assert_eq!(
        line.darks
            .iter()
            .map(|d| d.title.as_str())
            .collect::<Vec<_>>(),
        ["Dark 180 s", "Dark 300 s"]
    );
    assert_eq!(
        line.darks
            .iter()
            .map(|d| d.text.as_str())
            .collect::<Vec<_>>(),
        ["3 frames", "2 frames"]
    );
}

#[test]
fn each_filter_of_the_lights_has_a_line() {
    let mut project = fixture();
    restore(
        &mut project,
        vec![
            (
                frame(
                    "lb2",
                    FrameType::Light,
                    Some("Ha"),
                    Some(180.0),
                    Some("2026-04-21T23:30:00"),
                    None,
                ),
                FrameGroup::Lights,
            ),
            flat("fh", "Ha", "2026-04-20T18:00:00"),
        ],
    );
    let manager = manager(&project);
    let lines = detail(&manager, NIGHT_B).calibration;
    assert_eq!(
        lines.iter().map(|l| l.filter.as_str()).collect::<Vec<_>>(),
        ["CL", "Ha"]
    );
    // Night A has no Ha lights and so no line for it.
    assert_eq!(
        detail(&manager, NIGHT_A)
            .calibration
            .iter()
            .map(|l| l.filter.as_str())
            .collect::<Vec<_>>(),
        ["CL"]
    );
    assert_eq!(
        lines.iter().map(|l| l.lights.as_str()).collect::<Vec<_>>(),
        ["2 × 180 s", "1 × 180 s"]
    );
    assert_eq!(lines[1].flat.origin, Origin::AllSessions);
}

#[test]
fn the_calibration_frames_that_count_are_listed_with_where_they_count() {
    let manager = manager(&fixture());
    let a = detail(&manager, NIGHT_A);
    assert_eq!(
        a.frame_sets
            .iter()
            .map(|s| s.title.as_str())
            .collect::<Vec<_>>(),
        [
            "Flats CL · 2 frames · 20 Apr 2026",
            "Darks 180 s · 3 frames · 19 Apr 2026",
            "Darks 300 s · 2 frames · 19 Apr 2026",
        ]
    );
    assert_eq!(
        a.frame_sets
            .iter()
            .map(|s| s.scope.as_str())
            .collect::<Vec<_>>(),
        [
            "Only this session",
            "All Sessions",
            "All Sessions (not needed here)"
        ]
    );
    assert_eq!(
        a.frame_sets.iter().map(|s| s.is_used).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert_eq!(
        a.frame_sets.iter().map(|s| s.group).collect::<Vec<_>>(),
        [FrameGroup::Flats, FrameGroup::Darks, FrameGroup::Darks]
    );
    assert_eq!(a.frame_sets[0].urls, urls(&["fa0", "fa1"]));
    assert_eq!(
        a.frame_sets[0].accessibility_label,
        "Flats CL · 2 frames · 20 Apr 2026, Only this session"
    );
    assert!(a.frame_sets.iter().all(|set| set.can_assign));

    // The flats of night A are not night B's.
    let b = detail(&manager, NIGHT_B);
    assert_eq!(
        b.frame_sets.iter().map(|s| s.group).collect::<Vec<_>>(),
        [FrameGroup::Darks, FrameGroup::Darks]
    );
}

#[test]
fn darks_within_the_tolerance_are_one_line_named_after_their_set() {
    // 60 s and 60.4 s darks are one set (SIDEREA-119): one line "60.2 s" with all four frames, not two.
    let mut project = empty_project("Manager");
    project.session.restore(
        frame(
            "l0",
            FrameType::Light,
            Some("CL"),
            Some(60.0),
            Some("2026-04-20T22:00:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    for index in 0..2 {
        let (frame, group) = dark(
            &format!("d{index}"),
            60.0,
            &format!("2026-04-19T10:0{index}:00"),
            None,
        );
        project.session.restore(frame, group);
    }
    for index in 0..2 {
        let (frame, group) = dark(
            &format!("e{index}"),
            60.4,
            &format!("2026-04-19T11:0{index}:00"),
            None,
        );
        project.session.restore(frame, group);
    }

    let detail = detail(&manager(&project), NIGHT_A);
    let titles: Vec<&str> = detail
        .frame_sets
        .iter()
        .filter(|set| set.group == FrameGroup::Darks)
        .map(|set| set.title.as_str())
        .collect();
    assert_eq!(titles, ["Darks 60.2 s · 4 frames · 19 Apr 2026"]);
}

#[test]
fn an_excluded_dark_is_named_after_the_set_it_would_fall_into() {
    // Two darks of 60 s count; two of 60.4 s are left out. The pipeline's set is "60" (the excluded frames are not in it, so no "60.2"),
    // and they are listed under it. An excluded 90 s dark falls into no set and keeps its own.
    let mut project = empty_project("Manager");
    project.session.restore(
        frame(
            "l0",
            FrameType::Light,
            Some("CL"),
            Some(60.0),
            Some("2026-04-20T22:00:00"),
            None,
        ),
        FrameGroup::Lights,
    );
    for index in 0..2 {
        let (frame, group) = dark(
            &format!("d{index}"),
            60.0,
            &format!("2026-04-19T10:0{index}:00"),
            None,
        );
        project.session.restore(frame, group);
    }
    for index in 0..2 {
        let (frame, group) = dark(
            &format!("e{index}"),
            60.4,
            &format!("2026-04-19T11:0{index}:00"),
            None,
        );
        project.session.restore(frame, group);
    }
    let (frame, group) = dark("f0", 90.0, "2026-04-19T11:10:00", None);
    project.session.restore(frame, group);
    project.set_excluded(&urls(&["e0", "e1", "f0"]), true);
    assert_eq!(
        project
            .stacked_session()
            .frame_sets()
            .darks
            .iter()
            .map(|set| set.label.clone())
            .collect::<Vec<_>>(),
        [Some("60".to_string())]
    );

    let detail = detail(&manager(&project), NIGHT_A);
    let titles: Vec<&str> = detail
        .frame_sets
        .iter()
        .filter(|set| set.group == FrameGroup::Darks)
        .map(|set| set.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Darks 60 s · 4 frames · 19 Apr 2026",
            "Darks 90 s · 1 frame · 19 Apr 2026"
        ]
    );
}

#[test]
fn darks_are_listed_by_exposure_time_not_by_text() {
    let mut project = fixture();
    let (frame, group) = dark("g0", 60.0, "2026-04-19T09:00:00", Some(-10.0));
    project.session.restore(frame, group);
    let detail = detail(&manager(&project), NIGHT_A);
    let numbers: Vec<&str> = detail
        .frame_sets
        .iter()
        .filter_map(|set| {
            let mut words = set.title.split(' ');
            (words.next() == Some("Darks"))
                .then(|| words.next())
                .flatten()
        })
        .collect();
    assert_eq!(numbers, ["60", "180", "300"]);
}

#[test]
fn a_set_shared_with_another_session_names_it() {
    let mut project = fixture();
    project.assign(
        &urls(&["fa0", "fa1"]),
        &CaptureScope::new([NIGHT_A, NIGHT_B].iter().map(|id| id.to_string()).collect()),
    );
    let manager = manager(&project);
    assert_eq!(
        detail(&manager, NIGHT_A).frame_sets[0].scope,
        "Shared with 21 Apr 2026"
    );
    assert_eq!(
        detail(&manager, NIGHT_B).frame_sets[0].scope,
        "Shared with 20 Apr 2026"
    );
    assert!(detail(&manager, NIGHT_B).frame_sets[0].is_used);
}

#[test]
fn assigning_means_nothing_in_a_project_of_one_session_or_for_an_excluded_session() {
    let mut one = empty_project("One");
    restore(
        &mut one,
        vec![
            light("la0", Some("2026-04-20T21:14:00")),
            dark("d0", 180.0, "2026-04-19T10:00:00", None),
        ],
    );
    let one_detail = detail(&manager(&one), NIGHT_A);
    assert!(
        one_detail.frame_sets.len() == 1 && one_detail.frame_sets.iter().all(|set| !set.can_assign)
    );

    let mut project = fixture();
    project.set_session_excluded(NIGHT_A, true);
    let excluded = detail(&manager(&project), NIGHT_A);
    assert!(excluded.is_excluded && excluded.frame_sets.iter().all(|set| !set.can_assign));
}

#[test]
fn the_session_menu_of_the_frames_step_is_the_choice_behind_each_set() {
    let project = fixture();
    let set = detail(&manager(&project), NIGHT_A).frame_sets[0].clone();
    let menu = FrameListing::session_menu(&set.urls, &project);
    assert_eq!(menu.mode, SessionChoiceMode::Several);
    assert_eq!(
        menu.sessions
            .iter()
            .find(|choice| choice.scope == CaptureScope::session(NIGHT_A))
            .map(|choice| choice.is_current),
        Some(true)
    );
}

// MARK: - Changes

#[test]
fn rename_is_the_rename_of_the_session_menu() {
    let (mut via_window, mut direct) = (fixture(), fixture());
    apply(&mut via_window, rename(NIGHT_A, "Garden"));
    direct.rename_session(NIGHT_A, Some("Garden"));
    assert_eq!(via_window, direct);
    assert_eq!(via_window.session_name(NIGHT_A).as_deref(), Some("Garden"));

    // An empty name goes back to the date of a night, and a session made by hand keeps its name.
    apply(&mut via_window, rename(NIGHT_A, ""));
    apply(&mut via_window, rename(TRIP, " "));
    assert_eq!(via_window.session_name(NIGHT_A), None);
    assert_eq!(via_window.session_name(TRIP).as_deref(), Some("Trip"));
}

#[test]
fn excluding_is_the_excluding_of_the_session_menu() {
    let (mut via_window, mut direct) = (fixture(), fixture());
    apply(&mut via_window, set_excluded(NIGHT_B, true));
    direct.set_session_excluded(NIGHT_B, true);
    assert!(via_window == direct && via_window.is_session_excluded(NIGHT_B));
    apply(&mut via_window, set_excluded(NIGHT_B, false));
    assert!(!via_window.is_session_excluded(NIGHT_B));
}

#[test]
fn merging_is_the_merge_of_the_session_menu() {
    let (mut via_window, mut direct) = (fixture(), fixture());
    apply(&mut via_window, merge(NIGHT_A, NIGHT_B));
    direct.merge_session(NIGHT_A, NIGHT_B);
    assert_eq!(via_window, direct);
    assert!(
        !via_window
            .session_list()
            .iter()
            .any(|session| session.id == NIGHT_A)
    );
    assert_eq!(
        via_window.scope_of_url(&url("la0")),
        Some(CaptureScope::session(NIGHT_B))
    );
}

#[test]
fn deleting_is_the_deleting_of_the_session_menu_and_only_where_it_is_allowed() {
    let (mut via_window, mut direct) = (fixture(), fixture());
    apply(&mut via_window, delete(TRIP));
    direct.delete_session(TRIP);
    assert!(
        via_window == direct
            && !via_window
                .session_list()
                .iter()
                .any(|session| session.id == TRIP)
    );

    let before = via_window.clone();
    apply(&mut via_window, delete(NIGHT_A));
    assert_eq!(via_window, before);
}

#[test]
fn a_new_session_is_an_empty_session_made_by_hand_and_a_name_is_needed() {
    let mut project = fixture();
    let id = project
        .new_session("  Second rig ")
        .expect("a session is made");
    assert!(
        project
            .session_list()
            .iter()
            .any(|session| session.id == id)
    );
    assert_eq!(project.session_name(&id).as_deref(), Some("Second rig"));

    let before = project.clone();
    assert_eq!(project.new_session("   "), None);
    assert_eq!(project, before);
}

#[test]
fn the_package_gives_the_id_of_a_new_session_and_every_new_session_has_its_own() {
    let mut project = empty_project("Empty");
    let first = project.new_session("Rig").expect("made");
    let second = project.new_session("Rig").expect("made");
    assert!(first != second && first.starts_with("manual-") && second.starts_with("manual-"));
    assert_eq!(
        project
            .capture_sessions
            .iter()
            .map(|session| session.id.clone())
            .collect::<Vec<_>>(),
        [first, second]
    );
}

#[test]
fn a_project_without_lights_can_make_a_session_by_hand_and_manage_it() {
    let mut project = empty_project("Empty");
    assert!(manager(&project).is_empty());
    let id = project.new_session("Trip").expect("made");
    let manager = manager(&project);
    assert_eq!(
        manager
            .rows
            .iter()
            .map(|row| row.id.clone())
            .collect::<Vec<_>>(),
        std::slice::from_ref(&id)
    );
    assert_eq!(manager.selection(None), Some(id.clone()));
    assert!(detail(&manager, &id).can_delete);
    assert_eq!(manager.summary, "1 made by hand · 0 lights");
}

#[test]
fn the_note_is_set_through_the_same_edit_as_the_projects_own() {
    let (mut via_window, mut direct) = (fixture(), fixture());
    apply(&mut via_window, set_notes(NIGHT_A, "Haze"));
    direct.set_session_notes(NIGHT_A, Some("Haze"));
    assert!(via_window == direct && via_window.session_notes(NIGHT_A) == "Haze");
}

#[test]
fn a_change_that_changes_nothing_leaves_the_project_equal_so_it_stays_clean() {
    let mut project = fixture();
    apply(&mut project, set_notes(NIGHT_A, "Haze"));
    apply(&mut project, set_excluded(NIGHT_B, true));
    project.rename_session(NIGHT_A, Some("Garden"));
    let before = project.clone();

    apply(&mut project, rename(NIGHT_A, "Garden"));
    apply(&mut project, rename(NO_DATE, "Anything"));
    apply(&mut project, set_notes(NIGHT_A, "Haze"));
    apply(&mut project, set_notes(NIGHT_B, ""));
    apply(&mut project, set_excluded(NIGHT_B, true));
    apply(&mut project, set_excluded(NIGHT_A, false));
    apply(&mut project, merge(NIGHT_A, NIGHT_A));
    apply(&mut project, merge("night-2000-01-01", NIGHT_A));
    apply(&mut project, delete(NIGHT_A));
    apply(&mut project, delete("manual-nobody"));
    assert_eq!(project, before);
}
