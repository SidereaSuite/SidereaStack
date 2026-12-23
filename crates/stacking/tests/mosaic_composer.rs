//! Port of Swift's `MosaicComposerTests` (SIDEREA-156, SIDEREA-255): the composition of a mosaic from tile stacks on disk, with
//! four turned tiles of a synthetic sky, each with a level of its own.
//!
//! Differences from Swift: the random field is another one than Swift's (same generator, other uniform draw), the checks keep their
//! tolerances; `MosaicComposer::copied` returns a `Result`; the log text of a tile has no localized form here.

mod common;
mod mosaic_support;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use common::TempDir;
use mosaic_support::{sky, synthetic_wcs};
use stack_core::wcs::{PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_core::{ImageBuffer, StarDetector};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::error::StackingError;
use stack_stacking::mosaic::composer::{
    ComposedMosaic, MosaicComposer, MosaicTileInput, parked_directory,
};
use stack_stacking::mosaic::grid::{IntPoint, MosaicGrid, PixelRect, TileFootprint};
use stack_stacking::mosaic::placement::SeamCorrection;
use stack_stacking::mosaic::reference_world::{ReferenceWorld, TilePlate};
use stack_stacking::step::{StackingContext, StackingEvent};

/// Small deterministic generator (Swift: `FieldRandom`).
struct FieldRandom(u64);

impl FieldRandom {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next_u64() >> 11) as f64 / (1u64 << 53) as f64)
    }

    fn gaussian(&mut self) -> f64 {
        let u1 = self.uniform(f64::MIN_POSITIVE, 1.0);
        let u2 = self.uniform(0.0, 1.0);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

const WIDTH: usize = 320;
const HEIGHT: usize = 240;
const NOISE: f32 = 0.002;
const FWHM_SIGMA: f64 = 1.5;
const TRUTH_MARGIN: i64 = 40;
const TRUTH_WIDTH: usize = 600;
const TRUTH_HEIGHT: usize = 470;

#[derive(Clone)]
struct Spec {
    id: &'static str,
    shift: (f64, f64),
    rotation: f64,
    offset: f32,
    scale: f32,
    /// How far the tile's declared solution is off from where its stars really are, in its own pixels.
    solution_error: (f64, f64),
    /// The residual the tile's plate solution reports, in arcseconds.
    rms: f64,
}

fn specs() -> Vec<Spec> {
    let spec = |id, shift, rotation, offset, scale| Spec {
        id,
        shift,
        rotation,
        offset,
        scale,
        solution_error: (0.0, 0.0),
        rms: 0.3,
    };
    vec![
        spec("a", (0.0, 0.0), 0.0, 0.0, 1.0),
        spec("b", (180.0, 0.0), 3.0, 0.03, 0.8),
        spec("c", (0.0, 130.0), -2.0, -0.02, 1.25),
        spec("d", (180.0, 130.0), 5.0, 0.015, 0.9),
    ]
}

struct SceneStar {
    x: f64,
    y: f64,
    peak: f32,
}

/// A piece of sky seen by four overlapping tiles that are turned against each other, each with a level of its own, written as the
/// tile stacks and coverage files the composer reads. Tile "a" is the reference; the others sit 180 px right and 130 px down from it
/// in its raster R (2 arcsec per pixel, 320 x 240 pixels a tile, so that the overlaps hold whole 64 px boxes), turned by a few
/// degrees, with their own offset and scale. The sky is a soft nebula and 900 stars; star positions are known in R, so the truth for
/// any canvas pixel is exact.
struct Scene {
    reference: Wcs,
    stars: Vec<SceneStar>,
    /// The true sky at every whole pixel of R from (-40, -40) on, stars and all.
    truth_pixels: Vec<f32>,
}

impl Scene {
    fn shared() -> &'static Scene {
        static SCENE: OnceLock<Scene> = OnceLock::new();
        SCENE.get_or_init(Scene::new)
    }

    fn new() -> Scene {
        let mut random = FieldRandom(17);
        let stars: Vec<SceneStar> = (0..900)
            .map(|_| SceneStar {
                x: random.uniform(-15.0, 515.0),
                y: random.uniform(-15.0, 385.0),
                peak: random.uniform(0.2, 0.7) as f32,
            })
            .collect();
        let mut pixels = vec![0.0f32; TRUTH_WIDTH * TRUTH_HEIGHT];
        for y in 0..TRUTH_HEIGHT {
            for x in 0..TRUTH_WIDTH {
                pixels[y * TRUTH_WIDTH + x] = Self::nebula(
                    (x as i64 - TRUTH_MARGIN) as f64,
                    (y as i64 - TRUTH_MARGIN) as f64,
                );
            }
        }
        for star in &stars {
            Self::add_star(
                star.x + TRUTH_MARGIN as f64,
                star.y + TRUTH_MARGIN as f64,
                star.peak,
                &mut pixels,
                TRUTH_WIDTH,
                TRUTH_HEIGHT,
            );
        }
        Scene {
            reference: synthetic_wcs(sky(), 2.0, 0.0, false, WIDTH, HEIGHT),
            stars,
            truth_pixels: pixels,
        }
    }

    /// Adds a star's Gaussian, sampled at the pixel centers around (`x`, `y`), to an image.
    fn add_star(x: f64, y: f64, peak: f32, pixels: &mut [f32], width: usize, height: usize) {
        let (cx, cy) = (x.round() as i64, y.round() as i64);
        let (top, bottom) = ((cy - 8).max(0), (cy + 9).min(height as i64));
        let (left, right) = ((cx - 8).max(0), (cx + 9).min(width as i64));
        if top >= bottom || left >= right {
            return;
        }
        for py in top..bottom {
            for px in left..right {
                let d2 = (x - px as f64).powi(2) + (y - py as f64).powi(2);
                pixels[py as usize * width + px as usize] +=
                    peak * (-d2 / (2.0 * FWHM_SIGMA * FWHM_SIGMA)).exp() as f32;
            }
        }
    }

    /// The WCS that really describes the tile.
    fn truth(&self, spec: &Spec) -> Wcs {
        let center = self.reference.sky_coordinate(PixelPoint {
            x: 159.5 + spec.shift.0,
            y: 119.5 + spec.shift.1,
        });
        synthetic_wcs(center, 2.0, spec.rotation, false, WIDTH, HEIGHT)
    }

    /// The solution handed to the composer: the true one, moved by the tile's error.
    fn declared(&self, spec: &Spec) -> Wcs {
        let mut wcs = self.truth(spec);
        wcs.crpix = PixelPoint {
            x: wcs.crpix.x + spec.solution_error.0,
            y: wcs.crpix.y + spec.solution_error.1,
        };
        wcs
    }

    /// The sky without stars at a position of R.
    fn nebula(x: f64, y: f64) -> f32 {
        0.1 + 0.08
            * (-((x - 250.0).powi(2) + (y - 185.0).powi(2)) / (2.0 * 90.0 * 90.0)).exp() as f32
    }

    /// The true sky at the whole pixel (`x`, `y`) of R, stars and all.
    fn sky(&self, x: i64, y: i64) -> f32 {
        self.truth_pixels[(y + TRUTH_MARGIN) as usize * TRUTH_WIDTH + (x + TRUTH_MARGIN) as usize]
    }

    /// The tile as the integration would have left it: sky, offset, scale and noise, three NaN pixels at the rim.
    fn stack(&self, spec: &Spec, seed: u64) -> (ImageBuffer, ImageBuffer) {
        let wcs = self.truth(spec);
        let mut random = FieldRandom(seed);
        let mut pixels = vec![f32::NAN; WIDTH * HEIGHT];
        let mut coverage = vec![0.0f32; WIDTH * HEIGHT];
        let mut values = vec![0.0f32; WIDTH * HEIGHT];
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let position = self
                    .reference
                    .pixel(wcs.sky_coordinate(PixelPoint {
                        x: x as f64,
                        y: y as f64,
                    }))
                    .expect("a position");
                values[y * WIDTH + x] = Self::nebula(position.x, position.y);
            }
        }
        // The stars in this tile's pixels.
        for star in &self.stars {
            let sky = self.reference.sky_coordinate(PixelPoint {
                x: star.x,
                y: star.y,
            });
            if let Some(p) = wcs.pixel(sky) {
                Self::add_star(p.x, p.y, star.peak, &mut values, WIDTH, HEIGHT);
            }
        }
        for y in 3..HEIGHT - 3 {
            for x in 3..WIDTH - 3 {
                pixels[y * WIDTH + x] = (values[y * WIDTH + x] - spec.offset) / spec.scale
                    + NOISE * random.gaussian() as f32;
                coverage[y * WIDTH + x] = 1.0;
            }
        }
        let mut image = ImageBuffer::new(WIDTH, HEIGHT, 1, pixels).expect("an image");
        image
            .metadata
            .header_cards
            .insert("NCOMBINE".into(), "10".into());
        (
            image,
            ImageBuffer::new(WIDTH, HEIGHT, 1, coverage).expect("an image"),
        )
    }
}

