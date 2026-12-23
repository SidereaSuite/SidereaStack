//! Port of `NoiseReductionModuleTests` (DetailModuleTests.swift).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use std::ops::Range;

use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ModuleError, ParameterKind,
    ParameterScale, ParameterValue, ParameterValues, ProcessingModule,
};
use stack_modules::NoiseReductionModule;
use support::{invalid_parameter_id, values_of};

/// Small deterministic generator (never the system one: test runs must be repeatable).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> SplitMix64 {
        SplitMix64 { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in (0, 1].
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) + 1) as f64 / 9_007_199_254_740_992.0
    }

    /// Standard normal by the Box-Muller transform.
    fn gaussian(&mut self) -> f64 {
        let radius = (-2.0 * self.unit().ln()).sqrt();
        radius * (2.0 * std::f64::consts::PI * self.unit()).cos()
    }
}

fn module() -> NoiseReductionModule {
    NoiseReductionModule::new()
}

fn values(strength: f64, layers: f64, target: &str) -> ParameterValues {
    values_of(
        &module(),
        &[("strength", strength), ("layers", layers)],
        &[("target", target)],
    )
}

/// The Swift defaults of the test helper: strength 0.5, 4 layers, all channels.
fn standard() -> ParameterValues {
    values(0.5, 4.0, "all")
}

fn with_strength(strength: f64) -> ParameterValues {
    values(strength, 4.0, "all")
}

fn with_layers(layers: f64) -> ParameterValues {
    values(0.5, layers, "all")
}

fn with_target(target: &str) -> ParameterValues {
    values(0.5, 4.0, target)
}

fn apply(image: &ImageBuffer, parameters: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
    module().apply(image, parameters)
}

/// Flat channels at `levels` plus Gaussian noise of standard deviation `sigma`.
fn noisy_image_with(
    width: usize,
    height: usize,
    levels: &[f32],
    sigma: f64,
    seed: u64,
    metadata: ImageMetadata,
) -> ImageBuffer {
    let mut random = SplitMix64::new(seed);
    let mut result = ImageBuffer::filled(width, height, levels.len(), 0.0)
        .unwrap()
        .with_metadata(metadata);
    for channel in 0..levels.len() {
        for index in 0..width * height {
            result.pixels_mut()[channel * width * height + index] =
                levels[channel] + (random.gaussian() * sigma) as f32;
        }
    }
    result
}

/// 128 x 128, one channel at 0.3, sigma 0.02, seed 7.
fn noisy_image() -> ImageBuffer {
    noisy_image_with(128, 128, &[0.3], 0.02, 7, ImageMetadata::default())
}

fn noisy_levels(levels: &[f32]) -> ImageBuffer {
    noisy_image_with(128, 128, levels, 0.02, 7, ImageMetadata::default())
}

fn noisy_sized(width: usize, height: usize) -> ImageBuffer {
    noisy_image_with(width, height, &[0.3], 0.02, 7, ImageMetadata::default())
}

fn pixel(image: &ImageBuffer, x: usize, y: usize, channel: usize) -> f32 {
    image.pixels()[channel * image.pixels_per_channel() + y * image.width() + x]
}

/// Standard deviation of the finite values of one channel inside the pixel rectangle.
fn standard_deviation_of(
    image: &ImageBuffer,
    channel: usize,
    x: Option<Range<usize>>,
    y: Option<Range<usize>>,
) -> f64 {
    let mut sum = 0.0_f64;
    let mut squares = 0.0_f64;
    let mut count = 0.0_f64;
    for row in y.unwrap_or(0..image.height()) {
        for column in x.clone().unwrap_or(0..image.width()) {
            let value = f64::from(pixel(image, column, row, channel));
            if value.is_nan() {
                continue;
            }
            sum += value;
            squares += value * value;
            count += 1.0;
        }
    }
    let mean = sum / count;
    (squares / count - mean * mean).sqrt()
}

fn standard_deviation(image: &ImageBuffer) -> f64 {
    standard_deviation_of(image, 0, None, None)
}

fn channel_deviation(image: &ImageBuffer, channel: usize) -> f64 {
    standard_deviation_of(image, channel, None, None)
}

fn mean(image: &ImageBuffer, channel: usize) -> f64 {
    let sum: f64 = image.pixels()[image.channel_range(channel)]
        .iter()
        .map(|&value| f64::from(value))
        .sum();
    sum / image.pixels_per_channel() as f64
}

/// The same additive Gaussian star as in the gradient tests.
fn add_star(image: &mut ImageBuffer, cx: i64, cy: i64, amplitude: f32, sigma: f32) {
    let width = image.width();
    for y in 0..image.height() {
        for x in 0..width {
            let dx = (x as i64 - cx) as f32;
            let dy = (y as i64 - cy) as f32;
            let squared: f32 = dx * dx + dy * dy;
            image.pixels_mut()[y * width + x] +=
                amplitude * f64::from(-squared / (2.0 * sigma * sigma)).exp() as f32;
        }
    }
}

