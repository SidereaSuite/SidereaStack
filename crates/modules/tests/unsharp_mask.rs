//! Port of `UnsharpMaskModuleTests` (DetailModuleTests.swift).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ModuleError, ParameterKind,
    ParameterScale, ParameterUnit, ParameterValue, ParameterValues, ProcessingModule,
};
use stack_modules::UnsharpMaskModule;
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

fn module() -> UnsharpMaskModule {
    UnsharpMaskModule::new()
}

fn values(radius: f64, amount: f64, threshold: f64) -> ParameterValues {
    values_of(
        &module(),
        &[
            ("radius", radius),
            ("amount", amount),
            ("threshold", threshold),
        ],
        &[],
    )
}

/// The Swift defaults of the test helper: radius 1.5, amount 0.8, threshold 0.
fn standard() -> ParameterValues {
    values(1.5, 0.8, 0.0)
}

fn apply(image: &ImageBuffer, parameters: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
    module().apply(image, parameters)
}

fn pixel(image: &ImageBuffer, x: usize, y: usize, channel: usize) -> f32 {
    image.pixels()[channel * image.pixels_per_channel() + y * image.width() + x]
}

/// A vertical step from 0.3 to 0.7 at column 20 (40 x 12, mono), in every channel.
fn step_image_with(channel_count: usize, metadata: ImageMetadata) -> ImageBuffer {
    let (width, height, edge) = (40, 12, 20);
    let mut result = ImageBuffer::filled(width, height, channel_count, 0.0)
        .unwrap()
        .with_metadata(metadata);
    for channel in 0..channel_count {
        for y in 0..height {
            for x in 0..width {
                result.pixels_mut()[channel * width * height + y * width + x] =
                    if x < edge { 0.3 } else { 0.7 };
            }
        }
    }
    result
}

fn step_image() -> ImageBuffer {
    step_image_with(1, ImageMetadata::default())
}

/// Flat plane at `level` plus Gaussian noise of standard deviation `sigma`.
fn noisy_image(width: usize, height: usize, level: f32, sigma: f64, seed: u64) -> ImageBuffer {
    let mut random = SplitMix64::new(seed);
    let mut result = ImageBuffer::filled(width, height, 1, 0.0).unwrap();
    for index in 0..width * height {
        result.pixels_mut()[index] = level + (random.gaussian() * sigma) as f32;
    }
    result
}

fn standard_deviation(image: &ImageBuffer) -> f64 {
    let mut sum = 0.0_f64;
    let mut squares = 0.0_f64;
    for &value in image.pixels() {
        sum += f64::from(value);
        squares += f64::from(value) * f64::from(value);
    }
    let count = image.pixels().len() as f64;
    let mean = sum / count;
    (squares / count - mean * mean).sqrt()
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.unsharp-mask");
    assert_eq!(module.name(), "Unsharp Mask");
    assert_eq!(module.icon(), "eye");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["radius", "amount", "threshold"]);
    let labels: Vec<&str> = module
        .parameters()
        .iter()
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(labels, ["Radius", "Amount", "Threshold"]);
    let defaults: Vec<&ParameterValue> = module
        .parameters()
        .iter()
        .map(|p| &p.default_value)
        .collect();
    assert_eq!(
        defaults,
        [
            &ParameterValue::Number(1.5),
            &ParameterValue::Number(0.8),
            &ParameterValue::Number(0.0)
        ]
    );
    assert!(matches!(
        &module.parameters()[0].kind,
        ParameterKind::Number { min, max, step: None, scale: ParameterScale::Logarithmic }
            if *min == 0.3 && *max == 20.0
    ));
    assert_eq!(module.parameters()[0].unit, Some(ParameterUnit::Pixels));
    assert!(matches!(
        &module.parameters()[1].kind,
        ParameterKind::Number { min, max, step: None, scale: ParameterScale::Linear }
            if *min == 0.0 && *max == 3.0
    ));
    assert_eq!(module.parameters()[1].unit, None);
    assert!(matches!(
        &module.parameters()[2].kind,
        ParameterKind::Number { min, max, step: Some(step), scale: ParameterScale::Linear }
            if *min == 0.0 && *max == 0.1 && *step == 0.001
    ));
    assert_eq!(module.parameters()[2].unit, None);
}

