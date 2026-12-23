//! Port of the run-level tests of Swift's `ReferenceWorldTests` (SIDEREA-254, SIDEREA-115 stage 4c): the stack carries the world
//! coordinates of the frame it was aligned onto, when the Analyze step solved that frame. The solutions are injected into the
//! project's stores (a solve takes seconds and needs a sky); the stack runs for real. The store-level tests (`ReferenceWorld::stored`)
//! are in `analysis_plate_solve.rs`; the frame report's summary of a solved stack's sky is the last test here, the field from a real solution is in `report_field.rs`.

mod common;
mod pipeline_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TempDir;
use pipeline_support::*;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, SkyCoordinate, StarDetector};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::project_results::{ProjectResults, ResultName};
use stack_stacking::report::FrameReportField;
use stack_stacking::stacking_pipeline::{StackedResult, StackingPipeline};
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::StackingEvent;
use stack_stacking::{
    AnalysisSettings, CancellationFlag, FrameAnalysis, FrameAnalysisOutcome, FrameAnalysisStore,
    FrameAnalyzer, FrameGroup, FrameMeasurement, PlateSolveOutcome, PlateSolveStore,
    ReferenceWorld, SolveFailureRecord, SolvedPlate, StackingSession, StarMark, TilePlate,
};

const WIDTH: usize = 96;
const HEIGHT: usize = 72;

/// A plate solution that tells itself apart by its right ascension.
fn plate(index: usize) -> SolvedPlate {
    SolvedPlate {
        wcs: Wcs {
            crval: SkyCoordinate {
                ra: 80.0 + index as f64,
                dec: -5.4,
            },
            crpix: PixelPoint { x: 47.5, y: 35.5 },
            cd: Matrix {
                m11: -0.0009,
                m12: 0.0,
                m21: 0.0,
                m22: -0.0009,
            },
            sip: None,
        },
        matched_stars: 61,
        used_stars: 80,
        rms_arcsec: 0.8,
        pixel_scale: 3.24,
        solve_seconds: 2.5,
        used_hints: false,
    }
}

const FIXTURE_SHIFTS: [(f64, f64); 5] = [
    (0.0, 0.0),
    (2.5, -1.5),
    (-3.0, 2.0),
    (1.0, 3.5),
    (-1.5, -2.5),
];

/// A few lights of a synthetic star field, each shifted a little against the first; written as FITS lights without a Bayer pattern.
struct WorldFixture {
    root: TempDir,
    session: StackingSession,
    /// In the order they were written; the first is unshifted.
    lights: Vec<PathBuf>,
    store: FrameAnalysisStore,
    solves: PlateSolveStore,
}

fn field(shift: (f64, f64)) -> Vec<(f64, f64, f32)> {
    let mut random = SceneRandom(3);
    (0..16)
        .map(|_| {
            (
                12.0 + random.next() * (WIDTH - 24) as f64 + shift.0,
                12.0 + random.next() * (HEIGHT - 24) as f64 + shift.1,
                (0.2 + 0.5 * random.next()) as f32,
            )
        })
        .collect()
}

fn light(shift: (f64, f64), filter: Option<&str>) -> ImageBuffer {
    let stars = field(shift);
    let mut pixels = vec![0.12f32; WIDTH * HEIGHT];
    let mut noise = ((shift.0 * 10.0 + shift.1 * 1000.0) as i64).wrapping_add(17) as u64;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            noise = noise
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let mut value =
                0.02 * (((noise >> 11) as f64 + 0.5) / (1u64 << 53) as f64 - 0.5) as f32;
            for &(star_x, star_y, amplitude) in &stars {
                let dx = x as f64 - star_x;
                let dy = y as f64 - star_y;
                if dx.abs() < 8.0 && dy.abs() < 8.0 {
                    value += amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                }
            }
            pixels[y * WIDTH + x] += value;
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .unwrap()
        .with_metadata(ImageMetadata {
            exposure_time: Some(60.0),
            frame_type: Some(FrameType::Light),
            filter: filter.map(str::to_string),
            ..ImageMetadata::default()
        })
}

