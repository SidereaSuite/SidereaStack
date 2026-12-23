//! Swift: `TileExposureTests`.

mod mosaic_analysis_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use mosaic_analysis_support::{point, project, url};
use stack_core::ImageMetadata;
use stack_stacking::mosaic::tile_exposure::{TileExposure, TileExposureRow};
use stack_stacking::mosaic::tile_layout::{MosaicTile, TileLayout};
use stack_stacking::{FrameGroup, FrameInfo, FrameProject, SessionFrame};

fn light(name: &str, filter: Option<&str>, exposure: Option<f64>, night: &str) -> SessionFrame {
    SessionFrame::new(
        url(name),
        FrameInfo {
            width: 100,
            height: 80,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: exposure,
                filter: filter.map(str::to_string),
                date_obs: Some(format!("{night}T22:00:00")),
                ..ImageMetadata::default()
            },
        },
    )
}

/// 300 s in Ha on the night of 20 April.
fn ha(name: &str) -> SessionFrame {
    light(name, Some("Ha"), Some(300.0), "2026-04-20")
}

fn lights(frames: Vec<SessionFrame>) -> FrameProject {
    project(
        frames
            .into_iter()
            .map(|frame| (frame, FrameGroup::Lights))
            .collect(),
    )
}

/// A layout with `count` tiles in which each named light sits in the tile given; the other lights are unplaced.
fn layout_of(project: &FrameProject, count: i64, assignments: &[(&str, i64)]) -> TileLayout {
    let tiles: Vec<MosaicTile> = (1..=count)
        .map(|number| {
            MosaicTile::new(
                format!("tile-{number}"),
                number,
                point(number as f64 * 10.0, 0.0),
            )
        })
        .collect();
    let overrides: BTreeMap<PathBuf, String> = assignments
        .iter()
        .map(|(name, tile)| (url(name), format!("tile-{tile}")))
        .collect();
    TileLayout::make(
        &project.entries_in(FrameGroup::Lights),
        &tiles,
        &overrides,
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
    )
}

fn first_table(
    project: &FrameProject,
    layout: &TileLayout,
) -> stack_stacking::mosaic::tile_exposure::TileExposure {
    TileExposure::of(project, layout)
        .into_iter()
        .next()
        .expect("a table")
}

fn column<T>(table: &TileExposure, pick: impl Fn(&TileExposureRow) -> T) -> Vec<T> {
    table.rows.iter().map(pick).collect()
}

#[test]
fn sums_the_exposure_of_each_tiles_lights_and_compares_with_the_best() {
    let sample = lights(vec![ha("a"), ha("b"), ha("c"), ha("d")]);
    let tiles = layout_of(&sample, 2, &[("a", 1), ("b", 1), ("c", 1), ("d", 2)]);

    let table = first_table(&sample, &tiles);

    assert_eq!(table.filter.as_deref(), Some("Ha"));
    assert_eq!(column(&table, |row| row.tile.clone()), ["tile-1", "tile-2"]);
    assert_eq!(
        column(&table, |row| row.title.clone()),
        ["Tile 1", "Tile 2"]
    );
    assert_eq!(column(&table, |row| row.frames), [3, 1]);
    assert_eq!(column(&table, |row| row.seconds), [900.0, 300.0]);
    assert_eq!(column(&table, |row| row.behind_seconds), [0.0, 600.0]);
    assert_eq!(column(&table, |row| row.is_best), [true, false]);
    assert!((table.rows[1].share - 1.0 / 3.0).abs() < 1e-12 && table.rows[0].share == 1.0);
    assert_eq!(
        column(&table, |row| row.exposure_text()),
        [Some("15 min".to_string()), Some("5 min".to_string())]
    );
    // Two more frames of 300 s bring tile 2 level.
    assert_eq!(
        column(&table, |row| row.frames_to_catch_up),
        [Some(0), Some(2)]
    );
}

