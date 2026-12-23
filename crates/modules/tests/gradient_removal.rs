//! Port of `GradientRemovalModuleTests` (DetailModuleTests.swift).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use std::ops::Range;

use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ModuleError, ParameterKind,
    ParameterValue, ParameterValues, ProcessingModule,
};
use stack_modules::GradientRemovalModule;
use support::{invalid_parameter_id, invalid_parameter_reason, values_of};

fn module() -> GradientRemovalModule {
    GradientRemovalModule::new()
}

fn values(samples: f64, degree: f64, tolerance: f64, mode: &str) -> ParameterValues {
    values_of(
        &module(),
        &[
            ("samples", samples),
            ("degree", degree),
            ("tolerance", tolerance),
        ],
        &[("mode", mode)],
    )
}

/// The Swift defaults of the test helper: 12 samples, degree 2, tolerance 2, subtract.
fn standard() -> ParameterValues {
    values(12.0, 2.0, 2.0, "subtract")
}

fn with_degree(degree: f64) -> ParameterValues {
    values(12.0, degree, 2.0, "subtract")
}

fn with_mode(mode: &str) -> ParameterValues {
    values(12.0, 2.0, 2.0, mode)
}

fn apply(image: &ImageBuffer, parameters: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
    module().apply(image, parameters)
}

/// An image whose pixel in `channel` is `value(channel, u, v)`, with u and v running from -1 to 1 over the image.
fn image_with(
    width: usize,
    height: usize,
    channel_count: usize,
    metadata: ImageMetadata,
    value: impl Fn(usize, f64, f64) -> f64,
) -> ImageBuffer {
    let mut result = ImageBuffer::filled(width, height, channel_count, 0.0)
        .unwrap()
        .with_metadata(metadata);
    for channel in 0..channel_count {
        for y in 0..height {
            let v = (y as f64 + 0.5) / height as f64 * 2.0 - 1.0;
            for x in 0..width {
                let u = (x as f64 + 0.5) / width as f64 * 2.0 - 1.0;
                result.pixels_mut()[channel * width * height + y * width + x] =
                    value(channel, u, v) as f32;
            }
        }
    }
    result
}

/// A mono 96 x 96 image.
fn image(value: impl Fn(f64, f64) -> f64) -> ImageBuffer {
    image_with(96, 96, 1, ImageMetadata::default(), |_, u, v| value(u, v))
}

/// Largest minus smallest finite value of one channel inside the pixel rectangle.
fn range_of(
    image: &ImageBuffer,
    channel: usize,
    x: Option<Range<usize>>,
    y: Option<Range<usize>>,
) -> f32 {
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for row in y.unwrap_or(0..image.height()) {
        for column in x.clone().unwrap_or(0..image.width()) {
            let value =
                image.pixels()[channel * image.pixels_per_channel() + row * image.width() + column];
            if value.is_nan() {
                continue;
            }
            low = low.min(value);
            high = high.max(value);
        }
    }
    high - low
}

fn range(image: &ImageBuffer) -> f32 {
    range_of(image, 0, None, None)
}

fn pixel(image: &ImageBuffer, x: usize, y: usize, channel: usize) -> f32 {
    image.pixels()[channel * image.pixels_per_channel() + y * image.width() + x]
}

/// A Gaussian blob of the given amplitude added to the pixels around (cx, cy).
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

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.gradient-removal");
    assert_eq!(module.name(), "Gradient Removal");
    assert_eq!(module.icon(), "bg");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["samples", "degree", "tolerance", "mode"]);
    let labels: Vec<&str> = module
        .parameters()
        .iter()
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Samples per side",
            "Polynomial degree",
            "Rejection tolerance",
            "Correction"
        ]
    );
    let defaults: Vec<&ParameterValue> = module
        .parameters()
        .iter()
        .map(|p| &p.default_value)
        .collect();
    assert_eq!(
        defaults,
        [
            &ParameterValue::Number(12.0),
            &ParameterValue::Number(2.0),
            &ParameterValue::Number(2.0),
            &ParameterValue::Choice("subtract".into())
        ]
    );
    assert!(matches!(
        &module.parameters()[0].kind,
        ParameterKind::Number { min, max, step: Some(step), .. } if *min == 4.0 && *max == 32.0 && *step == 1.0
    ));
    assert!(matches!(
        &module.parameters()[1].kind,
        ParameterKind::Number { min, max, step: Some(step), .. } if *min == 1.0 && *max == 4.0 && *step == 1.0
    ));
    assert!(matches!(
        &module.parameters()[2].kind,
        ParameterKind::Number { min, max, step: Some(step), .. } if *min == 0.5 && *max == 5.0 && *step == 0.1
    ));
    assert!(matches!(
        &module.parameters()[3].kind,
        ParameterKind::Choice { options } if options.len() == 2 && options[0].id == "subtract" && options[1].id == "divide"
    ));
}

