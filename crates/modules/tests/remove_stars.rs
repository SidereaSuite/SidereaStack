//! Port of `RemoveStarsModuleTests` (RemoveStarsModuleTests.swift).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{
    BayerPattern, ImageBuffer, ImageMetadata, ParameterValues, ProcessingModule, StepMask,
    StepMaskKind,
};
use stack_modules::RemoveStarsModule;
use support::values_of;

const WIDTH: usize = 200;
const HEIGHT: usize = 150;

struct Spec {
    x: f64,
    y: f64,
    amplitude: f32,
    sigma: f64,
}

fn specs() -> Vec<Spec> {
    vec![
        Spec {
            x: 40.3,
            y: 40.4,
            amplitude: 0.5,
            sigma: 2.0,
        },
        Spec {
            x: 120.6,
            y: 50.2,
            amplitude: 0.4,
            sigma: 2.4,
        },
        Spec {
            x: 70.2,
            y: 105.7,
            amplitude: 0.3,
            sigma: 2.0,
        },
        Spec {
            x: 160.5,
            y: 110.3,
            amplitude: 0.45,
            sigma: 1.8,
        },
    ]
}

fn module() -> RemoveStarsModule {
    RemoveStarsModule::new()
}

fn values(strength: f64, growth: f64, large: bool) -> ParameterValues {
    let mut values = values_of(
        &module(),
        &[("strength", strength), ("maskGrowth", growth)],
        &[],
    );
    values.set("includeLarge", stack_core::ParameterValue::Toggle(large));
    values
}

fn standard() -> ParameterValues {
    values(1.0, 3.0, false)
}

/// Sky of 0.1 with a gentle gradient, seeded noise and Gaussian stars (scaled per channel).
fn scene(
    gains: &[f32],
    stars: Option<Vec<Spec>>,
    clip: f32,
    metadata: ImageMetadata,
) -> ImageBuffer {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut noise = || -> f32 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let a = ((state >> 11) as f64 + 0.5) / (1_u64 << 53) as f64;
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let b = ((state >> 11) as f64 + 0.5) / (1_u64 << 53) as f64;
        ((-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()) as f32
    };
    let plane = WIDTH * HEIGHT;
    let mut pixels = vec![0.0_f32; plane * gains.len()];
    let stars = stars.unwrap_or_else(specs);
    for channel in 0..gains.len() {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                pixels[channel * plane + y * WIDTH + x] =
                    0.1 + 0.05 * x as f32 / WIDTH as f32 + 0.004 * noise();
            }
        }
        for star in &stars {
            let reach = (6.0 * star.sigma).ceil() as i64;
            for y in 0.max(star.y as i64 - reach)..=(HEIGHT as i64 - 1).min(star.y as i64 + reach) {
                for x in
                    0.max(star.x as i64 - reach)..=(WIDTH as i64 - 1).min(star.x as i64 + reach)
                {
                    let (dx, dy) = (x as f64 - star.x, y as f64 - star.y);
                    pixels[channel * plane + y as usize * WIDTH + x as usize] += gains[channel]
                        * star.amplitude
                        * (-(dx * dx + dy * dy) / (2.0 * star.sigma * star.sigma)).exp() as f32;
                }
            }
        }
        for index in 0..plane {
            let value = &mut pixels[channel * plane + index];
            *value = value.min(clip);
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, gains.len(), pixels)
        .unwrap()
        .with_metadata(metadata)
}

fn default_scene() -> ImageBuffer {
    scene(&[1.0], None, f32::INFINITY, ImageMetadata::default())
}

fn pixel(image: &ImageBuffer, x: usize, y: usize, channel: usize) -> f32 {
    image.pixels()[channel * image.pixels_per_channel() + y * image.width() + x]
}

#[test]
fn has_a_stable_id_and_the_three_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.remove-stars");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["strength", "maskGrowth", "includeLarge"]);
}

