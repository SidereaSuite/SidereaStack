//! Swift: `NightChartTests`, `NightChartAudioGraphTests`, `AnalysisCompleteTests`, `NightChartLimitTests` and `NightChartAxisTests`
//! (SIDEREA-254). The points of the Analyze step's night chart, the limit line, the audio graph and the time axis. Texts are English.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::frame_table::FrameTableRow;
use stack_stacking::night_chart::{LabelAlignment, LimitStep, NightChart};
use stack_stacking::time::Zone;
use stack_stacking::{
    AnalysisMetric, CaptureScope, FrameGroup, FrameInfo, FrameMetrics, FrameProject, FrameTable,
    FrameTableInputs, MissingFrame, SessionFrame,
};

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn frame_with(
    path: PathBuf,
    date_obs: Option<&str>,
    filter: Option<&str>,
    exposure: Option<f64>,
) -> SessionFrame {
    SessionFrame::new(
        path,
        FrameInfo {
            width: 100,
            height: 80,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: exposure,
                filter: filter.map(str::to_string),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

fn frame(name: &str, date_obs: Option<&str>) -> SessionFrame {
    frame_with(url(name), date_obs, Some("CL"), Some(180.0))
}

fn project(frames: Vec<(SessionFrame, FrameGroup)>) -> FrameProject {
    let mut project = FrameProject::new("Chart");
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
    project
}

fn measured() -> FrameMetrics {
    FrameMetrics {
        stars: 200,
        fwhm: Some(2.4),
        background: 0.05,
        roundness: Some(1.1),
        signal: Some(100.0),
    }
}

fn measured_with(
    stars: usize,
    fwhm: Option<f64>,
    signal: Option<f64>,
    background: f64,
) -> FrameMetrics {
    FrameMetrics {
        stars,
        fwhm,
        background,
        roundness: Some(1.1),
        signal,
    }
}

fn stars_of(stars: usize) -> FrameMetrics {
    measured_with(stars, Some(2.4), Some(100.0), 0.05)
}

fn fwhm_of(fwhm: f64) -> FrameMetrics {
    measured_with(200, Some(fwhm), Some(100.0), 0.05)
}

fn rows_of(
    project: &FrameProject,
    metrics: &BTreeMap<PathBuf, FrameMetrics>,
) -> Vec<FrameTableRow> {
    let inputs = FrameTableInputs::default().with_analysis(project, metrics);
    FrameTable::rows_of(project, &inputs)
}

fn chart(
    project: &FrameProject,
    metrics: &BTreeMap<PathBuf, FrameMetrics>,
    metric: AnalysisMetric,
) -> NightChart {
    NightChart::make(&rows_of(project, metrics), metric)
}

/// Lights l1, l2, ... at the given DATE-OBS values, all measured alike.
fn lights(times: &[Option<&str>]) -> (FrameProject, BTreeMap<PathBuf, FrameMetrics>) {
    let named: Vec<(String, Option<&str>)> = times
        .iter()
        .enumerate()
        .map(|(index, time)| (format!("l{}", index + 1), *time))
        .collect();
    (
        project(
            named
                .iter()
                .map(|(name, time)| (frame(name, *time), FrameGroup::Lights))
                .collect(),
        ),
        named
            .iter()
            .map(|(name, _)| (url(name), measured()))
            .collect(),
    )
}

fn at(times: &[&'static str]) -> Vec<Option<&'static str>> {
    times.iter().map(|time| Some(*time)).collect()
}

fn set(names: &[&str]) -> BTreeSet<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn xs(chart: &NightChart) -> Vec<f64> {
    chart.points.iter().map(|point| point.x).collect()
}

// MARK: - NightChartTests

#[test]
fn within_a_night_x_is_the_time_since_its_first_frame() {
    let (project, metrics) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T22:05:00",
        "2026-10-05T22:20:00",
    ]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(xs(&result), [0.0, 300.0, 1200.0]);
    assert_eq!(result.segments.len(), 1);
    assert!(result.segments[0].start == 0.0 && result.segments[0].end == 1200.0);
    assert_eq!(result.undated, 0);
}

#[test]
fn nights_follow_each_other_with_a_gap() {
    let (project, metrics) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T23:00:00",
        "2026-10-06T22:00:00",
        "2026-10-06T23:00:00",
    ]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(result.segments.len(), 2);
    let (first, second) = (&result.segments[0], &result.segments[1]);
    assert!(first.start == 0.0 && first.end == 3600.0);
    // Two spans of an hour: the gap is 10 % of 7200 s, but never less than 600 s.
    assert_eq!(second.start - first.end, 720.0);
    assert_eq!(second.end - second.start, 3600.0);
    assert_eq!(xs(&result), [0.0, 3600.0, 4320.0, 7920.0]);
}

#[test]
fn the_gap_has_a_minimum_of_ten_minutes() {
    let (project, metrics) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T22:05:00",
        "2026-10-06T22:00:00",
        "2026-10-06T22:05:00",
    ]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(result.segments[1].start - result.segments[0].end, 600.0);
}

#[test]
fn nights_weeks_apart_are_not_squeezed_into_dots() {
    // Three weeks lie between the nights; on the axis they are one gap of 10 % and each night keeps its full span.
    let (project, metrics) = lights(&at(&[
        "2026-10-05T21:00:00",
        "2026-10-06T01:00:00",
        "2026-10-27T21:00:00",
        "2026-10-28T01:00:00",
    ]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    let (first, second) = (&result.segments[0], &result.segments[1]);
    assert!(first.end - first.start == 4.0 * 3600.0 && second.end - second.start == 4.0 * 3600.0);
    assert_eq!(second.start - first.end, 0.1 * 8.0 * 3600.0);
    assert_eq!(result.points.last().map(|point| point.x), Some(second.end));
}

#[test]
fn sessions_stand_in_the_order_of_the_session_list() {
    // Added in reverse, the earlier night still comes first; the segments carry the sessions' titles.
    let (project, metrics) = lights(&at(&["2026-10-06T22:00:00", "2026-10-05T22:00:00"]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    let titles: Vec<&str> = result
        .segments
        .iter()
        .map(|segment| segment.title.as_str())
        .collect();
    assert_eq!(titles, ["5 Oct 2026", "6 Oct 2026"]);
    let urls: Vec<&PathBuf> = result.points.iter().map(|point| &point.url).collect();
    assert_eq!(urls, [&url("l2"), &url("l1")]);
    assert!(result.points[0].x < result.points[1].x);
}

#[test]
fn frames_without_a_time_are_left_out_and_counted() {
    let (project, metrics) = lights(&[
        Some("2026-10-05T22:00:00"),
        None,
        Some("2026-10-05T22:05:00"),
    ]);
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(result.points.len(), 2);
    assert!(!result.points.iter().any(|point| point.url == url("l2")));
    assert_eq!(result.undated, 1);
}

#[test]
fn a_light_without_any_measurement_is_not_counted_as_undated() {
    let (mut project, mut metrics) = lights(&[Some("2026-10-05T22:00:00"), None]);
    metrics.remove(&url("l2"));
    project
        .session
        .restore(frame("l3", None), FrameGroup::Lights);
    assert_eq!(chart(&project, &metrics, AnalysisMetric::Stars).undated, 0);
}

#[test]
fn nothing_dated_gives_an_empty_chart() {
    let (project, metrics) = lights(&[None, None]);
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert!(result.points.is_empty() && result.segments.is_empty() && result.undated == 2);
}

#[test]
fn a_single_frame_gets_a_segment_of_positive_width() {
    let (project, metrics) = lights(&at(&["2026-10-05T22:00:00"]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(xs(&result), [0.0]);
    assert_eq!(result.segments.len(), 1);
    assert!(result.segments[0].start == 0.0 && result.segments[0].end == 600.0);
}

#[test]
fn frames_at_the_same_time_share_one_x() {
    let (project, metrics) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T22:00:00",
        "2026-10-06T22:00:00",
    ]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(result.points[0].x, result.points[1].x);
    assert!(
        result
            .segments
            .iter()
            .all(|segment| segment.end > segment.start)
    );
    assert!(result.segments[1].start > result.segments[0].end);
}

#[test]
fn the_series_title_does_not_depend_on_the_order_of_the_rows() {
    let project = project(vec![
        (
            frame_with(
                url("a1"),
                Some("2026-10-05T22:00:00"),
                Some("db"),
                Some(300.0),
            ),
            FrameGroup::Lights,
        ),
        (
            frame_with(
                url("a2"),
                Some("2026-10-05T22:05:00"),
                Some("DB"),
                Some(300.0),
            ),
            FrameGroup::Lights,
        ),
    ]);
    let metrics: BTreeMap<PathBuf, FrameMetrics> = ["a1", "a2"]
        .iter()
        .map(|name| (url(name), measured()))
        .collect();
    let mut rows = rows_of(&project, &metrics);
    let series = |rows: &[FrameTableRow]| -> Vec<String> {
        NightChart::make(rows, AnalysisMetric::Stars)
            .points
            .into_iter()
            .map(|point| point.series)
            .collect()
    };
    let forward = series(&rows);
    rows.reverse();
    let backward = series(&rows);
    assert_eq!(forward, ["db · 300 s", "db · 300 s"]);
    assert_eq!(backward, forward);
}

#[test]
fn one_session_over_several_nights_compresses_the_long_gap() {
    let (mut project, metrics) = lights(&at(&[
        "2026-10-05T21:00:00",
        "2026-10-06T01:00:00",
        "2026-10-26T21:00:00",
        "2026-10-27T01:00:00",
    ]));
    // Merged into one session by hand: three weeks lie between its nights.
    let id = project.new_session("Trip").expect("a session");
    project.assign(&set(&["l1", "l2", "l3", "l4"]), &CaptureScope::session(id));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(result.segments.len(), 1);
    let gap = 0.1 * 8.0 * 3600.0;
    let expected = [0.0, 4.0 * 3600.0, 4.0 * 3600.0 + gap, 8.0 * 3600.0 + gap];
    assert_eq!(xs(&result), expected);
    assert_eq!(result.segments[0].end, 8.0 * 3600.0 + gap);
}

#[test]
fn points_of_a_session_come_in_capture_order_whatever_the_order_of_the_rows() {
    let (project, metrics) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T22:05:00",
        "2026-10-05T22:10:00",
    ]));
    let mut rows = rows_of(&project, &metrics);
    rows.reverse();
    let result = NightChart::make(&rows, AnalysisMetric::Stars);
    let urls: Vec<&PathBuf> = result.points.iter().map(|point| &point.url).collect();
    assert_eq!(urls, [&url("l1"), &url("l2"), &url("l3")]);
    assert_eq!(xs(&result), [0.0, 300.0, 600.0]);
    assert_eq!(result.segments[0].start_time, result.points[0].time);
}

#[test]
fn a_segment_knows_when_its_session_began() {
    let (project, metrics) = lights(&at(&["2026-10-06T22:05:00", "2026-10-05T22:00:00"]));
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    let starts: Vec<i64> = result
        .segments
        .iter()
        .map(|segment| segment.start_time)
        .collect();
    let times: Vec<i64> = result.points.iter().map(|point| point.time).collect();
    assert_eq!(starts, times);
    assert!(result.segments[0].start_time < result.segments[1].start_time);
}

#[test]
fn a_light_in_an_excluded_session_is_excluded_in_the_point() {
    let (mut project, metrics) = lights(&at(&["2026-10-05T22:00:00", "2026-10-06T22:00:00"]));
    project.set_session_excluded("night-2026-10-06", true);
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    let point = |name: &str| {
        result
            .points
            .iter()
            .find(|point| point.url == url(name))
            .expect("a point")
    };
    assert!(point("l2").is_excluded);
    assert!(!point("l1").is_excluded);
}

#[test]
fn signal_is_plotted_relative_to_the_median() {
    let times = vec![Some("2026-10-05T22:00:00"); 5];
    let (project, mut metrics) = lights(&times);
    metrics.insert(url("l5"), measured_with(200, Some(2.4), Some(50.0), 0.05));
    let all = rows_of(&project, &metrics);
    let result = NightChart::make(&all, AnalysisMetric::Signal);
    let point = result
        .points
        .iter()
        .find(|point| point.url == url("l5"))
        .expect("a point");
    assert_eq!(point.value, 0.5);
    assert_eq!(
        Some(point.value),
        all.iter()
            .find(|row| row.url == url("l5"))
            .and_then(|row| row.signal_ratio)
    );
    assert!(
        result
            .points
            .iter()
            .filter(|point| point.url != url("l5"))
            .all(|point| point.value == 1.0)
    );
}

#[test]
fn other_metrics_are_plotted_as_measured() {
    let (project, mut metrics) = lights(&at(&["2026-10-05T22:00:00", "2026-10-05T22:05:00"]));
    metrics.insert(
        url("l1"),
        FrameMetrics {
            stars: 321,
            fwhm: Some(3.1),
            background: 0.12,
            roundness: Some(1.25),
            signal: Some(10.0),
        },
    );
    let value = |metric: AnalysisMetric| {
        chart(&project, &metrics, metric)
            .points
            .iter()
            .find(|point| point.url == url("l1"))
            .expect("a point")
            .value
    };
    assert_eq!(value(AnalysisMetric::Stars), 321.0);
    assert_eq!(value(AnalysisMetric::Fwhm), 3.1);
    assert_eq!(value(AnalysisMetric::Roundness), 1.25);
    assert_eq!(value(AnalysisMetric::Background), 0.12);
}

#[test]
fn only_lights_with_the_metric_are_plotted() {
    let (mut project, mut metrics) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T22:05:00",
        "2026-10-05T22:10:00",
    ]));
    metrics.insert(url("l2"), measured_with(200, None, Some(100.0), 0.05));
    metrics.remove(&url("l3"));
    // A dark with a measurement and a missing light never show.
    project
        .session
        .restore(frame("d1", Some("2026-10-05T22:15:00")), FrameGroup::Darks);
    metrics.insert(url("d1"), measured());
    project
        .missing
        .push(MissingFrame::new(url("gone"), FrameGroup::Lights));
    let urls_of = |metric: AnalysisMetric| -> Vec<PathBuf> {
        chart(&project, &metrics, metric)
            .points
            .into_iter()
            .map(|point| point.url)
            .collect()
    };
    assert_eq!(urls_of(AnalysisMetric::Fwhm), [url("l1")]);
    assert_eq!(urls_of(AnalysisMetric::Stars), [url("l1"), url("l2")]);
    assert_eq!(chart(&project, &metrics, AnalysisMetric::Stars).undated, 0);
}

#[test]
fn measured_lights_without_a_value_are_counted_as_unvalued() {
    let (project, mut metrics) = lights(&[
        Some("2026-10-05T22:00:00"),
        Some("2026-10-05T22:05:00"),
        Some("2026-10-05T22:10:00"),
        None,
    ]);
    metrics.insert(url("l2"), measured_with(200, None, Some(100.0), 0.05));
    // Neither dated nor valued: counted as unvalued, not as undated.
    metrics.insert(url("l4"), measured_with(200, None, Some(100.0), 0.05));
    // Not measured at all: in neither count.
    metrics.remove(&url("l3"));
    let fwhm = chart(&project, &metrics, AnalysisMetric::Fwhm);
    assert_eq!(fwhm.unvalued, 2);
    assert_eq!(fwhm.undated, 0);
    let urls: Vec<&PathBuf> = fwhm.points.iter().map(|point| &point.url).collect();
    assert_eq!(urls, [&url("l1")]);
    let stars = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(stars.unvalued, 0);
    assert_eq!(stars.undated, 1);
}

#[test]
fn marked_kept_and_excluded_are_carried() {
    let times: Vec<Option<String>> = (0..8)
        .map(|index| Some(format!("2026-10-05T22:0{index}:00")))
        .collect();
    let times: Vec<Option<&str>> = times.iter().map(|time| time.as_deref()).collect();
    let (mut project, mut metrics) = lights(&times);
    metrics.insert(url("l3"), measured_with(200, Some(2.4), Some(10.0), 0.05));
    metrics.insert(url("l4"), measured_with(200, Some(2.4), Some(10.0), 0.05));
    project.set_kept(&set(&["l4"]), true);
    project.set_excluded(&set(&["l5"]), true);
    let result = chart(&project, &metrics, AnalysisMetric::Signal);
    let point = |name: &str| {
        result
            .points
            .iter()
            .find(|point| point.url == url(name))
            .expect("a point")
    };
    let marked = point("l3");
    assert!(marked.is_marked && !marked.is_kept && !marked.is_excluded);
    let kept = point("l4");
    assert!(!kept.is_marked && kept.is_kept && !kept.is_excluded);
    let excluded = point("l5");
    assert!(!excluded.is_marked && !excluded.is_kept && excluded.is_excluded);
    assert!(!point("l1").is_marked);
}

fn framed(name: &str, time: &str, filter: &str, exposure: f64) -> (SessionFrame, FrameGroup) {
    (
        frame_with(url(name), Some(time), Some(filter), Some(exposure)),
        FrameGroup::Lights,
    )
}

fn measured_all(names: &[&str]) -> BTreeMap<PathBuf, FrameMetrics> {
    names.iter().map(|name| (url(name), measured())).collect()
}

#[test]
fn each_filter_and_exposure_is_one_series() {
    let project = project(vec![
        framed("a1", "2026-10-05T22:00:00", "DB", 300.0),
        framed("a2", "2026-10-05T22:05:00", " db ", 300.0),
        framed("b1", "2026-10-05T22:10:00", "Ha", 300.0),
        framed("c1", "2026-10-05T22:15:00", "DB", 60.0),
    ]);
    let result = chart(
        &project,
        &measured_all(&["a1", "a2", "b1", "c1"]),
        AnalysisMetric::Stars,
    );
    let series: Vec<&str> = result
        .points
        .iter()
        .map(|point| point.series.as_str())
        .collect();
    assert_eq!(
        series,
        ["DB · 300 s", "DB · 300 s", "Ha · 300 s", "DB · 60 s"]
    );
}

// MARK: - NightChartAudioGraphTests

#[test]
fn the_audio_graph_lists_frames_in_time_order_per_group_in_the_given_order() {
    let project = project(vec![
        framed("a", "2026-10-05T22:00:00", "DB", 180.0),
        framed("b", "2026-10-05T22:05:00", "Ha", 180.0),
        framed("c", "2026-10-05T22:10:00", "DB", 180.0),
    ]);
    let metrics: BTreeMap<PathBuf, FrameMetrics> = [("a", 100), ("b", 300), ("c", 200)]
        .iter()
        .map(|(name, stars)| (url(name), stars_of(*stars)))
        .collect();
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    let graph = result
        .audio_graph(&["Ha · 180 s".to_string(), "DB · 180 s".to_string()])
        .expect("a graph");

    // One category per frame in the order they were taken; the groups in the order given, each with its own frames.
    assert_eq!(graph.categories, ["a.fits", "b.fits", "c.fits"]);
    let names: Vec<&str> = graph
        .series
        .iter()
        .map(|series| series.name.as_str())
        .collect();
    assert_eq!(names, ["Ha · 180 s", "DB · 180 s"]);
    let categories: Vec<&str> = graph.series[1]
        .entries
        .iter()
        .map(|entry| entry.category.as_str())
        .collect();
    assert_eq!(categories, ["a.fits", "c.fits"]);
    let values: Vec<f64> = graph.series[1]
        .entries
        .iter()
        .map(|entry| entry.value)
        .collect();
    assert_eq!(values, [100.0, 200.0]);
    assert!(graph.lowest == 100.0 && graph.highest == 300.0);
}

#[test]
fn frames_with_the_same_file_name_get_numbered_categories() {
    let one = frame_with(
        PathBuf::from("/n1/light.fits"),
        Some("2026-10-05T22:00:00"),
        Some("CL"),
        Some(180.0),
    );
    let two = frame_with(
        PathBuf::from("/n2/light.fits"),
        Some("2026-10-05T22:05:00"),
        Some("CL"),
        Some(180.0),
    );
    let metrics: BTreeMap<PathBuf, FrameMetrics> =
        [(one.url.clone(), measured()), (two.url.clone(), measured())]
            .into_iter()
            .collect();
    let project = project(vec![(one, FrameGroup::Lights), (two, FrameGroup::Lights)]);
    let result = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(
        result.audio_graph(&[]).map(|graph| graph.categories),
        Some(vec!["light.fits".to_string(), "light.fits (2)".to_string()])
    );
}

#[test]
fn the_entries_carry_the_marked_and_excluded_flags() {
    let times: Vec<Option<String>> = (0..8)
        .map(|index| Some(format!("2026-10-05T22:0{index}:00")))
        .collect();
    let times: Vec<Option<&str>> = times.iter().map(|time| time.as_deref()).collect();
    let (mut project, mut metrics) = lights(&times);
    metrics.insert(url("l3"), measured_with(200, Some(2.4), Some(10.0), 0.05));
    project.set_excluded(&set(&["l5"]), true);
    let graph = chart(&project, &metrics, AnalysisMetric::Signal)
        .audio_graph(&[])
        .expect("a graph");
    let entries = &graph.series[0].entries;
    let entry = |name: &str| {
        entries
            .iter()
            .find(|entry| entry.category == format!("{name}.fits"))
            .expect("an entry")
    };
    let (marked, excluded, plain) = (entry("l3"), entry("l5"), entry("l1"));
    assert!(marked.is_marked && !marked.is_excluded);
    assert!(excluded.is_excluded && !excluded.is_marked);
    assert!(!plain.is_marked && !plain.is_excluded);
}

#[test]
fn a_group_missing_from_the_order_follows_in_the_order_its_first_point_appears() {
    let project = project(vec![
        framed("a", "2026-10-05T22:00:00", "DB", 180.0),
        framed("b", "2026-10-05T22:05:00", "Ha", 180.0),
        framed("c", "2026-10-05T22:10:00", "Lum", 180.0),
    ]);
    let result = chart(
        &project,
        &measured_all(&["a", "b", "c"]),
        AnalysisMetric::Stars,
    );
    let graph = result
        .audio_graph(&["Lum · 180 s".to_string()])
        .expect("a graph");
    let names: Vec<&str> = graph
        .series
        .iter()
        .map(|series| series.name.as_str())
        .collect();
    assert_eq!(names, ["Lum · 180 s", "DB · 180 s", "Ha · 180 s"]);
}

#[test]
fn a_group_in_the_order_without_points_is_dropped() {
    let project = project(vec![
        framed("a", "2026-10-05T22:00:00", "DB", 180.0),
        framed("b", "2026-10-05T22:05:00", "Ha", 180.0),
    ]);
    let result = chart(&project, &measured_all(&["a", "b"]), AnalysisMetric::Stars);
    let graph = result
        .audio_graph(&["Gone · 180 s".to_string(), "Ha · 180 s".to_string()])
        .expect("a graph");
    let names: Vec<&str> = graph
        .series
        .iter()
        .map(|series| series.name.as_str())
        .collect();
    assert_eq!(names, ["Ha · 180 s", "DB · 180 s"]);
}

#[test]
fn a_chart_without_points_has_no_audio_graph() {
    let result = chart(&project(vec![]), &BTreeMap::new(), AnalysisMetric::Stars);
    assert_eq!(result.audio_graph(&[]), None);
}

// MARK: - AnalysisCompleteTests

#[test]
fn analysis_is_complete_when_every_stacked_light_has_an_outcome() {
    let (mut project, _) = lights(&at(&[
        "2026-10-05T22:00:00",
        "2026-10-05T22:05:00",
        "2026-10-05T22:10:00",
    ]));
    assert!(!project.is_analyzed(&set(&[])));
    assert!(!project.is_analyzed(&set(&["l1", "l2"])));
    assert!(project.is_analyzed(&set(&["l1", "l2", "l3"])));
    // An excluded light without an outcome does not block; a failure is an outcome like any other.
    project.set_excluded(&set(&["l3"]), true);
    assert!(project.is_analyzed(&set(&["l1", "l2"])));
    // With every light excluded nothing is left to measure: the analysis counts as complete.
    project.set_excluded(&set(&["l1", "l2"]), true);
    assert!(project.is_analyzed(&set(&[])));
}

#[test]
fn a_project_without_lights_is_not_analyzed() {
    let project_with_dark = project(vec![(frame("d1", None), FrameGroup::Darks)]);
    assert!(!project_with_dark.is_analyzed(&set(&["d1"])));
    assert!(!FrameProject::new("Empty").is_analyzed(&set(&[])));
}

#[test]
fn calibration_frames_do_not_need_an_outcome() {
    let (mut project, _) = lights(&at(&["2026-10-05T22:00:00"]));
    project
        .session
        .restore(frame("d1", None), FrameGroup::Darks);
    assert!(project.is_analyzed(&set(&["l1"])));
}

// MARK: - NightChartLimitTests

#[test]
fn which_side_of_a_metric_is_better_is_fixed() {
    assert!(AnalysisMetric::Stars.higher_is_better() && AnalysisMetric::Signal.higher_is_better());
    assert!(
        !AnalysisMetric::Fwhm.higher_is_better()
            && !AnalysisMetric::Roundness.higher_is_better()
            && !AnalysisMetric::Background.higher_is_better()
    );
}

const FOUR: [&str; 4] = [
    "2026-10-05T22:00:00",
    "2026-10-05T22:05:00",
    "2026-10-05T22:10:00",
    "2026-10-05T22:15:00",
];

fn star_metrics(values: [usize; 4]) -> BTreeMap<PathBuf, FrameMetrics> {
    values
        .iter()
        .enumerate()
        .map(|(index, stars)| (url(&format!("l{}", index + 1)), stars_of(*stars)))
        .collect()
}

fn fwhm_metrics(values: [f64; 4]) -> BTreeMap<PathBuf, FrameMetrics> {
    values
        .iter()
        .enumerate()
        .map(|(index, fwhm)| (url(&format!("l{}", index + 1)), fwhm_of(*fwhm)))
        .collect()
}

fn background_metrics(values: [f64; 4]) -> BTreeMap<PathBuf, FrameMetrics> {
    values
        .iter()
        .enumerate()
        .map(|(index, background)| {
            (
                url(&format!("l{}", index + 1)),
                measured_with(200, Some(2.4), Some(100.0), *background),
            )
        })
        .collect()
}

#[test]
fn a_limit_catches_the_frames_on_its_worse_side() {
    let (mut project, _) = lights(&at(&FOUR));
    let metrics = star_metrics([300, 150, 100, 40]);
    // Stars: more is better, so a limit of 100 takes what lies below it; a frame exactly on the limit stays.
    let stars = chart(&project, &metrics, AnalysisMetric::Stars);
    assert_eq!(
        stars.urls_beyond(100.0, true),
        set(&["l4"]).into_iter().collect()
    );
    assert_eq!(
        stars.urls_beyond(120.0, true),
        set(&["l3", "l4"]).into_iter().collect()
    );
    // FWHM: less is better, so the same number takes what lies above it.
    let widths = fwhm_metrics([2.0, 2.5, 3.5, 5.0]);
    assert_eq!(
        chart(&project, &widths, AnalysisMetric::Fwhm).urls_beyond(3.5, false),
        set(&["l4"]).into_iter().collect()
    );
    // A frame that is already left out is not counted again.
    project.set_excluded(&set(&["l4"]), true);
    assert_eq!(
        chart(&project, &metrics, AnalysisMetric::Stars).urls_beyond(120.0, true),
        set(&["l3"]).into_iter().collect()
    );
}

#[test]
fn a_limit_never_catches_anything_of_an_empty_chart() {
    let empty = chart(
        &FrameProject::new("Empty"),
        &BTreeMap::new(),
        AnalysisMetric::Stars,
    );
    assert!(empty.urls_beyond(100.0, true).is_empty());
    assert!(empty.urls_beyond(100.0, false).is_empty());
}

#[test]
fn a_limit_beyond_all_values_catches_all_or_none() {
    let (project, _) = lights(&at(&FOUR));
    let all: std::collections::HashSet<PathBuf> =
        set(&["l1", "l2", "l3", "l4"]).into_iter().collect();
    let stars = chart(
        &project,
        &star_metrics([300, 150, 100, 40]),
        AnalysisMetric::Stars,
    );
    // More is better: a limit above every value takes every frame, one below every value takes none.
    assert_eq!(stars.urls_beyond(1000.0, true), all);
    assert!(stars.urls_beyond(10.0, true).is_empty());
    let widths = chart(
        &project,
        &fwhm_metrics([2.0, 2.5, 3.5, 5.0]),
        AnalysisMetric::Fwhm,
    );
    // Less is better: the other way round.
    assert_eq!(widths.urls_beyond(1.0, false), all);
    assert!(widths.urls_beyond(10.0, false).is_empty());
}

#[test]
fn a_background_limit_takes_the_brighter_sky_and_spares_a_frame_on_the_limit() {
    let (project, _) = lights(&at(&FOUR));
    let sky = chart(
        &project,
        &background_metrics([0.02, 0.05, 0.08, 0.20]),
        AnalysisMetric::Background,
    );
    let better = AnalysisMetric::Background.higher_is_better();
    // A darker sky is better, so the limit takes what lies above it; l3 sits exactly on 0.08 and stays.
    assert_eq!(
        sky.urls_beyond(0.08, better),
        set(&["l4"]).into_iter().collect()
    );
    assert_eq!(
        sky.urls_beyond(0.04, better),
        set(&["l2", "l3", "l4"]).into_iter().collect()
    );
}

/// Four lights with the Stars 300, 150, 100, 40 (range 40...300, one step 13) or the FWHM 2, 6, 12, 22 (range 2...22, one step 1).
fn limit_chart(metric: AnalysisMetric) -> NightChart {
    let (project, _) = lights(&at(&FOUR));
    let metrics = if metric == AnalysisMetric::Stars {
        star_metrics([300, 150, 100, 40])
    } else {
        fwhm_metrics([2.0, 6.0, 12.0, 22.0])
    };
    chart(&project, &metrics, metric)
}

#[test]
fn a_step_moves_the_limit_by_a_twentieth_of_the_range() {
    let stars = limit_chart(AnalysisMetric::Stars);
    assert_eq!(
        stars.stepped_limit(Some(100.0), AnalysisMetric::Stars, LimitStep::Increase),
        Some(113.0)
    );
    assert_eq!(
        stars.stepped_limit(Some(100.0), AnalysisMetric::Stars, LimitStep::Decrease),
        Some(87.0)
    );
    let widths = limit_chart(AnalysisMetric::Fwhm);
    assert_eq!(
        widths.stepped_limit(Some(12.0), AnalysisMetric::Fwhm, LimitStep::Increase),
        Some(13.0)
    );
    assert_eq!(
        widths.stepped_limit(Some(12.0), AnalysisMetric::Fwhm, LimitStep::Decrease),
        Some(11.0)
    );
}

#[test]
fn the_first_step_starts_at_the_worse_end() {
    // More is better: the worse end is the lowest value, so a first step up sets the line one step above it.
    assert_eq!(
        limit_chart(AnalysisMetric::Stars).stepped_limit(
            None,
            AnalysisMetric::Stars,
            LimitStep::Increase
        ),
        Some(53.0)
    );
    // Less is better: the worse end is the highest value, so a first step down sets the line one step below it.
    assert_eq!(
        limit_chart(AnalysisMetric::Fwhm).stepped_limit(
            None,
            AnalysisMetric::Fwhm,
            LimitStep::Decrease
        ),
        Some(21.0)
    );
}

#[test]
fn a_step_past_the_worse_end_removes_the_line() {
    let stars = limit_chart(AnalysisMetric::Stars);
    assert_eq!(
        stars.stepped_limit(None, AnalysisMetric::Stars, LimitStep::Decrease),
        None
    );
    assert_eq!(
        stars.stepped_limit(Some(53.0), AnalysisMetric::Stars, LimitStep::Decrease),
        None
    );
    let widths = limit_chart(AnalysisMetric::Fwhm);
    assert_eq!(
        widths.stepped_limit(None, AnalysisMetric::Fwhm, LimitStep::Increase),
        None
    );
    assert_eq!(
        widths.stepped_limit(Some(21.0), AnalysisMetric::Fwhm, LimitStep::Increase),
        None
    );
}

#[test]
fn a_step_past_the_better_end_stops_at_the_end() {
    assert_eq!(
        limit_chart(AnalysisMetric::Stars).stepped_limit(
            Some(295.0),
            AnalysisMetric::Stars,
            LimitStep::Increase
        ),
        Some(300.0)
    );
    assert_eq!(
        limit_chart(AnalysisMetric::Fwhm).stepped_limit(
            Some(2.5),
            AnalysisMetric::Fwhm,
            LimitStep::Decrease
        ),
        Some(2.0)
    );
}

fn two_lights(first: usize, second: usize) -> NightChart {
    let (project, _) = lights(&at(&FOUR[..2]));
    let metrics: BTreeMap<PathBuf, FrameMetrics> =
        [(url("l1"), stars_of(first)), (url("l2"), stars_of(second))]
            .into_iter()
            .collect();
    chart(&project, &metrics, AnalysisMetric::Stars)
}

#[test]
fn a_stepped_stars_limit_is_a_whole_number() {
    // Stars 40...77: one step is 37 / 20 = 1.85, which a Stars limit cannot take as it is.
    let stars = two_lights(77, 40);
    let step = |current: Option<f64>, step: LimitStep| {
        stars.stepped_limit(current, AnalysisMetric::Stars, step)
    };
    assert_eq!(step(None, LimitStep::Increase), Some(42.0)); // 40 + 1.85 = 41.85
    assert_eq!(step(Some(50.0), LimitStep::Increase), Some(52.0)); // 51.85
    assert_eq!(step(Some(50.0), LimitStep::Decrease), Some(48.0)); // 48.15
    // The ends still hold: past the better end stops at it, past the worse end removes the line.
    assert_eq!(step(Some(76.0), LimitStep::Increase), Some(77.0));
    assert_eq!(step(Some(41.0), LimitStep::Decrease), None);
    // 42 - 1.85 = 40.15 rounds to 40, the worse end itself: a line there would exclude nothing, so the step removes it.
    assert_eq!(step(Some(42.0), LimitStep::Decrease), None);
}

#[test]
fn a_stars_step_in_a_narrow_range_moves_at_least_one_star() {
    // Stars 40...48: a twentieth is 0.4, which would round back to where it started (45.4 and 44.6 both round to 45); a step is at
    // least one star.
    let stars = two_lights(48, 40);
    let step = |current: f64, step: LimitStep| {
        stars.stepped_limit(Some(current), AnalysisMetric::Stars, step)
    };
    assert_eq!(step(45.0, LimitStep::Increase), Some(46.0));
    assert_eq!(step(45.0, LimitStep::Decrease), Some(44.0));
    assert_eq!(step(41.0, LimitStep::Decrease), None);
}

#[test]
fn without_a_range_a_step_leaves_the_limit_alone() {
    let single = limit_chart(AnalysisMetric::Stars);
    let lone = NightChart {
        points: vec![single.points[0].clone()],
        segments: vec![],
        runs: vec![],
        undated: 0,
        unvalued: 0,
    };
    assert_eq!(
        lone.stepped_limit(Some(40.0), AnalysisMetric::Stars, LimitStep::Increase),
        Some(40.0)
    );
    assert_eq!(
        lone.stepped_limit(None, AnalysisMetric::Stars, LimitStep::Increase),
        None
    );
    let empty = NightChart {
        points: vec![],
        segments: vec![],
        runs: vec![],
        undated: 0,
        unvalued: 0,
    };
    assert_eq!(
        empty.stepped_limit(Some(7.0), AnalysisMetric::Fwhm, LimitStep::Decrease),
        Some(7.0)
    );
}

#[test]
fn a_dragged_stars_limit_is_a_whole_number() {
    assert_eq!(
        NightChart::dragged_limit(Some(123.6), 10.0, AnalysisMetric::Stars),
        Some(124.0)
    );
    assert_eq!(
        NightChart::dragged_limit(Some(123.4), 10.0, AnalysisMetric::Stars),
        Some(123.0)
    );
    assert_eq!(
        NightChart::dragged_limit(Some(3.2468), 10.0, AnalysisMetric::Fwhm),
        Some(3.2468)
    );
    assert_eq!(
        NightChart::dragged_limit(Some(0.0734), 10.0, AnalysisMetric::Background),
        Some(0.0734)
    );
}

#[test]
fn a_drag_at_the_worse_edge_removes_the_line() {
    // Within one point of the edge is the edge; just beyond it a line is set.
    assert_eq!(
        NightChart::dragged_limit(Some(50.0), 0.0, AnalysisMetric::Signal),
        None
    );
    assert_eq!(
        NightChart::dragged_limit(Some(50.0), 1.0, AnalysisMetric::Signal),
        None
    );
    assert_eq!(
        NightChart::dragged_limit(Some(50.0), 1.5, AnalysisMetric::Signal),
        Some(50.0)
    );
    // A plot that cannot say which value lies under the pointer sets no line.
    assert_eq!(
        NightChart::dragged_limit(None, 40.0, AnalysisMetric::Fwhm),
        None
    );
}

// MARK: - NightChartAxisTests (SIDEREA-123)

fn axis_light(name: &str, date_obs: &str, extension: &str) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{name}.{extension}")),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: Some(180.0),
                frame_type: Some(FrameType::Light),
                filter: Some("CL".to_string()),
                date_obs: Some(date_obs.to_string()),
                ..ImageMetadata::default()
            },
        },
    )
}

