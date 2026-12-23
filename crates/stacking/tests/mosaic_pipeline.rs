//! Port of Swift's `PipelineMosaicTests` (SIDEREA-156 step 8, SIDEREA-255): the stacking pipeline in mosaic mode. Two tiles of a
//! synthetic star field, 60 pixels apart on the sky, are stacked for real; the plate solutions of the tiles' references come from a
//! fake [`MosaicAnalysis`] (a solve needs a sky and seconds).
//!
//! Differences from Swift: a step reports its English name (Swift's log name carries the tile id: "Calibrate · Tile 1", here
//! "Calibrate · Tile 1"), so the events are matched by "Tile 1"; the fake analysis holds the plates, scores and marks the Swift
//! test saves into the stores; there is no Analyze step, so no step is filtered out of the events.

mod common;
mod pipeline_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TempDir;
use pipeline_support::{Events, session_of};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, SkyCoordinate, StarDetector};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::mosaic::reference_world::{
    MosaicAnalysis, ReferenceWorld, StarMark, TilePlate,
};
use stack_stacking::mosaic::settings::{MosaicLimits, MosaicSettings};
use stack_stacking::mosaic::tile_layout::{MosaicTile, TileLayout};
use stack_stacking::sessions::CaptureScope;
use stack_stacking::stack_basis::{BasisCalibration, BasisGroup, StackBasis};
use stack_stacking::stack_variant::{StackVariant, StackVariantRun};
use stack_stacking::stacking_log_header::StackingLogHeader;
use stack_stacking::stacking_pipeline::{StackedResult, StackingPipeline};
use stack_stacking::stacking_session::StackingSession;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::step::{StackingStep, StepLabel, StepTile};
use stack_stacking::tile_stack_step::TileStackStep;

const TILE_WIDTH: usize = 96;
const TILE_HEIGHT: usize = 72;
/// Tile B lies this many pixels to the right of tile A.
const TILE_SHIFT: f64 = 60.0;

fn tile_a_wcs() -> Wcs {
    Wcs {
        crval: SkyCoordinate::new(80.0, -5.4),
        crpix: PixelPoint { x: 47.5, y: 35.5 },
        cd: Matrix {
            m11: -0.0009,
            m12: 0.0,
            m21: 0.0,
            m22: -0.0009,
        },
        sip: None,
    }
}

/// Tile B's solution: the same raster, its centre where pixel (47.5 + 60, 35.5) of tile A is.
fn tile_b_wcs() -> Wcs {
    let a = tile_a_wcs();
    Wcs {
        crval: a.sky_coordinate(PixelPoint {
            x: 47.5 + TILE_SHIFT,
            y: 35.5,
        }),
        ..a
    }
}

fn plate(wcs: Wcs) -> TilePlate {
    TilePlate {
        wcs,
        rms_arcsec: 0.8,
    }
}

struct SkyStar {
    x: f64,
    y: f64,
    amplitude: f32,
}

/// Stars of the sky in tile A's pixels, from x = 8 to 148.
fn sky_stars() -> Vec<SkyStar> {
    let mut state: u64 = 11;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    (0..34)
        .map(|_| SkyStar {
            x: 8.0 + next() * 140.0,
            y: 10.0 + next() * (TILE_HEIGHT - 20) as f64,
            amplitude: (0.2 + 0.5 * next()) as f32,
        })
        .collect()
}

fn tile_light(offset_x: f64, dither: (f64, f64), seed: u64, filter: Option<&str>) -> ImageBuffer {
    let mut pixels = vec![0.12f32; TILE_WIDTH * TILE_HEIGHT];
    let mut noise = seed;
    let visible: Vec<SkyStar> = sky_stars()
        .into_iter()
        .map(|star| SkyStar {
            x: star.x - offset_x + dither.0,
            y: star.y + dither.1,
            amplitude: star.amplitude,
        })
        .collect();
    for y in 0..TILE_HEIGHT {
        for x in 0..TILE_WIDTH {
            noise = noise
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let mut value =
                0.02 * (((noise >> 11) as f64 + 0.5) / (1u64 << 53) as f64 - 0.5) as f32;
            for star in &visible {
                let dx = x as f64 - star.x;
                let dy = y as f64 - star.y;
                if dx.abs() < 8.0 && dy.abs() < 8.0 {
                    value +=
                        star.amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                }
            }
            pixels[y * TILE_WIDTH + x] += value;
        }
    }
    ImageBuffer::new(TILE_WIDTH, TILE_HEIGHT, 1, pixels)
        .expect("an image")
        .with_metadata(ImageMetadata {
            exposure_time: Some(60.0),
            frame_type: Some(FrameType::Light),
            filter: filter.map(str::to_string),
            ..ImageMetadata::default()
        })
}

/// What the stores of the Analyze step hold: the plate solutions, the scores of the assessment and the lights it marked.
#[derive(Debug, Default, Clone)]
struct StoredAnalysis {
    plates: BTreeMap<PathBuf, TilePlate>,
    scores: BTreeMap<PathBuf, f64>,
    marked: BTreeSet<PathBuf>,
}