fn plate(wcs: Wcs, rms: f64) -> TilePlate {
    TilePlate {
        wcs,
        rms_arcsec: rms,
    }
}

fn input(
    spec_id: &str,
    (stack, coverage): (PathBuf, PathBuf),
    wcs: Wcs,
    rms: f64,
    frames: usize,
    seconds: f64,
    title: &str,
) -> MosaicTileInput {
    MosaicTileInput {
        tile: spec_id.to_string(),
        title: title.to_string(),
        stack,
        coverage,
        world: ReferenceWorld::new(
            PathBuf::from(format!("/lights/{spec_id}.fits")),
            plate(wcs, rms),
        ),
        frames,
        seconds,
    }
}

fn context(
    folder: &std::path::Path,
    report: impl Fn(StackingEvent) + Send + Sync + 'static,
) -> StackingContext {
    StackingContext::new(folder, Arc::new(ImageFormatRegistry::portable()))
        .with_sink(Arc::new(report))
}

/// Writes a scene into a folder and composes it.
struct Run {
    folder: TempDir,
    inputs: Vec<MosaicTileInput>,
    grid: MosaicGrid,
    stacks: std::collections::BTreeMap<String, ImageBuffer>,
}

impl Run {
    fn new() -> Run {
        Run::with(Scene::shared(), &specs(), None)
    }