impl WorldFixture {
    /// `filters` has one entry per light.
    fn make(filters: &[Option<&str>]) -> WorldFixture {
        let root = TempDir::new();
        let directory = root.join("lights");
        std::fs::create_dir_all(&directory).unwrap();
        let lights: Vec<PathBuf> = filters
            .iter()
            .enumerate()
            .map(|(index, filter)| {
                let path = directory.join(format!("light{index}.fits"));
                FitsWriter
                    .write(&light(FIXTURE_SHIFTS[index], *filter), &path)
                    .unwrap();
                path
            })
            .collect();
        let session = session_of(&lights);
        let analysis = root.join("cache/analysis");
        WorldFixture {
            session,
            lights,
            store: FrameAnalysisStore::new(analysis.clone()),
            solves: PlateSolveStore::new(analysis),
            root,
        }
    }

    fn standard() -> WorldFixture {
        WorldFixture::make(&[None, None, None, None])
    }

    /// The Analyze step's measurement of a light, stored.
    fn measure(&self, light: &Path) -> FrameMeasurement {
        let measurement =
            FrameAnalysis::analyze(light, None, &ImageFormatRegistry::portable()).unwrap();
        self.store
            .save(
                &FrameAnalysisOutcome::Measured(measurement.clone()),
                light,
                None,
            )
            .unwrap();
        measurement
    }

    /// The Analyze step's measurement and its solution (`plate(index)`) of a light, stored.
    fn solve(&self, light: &Path, index: usize) {
        let measurement = self.measure(light);
        self.solves
            .save(
                &PlateSolveOutcome::Solved(plate(index)),
                light,
                &PlateSolveStore::star_identity(&measurement.stars),
                None,
            )
            .unwrap();
    }

    fn settings(&self, reference: Option<&Path>) -> StackingSettings {
        StackingSettings {
            reference: reference.map(Path::to_path_buf),
            analysis: Some(AnalysisSettings::new(
                FrameAnalyzer::new(self.store.clone()),
                self.session.frames_of(FrameGroup::Lights).to_vec(),
                Default::default(),
            )),
            ..no_trails()
        }
    }

    fn run(&self, settings: &StackingSettings) -> (Vec<StackedResult>, Option<PathBuf>) {
        let events = Events::default();
        let results = StackingPipeline::run(
            &self.session,
            settings,
            Arc::new(ImageFormatRegistry::portable()),
            &CancellationFlag::new(),
            events.sink(),
        )
        .expect("a run");
        let reference = events
            .all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::ReferenceChosen { frame, .. } => Some(frame),
                _ => None,
            })
            .next_back();
        (results, reference)
    }

    fn first_result(&self, settings: &StackingSettings) -> StackedResult {
        self.run(settings).0.remove(0)
    }
}

#[test]
fn a_stack_aligned_onto_a_solved_reference_carries_its_world_coordinates() {
    let fixture = WorldFixture::standard();
    fixture.solve(&fixture.lights[0], 0);

    let (results, reference) = fixture.run(&fixture.settings(Some(&fixture.lights[0])));

    let result = &results[0];
    assert_eq!(reference.as_ref(), Some(&fixture.lights[0]));
    assert_eq!(result.image().metadata.wcs, Some(plate(0).wcs));
    assert_eq!(
        result.world,
        Some(ReferenceWorld::new(
            fixture.lights[0].clone(),
            TilePlate::from(&plate(0))
        ))
    );
}

#[test]
fn the_stack_has_the_grid_of_the_reference_so_its_world_coordinates_apply_unchanged() {
    let fixture = WorldFixture::standard();
    let reference_stars = fixture.measure(&fixture.lights[0]).stars;

    let result = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));

    // The other lights are shifted by up to 3.5 px; the stars the stack shows sit where the reference has them (in the grid of
    // another light they would be off by that much).
    assert_eq!(
        (result.image().width(), result.image().height()),
        (WIDTH, HEIGHT)
    );
    let stacked = StarDetector::default().detect(result.image());
    let at_reference = stacked
        .iter()
        .filter(|star| {
            reference_stars
                .iter()
                .any(|mark: &StarMark| (star.x - mark.x).hypot(star.y - mark.y) < 0.7)
        })
        .count();
    assert!(at_reference >= 4, "{at_reference} stars at the reference");
}

