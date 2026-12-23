//! Port of `ResampleModuleTests` (GeometryModuleTests.swift), `ResampleModuleWCSTests` (GeometryWCSTests.swift) and
//! `MetadataPassThroughTests.scalingKeepsTheMetadataToo` (ModuleTests.swift).

// The kernel values are quoted with the digits the Swift test gives; indexed loops read like the Swift tests.
#![allow(clippy::excessive_precision, clippy::needless_range_loop)]

mod geometry;
mod support;

use geometry::{STALE_CARDS, cards, image_with_wcs, mono, ramp, separation, sky, solved};
use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ParameterKind, ParameterScale,
    ParameterValue, ProcessingModule,
};
use stack_modules::ResampleModule;
use support::{invalid_parameter_id, values_of};

const NAN: f32 = f32::NAN;

fn module() -> ResampleModule {
    ResampleModule::new()
}

fn values(method: &str, factor: f64, interpolation: &str) -> stack_core::ParameterValues {
    values_of(
        &module(),
        &[("factor", factor)],
        &[("method", method), ("interpolation", interpolation)],
    )
}

fn apply(image: &ImageBuffer, method: &str) -> ImageBuffer {
    module()
        .apply(image, &values(method, 0.5, "bilinear"))
        .unwrap()
}

fn scale(image: &ImageBuffer, factor: f64, interpolation: &str) -> ImageBuffer {
    module()
        .apply(image, &values("scale", factor, interpolation))
        .unwrap()
}

fn plain_ramp(width: usize, height: usize) -> ImageBuffer {
    ramp(width, height, ImageMetadata::default())
}

fn assert_result(result: &ImageBuffer, width: usize, height: usize, pixels: &[f32]) {
    assert_eq!((result.width(), result.height()), (width, height));
    assert_eq!(result.pixels(), pixels);
}

fn assert_close(actual: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{what}: {actual} instead of {expected}"
    );
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.resample");
    assert_eq!(module.name(), "Bin and Scale");
    assert_eq!(module.icon(), "resize");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["method", "factor", "interpolation"]);
    let ParameterKind::Choice { options } = &module.parameters()[0].kind else {
        panic!("a choice");
    };
    let listed: Vec<(&str, &str)> = options
        .iter()
        .map(|o| (o.id.as_str(), o.label.as_str()))
        .collect();
    assert_eq!(
        listed,
        [("bin2", "Bin 2×2"), ("bin3", "Bin 3×3"), ("scale", "Scale")]
    );
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Choice("bin2".into())
    );
    assert_eq!(module.parameters()[1].label, "Factor (Scale only)");
    assert!(matches!(
        module.parameters()[1].kind,
        ParameterKind::Number { min, max, step: None, scale: ParameterScale::Logarithmic }
            if min == 0.1 && max == 4.0
    ));
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Number(0.5)
    );
    assert_eq!(module.parameters()[2].label, "Interpolation (Scale only)");
    assert_eq!(
        module.parameters()[2].default_value,
        ParameterValue::Choice("bilinear".into())
    );
    // Geometry: the result has another size than the input, so no mask.
    assert!(!module.supports_mask());
}

// MARK: Binning

#[test]
fn defaults_bin_two_by_two() {
    let defaults = stack_core::ParameterValues::from_defaults(module().parameters());
    let result = module().apply(&plain_ramp(4, 2), &defaults).unwrap();
    assert_result(&result, 2, 1, &[5.5, 7.5]);
}

#[test]
fn binning_two_by_two_averages_each_block() {
    let result = apply(&plain_ramp(4, 4), "bin2");
    assert_result(&result, 2, 2, &[5.5, 7.5, 25.5, 27.5]);
}

#[test]
fn binning_three_by_three_averages_each_block() {
    let result = apply(&plain_ramp(6, 3), "bin3");
    assert_result(&result, 2, 1, &[11.0, 14.0]);
}

#[test]
fn odd_sizes_round_the_output_size_up() {
    let two = apply(&plain_ramp(5, 3), "bin2");
    assert_eq!((two.width(), two.height()), (3, 2));
    let three = apply(&plain_ramp(7, 4), "bin3");
    assert_eq!((three.width(), three.height()), (3, 2));
}

