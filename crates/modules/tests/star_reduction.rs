//! Port of `StarReductionModuleTests` (DetailModuleTests.swift).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ParameterValues, ProcessingModule, Star,
    StarDetector, StarMask,
};
use stack_modules::StarReductionModule;
use support::{invalid_parameter_id, values_of};

const WIDTH: usize = 160;
const HEIGHT: usize = 120;

/// SplitMix64 with Box-Muller on top, the generator of the Swift tests.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) + 1) as f64 / 9_007_199_254_740_992.0
    }

    fn gaussian(&mut self) -> f64 {
        let radius = (-2.0 * self.unit().ln()).sqrt();
        radius * (2.0 * std::f64::consts::PI * self.unit()).cos()
    }
}

struct Spec {
    x: f64,
    y: f64,
    amplitude: f32,
    sigma: f64,
}

const SPECS: [Spec; 4] = [
    Spec {
        x: 30.3,
        y: 30.4,
        amplitude: 0.5,
        sigma: 2.0,
    },
    Spec {
        x: 100.6,
        y: 40.2,
        amplitude: 0.4,
        sigma: 2.4,
    },
    Spec {
        x: 60.2,
        y: 90.7,
        amplitude: 0.3,
        sigma: 2.0,
    },
    Spec {
        x: 130.5,
        y: 95.3,
        amplitude: 0.45,
        sigma: 1.8,
    },
];

fn module() -> StarReductionModule {
    StarReductionModule::new()
}

fn values(strength: f64, mask_growth: f64, erosion_size: f64) -> ParameterValues {
    values_of(
        &module(),
        &[
            ("strength", strength),
            ("maskGrowth", mask_growth),
            ("erosionSize", erosion_size),
        ],
        &[],
    )
}

/// A sky of 0.1 with noise, a faint wide "nebula" (sigma 14 px) and Gaussian stars; channel `c` gets the stars scaled by
/// `channel_gains[c]`.
fn scene(channel_gains: &[f32], noise: f64, metadata: ImageMetadata) -> ImageBuffer {
    let mut random = SplitMix64 { state: 5 };
    let plane = WIDTH * HEIGHT;
    let mut pixels = vec![0.0_f32; plane * channel_gains.len()];
    for channel in 0..channel_gains.len() {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let dx = x as f64 - 80.0;
                let dy = y as f64 - 55.0;
                let cloud = 0.012_f64 * (-(dx * dx + dy * dy) / (2.0 * 14.0 * 14.0)).exp();
                pixels[channel * plane + y * WIDTH + x] =
                    0.1 + cloud as f32 + (random.gaussian() * noise) as f32;
            }
        }
        for spec in &SPECS {
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let dx = x as f64 - spec.x;
                    let dy = y as f64 - spec.y;
                    let squared = dx * dx + dy * dy;
                    if squared > 100.0 {
                        continue;
                    }
                    let profile = (-squared / (2.0 * spec.sigma * spec.sigma)).exp();
                    pixels[channel * plane + y * WIDTH + x] +=
                        channel_gains[channel] * spec.amplitude * profile as f32;
                }
            }
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, channel_gains.len(), pixels)
        .unwrap()
        .with_metadata(metadata)
}

fn default_scene() -> ImageBuffer {
    scene(&[1.0], 0.004, ImageMetadata::default())
}

fn detect(image: &ImageBuffer) -> Vec<Star> {
    StarDetector::default().detect(image)
}

/// The star of `stars` closest to (x, y) within 2 pixels.
fn nearest(stars: &[Star], x: f64, y: f64) -> Option<Star> {
    let mut best = None;
    let mut best_distance = 4.0;
    for star in stars {
        let (dx, dy) = (star.x - x, star.y - y);
        let squared = dx * dx + dy * dy;
        if squared < best_distance {
            best_distance = squared;
            best = Some(*star);
        }
    }
    best
}

fn pixel(image: &ImageBuffer, x: usize, y: usize, channel: usize) -> f32 {
    image.pixels()[channel * image.pixels_per_channel() + y * image.width() + x]
}

/// Mean of the 7 x 7 pixels around (x, y).
fn mean_level(image: &ImageBuffer, x: usize, y: usize) -> f32 {
    let mut sum = 0.0_f32;
    for row in (y - 3)..=(y + 3) {
        for column in (x - 3)..=(x + 3) {
            sum += pixel(image, column, row, 0);
        }
    }
    sum / 49.0
}

fn changed_count(a: &ImageBuffer, b: &ImageBuffer) -> usize {
    a.pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(x, y)| x != y)
        .count()
}