#[test]
fn raises_the_contrast_at_an_edge() {
    let input = step_image();
    let result = apply(&input, &values(2.0, 1.0, 0.0)).unwrap();
    // The dark side gets darker and the bright side brighter right at the edge: an undershoot and an overshoot.
    assert!(pixel(&result, 19, 5, 0) < 0.3 - 0.03);
    assert!(pixel(&result, 20, 5, 0) > 0.7 + 0.03);
    assert!(pixel(&result, 20, 5, 0) - pixel(&result, 19, 5, 0) > 0.4 + 0.06);
    // Far from the edge nothing changes.
    assert!((pixel(&result, 2, 5, 0) - 0.3).abs() < 1e-4);
    assert!((pixel(&result, 37, 5, 0) - 0.7).abs() < 1e-4);
}

#[test]
fn a_flat_area_stays_unchanged() {
    let input = ImageBuffer::filled(24, 17, 3, 0.42).unwrap();
    let result = apply(&input, &values(5.0, 3.0, 0.0)).unwrap();
    for index in 0..input.pixels().len() {
        assert!((result.pixels()[index] - 0.42).abs() < 1e-6);
    }
}

#[test]
fn amount_zero_is_the_exact_identity() {
    let input = noisy_image(32, 32, 0.3, 0.01, 11);
    let result = apply(&input, &values(1.5, 0.0, 0.0)).unwrap();
    assert_eq!(result, input);
}

#[test]
fn a_larger_amount_sharpens_more() {
    let input = step_image();
    let gentle = apply(&input, &values(1.5, 0.5, 0.0)).unwrap();
    let strong = apply(&input, &values(1.5, 2.0, 0.0)).unwrap();
    assert!(pixel(&strong, 20, 5, 0) > pixel(&gentle, 20, 5, 0));
    assert!(pixel(&strong, 19, 5, 0) < pixel(&gentle, 19, 5, 0));
}

#[test]
fn a_larger_radius_reaches_further_from_the_edge() {
    let input = step_image();
    let fine = apply(&input, &values(0.7, 1.0, 0.0)).unwrap();
    let coarse = apply(&input, &values(4.0, 1.0, 0.0)).unwrap();
    // Four pixels from the edge only the wide radius still changes anything.
    assert!((pixel(&fine, 24, 5, 0) - 0.7).abs() < 1e-3);
    assert!(pixel(&coarse, 24, 5, 0) - 0.7 > 0.01);
}

#[test]
fn the_threshold_keeps_small_noise_from_being_amplified() {
    let input = noisy_image(96, 96, 0.3, 0.01, 11);
    let noise = standard_deviation(&input);
    let plain = apply(&input, &values(1.0, 2.0, 0.0)).unwrap();
    let guarded = apply(&input, &values(1.0, 2.0, 0.05)).unwrap();
    // Without a threshold the noise is lifted by a large factor, with 5 x the noise level hardly at all.
    assert!(standard_deviation(&plain) > 1.8 * noise);
    assert!(standard_deviation(&guarded) < 1.05 * noise);
}

#[test]
fn the_threshold_still_lets_strong_edges_through() {
    let input = step_image();
    let plain = apply(&input, &values(2.0, 1.0, 0.0)).unwrap();
    let guarded = apply(&input, &values(2.0, 1.0, 0.02)).unwrap();
    // The edge pixels differ from their blur by far more than twice the threshold: full amplification.
    assert!((pixel(&guarded, 20, 5, 0) - pixel(&plain, 20, 5, 0)).abs() < 1e-6);
    assert!((pixel(&guarded, 19, 5, 0) - pixel(&plain, 19, 5, 0)).abs() < 1e-6);
}

