//! The mosaic run on the real stores of the frame analysis (SIDEREA-254, SIDEREA-255): `StackingSettings::analysis` instead of the fake
//! `MosaicAnalysis` of `mosaic_pipeline.rs`. Two tiles of a synthetic star field are measured and their plate solutions injected into the
//! stores (a solve needs a sky and seconds), the stack runs for real. Port of the parts of Swift's `PipelineMosaicTests` that ask what
//! the stores answer, and of the two `MosaicOverview.load` tests.

mod common;
mod pipeline_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TempDir;
use pipeline_support::{Events, session_of};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, SkyCoordinate};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::mosaic::checks::TileSolveState;
use stack_stacking::mosaic::overview::MosaicOverview;
use stack_stacking::mosaic::reference_world::TilePlate;
use stack_stacking::mosaic::settings::{MosaicLimits, MosaicSettings};
use stack_stacking::mosaic::tile_layout::{MosaicTile, TileLayout};
use stack_stacking::stacking_pipeline::{ANALYZE_STEP_NAME, StackedResult, StackingPipeline};
use stack_stacking::stacking_session::StackingSession;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::{
    AnalysisGroupKey, AnalysisReason, AnalysisSettings, FrameAnalysis, FrameAnalysisOutcome,
    FrameAnalysisStore, FrameAnalyzer, FrameAssessment, FrameGroup, FrameMetrics,
    PlateSolveOutcome, PlateSolveStore, SolveFailureRecord, SolvedPlate,
};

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

fn solved(wcs: Wcs) -> SolvedPlate {
    SolvedPlate {
        wcs,
        matched_stars: 61,
        used_stars: 80,
        rms_arcsec: 0.8,
        pixel_scale: 3.24,
        solve_seconds: 2.5,
        used_hints: false,
    }
}

/// Two tiles of three lights each, measured and solved in the stores of `cache/analysis`.
struct Fixture {
    root: TempDir,
    store: FrameAnalysisStore,
    solves: PlateSolveStore,
    /// By tile (1 and 2): the written lights, the first of each unshifted.
    lights: BTreeMap<u32, Vec<PathBuf>>,
}

impl Fixture {
    fn new() -> Fixture {
        let root = TempDir::new();
        let analysis = root.join("cache/analysis");
        let mut fixture = Fixture {
            store: FrameAnalysisStore::new(analysis.clone()),
            solves: PlateSolveStore::new(analysis),
            lights: BTreeMap::new(),
            root,
        };
        let dithers = [(0.0, 0.0), (2.5, -1.5), (-3.0, 2.0)];
        for tile in [1u32, 2] {
            let mut urls = Vec::new();
            for (index, dither) in dithers.iter().copied().enumerate() {
                let url = fixture
                    .root
                    .join(&format!("lights/tile{tile}-{index}.fits"));
                std::fs::create_dir_all(url.parent().expect("a folder")).expect("a folder");
                let image = tile_light(
                    if tile == 1 { 0.0 } else { TILE_SHIFT },
                    dither,
                    1000 * tile as u64 + 100 * index as u64,
                    None,
                );
                FitsWriter.write(&image, &url).expect("a light");
                fixture.solve(
                    &url,
                    if tile == 1 {
                        tile_a_wcs()
                    } else {
                        tile_b_wcs()
                    },
                );
                urls.push(url);
            }
            fixture.lights.insert(tile, urls);
        }
        fixture
    }

    /// The Analyze step's measurement of a light and its solution, stored.
    fn solve(&self, light: &Path, wcs: Wcs) {
        let measurement =
            FrameAnalysis::analyze(light, None, &ImageFormatRegistry::portable()).unwrap();
        self.store
            .save(
                &FrameAnalysisOutcome::Measured(measurement.clone()),
                light,
                None,
            )
            .unwrap();
        self.solves
            .save(
                &PlateSolveOutcome::Solved(solved(wcs)),
                light,
                &PlateSolveStore::star_identity(&measurement.stars),
                None,
            )
            .unwrap();
    }