#[test]
fn flattens_a_linear_gradient() {
    let input = image(|u, v| 0.2 + 0.05 * u + 0.03 * v);
    assert!(range(&input) > 0.1);
    let result = apply(&input, &with_degree(1.0)).unwrap();
    assert!(range(&result) < 1e-4);
}

#[test]
fn flattens_a_quadratic_gradient_with_degree_two() {
    let input = image(|u, v| 0.2 + 0.06 * u * u + 0.04 * v * v + 0.03 * u * v - 0.02 * u);
    assert!(range(&input) > 0.05);
    let result = apply(&input, &with_degree(2.0)).unwrap();
    // The median of a curved surface over a box differs a little from its value at the center (about 3e-4 here).
    assert!(range(&result) < 1e-3);
}

#[test]
fn degree_one_cannot_flatten_a_quadratic_gradient() {
    let input = image(|u, v| 0.2 + 0.06 * u * u + 0.06 * v * v);
    let result = apply(&input, &with_degree(1.0)).unwrap();
    assert!(range(&result) > 0.02);
}

#[test]
fn flattens_a_quartic_gradient_with_degree_four() {
    let input = image(|u, v| 0.2 + 0.05 * u * u * u * u + 0.03 * u * u * u * v - 0.02 * v * v);
    let result = apply(&input, &with_degree(4.0)).unwrap();
    assert!(range(&result) < 1e-3);
}

#[test]
fn a_bright_star_does_not_change_the_model() {
    let plain = image(|u, v| 0.2 + 0.05 * u + 0.03 * v);
    let mut with_star = plain.clone();
    add_star(&mut with_star, 20, 40, 5.0, 3.0);
    let clean = apply(&plain, &standard()).unwrap();
    let corrected = apply(&with_star, &standard()).unwrap();
    // Away from the star the corrected image is flat and equal to the one without a star.
    let far_x = 40..96;
    assert!(range_of(&corrected, 0, Some(far_x.clone()), None) < 1e-3);
    let mut largest_difference = 0.0_f32;
    for y in 0..96 {
        for x in far_x.clone() {
            largest_difference =
                largest_difference.max((pixel(&corrected, x, y, 0) - pixel(&clean, x, y, 0)).abs());
        }
    }
    assert!(largest_difference < 1e-3);
}

#[test]
fn a_large_bright_object_does_not_bend_the_background() {
    // A bright patch covering a few sample boxes (aligned to the 8 px boxes of a 12 x 12 grid).
    let mut input = image(|u, v| 0.2 + 0.05 * u + 0.03 * v);
    for y in 8..24 {
        for x in 72..88 {
            input.pixels_mut()[y * 96 + x] += 0.4;
        }
    }
    let result = apply(&input, &standard()).unwrap();
    assert!(range_of(&result, 0, Some(0..64), None) < 1e-3);
    assert!(range_of(&result, 0, None, Some(40..96)) < 1e-3);
}

#[test]
fn subtract_keeps_the_median_background_level() {
    let input = image(|u, v| 0.2 + 0.05 * u + 0.03 * v);
    let result = apply(&input, &with_mode("subtract")).unwrap();
    assert!(range(&result) < 1e-4);
    assert!((pixel(&result, 10, 10, 0) - 0.2).abs() < 2e-3);
    assert!(
        (result.channel_statistics()[0].median - input.channel_statistics()[0].median).abs() < 2e-3
    );
}

#[test]
fn divide_keeps_the_median_background_level() {
    let input = image(|u, v| 0.2 * (1.0 + 0.4 * u) * (1.0 + 0.2 * v));
    let result = apply(&input, &with_mode("divide")).unwrap();
    let level = input.channel_statistics()[0].median;
    assert!(range(&result) < 1e-4);
    assert!((pixel(&result, 10, 10, 0) - level).abs() < 2e-3);
    assert!((result.channel_statistics()[0].median - level).abs() < 2e-3);
}

