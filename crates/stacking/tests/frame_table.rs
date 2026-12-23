//! Swift: `FrameTableTests`. The analysis (SIDEREA-254) is not ported yet, so where the Swift tests let the assessment compute the
//! marks from measurements, these tests hand the table the verdict through `FrameTableInputs::assessments`: what they check is what
//! the table does with it (status, ranking, columns, filter, sort), not how the analysis decides.

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::ImageMetadata;
use stack_stacking::frame_table::{
    FrameSidebar, FrameSort, FrameSortKey, FrameTableAssessment, FrameTableMetrics,
    FrameTableSummary, TableMark, TableMetric, review_step,
};
use stack_stacking::{
    CaptureScope, FrameGroup, FrameInfo, FrameProject, FrameStatus, FrameTable, FrameTableFilter,
    FrameTableInputs, FrameTableRow, MissingFrame, SessionFrame,
};

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

struct Spec {
    name: String,
    night: Option<&'static str>,
    filter: Option<&'static str>,
    exposure: Option<f64>,
}

fn frame(name: &str) -> Spec {
    Spec {
        name: name.to_string(),
        night: Some("2026-04-20T22:00:00"),
        filter: Some("CL"),
        exposure: Some(180.0),
    }
}

impl Spec {
    fn night(mut self, night: Option<&'static str>) -> Spec {
        self.night = night;
        self
    }

    fn filter(mut self, filter: &'static str) -> Spec {
        self.filter = Some(filter);
        self
    }

    fn exposure(mut self, exposure: Option<f64>) -> Spec {
        self.exposure = exposure;
        self
    }

    fn session_frame(&self) -> SessionFrame {
        SessionFrame::new(
            url(&self.name),
            FrameInfo {
                width: 100,
                height: 80,
                channel_count: 1,
                metadata: ImageMetadata {
                    exposure_time: self.exposure,
                    gain: Some(120.0),
                    sensor_temperature: Some(-10.1),
                    filter: self.filter.map(str::to_string),
                    date_obs: self.night.map(str::to_string),
                    ..ImageMetadata::default()
                },
            },
        )
    }
}

fn project(frames: Vec<(Spec, FrameGroup)>) -> FrameProject {
    let mut project = FrameProject::new("Table");
    for (spec, group) in frames {
        project.session.restore(spec.session_frame(), group);
    }
    project
}

fn measured(
    stars: usize,
    fwhm: Option<f64>,
    background: f64,
    roundness: Option<f64>,
) -> FrameTableMetrics {
    FrameTableMetrics {
        stars,
        fwhm,
        background,
        roundness,
    }
}

fn typical() -> FrameTableMetrics {
    measured(200, Some(2.4), 0.05, None)
}

fn weak_signal(percent_below: u32) -> TableMark {
    TableMark::new(
        TableMetric::Signal,
        format!("Signal {percent_below} % below the median"),
    )
}

fn marked_by(mark: TableMark) -> FrameTableAssessment {
    FrameTableAssessment {
        reasons: vec![mark],
        ..FrameTableAssessment::default()
    }
}

/// Six lights of one group that are alike, named l1…l6, and the metrics that make them the group's median.
fn six_lights() -> (FrameProject, FrameTableInputs) {
    let project = project(
        (1..=6)
            .map(|index| (frame(&format!("l{index}")), FrameGroup::Lights))
            .collect(),
    );
    let mut inputs = FrameTableInputs::default();
    for index in 1..=6 {
        inputs.metrics.insert(url(&format!("l{index}")), typical());
    }
    (project, inputs)
}

/// Two nights of lights, a flat (assigned to the first night) and a dark, plus one frame whose file is gone.
fn sample() -> FrameProject {
    let mut sample = project(vec![
        (
            frame("l1").night(Some("2026-04-20T22:00:00")),
            FrameGroup::Lights,
        ),
        (
            frame("l2").night(Some("2026-04-20T22:10:00")).filter("Ha"),
            FrameGroup::Lights,
        ),
        (
            frame("l3").night(Some("2026-04-21T22:00:00")),
            FrameGroup::Lights,
        ),
        (
            frame("f1")
                .night(Some("2026-04-20T19:00:00"))
                .exposure(Some(1.5)),
            FrameGroup::Flats,
        ),
        (frame("d1"), FrameGroup::Darks),
    ]);
    sample
        .missing
        .push(MissingFrame::new(url("gone"), FrameGroup::Lights));
    sample.assign(
        &BTreeSet::from([url("f1")]),
        &CaptureScope::session("night-2026-04-20"),
    );
    sample
}

fn rows(project: &FrameProject) -> Vec<FrameTableRow> {
    FrameTable::rows_of(project, &FrameTableInputs::default())
}

fn rows_with(project: &FrameProject, inputs: &FrameTableInputs) -> Vec<FrameTableRow> {
    FrameTable::rows_of(project, inputs)
}

fn names(rows: &[FrameTableRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.url.file_stem().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn row_of<'a>(rows: &'a [FrameTableRow], name: &str) -> &'a FrameTableRow {
    rows.iter()
        .find(|row| row.url == url(name))
        .unwrap_or_else(|| panic!("no row {name}"))
}

fn set(names: &[&str]) -> BTreeSet<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn name_set(rows: &[FrameTableRow]) -> BTreeSet<String> {
    names(rows).into_iter().collect()
}

fn strings(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| name.to_string()).collect()
}

// MARK: Rows

