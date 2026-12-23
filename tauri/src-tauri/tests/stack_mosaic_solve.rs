//! The Stack step solves the references of the mosaic tiles itself (SIDEREA-259): a project without stored solutions ends up with
//! every tile solved, so the start checks stop naming the missing solutions.

mod stack_support;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use stack_app_lib::stack::activity::Activity;
use stack_app_lib::stack::host::StoreHost;
use stack_app_lib::stack::run::Emit;
use stack_app_lib::stack::state::{Options, StackState};
use stack_astrometry::PlateSolution;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{FrameType, ImageBuffer, ImageMetadata, SkyCoordinate};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::project_stack_run::Configuration;
use stack_stacking::{
    CancellationFlag, FrameAnalyzer, FrameProject, MosaicTile, NoBookmarks, ProjectFolder,
    StackingSession, UnrecognizedFrames,
};
use stack_support::{Events, TempDir};

const WIDTH: usize = 480;
const HEIGHT: usize = 360;
/// Degrees per pixel of the hand-written plates (1 arcsecond).
const SCALE: f64 = 1.0 / 3600.0;

/// A light with 20 stars on a flat background; `seed` moves the stars, so the tiles do not look alike.
fn light(seed: u64) -> ImageBuffer {
    let mut random = seed;
    let mut next = move || {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((random >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    let stars: Vec<(f64, f64, f32)> = (0..20)
        .map(|_| {
            (
                12.0 + next() * (WIDTH - 24) as f64,
                12.0 + next() * (HEIGHT - 24) as f64,
                (0.3 + 0.5 * next()) as f32,
            )
        })
        .collect();
    let mut pixels = vec![0.08_f32; WIDTH * HEIGHT];
    for (star_x, star_y, amplitude) in stars {
        for y in (star_y as usize).saturating_sub(8)..(star_y as usize + 9).min(HEIGHT) {
            for x in (star_x as usize).saturating_sub(8)..(star_x as usize + 9).min(WIDTH) {
                let (dx, dy) = (x as f64 - star_x, y as f64 - star_y);
                pixels[y * WIDTH + x] +=
                    amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
            }
        }
    }
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        frame_type: Some(FrameType::Light),
        date_obs: Some(format!("2026-04-20T22:{:02}:00", seed % 60)),
        ..ImageMetadata::default()
    };
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .expect("an image")
        .with_metadata(metadata)
}

/// The plate of tile `index` (0, 1): the same scale and orientation, the second tile 120 px further along x, so the two overlap by
/// 360 x 360 px.
fn plate(index: usize) -> PlateSolution {
    PlateSolution {
        wcs: Wcs {
            crval: SkyCoordinate::new(10.0 + index as f64 * 120.0 * SCALE, 0.0),
            crpix: PixelPoint {
                x: (WIDTH as f64 - 1.0) / 2.0,
                y: (HEIGHT as f64 - 1.0) / 2.0,
            },
            cd: Matrix {
                m11: SCALE,
                m12: 0.0,
                m21: 0.0,
                m22: SCALE,
            },
            sip: None,
        },
        matched_stars: 20,
        used_stars: 20,
        rms_arcsec: 0.4,
        pixel_scale: 1.0,
        solve_seconds: 0.0,
        used_hints: false,
        quads_tried: 1,
        candidates_checked: 1,
    }
}

/// A mosaic project with one analyzed light in each of two tiles and no stored plate solution.
fn mosaic_project(root: &std::path::Path) -> (Arc<StoreHost>, ProjectFolder) {
    let directory = root.join("frames");
    std::fs::create_dir_all(&directory).unwrap();
    let urls: Vec<PathBuf> = (0..2)
        .map(|index| {
            let path = directory.join(format!("light-{index}.fits"));
            FitsWriter.write(&light(1 + index as u64), &path).unwrap();
            path
        })
        .collect();
    let mut project = FrameProject::new("Mosaic Solve");
    project.merge(&StackingSession::scan(
        &urls,
        &Default::default(),
        UnrecognizedFrames::Unsorted,
        &ImageFormatRegistry::portable(),
    ));
    project.stack_settings.mosaic = true;
    project.tiles = vec![
        MosaicTile::new("tile-1", 1, SkyCoordinate::new(10.0, 0.0)),
        MosaicTile::new("tile-2", 2, SkyCoordinate::new(10.04, 0.0)),
    ];
    project.tile_overrides = urls
        .iter()
        .zip(["tile-1", "tile-2"])
        .map(|(url, tile)| (url.clone(), tile.to_string()))
        .collect();
    let folder = ProjectFolder::new(root.join("Project"));
    project.write(&folder, &NoBookmarks).expect("the manifest");
    // The Analyze step has measured the lights.
    FrameAnalyzer::new(folder.analysis())
        .analyze(&urls, None, &CancellationFlag::new(), &mut |_, _| {})
        .expect("the lights are measured");
    (Arc::new(StoreHost::new(folder.clone(), project)), folder)
}

#[test]
fn the_references_of_the_tiles_are_solved_in_the_background_and_start_is_no_longer_blocked() {
    let root = TempDir::new();
    let (host, _) = mosaic_project(root.path());
    let events = Events::default();
    let emit: Emit = events.emit();
    let options = Options {
        configuration: Configuration::default(),
    };
    // Tile 1 is solved first (one solve at a time, in the order of the tiles).
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let state = StackState::new(
        host,
        Activity::new(),
        root.path().join("queue.json"),
        &options,
        emit,
    )
    .with_tile_solve_function(Arc::new(move |_, _, _, _, _, _| {
        Ok(plate(counted.fetch_add(1, Ordering::SeqCst)))
    }));

    // Nothing is stored yet: the tiles wait for their solution and Start is blocked by it.
    let before = state.mosaic(&options).unwrap().unwrap();
    assert_eq!(before.tiles_unsolved, 2, "{before:?}");

    state.wait_for_tile_solves();
    let after = state.mosaic(&options).unwrap().unwrap();
    let solves: Vec<&str> = after.tables[0].rows.iter().map(|row| row.solve).collect();
    assert_eq!(solves, ["solved", "solved"], "{after:?}");
    assert_eq!(after.tiles_unsolved, 0);
    assert_eq!(after.blocking, None, "{:?}", after.checks);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "each reference is solved once"
    );
    assert!(
        events
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|(name, _)| name == "stack-mosaic-changed"),
        "the window hears of the solved tiles"
    );
}