fn axis_chart(frames: &[SessionFrame], zone: &str, merged: bool) -> NightChart {
    let mut project = FrameProject::new("Axis");
    project.time_zone = Zone::from_identifier(zone).expect("a zone");
    for frame in frames {
        project.session.restore(frame.clone(), FrameGroup::Lights);
    }
    if merged && let Some(id) = project.new_session("Trip") {
        let urls: BTreeSet<PathBuf> = frames.iter().map(|frame| frame.url.clone()).collect();
        project.assign(&urls, &CaptureScope::session(id));
    }
    let metrics: BTreeMap<PathBuf, FrameMetrics> = frames
        .iter()
        .map(|frame| {
            (
                frame.url.clone(),
                FrameMetrics {
                    stars: 100,
                    fwhm: Some(3.0),
                    background: 0.1,
                    roundness: None,
                    signal: None,
                },
            )
        })
        .collect();
    chart(&project, &metrics, AnalysisMetric::Fwhm)
}

fn fits(name: &str, date_obs: &str) -> SessionFrame {
    axis_light(name, date_obs, "fits")
}

/// Two nights of an hour each, a week apart: one stretch per night and a compressed gap between them.
fn two_nights() -> NightChart {
    axis_chart(
        &[
            fits("a1", "2026-10-05T22:00:00"),
            fits("a2", "2026-10-05T23:00:00"),
            fits("b1", "2026-10-12T22:00:00"),
            fits("b2", "2026-10-12T23:30:00"),
        ],
        "UTC",
        false,
    )
}