#[test]
fn every_frame_gets_a_row_with_its_header_values_session_and_group() {
    let all = rows(&sample());
    assert_eq!(all.len(), 6);
    let first = row_of(&all, "l1");
    assert_eq!(first.group, FrameGroup::Lights);
    assert_eq!(first.scope, CaptureScope::session("night-2026-04-20"));
    assert_eq!(first.session_title, "20 Apr 2026");
    assert_eq!(first.filter.as_deref(), Some("CL"));
    assert_eq!(first.capture_time.as_deref(), Some("22:00"));
    assert_eq!(first.exposure_text(), "180 s");
    assert_eq!(first.gain_text(), "120");
    assert_eq!(first.temperature_text(), "−10.1 °C");
    let dark = row_of(&all, "d1");
    assert_eq!(dark.scope, CaptureScope::all());
    assert_eq!(dark.session_title, "All Sessions");
}

#[test]
fn a_missing_frame_is_a_row_without_header_values() {
    let all = rows(&sample());
    let gone = row_of(&all, "gone");
    assert!(gone.is_missing);
    assert_eq!(gone.status, FrameStatus::Missing);
    assert_eq!(gone.exposure_text(), "—");
    assert_eq!(gone.fwhm_text(), "—");
}

#[test]
fn rows_come_in_group_then_session_then_capture_order() {
    // Group order first (lights, darks, flats), in a group by session (nights by date, "No Date" last) and capture time.
    assert_eq!(
        names(&rows(&sample())),
        ["l1", "l2", "l3", "gone", "d1", "f1"]
    );
}

#[test]
fn measurements_fill_the_metric_columns() {
    let mut inputs = FrameTableInputs::default();
    inputs
        .metrics
        .insert(url("l1"), measured(184, Some(2.4), 0.12, None));
    let all = rows_with(&sample(), &inputs);
    let row = row_of(&all, "l1");
    assert_eq!(row.fwhm_text(), "2.40");
    assert_eq!(row.stars_text(), "184");
    assert_eq!(row.background_text(), "0.120");
}

#[test]
fn the_alignment_fills_the_aligned_stars_column() {
    let mut inputs = FrameTableInputs::default();
    inputs.aligned_stars.insert(url("l1"), 143);
    let all = rows_with(&sample(), &inputs);
    let first = row_of(&all, "l1");
    let other = row_of(&all, "l3");

    assert_eq!(first.aligned_stars_text(), "143");
    assert_eq!(first.aligned_stars, Some(143));
    assert_eq!(other.aligned_stars_text(), "—");
    // The review measurement stays what it was.
    assert_eq!(first.stars_text(), "—");
}

#[test]
fn marks_of_the_assessment_become_the_status_and_calibration_frames_have_none() {
    // Ha is ten times fainter than DB; the analysis compares a Ha frame only with Ha and marks the weak one.
    let mut frames: Vec<(Spec, FrameGroup)> =
        vec![(frame("weakHa").filter("Ha"), FrameGroup::Lights)];
    frames.push((frame("dark1"), FrameGroup::Darks));
    for name in ["db1", "db2", "db3", "db4", "db5"] {
        frames.push((frame(name).filter("DB"), FrameGroup::Lights));
    }
    let mut inputs = FrameTableInputs::default();
    inputs
        .assessments
        .insert(url("weakHa"), marked_by(weak_signal(60)));
    let all = rows_with(&project(frames), &inputs);
    let weak = row_of(&all, "weakHa");
    assert_eq!(weak.reasons, [weak_signal(60)]);
    assert!(weak.is_marked());
    assert_eq!(weak.status, FrameStatus::Marked(vec![weak_signal(60)]));
    assert_eq!(weak.status.text(), "Signal 60 % below the median");
    assert_eq!(all.iter().filter(|row| row.is_marked()).count(), 1);
    // Calibration frames are not assessed.
    assert!(row_of(&all, "dark1").reasons.is_empty());
}

#[test]
fn a_kept_frame_shows_kept_instead_of_its_mark() {
    let (mut project, mut inputs) = six_lights();
    inputs
        .assessments
        .insert(url("l6"), marked_by(weak_signal(96)));
    project.set_kept(&set(&["l6"]), true);
    let all = rows_with(&project, &inputs);
    let row = row_of(&all, "l6");
    assert!(row.status == FrameStatus::Kept && row.reasons == [weak_signal(96)]);
    assert!(!row.is_marked() && row.is_kept);
    assert_eq!(row.status.text(), "Kept anyway");
    assert!(all.iter().all(|row| !row.is_marked()));
    // A kept frame without a mark is simply fine.
    assert_eq!(row_of(&all, "l1").status, FrameStatus::Ok);
    project.set_kept(&set(&["l1"]), true);
    assert_eq!(
        row_of(&rows_with(&project, &inputs), "l1").status,
        FrameStatus::Ok
    );
}

#[test]
fn keep_survives_a_new_measurement() {
    let (mut project, mut inputs) = six_lights();
    inputs
        .assessments
        .insert(url("l6"), marked_by(weak_signal(96)));
    project.set_kept(&set(&["l6"]), true);
    // The file was re-saved and measured again, now a little better and still weak.
    inputs
        .assessments
        .insert(url("l6"), marked_by(weak_signal(70)));
    let all = rows_with(&project, &inputs);
    let row = row_of(&all, "l6");
    assert!(row.status == FrameStatus::Kept && row.reasons == [weak_signal(70)]);
}

