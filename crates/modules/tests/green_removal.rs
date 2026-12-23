//! Port of `GreenRemovalModuleTests` (ColorModuleTests.swift).
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{ImageBuffer, ImageMetadata, ParameterKind, ParameterValue, ProcessingModule};
use stack_modules::GreenRemovalModule;
use support::{invalid_parameter_id, pixel, row_image, values_of};

const NAN: f32 = f32::NAN;

fn values(method: &str, strength: f64) -> stack_core::ParameterValues {
    values_of(
        &GreenRemovalModule::new(),
        &[("strength", strength)],
        &[("method", method)],
    )
}

fn apply(image: &ImageBuffer, method: &str, strength: f64) -> ImageBuffer {
    GreenRemovalModule::new()
        .apply(image, &values(method, strength))
        .unwrap()
}

#[test]
fn declares_the_swift_parameters() {
    let module = GreenRemovalModule::new();
    assert_eq!(module.id(), "builtin.green-removal");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["method", "strength"]);
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Choice("average".into())
    );
    assert!(matches!(
        &module.parameters()[0].kind,
        ParameterKind::Choice { options } if options.len() == 2 && options[1].id == "maximum"
    ));
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Number(1.0)
    );
}

#[test]
fn average_neutral_limits_green_to_the_mean_of_red_and_blue() {
    let input = row_image(&[[0.2, 0.5, 0.4], [0.1, 0.9, 0.1]]);
    let result = apply(&input, "average", 1.0);
    assert_eq!(pixel(&result, 0), [0.2, 0.3, 0.4]);
    assert_eq!(pixel(&result, 1), [0.1, 0.1, 0.1]);
}

#[test]
fn maximum_neutral_limits_green_to_the_larger_of_red_and_blue() {
    let input = row_image(&[[0.2, 0.5, 0.4], [0.1, 0.9, 0.3]]);
    let result = apply(&input, "maximum", 1.0);
    assert_eq!(pixel(&result, 0), [0.2, 0.4, 0.4]);
    assert_eq!(pixel(&result, 1), [0.1, 0.3, 0.3]);
}

#[test]
fn maximum_neutral_removes_less_than_average_neutral() {
    let input = row_image(&[[0.2, 0.5, 0.4]]);
    let average = apply(&input, "average", 1.0);
    let maximum = apply(&input, "maximum", 1.0);
    assert!(average.pixels()[1] < maximum.pixels()[1]);
}

#[test]
fn pixels_that_are_not_too_green_stay_bit_identical() {
    // Neutral gray, magenta (green below both), red, blue, and green exactly on the reference.
    let input = row_image(&[
        [0.3, 0.3, 0.3],
        [0.8, 0.2, 0.7],
        [0.9, 0.1, 0.1],
        [0.1, 0.1, 0.9],
        [0.2, 0.3, 0.4],
    ]);
    for method in ["average", "maximum"] {
        for strength in [1.0, 0.5] {
            assert_eq!(
                apply(&input, method, strength).pixels(),
                input.pixels(),
                "{method} {strength}"
            );
        }
    }
}

#[test]
fn strength_zero_is_the_identity() {
    let input = row_image(&[[0.2, 0.5, 0.4], [0.1, 0.9, 0.1], [0.3, 0.3, 0.3]]);
    assert_eq!(apply(&input, "average", 0.0).pixels(), input.pixels());
}

#[test]
fn strength_one_half_goes_halfway_to_the_maximum_too() {
    let input = row_image(&[[0.2, 0.6, 0.4]]);
    let result = apply(&input, "maximum", 0.5);
    // Halfway from 0.6 to max(0.2, 0.4) = 0.4; the mean of red and blue (0.3) would give 0.45.
    assert!((pixel(&result, 0)[1] - 0.5).abs() < 1e-6);
    assert_eq!(pixel(&result, 0)[0], 0.2);
    assert_eq!(pixel(&result, 0)[2], 0.4);
}

#[test]
fn strength_one_half_goes_halfway() {
    let input = row_image(&[[0.2, 0.6, 0.4]]);
    let result = apply(&input, "average", 0.5);
    // Green 0.6, limit 0.3: halfway is 0.45.
    assert!((result.pixels()[1] - 0.45).abs() < 1e-6);
}

#[test]
fn red_and_blue_never_change() {
    let input = row_image(&[
        [0.2, 0.5, 0.4],
        [0.1, 0.9, 0.1],
        [0.8, 0.2, 0.7],
        [0.3, 0.3, 0.3],
    ]);
    let count = input.pixels_per_channel();
    for method in ["average", "maximum"] {
        let result = apply(&input, method, 1.0);
        assert_eq!(result.pixels()[..count], input.pixels()[..count]);
        assert_eq!(result.pixels()[2 * count..], input.pixels()[2 * count..]);
    }
}

#[test]
fn nan_stays_nan_and_a_pixel_without_red_or_blue_is_left_alone() {
    let input = row_image(&[
        [0.2, NAN, 0.4],
        [NAN, 0.9, 0.1],
        [0.1, 0.9, NAN],
        [0.2, 0.5, 0.4],
    ]);
    for method in ["average", "maximum"] {
        let result = apply(&input, method, 1.0);
        assert!(pixel(&result, 0)[1].is_nan(), "NaN green stays NaN");
        assert!(pixel(&result, 1)[0].is_nan(), "NaN red stays NaN");
        assert!(pixel(&result, 2)[2].is_nan(), "NaN blue stays NaN");
        assert_eq!(pixel(&result, 1)[1], 0.9, "no red: no reference");
        assert_eq!(pixel(&result, 2)[1], 0.9, "no blue: no reference");
        assert!(pixel(&result, 3)[1] < 0.5, "an ordinary green is limited");
    }
}

#[test]
fn rejects_mono_images() {
    let mono = ImageBuffer::new(4, 4, 1, vec![0.1; 16]).unwrap();
    let result = GreenRemovalModule::new().apply(&mono, &values("average", 1.0));
    assert_eq!(invalid_parameter_id(result), "method");
}

#[test]
fn keeps_the_metadata() {
    let metadata = ImageMetadata {
        exposure_time: Some(120.0),
        ..ImageMetadata::default()
    };
    let input = row_image(&[[0.2, 0.5, 0.4]]).with_metadata(metadata.clone());
    assert_eq!(apply(&input, "average", 1.0).metadata, metadata);
}