#[test]
fn every_night_has_a_start_and_an_end_time_and_a_gap_follows_the_first() {
    let result = two_nights();
    assert_eq!(result.runs.len(), 2);
    let (first, second) = (&result.runs[0], &result.runs[1]);
    assert!(first.first.time == "22:00" && first.first.date.as_deref() == Some("5 Oct 2026"));
    let last = first.last.as_ref().expect("an end");
    assert!(last.time == "23:00" && last.date.is_none());
    assert!(second.first.time == "22:00" && second.first.date.as_deref() == Some("12 Oct 2026"));
    assert_eq!(
        second.last.as_ref().map(|label| label.time.as_str()),
        Some("23:30")
    );
    assert!(first.gap_after && !second.gap_after);
    // Positions are the segments' own: the gap lies between the first night's end and the second one's start.
    assert!(first.start == result.segments[0].start && first.end == result.segments[0].end);
    assert!(second.start == result.segments[1].start && second.end == result.segments[1].end);
    assert!(first.end < second.start);
}

#[test]
fn a_pause_of_half_a_day_inside_one_session_is_a_gap_too() {
    let result = axis_chart(
        &[
            fits("a1", "2026-10-05T21:00:00"),
            fits("a2", "2026-10-06T01:00:00"),
            fits("b1", "2026-10-26T21:00:00"),
            fits("b2", "2026-10-27T01:00:00"),
        ],
        "UTC",
        true,
    );
    assert_eq!(result.segments.len(), 1);
    assert_eq!(result.runs.len(), 2);
    let gaps: Vec<bool> = result.runs.iter().map(|run| run.gap_after).collect();
    assert_eq!(gaps, [true, false]);
    assert!(result.runs[0].end < result.runs[1].start);
}

