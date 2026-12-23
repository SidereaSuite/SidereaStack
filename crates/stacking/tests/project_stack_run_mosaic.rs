//! A project folder in mosaic mode, stacked without a window (Swift: the mosaic half of `ProjectStackRun`, SIDEREA-156, SIDEREA-254).
//! Two tiles of a synthetic star field are measured and their plate solutions injected into the project's `cache/analysis` stores (a
//! solve needs a sky and seconds); `prepare` reads the overview from them, adopts the tiles it proposes and the run stacks for real.
//! The result carries `-mosaic` in its name and a record that lists the tiles.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, SkyCoordinate};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::project_results::{ProjectResults, current_moment};
use stack_stacking::project_stack_run::{Configuration, ProjectStackRun};
use stack_stacking::{
    FrameAnalysis, FrameAnalysisOutcome, FrameGroup, FrameProject, NoBookmarks, PlateSolveOutcome,
    PlateSolveStore, ProjectFolder, SolvedPlate, StackingSession, UnrecognizedFrames,
};

// The mosaic checks want two tiles to share an area of at least 20 x 64 x 64 canvas pixels before they count as joined, so these
// frames are bigger than the ones of the other run tests: the tiles share 320 x 360 pixels.
const WIDTH: usize = 480;
const HEIGHT: usize = 360;
/// Tile B lies this many pixels to the right of tile A.
const SHIFT: f64 = 160.0;

fn tile_a_wcs() -> Wcs {
    Wcs {
        crval: SkyCoordinate::new(80.0, -5.4),
        crpix: PixelPoint { x: 239.5, y: 179.5 },
        cd: Matrix {
            m11: -0.0009,
            m12: 0.0,
            m21: 0.0,
            m22: -0.0009,
        },
        sip: None,
    }
}

fn tile_b_wcs() -> Wcs {
    let a = tile_a_wcs();
    Wcs {
        crval: a.sky_coordinate(PixelPoint {
            x: 239.5 + SHIFT,
            y: 179.5,
        }),
        ..a
    }
}