#[test]
fn exclude_all_marked_leaves_kept_and_excluded_frames_alone() {
    let (mut project, mut inputs) = six_lights();
    for name in ["weak1", "weak2", "weak3"] {
        project
            .session
            .restore(frame(name).session_frame(), FrameGroup::Lights);
        inputs.metrics.insert(url(name), typical());
        inputs
            .assessments
            .insert(url(name), marked_by(weak_signal(90)));
    }
    project.set_kept(&set(&["weak2"]), true);
    project.set_excluded(&set(&["weak3"]), true);
    let all = rows_with(&project, &inputs);
    assert_eq!(FrameTable::marked_to_exclude(&all), set(&["weak1"]));
}

#[test]
fn status_follows_the_order_missing_skipped_excluded_marked_kept_warning_ok() {
    let order = [
        FrameStatus::Missing,
        FrameStatus::Skipped("x".into()),
        FrameStatus::ExcludedBySession,
        FrameStatus::Excluded,
        FrameStatus::Unreadable("x".into()),
        FrameStatus::Marked(vec![TableMark::new(
            TableMetric::Stars,
            "only 0 % of the stars",
        )]),
        FrameStatus::Kept,
        FrameStatus::Warning("x".into()),
        FrameStatus::Ok,
        FrameStatus::Pending,
    ];
    assert_eq!(
        order.iter().map(FrameStatus::rank).collect::<Vec<_>>(),
        (0..10).collect::<Vec<_>>()
    );
}

#[test]
fn calibration_frames_are_ok_without_a_measurement_and_an_unmeasured_light_is_pending() {
    let all = rows(&sample());
    assert_eq!(row_of(&all, "d1").status, FrameStatus::Ok);
    assert_eq!(row_of(&all, "f1").status, FrameStatus::Ok);
    assert_eq!(row_of(&all, "l1").status, FrameStatus::Pending);
}

#[test]
fn the_metric_columns_write_their_numbers_with_a_decimal_point() {
    // The Swift test also checks the German decimal comma; the Rust core writes English only (SIDEREA-252).
    let mut inputs = FrameTableInputs::default();
    inputs
        .metrics
        .insert(url("l1"), measured(184, Some(2.4), 0.12, Some(1.123)));
    let all = rows_with(&sample(), &inputs);
    let row = row_of(&all, "l1");
    assert_eq!(row.fwhm_text(), "2.40");
    assert_eq!(row.background_text(), "0.120");
    assert_eq!(row.roundness_text(), "1.12");
}

#[test]
fn the_numbers_of_the_assessment_fill_the_new_columns() {
    let (project, mut inputs) = six_lights();
    inputs
        .metrics
        .insert(url("l1"), measured(200, Some(2.4), 0.05, Some(1.123)));
    inputs
        .metrics
        .insert(url("l2"), measured(200, Some(2.4), 0.05, None));
    inputs.assessments.insert(
        url("l1"),
        FrameTableAssessment {
            signal_ratio: Some(0.96),
            score: Some(0.75),
            ..FrameTableAssessment::default()
        },
    );
    let all = rows_with(&project, &inputs);
    let first = row_of(&all, "l1");
    assert!(
        first.roundness_text() == "1.12"
            && first.signal_text() == "96 %"
            && first.score_text() != "—"
    );
    assert_eq!(first.signal_ratio, Some(0.96));
    let second = row_of(&all, "l2");
    assert!(second.roundness_text() == "—" && second.signal_text() == "—");
    let unmeasured = rows(&project);
    let plain = row_of(&unmeasured, "l1");
    assert!(plain.roundness_text() == "—" && plain.score_text() == "—" && plain.score.is_none());
    assert_eq!(first.score, Some(0.75));
    assert_eq!(first.score_text(), "0.75");
}

#[test]
fn the_deviating_metric_is_named() {
    let (mut project, mut inputs) = six_lights();
    inputs
        .assessments
        .insert(url("l6"), marked_by(weak_signal(96)));
    project.set_kept(&set(&["l5"]), true);
    let all = rows_with(&project, &inputs);
    let row = row_of(&all, "l6");
    assert!(row.deviates(TableMetric::Signal) && !row.deviates(TableMetric::Fwhm));
    // A kept frame no longer stands out.
    inputs
        .assessments
        .insert(url("l5"), marked_by(weak_signal(96)));
    let kept_rows = rows_with(&project, &inputs);
    let kept = row_of(&kept_rows, "l5");
    assert!(kept.status == FrameStatus::Kept && !kept.deviates(TableMetric::Signal));
}

#[test]
fn rows_take_their_status_from_the_inputs() {
    let mut frames: Vec<(Spec, FrameGroup)> = Vec::new();
    for name in ["l1", "l2", "l3", "l4", "l5", "l6", "blur"] {
        frames.push((frame(name), FrameGroup::Lights));
    }
    let mut project = project(frames);
    let mut inputs = FrameTableInputs::default();
    for name in ["l1", "l2", "l3", "l4", "l5", "l6", "blur"] {
        inputs.metrics.insert(url(name), typical());
    }
    inputs.assessments.insert(
        url("blur"),
        marked_by(TableMark::new(
            TableMetric::Signal,
            "Signal 90 % below the median",
        )),
    );
    project.set_excluded(&set(&["l1"]), true);
    inputs.failures.insert(url("l5"), "Cannot read".into());
    inputs.skipped.insert(url("l2"), "no stars".into());
    inputs.warnings.insert(url("l3"), "Gain differs".into());
    inputs.warnings.insert(url("blur"), "Gain differs".into());
    let all = rows_with(&project, &inputs);
    let status = |name: &str| row_of(&all, name).status.clone();
    assert_eq!(status("l1"), FrameStatus::Excluded);
    assert_eq!(status("l2"), FrameStatus::Skipped("no stars".into()));
    assert_eq!(status("l3"), FrameStatus::Warning("Gain differs".into()));
    assert_eq!(status("l4"), FrameStatus::Ok);
    assert_eq!(status("l5"), FrameStatus::Unreadable("Cannot read".into()));
    assert!(matches!(status("blur"), FrameStatus::Marked(_)));
    // Measured, in line with its group and nothing else to say.
    assert_eq!(status("l6"), FrameStatus::Ok);
    let unmeasured = rows(&project);
    assert_eq!(row_of(&unmeasured, "l1").status, FrameStatus::Excluded);
    assert_eq!(row_of(&unmeasured, "l2").status, FrameStatus::Pending);
}