impl MosaicAnalysis for StoredAnalysis {
    fn world(&self, frame: &Path, _width: usize, _height: usize) -> Option<ReferenceWorld> {
        Some(ReferenceWorld::new(
            frame.to_path_buf(),
            self.plates.get(frame)?.clone(),
        ))
    }

    fn is_usable_reference(&self, frame: &Path) -> bool {
        !self.marked.contains(frame)
    }

    fn stars(&self, _frame: &Path) -> Option<Vec<StarMark>> {
        None
    }

    fn best_reference(&self, frames: &[PathBuf]) -> Option<PathBuf> {
        let mut best: Option<(&PathBuf, f64)> = None;
        for frame in frames.iter().filter(|frame| !self.marked.contains(*frame)) {
            let Some(&score) = self.scores.get(frame) else {
                continue;
            };
            if best.is_none_or(|(_, current)| score > current) {
                best = Some((frame, score));
            }
        }
        best.map(|(frame, _)| frame.clone())
    }
}

/// Lights of two tiles (and optionally two filters) in one folder, their solutions known.
struct Fixture {
    root: TempDir,
    analysis: StoredAnalysis,
    /// By tile (1 and 2) and filter: the written lights, the first of each unshifted.
    lights: BTreeMap<u32, BTreeMap<Option<String>, Vec<PathBuf>>>,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture::with(&[None], 3, 3)
    }

    fn with(filters: &[Option<&str>], frames_a: usize, frames_b: usize) -> Fixture {
        let root = TempDir::new();
        let mut fixture = Fixture {
            root,
            analysis: StoredAnalysis::default(),
            lights: BTreeMap::new(),
        };
        let dithers = [
            (0.0, 0.0),
            (2.5, -1.5),
            (-3.0, 2.0),
            (1.0, 3.5),
            (-1.5, -2.5),
        ];
        for (tile, count) in [(1u32, frames_a), (2, frames_b)] {
            for filter in filters {
                let mut urls = Vec::new();
                for (index, dither) in dithers.iter().copied().enumerate().take(count) {
                    let name = format!("tile{tile}-{}-{index}.fits", filter.unwrap_or("none"));
                    let url = fixture.root.path().join("lights").join(name);
                    std::fs::create_dir_all(url.parent().expect("a folder")).expect("a folder");
                    let seed = 1000 * tile as u64
                        + 100 * index as u64
                        + filter.and_then(|f| f.bytes().next()).map_or(0, u64::from);
                    let image = tile_light(
                        if tile == 1 { 0.0 } else { TILE_SHIFT },
                        dither,
                        seed,
                        *filter,
                    );
                    FitsWriter.write(&image, &url).expect("a light");
                    fixture.analysis.plates.insert(
                        url.clone(),
                        plate(if tile == 1 {
                            tile_a_wcs()
                        } else {
                            tile_b_wcs()
                        }),
                    );
                    urls.push(url);
                }
                fixture
                    .lights
                    .entry(tile)
                    .or_default()
                    .insert(filter.map(str::to_string), urls);
            }
        }
        fixture
    }

    fn cache(&self) -> PathBuf {
        self.root.path().join("cache")
    }

    fn all(&self) -> Vec<PathBuf> {
        self.lights
            .values()
            .flat_map(|by_filter| by_filter.values().flatten().cloned())
            .collect()
    }

    fn tile_lights(&self, tile: u32, filter: Option<&str>) -> Vec<PathBuf> {
        self.lights[&tile][&filter.map(str::to_string)].clone()
    }

    fn session_of(&self, urls: &[PathBuf]) -> StackingSession {
        session_of(urls)
    }

    fn session(&self) -> StackingSession {
        session_of(&self.all())
    }

    /// The first light of a tile by path, which the layout names as the tile's last reference unless `sticky_reference` is off.
    fn first_of(&self, tile: u32) -> Option<PathBuf> {
        let mut files: Vec<PathBuf> = self.lights[&tile].values().flatten().cloned().collect();
        files.sort();
        files.into_iter().next()
    }

    fn layout(&self, session: &StackingSession, sticky_reference: bool) -> TileLayout {
        let present: BTreeSet<PathBuf> = session
            .frames_of(stack_stacking::FrameGroup::Lights)
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        let mut tile_of = BTreeMap::new();
        for (tile, by_filter) in &self.lights {
            for url in by_filter.values().flatten() {
                if present.contains(url) {
                    tile_of.insert(url.clone(), MosaicTile::id_for_number(*tile as i64));
                }
            }
        }
        let tile = |number: u32, center: SkyCoordinate| MosaicTile {
            last_reference: sticky_reference.then(|| self.first_of(number)).flatten(),
            ..MosaicTile::new(
                MosaicTile::id_for_number(number as i64),
                number as i64,
                center,
            )
        };
        TileLayout {
            tiles: vec![tile(1, tile_a_wcs().crval), tile(2, tile_b_wcs().crval)],
            tile_of,
            source: BTreeMap::new(),
            unplaced: Vec::new(),
            proposed: Vec::new(),
            radius_degrees: 0.1,
        }
    }

    fn settings(&self, layout: TileLayout) -> StackingSettings {
        let mut mosaic = MosaicSettings::new(layout);
        mosaic.analysis = Some(Arc::new(self.analysis.clone()));
        StackingSettings {
            cache_directory: Some(self.cache().join("stack")),
            trail_removal: TrailRemoval::Off,
            mosaic: Some(mosaic),
            ..StackingSettings::default()
        }
    }

    fn default_settings(&self, session: &StackingSession) -> StackingSettings {
        self.settings(self.layout(session, true))
    }
}