    /// `reference_sip` is a distortion the plate solution of tile "a" has although the pixels of its stack follow the plain
    /// projection: the canvas copies tile "a" as it is, so its stars stand where the plain projection puts them.
    fn with(scene: &Scene, specs: &[Spec], reference_sip: Option<Sip>) -> Run {
        let folder = TempDir::new();
        let files = folder.path().join("tiles");
        std::fs::create_dir_all(&files).expect("a folder");
        let mut inputs = Vec::new();
        let mut stacks = std::collections::BTreeMap::new();
        let mut footprints = Vec::new();
        for (index, spec) in specs.iter().enumerate() {
            let (image, coverage) = scene.stack(spec, index as u64 + 1);
            let stack_file = files.join(format!("{}-stack.fits", spec.id));
            let coverage_file = files.join(format!("{}-coverage.fits", spec.id));
            FitsWriter.write(&image, &stack_file).expect("a stack");
            FitsWriter
                .write(&coverage, &coverage_file)
                .expect("a coverage");
            let mut wcs = scene.declared(spec);
            if spec.id == "a" {
                wcs.sip = reference_sip.clone();
            }
            inputs.push(input(
                spec.id,
                (stack_file, coverage_file),
                wcs.clone(),
                spec.rms,
                10,
                1800.0,
                &format!("Tile {}", spec.id),
            ));
            footprints.push(TileFootprint {
                tile: spec.id.to_string(),
                width: WIDTH,
                height: HEIGHT,
                wcs,
            });
            stacks.insert(spec.id.to_string(), image);
        }
        let grid = MosaicGrid::make(&footprints, "a").expect("a grid");
        Run {
            folder,
            inputs,
            grid,
            stacks,
        }
    }

    fn compose(&self) -> Result<ComposedMosaic, StackingError> {
        self.compose_with(512, |_| {})
    }

    fn compose_with(
        &self,
        band_rows: usize,
        report: impl Fn(StackingEvent) + Send + Sync + 'static,
    ) -> Result<ComposedMosaic, StackingError> {
        let composer = MosaicComposer {
            band_rows,
            ..MosaicComposer::default()
        };
        composer.compose(
            &self.inputs,
            &self.grid,
            Some("L"),
            &context(self.folder.path(), report),
        )
    }