/// A frame that several things are true of shows the first that applies: missing, skipped, session excluded, excluded, unreadable,
/// marked, warning.
#[test]
fn a_frame_with_several_conditions_shows_the_first_that_applies() {
    let mut frames: Vec<(Spec, FrameGroup)> = Vec::new();
    for name in [
        "l1",
        "l2",
        "l3",
        "l4",
        "l5",
        "l6",
        "excludedOutlier",
        "skippedExcluded",
        "unreadableOutlier",
    ] {
        frames.push((frame(name), FrameGroup::Lights));
    }
    frames.push((
        frame("sessionExcluded").night(Some("2026-04-21T22:00:00")),
        FrameGroup::Lights,
    ));
    let mut project = project(frames);
    project
        .missing
        .push(MissingFrame::new(url("goneSkipped"), FrameGroup::Lights));
    project.set_excluded(
        &set(&["excludedOutlier", "skippedExcluded", "sessionExcluded"]),
        true,
    );
    project.set_session_excluded("night-2026-04-21", true);
    let outlier = || {
        marked_by(TableMark::new(
            TableMetric::Fwhm,
            "FWHM 100 % above the median",
        ))
    };
    let mut inputs = FrameTableInputs::default();
    for name in ["excludedOutlier", "unreadableOutlier"] {
        inputs.assessments.insert(url(name), outlier());
    }
    inputs
        .failures
        .insert(url("unreadableOutlier"), "Cannot read".into());
    inputs
        .skipped
        .insert(url("skippedExcluded"), "no stars".into());
    inputs.skipped.insert(url("goneSkipped"), "no stars".into());
    inputs
        .warnings
        .insert(url("excludedOutlier"), "Gain differs".into());
    inputs
        .warnings
        .insert(url("unreadableOutlier"), "Gain differs".into());
    let all = rows_with(&project, &inputs);
    let status = |name: &str| row_of(&all, name).status.clone();

    // The outlier mark and the warning do not outrank being left out.
    assert_eq!(status("excludedOutlier"), FrameStatus::Excluded);
    // A skipped frame says so even though the user also excluded it.
    assert_eq!(
        status("skippedExcluded"),
        FrameStatus::Skipped("no stars".into())
    );
    // Not readable outranks the outlier mark its (earlier) measurement earned.
    assert_eq!(
        status("unreadableOutlier"),
        FrameStatus::Unreadable("Cannot read".into())
    );
    // The session being out outranks the frame's own exclusion.
    assert_eq!(status("sessionExcluded"), FrameStatus::ExcludedBySession);
    // A file that is not found cannot have been skipped by a run.
    assert_eq!(status("goneSkipped"), FrameStatus::Missing);
}

#[test]
fn the_fit_check_messages_become_the_warning_status() {
    use stack_stacking::stacking_checks::{StackingWarning, WarningSeverity};
    let warnings = [
        StackingWarning::new(WarningSeverity::Warning, "Gain differs").with_frames(vec![url("l2")]),
        StackingWarning::new(WarningSeverity::Info, "Unsorted (1)").with_frames(vec![url("l3")]),
    ];
    let inputs = FrameTableInputs::with_warnings(&warnings);
    let mut metrics = inputs;
    for name in ["l1", "l2", "l3"] {
        metrics.metrics.insert(url(name), typical());
    }
    let all = rows_with(&sample(), &metrics);
    assert_eq!(
        row_of(&all, "l2").status,
        FrameStatus::Warning("Gain differs".into())
    );
    // Only warnings name a frame; an info line does not.
    assert_eq!(row_of(&all, "l3").status, FrameStatus::Ok);
}

#[test]
fn status_texts_and_ranks() {
    assert_eq!(FrameStatus::Excluded.text(), "Excluded");
    assert_eq!(FrameStatus::ExcludedBySession.text(), "Session excluded");
    assert_eq!(
        FrameStatus::Skipped("no stars".into()).text(),
        "Skipped: no stars"
    );
    assert_eq!(FrameStatus::Missing.text(), "File not found");
    assert_eq!(
        FrameStatus::Warning("Gain differs".into()).text(),
        "Gain differs"
    );
    let marked = FrameStatus::Marked(vec![
        TableMark::new(TableMetric::Stars, "only 11 % of the stars"),
        TableMark::new(
            TableMetric::Background,
            "sky 100 % brighter than the median",
        ),
    ]);
    assert_eq!(marked.text(), "only 11 % of the stars");
    assert_eq!(FrameStatus::Kept.text(), "Kept anyway");
    assert_eq!(FrameStatus::Ok.text(), "");
    assert!(FrameStatus::Missing.rank() < FrameStatus::Excluded.rank());
    assert!(FrameStatus::Excluded.rank() < marked.rank());
    assert!(marked.rank() < FrameStatus::Kept.rank());
    assert!(FrameStatus::Kept.rank() < FrameStatus::Ok.rank());
    assert!(FrameStatus::Ok.rank() < FrameStatus::Pending.rank());
}