fn run(
    session: &StackingSession,
    settings: &StackingSettings,
    events: &Events,
) -> Result<Vec<StackedResult>, StackingError> {
    StackingPipeline::run(
        session,
        settings,
        Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
}

fn frames_per_tile(result: &StackedResult) -> Vec<usize> {
    result
        .mosaic
        .as_ref()
        .expect("a mosaic")
        .placements
        .iter()
        .map(|placement| placement.frames)
        .collect()
}

fn finished_of(events: &Events, tile: &str) -> Vec<(String, bool)> {
    events
        .finished()
        .into_iter()
        .filter(|(step, _)| step.contains(tile))
        .collect()
}

#[test]
fn a_mosaic_run_gives_one_mosaic_with_the_canvas_world_coordinates() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let events = Events::default();

    let results = run(&session, &fixture.default_settings(&session), &events).expect("a run");

    assert_eq!(results.len(), 1);
    let result = &results[0];
    assert_eq!(result.filter, None);
    let cards = &result.image().metadata.header_cards;
    assert_eq!(cards.get("MOSAIC").map(String::as_str), Some("T"));
    assert_eq!(cards.get("MOSTILES").map(String::as_str), Some("2"));
    let mosaic = result.mosaic.as_ref().expect("the mosaic info");
    let tiles: Vec<&str> = mosaic
        .placements
        .iter()
        .map(|placement| placement.tile.as_str())
        .collect();
    assert_eq!(tiles, ["tile-1", "tile-2"]);
    assert_eq!(mosaic.reference_tile, "tile-1");
    assert_eq!(
        (mosaic.width, mosaic.height),
        (result.image().width(), result.image().height())
    );
    // Tile B reaches 60 px to the right of A, give or take the rim the placement adds.
    let width = result.image().width() as i64;
    assert!((width - (TILE_WIDTH as i64 + TILE_SHIFT as i64)).abs() <= 2);
    assert!(result.image().width() > TILE_WIDTH);
    // The canvas has its own raster: the reference tile's, shifted by whole pixels, no distortion.
    let world = result.world.as_ref().expect("the canvas' world");
    assert_ne!(world.wcs, plate(tile_a_wcs()).wcs);
    assert_eq!(world.plate, plate(tile_a_wcs()));
    assert_eq!(result.image().metadata.wcs.as_ref(), Some(&world.wcs));
    assert!(world.wcs.sip.is_none());
    assert_eq!(world.frame, mosaic.placements[0].reference);
    // Both tiles hold their lights, and the basis names all of them in one group.
    assert_eq!(frames_per_tile(result), [3, 3]);
    let seconds: Vec<f64> = mosaic.placements.iter().map(|p| p.seconds).collect();
    assert_eq!(seconds, [180.0, 180.0]);
    assert_eq!(result.frame_count(), 6);
    let basis = result.basis.as_ref().expect("a basis");
    assert_eq!(basis.groups.len(), 1);
    let named: BTreeSet<PathBuf> = basis.lights().into_iter().collect();
    assert_eq!(named, fixture.all().into_iter().collect());
    // Every light was integrated into one of the two tile stacks.
    assert_eq!(result.integration.rejections.len(), 6);
    assert!(result.rejection_map().is_none());
}

#[test]
fn the_stars_of_both_tiles_stand_at_the_same_sky_position_on_the_canvas() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let results = run(
        &session,
        &fixture.default_settings(&session),
        &Events::default(),
    )
    .expect("a run");
    let result = &results[0];

    // The stars the detector finds in the part only tile B sees, put back into tile A's raster through the canvas' own coordinates,
    // must be the sky's stars: a tile placed 60 px off would match none.
    let world = result.world.as_ref().expect("the canvas' world");
    let stars = StarDetector {
        max_stars: 200,
        ..StarDetector::default()
    }
    .detect(result.image());
    let sky = sky_stars();
    let only_in_b: Vec<(f64, f64)> = stars
        .iter()
        .filter_map(|star| {
            let position = world.wcs.sky_coordinate(PixelPoint {
                x: star.x,
                y: star.y,
            });
            let pixel = tile_a_wcs().pixel(position)?;
            (pixel.x > TILE_WIDTH as f64 + 6.0).then_some((pixel.x, pixel.y))
        })
        .collect();
    assert!(only_in_b.len() >= 3, "{} stars only in B", only_in_b.len());
    let matched = only_in_b
        .iter()
        .filter(|found| {
            sky.iter()
                .any(|star| (star.x - found.0).hypot(star.y - found.1) < 1.5)
        })
        .count();
    assert!(
        matched * 10 >= only_in_b.len() * 8,
        "{matched} of {} match",
        only_in_b.len()
    );
}

