//! Port of `SaturationModuleTests` (ColorModuleTests.swift).
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{ImageBuffer, ImageMetadata, ParameterValue, ProcessingModule};
use stack_modules::SaturationModule;
use support::{invalid_parameter_id, pixel, row_image, values_of};

const NAN: f32 = f32::NAN;

fn apply(image: &ImageBuffer, saturation: f64, protection: f64) -> ImageBuffer {
    let module = SaturationModule::new();
    let values = values_of(
        &module,
        &[
            ("saturation", saturation),
            ("backgroundProtection", protection),
        ],
        &[],
    );
    module.apply(image, &values).unwrap()
}

fn luminance(pixel: &[f32]) -> f32 {
    (pixel[0] + pixel[1] + pixel[2]) / 3.0
}

#[test]
fn declares_the_swift_parameters() {
    let module = SaturationModule::new();
    assert_eq!(module.id(), "builtin.saturation");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["saturation", "backgroundProtection"]);
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Number(1.0)
    );
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Number(0.0)
    );
}

#[test]
fn factor_one_is_the_identity() {
    let input = row_image(&[
        [0.2, 0.5, 0.4],
        [0.9, 0.1, 0.3],
        [0.3, 0.3, 0.3],
        [0.01, 0.02, 0.005],
    ]);
    assert_eq!(apply(&input, 1.0, 0.0).pixels(), input.pixels());
    // Background protection cannot change a factor of 1 either.
    assert_eq!(apply(&input, 1.0, 1.0).pixels(), input.pixels());
}

#[test]
fn factor_zero_gives_gray_with_the_same_luminance() {
    let input = row_image(&[[0.2, 0.5, 0.4], [0.9, 0.1, 0.3]]);
    let result = apply(&input, 0.0, 0.0);
    for index in 0..2 {
        let expected = luminance(&pixel(&input, index));
        for value in pixel(&result, index) {
            assert!((value - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn factor_two_doubles_the_distance_to_gray_and_keeps_the_luminance() {
    let input = row_image(&[[0.2, 0.5, 0.4], [0.6, 0.3, 0.3]]);
    let result = apply(&input, 2.0, 0.0);
    for index in 0..2 {
        let before = pixel(&input, index);
        let after = pixel(&result, index);
        let gray = luminance(&before);
        assert!((luminance(&after) - gray).abs() < 1e-6);
        for channel in 0..3 {
            let expected = 2.0 * (before[channel] - gray);
            assert!(((after[channel] - gray) - expected).abs() < 1e-6);
        }
    }
}

#[test]
fn a_strong_boost_is_not_clamped() {
    let result = apply(&row_image(&[[0.9, 0.2, 0.1]]), 3.0, 0.0);
    let out = pixel(&result, 0);
    assert!(out[0] > 1.0);
    assert!(out[2] < 0.0);
}

#[test]
fn background_protection_holds_back_the_boost_in_dark_pixels() {
    let dark = [0.04_f32, 0.02, 0.03];
    let input = row_image(&[dark]);
    let plain = apply(&input, 2.0, 0.0);
    let protected = apply(&input, 2.0, 1.0);
    let gray = luminance(&dark);
    let plain_chroma = (pixel(&plain, 0)[0] - gray).abs();
    let protected_chroma = (pixel(&protected, 0)[0] - gray).abs();
    let original_chroma = (dark[0] - gray).abs();
    assert!(protected_chroma < plain_chroma);
    // Still a boost, only weaker.
    assert!(protected_chroma >= original_chroma);
    assert!(protected_chroma - original_chroma < 0.1 * (plain_chroma - original_chroma));
    assert!((luminance(&pixel(&protected, 0)) - gray).abs() < 1e-6);
}

#[test]
fn background_protection_leaves_bright_pixels_at_full_boost() {
    let input = row_image(&[[0.7, 0.5, 0.6], [0.9, 0.3, 0.6]]);
    let plain = apply(&input, 2.0, 0.0);
    let protected = apply(&input, 2.0, 1.0);
    for index in 0..2 {
        let a = pixel(&plain, index);
        let b = pixel(&protected, index);
        for channel in 0..3 {
            assert!((a[channel] - b[channel]).abs() < 1e-6);
        }
        // And the boost really happened.
        assert_ne!(a, pixel(&input, index));
    }
}

#[test]
fn protection_rises_smoothly_with_brightness() {
    // Same color ratio at growing brightness: the achieved boost grows monotonically from 1 to the full factor.
    let scales = [0.01_f32, 0.05, 0.1, 0.2, 0.4, 0.6];
    let input = row_image(&scales.map(|scale| [scale * 1.2, scale, scale * 0.8]));
    let result = apply(&input, 2.0, 1.0);
    let mut previous = 1.0_f32;
    for (index, scale) in scales.iter().enumerate() {
        let out = pixel(&result, index);
        let boost = (out[0] - scale) / (0.2 * scale);
        assert!(boost >= previous - 1e-5, "{boost} after {previous}");
        previous = boost;
    }
    assert!((previous - 2.0).abs() < 1e-4);
}

#[test]
fn protection_zero_means_no_protection() {
    let result = apply(&row_image(&[[0.04, 0.02, 0.03]]), 2.0, 0.0);
    let out = pixel(&result, 0);
    // Exactly doubled: 0.01 becomes 0.02.
    assert!(((out[0] - 0.03) - 0.02).abs() < 1e-6);
}

#[test]
fn nan_pixels_are_left_alone_and_others_still_change() {
    let input = row_image(&[[NAN, 0.5, 0.4], [0.2, 0.5, NAN], [0.2, 0.5, 0.4]]);
    let result = apply(&input, 2.0, 0.0);
    assert!(pixel(&result, 0)[0].is_nan());
    assert_eq!(pixel(&result, 0)[1], 0.5);
    assert_eq!(pixel(&result, 0)[2], 0.4);
    assert!(pixel(&result, 1)[2].is_nan());
    assert_eq!(pixel(&result, 1)[0], 0.2);
    assert_eq!(pixel(&result, 1)[1], 0.5);
    assert!(pixel(&result, 2)[1] > 0.5, "an ordinary pixel is boosted");
}

#[test]
fn rejects_mono_images() {
    let mono = ImageBuffer::new(4, 4, 1, vec![0.1; 16]).unwrap();
    let module = SaturationModule::new();
    let result = module.apply(&mono, &values_of(&module, &[], &[]));
    assert_eq!(invalid_parameter_id(result), "saturation");
}

#[test]
fn keeps_the_metadata() {
    let metadata = ImageMetadata {
        exposure_time: Some(120.0),
        ..ImageMetadata::default()
    };
    let input = row_image(&[[0.2, 0.5, 0.4]]).with_metadata(metadata.clone());
    assert_eq!(apply(&input, 2.0, 0.0).metadata, metadata);
}