fn center(spec: &Spec) -> (usize, usize) {
    (spec.x.round() as usize, spec.y.round() as usize)
}

#[test]
fn has_a_stable_id_and_the_documented_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.star-reduction");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["strength", "maskGrowth", "erosionSize"]);
}

#[test]
fn every_star_gets_smaller() {
    let input = default_scene();
    let before = detect(&input);
    assert_eq!(before.len(), SPECS.len());
    let result = module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap();
    let after = detect(&result);
    for spec in &SPECS {
        let old = nearest(&before, spec.x, spec.y).expect("star detected in the input");
        let new = nearest(&after, spec.x, spec.y).expect("star vanished");
        assert!(
            new.fwhm < old.fwhm * 0.9,
            "FWHM {} -> {}",
            old.fwhm,
            new.fwhm
        );
    }
}

#[test]
fn the_stars_lose_peak_and_flux() {
    let input = default_scene();
    let before = detect(&input);
    let after = detect(&module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap());
    for spec in &SPECS {
        let old = nearest(&before, spec.x, spec.y).unwrap();
        let new = nearest(&after, spec.x, spec.y).unwrap();
        assert!(new.peak < old.peak);
        assert!(new.flux < old.flux);
    }
}

#[test]
fn a_higher_strength_shrinks_the_stars_more() {
    let input = default_scene();
    let half = module().apply(&input, &values(0.5, 2.0, 1.0)).unwrap();
    let full = module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap();
    let (x, y) = center(&SPECS[0]);
    let original = pixel(&input, x, y, 0);
    let partial = pixel(&half, x, y, 0);
    let complete = pixel(&full, x, y, 0);
    assert!(partial < original);
    assert!(complete < partial);
}

#[test]
fn strength_zero_is_the_exact_identity() {
    let input = default_scene();
    assert!(module().apply(&input, &values(0.0, 2.0, 1.0)).unwrap() == input);
}

#[test]
fn pixels_outside_the_star_mask_are_identical() {
    let input = default_scene();
    let mask = StarMask::make(
        &detect(&input),
        WIDTH,
        HEIGHT,
        2.0,
        StarMask::DEFAULT_SOFTNESS,
    )
    .unwrap();
    let result = module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap();
    let (mut outside, mut inside) = (0, 0);
    for index in 0..input.pixels().len() {
        if mask[index] == 0.0 {
            outside += 1;
            assert_eq!(
                result.pixels()[index],
                input.pixels()[index],
                "index {index}"
            );
        } else if result.pixels()[index] != input.pixels()[index] {
            inside += 1;
        }
    }
    assert!(outside > input.pixels().len() / 2);
    assert!(inside > 100);
}

#[test]
fn the_smooth_nebula_far_from_the_stars_is_untouched() {
    let input = default_scene();
    let result = module().apply(&input, &values(1.0, 10.0, 3.0)).unwrap();
    let mut checked = 0;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let far = SPECS.iter().all(|spec| {
                let (dx, dy) = (x as f64 - spec.x, y as f64 - spec.y);
                dx * dx + dy * dy >= 30.0 * 30.0
            });
            if !far {
                continue;
            }
            checked += 1;
            assert_eq!(
                pixel(&result, x, y, 0),
                pixel(&input, x, y, 0),
                "pixel {x}, {y}"
            );
        }
    }
    // The cloud (sigma 14 px around (80, 55), faint enough not to pass for a star) is in the checked region.
    assert!(checked > 2000);
    assert!(mean_level(&input, 80, 55) - mean_level(&input, 80, 10) > 0.008);
}

#[test]
fn a_larger_mask_growth_reaches_more_pixels() {
    let input = default_scene();
    let small = module().apply(&input, &values(1.0, 0.0, 1.0)).unwrap();
    let large = module().apply(&input, &values(1.0, 10.0, 1.0)).unwrap();
    assert!(changed_count(&input, &large) > changed_count(&input, &small));
}

#[test]
fn a_larger_erosion_shrinks_the_stars_more() {
    let input = default_scene();
    let small = module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap();
    let large = module().apply(&input, &values(1.0, 2.0, 3.0)).unwrap();
    let (x, y) = center(&SPECS[0]);
    assert!(pixel(&large, x, y, 0) < pixel(&small, x, y, 0));
    assert!(pixel(&small, x, y, 0) < pixel(&input, x, y, 0));
    // Three pixels of erosion take the FWHM from 4.7 to about 2.6.
    let original = nearest(&detect(&input), SPECS[0].x, SPECS[0].y).expect("the star is detected");
    let reduced = nearest(&detect(&large), SPECS[0].x, SPECS[0].y).expect("the star is detected");
    assert!(reduced.fwhm < original.fwhm * 0.7);
}