#[test]
fn a_stretch_over_midnight_names_the_day_of_its_end() {
    let result = axis_chart(
        &[
            fits("a1", "2026-10-05T22:00:00"),
            fits("a2", "2026-10-06T01:15:00"),
        ],
        "UTC",
        false,
    );
    assert_eq!(result.runs.len(), 1);
    assert_eq!(result.runs[0].first.date.as_deref(), Some("5 Oct 2026"));
    let last = result.runs[0].last.as_ref().expect("an end");
    assert!(last.time == "01:15" && last.date.as_deref() == Some("6 Oct 2026"));
}

#[test]
fn a_lone_frame_has_only_a_start_label() {
    let result = axis_chart(&[fits("a1", "2026-10-05T22:00:00")], "UTC", false);
    assert_eq!(result.runs.len(), 1);
    assert!(result.runs[0].last.is_none() && !result.runs[0].gap_after);
}

#[test]
fn times_are_local_and_a_camera_clock_is_marked_and_spoken_as_such() {
    // Berlin in summer: the FITS frame at 21:30Z is 23:30 local; the RAW frame's 22:00 is the camera's own clock.
    let result = axis_chart(
        &[
            fits("fits", "2026-06-10T21:30:00"),
            axis_light("IMG_1", "2026-06-10T22:00:00", "cr2"),
        ],
        "Europe/Berlin",
        false,
    );
    assert_eq!(result.runs.len(), 1);
    let run = &result.runs[0];
    // The RAW frame was taken first (20:00Z).
    assert_eq!(run.first.time, "22:00 †");
    assert_eq!(run.first.date.as_deref(), Some("10 Jun 2026"));
    assert_eq!(run.first.spoken, "10 Jun 2026, 22:00, camera clock");
    let last = run.last.as_ref().expect("an end");
    assert_eq!(last.time, "23:30");
    assert_eq!(last.spoken, "10 Jun 2026, 23:30");
    assert!(result.shows_camera_clock());
}

