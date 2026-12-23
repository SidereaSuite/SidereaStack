//! Swift: `FrameSelectionTests`, `FrameDetailTests`, `FrameGroupListingTests` (FrameListingTests.swift) and the summary tests of
//! `FrameProjectTests`.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::{FrameSpec, TempDir, add_frames, paths, write_frame};
use stack_core::FrameType;
use stack_stacking::frame_listing::{DetailOptions, FrameListing, FrameSelection};
use stack_stacking::{FrameGroup, FrameProject, MissingFrame};

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn group_of(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn selected(selection: &FrameSelection) -> BTreeSet<PathBuf> {
    selection.urls().clone()
}

fn set(urls: &[&PathBuf]) -> BTreeSet<PathBuf> {
    urls.iter().map(|url| (*url).clone()).collect()
}

// MARK: Selection

#[test]
fn a_plain_click_selects_only_that_frame() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[1], &group, false, false);
    selection.select(&group[3], &group, false, false);

    assert_eq!(selected(&selection), set(&[&group[3]]));
}

#[test]
fn command_click_adds_and_takes_out_single_frames() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[0], &group, false, false);
    selection.select(&group[2], &group, false, true);
    assert_eq!(selected(&selection), set(&[&group[0], &group[2]]));

    selection.select(&group[0], &group, false, true);
    assert_eq!(selected(&selection), set(&[&group[2]]));
}

#[test]
fn shift_click_selects_the_range_from_the_last_clicked_frame_in_either_direction() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[1], &group, false, false);
    selection.select(&group[3], &group, true, false);
    assert_eq!(
        selected(&selection),
        set(&[&group[1], &group[2], &group[3]])
    );

    // The anchor stays where the plain click put it, so the range can shrink and flip.
    selection.select(&group[0], &group, true, false);
    assert_eq!(selected(&selection), set(&[&group[0], &group[1]]));
}

#[test]
fn a_toggled_frame_becomes_the_anchor_of_the_next_range() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[0], &group, false, false);
    selection.select(&group[3], &group, false, true);
    selection.select(&group[4], &group, true, false);

    assert_eq!(selected(&selection), set(&[&group[3], &group[4]]));
}

#[test]
fn shift_click_without_an_anchor_selects_just_that_frame() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[2], &group, true, false);

    assert_eq!(selected(&selection), set(&[&group[2]]));
}

#[test]
fn shift_click_in_another_group_than_the_anchor_starts_over() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let other = group_of(&["x", "y", "z"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[1], &group, false, false);
    selection.select(&other[2], &other, true, false);
    assert_eq!(selected(&selection), set(&[&other[2]]));

    // The click became the new anchor.
    selection.select(&other[0], &other, true, false);
    assert_eq!(
        selected(&selection),
        set(&[&other[0], &other[1], &other[2]])
    );
}

#[test]
fn removing_the_anchor_leaves_shift_click_without_a_range() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[2], &group, false, false);
    selection.select(&group[1], &group, false, true);
    selection.remove(&set(&[&group[1]]));
    assert_eq!(selected(&selection), set(&[&group[2]]));

    selection.select(&group[4], &group, true, false);
    assert_eq!(selected(&selection), set(&[&group[4]]));
}

#[test]
fn removing_other_frames_keeps_the_anchor() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[1], &group, false, false);
    selection.remove(&set(&[&group[4], &url("unknown")]));
    selection.select(&group[3], &group, true, false);

    assert_eq!(
        selected(&selection),
        set(&[&group[1], &group[2], &group[3]])
    );
}

#[test]
fn clearing_drops_the_selection_and_the_anchor() {
    let group = group_of(&["a", "b", "c", "d", "e"]);
    let mut selection = FrameSelection::new();
    selection.select(&group[1], &group, false, false);
    selection.clear();
    assert!(selection.urls().is_empty());

    selection.select(&group[3], &group, true, false);
    assert_eq!(selected(&selection), set(&[&group[3]]));
}

// MARK: Detail line

fn detail(
    exposure: Option<f64>,
    gain: Option<f64>,
    temperature: Option<f64>,
    options: DetailOptions<'_>,
) -> String {
    FrameListing::detail(exposure, gain, temperature, &options)
}

#[test]
fn shows_exposure_gain_and_temperature_with_a_real_minus() {
    assert_eq!(
        detail(
            Some(180.0),
            Some(120.0),
            Some(-10.1),
            DetailOptions::default()
        ),
        "180 s · g120 · −10.1 °C"
    );
    assert_eq!(
        detail(Some(0.5), Some(0.0), Some(5.0), DetailOptions::default()),
        "0.5 s · g0 · 5 °C"
    );
}

#[test]
fn shows_a_dash_for_every_value_the_header_lacks() {
    assert_eq!(
        detail(None, None, None, DetailOptions::default()),
        "— · g— · —"
    );
    assert_eq!(
        detail(Some(30.0), None, Some(-5.0), DetailOptions::default()),
        "30 s · g— · −5 °C"
    );
}

