//! Swift: `FramePositionsTests`. The Swift fixture saves measurements and plate solutions into files; here a [`FakeAnalysis`] holds them.
//! Not ported: `aSolutionOfAnotherStarListIsNotUsed` tests the star identity check of `PlateSolveStore`, which is the business of the
//! `MosaicAnalysis` implementation (SIDEREA-254), not of `FramePositions`.

mod mosaic_analysis_support;

use std::path::PathBuf;

use mosaic_analysis_support::{FakeAnalysis, frame_at, point, project, url};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_stacking::StarMatcher;
use stack_stacking::mosaic::frame_positions::FramePositions;
use stack_stacking::mosaic::reference_world::{StarMark, TilePlate};
use stack_stacking::mosaic::tile_layout::{FramePosition, MosaicTile, TileSource};
use stack_stacking::{FrameEntry, FrameGroup, FrameProject};

const WIDTH: usize = 2000;
const HEIGHT: usize = 1500;

/// Stars scattered over the frame by a fixed recipe, so a test sees the same sky every run. `seed` picks the sky.
fn sky(seed: u64, count: usize) -> Vec<(f64, f64)> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..count)
        .map(|_| {
            let x = 100.0 + next() * (WIDTH as f64 - 200.0);
            let y = 100.0 + next() * (HEIGHT as f64 - 200.0);
            (x, y)
        })
        .collect()
}

fn marks(stars: &[(f64, f64)], shift_x: f64, shift_y: f64) -> Vec<StarMark> {
    stars
        .iter()
        .map(|(x, y)| StarMark {
            x: x + shift_x,
            y: y + shift_y,
            fwhm: 3.0,
            elongation: 1.0,
        })
        .collect()
}

fn plate() -> TilePlate {
    TilePlate {
        wcs: Wcs {
            crval: point(83.8, -5.4),
            crpix: PixelPoint { x: 999.5, y: 749.5 },
            cd: Matrix {
                m11: -0.0009,
                m12: 0.0,
                m21: 0.0,
                m22: -0.0009,
            },
            sip: None,
        },
        rms_arcsec: 0.8,
    }
}

/// A project of lights with the analysis the Swift fixture stores next to them.
struct Fixture {
    project: FrameProject,
    analysis: FakeAnalysis,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            project: project(vec![]),
            analysis: FakeAnalysis::default(),
        }
    }

    /// Adds a light. `stars` are its measurement; `solved` also gives it a plate solution.
    fn add_light(
        &mut self,
        name: &str,
        minute: u32,
        pointing: Option<stack_core::SkyCoordinate>,
        stars: Option<Vec<StarMark>>,
        solved: bool,
    ) -> PathBuf {
        let file = url(name);
        let mut frame = frame_at(file.clone(), minute, WIDTH, HEIGHT);
        frame.info.metadata.pointing = pointing;
        self.project.session.restore(frame, FrameGroup::Lights);
        if let Some(stars) = stars {
            self.analysis.stars.insert(file.clone(), stars);
            if solved {
                self.analysis.plates.insert(file.clone(), plate());
            }
        }
        file
    }

    fn lights(&self) -> Vec<FrameEntry> {
        self.project.entries_in(FrameGroup::Lights)
    }
}

#[test]
fn a_stored_solution_beats_the_header_pointing_which_beats_nothing() {
    let mut fixture = Fixture::new();
    let stars = marks(&sky(1, 40), 0.0, 0.0);
    let pointing = point(10.0, 10.0);
    let solved = fixture.add_light("solved", 0, Some(pointing), Some(stars.clone()), true);
    let pointed = fixture.add_light("pointed", 1, Some(pointing), Some(stars.clone()), false);
    let nothing = fixture.add_light("nothing", 2, None, Some(stars), false);

    let positions = FramePositions::load(&fixture.lights(), &fixture.analysis);

    assert_eq!(
        positions.get(&solved),
        Some(&FramePosition::Solved(plate().wcs.center(WIDTH, HEIGHT)))
    );
    assert_eq!(
        positions.get(&pointed),
        Some(&FramePosition::Pointing(pointing))
    );
    assert_eq!(positions.get(&nothing), None);
}

#[test]
fn the_solved_field_gives_the_short_side_of_the_first_solved_light() {
    let mut fixture = Fixture::new();
    fixture.add_light("plain", 0, None, Some(marks(&sky(1, 40), 0.0, 0.0)), false);
    fixture.add_light("solved", 1, None, Some(marks(&sky(2, 40), 0.0, 0.0)), true);
    let lights = fixture.lights();

    let side = FramePositions::solved_field_short_side(&lights, &fixture.analysis);
    let (field_width, field_height) = plate().wcs.field_size(WIDTH, HEIGHT);

    assert_eq!(side, Some(field_width.min(field_height)));
    assert!((side.unwrap() - 1.35).abs() < 0.01);
    assert_eq!(
        FramePositions::solved_field_short_side(&lights[..1], &fixture.analysis),
        None
    );
}