#[test]
fn partial_blocks_at_the_edge_average_over_their_own_pixels() {
    // 3x3 ramp binned 2x2: the right column holds one-pixel-wide blocks, the bottom row one-pixel-high ones.
    let result = apply(&plain_ramp(3, 3), "bin2");
    assert_result(&result, 2, 2, &[5.5, 7.0, 20.5, 22.0]);
}

#[test]
fn nan_pixels_are_ignored_in_the_mean() {
    let mut image = mono(4, 2, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    image.pixels_mut()[1] = NAN;
    let result = apply(&image, "bin2");
    assert_result(&result, 2, 1, &[(1.0 + 5.0 + 6.0) / 3.0, 5.5]);
}

#[test]
fn a_block_without_data_stays_nan() {
    let mut image = ImageBuffer::filled(4, 2, 1, 1.0).unwrap();
    for index in [0, 1, 4, 5] {
        image.pixels_mut()[index] = NAN;
    }
    let result = apply(&image, "bin2");
    assert!(result.pixels()[0].is_nan());
    assert_eq!(result.pixels()[1], 1.0);
}

#[test]
fn bins_every_plane_of_an_rgb_image() {
    // 2x2 RGB, plane c holds 10 * c + (0, 1, 2, 3).
    let pixels: Vec<f32> = (0..3)
        .flat_map(|c| (0..4).map(move |i| (10 * c + i) as f32))
        .collect();
    let image = ImageBuffer::new(2, 2, 3, pixels).unwrap();
    let result = apply(&image, "bin2");
    assert_eq!(result.channel_count(), 3);
    assert_eq!(result.pixels(), [1.5, 11.5, 21.5]);
}

#[test]
fn rejects_a_bayer_mosaic_for_every_method() {
    let image = ramp(
        4,
        4,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..ImageMetadata::default()
        },
    );
    for method in ["bin2", "bin3", "scale"] {
        let result = module().apply(&image, &values(method, 0.5, "bilinear"));
        assert_eq!(invalid_parameter_id(result), "method", "{method}");
    }
}

// MARK: Scaling

#[test]
fn scaling_rounds_the_output_size() {
    let half = scale(&plain_ramp(10, 7), 0.5, "bilinear");
    assert_eq!((half.width(), half.height()), (5, 4));
    let double = scale(&plain_ramp(10, 7), 2.0, "bilinear");
    assert_eq!((double.width(), double.height()), (20, 14));
}

#[test]
fn scaling_never_produces_an_empty_image() {
    let result = scale(&plain_ramp(2, 2), 0.1, "bilinear");
    assert_eq!((result.width(), result.height()), (1, 1));
    assert!(result.pixels().iter().all(|value| !value.is_nan()));
}

#[test]
fn scaling_a_constant_image_keeps_it_constant_without_nan() {
    let image = ImageBuffer::filled(9, 6, 3, 0.4).unwrap();
    for interpolation in ["bilinear", "lanczos3"] {
        for factor in [0.3, 0.5, 1.7, 4.0] {
            let result = scale(&image, factor, interpolation);
            for value in result.pixels() {
                assert!(!value.is_nan(), "{interpolation} x{factor}");
                assert!((value - 0.4).abs() < 1e-5, "{interpolation} x{factor}");
            }
        }
    }
}

#[test]
fn scaling_by_one_is_the_identity() {
    let image = plain_ramp(5, 4);
    for interpolation in ["bilinear", "lanczos3"] {
        assert_eq!(scale(&image, 1.0, interpolation), image, "{interpolation}");
    }
}

#[test]
fn upscaling_aligns_pixel_centers() {
    let result = scale(&mono(2, 1, &[0.0, 1.0]), 2.0, "bilinear");
    assert_result(&result, 4, 2, &[0.0, 0.25, 0.75, 1.0, 0.0, 0.25, 0.75, 1.0]);
}

