//! Swift: `StackSummaryTests`.

mod results_support;

use std::collections::BTreeSet;
use std::path::PathBuf;

use results_support::url;
use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::stack_summary::{LightColors, LightFormat, StackSummary};
use stack_stacking::{
    FrameGroup, FrameInfo, FrameProject, MissingFrame, SessionFrame, SessionManager,
    StackingSession,
};

fn frame_in(
    name: &str,
    night: Option<&str>,
    filter: Option<&str>,
    exposure: Option<f64>,
) -> SessionFrame {
    SessionFrame::new(
        url(name),
        FrameInfo {
            width: 100,
            height: 80,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: exposure,
                filter: filter.map(str::to_string),
                date_obs: night.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

/// A frame of the night of 20 April with the filter CL and 180 s, as `frame(_:)` in the Swift tests.
fn frame(name: &str) -> SessionFrame {
    frame_in(name, Some("2026-04-20T22:00:00"), Some("CL"), Some(180.0))
}

fn frame_of_night(name: &str, night: &str) -> SessionFrame {
    frame_in(name, Some(night), Some("CL"), Some(180.0))
}

fn frame_with(name: &str, filter: Option<&str>, exposure: Option<f64>) -> SessionFrame {
    frame_in(name, Some("2026-04-20T22:00:00"), filter, exposure)
}

fn shaped(
    name: &str,
    channels: usize,
    pattern: Option<BayerPattern>,
    width: usize,
    height: usize,
) -> SessionFrame {
    SessionFrame::new(
        url(name),
        FrameInfo {
            width,
            height,
            channel_count: channels,
            metadata: ImageMetadata {
                bayer_pattern: pattern,
                exposure_time: Some(180.0),
                filter: Some("CL".to_string()),
                date_obs: Some("2026-04-20T22:00:00".to_string()),
                frame_type: Some(FrameType::Light),
                ..ImageMetadata::default()
            },
        },
    )
}

fn mosaic(name: &str, pattern: Option<BayerPattern>) -> SessionFrame {
    shaped(name, 1, pattern, 6248, 4176)
}

fn project(frames: Vec<(SessionFrame, FrameGroup)>) -> FrameProject {
    let mut project = FrameProject::new("Summary");
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
    project
}

fn urls(names: &[&str]) -> BTreeSet<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

#[test]
fn counts_the_frames_of_each_stackable_group() {
    let summary = StackSummary::of(
        &project(vec![
            (frame("l1"), FrameGroup::Lights),
            (frame("l2"), FrameGroup::Lights),
            (frame("l3"), FrameGroup::Lights),
            (frame("d1"), FrameGroup::Darks),
            (frame_with("f1", Some("CL"), Some(1.5)), FrameGroup::Flats),
            (frame_with("f2", Some("CL"), Some(1.5)), FrameGroup::Flats),
            (frame("u1"), FrameGroup::Unsorted),
        ]),
        None,
    );

    let groups: Vec<_> = summary.groups.iter().map(|line| line.group).collect();
    assert_eq!(
        groups,
        vec![
            FrameGroup::Lights,
            FrameGroup::Darks,
            FrameGroup::Flats,
            FrameGroup::Bias
        ]
    );
    let counts: Vec<_> = summary.groups.iter().map(|line| line.count).collect();
    assert_eq!(counts, vec![3, 1, 2, 0]);
    assert_eq!(summary.stacked_count(), 6);
}

#[test]
fn excluded_frames_are_counted_apart_from_the_stacked_ones() {
    let mut sample = project(vec![
        (frame("l1"), FrameGroup::Lights),
        (frame("l2"), FrameGroup::Lights),
        (frame("l3"), FrameGroup::Lights),
        (frame("d1"), FrameGroup::Darks),
    ]);
    sample.set_excluded(&urls(&["l2", "d1"]), true);

    let summary = StackSummary::of(&sample, None);

    let counts: Vec<_> = summary.groups.iter().map(|line| line.count).collect();
    let excluded: Vec<_> = summary.groups.iter().map(|line| line.excluded).collect();
    assert_eq!(counts, vec![2, 0, 0, 0]);
    assert_eq!(excluded, vec![1, 1, 0, 0]);
    assert_eq!(summary.excluded_count(), 2);
    assert_eq!(summary.stacked_count(), 2);
}

#[test]
fn lists_the_lights_per_filter_with_their_total_exposure() {
    let summary = StackSummary::of(
        &project(vec![
            (
                frame_with("l1", Some("Ha"), Some(300.0)),
                FrameGroup::Lights,
            ),
            (
                frame_with("l2", Some("Ha"), Some(300.0)),
                FrameGroup::Lights,
            ),
            (
                frame_with("l3", Some("OIII"), Some(600.0)),
                FrameGroup::Lights,
            ),
            (frame_with("l4", None, Some(60.0)), FrameGroup::Lights),
            (frame_with("d1", None, Some(180.0)), FrameGroup::Darks),
        ]),
        None,
    );

    let filters: Vec<_> = summary
        .filters
        .iter()
        .map(|line| line.filter.clone())
        .collect();
    assert_eq!(
        filters,
        vec![None, Some("Ha".to_string()), Some("OIII".to_string())]
    );
    let lights: Vec<_> = summary.filters.iter().map(|line| line.lights).collect();
    assert_eq!(lights, vec![1, 2, 1]);
    let totals: Vec<_> = summary
        .filters
        .iter()
        .map(|line| line.total_exposure)
        .collect();
    assert_eq!(totals, vec![60.0, 600.0, 600.0]);
}

#[test]
fn excluded_lights_do_not_count_for_their_filter() {
    let mut sample = project(vec![
        (
            frame_with("l1", Some("Ha"), Some(180.0)),
            FrameGroup::Lights,
        ),
        (
            frame_with("l2", Some("Ha"), Some(180.0)),
            FrameGroup::Lights,
        ),
    ]);
    sample.set_excluded(&urls(&["l1"]), true);

    let summary = StackSummary::of(&sample, None);

    let lights: Vec<_> = summary.filters.iter().map(|line| line.lights).collect();
    let totals: Vec<_> = summary
        .filters
        .iter()
        .map(|line| line.total_exposure)
        .collect();
    assert_eq!(lights, vec![1]);
    assert_eq!(totals, vec![180.0]);
}

#[test]
fn counts_the_sessions_only_while_the_stack_tells_them_apart() {
    let one_night = StackSummary::of(
        &project(vec![
            (frame("l1"), FrameGroup::Lights),
            (frame("l2"), FrameGroup::Lights),
            (frame("f1"), FrameGroup::Flats),
        ]),
        None,
    );
    assert_eq!(one_night.sessions, 0);

    let two_nights = StackSummary::of(
        &project(vec![
            (
                frame_of_night("l1", "2026-04-20T22:00:00"),
                FrameGroup::Lights,
            ),
            (
                frame_of_night("l2", "2026-04-21T22:00:00"),
                FrameGroup::Lights,
            ),
        ]),
        None,
    );
    assert_eq!(two_nights.sessions, 2);
}

#[test]
fn an_empty_project_summarizes_to_nothing() {
    let summary = StackSummary::of(&FrameProject::new("Empty"), None);

    let counts: Vec<_> = summary.groups.iter().map(|line| line.count).collect();
    assert_eq!(counts, vec![0, 0, 0, 0]);
    assert!(summary.filters.is_empty());
    assert_eq!(summary.sessions, 0);
    assert_eq!(summary.stacked_count(), 0);
}

#[test]
fn frames_of_an_excluded_session_are_left_out_and_counted_as_excluded() {
    let mut sample = project(vec![
        (
            frame_of_night("a1", "2026-04-20T22:00:00"),
            FrameGroup::Lights,
        ),
        (
            frame_of_night("a2", "2026-04-20T23:00:00"),
            FrameGroup::Lights,
        ),
        (
            frame_of_night("b1", "2026-04-21T22:00:00"),
            FrameGroup::Lights,
        ),
        (frame("d1"), FrameGroup::Darks),
    ]);
    assert_eq!(StackSummary::of(&sample, None).sessions, 2);

    sample.set_session_excluded("night-2026-04-21", true);
    let summary = StackSummary::of(&sample, None);

    let counts: Vec<_> = summary.groups.iter().map(|line| line.count).collect();
    let excluded: Vec<_> = summary.groups.iter().map(|line| line.excluded).collect();
    assert_eq!(counts, vec![2, 1, 0, 0]);
    assert_eq!(excluded, vec![1, 0, 0, 0]);
    let lights: Vec<_> = summary.filters.iter().map(|line| line.lights).collect();
    let totals: Vec<_> = summary
        .filters
        .iter()
        .map(|line| line.total_exposure)
        .collect();
    assert_eq!(lights, vec![2]);
    assert_eq!(totals, vec![360.0]);
    // One session is left, which the stack does not tell apart.
    assert_eq!(summary.sessions, 0);
    assert_eq!(summary.stacked_count(), 3);
    assert_eq!(summary.excluded_count(), 1);
}

#[test]
fn missing_frames_are_never_stacked_and_count_only_as_excluded_when_they_are() {
    let mut sample = project(vec![(frame("l1"), FrameGroup::Lights)]);
    sample.missing = vec![
        MissingFrame::new(url("gone"), FrameGroup::Lights),
        MissingFrame::new(url("gone2"), FrameGroup::Lights),
    ];
    sample.set_excluded(&urls(&["gone2"]), true);

    let summary = StackSummary::of(&sample, None);

    // The missing frame nobody excluded is neither stacked nor excluded; the excluded one is only excluded.
    let counts: Vec<_> = summary.groups.iter().map(|line| line.count).collect();
    let excluded: Vec<_> = summary.groups.iter().map(|line| line.excluded).collect();
    assert_eq!(counts, vec![1, 0, 0, 0]);
    assert_eq!(excluded, vec![1, 0, 0, 0]);
    let lights: Vec<_> = summary.filters.iter().map(|line| line.lights).collect();
    assert_eq!(lights, vec![1]);
}

// MARK: Exposure

#[test]
fn the_total_is_written_like_the_manage_sessions_window_writes_it() {
    // 33 480 s is "9 h 18 min" in the Manage Sessions window; the Stack step used to show "9.3 h" for it.
    let lights = (0..93)
        .map(|index| {
            (
                frame_with(&format!("l{index}"), Some("Ha"), Some(360.0)),
                FrameGroup::Lights,
            )
        })
        .collect();
    let summary = StackSummary::of(&project(lights), None);
    let line = summary.filters.first().expect("a filter line");

    assert_eq!(line.total_exposure, 33_480.0);
    assert_eq!(
        line.exposure_text(),
        Some(SessionManager::duration_text(33_480.0))
    );
    assert_eq!(line.exposure_text(), Some("9 h 18 min".to_string()));
}

#[test]
fn a_total_is_rounded_before_its_unit_is_chosen() {
    assert_eq!(SessionManager::duration_text(59.4), "59 s");
    assert_eq!(SessionManager::duration_text(59.6), "1 min");
    assert_eq!(SessionManager::duration_text(7199.0), "2 h");
    assert_eq!(SessionManager::duration_text(5400.0), "1 h 30 min");
}

#[test]
fn a_header_value_no_sum_should_have_does_not_end_the_app() {
    // GAIN/EXPTIME in a header can parse as infinity or 1E30.
    for seconds in [f64::INFINITY, f64::NAN, 1e30, -5.0] {
        let _ = SessionManager::duration_text(seconds);
    }
    assert_eq!(
        SessionManager::duration_text(f64::INFINITY),
        SessionManager::duration_text(0.0)
    );
    assert_eq!(StackingSession::format(f64::INFINITY), "\u{2014}");
    assert_eq!(StackingSession::format(1e30), "\u{2014}");
    assert_eq!(StackingSession::format(120.04), "120");
}

#[test]
fn a_filter_line_without_exposure_times_has_no_text() {
    let named = StackSummary::of(
        &project(vec![(
            frame_with("l1", Some("Ha"), Some(300.0)),
            FrameGroup::Lights,
        )]),
        None,
    );
    assert_eq!(named.filters[0].exposure_text(), Some("5 min".to_string()));

    let unnamed = StackSummary::of(
        &project(vec![(
            frame_with("l1", Some("Ha"), None),
            FrameGroup::Lights,
        )]),
        None,
    );
    assert_eq!(unnamed.filters[0].total_exposure, 0.0);
    assert_eq!(unnamed.filters[0].exposure_text(), None);
}

// MARK: Format

#[test]
fn the_format_is_the_first_lights_pattern_and_size() {
    let summary = StackSummary::of(
        &project(vec![
            (mosaic("l1", Some(BayerPattern::Rggb)), FrameGroup::Lights),
            (mosaic("l2", Some(BayerPattern::Bggr)), FrameGroup::Lights),
        ]),
        None,
    );

    assert_eq!(
        summary.format,
        Some(LightFormat {
            colors: LightColors::Bayer(BayerPattern::Rggb),
            width: 6248,
            height: 4176
        })
    );
    assert_eq!(summary.format.unwrap().size_text(), "6248\u{00D7}4176");
}

#[test]
fn the_bayer_override_replaces_the_headers_pattern_of_a_mosaic() {
    let sample = project(vec![
        (mosaic("l1", Some(BayerPattern::Rggb)), FrameGroup::Lights),
        (mosaic("l2", None), FrameGroup::Lights),
    ]);

    assert_eq!(
        StackSummary::of(&sample, Some(BayerPattern::Gbrg))
            .format
            .unwrap()
            .colors,
        LightColors::Bayer(BayerPattern::Gbrg)
    );
    assert_eq!(
        StackSummary::of(&sample, None).format.unwrap().colors,
        LightColors::Bayer(BayerPattern::Rggb)
    );
}

#[test]
fn a_single_channel_frame_without_a_pattern_is_mono_unless_the_settings_force_one() {
    let sample = project(vec![(mosaic("l1", None), FrameGroup::Lights)]);

    assert_eq!(
        StackSummary::of(&sample, None).format.unwrap().colors,
        LightColors::Mono
    );
    assert_eq!(
        StackSummary::of(&sample, Some(BayerPattern::Grbg))
            .format
            .unwrap()
            .colors,
        LightColors::Bayer(BayerPattern::Grbg)
    );
}

#[test]
fn a_three_channel_frame_is_rgb_whatever_the_pattern() {
    let sample = project(vec![(
        shaped("l1", 3, Some(BayerPattern::Rggb), 100, 80),
        FrameGroup::Lights,
    )]);

    assert_eq!(
        StackSummary::of(&sample, Some(BayerPattern::Bggr)).format,
        Some(LightFormat {
            colors: LightColors::Rgb,
            width: 100,
            height: 80
        })
    );
}

#[test]
fn without_lights_there_is_no_format() {
    assert_eq!(
        StackSummary::of(&project(vec![(frame("d1"), FrameGroup::Darks)]), None).format,
        None
    );
    assert_eq!(
        StackSummary::of(&FrameProject::new("Empty"), None).format,
        None
    );
}

#[test]
fn an_excluded_first_light_passes_the_format_on_to_the_next() {
    let mut sample = project(vec![
        (shaped("l1", 1, None, 100, 80), FrameGroup::Lights),
        (shaped("l2", 1, None, 200, 160), FrameGroup::Lights),
    ]);
    sample.set_excluded(&urls(&["l1"]), true);

    assert_eq!(StackSummary::of(&sample, None).format.unwrap().width, 200);
}
