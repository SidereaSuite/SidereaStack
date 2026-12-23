//! Swift: `MosaicOverviewTests` (the parts that need no analysis store; `typical_seconds` is tested in `mosaic_tile_exposure.rs`) and
//! the tile cases of `FrameTableTileTests` as far as `frame_table.rs` has them.

mod mosaic_analysis_support;
mod mosaic_support;

use std::collections::BTreeMap;
use std::path::PathBuf;

use mosaic_analysis_support::{FakeAnalysis, entry, frame, point, project, url};
use mosaic_support::footprint;
use stack_stacking::StarMatcher;
use stack_stacking::frame_table::FrameTile;
use stack_stacking::mosaic::overview::{MosaicMap, unmatched_frames};
use stack_stacking::mosaic::reference_world::StarMark;
use stack_stacking::mosaic::tile_layout::{MosaicTile, TileLayout};
use stack_stacking::{FrameGroup, SessionFrame};

fn two_tile_layout(assignments: &[(&str, i64)], names: &[(i64, &str)]) -> TileLayout {
    let tiles: Vec<MosaicTile> = (1..=2)
        .map(|number| {
            let mut tile = MosaicTile::new(
                format!("tile-{number}"),
                number,
                point(number as f64 * 10.0, 0.0),
            );
            tile.name = names
                .iter()
                .find(|(n, _)| *n == number)
                .map(|(_, name)| name.to_string());
            tile
        })
        .collect();
    let overrides: BTreeMap<PathBuf, String> = assignments
        .iter()
        .map(|(name, tile)| (url(name), format!("tile-{tile}")))
        .collect();
    let lights: Vec<_> = ["a", "b", "c"].iter().map(|name| entry(name, 0)).collect();
    TileLayout::make(
        &lights,
        &tiles,
        &overrides,
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
    )
}

#[test]
fn the_frames_table_gets_the_tile_title_and_whether_the_user_chose_it() {
    let tiles = two_tile_layout(&[("a", 1), ("b", 2)], &[(2, "North")]);

    let by_light = tiles.frame_tiles();

    assert_eq!(
        by_light.get(&url("a")),
        Some(&FrameTile {
            id: "tile-1".into(),
            title: "Tile 1".into(),
            is_manual: true
        })
    );
    assert_eq!(
        by_light.get(&url("b")),
        Some(&FrameTile {
            id: "tile-2".into(),
            title: "North".into(),
            is_manual: true
        })
    );
    assert_eq!(by_light.get(&url("c")), None);
}

#[test]
fn a_light_placed_by_its_position_is_not_manual() {
    use stack_stacking::mosaic::tile_layout::FramePosition;
    let lights = [entry("a", 0)];
    let positions = BTreeMap::from([(url("a"), FramePosition::Pointing(point(10.0, 10.0)))]);
    let tiles = TileLayout::make(
        &lights,
        &[],
        &BTreeMap::new(),
        &positions,
        None,
        &BTreeMap::new(),
    );

    assert!(!tiles.frame_tiles()[&url("a")].is_manual);
}

#[test]
fn the_map_puts_each_tile_where_it_lies_on_the_canvas() {
    let reference = footprint("a", 0, 0, 1000, 800);
    let right = footprint("b", 700, 100, 1000, 800);

    let map = MosaicMap::make(&[reference.clone(), right], "a").expect("a map");

    assert!(map.width == 1700 && map.height == 900);
    let first = map
        .outlines
        .iter()
        .find(|outline| outline.tile == "a")
        .unwrap();
    let second = map
        .outlines
        .iter()
        .find(|outline| outline.tile == "b")
        .unwrap();
    assert_eq!(first.corners.len(), 4);
    // The reference tile sits at the canvas' top left, the other one 700 px to the right and 100 px down.
    assert!((first.corners[0].x + 0.5).abs() < 0.01 && (first.corners[0].y + 0.5).abs() < 0.01);
    assert!(
        (second.corners[0].x - 699.5).abs() < 0.01 && (second.corners[0].y - 99.5).abs() < 0.01
    );
    assert!(
        (second.corners[2].x - 1699.5).abs() < 0.01 && (second.corners[2].y - 899.5).abs() < 0.01
    );
    assert!(MosaicMap::make(&[reference], "b").is_none());
}

#[test]
fn a_light_whose_stars_do_not_match_its_tiles_reference_is_unmatched() {
    // 40 stars of one fixed sky, shifted for the light that matches and another sky for the one that does not.
    let mut state: u64 = 12345;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut sky = |count: usize| -> Vec<(f64, f64)> {
        (0..count)
            .map(|_| (100.0 + next() * 1800.0, 100.0 + next() * 1300.0))
            .collect()
    };
    let (own_sky, other_sky) = (sky(40), sky(40));
    let marks = |stars: &[(f64, f64)], shift: f64| -> Vec<StarMark> {
        stars
            .iter()
            .map(|(x, y)| StarMark {
                x: x + shift,
                y: *y,
                fwhm: 3.0,
                elongation: 1.0,
            })
            .collect()
    };
    let sample = project(
        ["ref", "same", "other", "blind"]
            .iter()
            .map(|name| (frame(name, 0), FrameGroup::Lights))
            .collect(),
    );
    let mut analysis = FakeAnalysis::default();
    analysis.stars.insert(url("ref"), marks(&own_sky, 0.0));
    analysis.stars.insert(url("same"), marks(&own_sky, 5.0));
    analysis.stars.insert(url("other"), marks(&other_sky, 0.0));
    let overrides: BTreeMap<PathBuf, String> = ["ref", "same", "other", "blind"]
        .iter()
        .map(|name| (url(name), "tile-1".to_string()))
        .collect();
    let layout = TileLayout::make(
        &sample.entries_in(FrameGroup::Lights),
        &[MosaicTile::new("tile-1", 1, point(10.0, 10.0))],
        &overrides,
        &BTreeMap::new(),
        None,
        &BTreeMap::new(),
    );
    let lights: Vec<SessionFrame> = sample.session[FrameGroup::Lights].to_vec();

    let unmatched = unmatched_frames(
        &layout,
        &BTreeMap::from([("tile-1".to_string(), url("ref"))]),
        &lights,
        &analysis,
        &StarMatcher::default(),
    );

    // The light with another sky cannot be aligned; one without a measurement is not judged.
    assert_eq!(
        unmatched,
        BTreeMap::from([("tile-1".to_string(), vec![url("other")])])
    );
}