#[test]
fn a_frame_that_is_not_stacked_is_not_counted() {
    let mut sample = lights(vec![
        ha("a"),
        ha("b"),
        light("c", Some("Ha"), Some(300.0), "2026-04-21"),
        light("d", Some("Ha"), Some(300.0), "2026-04-21"),
        ha("e"),
    ]);
    let tiles = layout_of(
        &sample,
        2,
        &[("a", 1), ("b", 1), ("c", 2), ("d", 2), ("e", 2)],
    );
    sample.set_excluded(&[url("b")].into_iter().collect(), true);
    sample.set_session_excluded("night-2026-04-21", true);

    let table = first_table(&sample, &tiles);

    // Tile 1 keeps a, tile 2 only e: b is excluded, c and d belong to an excluded night.
    assert_eq!(column(&table, |row| row.frames), [1, 1]);
    assert_eq!(column(&table, |row| row.seconds), [300.0, 300.0]);
}

#[test]
fn each_filter_has_its_own_table() {
    let night = "2026-04-20";
    let sample = lights(vec![
        light("h1", Some("Ha"), Some(300.0), night),
        light("h2", Some("Ha"), Some(300.0), night),
        light("h3", Some("Ha"), Some(300.0), night),
        light("o1", Some("OIII"), Some(600.0), night),
        light("o2", Some("OIII"), Some(600.0), night),
        light("n1", None, Some(60.0), night),
    ]);
    let tiles = layout_of(
        &sample,
        2,
        &[
            ("h1", 1),
            ("h2", 1),
            ("h3", 2),
            ("o1", 2),
            ("o2", 2),
            ("n1", 1),
        ],
    );

    let tables = TileExposure::of(&sample, &tiles);

    assert_eq!(
        tables
            .iter()
            .map(|table| table.filter.as_deref())
            .collect::<Vec<_>>(),
        [None, Some("Ha"), Some("OIII")]
    );
    assert_eq!(column(&tables[0], |row| row.seconds), [60.0, 0.0]);
    assert_eq!(column(&tables[1], |row| row.seconds), [600.0, 300.0]);
    assert_eq!(column(&tables[1], |row| row.is_best), [true, false]);
    assert_eq!(column(&tables[2], |row| row.seconds), [0.0, 1200.0]);
    assert_eq!(column(&tables[2], |row| row.is_best), [false, true]);
    assert_eq!(column(&tables[2], |row| row.behind_seconds), [1200.0, 0.0]);
}

#[test]
fn frames_to_catch_up_round_up_with_the_median_exposure_of_the_tiles_lights() {
    // Tile 2 has 300, 300 and 60 s (median 300, mean 220) and is 2940 s behind: 9.8 frames of 300 s, so 10.
    let names = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n",
    ];
    let mut frames: Vec<SessionFrame> = names.iter().map(|name| ha(name)).collect();
    frames.push(light("o", Some("Ha"), Some(60.0), "2026-04-20"));
    let sample = lights(frames);
    let mut assignments: Vec<(&str, i64)> = vec![("m", 2), ("n", 2), ("o", 2)];
    assignments.extend(names[..12].iter().map(|name| (*name, 1)));
    // Tile 1: 3600 s, tile 2: 660 s.
    let table = first_table(&sample, &layout_of(&sample, 2, &assignments));

    assert_eq!(table.rows[1].behind_seconds, 2940.0);
    assert_eq!(table.rows[1].frames_to_catch_up, Some(10));
}

#[test]
fn a_gap_that_is_a_whole_number_of_frames_needs_exactly_that_many() {
    let tenth = |name: &str| light(name, Some("Ha"), Some(0.1), "2026-04-20");
    let sample = lights(vec![tenth("a"), tenth("b"), tenth("c"), tenth("d")]);
    let tiles = layout_of(&sample, 2, &[("a", 1), ("b", 1), ("c", 1), ("d", 2)]);

    let table = first_table(&sample, &tiles);

    // The gap is 0.30000000000000004 - 0.1 s, a hair over two frames of 0.1 s: two, not three.
    assert_eq!(table.rows[1].frames_to_catch_up, Some(2));
}

#[test]
fn equal_tiles_leave_the_lower_number_the_best_one() {
    let sample = lights(vec![ha("a"), ha("b")]);
    let tiles = layout_of(&sample, 2, &[("a", 1), ("b", 2)]);

    let table = first_table(&sample, &tiles);

    assert_eq!(column(&table, |row| row.is_best), [true, false]);
    assert_eq!(column(&table, |row| row.behind_seconds), [0.0, 0.0]);
    assert_eq!(
        column(&table, |row| row.frames_to_catch_up),
        [Some(0), Some(0)]
    );
}

