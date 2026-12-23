//! Port of `ArcsinhStretchModuleTests` (ModuleTests.swift) and `ArcsinhStretchChannelTests` (StretchChannelTests.swift).
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

use stack_core::{
    ChannelLinking, HistogramMarker, ImageBuffer, ModuleError, ParameterChannel, ParameterKind,
    ParameterScale, ParameterValue, ParameterValues, ProcessingModule, TransferCurveProviding,
};
use stack_modules::ArcsinhStretchModule;

fn module() -> ArcsinhStretchModule {
    ArcsinhStretchModule::new()
}

fn values(entries: &[(&str, f64)], channels: &str) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module().parameters());
    values.set(
        ChannelLinking::PARAMETER_ID,
        ParameterValue::Choice(channels.to_string()),
    );
    for (id, value) in entries {
        values.set(*id, ParameterValue::Number(*value));
    }
    values
}

fn linked(entries: &[(&str, f64)]) -> ParameterValues {
    values(entries, "linked")
}

fn color() -> ImageBuffer {
    ImageBuffer::new(
        3,
        1,
        3,
        vec![0.02, 0.5, 0.9, 0.01, 0.4, 0.6, 0.005, 0.3, 0.3],
    )
    .unwrap()
}

#[test]
fn declares_the_parameters_with_the_swift_ids_defaults_and_limits() {
    let module = module();
    let ids: Vec<&str> = module
        .parameters()
        .iter()
        .map(|parameter| parameter.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "channels",
            "blackPoint",
            "stretch",
            "blackPoint.red",
            "blackPoint.green",
            "blackPoint.blue"
        ]
    );
    let stretch = &module.parameters()[2];
    assert_eq!(stretch.default_value, ParameterValue::Number(100.0));
    assert!(matches!(
        stretch.kind,
        ParameterKind::Number {
            min,
            max,
            scale: ParameterScale::Logarithmic,
            ..
        } if min == 1.0 && max == 1000.0
    ));
    let black = &module.parameters()[1];
    assert_eq!(black.histogram_marker, Some(HistogramMarker::Shadows));
    assert_eq!(
        module.parameters()[4].channel,
        Some(ParameterChannel::Green)
    );
    assert!(module.parameters()[4].shown_when.is_some());
}

#[test]
fn black_point_maps_to_zero_and_below_stays_zero() {
    let image = ImageBuffer::new(3, 1, 1, vec![0.05, 0.1, 0.5]).unwrap();
    let result = module()
        .apply(&image, &linked(&[("blackPoint", 0.1)]))
        .unwrap();
    assert_eq!(result.pixels()[0], 0.0);
    assert_eq!(result.pixels()[1], 0.0);
    assert!(result.pixels()[2] > 0.0);
}

#[test]
fn rgb_keeps_color_ratio() {
    // Planar RGB, two pixels: a faint one and one bright enough to exceed 1 after the stretch factor.
    let image = ImageBuffer::new(2, 1, 3, vec![0.02, 0.9, 0.01, 0.6, 0.005, 0.3]).unwrap();
    let result = module().apply(&image, &linked(&[])).unwrap();
    let pixel =
        |index: usize| -> Vec<f32> { (0..3).map(|c| result.pixels()[c * 2 + index]).collect() };

    let faint = pixel(0);
    assert!(faint[0] > 0.02, "stretched");
    assert!((faint[0] / faint[1] - 2.0).abs() < 1e-4);
    assert!((faint[1] / faint[2] - 2.0).abs() < 1e-4);

    let bright = pixel(1);
    assert!((bright.iter().copied().fold(0.0, f32::max) - 1.0).abs() < 1e-6);
    assert!((bright[0] / bright[1] - 1.5).abs() < 1e-4);
    assert!((bright[1] / bright[2] - 2.0).abs() < 1e-4);
}

#[test]
fn rejects_a_black_point_at_one() {
    let image = ImageBuffer::new(1, 1, 1, vec![0.5]).unwrap();
    let error = module()
        .apply(&image, &linked(&[("blackPoint", 1.0)]))
        .unwrap_err();
    assert!(matches!(error, ModuleError::InvalidParameter { id, .. } if id == "blackPoint"));
}

#[test]
fn mono_follows_the_normalized_arcsinh_curve() {
    // asinh(b * x) / asinh(b) with b = 100: 0 -> 0, 1 -> 1, 0.5 -> asinh(50) / asinh(100).
    let image = ImageBuffer::new(3, 1, 1, vec![0.0, 0.5, 1.0]).unwrap();
    let result = module()
        .apply(&image, &linked(&[("stretch", 100.0)]))
        .unwrap();
    let expected = [0.0, (50.0_f64.asinh() / 100.0_f64.asinh()) as f32, 1.0];
    for (actual, want) in result.pixels().iter().zip(expected) {
        assert!((actual - want).abs() < 1e-6, "{actual} instead of {want}");
    }
}