#[test]
fn a_new_light_in_one_tile_only_reruns_that_tile() {
    let fixture = Fixture::with(&[None], 3, 4);
    let all_but_new: Vec<PathBuf> = fixture
        .all()
        .into_iter()
        .filter(|url| !url.ends_with("tile2-none-3.fits"))
        .collect();
    let before = fixture.session_of(&all_but_new);
    run(
        &before,
        &fixture.settings(fixture.layout(&before, true)),
        &Events::default(),
    )
    .expect("a first run");

    let after = fixture.session();
    let events = Events::default();
    let results = run(&after, &fixture.default_settings(&after), &events).expect("a second run");

    let tile_a = finished_of(&events, "tile-1");
    let tile_b = finished_of(&events, "tile-2");
    // calibrate, align, integrate (no debayer for mono lights, no trail removal)
    assert!(tile_a.len() >= 3, "{tile_a:?}");
    assert!(tile_a.iter().all(|(_, reused)| *reused), "{tile_a:?}");
    assert!(tile_b.iter().any(|(_, reused)| !reused), "{tile_b:?}");
    assert_eq!(frames_per_tile(&results[0]), [3, 4]);
}

#[test]
fn a_second_night_in_one_tile_only_reruns_that_tile() {
    // Both tiles were shot on the first night; the lights of a second night, for tile 2 only, are caught up later. Counting two
    // sessions from then on must not change the folders and cache keys of tile 1.
    let fixture = Fixture::with(&[None], 3, 5);
    let second_night: Vec<PathBuf> = fixture
        .all()
        .into_iter()
        .filter(|url| url.ends_with("tile2-none-3.fits") || url.ends_with("tile2-none-4.fits"))
        .collect();
    let first_only: Vec<PathBuf> = fixture
        .all()
        .into_iter()
        .filter(|url| !second_night.contains(url))
        .collect();
    let before = fixture.session_of(&first_only);
    run(
        &before,
        &fixture.settings(fixture.layout(&before, true)),
        &Events::default(),
    )
    .expect("a first run");

    let mut after = fixture.session();
    after.session_map.scopes = fixture
        .all()
        .into_iter()
        .map(|url| {
            let night = if second_night.contains(&url) {
                "night-2"
            } else {
                "night-1"
            };
            (url, CaptureScope::new(BTreeSet::from([night.to_string()])))
        })
        .collect();
    after.session_map.order = vec!["night-1".into(), "night-2".into()];
    after.session_map.titles = BTreeMap::from([
        ("night-1".to_string(), "1 Apr 2026".to_string()),
        ("night-2".to_string(), "2 Apr 2026".to_string()),
    ]);
    after.session_map.labels = BTreeMap::from([
        ("night-1".to_string(), "2026-04-01".to_string()),
        ("night-2".to_string(), "2026-04-02".to_string()),
    ]);
    let events = Events::default();
    let results = run(&after, &fixture.default_settings(&after), &events).expect("a second run");

    let tile_a = finished_of(&events, "tile-1");
    assert!(tile_a.len() >= 3, "{tile_a:?}");
    assert!(tile_a.iter().all(|(_, reused)| *reused), "{tile_a:?}");
    assert!(
        finished_of(&events, "tile-2")
            .iter()
            .any(|(_, reused)| !reused)
    );
    assert_eq!(frames_per_tile(&results[0]), [3, 5]);
}

#[test]
fn a_tile_keeps_its_reference_from_the_last_run_while_it_is_not_marked() {
    let fixture = Fixture::new();
    let session = fixture.session();
    // Tile 2's last reference is its last light, not the best-scored one.
    let last = fixture
        .tile_lights(2, None)
        .last()
        .cloned()
        .expect("a light");
    let mut layout = fixture.layout(&session, true);
    for tile in &mut layout.tiles {
        if tile.id == "tile-2" {
            tile.last_reference = Some(last.clone());
        }
    }

    let results = run(&session, &fixture.settings(layout), &Events::default()).expect("a run");

    let placement = results[0]
        .mosaic
        .as_ref()
        .expect("the mosaic info")
        .placements
        .iter()
        .find(|placement| placement.tile == "tile-2")
        .expect("tile 2")
        .clone();
    assert_eq!(placement.reference, last);
}

#[test]
fn the_tile_with_the_most_exposure_is_the_canvas_when_nothing_else_chooses() {
    let fixture = Fixture::with(&[None], 3, 4);
    let session = fixture.session();
    let settings = fixture.default_settings(&session);

    assert_eq!(
        StackingPipeline::mosaic_reference_tile(&session, &settings).as_deref(),
        Some("tile-2")
    );
    let results = run(&session, &settings, &Events::default()).expect("a run");

    let mosaic = results[0].mosaic.as_ref().expect("the mosaic info");
    assert_eq!(mosaic.reference_tile, "tile-2");
    assert!(
        fixture
            .tile_lights(2, None)
            .contains(&results[0].world.as_ref().expect("a world").frame)
    );
}