#[test]
fn lights_without_an_exposure_time_count_as_frames_but_not_as_seconds() {
    let night = "2026-04-20";
    let sample = lights(vec![
        ha("a"),
        light("b", Some("Ha"), None, night),
        light("c", Some("Ha"), Some(0.0), night),
        light("d", Some("Ha"), Some(f64::NAN), night),
    ]);
    let tiles = layout_of(&sample, 2, &[("a", 1), ("b", 2), ("c", 2), ("d", 2)]);

    let table = first_table(&sample, &tiles);

    assert_eq!(column(&table, |row| row.frames), [1, 3]);
    assert_eq!(column(&table, |row| row.seconds), [300.0, 0.0]);
    assert_eq!(table.rows[1].exposure_text(), None);
    // Zero and NaN are no exposure time either; the tile knows none to count frames with.
    assert_eq!(table.rows[1].frames_to_catch_up, None);
    assert_eq!(table.rows[0].frames_to_catch_up, Some(0));
}

#[test]
fn a_tile_without_lights_in_the_filter_is_still_a_row_and_unplaced_lights_are_in_none() {
    let sample = lights(vec![ha("a"), ha("loose")]);
    let tiles = layout_of(&sample, 3, &[("a", 3)]);

    let table = first_table(&sample, &tiles);

    assert_eq!(column(&table, |row| row.frames), [0, 0, 1]);
    assert_eq!(column(&table, |row| row.share), [0.0, 0.0, 1.0]);
    assert_eq!(
        column(&table, |row| row.frames_to_catch_up),
        [None, None, Some(0)]
    );
    assert_eq!(column(&table, |row| row.is_best), [false, false, true]);
}

#[test]
fn a_named_tile_shows_its_name() {
    let sample = lights(vec![ha("a")]);
    let tiles = layout_of(&sample, 1, &[("a", 1)]);
    let mut named = MosaicTile::new("tile-1", 1, point(0.0, 0.0));
    named.name = Some("Heart".into());
    let tiles = TileLayout {
        tiles: vec![named],
        tile_of: tiles.tile_of,
        source: tiles.source,
        unplaced: vec![],
        proposed: vec![],
        radius_degrees: 0.1,
    };

    let table = first_table(&sample, &tiles);

    assert_eq!(table.rows[0].title, "Heart");
}

#[test]
fn no_tiles_or_no_lights_mean_no_table() {
    let sample = lights(vec![ha("a")]);
    let mut without_tiles = layout_of(&sample, 1, &[]);
    without_tiles.tiles.clear();
    assert!(TileExposure::of(&sample, &without_tiles).is_empty());

    let empty = lights(vec![]);
    assert!(TileExposure::of(&empty, &layout_of(&empty, 2, &[])).is_empty());
}

// The typical exposure per filter and tile (Swift: `MosaicOverviewTests.theTypicalExposureIsTheMedianPerFilterAndTile`).
#[test]
fn the_typical_exposure_is_the_median_per_filter_and_tile() {
    let night = "2026-04-20";
    let sample = lights(vec![
        light("a", Some("Ha"), Some(300.0), night),
        light("b", Some("Ha"), Some(300.0), night),
        light("c", Some("Ha"), Some(600.0), night),
        light("d", Some("L"), Some(120.0), night),
        light("e", Some("Ha"), None, night),
    ]);
    let tiles = layout_of(
        &sample,
        2,
        &[("a", 1), ("b", 1), ("c", 1), ("d", 2), ("e", 2)],
    );

    let typical = TileExposure::typical_seconds(&sample, &tiles);

    let ha = &typical[&Some("Ha".to_string())];
    assert_eq!(ha.get("tile-1"), Some(&300.0));
    // A light without an exposure time says nothing about the length of a frame.
    assert_eq!(ha.get("tile-2"), None);
    assert_eq!(typical[&Some("L".to_string())].get("tile-2"), Some(&120.0));
}