/// Sum of (pixel - background) over the square of half-size `radius` around the center.
fn flux(image: &ImageBuffer, cx: usize, cy: usize, radius: usize, background: f32) -> f64 {
    let mut total = 0.0_f64;
    for y in (cy - radius)..=(cy + radius) {
        for x in (cx - radius)..=(cx + radius) {
            total += f64::from(pixel(image, x, y, 0) - background);
        }
    }
    total
}

fn metadata_of_a_light() -> ImageMetadata {
    let mut metadata = ImageMetadata {
        exposure_time: Some(120.0),
        frame_type: Some(FrameType::Light),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("OBJECT".to_string(), "'M 31'".to_string());
    metadata
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.noise-reduction");
    assert_eq!(module.name(), "Noise Reduction");
    assert_eq!(module.icon(), "noise");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["strength", "layers", "target"]);
    let labels: Vec<&str> = module
        .parameters()
        .iter()
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(labels, ["Strength", "Layers", "Target"]);
    let defaults: Vec<&ParameterValue> = module
        .parameters()
        .iter()
        .map(|p| &p.default_value)
        .collect();
    assert_eq!(
        defaults,
        [
            &ParameterValue::Number(0.5),
            &ParameterValue::Number(4.0),
            &ParameterValue::Choice("all".into())
        ]
    );
    assert!(matches!(
        &module.parameters()[0].kind,
        ParameterKind::Number { min, max, step: None, scale: ParameterScale::Linear }
            if *min == 0.0 && *max == 1.0
    ));
    assert!(matches!(
        &module.parameters()[1].kind,
        ParameterKind::Number { min, max, step: Some(step), scale: ParameterScale::Linear }
            if *min == 1.0 && *max == 6.0 && *step == 1.0
    ));
    let ParameterKind::Choice { options } = &module.parameters()[2].kind else {
        panic!("target is not a choice");
    };
    let options: Vec<(&str, &str)> = options
        .iter()
        .map(|option| (option.id.as_str(), option.label.as_str()))
        .collect();
    assert_eq!(
        options,
        [
            ("all", "All channels"),
            ("luminance", "Luminance only"),
            ("chrominance", "Chrominance only")
        ]
    );
    // None of them is a length in pixels.
    assert!(module.parameters().iter().all(|p| p.unit.is_none()));
}

#[test]
fn strength_zero_is_the_identity() {
    let input = noisy_levels(&[0.2, 0.3, 0.4]);
    for target in ["all", "luminance", "chrominance"] {
        let result = apply(&input, &values(0.0, 4.0, target)).unwrap();
        assert_eq!(result.pixels(), input.pixels(), "target {target}");
    }
}

#[test]
fn reduces_the_noise_of_a_flat_background_clearly() {
    let input = noisy_image();
    let result = apply(&input, &standard()).unwrap();
    let before = standard_deviation(&input);
    let after = standard_deviation(&result);
    assert!(before > 0.019 && before < 0.021, "{before}");
    assert!(after < 0.5 * before, "{after} vs {before}");
    // The background level is not shifted.
    assert!((mean(&result, 0) - mean(&input, 0)).abs() < 0.001);
}

#[test]
fn reduces_the_noise_of_every_channel_of_an_rgb_image() {
    let input = noisy_levels(&[0.2, 0.3, 0.4]);
    let result = apply(&input, &standard()).unwrap();
    for channel in 0..3 {
        assert!(
            channel_deviation(&result, channel) < 0.5 * channel_deviation(&input, channel),
            "channel {channel}"
        );
    }
}

#[test]
fn higher_strength_removes_more_noise() {
    let input = noisy_image();
    let gentle = apply(&input, &with_strength(0.2)).unwrap();
    let strong = apply(&input, &with_strength(0.9)).unwrap();
    assert!(standard_deviation(&gentle) < standard_deviation(&input));
    assert!(standard_deviation(&strong) < standard_deviation(&gentle));
}

#[test]
fn more_layers_remove_more_of_the_coarse_noise() {
    let input = noisy_image();
    let one = apply(&input, &with_layers(1.0)).unwrap();
    let four = apply(&input, &with_layers(4.0)).unwrap();
    assert!(standard_deviation(&four) < standard_deviation(&one));
}