#[test]
fn a_filter_without_lights_in_the_reference_tile_is_left_out_with_a_note() {
    let fixture = Fixture::with(&[Some("L"), Some("R")], 3, 3);
    // R has no lights in tile 2, and the user chose tile 2 as the canvas.
    let without_r2: Vec<PathBuf> = fixture
        .all()
        .into_iter()
        .filter(|url| {
            !url.ends_with("tile2-R-0.fits")
                && !url.ends_with("tile2-R-1.fits")
                && !url.ends_with("tile2-R-2.fits")
        })
        .collect();
    let session = fixture.session_of(&without_r2);
    let mut settings = fixture.settings(fixture.layout(&session, true));
    settings.mosaic.as_mut().expect("a mosaic").reference_tile = Some("tile-2".into());
    let events = Events::default();

    let results = run(&session, &settings, &events).expect("a run");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].filter.as_deref(), Some("L"));
    assert!(
        events.messages().iter().any(|text| text
            == "R has no lights in the reference tile (Tile 2), so it is left out of the mosaic"),
        "{:?}",
        events.messages()
    );
}

#[test]
fn each_filter_gets_its_own_mosaic_on_the_same_canvas() {
    let fixture = Fixture::with(&[Some("L"), Some("R")], 3, 3);
    let session = fixture.session();

    let results = run(
        &session,
        &fixture.default_settings(&session),
        &Events::default(),
    )
    .expect("a run");

    let filters: BTreeSet<&str> = results
        .iter()
        .filter_map(|result| result.filter.as_deref())
        .collect();
    assert_eq!(filters, BTreeSet::from(["L", "R"]));
    let widths: BTreeSet<usize> = results.iter().map(|r| r.image().width()).collect();
    let heights: BTreeSet<usize> = results.iter().map(|r| r.image().height()).collect();
    assert!(widths.len() == 1 && heights.len() == 1);
    let worlds: Vec<&Wcs> = results
        .iter()
        .filter_map(|result| result.world.as_ref().map(|world| &world.wcs))
        .collect();
    assert!(worlds.len() == 2 && worlds[0] == worlds[1]);
    for result in &results {
        assert_eq!(
            result
                .image()
                .metadata
                .header_cards
                .get("MOSAIC")
                .map(String::as_str),
            Some("T")
        );
        assert_eq!(frames_per_tile(result), [3, 3]);
    }
}

#[test]
fn a_tile_without_a_solved_reference_stops_the_run_before_the_stacking() {
    let mut fixture = Fixture::new();
    // Forget the solutions of tile 2.
    for url in fixture.tile_lights(2, None) {
        fixture.analysis.plates.remove(&url);
    }
    let session = fixture.session();
    let events = Events::default();

    let error = run(&session, &fixture.default_settings(&session), &events).expect_err("no run");

    assert_eq!(error, StackingError::MosaicTileNotSolved("Tile 2".into()));
    // Not a single step ran: the solutions are checked before the calibration, not after hours of it.
    assert!(events.finished().is_empty(), "{:?}", events.finished());
}

#[test]
fn a_mosaic_without_a_frame_analysis_stops_at_once_because_no_tile_can_be_solved() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    settings.mosaic.as_mut().expect("a mosaic").analysis = None;
    let events = Events::default();

    let error = run(&session, &settings, &events).expect_err("no run");

    assert_eq!(error, StackingError::MosaicTileNotSolved("Tile 1".into()));
    assert!(events.finished().is_empty(), "{:?}", events.finished());
}

#[test]
fn a_light_without_a_tile_is_skipped_with_a_reason() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let loose = fixture
        .tile_lights(2, None)
        .last()
        .cloned()
        .expect("a light");
    let mut layout = fixture.layout(&session, true);
    layout.tile_of.remove(&loose);
    layout.unplaced = vec![loose.clone()];
    let events = Events::default();

    let results = run(&session, &fixture.settings(layout), &events).expect("a run");

    assert!(
        events
            .skipped()
            .iter()
            .any(|(frame, reason)| frame == &loose && reason == "No tile: position unknown")
    );
    assert_eq!(frames_per_tile(&results[0]), [3, 2]);
}

#[test]
fn a_mosaic_larger_than_the_limit_is_refused() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    settings.mosaic.as_mut().expect("a mosaic").limits = MosaicLimits {
        maximum_pixels: (TILE_WIDTH * TILE_HEIGHT) as i64,
        ..MosaicLimits::default()
    };
    let events = Events::default();

    let error = run(&session, &settings, &events).expect_err("no run");

    assert!(
        matches!(error, StackingError::MosaicTooLarge { .. }),
        "{error:?}"
    );
    // The canvas follows from the solutions and the frame size, so nothing is calibrated for a mosaic that cannot be made.
    assert!(events.finished().is_empty(), "{:?}", events.finished());
}

#[test]
fn a_mosaic_refuses_stack_variants() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    settings
        .variants
        .push(StackVariantRun::new(StackVariant::new("Old flats")));
    let events = Events::default();

    let error = run(&session, &settings, &events).expect_err("no run");

    assert_eq!(error, StackingError::VariantsInMosaic);
    assert!(events.finished().is_empty());
}