#[test]
fn a_light_with_the_stars_of_an_anchor_is_matched_to_it_and_another_sky_is_not() {
    let mut fixture = Fixture::new();
    let anchor = fixture.add_light("anchor", 0, None, Some(marks(&sky(1, 40), 0.0, 0.0)), false);
    // Dithered: the same stars 7 px right and 4 px up, and a few of them lost.
    let all = sky(1, 40);
    let dithered = fixture.add_light(
        "dithered",
        1,
        None,
        Some(marks(&all[..35], 7.0, -4.0)),
        false,
    );
    let other = fixture.add_light("other", 2, None, Some(marks(&sky(2, 40), 0.0, 0.0)), false);
    let unmeasured = fixture.add_light("unmeasured", 3, None, None, false);
    let lights = fixture.lights();
    let (anchors, rest): (Vec<FrameEntry>, Vec<FrameEntry>) =
        lights.into_iter().partition(|light| light.url == anchor);

    let matched =
        FramePositions::match_stars(&rest, &anchors, &fixture.analysis, &StarMatcher::default());

    assert_eq!(
        matched.get(&dithered),
        Some(&FramePosition::Matched(anchor))
    );
    assert_eq!(matched.get(&other), None);
    assert_eq!(matched.get(&unmeasured), None);
}

#[test]
fn a_light_takes_the_anchor_with_the_most_shared_stars() {
    let mut fixture = Fixture::new();
    let all = sky(3, 60);
    // The neighbour panel shares half of the light's stars and was captured closer in time; only the count of shared stars picks the
    // own panel.
    fixture.add_light(
        "neighbour",
        1,
        None,
        Some(marks(&all[..20], 0.0, 0.0)),
        false,
    );
    let own = fixture.add_light("own", 0, None, Some(marks(&all[..40], 0.0, 0.0)), false);
    let light = fixture.add_light("light", 2, None, Some(marks(&all[..40], 3.0, 2.0)), false);
    let (lights, anchors): (Vec<FrameEntry>, Vec<FrameEntry>) = fixture
        .lights()
        .into_iter()
        .partition(|entry| entry.url == light);

    let matched = FramePositions::match_stars(
        &lights,
        &anchors,
        &fixture.analysis,
        &StarMatcher::default(),
    );

    assert_eq!(matched.get(&light), Some(&FramePosition::Matched(own)));
}

#[test]
fn the_layout_places_an_unpointed_light_by_its_stars_in_the_tile_of_its_anchor() {
    let mut fixture = Fixture::new();
    let west_sky = sky(11, 40);
    let east_sky = sky(12, 40);
    let west = fixture.add_light(
        "west",
        0,
        Some(point(150.0, 40.0)),
        Some(marks(&west_sky, 0.0, 0.0)),
        false,
    );
    let east = fixture.add_light(
        "east",
        1,
        Some(point(151.0, 40.0)),
        Some(marks(&east_sky, 0.0, 0.0)),
        false,
    );
    // Later frames carry no pointing; one shows the east panel's stars, one has no measurement at all.
    let late = fixture.add_light("late", 30, None, Some(marks(&east_sky, -5.0, 6.0)), false);
    let blind = fixture.add_light("blind", 31, None, None, false);

    let layout = FramePositions::layout_of(&fixture.project, &fixture.analysis);

    assert_eq!(layout.tiles.len(), 2);
    assert_eq!(
        layout.tile_of.get(&west).map(String::as_str),
        Some("tile-1")
    );
    assert_eq!(
        layout.tile_of.get(&east).map(String::as_str),
        Some("tile-2")
    );
    assert_eq!(
        layout.tile_of.get(&late).map(String::as_str),
        Some("tile-2")
    );
    assert_eq!(layout.source.get(&late), Some(&TileSource::StarMatch));
    assert_eq!(layout.unplaced, [blind]);
}

#[test]
fn the_layout_prefers_the_tiles_last_reference_as_anchor_when_it_has_stars() {
    let mut fixture = Fixture::new();
    let first = fixture.add_light(
        "first",
        0,
        Some(point(150.0, 40.0)),
        Some(marks(&sky(21, 40), 0.0, 0.0)),
        false,
    );
    let second = fixture.add_light(
        "second",
        1,
        Some(point(150.01, 40.0)),
        Some(marks(&sky(22, 40), 0.0, 0.0)),
        false,
    );
    // The frame without pointing shows the second light's sky, which is not the first light's.
    let late = fixture.add_light("late", 30, None, Some(marks(&sky(22, 40), 4.0, 4.0)), false);
    let mut tile = MosaicTile::new("tile-1", 1, point(150.0, 40.0));
    tile.last_reference = Some(second.clone());
    fixture.project.tiles = vec![tile];

    let layout = FramePositions::layout_of(&fixture.project, &fixture.analysis);

    assert_eq!(
        layout.tile_of.get(&first).map(String::as_str),
        Some("tile-1")
    );
    assert_eq!(
        layout.tile_of.get(&second).map(String::as_str),
        Some("tile-1")
    );
    assert_eq!(
        layout.tile_of.get(&late).map(String::as_str),
        Some("tile-1")
    );
    assert_eq!(layout.source.get(&late), Some(&TileSource::StarMatch));
}
