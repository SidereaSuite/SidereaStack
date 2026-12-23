//! Port of Swift's `MosaicChecksTests` (SIDEREA-255).

mod mosaic_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use mosaic_support::{footprint, sky, wcs};
use stack_core::SkyCoordinate;
use stack_stacking::mosaic::TileId;
use stack_stacking::mosaic::checks::{
    MosaicCheck, MosaicCheckTile, MosaicChecks, Severity, SolveFailure, TileSolveState,
};
use stack_stacking::mosaic::grid::{MosaicGrid, TileFootprint};
use stack_stacking::mosaic::settings::MosaicLimits;

type FilterMap<T> = BTreeMap<Option<String>, T>;

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn tiles(ids: &[String]) -> Vec<MosaicCheckTile> {
    ids.iter()
        .enumerate()
        .map(|(index, id)| MosaicCheckTile {
            id: id.clone(),
            title: format!("Tile {}", index + 1),
        })
        .collect()
}

#[derive(Default)]
struct Options {
    solves: BTreeMap<TileId, TileSolveState>,
    filter_tiles: FilterMap<BTreeSet<TileId>>,
    channels: FilterMap<BTreeSet<usize>>,
    unplaced: Vec<PathBuf>,
    unmatched: BTreeMap<TileId, Vec<PathBuf>>,
    limits: Option<MosaicLimits>,
    names: Option<Vec<String>>,
}

/// Runs the checks with every tile solved unless `solves` says otherwise.
fn run(footprints: &[TileFootprint], options: Options) -> Vec<MosaicCheck> {
    let names = options.names.unwrap_or_else(|| {
        footprints
            .iter()
            .map(|footprint| footprint.tile.clone())
            .collect()
    });
    let mut states: BTreeMap<TileId, TileSolveState> = names
        .iter()
        .map(|id| (id.clone(), TileSolveState::Solved))
        .collect();
    states.extend(options.solves);
    MosaicChecks::run(
        &tiles(&names),
        names.first().map(String::as_str),
        &states,
        footprints,
        &options.filter_tiles,
        &options.channels,
        &options.unplaced,
        &options.unmatched,
        options.limits.unwrap_or_default(),
    )
}

fn plain(footprints: &[TileFootprint]) -> Vec<MosaicCheck> {
    run(footprints, Options::default())
}

fn with_severity(checks: &[MosaicCheck], severity: Severity) -> Vec<MosaicCheck> {
    checks
        .iter()
        .filter(|check| check.severity == severity)
        .cloned()
        .collect()
}

fn errors(checks: &[MosaicCheck]) -> Vec<MosaicCheck> {
    with_severity(checks, Severity::Error)
}

fn warnings(checks: &[MosaicCheck]) -> Vec<MosaicCheck> {
    with_severity(checks, Severity::Warning)
}

fn tiles_of(checks: &[MosaicCheck]) -> Vec<Vec<String>> {
    checks.iter().map(|check| check.tiles.clone()).collect()
}

fn fp(id: &str, x: i64, y: i64) -> TileFootprint {
    footprint(id, x, y, 1000, 800)
}

/// Two tiles of 1000 x 800 px side by side with a 25 % overlap: canvas 1750 x 800.
fn pair() -> Vec<TileFootprint> {
    vec![fp("a", 0, 0), fp("b", 750, 0)]
}

fn with(mut footprints: Vec<TileFootprint>, more: Vec<TileFootprint>) -> Vec<TileFootprint> {
    footprints.extend(more);
    footprints
}

fn set<T: Ord>(values: impl IntoIterator<Item = T>) -> BTreeSet<T> {
    values.into_iter().collect()
}

fn state_map(entries: &[(&str, TileSolveState)]) -> BTreeMap<TileId, TileSolveState> {
    entries
        .iter()
        .map(|(id, state)| (id.to_string(), state.clone()))
        .collect()
}

fn url(path: &str) -> PathBuf {
    PathBuf::from(path)
}

#[test]
fn a_healthy_pair_has_no_check_at_all() {
    assert!(plain(&pair()).is_empty());
}

// MARK: Tile count and solutions

#[test]
fn fewer_than_two_tiles_is_an_error() {
    let checks = plain(&[fp("a", 0, 0)]);
    assert_eq!(errors(&checks).len(), 1);
    let empty = MosaicChecks::run(
        &[],
        None,
        &BTreeMap::new(),
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        &[],
        &BTreeMap::new(),
        MosaicLimits::default(),
    );
    assert_eq!(errors(&empty).len(), 1);
}