#[test]
fn divide_keeps_the_ratio_of_object_to_background_that_subtract_distorts() {
    // A multiplicative gradient over a flat sky of 0.1 and a patch of 0.3 (three times as bright).
    let make = || {
        image(|u, v| {
            let sky = if u > 0.5 && u < 0.8 && v < -0.5 && v > -0.8 {
                0.3
            } else {
                0.1
            };
            sky * (1.0 + 0.5 * u)
        })
    };
    let divided = apply(&make(), &with_mode("divide")).unwrap();
    let subtracted = apply(&make(), &with_mode("subtract")).unwrap();
    // Patch center at pixel (76, 16), sky next to it at (76, 80).
    let divided_ratio = pixel(&divided, 76, 16, 0) / pixel(&divided, 76, 80, 0);
    let subtracted_ratio = pixel(&subtracted, 76, 16, 0) / pixel(&subtracted, 76, 80, 0);
    assert!(range_of(&divided, 0, Some(0..64), Some(32..96)) < 1e-3);
    assert!((divided_ratio - 3.0).abs() < 0.02);
    assert!((subtracted_ratio - 3.0).abs() > 0.3);
}

#[test]
fn corrects_every_channel_of_an_rgb_image_by_itself() {
    let input = image_with(
        96,
        96,
        3,
        ImageMetadata::default(),
        |channel, u, v| match channel {
            0 => 0.2 + 0.05 * u,
            1 => 0.3 + 0.04 * v,
            _ => 0.1,
        },
    );
    let result = apply(&input, &standard()).unwrap();
    assert_eq!(result.channel_count(), 3);
    for channel in 0..3 {
        assert!(
            range_of(&result, channel, None, None) < 1e-4,
            "channel {channel}"
        );
    }
    assert!((pixel(&result, 5, 5, 0) - 0.2).abs() < 2e-3);
    assert!((pixel(&result, 5, 5, 1) - 0.3).abs() < 2e-3);
    assert!((pixel(&result, 5, 5, 2) - 0.1).abs() < 1e-5);
}

#[test]
fn a_star_in_one_channel_does_not_bend_any_channel() {
    // The star is only in the red channel; its box is dropped for all channels.
    let mut input = image_with(96, 96, 3, ImageMetadata::default(), |_, u, v| {
        0.2 + 0.05 * u + 0.03 * v
    });
    for y in 40..48 {
        for x in 16..24 {
            input.pixels_mut()[y * 96 + x] += 1.0;
        }
    }
    let result = apply(&input, &standard()).unwrap();
    for channel in 0..3 {
        assert!(
            range_of(&result, channel, Some(30..96), None) < 1e-4,
            "channel {channel}"
        );
    }
}

#[test]
fn keeps_nan_pixels_and_ignores_them_in_the_model() {
    let mut input = image(|u, v| 0.2 + 0.05 * u + 0.03 * v);
    for y in 0..96 {
        for x in 0..10 {
            input.pixels_mut()[y * 96 + x] = f32::NAN;
        }
    }
    let result = apply(&input, &standard()).unwrap();
    assert!(pixel(&result, 3, 50, 0).is_nan());
    assert!(pixel(&result, 9, 0, 0).is_nan());
    assert!(!pixel(&result, 10, 50, 0).is_nan());
    assert!(range(&result) < 1e-4);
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
    let input = image_with(96, 96, 1, metadata.clone(), |_, u, _| 0.2 + 0.05 * u);
    assert_eq!(apply(&input, &standard()).unwrap().metadata, metadata);
}

#[test]
fn rejects_an_undebayered_mosaic() {
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        ..ImageMetadata::default()
    };
    let input = image_with(96, 96, 1, metadata, |_, u, _| 0.2 + 0.05 * u);
    assert_eq!(invalid_parameter_id(apply(&input, &standard())), "mode");
}

#[test]
fn throws_when_the_grid_cannot_carry_the_polynomial() {
    let input = image(|u, _| 0.2 + 0.05 * u);
    // Four samples per side give four positions per axis, a degree 4 needs five.
    let result = apply(&input, &values(4.0, 4.0, 2.0, "subtract"));
    assert_eq!(invalid_parameter_id(result), "samples");
}

#[test]
fn throws_when_too_few_samples_survive_the_rejection() {
    // 5 x 5 boxes of 20 px; 11 of them are bright and get dropped, the 14 left cannot carry the 15 terms of degree 4.
    let input = image_with(100, 100, 1, ImageMetadata::default(), |_, u, v| {
        if u > 0.2 || (v > 0.6 && u > -0.2) {
            0.9
        } else {
            0.1
        }
    });
    let result = apply(&input, &values(5.0, 4.0, 2.0, "subtract"));
    assert_eq!(invalid_parameter_id(result), "samples");
    // Degree 2 needs only 6 terms, so the same image works.
    assert!(apply(&input, &values(5.0, 2.0, 2.0, "subtract")).is_ok());
}