#[test]
fn the_solution_of_the_frame_the_run_used_wins_not_the_one_of_another_frame() {
    let fixture = WorldFixture::standard();
    for (index, light) in fixture.lights.iter().enumerate() {
        fixture.solve(light, index);
    }

    // No reference chosen: the run picks the best-scored light (or the sharpest) itself, whichever it is.
    let (results, reference) = fixture.run(&fixture.settings(None));

    let used = reference.expect("a reference");
    let index = fixture
        .lights
        .iter()
        .position(|light| *light == used)
        .unwrap();
    assert_eq!(
        results[0].world.as_ref().map(|world| &world.frame),
        Some(&used)
    );
    assert_eq!(results[0].image().metadata.wcs, Some(plate(index).wcs));
}

#[test]
fn every_filter_stack_of_a_run_shares_the_world_coordinates_of_the_one_reference() {
    let fixture = WorldFixture::make(&[Some("CL"), Some("CL"), Some("DB"), Some("DB")]);
    for (index, light) in fixture.lights.iter().enumerate() {
        fixture.solve(light, index);
    }

    // A reference in the first filter; the second filter is aligned onto it, so it shows the same sky.
    let (results, _) = fixture.run(&fixture.settings(Some(&fixture.lights[1])));

    let mut filters: Vec<&str> = results
        .iter()
        .filter_map(|result| result.filter.as_deref())
        .collect();
    filters.sort();
    assert_eq!(filters, ["CL", "DB"]);
    assert!(
        results
            .iter()
            .all(|result| result.image().metadata.wcs == Some(plate(1).wcs))
    );
    assert!(results.iter().all(|result| {
        result
            .world
            .as_ref()
            .is_some_and(|world| world.frame == fixture.lights[1])
    }));
}

#[test]
fn a_stack_without_a_solve_has_no_world_coordinates_and_the_run_solves_nothing() {
    let fixture = WorldFixture::standard();
    fixture.measure(&fixture.lights[0]);

    let result = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));

    assert!(result.world.is_none());
    assert!(result.image().metadata.wcs.is_none());
    let written: Vec<String> = std::fs::read_dir(&fixture.store.folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!written.iter().any(|name| name.starts_with("solve-")));
}

#[test]
fn a_run_without_an_analysis_has_no_world_coordinates() {
    let fixture = WorldFixture::standard();
    fixture.solve(&fixture.lights[0], 0);
    let mut settings = fixture.settings(Some(&fixture.lights[0]));
    settings.analysis = None;

    let result = fixture.first_result(&settings);

    assert!(result.world.is_none());
    assert!(result.image().metadata.wcs.is_none());
}

#[test]
fn a_failed_solve_gives_no_world_coordinates() {
    let fixture = WorldFixture::standard();
    let measurement = fixture.measure(&fixture.lights[0]);
    let mut failure = SolveFailureRecord::new("no-match");
    failure.quads_tried = Some(120);
    fixture
        .solves
        .save(
            &PlateSolveOutcome::Failed(failure),
            &fixture.lights[0],
            &PlateSolveStore::star_identity(&measurement.stars),
            None,
        )
        .unwrap();

    let result = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));

    assert!(result.world.is_none());
    assert!(result.image().metadata.wcs.is_none());
}

#[test]
fn a_solve_of_a_file_that_changed_since_gives_no_world_coordinates() {
    let fixture = WorldFixture::standard();
    fixture.solve(&fixture.lights[0], 0);
    // The file is touched after the solve: the stamp (path, modification time, size) no longer matches.
    let file = std::fs::File::options()
        .write(true)
        .open(&fixture.lights[0])
        .unwrap();
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    drop(file);

    let result = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));

    assert!(result.world.is_none());
    assert!(result.image().metadata.wcs.is_none());
}

