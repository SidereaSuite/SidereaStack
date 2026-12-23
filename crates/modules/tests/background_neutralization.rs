//! Port of `BackgroundNeutralizationModuleTests` (ColorModuleTests.swift), including the region-preview extension.
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use std::collections::BTreeSet;

use stack_core::{
    ImageBuffer, ImageMetadata, ParameterKind, ParameterValue, ParameterValues, ProcessingModule,
    median,
};
use stack_modules::BackgroundNeutralizationModule;
use support::values_of;

fn module() -> BackgroundNeutralizationModule {
    BackgroundNeutralizationModule::new()
}

fn values(limit: f64, target: &str) -> ParameterValues {
    values_of(&module(), &[("limit", limit)], &[("target", target)])
}

fn average() -> ParameterValues {
    values(1.0, "average")
}

/// A small deterministic generator (linear congruential), so noisy test images are the same on every run.
struct SeededNoise(u64);

impl SeededNoise {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let fraction = (self.0 >> 40) as f64 / f64::from(1 << 24);
        fraction as f32 * 2.0 - 1.0
    }
}

/// An RGB image whose channels sit at the given background levels, plus noise of the given amplitude.
fn image(width: usize, height: usize, background: [f32; 3], noise: f32) -> ImageBuffer {
    let count = width * height;
    let mut pixels = vec![0.0; count * 3];
    let mut generator = SeededNoise(7);
    for channel in 0..3 {
        for index in 0..count {
            pixels[channel * count + index] = background[channel] + noise * generator.next();
        }
    }
    ImageBuffer::new(width, height, 3, pixels).unwrap()
}

fn small(background: [f32; 3], noise: f32) -> ImageBuffer {
    image(48, 48, background, noise)
}

fn median_of(image: &ImageBuffer, channel: usize, skipped: &BTreeSet<usize>) -> f32 {
    let count = image.pixels_per_channel();
    let mut values: Vec<f32> = (0..count)
        .filter(|index| !skipped.contains(index))
        .map(|index| image.pixels()[channel * count + index])
        .filter(|value| !value.is_nan())
        .collect();
    median(&mut values).unwrap()
}

fn none() -> BTreeSet<usize> {
    BTreeSet::new()
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["limit", "target"]);
    assert_eq!(module.id(), "builtin.background-neutralization");
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Number(1.0)
    );
    assert!(matches!(
        module.parameters()[0].kind,
        ParameterKind::Number { min, max, step: Some(step), .. } if min == 0.0 && max == 5.0 && step == 0.1
    ));
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Choice("average".into())
    );
}

#[test]
fn equalizes_the_background_of_a_tinted_noisy_image() {
    let input = small([0.10, 0.06, 0.08], 0.004);
    let result = module().apply(&input, &average()).unwrap();
    let medians: Vec<f32> = (0..3).map(|c| median_of(&result, c, &none())).collect();
    // The input channels differ by up to 0.04; afterwards the medians agree to within the selection bias of the noise.
    assert!((medians[0] - medians[1]).abs() < 0.002);
    assert!((medians[1] - medians[2]).abs() < 0.002);
    assert!((medians[0] - 0.08).abs() < 0.002);
}

#[test]
fn stars_keep_their_light_above_the_background_per_channel() {
    let mut input = small([0.10, 0.06, 0.08], 0.004);
    // Two stars with different colors: red-orange and blue-white.
    let stars: [(usize, [f32; 3]); 2] = [
        (5 * 48 + 7, [0.60, 0.30, 0.10]),
        (30 * 48 + 20, [0.20, 0.40, 0.70]),
    ];
    let count = input.pixels_per_channel();
    for (index, flux) in &stars {
        for channel in 0..3 {
            input.pixels_mut()[channel * count + index] += flux[channel];
        }
    }
    let result = module().apply(&input, &average()).unwrap();
    let skipped: BTreeSet<usize> = stars.iter().map(|(index, _)| *index).collect();
    for channel in 0..3 {
        let before = median_of(&input, channel, &skipped);
        let after = median_of(&result, channel, &skipped);
        // The sky is neutral, so the star light is measured against a neutral level.
        assert!((after - 0.08).abs() < 0.002);
        for (index, _) in &stars {
            let offset = channel * count + index;
            let light_before = input.pixels()[offset] - before;
            let light_after = result.pixels()[offset] - after;
            assert!((light_after - light_before).abs() < 1e-3);
            // The module adds one constant per channel, so the star differs from its input by the same amount as the sky.
            let star_shift = result.pixels()[offset] - input.pixels()[offset];
            let sky_shift = result.pixels()[channel * count] - input.pixels()[channel * count];
            assert!((star_shift - sky_shift).abs() < 1e-6);
        }
    }
}