    fn all(&self) -> Vec<PathBuf> {
        self.lights.values().flatten().cloned().collect()
    }

    fn session(&self) -> StackingSession {
        session_of(&self.all())
    }

    /// Tile 1 and tile 2 with the lights assigned by the fixture; the reference of each tile is its first light, named as the tile's
    /// last reference unless `sticky_reference` is off.
    fn layout(&self, session: &StackingSession, sticky_reference: bool) -> TileLayout {
        let present: BTreeSet<PathBuf> = session
            .frames_of(FrameGroup::Lights)
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        let mut tile_of = BTreeMap::new();
        for (tile, urls) in &self.lights {
            for url in urls.iter().filter(|url| present.contains(*url)) {
                tile_of.insert(url.clone(), MosaicTile::id_for_number(*tile as i64));
            }
        }
        let tile = |number: u32, center: SkyCoordinate| MosaicTile {
            last_reference: sticky_reference.then(|| self.lights[&number][0].clone()),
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

    /// The run's settings: the frame analysis of the stores, no `MosaicSettings::analysis` of its own.
    fn settings(&self, session: &StackingSession, layout: TileLayout) -> StackingSettings {
        StackingSettings {
            cache_directory: Some(self.root.join("cache/stack")),
            trail_removal: TrailRemoval::Off,
            analysis: Some(AnalysisSettings::new(
                FrameAnalyzer::new(self.store.clone()),
                session.frames_of(FrameGroup::Lights).to_vec(),
                BTreeSet::new(),
            )),
            mosaic: Some(MosaicSettings::new(layout)),
            ..StackingSettings::default()
        }
    }

    fn default_settings(&self, session: &StackingSession) -> StackingSettings {
        self.settings(session, self.layout(session, true))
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

#[test]
fn a_mosaic_run_reads_the_plate_solutions_of_the_tiles_from_the_stores() {
    let fixture = Fixture::new();
    let session = fixture.session();

    let results = run(
        &session,
        &fixture.default_settings(&session),
        &Events::default(),
    )
    .expect("a run");

    assert_eq!(results.len(), 1);
    let result = &results[0];
    let mosaic = result.mosaic.as_ref().expect("the mosaic info");
    assert_eq!(mosaic.reference_tile, "tile-1");
    let world = result.world.as_ref().expect("the canvas' world");
    // The tile's own solution, read from the store, under the canvas' raster.
    assert_eq!(world.plate, TilePlate::from(&solved(tile_a_wcs())));
    assert_eq!(world.frame, mosaic.placements[0].reference);
    assert_eq!(result.image().metadata.wcs.as_ref(), Some(&world.wcs));
    assert_ne!(world.wcs, tile_a_wcs());
    let frames: Vec<usize> = mosaic.placements.iter().map(|p| p.frames).collect();
    assert_eq!(frames, [3, 3]);
}

#[test]
fn a_mosaic_run_starts_with_the_analyze_step_whatever_reference_the_user_chose() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let mut settings = fixture.default_settings(&session);
    // A reference frame names the reference of one tile only; the other tile takes the best-scored light.
    settings.reference = Some(fixture.lights[&2][1].clone());

    let steps = StackingPipeline::steps(&session, &settings);
    let events = Events::default();
    let results = run(&session, &settings, &events).expect("a run");

    assert_eq!(steps.first().map(String::as_str), Some(ANALYZE_STEP_NAME));
    assert_eq!(events.reported_steps(), steps);
    let mosaic = results[0].mosaic.as_ref().expect("the mosaic info");
    let reference_of = |tile: &str| {
        mosaic
            .placements
            .iter()
            .find(|placement| placement.tile == tile)
            .map(|placement| placement.reference.clone())
    };
    assert_eq!(reference_of("tile-2"), Some(fixture.lights[&2][1].clone()));
    assert!(fixture.lights[&1].contains(&reference_of("tile-1").expect("tile 1")));
}

#[test]
fn a_tile_whose_reference_failed_to_solve_stops_the_run_before_the_stacking() {
    let fixture = Fixture::new();
    // The solution of every light of tile 2 is a failed one.
    for url in &fixture.lights[&2] {
        let measurement =
            FrameAnalysis::analyze(url, None, &ImageFormatRegistry::portable()).unwrap();
        fixture
            .solves
            .save(
                &PlateSolveOutcome::Failed(SolveFailureRecord::new("no-match")),
                url,
                &PlateSolveStore::star_identity(&measurement.stars),
                None,
            )
            .unwrap();
    }
    let session = fixture.session();
    let events = Events::default();

    let error = run(&session, &fixture.default_settings(&session), &events).expect_err("no run");

    assert_eq!(error, StackingError::MosaicTileNotSolved("Tile 2".into()));
    // Only the Analyze step ran: the solutions are checked before the calibration, not after hours of it.
    let finished: Vec<String> = events.finished().into_keys().collect();
    assert_eq!(finished, [ANALYZE_STEP_NAME]);
}

#[test]
fn a_mosaic_run_measures_the_lights_that_miss_a_measurement_first_and_keeps_their_solutions() {
    let fixture = Fixture::new();
    // Tile 1's lights lose their measurement; their stored solutions stay.
    for url in &fixture.lights[&1] {
        std::fs::remove_file(
            fixture
                .store
                .folder
                .join(FrameAnalysisStore::file_name(url)),
        )
        .unwrap();
    }
    let session = fixture.session();
    let events = Events::default();

    let results = run(&session, &fixture.default_settings(&session), &events).expect("a run");

    // The run measured them again (the same stars, so the stored solution is still the one of this measurement); it never solves.
    assert!(
        fixture.lights[&1]
            .iter()
            .all(|url| fixture.store.outcome(url, None).is_some())
    );
    assert_eq!(events.finished().get(ANALYZE_STEP_NAME), Some(&false));
    assert!(results[0].world.is_some());
}

/// The assessment of a light with this score, marked or not, as the Analyze step makes them.
fn assessment(score: f64, marked: bool) -> FrameAssessment {
    FrameAssessment {
        group: AnalysisGroupKey::new(None, Some("60".into()), None),
        metrics: FrameMetrics::new(30, Some(3.0), 0.1),
        signal_ratio: Some(1.0),
        reasons: if marked {
            vec![AnalysisReason::FewStars { fraction: 0.3 }]
        } else {
            Vec::new()
        },
        score,
    }
}

#[test]
fn tile_references_follow_their_rules() {
    let fixture = Fixture::new();
    let session = fixture.session();
    let a = fixture.lights[&1].clone();
    let b = fixture.lights[&2].clone();
    let mut assessments: BTreeMap<PathBuf, FrameAssessment> = BTreeMap::new();
    // Best: a[2] and b[2].
    for urls in [&a, &b] {
        for (index, url) in urls.iter().enumerate() {
            assessments.insert(url.clone(), assessment((index + 1) as f64, false));
        }
    }
    // Tile 1 has no last reference; tile 2's is its first light.
    let mut layout = fixture.layout(&session, true);
    for tile in &mut layout.tiles {
        if tile.id == "tile-1" {
            tile.last_reference = None;
        }
    }
    let settings = fixture.settings(&session, layout.clone());
    let with = |settings: &StackingSettings, assessments: &BTreeMap<PathBuf, FrameAssessment>| {
        let prepared =
            StackingPipeline::settings_with_assessments(&session, settings, assessments.clone());
        (
            StackingPipeline::tile_references(&session, &prepared),
            StackingPipeline::mosaic_reference_tile(&session, &prepared),
        )
    };

    let (references, canvas) = with(&settings, &assessments);
    // The best-scored light.
    assert_eq!(references.get("tile-1"), Some(&a[2]));
    // The one it was aligned onto last time, although b[2] scores better.
    assert_eq!(references.get("tile-2"), Some(&b[0]));
    assert_eq!(canvas.as_deref(), Some("tile-1"));

    // A light nobody assessed is not marked: it stays the tile's reference.
    let unassessed: BTreeMap<PathBuf, FrameAssessment> = assessments
        .iter()
        .filter(|(url, _)| **url != b[0])
        .map(|(url, found)| (url.clone(), found.clone()))
        .collect();
    let (references, _) = with(&settings, &unassessed);
    assert_eq!(references.get("tile-2"), Some(&b[0]));

    // Marked: no longer sticky.
    assessments.insert(b[0].clone(), assessment(1.0, true));
    let (references, _) = with(&settings, &assessments);
    assert_eq!(references.get("tile-2"), Some(&b[2]));

    // Marked but kept by the user: sticky again.
    let mut kept = settings.clone();
    kept.analysis
        .as_mut()
        .expect("an analysis")
        .kept
        .insert(b[0].clone());
    let (references, _) = with(&kept, &assessments);
    assert_eq!(references.get("tile-2"), Some(&b[0]));

    // The user's choice holds for its tile and leaves the other one to the analysis.
    let mut chosen = settings.clone();
    chosen.reference = Some(b[1].clone());
    let (references, canvas) = with(&chosen, &assessments);
    assert_eq!(references.get("tile-2"), Some(&b[1]));
    assert_eq!(references.get("tile-1"), Some(&a[2]));
    assert_eq!(canvas.as_deref(), Some("tile-2"));
}

// MARK: MosaicOverview.load

fn single_light_project(fixture: &Fixture, url: &Path) -> stack_stacking::FrameProject {
    let _ = fixture;
    let info = StackingSession::read_info(url, &ImageFormatRegistry::portable()).expect("a light");
    let mut project = stack_stacking::FrameProject::new("Tiles");
    project.session.restore(
        stack_stacking::stacking_session::SessionFrame::new(url.to_path_buf(), info),
        FrameGroup::Lights,
    );
    project
}

#[test]
fn a_tile_without_lights_is_not_part_of_the_overview_and_stops_nothing() {
    let fixture = Fixture::new();
    // Tile 1 was cut earlier from lights that are gone now; tile 2 has the one light that is left.
    let light = fixture.lights[&2][0].clone();
    let mut project = single_light_project(&fixture, &light);
    project.stack_settings.mosaic = true;
    project.tiles = vec![
        MosaicTile::new("tile-1", 1, tile_a_wcs().crval),
        MosaicTile::new("tile-2", 2, tile_b_wcs().crval),
    ];
    project.set_tile(Some("tile-2"), &BTreeSet::from([light.clone()]));

    let overview = MosaicOverview::load(
        &project,
        &StackingSettings::default(),
        &fixture.store,
        &fixture.solves,
        &BTreeMap::new(),
        MosaicLimits::default(),
    );

    assert!(!overview.solves.contains_key("tile-1"));
    assert!(
        !overview
            .checks
            .iter()
            .any(|check| check.tiles.iter().any(|tile| tile == "tile-1")),
        "{:?}",
        overview
            .checks
            .iter()
            .map(|c| &c.message)
            .collect::<Vec<_>>()
    );
    assert!(overview.solves.contains_key("tile-2"));
}

#[test]
fn the_overview_reads_each_tiles_reference_from_the_stores() {
    let fixture = Fixture::new();
    let mut project = stack_stacking::FrameProject::new("Tiles");
    for url in fixture.all() {
        let info = StackingSession::read_info(&url, &ImageFormatRegistry::portable()).unwrap();
        project.session.restore(
            stack_stacking::stacking_session::SessionFrame::new(url, info),
            FrameGroup::Lights,
        );
    }
    project.stack_settings.mosaic = true;
    project.tiles = vec![
        MosaicTile::new("tile-1", 1, tile_a_wcs().crval),
        MosaicTile::new("tile-2", 2, tile_b_wcs().crval),
    ];
    project.set_tile(
        Some("tile-1"),
        &fixture.lights[&1].iter().cloned().collect(),
    );
    project.set_tile(
        Some("tile-2"),
        &fixture.lights[&2].iter().cloned().collect(),
    );
    // Tile 2's reference has no stored answer yet (its solution is forgotten), tile 1's is solved.
    for url in &fixture.lights[&2] {
        std::fs::remove_file(fixture.solves.folder.join(PlateSolveStore::file_name(url))).unwrap();
    }

    let load = |pending: &BTreeMap<String, TileSolveState>| {
        MosaicOverview::load(
            &project,
            &StackingSettings::default(),
            &fixture.store,
            &fixture.solves,
            pending,
            MosaicLimits::default(),
        )
    };
    let overview = load(&BTreeMap::new());

    assert_eq!(overview.layout.tiles.len(), 2);
    assert_eq!(overview.references.len(), 2);
    assert_eq!(overview.reference_tile.as_deref(), Some("tile-1"));
    assert_eq!(overview.solves.get("tile-1"), Some(&TileSolveState::Solved));
    // The measured reference of tile 2 waits for the app's queue, which is told which it is.
    assert_eq!(
        overview.solves.get("tile-2"),
        Some(&TileSolveState::Waiting)
    );
    assert_eq!(
        overview.unsolved.get("tile-2"),
        overview.references.get("tile-2")
    );
    assert!(!overview.unsolved.contains_key("tile-1"));
    assert!(overview.blocking_message().is_some());
    // The app's own state wins for a tile it is working on.
    let solving = load(&BTreeMap::from([(
        "tile-2".to_string(),
        TileSolveState::Solving,
    )]));
    assert_eq!(solving.solves.get("tile-2"), Some(&TileSolveState::Solving));
    // The solved tile is on the map, the other one has no footprint yet.
    let map = overview.map.as_ref().expect("a map");
    assert_eq!(map.outlines.len(), 1);
    assert_eq!(map.outlines[0].tile, "tile-1");
    assert_eq!(overview.exposures.len(), 1);
    let typical = &overview.typical_seconds[&None];
    assert_eq!(typical.get("tile-1"), Some(&60.0));
    assert_eq!(typical.get("tile-2"), Some(&60.0));
}

#[test]
fn a_lone_light_of_another_exposure_time_is_not_the_reference_of_its_tile() {
    let fixture = Fixture::new();
    // A fourth light of tile 1 with another exposure time, written next to the others.
    let lone = fixture.root.join("lights/tile1-lone.fits");
    let mut image = tile_light(0.0, (1.0, 1.0), 77, None);
    image.metadata.exposure_time = Some(30.0);
    FitsWriter.write(&image, &lone).expect("a light");
    let mut files = fixture.all();
    files.push(lone.clone());
    let session = session_of(&files);
    let mut layout = fixture.layout(&session, false);
    layout.tile_of.insert(lone.clone(), "tile-1".to_string());
    let a = fixture.lights[&1].clone();
    let mut assessments: BTreeMap<PathBuf, FrameAssessment> = BTreeMap::new();
    for (index, url) in a.iter().enumerate() {
        assessments.insert(url.clone(), assessment((index + 1) as f64, false));
    }
    // Alone in its exposure group the light scores best of all, which only counts within a group.
    assessments.insert(lone, assessment(99.0, false));
    let settings = StackingPipeline::settings_with_assessments(
        &session,
        &fixture.settings(&session, layout),
        assessments,
    );

    let references = StackingPipeline::tile_references(&session, &settings);

    assert_eq!(references.get("tile-1"), Some(&a[2]));
}