#[test]
fn keeps_the_flux_of_a_star() {
    // A star with a peak signal-to-noise of 50: flux 0.5 * 2 pi * 2^2 = 12.57, noise 0.01; the box reaches six sigma out.
    let mut input = noisy_image_with(96, 96, &[0.1], 0.01, 7, ImageMetadata::default());
    add_star(&mut input, 48, 48, 0.5, 2.0);
    let expected = 0.5 * 2.0 * std::f64::consts::PI * 4.0;
    let result = apply(&input, &standard()).unwrap();
    let measured = flux(&result, 48, 48, 12, 0.1);
    assert!(
        (measured - expected).abs() / expected < 0.05,
        "{measured} vs {expected}"
    );
    // The peak (0.6 with the background) is not flattened either.
    assert!(pixel(&result, 48, 48, 0) > 0.6 * 0.9);
}

#[test]
fn keeps_the_flux_of_a_bright_star_within_a_few_percent() {
    let mut input = noisy_image_with(96, 96, &[0.1], 0.003, 7, ImageMetadata::default());
    add_star(&mut input, 48, 48, 1.0, 2.0);
    let expected = 2.0 * std::f64::consts::PI * 4.0;
    let result = apply(&input, &standard()).unwrap();
    let measured = flux(&result, 48, 48, 12, 0.1);
    assert!(
        (measured - expected).abs() / expected < 0.02,
        "{measured} vs {expected}"
    );
}

#[test]
fn keeps_an_edge_sharp() {
    let mut input = noisy_image_with(96, 64, &[0.2], 0.02, 7, ImageMetadata::default());
    for y in 0..64 {
        for x in 48..96 {
            input.pixels_mut()[y * 96 + x] += 0.4;
        }
    }
    let result = apply(&input, &standard()).unwrap();
    let mut left = 0.0_f64;
    let mut right = 0.0_f64;
    for y in 8..56 {
        left += f64::from(pixel(&result, 47, y, 0));
        right += f64::from(pixel(&result, 48, y, 0));
    }
    // The two pixels on either side of the step still differ by almost the full 0.4.
    let step = (right - left) / 48.0;
    assert!(step > 0.36, "{step}");
    // Both sides are quieter than the input.
    let side = |image: &ImageBuffer, x: Range<usize>| {
        standard_deviation_of(image, 0, Some(x), Some(0..64))
    };
    assert!(side(&result, 0..40) < 0.5 * side(&input, 0..40));
    assert!(side(&result, 56..96) < 0.5 * side(&input, 56..96));
}

#[test]
fn a_flat_image_stays_flat() {
    let input = ImageBuffer::filled(40, 30, 3, 0.25).unwrap();
    let result = apply(&input, &standard()).unwrap();
    for (actual, expected) in result.pixels().iter().zip(input.pixels()) {
        assert!((actual - expected).abs() < 1e-6);
    }
}

#[test]
fn luminance_only_leaves_the_chroma_differences_alone() {
    let input = noisy_levels(&[0.2, 0.3, 0.4]);
    let result = apply(&input, &with_target("luminance")).unwrap();
    let mut largest = 0.0_f32;
    for y in 0..input.height() {
        for x in 0..input.width() {
            let red_green_before = pixel(&input, x, y, 0) - pixel(&input, x, y, 1);
            let red_green_after = pixel(&result, x, y, 0) - pixel(&result, x, y, 1);
            let blue_green_before = pixel(&input, x, y, 2) - pixel(&input, x, y, 1);
            let blue_green_after = pixel(&result, x, y, 2) - pixel(&result, x, y, 1);
            largest = largest
                .max((red_green_after - red_green_before).abs())
                .max((blue_green_after - blue_green_before).abs());
        }
    }
    assert!(largest < 1e-5, "{largest}");
    // The luminance (the channel mean) got quieter, so something did change.
    let luminance_deviation = |image: &ImageBuffer| {
        let count = image.pixels_per_channel();
        let mut mono = ImageBuffer::filled(image.width(), image.height(), 1, 0.0).unwrap();
        for index in 0..count {
            let sum: f32 = image.pixels()[index]
                + image.pixels()[count + index]
                + image.pixels()[2 * count + index];
            mono.pixels_mut()[index] = sum / 3.0;
        }
        standard_deviation(&mono)
    };
    assert!(luminance_deviation(&result) < 0.5 * luminance_deviation(&input));
}

#[test]
fn chrominance_only_leaves_the_luminance_alone() {
    let input = noisy_levels(&[0.2, 0.3, 0.4]);
    let result = apply(&input, &with_target("chrominance")).unwrap();
    let count = input.pixels_per_channel();
    let mut largest = 0.0_f32;
    for index in 0..count {
        let before: f32 = input.pixels()[index]
            + input.pixels()[count + index]
            + input.pixels()[2 * count + index];
        let after: f32 = result.pixels()[index]
            + result.pixels()[count + index]
            + result.pixels()[2 * count + index];
        largest = largest.max((after - before).abs());
    }
    assert!(largest < 1e-5, "{largest}");
    // The color noise is lower: red minus green is quieter than before.
    let red_minus_green_deviation = |image: &ImageBuffer| {
        let mut mono = ImageBuffer::filled(image.width(), image.height(), 1, 0.0).unwrap();
        for index in 0..count {
            mono.pixels_mut()[index] = image.pixels()[index] - image.pixels()[count + index];
        }
        standard_deviation(&mono)
    };
    assert!(red_minus_green_deviation(&result) < 0.5 * red_minus_green_deviation(&input));
}