#[test]
fn a_cancelled_mosaic_run_stops_with_cancelled_and_leaves_no_tile_stack_behind() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let settings = fixture.default_settings(&session);
    let cancellation = CancellationFlag::new();
    let flag = cancellation.clone();
    let events = Events::default();
    let sink = events.sink();
    // Cancel as soon as the first tile stack starts: the alignments are done by then.
    let watching: stack_stacking::step::EventSink = Arc::new(move |event| {
        if let stack_stacking::step::StackingEvent::StepStarted { step, .. } = &event
            && step.starts_with("Integrate")
        {
            flag.cancel();
        }
        sink(event);
    });

    let error = StackingPipeline::run(
        &session,
        &settings,
        Arc::new(ImageFormatRegistry::portable()),
        &cancellation,
        watching,
    )
    .expect_err("a cancelled run");

    assert_eq!(error, StackingError::Cancelled);
    assert!(
        !events
            .reported_steps()
            .iter()
            .any(|step| step.starts_with("Compose")),
        "{:?}",
        events.reported_steps()
    );
    // The aligned frames stay in the cache; the step that was cancelled forgot its half-made result.
    let stacks = fixture.cache().join("stack").join("integrate-tile-1");
    assert!(!stacks.join("cache.json").exists());
}

#[test]
fn a_run_reports_progress_of_the_composition_in_a_hundred_steps_ending_at_the_total() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let events = Events::default();

    run(&session, &fixture.default_settings(&session), &events).expect("a run");

    let progress: Vec<(usize, usize)> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            stack_stacking::step::StackingEvent::Progress {
                step,
                completed,
                total,
                ..
            } if step == "Compose Mosaic" => Some((completed, total)),
            _ => None,
        })
        .collect();
    assert!(!progress.is_empty(), "no progress under the composition");
    assert!(progress.iter().all(|(_, total)| *total == 100));
    assert!(progress.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    assert_eq!(progress.last().map(|(done, _)| *done), Some(100));
}

#[test]
fn without_a_mosaic_the_steps_and_folders_have_no_tile() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    settings.mosaic = None;
    settings.reference = fixture.tile_lights(1, None).first().cloned();

    let names = StackingPipeline::steps(&session, &settings);
    assert!(
        !names
            .iter()
            .any(|name| name.to_lowercase().contains("tile"))
    );
    run(&session, &settings, &Events::default()).expect("a run");
    let folders: Vec<String> = std::fs::read_dir(fixture.cache().join("stack"))
        .expect("the cache")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        folders.iter().any(|name| name == "align")
            && folders.iter().any(|name| name == "calibrate")
    );
    assert!(
        !folders.iter().any(|name| name.contains("tile")),
        "{folders:?}"
    );
}

#[test]
fn the_step_list_of_a_mosaic_names_each_tile_and_ends_with_the_composition() {
    let fixture = Fixture::with(&[Some("L"), Some("R")], 3, 3);
    let session = fixture.session();

    let names = StackingPipeline::steps(&session, &fixture.default_settings(&session));

    let with_prefix = |prefix: &str| -> Vec<&str> {
        names
            .iter()
            .filter(|name| name.starts_with(prefix))
            .map(String::as_str)
            .collect()
    };
    assert_eq!(
        with_prefix("Align"),
        [
            "Align L · Tile 1",
            "Align L · Tile 2",
            "Align R · Tile 1",
            "Align R · Tile 2"
        ]
    );
    assert_eq!(
        with_prefix("Integrate"),
        [
            "Integrate L · Tile 1",
            "Integrate L · Tile 2",
            "Integrate R · Tile 1",
            "Integrate R · Tile 2"
        ]
    );
    assert_eq!(
        names[names.len() - 2..],
        ["Compose Mosaic L", "Compose Mosaic R"]
    );
    assert_eq!(with_prefix("Calibrate").len(), 4);
}

#[test]
fn the_steps_a_mosaic_run_announces_are_the_ones_it_reports() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let settings = fixture.default_settings(&session);
    let events = Events::default();

    run(&session, &settings, &events).expect("a run");

    assert_eq!(
        events.reported_steps(),
        StackingPipeline::steps(&session, &settings)
    );
}

#[test]
fn the_space_plan_of_a_mosaic_holds_the_tile_stacks_and_the_composition() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let settings = fixture.default_settings(&session);

    let plan = StackingPipeline::space_plan(&session, &settings);

    let ids: Vec<&str> = plan.steps.iter().map(|step| step.id.as_str()).collect();
    assert!(ids.contains(&"align-tile-1") && ids.contains(&"align-tile-2"));
    let integrate = plan
        .steps
        .iter()
        .find(|step| step.id == "integrate-tile-2")
        .expect("the integration of tile 2");
    // One channel, and the coverage.
    assert_eq!(
        integrate.output_bytes,
        (TILE_WIDTH * TILE_HEIGHT) as i64 * 4 * 2
    );
    assert_eq!(integrate.depends_on, ["align-tile-2"]);
    let compose = plan.steps.last().expect("a step");
    assert_eq!(compose.id, "mosaic");
    assert_eq!(
        compose.transient_bytes,
        (2 * TILE_WIDTH * TILE_HEIGHT) as i64 * 2 * 4
    );
    assert_eq!(plan.final_bytes, (2 * TILE_WIDTH * TILE_HEIGHT) as i64 * 4);
}