#[test]
fn divide_rejects_a_background_that_is_not_positive() {
    let input = image(|u, _| 0.05 * u);
    let result = apply(&input, &with_mode("divide"));
    assert!(invalid_parameter_reason(result).contains("cannot be divided out"));
}

#[test]
fn drops_dark_boxes_after_the_first_fit_that_the_tolerance_cannot_see() {
    // The tolerance only looks upwards, so four dark boxes in a corner (the 2 x 2 boxes of 8 px at the top left)
    // survive the first rejection. They sit far below the plane through the other boxes (about 0.13 deep) and are
    // only removed by the residual clipping after the first fit; left in, they would tilt the plane by far more
    // than the 1e-3 allowed here.
    let input = image(|u, v| {
        if u < -0.6667 && v < -0.6667 {
            0.0
        } else {
            0.2 + 0.05 * u + 0.03 * v
        }
    });
    let result = apply(&input, &with_degree(1.0)).unwrap();
    assert!(range_of(&result, 0, Some(16..96), None) < 1e-3);
    assert!((pixel(&result, 60, 60, 0) - 0.2).abs() < 2e-3);
}

#[test]
fn the_tolerance_decides_which_moderate_boxes_count_as_objects() {
    // 5 x 5 boxes of 20 px. Eleven boxes (0...10) sit at 0.30, the other 14 alternate between 0.19 and 0.21.
    // Median of the 25 box values 0.21 (the 13th), MAD 0.02 (the 13th absolute deviation), so the limit is
    // 0.21 + tolerance x 1.4826 x 0.02: about 0.225 at tolerance 0.5 and 0.358 at tolerance 5.
    let input = image_with(100, 100, 1, ImageMetadata::default(), |_, u, v| {
        let column = (((u + 1.0) / 2.0 * 5.0) as usize).min(4);
        let row = (((v + 1.0) / 2.0 * 5.0) as usize).min(4);
        let index = row * 5 + column;
        if index < 11 {
            0.30
        } else if index.is_multiple_of(2) {
            0.21
        } else {
            0.19
        }
    });
    // At 0.5 the 0.30 boxes are dropped and the 14 left cannot carry the 15 terms of degree 4 ...
    assert!(apply(&input, &values(5.0, 4.0, 0.5, "subtract")).is_err());
    // ... at 5 all 25 boxes are accepted and the fit works.
    assert!(apply(&input, &values(5.0, 4.0, 5.0, "subtract")).is_ok());
}

#[test]
fn divide_never_divides_by_less_than_one_percent_of_the_model_median() {
    // The background is the plane 0.1 + 0.11 u with median 0.1, so the divisor floor is 1 % of it, 0.001. The
    // plane drops below that for u < -0.9 (pixels 0...4) and is negative at the very edge. The first box column
    // holds a bright strip at 0.3 that is dropped as an object, so the model extrapolates the plane into it.
    let input = image(|u, _| if u < -0.8333 { 0.3 } else { 0.1 + 0.11 * u });
    let result = apply(&input, &with_mode("divide")).unwrap();
    // The plane is untouched elsewhere: pixel / plane x median = median.
    assert!((pixel(&result, 60, 40, 0) - 0.1).abs() < 1e-3);
    // Where the model is below the floor the result is 0.3 / 0.001 x 0.1 = 30, the largest value possible
    // (largest pixel / fraction). Without a floor the edge would go negative and near the zero crossing explode.
    let mut smallest = f32::INFINITY;
    let mut largest = f32::NEG_INFINITY;
    for &value in result.pixels() {
        assert!(value.is_finite());
        smallest = smallest.min(value);
        largest = largest.max(value);
    }
    assert!(smallest >= 0.0);
    assert!(largest <= 30.0 * 1.001);
    assert!((pixel(&result, 0, 40, 0) - 30.0).abs() < 0.05);
    assert!((pixel(&result, 4, 40, 0) - 30.0).abs() < 0.05);
}

#[test]
fn a_tiny_image_gets_a_constant_model_instead_of_an_error() {
    let input = ImageBuffer::new(2, 1, 1, vec![0.2, 0.4]).unwrap();
    let result = apply(&input, &standard()).unwrap();
    assert_eq!(result.width(), 2);
    assert!((result.pixels()[0] - 0.2).abs() < 1e-6);
    assert!((result.pixels()[1] - 0.4).abs() < 1e-6);
}