#[test]
fn an_excluded_frame_says_so_before_the_numbers() {
    let options = DetailOptions {
        is_excluded: true,
        ..DetailOptions::default()
    };
    assert_eq!(
        detail(Some(180.0), Some(120.0), Some(-10.0), options),
        "Excluded · 180 s · g120 · −10 °C"
    );
}

#[test]
fn a_missing_frame_says_so_instead_of_the_numbers() {
    let options = DetailOptions {
        is_missing: true,
        ..DetailOptions::default()
    };
    assert_eq!(
        detail(Some(180.0), Some(120.0), Some(-10.0), options),
        "File not found"
    );
}

#[test]
fn a_skipped_frame_names_the_reason_instead_of_the_numbers() {
    let options = DetailOptions {
        skip_reason: Some("Size differs"),
        ..DetailOptions::default()
    };
    let line = detail(Some(180.0), Some(120.0), Some(-10.0), options);
    assert_eq!(line, "Skipped: Size differs");
    assert_eq!(line, FrameListing::skipped_text("Size differs"));
}

#[test]
fn a_missing_frame_wins_over_a_skip_reason() {
    let options = DetailOptions {
        is_missing: true,
        skip_reason: Some("x"),
        ..DetailOptions::default()
    };
    assert_eq!(detail(None, None, None, options), "File not found");
}

#[test]
fn the_capture_time_leads_the_line() {
    let options = DetailOptions {
        capture_time: Some("21:14"),
        ..DetailOptions::default()
    };
    assert_eq!(
        detail(Some(180.0), None, None, options),
        "21:14 · 180 s · g— · —"
    );
}

// MARK: Groups

fn write(name: &str, directory: &std::path::Path, frame_type: FrameType, exposure: f64) -> PathBuf {
    write_frame(
        directory,
        name,
        &FrameSpec::new(Some(frame_type)).exposure(exposure),
    )
}

fn group_listing(
    project: &FrameProject,
    group: FrameGroup,
) -> stack_stacking::frame_listing::ListingGroup {
    FrameListing::groups_of(project)
        .into_iter()
        .find(|listed| listed.group == group)
        .expect("the group is listed")
}

#[test]
fn lists_the_four_stackable_groups_and_leaves_an_empty_unsorted_out() {
    let groups = FrameListing::groups_of(&FrameProject::new("Empty"));
    assert_eq!(
        groups.iter().map(|group| group.group).collect::<Vec<_>>(),
        FrameGroup::STACKABLE
    );
    assert!(groups.iter().all(|group| group.rows.is_empty()));
}