#[test]
fn a_frame_of_an_excluded_session_is_out_as_well() {
    let mut project = sample();
    project.set_session_excluded("night-2026-04-21", true);
    let all = rows(&project);
    let row = row_of(&all, "l3");
    assert!(row.is_in_excluded_session);
    assert!(row.is_excluded_from_stack());
    assert_eq!(row.status, FrameStatus::ExcludedBySession);
}

#[test]
fn the_reference_role_and_the_tile_come_from_the_inputs() {
    let mut inputs = FrameTableInputs {
        reference: Some((
            url("l1"),
            stack_stacking::frame_table::ReferenceRole::Manual,
        )),
        ..FrameTableInputs::default()
    };
    inputs.tiles.insert(
        url("l2"),
        stack_stacking::frame_table::FrameTile {
            id: "tile-1".into(),
            title: "Tile 1".into(),
            is_manual: true,
        },
    );
    let all = rows_with(&sample(), &inputs);
    assert_eq!(
        row_of(&all, "l1").reference_role,
        Some(stack_stacking::frame_table::ReferenceRole::Manual)
    );
    assert_eq!(row_of(&all, "l2").reference_role, None);
    assert_eq!(
        row_of(&all, "l2")
            .tile
            .as_ref()
            .map(|tile| tile.title.as_str()),
        Some("Tile 1")
    );
}

#[test]
fn a_camera_raw_time_is_read_as_the_cameras_clock() {
    let mut project = FrameProject::new("Raw");
    project.session.restore(
        SessionFrame::new(
            "/frames/IMG_0001.cr2",
            FrameInfo {
                width: 100,
                height: 80,
                channel_count: 1,
                metadata: ImageMetadata {
                    date_obs: Some("2026-04-20T22:00:00".into()),
                    ..ImageMetadata::default()
                },
            },
        ),
        FrameGroup::Lights,
    );
    let all = rows(&project);
    assert_eq!(all[0].capture_time.as_deref(), Some("22:00 †"));
    assert_eq!(
        all[0].capture_time_label().as_deref(),
        Some("22:00, camera clock")
    );
    assert_eq!(all[0].capture_date.as_deref(), Some("20 Apr 2026"));
}

// MARK: Filter

#[test]
fn no_selection_shows_everything() {
    let filter = FrameTableFilter::new();
    assert!(!filter.is_active());
    assert_eq!(FrameTable::filtered(&rows(&sample()), &filter).len(), 6);
}

#[test]
fn a_session_shows_its_frames_in_every_group() {
    let mut filter = FrameTableFilter::new();
    filter.select_scope(CaptureScope::session("night-2026-04-20"), false);
    assert!(filter.is_active());
    assert_eq!(
        name_set(&FrameTable::filtered(&rows(&sample()), &filter)),
        strings(&["l1", "l2", "f1"])
    );
}

#[test]
fn all_sessions_is_a_scope_of_its_own() {
    let mut filter = FrameTableFilter::new();
    filter.select_scope(CaptureScope::all(), false);
    assert_eq!(
        names(&FrameTable::filtered(&rows(&sample()), &filter)),
        ["d1"]
    );
}

#[test]
fn session_and_group_combine() {
    let mut filter = FrameTableFilter::new();
    filter.select_scope(CaptureScope::session("night-2026-04-20"), false);
    filter.select_group(FrameGroup::Lights, false);
    assert_eq!(
        name_set(&FrameTable::filtered(&rows(&sample()), &filter)),
        strings(&["l1", "l2"])
    );
}

#[test]
fn extending_adds_and_removes_and_a_plain_click_on_the_only_one_goes_back_to_all() {
    let mut filter = FrameTableFilter::new();
    filter.select_group(FrameGroup::Lights, false);
    filter.select_group(FrameGroup::Flats, true);
    assert_eq!(
        filter.groups,
        [FrameGroup::Lights, FrameGroup::Flats]
            .into_iter()
            .collect()
    );
    filter.select_group(FrameGroup::Lights, true);
    assert_eq!(filter.groups, [FrameGroup::Flats].into_iter().collect());
    filter.select_group(FrameGroup::Darks, false);
    assert_eq!(filter.groups, [FrameGroup::Darks].into_iter().collect());
    filter.select_group(FrameGroup::Darks, false);
    assert!(filter.groups.is_empty());

    filter.select_scope(CaptureScope::all(), false);
    filter.select_scope(CaptureScope::all(), false);
    assert!(filter.scopes.is_empty());
}

#[test]
fn only_limits_to_the_given_frames_and_is_active() {
    let mut filter = FrameTableFilter::new();
    filter.only = Some(set(&["l1", "d1"]));
    assert!(filter.is_active());
    assert_eq!(
        name_set(&FrameTable::filtered(&rows(&sample()), &filter)),
        strings(&["l1", "d1"])
    );
}

#[test]
fn a_click_in_the_sidebar_ends_the_review_of_selected_frames() {
    let mut filter = FrameTableFilter::new();
    filter.only = Some(set(&["l1", "d1"]));
    filter.select_group(FrameGroup::Lights, false);
    assert_eq!(filter.only, None);
    // All the lights are shown, not just the reviewed one.
    assert_eq!(
        name_set(&FrameTable::filtered(&rows(&sample()), &filter)),
        strings(&["l1", "l2", "l3", "gone"])
    );

    let mut filter = FrameTableFilter::new();
    filter.only = Some(set(&["l1"]));
    filter.select_scope(CaptureScope::all(), true);
    assert_eq!(filter.only, None);
    assert_eq!(filter.scopes, [CaptureScope::all()].into_iter().collect());
}