#[test]
fn every_tile_without_a_solved_reference_is_an_error_of_its_own() {
    let states = state_map(&[
        ("b", TileSolveState::NotMeasured),
        ("c", TileSolveState::Waiting),
        ("d", TileSolveState::Solving),
        (
            "e",
            TileSolveState::Failed(SolveFailure {
                reason: "not-enough-stars".into(),
                stars: Some(3),
                quads_tried: None,
            }),
        ),
    ]);
    let footprints = with(
        pair(),
        ["c", "d", "e"].iter().map(|id| fp(id, 1500, 0)).collect(),
    );
    let found = errors(&run(
        &footprints,
        Options {
            solves: states,
            names: Some(ids(&["a", "b", "c", "d", "e"])),
            ..Options::default()
        },
    ));
    assert_eq!(
        tiles_of(&found),
        vec![ids(&["b"]), ids(&["c"]), ids(&["d"]), ids(&["e"])]
    );
    let messages: BTreeSet<&String> = found.iter().map(|check| &check.message).collect();
    assert_eq!(messages.len(), 4);
}

#[test]
fn a_solve_that_found_no_match_adds_the_hint_about_small_fields() {
    let solves = |failure: SolveFailure| Options {
        solves: state_map(&[("b", TileSolveState::Failed(failure))]),
        ..Options::default()
    };
    let no_match = run(
        &pair(),
        solves(SolveFailure {
            reason: "no-match".into(),
            stars: None,
            quads_tried: Some(40),
        }),
    );
    let timed_out = run(&pair(), solves(SolveFailure::new("timed-out")));
    let first = errors(&no_match)[0].message.clone();
    let second = errors(&timed_out)[0].message.clone();
    assert!(first.contains("0.7"), "{first}");
    assert!(!second.contains("0.7"), "{second}");
}

#[test]
fn an_unsolved_tile_does_not_take_part_in_the_surface() {
    // "c" would be isolated and enlarge the canvas beyond the limit, but it has no solution: only its own error remains.
    let far = fp("c", 90_000, 0);
    let checks = run(
        &with(pair(), vec![far]),
        Options {
            solves: state_map(&[("c", TileSolveState::NotMeasured)]),
            limits: Some(MosaicLimits {
                maximum_pixels: 1_750_000,
                ..MosaicLimits::default()
            }),
            ..Options::default()
        },
    );
    assert_eq!(tiles_of(&errors(&checks)), vec![ids(&["c"])]);
}

#[test]
fn a_tile_too_far_from_the_rest_is_an_error() {
    let mut far_wcs = wcs(0, 0, 0.0);
    far_wcs.crval = SkyCoordinate::new(sky().ra + 120.0, 0.0);
    let far = TileFootprint {
        tile: "c".into(),
        width: 1000,
        height: 800,
        wcs: far_wcs,
    };
    let found = errors(&plain(&with(pair(), vec![far])));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].tiles, ids(&["c"]));
}

// MARK: Limits

#[test]
fn the_limits_are_200_megapixels_and_2_point_4_gigabytes() {
    assert_eq!(MosaicLimits::default().maximum_pixels, 200_000_000);
    assert_eq!(MosaicLimits::default().maximum_result_bytes, 2_400_000_000);
}

#[test]
fn limits_from_a_memory_size_hold_an_rgb_image_of_that_size() {
    // The default 2.4 GB is the default 200 MP: 3 channels of 4 bytes each.
    assert_eq!(
        MosaicLimits::with_result_bytes(2_400_000_000),
        MosaicLimits::default()
    );
    let larger = MosaicLimits::with_result_bytes(8_000_000_000);
    assert_eq!(larger.maximum_result_bytes, 8_000_000_000);
    assert_eq!(larger.maximum_pixels, 666_666_666);
}

fn grouped(value: usize) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[test]
fn a_canvas_exactly_at_the_pixel_limit_is_allowed_and_one_row_more_is_not() {
    let grid = MosaicGrid::make(&pair(), "a").unwrap();
    let limits = |pixels: usize| Options {
        limits: Some(MosaicLimits {
            maximum_pixels: pixels as i64,
            ..MosaicLimits::default()
        }),
        ..Options::default()
    };
    assert!(errors(&run(&pair(), limits(grid.pixel_count()))).is_empty());
    // One row less allowed is the same as a canvas one row too tall.
    let blocked = errors(&run(&pair(), limits(grid.pixel_count() - grid.width)));
    assert_eq!(blocked.len(), 1);
    assert!(blocked[0].tiles.is_empty());
    assert!(
        blocked[0].message.contains(&grouped(grid.width)),
        "message: {}",
        blocked[0].message
    );
}