#[test]
fn the_repeated_hour_shows_its_offset() {
    let result = axis_chart(
        &[
            fits("a", "2026-10-24T22:40:00"),
            fits("b", "2026-10-25T00:40:00"),
        ],
        "Europe/Berlin",
        false,
    );
    // 00:40Z is 02:40 CEST, which the clocks show twice that night.
    let last = result.runs[0].last.as_ref().expect("an end");
    assert_eq!(last.time, "02:40 CEST");
}

#[test]
fn the_spring_forward_hour_is_not_counted_as_time_between_the_frames() {
    // Berlin on 2026-03-29: the clocks jump from 02:00 to 03:00 at 01:00Z. 00:30Z reads 01:30, 01:30Z reads 03:30, one real hour apart.
    let result = axis_chart(
        &[
            fits("a", "2026-03-29T00:30:00"),
            fits("b", "2026-03-29T01:30:00"),
        ],
        "Europe/Berlin",
        false,
    );
    assert_eq!(result.runs.len(), 1);
    let run = &result.runs[0];
    assert_eq!(run.end - run.start, 3600.0);
    assert_eq!(run.first.time, "01:30");
    assert_eq!(
        run.last.as_ref().map(|label| label.time.as_str()),
        Some("03:30")
    );
}

#[test]
fn a_pause_of_exactly_twelve_hours_is_one_stretch_and_one_second_more_is_two() {
    // `NIGHT_BREAK` is 12 h: a break of more than that is a gap on the axis, one of exactly that is not.
    let exact = axis_chart(
        &[
            fits("a1", "2026-10-05T10:00:00"),
            fits("a2", "2026-10-05T22:00:00"),
        ],
        "UTC",
        true,
    );
    assert_eq!(exact.runs.len(), 1);
    assert_eq!(exact.runs[0].end - exact.runs[0].start, 43_200.0);
    let beyond = axis_chart(
        &[
            fits("a1", "2026-10-05T10:00:00"),
            fits("a2", "2026-10-05T22:00:01"),
        ],
        "UTC",
        true,
    );
    assert_eq!(beyond.runs.len(), 2);
    assert_eq!(beyond.segments.len(), 1);
}