#[test]
fn average_target_moves_backgrounds_to_their_mean() {
    let mut input = small([0.10, 0.06, 0.08], 0.0);
    let count = input.pixels_per_channel();
    for channel in 0..3 {
        input.pixels_mut()[channel * count + 100] += 0.5;
    }
    let result = module().apply(&input, &values(1.0, "average")).unwrap();
    for channel in 0..3 {
        assert!((result.pixels()[channel * count] - 0.08).abs() < 1e-6);
        // The star pixel keeps 0.5 above the sky in every channel.
        assert!((result.pixels()[channel * count + 100] - 0.58).abs() < 1e-6);
    }
}

#[test]
fn darkest_target_moves_backgrounds_to_the_lowest_channel() {
    let input = small([0.10, 0.06, 0.08], 0.0);
    let result = module().apply(&input, &values(1.0, "darkest")).unwrap();
    let count = input.pixels_per_channel();
    for channel in 0..3 {
        assert!((result.pixels()[channel * count] - 0.06).abs() < 1e-6);
    }
}

#[test]
fn a_neutral_image_stays_unchanged() {
    let mut input = small([0.1, 0.1, 0.1], 0.004);
    // The same noise in every channel makes the image exactly gray.
    let count = input.pixels_per_channel();
    for channel in 1..3 {
        for index in 0..count {
            input.pixels_mut()[channel * count + index] = input.pixels()[index];
        }
    }
    let result = module().apply(&input, &average()).unwrap();
    for (actual, expected) in result.pixels().iter().zip(input.pixels()) {
        assert!((actual - expected).abs() < 1e-7);
    }
}

#[test]
fn keeps_pixels_without_data_and_ignores_them_in_the_estimate() {
    let mut input = small([0.10, 0.06, 0.08], 0.0);
    let count = input.pixels_per_channel();
    input.pixels_mut()[10] = f32::NAN; // red only
    input.pixels_mut()[count + 20] = f32::NAN; // green only
    let result = module().apply(&input, &average()).unwrap();
    assert!(result.pixels()[10].is_nan());
    assert!(result.pixels()[count + 20].is_nan());
    assert_eq!(result.pixels().iter().filter(|v| v.is_nan()).count(), 2);
    // The pixel with data in the other channels is shifted like the rest, and the background still lands on the mean.
    assert!((result.pixels()[2 * count + 10] - 0.08).abs() < 1e-6);
    assert!((result.pixels()[0] - 0.08).abs() < 1e-6);
    assert!((result.pixels()[count] - 0.08).abs() < 1e-6);
}

/// A 10x10 image: 60 sky pixels with a tint plus the same gray spread in every channel, and a large red object on the
/// last 40 pixels that is 0.05 brighter in luminance than the sky (red +0.18, green and blue -0.015).
fn sky_with_large_red_object() -> (ImageBuffer, BTreeSet<usize>) {
    let tint = [0.10_f32, 0.06, 0.08];
    let object_color = [0.18_f32, -0.015, -0.015];
    let mut pixels = vec![0.0; 300];
    for index in 0..100 {
        let is_object = index >= 60;
        let spread: f32 = if is_object {
            -0.01 + 0.02 * (index - 60) as f32 / 39.0
        } else {
            -0.01 + 0.02 * index as f32 / 59.0
        };
        for channel in 0..3 {
            pixels[channel * 100 + index] = tint[channel]
                + spread
                + if is_object {
                    object_color[channel]
                } else {
                    0.0
                };
        }
    }
    (
        ImageBuffer::new(10, 10, 3, pixels).unwrap(),
        (60..100).collect(),
    )
}

#[test]
fn the_limit_keeps_a_large_bright_object_out_of_the_background() {
    let (input, object) = sky_with_large_red_object();
    // Limits 0 and 1 measure the sky alone, so the sky comes out exactly neutral.
    for limit in [0.0, 1.0] {
        let result = module().apply(&input, &values(limit, "average")).unwrap();
        assert!(result.pixels().iter().all(|value| value.is_finite()));
        let sky: Vec<f32> = (0..3).map(|c| median_of(&result, c, &object)).collect();
        assert!((sky[0] - sky[1]).abs() < 1e-5, "limit {limit}");
        assert!((sky[1] - sky[2]).abs() < 1e-5, "limit {limit}");
    }
    // Limit 5 counts the object as background: its red lifts the red level, so the sky is left with too little red.
    let loose = module().apply(&input, &values(5.0, "average")).unwrap();
    assert!(loose.pixels().iter().all(|value| value.is_finite()));
    let sky: Vec<f32> = (0..3).map(|c| median_of(&loose, c, &object)).collect();
    assert!(sky[1] - sky[0] > 0.005);
}

#[test]
fn rejects_mono_images() {
    let mono = ImageBuffer::filled(4, 4, 1, 0.1).unwrap();
    assert!(module().apply(&mono, &average()).is_err());
}

#[test]
fn rejects_an_image_without_any_data() {
    let empty = ImageBuffer::filled(3, 3, 3, f32::NAN).unwrap();
    assert!(module().apply(&empty, &average()).is_err());
}

#[test]
fn keeps_the_metadata() {
    let mut input = image(4, 4, [0.1, 0.2, 0.3], 0.0);
    input.metadata = ImageMetadata {
        exposure_time: Some(120.0),
        ..ImageMetadata::default()
    };
    let result = module().apply(&input, &average()).unwrap();
    assert_eq!(result.metadata, input.metadata);
}