fn random(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    ((*state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
}

/// A light of the sky in tile A's pixels, `offset_x` to the right and shifted by `dither`.
fn light(offset_x: f64, dither: (f64, f64), seed: u64) -> ImageBuffer {
    let mut sky = 11u64;
    let stars: Vec<(f64, f64, f32)> = (0..420)
        .map(|_| {
            (
                8.0 + random(&mut sky) * (WIDTH as f64 + SHIFT - 16.0) - offset_x + dither.0,
                10.0 + random(&mut sky) * (HEIGHT - 20) as f64 + dither.1,
                (0.2 + 0.5 * random(&mut sky)) as f32,
            )
        })
        .collect();
    let mut noise = seed;
    let mut pixels = vec![0.12f32; WIDTH * HEIGHT];
    for pixel in &mut pixels {
        *pixel += 0.02 * (random(&mut noise) - 0.5) as f32;
    }
    for &(star_x, star_y, amplitude) in &stars {
        let (x0, y0) = (star_x.round() as i64, star_y.round() as i64);
        for y in (y0 - 8).max(0)..=(y0 + 8).min(HEIGHT as i64 - 1) {
            for x in (x0 - 8).max(0)..=(x0 + 8).min(WIDTH as i64 - 1) {
                let (dx, dy) = (x as f64 - star_x, y as f64 - star_y);
                pixels[y as usize * WIDTH + x as usize] +=
                    amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
            }
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .unwrap()
        .with_metadata(ImageMetadata {
            exposure_time: Some(60.0),
            frame_type: Some(FrameType::Light),
            ..ImageMetadata::default()
        })
}

/// Two tiles of three lights in `root/lights`, measured and solved in the stores of the project `root/Project`, which is in mosaic
/// mode.
fn mosaic_project(root: &Path) -> (ProjectFolder, Vec<PathBuf>) {
    let folder = ProjectFolder::new(root.join("Project"));
    let analysis = folder.analysis();
    let solves = PlateSolveStore::new(analysis.folder.clone());
    let mut urls = Vec::new();
    for (tile, wcs, offset) in [(1, tile_a_wcs(), 0.0), (2, tile_b_wcs(), SHIFT)] {
        for (index, dither) in [(0.0, 0.0), (2.5, -1.5), (-3.0, 2.0)]
            .into_iter()
            .enumerate()
        {
            let url = root.join(format!("lights/tile{tile}-{index}.fits"));
            std::fs::create_dir_all(url.parent().unwrap()).unwrap();
            FitsWriter
                .write(
                    &light(offset, dither, 1000 * tile as u64 + 100 * index as u64),
                    &url,
                )
                .unwrap();
            let measurement =
                FrameAnalysis::analyze(&url, None, &ImageFormatRegistry::portable()).unwrap();
            analysis
                .save(
                    &FrameAnalysisOutcome::Measured(measurement.clone()),
                    &url,
                    None,
                )
                .unwrap();
            solves
                .save(
                    &PlateSolveOutcome::Solved(SolvedPlate {
                        wcs: wcs.clone(),
                        matched_stars: 61,
                        used_stars: 80,
                        rms_arcsec: 0.8,
                        pixel_scale: 3.24,
                        solve_seconds: 2.5,
                        used_hints: false,
                    }),
                    &url,
                    &PlateSolveStore::star_identity(&measurement.stars),
                    None,
                )
                .unwrap();
            urls.push(url);
        }
    }
    let mut project = FrameProject::new("Mosaic Test");
    project.stack_settings.mosaic = true;
    project.merge(&StackingSession::scan(
        &urls,
        &Default::default(),
        UnrecognizedFrames::Unsorted,
        &ImageFormatRegistry::portable(),
    ));
    project.write(&folder, &NoBookmarks).unwrap();
    (folder, urls)
}

#[test]
fn a_mosaic_project_is_stacked_into_one_result_named_mosaic_with_a_record_that_lists_the_tiles() {
    let root = TempDir::new();
    let (folder, urls) = mosaic_project(root.path());
    let configuration = Configuration {
        catalog_directory: Some(stack_astrometry::repository_resource_dir(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        )),
        ..Configuration::default()
    };

    let inputs = ProjectStackRun::prepare(&folder, &NoBookmarks, &configuration).expect("inputs");
    // The tiles the overview proposed are in the project the run works on.
    assert_eq!(inputs.project.tiles.len(), 2);
    let overview = inputs.mosaic_overview.as_ref().expect("an overview");
    assert!(overview.blocking_message().is_none());
    assert!(inputs.settings.mosaic.is_some() && !inputs.settings.makes_rejection_map);

    let outcome = ProjectStackRun::perform(
        &inputs,
        current_moment(),
        &CancellationFlag::new(),
        std::sync::Arc::new(|_| {}),
    )
    .expect("a run");

    assert_eq!(outcome.stacks.len(), 1);
    let stack = &outcome.stacks[0];
    let info = stack.mosaic.as_ref().expect("the mosaic info");
    assert_eq!(info.placements.len(), 2);
    assert!(stack.rejection_map.is_none());
    assert!(outcome.mosaic_overview.is_some());
    let file = stack.result_file.as_ref().expect("a result file");
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        name.starts_with("Mosaic Test-mosaic-") && name.ends_with("Z.fits"),
        "{name}"
    );
    // The mosaic is wider than a tile and carries the canvas' world coordinates.
    let saved = FitsReader.read(file).unwrap();
    assert!(saved.width() > WIDTH && saved.metadata.wcs.is_some());

    let results = ProjectResults::new(folder.results_url());
    let record = results
        .report(&results.file_at(file))
        .unwrap()
        .expect("a record");
    let tiles = record.tiles.as_ref().expect("the tiles");
    assert_eq!(tiles.len(), 2);
    assert_eq!(
        tiles.iter().map(|tile| tile.lights).collect::<Vec<_>>(),
        [3, 3]
    );
    // Every light names its tile.
    let lights: Vec<_> = record
        .files
        .iter()
        .filter(|file| file.group == FrameGroup::Lights)
        .collect();
    assert_eq!(lights.len(), urls.len());
    assert!(lights.iter().all(|light| light.tile.is_some()));
    // The stack has world coordinates, so the record says which frame's plate solution it shows.
    let field = record.field.as_ref().expect("the sky of the mosaic");
    assert_eq!(field.solved_from, tiles[0].reference_file);
}