#[test]
fn spoken_summary_names_the_first_and_last_time_and_the_gaps() {
    let result = two_nights();
    assert_eq!(result.first_time_spoken(), Some("5 Oct 2026, 22:00"));
    assert_eq!(result.last_time_spoken(), Some("12 Oct 2026, 23:30"));
    assert_eq!(result.gap_count(), 1);
    let empty = axis_chart(&[], "UTC", false);
    assert!(empty.first_time_spoken().is_none() && empty.last_time_spoken().is_none());
    assert_eq!(empty.gap_count(), 0);
}

#[test]
fn gaps_are_the_spans_between_the_stretches() {
    let result = two_nights();
    assert_eq!(result.gaps(), [(result.runs[0].end, result.runs[1].start)]);
}

// The time axis is 9900 s long here (1 h and 1.5 h of frames and a gap of 900 s), so a plot of 9900 pt has one point per second. A
// label is `character_width` per character (the longer of date and time) plus 8 pt of room; the first one starts at its x, the last
// one ends at its x, the others are centred on theirs.

#[test]
fn every_label_is_shown_where_there_is_room() {
    let result = two_nights();
    let labels = result.axis_labels(result.axis_length(), 10.0);
    let times: Vec<&str> = labels
        .iter()
        .map(|label| label.label.time.as_str())
        .collect();
    assert_eq!(times, ["22:00", "23:00", "22:00", "23:30"]);
    let alignments: Vec<LabelAlignment> = labels.iter().map(|label| label.alignment).collect();
    assert_eq!(
        alignments,
        [
            LabelAlignment::Leading,
            LabelAlignment::Center,
            LabelAlignment::Center,
            LabelAlignment::Trailing
        ]
    );
    let positions: Vec<f64> = labels.iter().map(|label| label.x).collect();
    assert_eq!(
        positions,
        [
            result.runs[0].start,
            result.runs[0].end,
            result.runs[1].start,
            result.runs[1].end
        ]
    );
}

