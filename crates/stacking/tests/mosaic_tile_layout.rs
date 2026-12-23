//! Swift: `TileLayoutTests`.

mod mosaic_analysis_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use mosaic_analysis_support::{entry, point, url};
use stack_core::SkyCoordinate;
use stack_stacking::mosaic::tile_layout::{FramePosition, MosaicTile, TileLayout, TileSource};
use stack_stacking::time::Moment;
use stack_stacking::{FrameEntry, FrameGroup, FrameInfo, SessionFrame};

type Positions = BTreeMap<PathBuf, FramePosition>;

fn make(
    lights: &[FrameEntry],
    stored: &[MosaicTile],
    overrides: &BTreeMap<PathBuf, String>,
    positions: &Positions,
    side: Option<f64>,
) -> TileLayout {
    TileLayout::make(lights, stored, overrides, positions, side, &BTreeMap::new())
}

/// A 2 x 2 mosaic with panels 0.5 degrees apart (a field of 1 degree overlaps its neighbour by half), four lights per panel, each
/// pointing off by up to two arcminutes the way dither and centring errors do. Names: p<panel>-<n>.
const PANEL_OFFSETS: [(f64, f64); 4] =
    [(0.02, -0.03), (-0.03, 0.01), (0.01, 0.033), (-0.02, -0.02)];

fn panel_centers() -> Vec<SkyCoordinate> {
    let dec0: f64 = 40.0;
    [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)]
        .iter()
        .map(|(east, north)| point(150.0 + east / dec0.to_radians().cos(), dec0 + north))
        .collect()
}

fn panel_lights() -> (Vec<FrameEntry>, Positions) {
    let mut lights = Vec::new();
    let mut positions = Positions::new();
    for (panel, center) in panel_centers().iter().enumerate() {
        for (index, offset) in PANEL_OFFSETS.iter().enumerate() {
            let name = format!("p{panel}-{index}");
            lights.push(entry(&name, (panel * 10 + index) as u32));
            positions.insert(
                url(&name),
                FramePosition::Pointing(point(center.ra + offset.0, center.dec + offset.1)),
            );
        }
    }
    (lights, positions)
}

fn no_overrides() -> BTreeMap<PathBuf, String> {
    BTreeMap::new()
}