#[test]
fn the_result_bytes_of_all_filters_add_up_and_the_limit_is_inclusive() {
    let pixels = MosaicGrid::make(&pair(), "a").unwrap().pixel_count() as i64;
    let mono: FilterMap<BTreeSet<usize>> = [
        (Some("L".to_string()), set([1])),
        (Some("R".to_string()), set([1])),
    ]
    .into_iter()
    .collect();
    let colour: FilterMap<BTreeSet<usize>> = [(None, set([3]))].into_iter().collect();
    let two = pixels * 4 * 2;
    let one = pixels * 12;
    let check = |channels: &FilterMap<BTreeSet<usize>>, bytes: i64| {
        errors(&run(
            &pair(),
            Options {
                channels: channels.clone(),
                limits: Some(MosaicLimits {
                    maximum_result_bytes: bytes,
                    ..MosaicLimits::default()
                }),
                ..Options::default()
            },
        ))
        .len()
    };
    assert_eq!(check(&mono, two), 0);
    assert_eq!(check(&mono, two - 1), 1);
    assert_eq!(check(&colour, one), 0);
    assert_eq!(check(&colour, one - 1), 1);
}

// MARK: Hanging together

#[test]
fn a_tile_that_overlaps_no_other_is_an_error_and_the_joined_ones_are_not() {
    let found = errors(&plain(&with(pair(), vec![fp("c", 4000, 0)])));
    assert_eq!(tiles_of(&found), vec![ids(&["c"])]);
}

#[test]
fn tiles_that_touch_only_at_a_corner_are_not_joined() {
    let found = errors(&plain(&with(pair(), vec![fp("c", 1750, 790)])));
    assert_eq!(tiles_of(&found), vec![ids(&["c"])]);
}

#[test]
fn a_second_group_of_joined_tiles_is_cut_off_from_the_reference() {
    let footprints = with(pair(), vec![fp("c", 4000, 0), fp("d", 4750, 0)]);
    let found = errors(&plain(&footprints));
    assert_eq!(tiles_of(&found), vec![ids(&["c"]), ids(&["d"])]);
    // "c" overlaps "d", so the text differs from the one of a tile that overlaps nobody.
    let alone = errors(&plain(&with(pair(), vec![fp("c", 4000, 0)])));
    assert_ne!(found[0].message, alone[0].message);
}

#[test]
fn a_chain_of_overlaps_joins_the_end_tiles_too() {
    let chain = vec![fp("a", 0, 0), fp("b", 750, 0), fp("c", 1500, 0)];
    assert!(errors(&plain(&chain)).is_empty());
}

#[test]
fn a_thin_overlap_is_a_warning_for_the_two_tiles() {
    // 4000 x 3000 px tiles share a strip of 100 px: enough to join them, 2.5 % of a tile.
    let thin = vec![
        footprint("a", 0, 0, 4000, 3000),
        footprint("b", 3900, 0, 4000, 3000),
    ];
    let checks = plain(&thin);
    assert!(errors(&checks).is_empty());
    assert_eq!(warnings(&checks).len(), 1);
    assert_eq!(
        set(warnings(&checks)[0].tiles.clone()),
        set(ids(&["a", "b"]))
    );
    let wide = vec![
        footprint("a", 0, 0, 4000, 3000),
        footprint("b", 3000, 0, 4000, 3000),
    ];
    assert!(plain(&wide).is_empty());
}

// MARK: Gaps

/// A ring of eight 1000 x 1000 px tiles in a 3 x 3 pattern without the middle one: a hole of 600 x 600 px (20' x 20').
fn ring(with_middle: bool) -> Vec<TileFootprint> {
    let mut footprints = Vec::new();
    for row in 0..3 {
        for column in 0..3 {
            if with_middle || !(row == 1 && column == 1) {
                footprints.push(footprint(
                    &format!("t{row}{column}"),
                    column * 800,
                    row * 800,
                    1000,
                    1000,
                ));
            }
        }
    }
    footprints
}

#[test]
fn a_hole_inside_the_mosaic_is_a_warning_with_its_size_and_the_tiles_around_it() {
    let checks = plain(&ring(false));
    assert!(errors(&checks).is_empty());
    let found = warnings(&checks);
    assert_eq!(found.len(), 1);
    let hole = &found[0];
    assert!(hole.message.contains("20"), "message: {}", hole.message);
    assert!(hole.tiles.len() >= 4);
}