#[test]
fn the_log_header_says_it_is_a_mosaic_and_lists_the_tiles() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    settings.reference = None;

    let header = StackingLogHeader::new(&session, &settings, Some("M31"), None);

    let entries: Vec<String> = header
        .settings
        .iter()
        .map(|entry| format!("{} : {}", entry.label, entry.value))
        .collect();
    assert_eq!(
        entries.first().map(String::as_str),
        Some("Mode : mosaic (2 tiles, reference tile Tile 1)")
    );
    assert!(entries.iter().any(|entry| {
        entry.starts_with("Tile 1 : 3 lights, reference tile1-none-0.fits (as in the last run)")
    }));
    assert!(entries.iter().any(|entry| {
        entry.starts_with("Tile 2 : 3 lights, reference tile2-none-0.fits (as in the last run)")
    }));
    // The trail removal is told per tile, like every other per-tile line.
    assert!(
        entries.contains(&"Trail removal · Tile 1 : off".to_string())
            && entries.contains(&"Trail removal · Tile 2 : off".to_string()),
        "{entries:?}"
    );
}

#[test]
fn the_log_line_per_tile_names_the_tile_once() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let events = Events::default();

    run(&session, &fixture.default_settings(&session), &events).expect("a run");

    let messages = events.messages();
    assert!(
        messages
            .iter()
            .any(|text| text.starts_with("Tile 1 : 3 lights, shift")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|text| text.starts_with("Tile 2 : 3 lights, shift"))
    );
    assert!(!messages.iter().any(|text| text.contains("Tile Tile")));
    assert!(messages.iter().any(|text| text.starts_with("Mosaic : ")));
}

#[test]
fn tile_references_follow_their_rules() {
    let mut fixture = Fixture::new();
    let session = fixture.session();
    let a = fixture.tile_lights(1, None);
    let b = fixture.tile_lights(2, None);
    // Tile 1 has no last reference; tile 2's is its first light.
    let mut layout = fixture.layout(&session, true);
    for tile in &mut layout.tiles {
        if tile.id == "tile-1" {
            tile.last_reference = None;
        }
    }
    for (index, url) in a.iter().chain(&b).enumerate() {
        // best: a[2] and b[2]
        fixture
            .analysis
            .scores
            .insert(url.clone(), (index % 3 + 1) as f64);
    }
    let settings = fixture.settings(layout.clone());

    let mut references = StackingPipeline::tile_references(&session, &settings);
    // The best-scored light.
    assert_eq!(references.get("tile-1"), Some(&a[2]));
    // The one it was aligned onto last time, although b[2] scores better.
    assert_eq!(references.get("tile-2"), Some(&b[0]));

    fixture.analysis.marked.insert(b[0].clone());
    let marked = fixture.settings(layout);
    references = StackingPipeline::tile_references(&session, &marked);
    // Marked: no longer sticky.
    assert_eq!(references.get("tile-2"), Some(&b[2]));

    let mut chosen = marked.clone();
    chosen.reference = Some(b[1].clone());
    references = StackingPipeline::tile_references(&session, &chosen);
    // The user's choice holds for its tile...
    assert_eq!(references.get("tile-2"), Some(&b[1]));
    // ...and leaves the other one to the analysis.
    assert_eq!(references.get("tile-1"), Some(&a[2]));
    assert_eq!(
        StackingPipeline::mosaic_reference_tile(&session, &chosen).as_deref(),
        Some("tile-2")
    );
    assert_eq!(
        StackingPipeline::mosaic_reference_tile(&session, &settings).as_deref(),
        Some("tile-1")
    );
}

#[test]
fn a_plain_stack_has_no_tile_references_and_no_mosaic_log() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    settings.mosaic = None;

    assert!(StackingPipeline::tile_references(&session, &settings).is_empty());
    assert_eq!(
        StackingPipeline::mosaic_reference_tile(&session, &settings),
        None
    );
    assert!(StackingPipeline::mosaic_log_summary(&session, &settings).is_none());
}

fn basis_group(lights: &[&str], exposure: &str) -> BasisGroup {
    BasisGroup {
        session: None,
        filter: Some("L".into()),
        exposure_label: Some(exposure.into()),
        lights: lights
            .iter()
            .map(|name| PathBuf::from(format!("/{name}")))
            .collect(),
        bias: BasisCalibration::None,
        dark: BasisCalibration::None,
        flat: BasisCalibration::None,
        flat_bias: BasisCalibration::None,
        dark_bias: BasisCalibration::None,
    }
}