#[test]
fn downscaling_samples_at_the_mapped_center_and_clamps_at_the_border() {
    // Factor 0.5 on 5 pixels gives round(2.5) = 3: output pixel i reads the source at (i + 0.5) / 0.5 - 0.5 = 2i + 0.5,
    // so 0.5, 2.5 and 4.5. The last position lies beyond the last pixel center (4) and is moved onto it instead of
    // becoming NaN.
    let positions = [0.5_f32, 2.5, 4.0];
    let result = scale(&plain_ramp(5, 5), 0.5, "bilinear");
    assert_eq!((result.width(), result.height()), (3, 3));
    // The ramp is linear, so bilinear interpolation gives 10 * y + x at the source position (x, y).
    for y in 0..3 {
        for x in 0..3 {
            assert_close(
                result.pixels()[y * 3 + x],
                10.0 * positions[y] + positions[x],
                1e-5,
                &format!("({x}, {y})"),
            );
        }
    }
    // A curved row shows the interpolation weights: 0.5 and 2.5 sit between 0/10 and 0/10 and give 5 each, the clamped
    // position is exactly the last pixel.
    let row = mono(5, 1, &[0.0, 10.0, 0.0, 10.0, 4.0]);
    assert_eq!(scale(&row, 0.5, "bilinear").pixels(), [5.0, 5.0, 4.0]);
}

#[test]
fn upscaling_by_one_and_a_half_samples_at_the_mapped_centers() {
    // Factor 1.5: output pixel i reads the source at (i + 0.5) / 1.5 - 0.5, worked out by hand for i = 0...5, with the
    // first (-1/6) and last (19/6) moved onto the border.
    let positions = [0.0_f32, 0.5, 7.0 / 6.0, 11.0 / 6.0, 2.5, 3.0];
    let result = scale(&plain_ramp(4, 4), 1.5, "bilinear");
    assert_eq!((result.width(), result.height()), (6, 6));
    for y in 0..6 {
        for x in 0..6 {
            assert_close(
                result.pixels()[y * 6 + x],
                10.0 * positions[y] + positions[x],
                1e-4,
                &format!("({x}, {y})"),
            );
        }
    }
}

#[test]
fn lanczos_scaling_of_a_step_edge_matches_the_kernel_and_rings() {
    // A step 0 0 0 0 1 1 1 1 scaled by 2 reads the source at x / 2 - 1/4 (first and last moved onto the border).
    // Expected values from the Lanczos3 kernel sinc(d) * sinc(d / 3) over the six nearest pixels, normalized to sum 1,
    // computed outside the code under test.
    let expected = [
        0.0,
        0.0,
        0.0,
        0.007378271,
        0.030112285,
        -0.060618992,
        -0.10316235,
        0.21039158,
        0.78960842,
        1.10316235,
        1.06061899,
        0.96988771,
        0.99262173,
        1.0,
        1.0,
        1.0,
    ];
    let step = mono(8, 1, &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    let result = scale(&step, 2.0, "lanczos3");
    assert_eq!(result.width(), 16);
    for index in 0..16 {
        let value = result.pixels()[index];
        assert_close(value, expected[index], 1e-5, &format!("x = {index}"));
        // The step is symmetric, so the kernel is too.
        assert_close(
            value + result.pixels()[15 - index],
            1.0,
            1e-5,
            &format!("x = {index}"),
        );
    }
    // Lanczos rings around the edge; bilinear never leaves the source range.
    assert!(result.pixels().iter().copied().fold(f32::MAX, f32::min) < 0.0);
    assert!(result.pixels().iter().copied().fold(f32::MIN, f32::max) > 1.0);
    let linear = scale(&step, 2.0, "bilinear");
    assert!(linear.pixels().iter().all(|v| (0.0..=1.0).contains(v)));
}

#[test]
fn scaling_spreads_a_nan_pixel_over_its_interpolation_footprint() {
    // 5x5 of ones with NaN in the middle, scaled by 2 (bilinear): output pixel i reads the source at i / 2 - 1/4, so
    // i = 3...6 (positions 1.25, 1.75, 2.25, 2.75) touch source pixel 2 on that axis and nothing else does.
    let mut image = ImageBuffer::filled(5, 5, 1, 1.0).unwrap();
    image.pixels_mut()[2 * 5 + 2] = NAN;
    let result = scale(&image, 2.0, "bilinear");
    assert_eq!(result.width(), 10);
    for y in 0..10 {
        for x in 0..10 {
            let value = result.pixels()[y * 10 + x];
            if (3..=6).contains(&x) && (3..=6).contains(&y) {
                assert!(value.is_nan(), "({x}, {y})");
            } else {
                assert_eq!(value, 1.0, "({x}, {y})");
            }
        }
    }
}

#[test]
fn a_scale_factor_that_is_not_positive_is_an_invalid_parameter() {
    for factor in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let result = module().apply(&plain_ramp(4, 4), &values("scale", factor, "bilinear"));
        assert_eq!(invalid_parameter_id(result), "factor", "{factor}");
    }
}