#[test]
fn a_solve_made_from_another_star_list_gives_no_world_coordinates() {
    let fixture = WorldFixture::standard();
    fixture.measure(&fixture.lights[0]);
    let other_stars = [StarMark {
        x: 10.0,
        y: 10.0,
        fwhm: 3.0,
        elongation: 1.0,
    }];
    fixture
        .solves
        .save(
            &PlateSolveOutcome::Solved(plate(0)),
            &fixture.lights[0],
            &PlateSolveStore::star_identity(&other_stars),
            None,
        )
        .unwrap();

    let result = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));

    assert!(result.world.is_none());
}

#[test]
fn the_stack_saved_in_the_project_reads_back_with_the_same_world_coordinates() {
    let fixture = WorldFixture::standard();
    fixture.solve(&fixture.lights[0], 0);
    let result = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));

    // The path the app takes: the project's results folder, written by the FITS writer.
    let saved = ProjectResults::new(fixture.root.join("results"))
        .save(
            result.image(),
            &ResultName {
                project_name: "Orion",
                ..ResultName::default()
            },
            0,
        )
        .unwrap();
    let read = FitsReader.read(&saved.path).unwrap();

    assert_eq!(read.metadata.wcs, Some(plate(0).wcs));
    assert_eq!((read.width(), read.height()), (WIDTH, HEIGHT));
}

#[test]
fn the_frame_report_of_a_solved_stack_summarises_its_field() {
    let fixture = WorldFixture::standard();
    fixture.solve(&fixture.lights[0], 0);
    let solved = fixture.first_result(&fixture.settings(Some(&fixture.lights[0])));
    let plain = fixture.first_result(&StackingSettings {
        reference: Some(fixture.lights[0].clone()),
        ..no_trails()
    });

    let field = FrameReportField::of_result(&solved, None).expect("a field");

    assert_eq!(field.solved_from, "light0.fits");
    assert!((field.pixel_scale - 3.24).abs() < 0.01);
    assert!((field.center_right_ascension - 80.0).abs() < 0.01);
    assert!(FrameReportField::of_result(&plain, None).is_none());
}

#[test]
fn a_world_with_its_own_wcs_puts_that_into_the_metadata_and_the_coverage_stays_along() {
    let canvas = Wcs {
        crval: SkyCoordinate {
            ra: 81.0,
            dec: -5.0,
        },
        crpix: PixelPoint { x: 10.0, y: 20.0 },
        cd: Matrix {
            m11: -0.0009,
            m12: 0.0,
            m21: 0.0,
            m22: -0.0009,
        },
        sip: None,
    };
    let frame = PathBuf::from("/lights/a.fits");
    let mut world = ReferenceWorld::new(frame.clone(), TilePlate::from(&plate(0)));
    world.wcs = canvas.clone();
    assert_eq!(world.plate, TilePlate::from(&plate(0)));
    assert_eq!(
        ReferenceWorld::new(frame, TilePlate::from(&plate(0))).wcs,
        plate(0).wcs
    );

    let image = ImageBuffer::new(2, 1, 1, vec![0.25, 0.5]).unwrap();
    let coverage = ImageBuffer::new(2, 1, 1, vec![1.0, 0.5]).unwrap();
    let stack = StackedResult {
        filter: None,
        integration: stack_stacking::IntegrationResult {
            image,
            rejection_map: None,
            rejections: Vec::new(),
            coverage: Some(coverage),
        },
        basis: None,
        variant: None,
        pass_events: None,
        world: None,
        mosaic: None,
    };
    let result = stack.with_world_coordinates(world.clone());

    assert_eq!(result.image().metadata.wcs, Some(canvas));
    assert_eq!(result.world, Some(world));
    assert_eq!(
        result
            .integration
            .coverage
            .as_ref()
            .map(|c| c.pixels().to_vec()),
        Some(vec![1.0, 0.5])
    );
}