#[test]
fn a_filled_ring_has_no_gap_and_an_edge_notch_is_no_hole() {
    assert!(plain(&ring(true)).is_empty());
    // Without a corner tile the canvas has an empty corner, which reaches the edge and is not enclosed.
    let notched: Vec<TileFootprint> = ring(true)
        .into_iter()
        .filter(|footprint| footprint.tile != "t22")
        .collect();
    assert!(warnings(&plain(&notched)).is_empty());
}

// MARK: Filters, channels, lights

#[test]
fn a_filter_that_misses_a_tile_is_a_warning_naming_that_tile() {
    let three = with(pair(), vec![fp("c", 1500, 0)]);
    let checks = run(
        &three,
        Options {
            filter_tiles: [
                (Some("L".to_string()), set(ids(&["a", "b", "c"]))),
                (Some("R".to_string()), set(ids(&["a", "b"]))),
            ]
            .into_iter()
            .collect(),
            ..Options::default()
        },
    );
    let found = warnings(&checks);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].tiles, ids(&["c"]));
    assert!(found[0].message.contains('R'));
}

#[test]
fn mixed_channel_counts_in_one_filter_are_an_error() {
    let checks = run(
        &pair(),
        Options {
            channels: [
                (Some("L".to_string()), set([1, 3])),
                (Some("R".to_string()), set([1])),
            ]
            .into_iter()
            .collect(),
            ..Options::default()
        },
    );
    let found = errors(&checks);
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains('L'));
}

#[test]
fn lights_without_a_tile_are_an_info_that_names_them() {
    let lost: Vec<PathBuf> = (1..=3).map(|n| url(&format!("/lights/{n}.fits"))).collect();
    for frames in [lost.clone(), lost[..1].to_vec()] {
        let checks = run(
            &pair(),
            Options {
                unplaced: frames.clone(),
                ..Options::default()
            },
        );
        let severities: Vec<Severity> = checks.iter().map(|check| check.severity).collect();
        assert_eq!(severities, vec![Severity::Info]);
        assert_eq!(checks[0].frames, frames);
    }
    let many = run(
        &pair(),
        Options {
            unplaced: lost.clone(),
            ..Options::default()
        },
    );
    let one = run(
        &pair(),
        Options {
            unplaced: lost[..1].to_vec(),
            ..Options::default()
        },
    );
    assert_ne!(many[0].message, one[0].message);
    assert!(one[0].message.starts_with("1 light is in no tile"));
    assert!(many[0].message.starts_with("3 lights are in no tile"));
}

#[test]
fn frames_without_common_stars_are_a_warning_for_their_tile() {
    let stray = vec![url("/lights/9.fits")];
    let checks = run(
        &pair(),
        Options {
            unmatched: [("b".to_string(), stray.clone())].into_iter().collect(),
            ..Options::default()
        },
    );
    let severities: Vec<Severity> = checks.iter().map(|check| check.severity).collect();
    assert_eq!(severities, vec![Severity::Warning]);
    assert_eq!(checks[0].tiles, ids(&["b"]));
    assert_eq!(checks[0].frames, stray);
}

// MARK: Order and use

#[test]
fn errors_come_first_then_warnings_then_info() {
    let checks = run(
        &with(ring(false), vec![fp("far", 30_000, 0)]),
        Options {
            unplaced: vec![url("/lights/1.fits")],
            unmatched: [("t00".to_string(), vec![url("/lights/2.fits")])]
                .into_iter()
                .collect(),
            ..Options::default()
        },
    );
    let severities: Vec<Severity> = checks.iter().map(|check| check.severity).collect();
    for wanted in [Severity::Error, Severity::Warning, Severity::Info] {
        assert!(severities.contains(&wanted), "{severities:?}");
    }
    let mut ordered = Vec::new();
    for wanted in [Severity::Error, Severity::Warning, Severity::Info] {
        ordered.extend(severities.iter().copied().filter(|s| *s == wanted));
    }
    assert_eq!(severities, ordered);
}

#[test]
fn the_blocking_message_is_the_first_error_or_none() {
    let broken = run(
        &pair(),
        Options {
            solves: state_map(&[("b", TileSolveState::NotMeasured)]),
            ..Options::default()
        },
    );
    assert_eq!(
        MosaicChecks::blocking_message(&broken),
        Some(errors(&broken)[0].message.clone())
    );
    let fine = run(
        &pair(),
        Options {
            unplaced: vec![url("/lights/1.fits")],
            ..Options::default()
        },
    );
    assert_eq!(MosaicChecks::blocking_message(&fine), None);
}