#[test]
fn removes_the_stars_and_leaves_the_sky_far_from_them() {
    let input = default_scene();
    let result = module().apply(&input, &standard()).unwrap();
    for spec in specs() {
        let (x, y) = (spec.x.round() as usize, spec.y.round() as usize);
        assert!(pixel(&input, x, y, 0) > 0.2);
        assert!((pixel(&result, x, y, 0) - (0.1 + 0.05 * x as f32 / WIDTH as f32)).abs() < 0.02);
    }
    // A pixel nowhere near a star is bit for bit what it was.
    assert_eq!(pixel(&result, 10, 140, 0), pixel(&input, 10, 140, 0));
    assert_eq!(pixel(&result, 190, 10, 0), pixel(&input, 190, 10, 0));
}

#[test]
fn works_on_color_images() {
    let input = scene(
        &[1.0, 0.6, 0.3],
        None,
        f32::INFINITY,
        ImageMetadata::default(),
    );
    let result = module().apply(&input, &standard()).unwrap();
    assert_eq!(result.channel_count(), 3);
    let (x, y) = (specs()[0].x.round() as usize, specs()[0].y.round() as usize);
    for channel in 0..3 {
        assert!(pixel(&input, x, y, channel) > 0.15);
        assert!((pixel(&result, x, y, channel) - pixel(&input, 10, y, channel)).abs() < 0.06);
    }
}

#[test]
fn strength_zero_changes_nothing_and_makes_no_stars_image() {
    let input = default_scene();
    let parameters = values(0.0, 3.0, false);
    let result = module().apply(&input, &parameters).unwrap();
    assert_eq!(result, input);
    assert!(module().companion(&input, &result, &parameters).is_none());
}

#[test]
fn the_companion_holds_the_stars_and_adds_up_to_the_original() {
    let metadata = ImageMetadata {
        exposure_time: Some(120.0),
        frame_type: Some(stack_core::FrameType::Light),
        header_cards: [("OBJECT".to_string(), "'M 1'".to_string())].into(),
        ..ImageMetadata::default()
    };
    let input = scene(&[1.0], None, f32::INFINITY, metadata.clone());
    let result = module().apply(&input, &standard()).unwrap();
    let companion = module()
        .companion(&input, &result, &standard())
        .expect("a companion");
    let stars = companion.image;
    assert!(
        stars.width() == input.width()
            && stars.height() == input.height()
            && stars.channel_count() == input.channel_count()
    );
    assert_eq!(stars.metadata, metadata);
    assert!(!companion.title_suffix.is_empty());
    let (x, y) = (specs()[0].x.round() as usize, specs()[0].y.round() as usize);
    assert!(pixel(&stars, x, y, 0) > 0.3);
    assert_eq!(pixel(&stars, 10, 140, 0), 0.0);
    let mut mismatched = 0;
    for index in 0..input.pixels().len() {
        if input.pixels()[index] >= result.pixels()[index]
            && (result.pixels()[index] + stars.pixels()[index] - input.pixels()[index]).abs() > 1e-6
        {
            mismatched += 1;
        }
    }
    assert_eq!(mismatched, 0);
}

#[test]
fn no_stars_means_no_companion() {
    let input = scene(
        &[1.0],
        Some(Vec::new()),
        f32::INFINITY,
        ImageMetadata::default(),
    );
    let result = module().apply(&input, &standard()).unwrap();
    assert_eq!(result, input);
    assert!(module().companion(&input, &result, &standard()).is_none());
}

#[test]
fn pixels_without_data_stay_without_data_in_both_images() {
    let mut input = default_scene();
    for y in 0..HEIGHT {
        for x in 185..WIDTH {
            input.pixels_mut()[y * WIDTH + x] = f32::NAN;
        }
    }
    let result = module().apply(&input, &standard()).unwrap();
    let stars = module()
        .companion(&input, &result, &standard())
        .unwrap()
        .image;
    for index in 0..input.pixels().len() {
        assert_eq!(
            input.pixels()[index].is_nan(),
            result.pixels()[index].is_nan()
        );
        assert_eq!(
            input.pixels()[index].is_nan(),
            stars.pixels()[index].is_nan()
        );
    }
}