#[test]
fn follows_the_documented_formula_with_a_smooth_ramp() {
    let input = noisy_image(40, 30, 0.3, 0.02, 11);
    let radius = 1.2;
    let amount = 1.5;
    let threshold = 0.02;
    let result = apply(&input, &values(radius, amount, threshold)).unwrap();
    let blurred = input.gaussian_blurred(radius);
    let mut amplified = 0;
    let mut untouched = 0;
    for index in 0..input.pixels().len() {
        let difference: f32 = input.pixels()[index] - blurred.pixels()[index];
        let ratio: f32 = ((difference.abs() - threshold as f32) / threshold as f32).clamp(0.0, 1.0);
        let gain: f32 = ratio * ratio * (3.0 - 2.0 * ratio);
        let expected: f32 = input.pixels()[index] + amount as f32 * gain * difference;
        assert!(
            (result.pixels()[index] - expected).abs() < 1e-6,
            "index {index}"
        );
        if gain == 0.0 {
            untouched += 1;
        } else if gain < 1.0 {
            amplified += 1;
        }
    }
    // The noise is spread over all three regimes: untouched, partly amplified, fully amplified.
    assert!(untouched > 0 && amplified > 0);
}

#[test]
fn a_difference_below_the_threshold_is_left_exactly_as_it_was() {
    let mut input = ImageBuffer::filled(15, 15, 1, 0.3).unwrap();
    input.pixels_mut()[7 * 15 + 7] = 0.31;
    let result = apply(&input, &values(1.5, 3.0, 0.02)).unwrap();
    assert_eq!(result.pixels(), input.pixels());
}

#[test]
fn sharpens_every_channel_on_its_own() {
    let mut rgb = step_image_with(3, ImageMetadata::default());
    let count = rgb.pixels_per_channel();
    // Different edge heights per channel.
    for index in 0..count {
        rgb.pixels_mut()[count + index] = rgb.pixels()[index] * 0.5;
        rgb.pixels_mut()[2 * count + index] = 0.4;
    }
    let result = apply(&rgb, &values(2.0, 1.0, 0.0)).unwrap();
    for channel in 0..3 {
        let mono = ImageBuffer::new(
            rgb.width(),
            rgb.height(),
            1,
            rgb.pixels()[rgb.channel_range(channel)].to_vec(),
        )
        .unwrap();
        let expected = apply(&mono, &values(2.0, 1.0, 0.0)).unwrap();
        assert_eq!(
            &result.pixels()[result.channel_range(channel)],
            expected.pixels(),
            "channel {channel}"
        );
    }
    // The flat blue channel has nothing to sharpen.
    assert!((pixel(&result, 20, 5, 2) - 0.4).abs() < 1e-6);
}

#[test]
fn pixels_without_data_stay_without_data_and_do_not_spread() {
    let mut input = step_image();
    input.pixels_mut()[5 * 40 + 8] = f32::NAN;
    input.pixels_mut()[5 * 40 + 9] = f32::NAN;
    let result = apply(&input, &values(2.0, 1.0, 0.0)).unwrap();
    for index in 0..input.pixels().len() {
        assert_eq!(
            result.pixels()[index].is_nan(),
            input.pixels()[index].is_nan(),
            "index {index}"
        );
    }
    // The flat surroundings of the hole stay flat.
    assert!((pixel(&result, 7, 5, 0) - 0.3).abs() < 1e-5);
    assert!((pixel(&result, 10, 5, 0) - 0.3).abs() < 1e-5);
}

#[test]
fn keeps_the_metadata() {
    let mut metadata = ImageMetadata {
        exposure_time: Some(120.0),
        frame_type: Some(FrameType::Light),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("OBJECT".to_string(), "'M 31'".to_string());
    let input = step_image_with(1, metadata.clone());
    assert_eq!(apply(&input, &standard()).unwrap().metadata, metadata);
}

#[test]
fn rejects_an_undebayered_mosaic() {
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        ..ImageMetadata::default()
    };
    let input = step_image_with(1, metadata);
    assert_eq!(invalid_parameter_id(apply(&input, &standard())), "radius");
}

#[test]
fn the_radius_is_a_pixel_length_that_the_live_preview_may_scale_to_any_fraction() {
    let module = module();
    let radius = module
        .parameters()
        .iter()
        .find(|parameter| parameter.id == "radius")
        .expect("radius parameter");
    assert_eq!(radius.unit, Some(ParameterUnit::Pixels));
    let ParameterKind::Number {
        min, step, scale, ..
    } = &radius.kind
    else {
        panic!("radius is not a number");
    };
    assert_eq!(*step, None);
    assert_eq!(*scale, ParameterScale::Logarithmic);
    assert!(*min > 0.0);
}