#[test]
fn chrominance_needs_a_color_image() {
    let input = noisy_sized(32, 32);
    // Swift only checks for a ModuleError; the module names the target parameter.
    assert_eq!(
        invalid_parameter_id(apply(&input, &with_target("chrominance"))),
        "target"
    );
}

#[test]
fn luminance_of_a_mono_image_is_the_whole_image() {
    let input = noisy_sized(48, 48);
    let all = apply(&input, &with_target("all")).unwrap();
    let luminance = apply(&input, &with_target("luminance")).unwrap();
    assert_eq!(luminance.pixels(), all.pixels());
    assert!(standard_deviation(&all) < standard_deviation(&input));
}

#[test]
fn keeps_nan_pixels_and_does_not_spread_them() {
    let mut input = noisy_image();
    for y in 40..52 {
        for x in 40..52 {
            input.pixels_mut()[y * 128 + x] = f32::NAN;
        }
    }
    for y in 0..128 {
        input.pixels_mut()[y * 128] = f32::NAN;
    }
    let result = apply(&input, &standard()).unwrap();
    for index in 0..input.pixels().len() {
        assert_eq!(
            input.pixels()[index].is_nan(),
            result.pixels()[index].is_nan(),
            "index {index}"
        );
    }
    // The pixels next to the gap are denoised like the rest and stay near the background level.
    let ring_before = standard_deviation_of(&input, 0, Some(52..60), Some(40..52));
    let ring_after = standard_deviation_of(&result, 0, Some(52..60), Some(40..52));
    assert!(
        ring_after < 0.6 * ring_before,
        "{ring_after} vs {ring_before}"
    );
    assert!(standard_deviation_of(&result, 0, Some(1..128), Some(0..128)).abs() < 0.012);
    for y in 0..128 {
        for x in 1..128 {
            if (40..52).contains(&x) && (40..52).contains(&y) {
                continue;
            }
            assert!(
                (pixel(&result, x, y, 0) - 0.3).abs() < 0.07,
                "pixel {x}, {y}"
            );
        }
    }
}

#[test]
fn a_nan_in_one_channel_keeps_the_pixel_untouched_in_luminance_mode() {
    let mut input = noisy_image_with(48, 48, &[0.2, 0.3, 0.4], 0.02, 7, ImageMetadata::default());
    input.pixels_mut()[20 * 48 + 20] = f32::NAN;
    let result = apply(&input, &with_target("luminance")).unwrap();
    assert!(pixel(&result, 20, 20, 0).is_nan());
    assert_eq!(pixel(&result, 20, 20, 1), pixel(&input, 20, 20, 1));
    assert_eq!(pixel(&result, 20, 20, 2), pixel(&input, 20, 20, 2));
    assert!(!pixel(&result, 21, 20, 0).is_nan());
    assert_ne!(pixel(&result, 21, 20, 1), pixel(&input, 21, 20, 1));
}

#[test]
fn an_image_without_data_comes_back_unchanged() {
    let input = ImageBuffer::filled(8, 8, 1, f32::NAN).unwrap();
    let result = apply(&input, &standard()).unwrap();
    assert!(result.pixels().iter().all(|value| value.is_nan()));
}

#[test]
fn tiny_images_work_with_every_target() {
    for (width, height) in [(1, 1), (2, 1), (3, 2), (5, 3)] {
        let input = noisy_image_with(
            width,
            height,
            &[0.2, 0.3, 0.4],
            0.05,
            7,
            ImageMetadata::default(),
        );
        for target in ["all", "luminance", "chrominance"] {
            let result = apply(&input, &values(1.0, 6.0, target)).unwrap();
            assert!(
                result.pixels().iter().all(|value| value.is_finite()),
                "size {width}x{height} target {target}"
            );
        }
    }
}

#[test]
fn keeps_the_metadata() {
    let metadata = metadata_of_a_light();
    let input = noisy_image_with(32, 32, &[0.3], 0.02, 7, metadata.clone());
    assert_eq!(apply(&input, &standard()).unwrap().metadata, metadata);
}

#[test]
fn rejects_an_undebayered_mosaic() {
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        ..ImageMetadata::default()
    };
    let input = noisy_image_with(32, 32, &[0.3], 0.02, 7, metadata);
    assert_eq!(invalid_parameter_id(apply(&input, &standard())), "target");
}