// Region preview

/// The rows `y..y + height` and columns `x..x + width` of an image (what Swift's `cropped` gives).
fn cropped(image: &ImageBuffer, x: usize, y: usize, width: usize, height: usize) -> ImageBuffer {
    let mut pixels = Vec::new();
    for channel in 0..image.channel_count() {
        let plane = &image.pixels()[image.channel_range(channel)];
        for row in y..y + height {
            pixels.extend_from_slice(
                &plane[row * image.width() + x..row * image.width() + x + width],
            );
        }
    }
    ImageBuffer::new(width, height, image.channel_count(), pixels).unwrap()
}

fn with_bright_patch(mut whole: ImageBuffer) -> ImageBuffer {
    let (width, count) = (whole.width(), whole.pixels_per_channel());
    for channel in 0..3 {
        for y in 40..64 {
            for x in 0..width {
                whole.pixels_mut()[channel * count + y * width + x] += 0.5;
            }
        }
    }
    whole
}

fn settled_offsets(settled: &ParameterValues) -> Vec<f64> {
    [
        "settledOffsetRed",
        "settledOffsetGreen",
        "settledOffsetBlue",
    ]
    .iter()
    .map(|id| settled.number(id).unwrap())
    .collect()
}

#[test]
fn a_part_of_the_picture_is_moved_by_what_the_whole_image_needs() {
    // A tinted sky with a bright patch in the lower half: a crop that holds only the patch would measure other levels.
    let whole = with_bright_patch(image(64, 64, [0.10, 0.20, 0.15], 0.002));
    let region = cropped(&whole, 0, 40, 64, 24);
    let parameters = average();
    let expected = cropped(&module().apply(&whole, &parameters).unwrap(), 0, 40, 64, 24);
    let settled = module()
        .parameters_for_region_preview(&whole, &parameters)
        .unwrap();
    let via_settled = module().apply(&region, &settled).unwrap();
    assert_eq!(via_settled.pixels(), expected.pixels());
    // Unsettled, the crop measures itself and gives something else.
    let alone = module().apply(&region, &parameters).unwrap();
    assert_ne!(alone.pixels(), expected.pixels());
    assert!(module().previews_zoomed_region());
}

#[test]
fn the_settled_offsets_are_the_target_minus_the_background_of_each_channel() {
    // Backgrounds 0.10 / 0.20 / 0.15, no noise: the average target is (0.10 + 0.20 + 0.15) / 3 = 0.15, so the offsets are
    // 0.15 - 0.10 = +0.05, 0.15 - 0.20 = -0.05 and 0.15 - 0.15 = 0. A bright patch in the lower half does not move them.
    let whole = with_bright_patch(image(64, 64, [0.10, 0.20, 0.15], 0.0));
    let offsets = settled_offsets(
        &module()
            .parameters_for_region_preview(&whole, &average())
            .unwrap(),
    );
    assert!((offsets[0] - 0.05).abs() < 1e-6);
    assert!((offsets[1] + 0.05).abs() < 1e-6);
    assert!(offsets[2].abs() < 1e-6);
}

#[test]
fn the_darkest_target_settles_at_the_lowest_background() {
    // Target 0.10 (the darkest): offsets 0, 0.10 - 0.20 = -0.10 and 0.10 - 0.15 = -0.05.
    let whole = image(64, 64, [0.10, 0.20, 0.15], 0.0);
    let settled = module()
        .parameters_for_region_preview(&whole, &values(1.0, "darkest"))
        .unwrap();
    let offsets = settled_offsets(&settled);
    assert!(offsets[0].abs() < 1e-6);
    assert!((offsets[1] + 0.10).abs() < 1e-6);
    assert!((offsets[2] + 0.05).abs() < 1e-6);
}

#[test]
fn noise_moves_the_settled_offsets_by_less_than_its_amplitude() {
    // As above with noise of +-0.002 on every pixel: each background level lies within 0.002 of its center, and so does the
    // average target, so an offset is within 0.002 + 0.002 of the noise-free +0.05 / -0.05 / 0.
    let whole = image(64, 64, [0.10, 0.20, 0.15], 0.002);
    let offsets = settled_offsets(
        &module()
            .parameters_for_region_preview(&whole, &average())
            .unwrap(),
    );
    for (offset, expected) in offsets.iter().zip([0.05, -0.05, 0.0]) {
        assert!((offset - expected).abs() <= 0.004, "{offset} vs {expected}");
    }
}

#[test]
fn a_mono_image_keeps_its_parameters_for_the_region_preview() {
    let mono = ImageBuffer::filled(4, 4, 1, 0.1).unwrap();
    let parameters = values(2.0, "darkest");
    let settled = module()
        .parameters_for_region_preview(&mono, &parameters)
        .unwrap();
    assert_eq!(settled, parameters);
    assert!(settled.get("settledOffsetRed").is_none());
}