#[test]
fn four_panels_with_pointing_noise_make_four_tiles() {
    let (lights, positions) = panel_lights();

    let layout = make(&lights, &[], &no_overrides(), &positions, Some(1.0));

    assert_eq!(
        layout
            .tiles
            .iter()
            .map(|tile| tile.number)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert_eq!(
        layout
            .tiles
            .iter()
            .map(|tile| tile.id.as_str())
            .collect::<Vec<_>>(),
        ["tile-1", "tile-2", "tile-3", "tile-4"]
    );
    assert_eq!(layout.proposed, layout.tiles);
    assert!(layout.unplaced.is_empty());
    for panel in 0..4 {
        let tiles: BTreeSet<&String> = (0..4)
            .filter_map(|index| layout.tile_of.get(&url(&format!("p{panel}-{index}"))))
            .collect();
        assert_eq!(tiles.len(), 1, "panel {panel} is split");
    }
    assert_eq!(layout.tile_of.values().collect::<BTreeSet<_>>().len(), 4);
    assert!(
        layout
            .source
            .values()
            .all(|source| *source == TileSource::Pointing)
    );
}

#[test]
fn a_proposed_tile_sits_at_the_median_of_its_lights_not_at_the_first_one() {
    let lights = [entry("a", 0), entry("b", 1), entry("c", 2)];
    let positions = Positions::from([
        (url("a"), FramePosition::Pointing(point(150.00, 40.00))),
        (url("b"), FramePosition::Pointing(point(150.04, 40.02))),
        (url("c"), FramePosition::Pointing(point(150.02, 40.10))),
    ]);

    let layout = make(&lights, &[], &no_overrides(), &positions, Some(1.0));

    assert_eq!(layout.tiles.len(), 1);
    assert!((layout.tiles[0].center.ra - 150.02).abs() < 1e-9);
    assert!((layout.tiles[0].center.dec - 40.02).abs() < 1e-9);
}

#[test]
fn a_tile_across_zero_right_ascension_is_one_tile() {
    let lights = [entry("a", 0), entry("b", 1)];
    let positions = Positions::from([
        (url("a"), FramePosition::Pointing(point(359.99, 10.0))),
        (url("b"), FramePosition::Pointing(point(0.01, 10.0))),
    ]);

    let layout = make(&lights, &[], &no_overrides(), &positions, Some(1.0));

    assert_eq!(layout.tiles.len(), 1);
    assert!(layout.tiles[0].center.angular_separation(&point(0.0, 10.0)) < 1e-6);
}

#[test]
fn a_light_near_a_stored_tile_joins_it_and_the_centre_stays() {
    let (lights, positions) = panel_lights();
    let first = make(&lights, &[], &no_overrides(), &positions, Some(1.0));
    let stored = first.tiles.clone();
    // A later night centres 4 arcminutes off panel 2 (tile-2), still within the 0.25 degree radius.
    let mut all = lights.clone();
    all.push(entry("late", 59));
    let mut more = positions.clone();
    let centers = panel_centers();
    more.insert(
        url("late"),
        FramePosition::Solved(point(centers[1].ra + 0.05, centers[1].dec + 0.04)),
    );

    let layout = make(&all, &stored, &no_overrides(), &more, Some(1.0));

    assert_eq!(
        layout.tile_of.get(&url("late")).map(String::as_str),
        Some("tile-2")
    );
    assert_eq!(layout.source.get(&url("late")), Some(&TileSource::Solved));
    assert!(layout.proposed.is_empty());
    assert_eq!(layout.tiles, stored);
}

#[test]
fn a_light_out_of_reach_of_every_stored_tile_starts_the_next_number() {
    let stored = [
        MosaicTile::new("tile-1", 1, point(150.0, 40.0)),
        MosaicTile::new("tile-5", 5, point(151.0, 40.0)),
    ];
    let positions = Positions::from([(url("far"), FramePosition::Pointing(point(152.0, 41.0)))]);

    let layout = make(
        &[entry("far", 0)],
        &stored,
        &no_overrides(),
        &positions,
        Some(1.0),
    );

    assert_eq!(
        layout
            .proposed
            .iter()
            .map(|tile| tile.id.as_str())
            .collect::<Vec<_>>(),
        ["tile-6"]
    );
    assert_eq!(
        layout.tile_of.get(&url("far")).map(String::as_str),
        Some("tile-6")
    );
    assert_eq!(
        layout
            .tiles
            .iter()
            .map(|tile| tile.number)
            .collect::<Vec<_>>(),
        [1, 5, 6]
    );
}

#[test]
fn a_manual_override_beats_the_position() {
    let (lights, positions) = panel_lights();
    let stored = make(&lights, &[], &no_overrides(), &positions, Some(1.0)).tiles;
    let overrides = BTreeMap::from([(url("p0-0"), "tile-4".to_string())]);

    let layout = make(&lights, &stored, &overrides, &positions, Some(1.0));

    assert_eq!(
        layout.tile_of.get(&url("p0-0")).map(String::as_str),
        Some("tile-4")
    );
    assert_eq!(layout.source.get(&url("p0-0")), Some(&TileSource::Manual));
    assert_eq!(
        layout.tile_of.get(&url("p0-1")).map(String::as_str),
        Some("tile-1")
    );
}

#[test]
fn an_override_into_a_tile_that_is_not_stored_is_ignored() {
    let overrides = BTreeMap::from([(url("a"), "tile-9".to_string())]);
    let positions = Positions::from([(url("a"), FramePosition::Pointing(point(10.0, 10.0)))]);

    let layout = make(&[entry("a", 0)], &[], &overrides, &positions, Some(1.0));

    assert_eq!(
        layout.tile_of.get(&url("a")).map(String::as_str),
        Some("tile-1")
    );
    assert_eq!(layout.source.get(&url("a")), Some(&TileSource::Pointing));
}

#[test]
fn a_manually_placed_light_without_a_position_is_placed() {
    let stored = [MosaicTile::new("tile-1", 1, point(10.0, 10.0))];
    let overrides = BTreeMap::from([(url("a"), "tile-1".to_string())]);

    let layout = make(
        &[entry("a", 0)],
        &stored,
        &overrides,
        &Positions::new(),
        None,
    );

    assert_eq!(
        layout.tile_of.get(&url("a")).map(String::as_str),
        Some("tile-1")
    );
    assert!(layout.unplaced.is_empty());
}

#[test]
fn a_light_without_position_match_or_override_is_unplaced() {
    let lights = [entry("a", 1), entry("b", 0), entry("c", 2)];
    let positions = Positions::from([
        (url("a"), FramePosition::Pointing(point(10.0, 10.0))),
        (url("c"), FramePosition::None),
    ]);

    let layout = make(&lights, &[], &no_overrides(), &positions, Some(1.0));

    assert_eq!(layout.unplaced, [url("b"), url("c")]);
    assert_eq!(layout.tile_of.get(&url("b")), None);
    assert_eq!(layout.tiles.len(), 1);
}

#[test]
fn a_star_matched_light_takes_the_tile_of_its_anchor() {
    let (lights, positions) = panel_lights();
    let mut all = lights.clone();
    all.push(entry("shifted", 59));
    let mut more = positions.clone();
    more.insert(url("shifted"), FramePosition::Matched(url("p3-2")));

    let layout = make(&all, &[], &no_overrides(), &more, Some(1.0));

    assert!(layout.tile_of.contains_key(&url("shifted")));
    assert_eq!(
        layout.tile_of.get(&url("shifted")),
        layout.tile_of.get(&url("p3-2"))
    );
    assert_eq!(
        layout.source.get(&url("shifted")),
        Some(&TileSource::StarMatch)
    );
}

#[test]
fn a_match_to_a_light_without_a_tile_leaves_it_unplaced() {
    let lights = [entry("a", 0), entry("b", 1)];
    let positions = Positions::from([(url("b"), FramePosition::Matched(url("a")))]);

    let layout = make(&lights, &[], &no_overrides(), &positions, Some(1.0));

    assert_eq!(layout.unplaced, [url("a"), url("b")]);
    assert!(layout.tiles.is_empty());
}

#[test]
fn the_radius_is_a_quarter_of_the_field_within_three_arcminutes_and_thirty_five_percent_of_it() {
    assert!((TileLayout::radius_degrees(Some(1.0)) - 0.25).abs() < 1e-12);
    assert!((TileLayout::radius_degrees(Some(0.5)) - 0.125).abs() < 1e-12);
    // A quarter would be 2.4 arcminutes: the floor lifts it to 3.
    assert!((TileLayout::radius_degrees(Some(0.16)) - 0.05).abs() < 1e-12);
    // A field so small that the floor passes 0.35 of it: the cap wins.
    assert!((TileLayout::radius_degrees(Some(0.1)) - 0.035).abs() < 1e-12);
    assert!((TileLayout::radius_degrees(None) - 0.1).abs() < 1e-12);
    assert_eq!(
        TileLayout::radius_degrees(Some(0.0)),
        TileLayout::radius_degrees(None)
    );
    assert_eq!(
        TileLayout::radius_degrees(Some(f64::NAN)),
        TileLayout::FALLBACK_RADIUS_DEGREES
    );
}

#[test]
fn the_radius_decides_whether_two_pointings_are_one_tile() {
    let lights = [entry("a", 0), entry("b", 1)];
    let tiles = |degrees: f64, side: Option<f64>| -> usize {
        let positions = Positions::from([
            (url("a"), FramePosition::Pointing(point(150.0, 40.0))),
            (
                url("b"),
                FramePosition::Pointing(point(150.0, 40.0 + degrees)),
            ),
        ]);
        make(&lights, &[], &no_overrides(), &positions, side)
            .tiles
            .len()
    };

    // Radius 0.25 for a one degree field.
    assert_eq!(tiles(0.2, Some(1.0)), 1);
    assert_eq!(tiles(0.3, Some(1.0)), 2);
    // Without a field size the radius is 6 arcminutes.
    assert_eq!(tiles(0.09, None), 1);
    assert_eq!(tiles(0.12, None), 2);
}

#[test]
fn the_input_order_does_not_change_the_result() {
    let (lights, positions) = panel_lights();
    let expected = make(&lights, &[], &no_overrides(), &positions, Some(1.0));

    // A fixed set of permutations instead of a random shuffle: reversed, rotated and interleaved.
    let mut reversed = lights.clone();
    reversed.reverse();
    let mut rotated = lights.clone();
    rotated.rotate_left(7);
    let interleaved: Vec<FrameEntry> = lights
        .iter()
        .step_by(2)
        .chain(lights.iter().skip(1).step_by(2))
        .cloned()
        .collect();
    for shuffled in [reversed, rotated, interleaved] {
        assert_eq!(
            make(&shuffled, &[], &no_overrides(), &positions, Some(1.0)),
            expected
        );
    }
}

#[test]
fn lights_without_a_time_follow_the_ones_with_one_and_are_ordered_by_path() {
    let timed = entry("z", 5);
    let bare = |name: &str| {
        FrameEntry::new(
            &SessionFrame::new(
                url(name),
                FrameInfo {
                    width: 10,
                    height: 10,
                    channel_count: 1,
                    metadata: Default::default(),
                },
            ),
            FrameGroup::Lights,
        )
    };

    let order: Vec<PathBuf> =
        TileLayout::capture_order(&[bare("b"), bare("a"), timed], &BTreeMap::new())
            .into_iter()
            .map(|light| light.url)
            .collect();

    assert_eq!(order, [url("z"), url("a"), url("b")]);
}

#[test]
fn the_moments_passed_in_replace_the_header_time_for_the_order() {
    let early = entry("early", 0);
    let late = entry("late", 30);
    let moments: BTreeMap<PathBuf, Moment> =
        BTreeMap::from([(url("early"), 200), (url("late"), 100)]);

    let order: Vec<PathBuf> = TileLayout::capture_order(&[early, late], &moments)
        .into_iter()
        .map(|light| light.url)
        .collect();

    assert_eq!(order, [url("late"), url("early")]);
}

#[test]
fn a_tile_has_an_id_from_its_number_and_a_title_from_its_name_or_number() {
    assert_eq!(MosaicTile::id_for_number(3), "tile-3");
    let mut tile = MosaicTile::new("tile-3", 3, point(0.0, 0.0));
    assert_eq!(tile.title(), "Tile 3");
    tile.name = Some("Heart".into());
    assert_eq!(tile.title(), "Heart");
}