#[test]
fn large_saturated_stars_are_only_removed_on_request() {
    let input = scene(
        &[1.0],
        Some(vec![Spec {
            x: 100.4,
            y: 75.6,
            amplitude: 3.0,
            sigma: 6.0,
        }]),
        1.0,
        ImageMetadata::default(),
    );
    let off = module().apply(&input, &values(1.0, 3.0, false)).unwrap();
    assert_eq!(off, input);
    let on = module().apply(&input, &values(1.0, 3.0, true)).unwrap();
    assert!(pixel(&input, 100, 76, 0) >= 1.0);
    assert!((pixel(&on, 100, 76, 0) - 0.125).abs() < 0.03);
}

#[test]
fn a_step_mask_that_protects_the_stars_leaves_them_and_only_a_noise_level_rim_for_the_stars_image()
{
    let input = default_scene();
    let mask = StepMask::of_kind(StepMaskKind::OutsideStars);
    let result = module()
        .apply_with_mask(&input, &standard(), &mask, 1.0)
        .unwrap();
    let (x, y) = (specs()[0].x.round() as usize, specs()[0].y.round() as usize);
    assert!((pixel(&result, x, y, 0) - pixel(&input, x, y, 0)).abs() < 0.01);
    // The stars themselves stay. Only the faint outer rim of each star, which the step's mask does not reach, is taken
    // away: what is left for the stars image is noise-level (about 2 % of the star light in this scene).
    let full = module().apply(&input, &standard()).unwrap();
    let full_total: f64 = module()
        .companion(&input, &full, &standard())
        .unwrap()
        .image
        .pixels()
        .iter()
        .map(|&v| f64::from(v))
        .sum();
    let companion = module().companion(&input, &result, &standard());
    let total: f64 = companion
        .as_ref()
        .map(|c| c.image.pixels().iter().map(|&v| f64::from(v)).sum())
        .unwrap_or(0.0);
    let peak = companion
        .as_ref()
        .map(|c| c.image.pixels().iter().copied().fold(f32::MIN, f32::max))
        .unwrap_or(0.0);
    assert!(
        total < 0.05 * full_total,
        "rim {total} against {full_total} for the whole star light"
    );
    assert!(peak < 0.01, "peak of the stars image {peak}");
}

#[test]
fn tiny_images_keep_their_size_and_have_no_star_to_remove() {
    for (tiny_width, tiny_height) in [(1_usize, 1_usize), (3, 5)] {
        for channels in [1_usize, 3] {
            let count = tiny_width * tiny_height * channels;
            let pixels: Vec<f32> = (0..count).map(|i| 0.1 + 0.01 * (i % 7) as f32).collect();
            let input = ImageBuffer::new(tiny_width, tiny_height, channels, pixels).unwrap();
            for large in [false, true] {
                let parameters = values(1.0, 3.0, large);
                let result = module().apply(&input, &parameters).unwrap();
                assert!(
                    result.width() == tiny_width
                        && result.height() == tiny_height
                        && result.channel_count() == channels
                );
                assert!(!result.pixels().iter().any(|v| v.is_nan()));
                assert_eq!(result, input);
                assert!(module().companion(&input, &result, &parameters).is_none());
            }
        }
    }
}

#[test]
fn rejects_an_undebayered_mosaic() {
    let input = scene(
        &[1.0],
        None,
        f32::INFINITY,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..ImageMetadata::default()
        },
    );
    assert_eq!(
        support::invalid_parameter_id(module().apply(&input, &standard())),
        "strength"
    );
}

#[test]
fn more_mask_growth_covers_more_of_the_star() {
    let input = default_scene();
    let changed = |growth: f64| -> usize {
        let result = module().apply(&input, &values(1.0, growth, false)).unwrap();
        result
            .pixels()
            .iter()
            .zip(input.pixels())
            .filter(|(a, b)| a != b)
            .count()
    };
    assert!(changed(10.0) > changed(0.0) * 2);
}