#[test]
fn filtering_keeps_the_marks_computed_over_the_whole_group() {
    let mut frames: Vec<(Spec, FrameGroup)> = Vec::new();
    for name in ["l1", "l2", "l3", "l4", "l5", "l6", "blur"] {
        frames.push((frame(name), FrameGroup::Lights));
    }
    let mut inputs = FrameTableInputs::default();
    inputs.assessments.insert(
        url("blur"),
        marked_by(TableMark::new(
            TableMetric::Fwhm,
            "FWHM 100 % above the median",
        )),
    );
    let mut filter = FrameTableFilter::new();
    filter.only = Some(set(&["blur"]));
    let visible = FrameTable::filtered(&rows_with(&project(frames), &inputs), &filter);
    assert_eq!(visible.len(), 1);
    assert!(visible[0].is_marked());
}

#[test]
fn a_tile_in_the_filter_shows_only_the_lights_in_it() {
    let mut inputs = FrameTableInputs::default();
    inputs.tiles.insert(
        url("l1"),
        stack_stacking::frame_table::FrameTile {
            id: "t1".into(),
            title: "Tile 1".into(),
            is_manual: false,
        },
    );
    let mut filter = FrameTableFilter::new();
    filter.select_tile("t1", false);
    assert_eq!(
        names(&FrameTable::filtered(
            &rows_with(&sample(), &inputs),
            &filter
        )),
        ["l1"]
    );
}

// MARK: Sort

fn sorted_names(
    sort: Option<FrameSort>,
    project: &FrameProject,
    inputs: &FrameTableInputs,
) -> Vec<String> {
    names(&FrameTable::sorted(&rows_with(project, inputs), sort))
}

fn plain(sort: Option<FrameSort>, project: &FrameProject) -> Vec<String> {
    sorted_names(sort, project, &FrameTableInputs::default())
}

#[test]
fn no_sort_keeps_the_natural_order() {
    assert_eq!(plain(None, &sample()), names(&rows(&sample())));
}

#[test]
fn sorts_by_file_name_naturally_and_descending() {
    let project = project(vec![
        (frame("a10"), FrameGroup::Lights),
        (frame("a2"), FrameGroup::Lights),
        (frame("a1"), FrameGroup::Lights),
    ]);
    assert_eq!(
        plain(Some(FrameSort::new(FrameSortKey::Name)), &project),
        ["a1", "a2", "a10"]
    );
    assert_eq!(
        plain(Some(FrameSort::descending(FrameSortKey::Name)), &project),
        ["a10", "a2", "a1"]
    );
}

#[test]
fn sorts_by_exposure_with_unknown_values_last_in_both_directions() {
    let project = project(vec![
        (frame("long").exposure(Some(300.0)), FrameGroup::Lights),
        (frame("none").exposure(None), FrameGroup::Lights),
        (frame("short").exposure(Some(30.0)), FrameGroup::Lights),
    ]);
    assert_eq!(
        plain(Some(FrameSort::new(FrameSortKey::Exposure)), &project),
        ["short", "long", "none"]
    );
    assert_eq!(
        plain(
            Some(FrameSort::descending(FrameSortKey::Exposure)),
            &project
        ),
        ["long", "short", "none"]
    );
}

#[test]
fn sorts_by_fwhm_and_puts_unmeasured_frames_last() {
    let project = project(vec![
        (frame("a"), FrameGroup::Lights),
        (frame("b"), FrameGroup::Lights),
        (frame("c"), FrameGroup::Lights),
    ]);
    let mut inputs = FrameTableInputs::default();
    inputs
        .metrics
        .insert(url("a"), measured(200, Some(3.0), 0.05, None));
    inputs
        .metrics
        .insert(url("c"), measured(200, Some(2.0), 0.05, None));
    assert_eq!(
        sorted_names(Some(FrameSort::new(FrameSortKey::Fwhm)), &project, &inputs),
        ["c", "a", "b"]
    );
    assert_eq!(
        sorted_names(
            Some(FrameSort::descending(FrameSortKey::Fwhm)),
            &project,
            &inputs
        ),
        ["a", "c", "b"]
    );
}

#[test]
fn sorts_by_roundness_signal_and_score_with_unmeasured_last() {
    let project = project(
        ["l1", "l2", "l3", "l4"]
            .into_iter()
            .map(|name| (frame(name), FrameGroup::Lights))
            .collect(),
    );
    let mut inputs = FrameTableInputs::default();
    inputs
        .metrics
        .insert(url("l1"), measured(200, Some(2.4), 0.05, Some(1.2)));
    inputs
        .metrics
        .insert(url("l2"), measured(200, Some(2.4), 0.05, Some(1.05)));
    inputs
        .metrics
        .insert(url("l3"), measured(200, Some(2.4), 0.05, None));
    for (name, signal, score) in [("l1", 0.8, 0.9), ("l2", 1.2, 0.3)] {
        inputs.assessments.insert(
            url(name),
            FrameTableAssessment {
                signal_ratio: Some(signal),
                score: Some(score),
                ..FrameTableAssessment::default()
            },
        );
    }
    // l4 is not measured at all; l3 has neither roundness nor signal.
    let by = |sort: FrameSort| sorted_names(Some(sort), &project, &inputs);
    assert_eq!(
        by(FrameSort::new(FrameSortKey::Roundness)),
        ["l2", "l1", "l3", "l4"]
    );
    assert_eq!(
        by(FrameSort::descending(FrameSortKey::Roundness)),
        ["l1", "l2", "l3", "l4"]
    );
    assert_eq!(
        by(FrameSort::new(FrameSortKey::Signal)),
        ["l1", "l2", "l3", "l4"]
    );
    assert_eq!(
        by(FrameSort::descending(FrameSortKey::Signal)),
        ["l2", "l1", "l3", "l4"]
    );
    assert_eq!(
        by(FrameSort::new(FrameSortKey::Score)),
        ["l2", "l1", "l3", "l4"]
    );
}