#[test]
fn lists_unsorted_when_only_a_missing_frame_is_in_it() {
    let mut project = FrameProject::new("Gone");
    project.missing = vec![MissingFrame::new(
        "/nowhere/gone.fits",
        FrameGroup::Unsorted,
    )];
    let groups = FrameListing::groups_of(&project);
    let mut expected = FrameGroup::STACKABLE.to_vec();
    expected.push(FrameGroup::Unsorted);
    assert_eq!(
        groups.iter().map(|group| group.group).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(groups.last().map(|group| group.count()), Some(1));
}

#[test]
fn lists_unsorted_when_a_loaded_frame_is_in_it() {
    let root = TempDir::new();
    let url = write("l.fits", root.path(), FrameType::Light, 60.0);
    let mut project = FrameProject::new("Unsorted");
    add_frames(&mut project.session, std::slice::from_ref(&url));
    project.move_frames(&paths(&[&url]), FrameGroup::Unsorted);
    let mut expected = FrameGroup::STACKABLE.to_vec();
    expected.push(FrameGroup::Unsorted);
    assert_eq!(
        FrameListing::groups_of(&project)
            .iter()
            .map(|group| group.group)
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn a_group_with_only_missing_frames_counts_them() {
    let mut project = FrameProject::new("Gone");
    project.missing = vec![
        MissingFrame::new("/nowhere/d1.fits", FrameGroup::Darks),
        MissingFrame::new("/nowhere/d2.fits", FrameGroup::Darks),
    ];
    let darks = group_listing(&project, FrameGroup::Darks);
    assert_eq!(darks.count(), 2);
    assert!(darks.rows.iter().all(|row| row.is_missing));
}

#[test]
fn lists_loaded_frames_in_the_order_they_were_added_then_the_missing_ones() {
    let root = TempDir::new();
    let second = write("b.fits", root.path(), FrameType::Light, 30.0);
    let first = write("a.fits", root.path(), FrameType::Light, 90.0);
    let gone = MissingFrame::new(root.join("gone.fits"), FrameGroup::Lights);
    let mut project = FrameProject::new("Order");
    project.missing = vec![gone.clone()];
    add_frames(&mut project.session, &[second.clone(), first.clone()]);

    let lights = group_listing(&project, FrameGroup::Lights);
    assert_eq!(
        lights
            .rows
            .iter()
            .map(|row| row.url.clone())
            .collect::<Vec<_>>(),
        [second, first, gone.url]
    );
    assert_eq!(
        lights
            .rows
            .iter()
            .map(|row| row.is_missing)
            .collect::<Vec<_>>(),
        [false, false, true]
    );
    assert_eq!(lights.rows[0].exposure, Some(30.0));
    assert_eq!(lights.rows.last().unwrap().exposure, None);
}

#[test]
fn marks_excluded_rows_and_counts_them_apart() {
    let root = TempDir::new();
    let first = write("a.fits", root.path(), FrameType::Light, 60.0);
    let second = write("b.fits", root.path(), FrameType::Light, 60.0);
    let mut project = FrameProject::new("Excluded");
    add_frames(&mut project.session, &[first, second.clone()]);
    project.set_excluded(&paths(&[&second]), true);

    let lights = group_listing(&project, FrameGroup::Lights);
    assert_eq!(
        lights
            .rows
            .iter()
            .map(|row| row.is_excluded)
            .collect::<Vec<_>>(),
        [false, true]
    );
    assert_eq!(lights.count(), 2);
    assert_eq!(lights.excluded_count(), 1);
    assert_eq!(lights.stacked_count(), 1);
}

#[test]
fn an_excluded_missing_frame_counts_as_excluded_but_never_as_stacked() {
    let root = TempDir::new();
    let loaded = write("a.fits", root.path(), FrameType::Light, 60.0);
    let gone = MissingFrame::new("/nowhere/gone.fits", FrameGroup::Lights);
    let also_gone = MissingFrame::new("/nowhere/also-gone.fits", FrameGroup::Lights);
    let mut project = FrameProject::new("Missing");
    project.missing = vec![gone.clone(), also_gone];
    add_frames(&mut project.session, &[loaded]);
    project.set_excluded(&paths(&[&gone.url]), true);

    let lights = group_listing(&project, FrameGroup::Lights);
    assert_eq!(lights.count(), 3);
    assert_eq!(lights.excluded_count(), 1);
    // A missing frame cannot be stacked, excluded or not.
    assert_eq!(lights.stacked_count(), 1);
}

#[test]
fn counts_each_group_on_its_own() {
    let root = TempDir::new();
    let light1 = write("l1.fits", root.path(), FrameType::Light, 60.0);
    let light2 = write("l2.fits", root.path(), FrameType::Light, 60.0);
    let dark = write("d.fits", root.path(), FrameType::Dark, 60.0);
    let gone_flat = MissingFrame::new(root.join("f.fits"), FrameGroup::Flats);
    let mut project = FrameProject::new("Mixed");
    project.missing = vec![gone_flat];
    add_frames(&mut project.session, &[light1, light2, dark]);

    let counts: Vec<(FrameGroup, usize)> = FrameListing::groups_of(&project)
        .iter()
        .map(|group| (group.group, group.count()))
        .collect();
    assert_eq!(
        counts,
        [
            (FrameGroup::Lights, 2),
            (FrameGroup::Darks, 1),
            (FrameGroup::Flats, 1),
            (FrameGroup::Bias, 0)
        ]
    );
}

// MARK: Summary (FrameProjectTests)

#[test]
fn summarizes_frames_and_the_groups_that_hold_some() {
    let root = TempDir::new();
    let light1 = write("l1.fits", root.path(), FrameType::Light, 30.0);
    let light2 = write("l2.fits", root.path(), FrameType::Light, 30.0);
    let dark = write("d.fits", root.path(), FrameType::Dark, 30.0);

    assert_eq!(
        FrameListing::summary_of(&FrameProject::new("Empty")),
        "No frames"
    );

    let mut one = FrameProject::new("One");
    add_frames(&mut one.session, std::slice::from_ref(&light1));
    assert_eq!(FrameListing::summary_of(&one), "1 frame · 1 group");

    let mut several = FrameProject::new("Several");
    add_frames(&mut several.session, &[light1, light2, dark]);
    assert_eq!(FrameListing::summary_of(&several), "3 frames · 2 groups");
}

#[test]
fn summary_counts_missing_frames_and_names_them_instead_of_the_groups() {
    let root = TempDir::new();
    let light = write("l.fits", root.path(), FrameType::Light, 30.0);
    let gone = MissingFrame::new(root.join("gone.fits"), FrameGroup::Darks);
    let also_gone = MissingFrame::new(root.join("also-gone.fits"), FrameGroup::Flats);

    let mut project = FrameProject::new("Missing");
    project.missing = vec![gone.clone(), also_gone];
    add_frames(&mut project.session, &[light]);
    assert_eq!(FrameListing::summary_of(&project), "3 frames · 2 missing");

    // Only missing frames: they still count as frames, and a single one reads "1 missing".
    let mut only_missing = FrameProject::new("Only missing");
    only_missing.missing = vec![gone];
    assert_eq!(
        FrameListing::summary_of(&only_missing),
        "1 frame · 1 missing"
    );
}