    /// What lies in the working directory besides the tile files.
    fn leftovers(&self) -> Vec<String> {
        std::fs::read_dir(self.folder.path())
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| name != "tiles")
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Stars with no other within 9 px: a detection near one of these belongs to it.
fn isolated(scene: &Scene) -> Vec<&SceneStar> {
    scene
        .stars
        .iter()
        .filter(|star| {
            !scene.stars.iter().any(|other| {
                (other.x != star.x || other.y != star.y)
                    && (other.x - star.x).hypot(other.y - star.y) < 9.0
            })
        })
        .collect()
}

/// The true sky at a canvas pixel.
fn truth(scene: &Scene, grid: &MosaicGrid, x: i64, y: i64) -> f32 {
    scene.sky(x - grid.reference_origin.x, y - grid.reference_origin.y)
}

/// Canvas pixels well inside the area the four tiles cover (in R: 22 px from the outer edge of the union).
fn interior(grid: &MosaicGrid) -> Vec<(i64, i64)> {
    let mut pixels = Vec::new();
    for y in grid.reference_origin.y + 22..grid.reference_origin.y + 348 {
        for x in grid.reference_origin.x + 22..grid.reference_origin.x + 478 {
            pixels.push((x, y));
        }
    }
    pixels
}

#[test]
fn four_turned_tiles_with_their_own_levels_compose_to_the_sky_they_were_cut_from() {
    let scene = Scene::shared();
    let run = Run::new();
    let ComposedMosaic {
        image: mosaic,
        placements,
    } = run.compose().expect("a mosaic");

    assert!(
        mosaic.width() == run.grid.width
            && mosaic.height() == run.grid.height
            && mosaic.channel_count() == 1
    );
    let (mut squares, mut count) = (0.0f64, 0usize);
    for (x, y) in interior(&run.grid) {
        let error = mosaic.pixels()[y as usize * mosaic.width() + x as usize] as f64
            - truth(scene, &run.grid, x, y) as f64;
        squares += error * error;
        count += 1;
    }
    let rms = (squares / count as f64).sqrt();
    assert!(rms < 2.0 * NOISE as f64 * 1.25, "rms {rms}");

    // Each tile's own scale was found from the stars the tiles share.
    for spec in specs() {
        let placement = placements
            .iter()
            .find(|placement| placement.tile == spec.id)
            .expect("a placement");
        assert!(
            (placement.background.scale - spec.scale as f64).abs() < 0.02 * spec.scale as f64,
            "{}: {}",
            spec.id,
            placement.background.scale
        );
    }
}

#[test]
fn the_stars_land_within_a_tenth_of_a_pixel_of_where_they_belong() {
    let scene = Scene::shared();
    let run = Run::new();
    let mosaic = run.compose().expect("a mosaic").image;
    let found = StarDetector {
        max_stars: 400,
        ..StarDetector::default()
    }
    .detect(&mosaic);
    let candidates = isolated(scene);
    let mut errors: Vec<f64> = Vec::new();
    for star in found.iter().filter(|star| star.snr > 30.0) {
        // The star of the sky nearest to the detection.
        let x = star.x - run.grid.reference_origin.x as f64;
        let y = star.y - run.grid.reference_origin.y as f64;
        if !(x > 22.0 && x < 478.0 && y > 22.0 && y < 348.0) {
            continue;
        }
        let Some(nearest) = candidates.iter().min_by(|a, b| {
            (a.x - x)
                .hypot(a.y - y)
                .total_cmp(&(b.x - x).hypot(b.y - y))
        }) else {
            continue;
        };
        let distance = (nearest.x - x).hypot(nearest.y - y);
        if distance < 1.5 {
            errors.push(distance);
        }
    }
    let worst = errors.iter().copied().fold(0.0f64, f64::max);
    assert!(errors.len() >= 40, "only {} stars measured", errors.len());
    assert!(worst < 0.1, "worst error {worst} px");
}

#[test]
fn the_reference_tile_is_taken_over_as_it_is_where_no_other_tile_reaches() {
    let run = Run::new();
    let ComposedMosaic {
        image: mosaic,
        placements,
    } = run.compose().expect("a mosaic");
    let stack = &run.stacks["a"];
    // Tile a alone covers the top left of its area (b begins at x 180, c at y 130, minus rotation, rim and resampling).
    let (mut different, mut checked) = (0, 0);
    for y in 8..120usize {
        for x in 8..170usize {
            let canvas = mosaic.pixels()[(y + run.grid.reference_origin.y as usize)
                * mosaic.width()
                + x
                + run.grid.reference_origin.x as usize];
            checked += 1;
            if canvas.to_bits() != stack.pixels()[y * stack.width() + x].to_bits() {
                different += 1;
            }
        }
    }
    assert!(
        checked == 112 * 162 && different == 0,
        "{different} of {checked} pixels differ"
    );
    let reference = placements
        .iter()
        .find(|placement| placement.tile == "a")
        .expect("tile a");
    assert!(
        reference.correction == SeamCorrection::NONE
            && reference.background.scale == 1.0
            && reference.background.planes == [Default::default()]
    );
}

#[test]
fn the_seam_stars_see_the_reference_tile_without_the_distortion_of_its_solution() {
    // The reference tile is copied onto a plain projection, so its SIP does not apply to its stars: a neighbour that fits the plain
    // projection needs no correction. With the SIP applied to the reference's stars the neighbour would be pulled by the 2.2 px of
    // this (constant, so that it stays within what a correction may take) distortion.
    let sip = Sip {
        a: Polynomial::new(
            2,
            vec![Term {
                p: 0,
                q: 0,
                coefficient: 2.0,
            }],
        ),
        b: Polynomial::new(
            2,
            vec![Term {
                p: 0,
                q: 0,
                coefficient: -1.0,
            }],
        ),
        inverse: None,
    };
    let run = Run::with(Scene::shared(), &specs()[..2], Some(sip));
    let placements = run.compose().expect("a mosaic").placements;
    let correction = placements
        .iter()
        .find(|placement| placement.tile == "b")
        .expect("tile b")
        .correction;
    assert!(
        correction.dx.hypot(correction.dy) < 0.3,
        "shift {}, {}",
        correction.dx,
        correction.dy
    );
}

#[test]
fn a_hot_pixel_does_not_lift_the_level_below_which_a_star_counts_as_not_saturated() {
    // 200 x 200 pixels at 0.1, a star of 40 pixels at 0.6 and one hot pixel at 5.
    let mut pixels = vec![0.1f32; 200 * 200];
    for index in 0..40 {
        pixels[1000 + index] = 0.6;
    }
    pixels[30_000] = 5.0;
    let mono = ImageBuffer::new(200, 200, 1, pixels).expect("an image");
    assert_eq!(MosaicComposer::bright_level(&mono), 0.6);

    // Colour: the luminance is the mean of the channels, a gap in any channel is no data.
    let mut colour = vec![0.1f32; 3 * 200 * 200];
    for index in 0..40 {
        for (channel, value) in [0.9f32, 0.6, 0.3].into_iter().enumerate() {
            colour[channel * 40_000 + 1000 + index] = value;
        }
    }
    colour[30_000] = 5.0;
    colour[40_000 + 31_000] = f32::NAN;
    let level =
        MosaicComposer::bright_level(&ImageBuffer::new(200, 200, 3, colour).expect("an image"));
    assert!((level - 0.6).abs() < 1e-6, "{level}");
}

#[test]
fn the_noise_of_a_tile_is_measured_before_it_is_resampled() {
    // Two flat tiles with the same white noise, the second one turned by 3 degrees against the first: resampling it smooths its
    // noise, but the weight of a tile has to follow the noise it was stacked with, so both get the same.
    let scene = Scene::shared();
    let folder = TempDir::new();
    let mut inputs = Vec::new();
    let mut footprints = Vec::new();
    for (index, spec) in specs().iter().take(2).enumerate() {
        let mut random = FieldRandom(40 + index as u64);
        let count = WIDTH * HEIGHT;
        let stack = ImageBuffer::new(
            WIDTH,
            HEIGHT,
            1,
            (0..count)
                .map(|_| 0.1 + NOISE * random.gaussian() as f32)
                .collect(),
        )
        .expect("an image");
        let coverage = ImageBuffer::filled(WIDTH, HEIGHT, 1, 1.0).expect("an image");
        let stack_file = folder.join(&format!("{}-stack.fits", spec.id));
        let coverage_file = folder.join(&format!("{}-coverage.fits", spec.id));
        FitsWriter.write(&stack, &stack_file).expect("a stack");
        FitsWriter
            .write(&coverage, &coverage_file)
            .expect("a coverage");
        let wcs = scene.truth(spec);
        inputs.push(input(
            spec.id,
            (stack_file, coverage_file),
            wcs.clone(),
            0.3,
            10,
            1800.0,
            &format!("Tile {}", spec.id),
        ));
        footprints.push(TileFootprint {
            tile: spec.id.to_string(),
            width: WIDTH,
            height: HEIGHT,
            wcs,
        });
    }
    let grid = MosaicGrid::make(&footprints, "a").expect("a grid");
    let placements = MosaicComposer::default()
        .compose(&inputs, &grid, None, &context(folder.path(), |_| {}))
        .expect("a mosaic")
        .placements;

    let noise: Vec<f64> = placements
        .iter()
        .map(|placement| placement.background.noise)
        .collect();
    assert!(
        noise.iter().all(|&value| value > 0.0015 && value < 0.0025),
        "{noise:?}"
    );
    assert!((noise[1] / noise[0] - 1.0).abs() < 0.03, "{noise:?}");
}

#[test]
fn copying_a_tile_that_lies_outside_the_box_gives_an_empty_image_instead_of_crashing() {
    let source = ImageBuffer::filled(4, 3, 1, 1.0).expect("an image");
    let box_ = PixelRect {
        x: 0,
        y: 0,
        width: 10,
        height: 10,
    };
    for (x, y) in [(100, 0), (0, 100), (-200, 0), (0, -50), (10, 0)] {
        let copy = MosaicComposer::copied(&source, box_, IntPoint { x, y }).expect("a copy");
        assert!(
            copy.pixels().len() == 100 && copy.pixels().iter().all(|value| value.is_nan()),
            "origin {x}, {y}"
        );
    }
    // Partly inside: the part that lies in the box is taken over.
    let partly = MosaicComposer::copied(&source, box_, IntPoint { x: -2, y: 1 }).expect("a copy");
    assert_eq!(
        partly
            .pixels()
            .iter()
            .filter(|value| !value.is_nan())
            .count(),
        2 * 3
    );
}

#[test]
fn the_band_size_does_not_change_the_image() {
    let run = Run::new();
    let wide = run.compose_with(512, |_| {}).expect("a mosaic").image;
    let narrow = run.compose_with(7, |_| {}).expect("a mosaic").image;
    assert_eq!(wide.pixels(), narrow.pixels());
    // A band that does not divide the height, and one of a single row, too.
    assert_eq!(
        run.compose_with(1, |_| {})
            .expect("a mosaic")
            .image
            .pixels(),
        wide.pixels()
    );
}

#[test]
fn the_result_carries_the_mosaics_world_coordinates_and_the_count_of_all_frames() {
    let run = Run::new();
    let ComposedMosaic {
        image: mosaic,
        placements,
    } = run.compose().expect("a mosaic");
    assert_eq!(mosaic.metadata.wcs.as_ref(), Some(&run.grid.wcs));
    assert!(
        mosaic
            .metadata
            .wcs
            .as_ref()
            .is_some_and(|wcs| wcs.sip.is_none())
    );
    let card = |name: &str| mosaic.metadata.header_cards.get(name).map(String::as_str);
    assert_eq!(card("NCOMBINE"), Some("40"));
    assert_eq!(card("MOSAIC"), Some("T"));
    assert_eq!(card("MOSTILES"), Some("4"));
    assert!(mosaic.metadata.bayer_pattern.is_none());
    let tiles: Vec<&str> = placements.iter().map(|p| p.tile.as_str()).collect();
    assert_eq!(tiles, ["a", "b", "c", "d"]);
    assert!(placements.iter().all(|placement| placement.frames == 10
        && placement.seconds == 1800.0
        && Some(&placement.box_) == run.grid.boxes.get(&placement.tile)));
    assert_eq!(placements[0].reference, PathBuf::from("/lights/a.fits"));
    assert_eq!(placements[0].title, "Tile a");
    // It survives the FITS file: the header says so and the pixels are the same.
    let file = run.folder.join("mosaic.fits");
    FitsWriter.write(&mosaic, &file).expect("a file");
    let back = FitsReader.read(&file).expect("a mosaic");
    assert_eq!(back.pixels(), mosaic.pixels());
    assert_eq!(
        back.metadata.header_cards.get("MOSAIC").map(String::as_str),
        Some("T")
    );
}

#[test]
fn the_temporary_files_are_gone_afterwards() {
    let run = Run::new();
    // While it runs the resampled tiles are on disk: the first progress report after resampling finds the folder.
    let seen = Arc::new(AtomicBool::new(false));
    let folder = run.folder.path().to_path_buf();
    let parked = parked_directory(&folder, Some("L"));
    let flag = Arc::clone(&seen);
    run.compose_with(512, move |event| {
        if let StackingEvent::Progress { completed, .. } = event
            && completed >= 70
            && parked.exists()
        {
            flag.store(true, Ordering::Relaxed);
        }
    })
    .expect("a mosaic");
    assert!(
        seen.load(Ordering::Relaxed),
        "the folder of the resampled tiles was never there"
    );
    assert!(run.leftovers().is_empty(), "{:?}", run.leftovers());
}

#[test]
fn the_temporary_files_are_gone_after_a_failure_too() {
    let run = Run::new();
    // The last tile's coverage file is gone: the first tiles are resampled and parked by then.
    std::fs::remove_file(&run.inputs[3].coverage).expect("a file to remove");
    assert!(run.compose().is_err());
    assert!(run.leftovers().is_empty(), "{:?}", run.leftovers());
}

#[test]
fn progress_goes_from_zero_to_a_hundred_under_the_steps_name() {
    let run = Run::new();
    let percents: Arc<Mutex<Vec<usize>>> = Arc::default();
    let names: Arc<Mutex<std::collections::BTreeSet<String>>> = Arc::default();
    let (percents_sink, names_sink) = (Arc::clone(&percents), Arc::clone(&names));
    run.compose_with(512, move |event| {
        if let StackingEvent::Progress {
            step,
            completed,
            total,
            ..
        } = event
        {
            names_sink.lock().expect("names").insert(step);
            percents_sink
                .lock()
                .expect("percents")
                .push(completed * 100 / total);
        }
    })
    .expect("a mosaic");
    let percents = percents.lock().expect("percents").clone();
    assert!(percents.first() == Some(&0) && percents.last() == Some(&100));
    assert!(percents.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(
        names.lock().expect("names").iter().collect::<Vec<_>>(),
        [&MosaicComposer::name(Some("L"))]
    );
    assert_eq!(MosaicComposer::name(Some("L")), "Compose Mosaic L");
}

#[test]
fn a_tile_whose_solution_is_off_by_a_pixel_and_a_half_is_pulled_onto_its_neighbours() {
    let mut specs = specs();
    specs[1].solution_error = (1.5, -1.0);
    let scene = Scene::shared();
    let run = Run::with(scene, &specs, None);
    let ComposedMosaic {
        image: mosaic,
        placements,
    } = run.compose().expect("a mosaic");
    let b = placements
        .iter()
        .find(|placement| placement.tile == "b")
        .expect("tile b")
        .correction;
    assert!(
        (b.dx.hypot(b.dy) - 1.5f64.hypot(1.0)).abs() < 0.25,
        "correction {b:?}"
    );
    // Stars in the part of the sky only b covers (right of tile a, above tile d) are where they belong.
    let found = StarDetector {
        max_stars: 400,
        ..StarDetector::default()
    }
    .detect(&mosaic);
    let candidates = isolated(scene);
    let mut errors: Vec<f64> = Vec::new();
    for star in found.iter().filter(|star| star.snr > 30.0) {
        let x = star.x - run.grid.reference_origin.x as f64;
        let y = star.y - run.grid.reference_origin.y as f64;
        if !(x > 335.0 && x < 478.0 && y > 22.0 && y < 115.0) {
            continue;
        }
        let Some(nearest) = candidates.iter().min_by(|a, b| {
            (a.x - x)
                .hypot(a.y - y)
                .total_cmp(&(b.x - x).hypot(b.y - y))
        }) else {
            continue;
        };
        let distance = (nearest.x - x).hypot(nearest.y - y);
        if distance < 3.0 {
            errors.push(distance);
        }
    }
    let worst = errors.iter().copied().fold(0.0f64, f64::max);
    assert!(errors.len() >= 3, "only {} stars measured", errors.len());
    assert!(worst < 0.35, "worst error {worst} px");
}

#[test]
fn a_tile_that_cannot_be_reconciled_keeps_its_solution_and_the_log_says_so() {
    let mut specs = specs();
    // Its solution claims 3 arcsec of residual, so stars 4.4 px off still pair; a correction of that size is more than stars may ask
    // for.
    specs[1].solution_error = (4.4, 0.0);
    specs[1].rms = 3.0;
    let run = Run::with(Scene::shared(), &specs, None);
    let messages: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&messages);
    let placements = run
        .compose_with(512, move |event| {
            if let StackingEvent::Message(text) = event {
                sink.lock()
                    .expect("messages")
                    .push(text.english().to_string());
            }
        })
        .expect("a mosaic")
        .placements;
    assert_eq!(
        placements
            .iter()
            .find(|placement| placement.tile == "b")
            .map(|placement| placement.correction),
        Some(SeamCorrection::NONE)
    );
    assert!(
        messages
            .lock()
            .expect("messages")
            .contains(&"b: seam stars disagree with the plate solution, not used".to_string())
    );
}

#[test]
fn tiles_of_a_different_channel_count_are_refused() {
    let run = Run::new();
    let rgb = ImageBuffer::filled(WIDTH, HEIGHT, 3, 0.2).expect("an image");
    FitsWriter
        .write(&rgb, &run.inputs[2].stack)
        .expect("a stack");
    let error = run.compose().expect_err("a refused mosaic");
    assert_eq!(
        error,
        StackingError::FrameSizeMismatch {
            width: 320,
            height: 240,
            channel_count: 1
        }
    );
    assert!(run.leftovers().is_empty(), "{:?}", run.leftovers());
}

#[test]
fn a_color_mosaic_keeps_its_channels_apart() {
    // Two tiles of a flat color sky (0.1 / 0.2 / 0.3), the second 0.02 higher in every channel: the channels come out as they went in.
    let scene = Scene::shared();
    let folder = TempDir::new();
    let mut inputs = Vec::new();
    let mut footprints = Vec::new();
    for (index, spec) in specs().iter().take(2).enumerate() {
        let mut random = FieldRandom(30 + index as u64);
        let mut image = ImageBuffer::filled(320, 240, 3, f32::NAN).expect("an image");
        let mut coverage = ImageBuffer::filled(320, 240, 1, 0.0).expect("an image");
        for y in 3..237 {
            for x in 3..317 {
                for channel in 0..3 {
                    image.pixels_mut()[channel * 76800 + y * 320 + x] = 0.1 * (channel + 1) as f32
                        + if index == 1 { 0.02 } else { 0.0 }
                        + 0.002 * random.gaussian() as f32;
                }
                coverage.pixels_mut()[y * 320 + x] = 1.0;
            }
        }
        let stack_file = folder.join(&format!("{}-stack.fits", spec.id));
        let coverage_file = folder.join(&format!("{}-coverage.fits", spec.id));
        FitsWriter.write(&image, &stack_file).expect("a stack");
        FitsWriter
            .write(&coverage, &coverage_file)
            .expect("a coverage");
        let wcs = scene.declared(spec);
        inputs.push(input(
            spec.id,
            (stack_file, coverage_file),
            wcs.clone(),
            0.3,
            5,
            100.0,
            spec.id,
        ));
        footprints.push(TileFootprint {
            tile: spec.id.to_string(),
            width: 320,
            height: 240,
            wcs,
        });
    }
    let grid = MosaicGrid::make(&footprints, "a").expect("a grid");
    let mosaic = MosaicComposer::default()
        .compose(&inputs, &grid, None, &context(folder.path(), |_| {}))
        .expect("a mosaic")
        .image;
    assert_eq!(mosaic.channel_count(), 3);
    // The overlap holds the levels of the reference tile in every channel (no stars: the tiles share none, so the scale is 1).
    let plane = mosaic.pixels_per_channel();
    let (x, y) = (
        (grid.reference_origin.x + 250) as usize,
        (grid.reference_origin.y + 120) as usize,
    );
    for channel in 0..3 {
        let value = mosaic.pixels()[channel * plane + y * mosaic.width() + x];
        assert!(
            (value - 0.1 * (channel + 1) as f32).abs() < 0.004,
            "channel {channel}: {value}"
        );
    }
}