#[test]
fn sorts_by_aligned_stars_and_puts_frames_without_alignment_last() {
    let project = project(vec![
        (frame("a"), FrameGroup::Lights),
        (frame("b"), FrameGroup::Lights),
        (frame("c"), FrameGroup::Lights),
    ]);
    let mut inputs = FrameTableInputs::default();
    inputs.aligned_stars.insert(url("a"), 50);
    inputs.aligned_stars.insert(url("c"), 90);
    assert_eq!(
        sorted_names(
            Some(FrameSort::new(FrameSortKey::AlignedStars)),
            &project,
            &inputs
        ),
        ["a", "c", "b"]
    );
    assert_eq!(
        sorted_names(
            Some(FrameSort::descending(FrameSortKey::AlignedStars)),
            &project,
            &inputs
        ),
        ["c", "a", "b"]
    );
}

#[test]
fn sorts_by_status_worst_first_when_ascending() {
    let mut marked = project(
        ["l1", "l2", "l3", "l4", "l5"]
            .into_iter()
            .map(|name| (frame(name), FrameGroup::Lights))
            .collect(),
    );
    marked.set_excluded(&set(&["l2"]), true);
    let mut inputs = FrameTableInputs::default();
    inputs.skipped.insert(url("l4"), "x".into());
    // skipped (l4) before excluded (l2) before the rest, which keep their natural order.
    assert_eq!(
        sorted_names(Some(FrameSort::new(FrameSortKey::Status)), &marked, &inputs),
        ["l4", "l2", "l1", "l3", "l5"]
    );
}

#[test]
fn sorts_by_group_session_and_capture_time() {
    assert_eq!(
        plain(Some(FrameSort::descending(FrameSortKey::Group)), &sample())[0],
        "f1"
    );
    let project = project(vec![
        (
            frame("late").night(Some("2026-04-20T23:00:00")),
            FrameGroup::Lights,
        ),
        (
            frame("early").night(Some("2026-04-20T21:00:00")),
            FrameGroup::Lights,
        ),
        (frame("nodate").night(None), FrameGroup::Lights),
    ]);
    assert_eq!(
        plain(Some(FrameSort::new(FrameSortKey::Captured)), &project),
        ["early", "late", "nodate"]
    );
    assert_eq!(
        plain(
            Some(FrameSort::descending(FrameSortKey::Captured)),
            &project
        ),
        ["late", "early", "nodate"]
    );
    assert_eq!(
        plain(Some(FrameSort::new(FrameSortKey::Session)), &project),
        ["early", "late", "nodate"]
    );
}

#[test]
fn precedes_is_a_strict_order_on_ties() {
    let all = rows(&project(vec![
        (frame("a"), FrameGroup::Lights),
        (frame("b"), FrameGroup::Lights),
    ]));
    let sort = FrameSort::new(FrameSortKey::Exposure);
    assert!(!FrameTable::precedes(&all[0], &all[0], sort));
    assert_ne!(
        FrameTable::precedes(&all[0], &all[1], sort),
        FrameTable::precedes(&all[1], &all[0], sort)
    );
}

// MARK: Summary

#[test]
fn counts_frames_sessions_marked_and_excluded() {
    let mut frames: Vec<(Spec, FrameGroup)> = Vec::new();
    for index in 1..=6 {
        let night = if index % 2 == 0 {
            "2026-04-20T22:00:00"
        } else {
            "2026-04-21T22:00:00"
        };
        frames.push((
            frame(&format!("l{index}")).night(Some(night)),
            FrameGroup::Lights,
        ));
    }
    frames.push((frame("blur"), FrameGroup::Lights));
    let mut project = project(frames);
    project.set_excluded(&set(&["l1"]), true);
    let mut inputs = FrameTableInputs::default();
    inputs.assessments.insert(
        url("blur"),
        marked_by(TableMark::new(
            TableMetric::Fwhm,
            "FWHM 100 % above the median",
        )),
    );
    let summary = FrameTable::summary_of(&rows_with(&project, &inputs));
    assert_eq!(
        summary,
        FrameTableSummary {
            frames: 7,
            sessions: 2,
            marked: 1,
            excluded: 1
        }
    );
    assert_eq!(
        summary.text(),
        "7 frames · 2 sessions · 1 marked · 1 excluded"
    );
}

#[test]
fn singular_and_zero_forms() {
    let summary = FrameTable::summary_of(&rows(&project(vec![(frame("a"), FrameGroup::Lights)])));
    assert_eq!(
        summary.text(),
        "1 frame · 1 session · 0 marked · 0 excluded"
    );
}

#[test]
fn frames_of_all_sessions_are_no_session() {
    let summary = FrameTable::summary_of(&rows(&project(vec![(frame("d"), FrameGroup::Darks)])));
    assert_eq!(summary.sessions, 0);
}