#[test]
fn black_rgb_pixels_stay_black_without_nan() {
    // A pixel at zero and one entirely below the black point both have zero intensity.
    let image = ImageBuffer::new(2, 1, 3, vec![0.0, 0.05, 0.0, 0.05, 0.0, 0.05]).unwrap();
    let result = module()
        .apply(&image, &linked(&[("blackPoint", 0.1)]))
        .unwrap();
    assert_eq!(result.pixels(), [0.0; 6]);
}

#[test]
fn rgb_channel_below_the_black_point_goes_to_zero_and_the_others_keep_their_ratio() {
    // Black point 0.1: red 0.05 is below it, green 0.3 and blue 0.2 become levels 0.2/0.9 and 0.1/0.9.
    let image = ImageBuffer::new(1, 1, 3, vec![0.05, 0.3, 0.2]).unwrap();
    let result = module()
        .apply(&image, &linked(&[("blackPoint", 0.1)]))
        .unwrap();
    assert_eq!(result.pixels()[0], 0.0);
    assert!(result.pixels()[1] > 0.3);
    assert!((result.pixels()[1] / result.pixels()[2] - 2.0).abs() < 1e-4);
}

/// The module as it was before the channels existed.
fn previous_output(image: &ImageBuffer, black_point: f32, stretch: f32) -> Vec<f32> {
    let scale = 1.0 / (1.0 - black_point);
    let normalization = 1.0 / stretch.asinh();
    let mut pixels = image.pixels().to_vec();
    let count = image.pixels_per_channel();
    for index in 0..count {
        let red = (image.pixels()[index] - black_point).max(0.0) * scale;
        let green = (image.pixels()[count + index] - black_point).max(0.0) * scale;
        let blue = (image.pixels()[2 * count + index] - black_point).max(0.0) * scale;
        let intensity = (red + green + blue) / 3.0;
        if intensity <= 0.0 {
            pixels[index] = 0.0;
            pixels[count + index] = 0.0;
            pixels[2 * count + index] = 0.0;
            continue;
        }
        let mut factor = (stretch * intensity).asinh() * normalization / intensity;
        let peak = red.max(green).max(blue) * factor;
        if peak > 1.0 {
            factor /= peak;
        }
        pixels[index] = red * factor;
        pixels[count + index] = green * factor;
        pixels[2 * count + index] = blue * factor;
    }
    pixels
}

#[test]
fn linked_matches_previous_output() {
    let image = color();
    let result = module()
        .apply(&image, &linked(&[("blackPoint", 0.004), ("stretch", 80.0)]))
        .unwrap();
    assert_eq!(result.pixels(), previous_output(&image, 0.004, 80.0));
    let ignored_separate = module()
        .apply(
            &image,
            &linked(&[
                ("blackPoint", 0.004),
                ("stretch", 80.0),
                ("blackPoint.red", 0.2),
                ("blackPoint.blue", 0.1),
            ]),
        )
        .unwrap();
    assert_eq!(ignored_separate.pixels(), result.pixels());
}

#[test]
fn separate_with_equal_black_points_matches_linked() {
    let image = color();
    let linked_result = module()
        .apply(&image, &linked(&[("blackPoint", 0.004)]))
        .unwrap();
    let separate = module()
        .apply(
            &image,
            &values(
                &[
                    ("blackPoint.red", 0.004),
                    ("blackPoint.green", 0.004),
                    ("blackPoint.blue", 0.004),
                ],
                "separate",
            ),
        )
        .unwrap();
    assert_eq!(separate.pixels(), linked_result.pixels());
}

#[test]
fn separate_black_points_keep_ratios() {
    // Pixel 0 is a star, pixel 1 is exactly the background of every channel.
    let image = ImageBuffer::new(2, 1, 3, vec![0.5, 0.1, 0.4, 0.05, 0.3, 0.02]).unwrap();
    let black = [0.1_f32, 0.05, 0.02];
    let result = module()
        .apply(
            &image,
            &values(
                &[
                    ("blackPoint.red", 0.1),
                    ("blackPoint.green", 0.05),
                    ("blackPoint.blue", 0.02),
                ],
                "separate",
            ),
        )
        .unwrap();
    let count = image.pixels_per_channel();
    // Each channel loses its own background; one shared scale follows, so the ratios are those of the background-subtracted values.
    let subtracted: Vec<f32> = (0..3)
        .map(|c| image.pixels()[c * count] - black[c])
        .collect();
    let star: Vec<f32> = (0..3).map(|c| result.pixels()[c * count]).collect();
    assert!(star.iter().all(|&value| value > 0.0));
    assert!((star[0] / star[1] - subtracted[0] / subtracted[1]).abs() < 1e-4);
    assert!((star[1] / star[2] - subtracted[1] / subtracted[2]).abs() < 1e-4);
    let background: Vec<f32> = (0..3).map(|c| result.pixels()[c * count + 1]).collect();
    assert_eq!(background, [0.0, 0.0, 0.0]);
}