#[test]
fn the_bases_of_the_tiles_merge_into_one_basis_per_calibration() {
    let merged = StackBasis::merged(&[
        StackBasis {
            filter: Some("L".into()),
            is_only_filter: false,
            groups: vec![basis_group(&["a1"], "60"), basis_group(&["a2"], "180")],
        },
        StackBasis {
            filter: Some("L".into()),
            is_only_filter: false,
            groups: vec![
                basis_group(&["b1", "b2"], "60"),
                basis_group(&["b3"], "300"),
            ],
        },
    ]);

    let labels: Vec<Option<&str>> = merged
        .groups
        .iter()
        .map(|group| group.exposure_label.as_deref())
        .collect();
    assert_eq!(labels, [Some("60"), Some("180"), Some("300")]);
    let first: Vec<String> = merged.groups[0]
        .lights
        .iter()
        .map(|light| {
            light
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(first, ["a1", "b1", "b2"]);
    assert_eq!(merged.filter.as_deref(), Some("L"));
    assert!(!merged.is_only_filter);
    assert!(StackBasis::merged(&[]).groups.is_empty());
}

#[test]
fn a_tile_is_part_of_the_label_of_a_step() {
    use stack_stacking::alignment::AlignmentStep;
    use stack_stacking::debayer_step::DebayerStep;

    assert_eq!(
        StepLabel::id_tiled("align", Some("CL"), None, Some("tile-3"), None),
        "align-CL-tile-3"
    );
    assert_eq!(
        StepLabel::id_tiled("align", None, None, Some("tile-3"), None),
        "align-tile-3"
    );
    assert_eq!(
        StepLabel::id_tiled("calibrate", Some("CL"), Some("s1"), Some("tile-3"), None),
        "calibrate-CL-s1-tile-3"
    );
    assert_eq!(StepLabel::id("align", Some("CL"), None, None), "align-CL");
    assert_eq!(
        StepLabel::name_tiled("Align", Some("CL"), None, Some("Tile 3"), None),
        "Align CL · Tile 3"
    );
    let tile = |id: &str, title: &str| StepTile {
        id: id.into(),
        title: title.into(),
    };
    let align = AlignmentStep {
        set: Some("CL".into()),
        tile: Some(tile("tile-3", "Tile 3")),
        ..AlignmentStep::default()
    };
    assert_eq!(align.id(), "align-CL-tile-3");
    assert_eq!(align.name(), "Align CL · Tile 3");
    let debayer = DebayerStep {
        tile: Some(tile("tile-3", "Tile 3")),
        ..DebayerStep::default()
    };
    assert_eq!(debayer.name(), "Debayer · Tile 3");
    // Renaming a tile leaves the saved result valid; another tile does not.
    let keyed = |id: &str, title: &str| {
        AlignmentStep {
            tile: Some(tile(id, title)),
            ..AlignmentStep::default()
        }
        .cache_key()
    };
    assert_eq!(keyed("tile-3", "A"), keyed("tile-3", "B"));
    assert_ne!(keyed("tile-3", "A"), keyed("tile-4", "A"));
    let stack = TileStackStep::new(Default::default(), true, Some("CL".into()), "tile-3", None);
    assert_eq!(stack.id(), "integrate-CL-tile-3");
}

/// A step without a tile has no tile part in its key, so the tile field alone invalidates no cache; in a mosaic the tile is part of it.
#[test]
fn a_step_without_a_tile_has_no_tile_in_its_cache_key() {
    use stack_stacking::alignment::AlignmentStep;
    use stack_stacking::calibration_step::CalibrationStep;
    use stack_stacking::debayer_step::DebayerStep;
    use stack_stacking::trail_removal_step::TrailRemovalStep;

    let tile = StepTile {
        id: "tile-3".into(),
        title: "Tile 3".into(),
    };
    let set = Some("CL".to_string());
    let plain = [
        AlignmentStep {
            set: set.clone(),
            ..AlignmentStep::default()
        }
        .cache_key(),
        CalibrationStep {
            set: set.clone(),
            ..CalibrationStep::default()
        }
        .cache_key(),
        DebayerStep {
            set: set.clone(),
            ..DebayerStep::default()
        }
        .cache_key(),
        TrailRemovalStep {
            set: set.clone(),
            ..TrailRemovalStep::default()
        }
        .cache_key(),
    ];
    for key in &plain {
        assert!(!key.contains("tile-3"), "{key}");
    }
    let tiled = [
        AlignmentStep {
            set: set.clone(),
            tile: Some(tile.clone()),
            ..AlignmentStep::default()
        }
        .cache_key(),
        CalibrationStep {
            set: set.clone(),
            tile: Some(tile.clone()),
            ..CalibrationStep::default()
        }
        .cache_key(),
        DebayerStep {
            set: set.clone(),
            tile: Some(tile.clone()),
            ..DebayerStep::default()
        }
        .cache_key(),
        TrailRemovalStep {
            set,
            tile: Some(tile),
            ..TrailRemovalStep::default()
        }
        .cache_key(),
    ];
    for (key, plain) in tiled.iter().zip(&plain) {
        assert!(key.contains("tile-3"), "{key}");
        assert_ne!(key, plain);
    }
}