// MARK: Step

fn rows_of(list: &[&str], excluded: &[&str]) -> Vec<FrameTableRow> {
    let mut project = project(
        list.iter()
            .map(|name| (frame(name), FrameGroup::Lights))
            .collect(),
    );
    project.set_excluded(&set(excluded), true);
    FrameTable::sorted(&rows(&project), Some(FrameSort::new(FrameSortKey::Name)))
}

fn step(current: Option<&str>, delta: i64, list: &[FrameTableRow], skip: bool) -> Option<PathBuf> {
    let current = current.map(url);
    FrameTable::step(current.as_deref(), delta, list, skip)
}

#[test]
fn steps_forward_and_back_and_wraps() {
    let list = rows_of(&["a", "b", "c"], &[]);
    assert_eq!(step(Some("a"), 1, &list, false), Some(url("b")));
    assert_eq!(step(Some("c"), 1, &list, false), Some(url("a")));
    assert_eq!(step(Some("a"), -1, &list, false), Some(url("c")));
}

#[test]
fn skips_excluded_frames_on_request() {
    let list = rows_of(&["a", "b", "c", "d"], &["b", "c"]);
    assert_eq!(step(Some("a"), 1, &list, true), Some(url("d")));
    assert_eq!(step(Some("a"), 1, &list, false), Some(url("b")));
}

#[test]
fn without_a_current_frame_it_starts_at_the_ends() {
    let list = rows_of(&["a", "b", "c"], &[]);
    assert_eq!(step(None, 1, &list, false), Some(url("a")));
    assert_eq!(step(None, -1, &list, false), Some(url("c")));
    assert_eq!(step(Some("zzz"), 1, &list, false), Some(url("a")));
    assert_eq!(step(None, 1, &[], false), None);
}

#[test]
fn review_step_wraps_around_and_skips_excluded_frames() {
    // Swift: `FrameReviewTests.stepWrapsAroundAndSkipsExcludedFrames` (the rest of that suite is SIDEREA-254's).
    let none = BTreeSet::new();
    assert_eq!(review_step(4, 1, 5, &none), 0);
    assert_eq!(review_step(0, -1, 5, &none), 4);
    assert_eq!(review_step(0, 1, 5, &BTreeSet::from([1, 2])), 3);
    assert_eq!(review_step(3, -1, 5, &BTreeSet::from([1, 2])), 0);
    // Everything else excluded: it stays where it is.
    assert_eq!(review_step(2, 1, 3, &BTreeSet::from([0, 1])), 2);
    assert_eq!(review_step(0, 1, 0, &none), 0);
}

// MARK: Sidebar

fn sidebar_titles(sidebar: &FrameSidebar) -> Vec<&str> {
    sidebar
        .sessions
        .iter()
        .map(|entry| entry.title.as_str())
        .collect()
}

#[test]
fn lists_sessions_with_counts_and_all_sessions_last() {
    let sidebar = FrameTable::sidebar_of(&sample());
    assert_eq!(
        sidebar_titles(&sidebar),
        ["20 Apr 2026", "21 Apr 2026", "No Date", "All Sessions"]
    );
    // night 20: l1, l2, f1; night 21: l3; the missing frame has no readable date; the dark belongs to every session.
    assert_eq!(
        sidebar
            .sessions
            .iter()
            .map(|entry| entry.count)
            .collect::<Vec<_>>(),
        [3, 1, 1, 1]
    );
}

#[test]
fn a_missing_frame_without_assignment_follows_its_group_and_counts() {
    let sidebar = FrameTable::sidebar_of(&sample());
    assert_eq!(
        sidebar
            .groups
            .iter()
            .map(|entry| entry.group)
            .collect::<Vec<_>>(),
        [
            FrameGroup::Lights,
            FrameGroup::Darks,
            FrameGroup::Flats,
            FrameGroup::Bias
        ]
    );
    // Lights: l1 l2 l3 + the missing one.
    assert_eq!(
        sidebar
            .groups
            .iter()
            .map(|entry| entry.count)
            .collect::<Vec<_>>(),
        [4, 1, 1, 0]
    );
}

#[test]
fn empty_sessions_made_by_hand_are_listed_and_unsorted_only_when_it_holds_frames() {
    let mut project = sample();
    project.add_session("Trip", Some("manual-trip".to_string()));
    let mut sidebar = FrameTable::sidebar_of(&project);
    assert!(
        sidebar
            .sessions
            .iter()
            .any(|entry| entry.title == "Trip" && entry.count == 0)
    );
    assert!(
        !sidebar
            .groups
            .iter()
            .any(|entry| entry.group == FrameGroup::Unsorted)
    );
    project
        .session
        .restore(frame("u1").session_frame(), FrameGroup::Unsorted);
    sidebar = FrameTable::sidebar_of(&project);
    assert_eq!(
        sidebar.groups.last().map(|entry| entry.group),
        Some(FrameGroup::Unsorted)
    );
}

#[test]
fn an_excluded_session_is_marked() {
    let mut project = sample();
    project.set_session_excluded("night-2026-04-21", true);
    let sidebar = FrameTable::sidebar_of(&project);
    let excluded = |title: &str| {
        sidebar
            .sessions
            .iter()
            .find(|entry| entry.title == title)
            .map(|entry| entry.is_excluded)
    };
    assert_eq!(excluded("21 Apr 2026"), Some(true));
    assert_eq!(excluded("20 Apr 2026"), Some(false));
}