#[test]
fn the_mask_edge_is_soft_not_a_ring() {
    // Along a row through a star the change between neighbours at full strength stays small compared to the star.
    let input = scene(&[1.0], 0.0, ImageMetadata::default());
    let result = module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap();
    let row = center(&SPECS[0]).1;
    let mut largest_step = 0.0_f32;
    for x in 1..WIDTH - 1 {
        let previous = pixel(&result, x - 1, row, 0) - pixel(&input, x - 1, row, 0);
        let current = pixel(&result, x, row, 0) - pixel(&input, x, row, 0);
        largest_step = largest_step.max((current - previous).abs());
    }
    assert!(largest_step < 0.1);
}

#[test]
fn every_channel_of_an_rgb_image_uses_the_same_mask() {
    // The third channel carries only a trace of the stars (2 % of the red), far below the detection threshold of its own;
    // the stars are found in the luminance, and the mask applies to all channels alike.
    let input = scene(&[1.0, 0.7, 0.02], 0.004, ImageMetadata::default());
    let result = module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap();
    let (x, y) = center(&SPECS[0]);
    for channel in 0..3 {
        assert!(
            pixel(&result, x, y, channel) < pixel(&input, x, y, channel),
            "channel {channel}"
        );
    }
    // Outside the mask every channel is identical.
    let mask = StarMask::make(
        &detect(&input),
        WIDTH,
        HEIGHT,
        2.0,
        StarMask::DEFAULT_SOFTNESS,
    )
    .unwrap();
    for channel in 0..3 {
        for index in 0..WIDTH * HEIGHT {
            if mask[index] == 0.0 {
                assert_eq!(
                    result.pixels()[channel * WIDTH * HEIGHT + index],
                    input.pixels()[channel * WIDTH * HEIGHT + index]
                );
            }
        }
    }
}

#[test]
fn a_star_free_image_comes_back_unchanged() {
    let mut random = SplitMix64 { state: 3 };
    let pixels: Vec<f32> = (0..96 * 80)
        .map(|_| 0.2 + (random.gaussian() * 0.004) as f32)
        .collect();
    let input = ImageBuffer::new(96, 80, 1, pixels).unwrap();
    assert!(detect(&input).is_empty());
    assert!(module().apply(&input, &values(1.0, 2.0, 1.0)).unwrap() == input);
}

#[test]
fn pixels_without_data_stay_without_data_and_are_ignored_by_the_erosion() {
    let mut input = default_scene();
    let (center_x, hole_y) = center(&SPECS[0]);
    // One hole inside the star mask (but outside the star itself), one in a far corner.
    input.pixels_mut()[hole_y * WIDTH + center_x + 8] = f32::NAN;
    input.pixels_mut()[5 * WIDTH + 150] = f32::NAN;
    let result = module().apply(&input, &values(1.0, 4.0, 1.0)).unwrap();
    for index in 0..input.pixels().len() {
        assert_eq!(
            result.pixels()[index].is_nan(),
            input.pixels()[index].is_nan(),
            "index {index}"
        );
    }
    assert!(pixel(&result, center_x, hole_y, 0) < pixel(&input, center_x, hole_y, 0));
}

#[test]
fn works_on_tiny_images_with_the_defaults() {
    let input = ImageBuffer::new(2, 1, 1, vec![0.2, 0.4]).unwrap();
    let defaults = ParameterValues::from_defaults(module().parameters());
    assert!(module().apply(&input, &defaults).unwrap() == input);
}

#[test]
fn keeps_the_metadata() {
    let metadata = ImageMetadata {
        exposure_time: Some(120.0),
        frame_type: Some(FrameType::Light),
        header_cards: [("OBJECT".to_string(), "'M 31'".to_string())].into(),
        ..ImageMetadata::default()
    };
    let input = scene(&[1.0], 0.004, metadata.clone());
    assert_eq!(
        module()
            .apply(&input, &values(1.0, 2.0, 1.0))
            .unwrap()
            .metadata,
        metadata
    );
}

#[test]
fn rejects_an_undebayered_mosaic() {
    let input = scene(
        &[1.0],
        0.004,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..ImageMetadata::default()
        },
    );
    assert_eq!(
        invalid_parameter_id(module().apply(&input, &values(0.5, 2.0, 1.0))),
        "strength"
    );
}