#[test]
fn separate_black_points_share_one_scale() {
    // One pixel; the scale is 1 / (1 - the largest black point), the same for the three channels.
    let image = ImageBuffer::new(1, 1, 3, vec![0.5, 0.3, 0.2]).unwrap();
    let black = [0.1_f32, 0.05, 0.02];
    let result = module()
        .apply(
            &image,
            &values(
                &[
                    ("blackPoint.red", 0.1),
                    ("blackPoint.green", 0.05),
                    ("blackPoint.blue", 0.02),
                    ("stretch", 100.0),
                ],
                "separate",
            ),
        )
        .unwrap();
    let scale: f32 = 1.0 / (1.0 - 0.1);
    let levels: Vec<f32> = (0..3)
        .map(|c| (image.pixels()[c] - black[c]) * scale)
        .collect();
    let intensity = levels.iter().sum::<f32>() / 3.0;
    let mut factor = (100.0_f32 * intensity).asinh() / 100.0_f32.asinh() / intensity;
    let peak = levels.iter().copied().fold(0.0, f32::max) * factor;
    if peak > 1.0 {
        factor /= peak;
    }
    for channel in 0..3 {
        assert!((result.pixels()[channel] - levels[channel] * factor).abs() < 1e-6);
    }
}

#[test]
fn separate_is_ignored_for_mono() {
    let mono = ImageBuffer::new(3, 1, 1, vec![0.05, 0.1, 0.5]).unwrap();
    let linked_result = module()
        .apply(&mono, &linked(&[("blackPoint", 0.1)]))
        .unwrap();
    let separate = module()
        .apply(
            &mono,
            &values(&[("blackPoint", 0.1), ("blackPoint.red", 0.4)], "separate"),
        )
        .unwrap();
    assert_eq!(separate.pixels(), linked_result.pixels());
    // Values saved without the per-channel parameters work as well.
    let mut only_linked = ParameterValues::new();
    only_linked.set(
        ChannelLinking::PARAMETER_ID,
        ParameterValue::Choice("separate".into()),
    );
    only_linked.set("blackPoint", ParameterValue::Number(0.1));
    only_linked.set("stretch", ParameterValue::Number(100.0));
    assert_eq!(
        module().apply(&mono, &only_linked).unwrap().pixels(),
        linked_result.pixels()
    );
}

#[test]
fn separate_rejects_a_black_point_of_one() {
    let error = module()
        .apply(&color(), &values(&[("blackPoint.green", 1.0)], "separate"))
        .unwrap_err();
    assert!(matches!(error, ModuleError::InvalidParameter { id, .. } if id == "blackPoint.green"));
}

#[test]
fn transfer_hits_anchors() {
    let module = module();
    let linked_values = linked(&[("blackPoint", 0.1), ("stretch", 50.0)]);
    let transfer = |x: f32, channel: usize, count: usize, parameters: &ParameterValues| {
        module.transfer(x, channel, count, parameters).unwrap()
    };
    assert_eq!(transfer(0.1, 0, 3, &linked_values), 0.0);
    assert_eq!(transfer(0.05, 0, 3, &linked_values), 0.0);
    assert!((transfer(1.0, 0, 3, &linked_values) - 1.0).abs() < 1e-6);
    let middle = (50.0_f32 * 0.5).asinh() / 50.0_f32.asinh();
    assert!((transfer(0.55, 0, 3, &linked_values) - middle).abs() < 1e-6);

    let separate = values(
        &[
            ("blackPoint", 0.1),
            ("blackPoint.blue", 0.3),
            ("stretch", 50.0),
        ],
        "separate",
    );
    assert_eq!(transfer(0.3, 2, 3, &separate), 0.0);
    assert!((transfer(1.0, 2, 3, &separate) - 1.0).abs() < 1e-6);
    // Red has its default black point 0 in the separate set, and a mono image reads the linked one.
    assert!(transfer(0.1, 0, 3, &separate) > 0.0);
    assert_eq!(transfer(0.1, 0, 1, &separate), 0.0);
}