#[test]
fn a_narrow_plot_drops_the_end_of_a_night_before_any_start() {
    let result = two_nights();
    // 0.05 pt per second: the end of the first night (at 180) would overlap the start of the second one (at 225).
    let labels = result.axis_labels(495.0, 10.0);
    let times: Vec<&str> = labels
        .iter()
        .map(|label| label.label.time.as_str())
        .collect();
    assert_eq!(times, ["22:00", "22:00", "23:30"]);
    let dates: Vec<Option<&str>> = labels
        .iter()
        .map(|label| label.label.date.as_deref())
        .collect();
    assert_eq!(dates, [Some("5 Oct 2026"), Some("12 Oct 2026"), None]);
}

#[test]
fn the_first_start_and_the_last_end_are_kept_when_the_starts_in_between_do_not_fit() {
    let result = two_nights();
    // 300 pt: the start of the second night (at 164) would overlap the first start.
    let labels = result.axis_labels(300.0, 10.0);
    let positions: Vec<f64> = labels.iter().map(|label| label.x).collect();
    assert_eq!(positions, [result.runs[0].start, result.runs[1].end]);
}

#[test]
fn a_plot_too_narrow_for_two_labels_keeps_the_first_start() {
    let result = two_nights();
    let labels = result.axis_labels(150.0, 10.0);
    let positions: Vec<f64> = labels.iter().map(|label| label.x).collect();
    assert_eq!(positions, [result.runs[0].start]);
}

#[test]
fn a_lone_frame_gives_one_label_and_no_chart_gives_none() {
    let lone = axis_chart(&[fits("a1", "2026-10-05T22:00:00")], "UTC", false);
    let times: Vec<String> = lone
        .axis_labels(500.0, 7.0)
        .into_iter()
        .map(|label| label.label.time)
        .collect();
    assert_eq!(times, ["22:00"]);
    assert!(
        axis_chart(&[], "UTC", false)
            .axis_labels(500.0, 7.0)
            .is_empty()
    );
}