#[test]
fn an_unknown_method_is_an_invalid_parameter() {
    let result = module().apply(&plain_ramp(4, 4), &values("zoom", 1.0, "bilinear"));
    assert_eq!(invalid_parameter_id(result), "method");
}

// MARK: Metadata

#[test]
fn scaling_keeps_the_metadata_too() {
    // The default method (bin 2x2) is covered by the registry test; scaling goes through `resampled`.
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        frame_type: Some(FrameType::Light),
        gain: Some(120.0),
        sensor_temperature: Some(-10.0),
        filter: Some("L".to_string()),
        date_obs: Some("2026-10-24T21:13:05".to_string()),
        header_cards: cards(&[("OBJECT", "'M 31'")]),
        ..ImageMetadata::default()
    };
    let image = ImageBuffer::filled(4, 4, 3, 0.3)
        .unwrap()
        .with_metadata(metadata.clone());
    for interpolation in ["bilinear", "lanczos3"] {
        assert_eq!(
            scale(&image, 0.5, interpolation).metadata,
            metadata,
            "{interpolation}"
        );
    }
}

// MARK: World coordinates

#[test]
fn binning_two_by_two_doubles_the_pixel_scale_and_keeps_the_block_centers() {
    let source = solved(8, 6);
    let result = apply(&source, "bin2");
    assert_eq!((result.width(), result.height()), (4, 3));
    let scale_before = source.metadata.wcs.as_ref().unwrap().pixel_scale();
    let scale_after = result.metadata.wcs.as_ref().unwrap().pixel_scale();
    assert!((scale_after / scale_before - 2.0).abs() < 1e-12);
    for (x, y) in [(0.0, 0.0), (3.0, 2.0), (1.0, 1.0)] {
        let from = sky(&source, 2.0 * x + 0.5, 2.0 * y + 0.5);
        assert!(separation(sky(&result, x, y), from) < 1e-11, "({x}, {y})");
    }
}

#[test]
fn binning_three_by_three() {
    let source = solved(9, 6);
    let result = apply(&source, "bin3");
    let scale_before = source.metadata.wcs.as_ref().unwrap().pixel_scale();
    let scale_after = result.metadata.wcs.as_ref().unwrap().pixel_scale();
    assert!((scale_after / scale_before - 3.0).abs() < 1e-12);
    assert!(separation(sky(&result, 2.0, 1.0), sky(&source, 7.0, 4.0)) < 1e-11);
}

#[test]
fn scaling_aligns_pixel_centers_in_the_world_coordinates() {
    let source = solved(8, 6);
    for factor in [2.0, 0.5, 1.5] {
        let result = scale(&source, factor, "bilinear");
        let scale_before = source.metadata.wcs.as_ref().unwrap().pixel_scale();
        let scale_after = result.metadata.wcs.as_ref().unwrap().pixel_scale();
        assert!(
            (scale_after * factor / scale_before - 1.0).abs() < 1e-12,
            "{factor}"
        );
        // Output pixel x reads the source at (x + 0.5) / factor - 0.5.
        for (x, y) in [(0.0, 0.0), (2.0, 1.0)] {
            let from = sky(&source, (x + 0.5) / factor - 0.5, (y + 0.5) / factor - 0.5);
            assert!(separation(sky(&result, x, y), from) < 1e-11, "{factor}");
        }
    }
}

#[test]
fn a_wcs_it_cannot_read_is_dropped_with_its_cards() {
    let source = image_with_wcs(8, 6, None, STALE_CARDS);
    for (method, factor) in [("bin2", 1.0), ("bin3", 1.0), ("scale", 2.0)] {
        let result = module()
            .apply(&source, &values(method, factor, "bilinear"))
            .unwrap();
        assert!(result.metadata.wcs.is_none(), "{method}");
        assert_eq!(
            result.metadata.header_cards,
            cards(&[("TELESCOP", "'RC8'")]),
            "{method}"
        );
    }
}
