//! Port of `DisplayComponentsTests` (StretchTests.swift) and `DisplayBytesTests`.

mod common;

use common::{image, mono_row};
use stack_core::{DisplayStretch, ImageError, StretchChannel};

fn channel(shadows: f32, midtones: f32) -> StretchChannel {
    StretchChannel {
        shadows,
        midtones,
        highlights: 1.0,
    }
}

#[test]
fn mono_clamps_without_stretch() {
    let display = mono_row(&[-0.5, 0.25, 2.0])
        .display_components(None)
        .unwrap();
    assert_eq!(display.components_per_pixel, 1);
    assert_eq!(display.components, [0.0, 0.25, 1.0]);
}

#[test]
fn rgb_interleaves_into_four_components_with_padding_one() {
    let source = image(2, 1, 3, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
    let display = source.display_components(None).unwrap();
    assert_eq!(display.components_per_pixel, 4);
    assert_eq!(display.components, [0.1, 0.3, 0.5, 1.0, 0.2, 0.4, 0.6, 1.0]);
}

#[test]
fn applies_the_stretch_per_channel() {
    let stretch = DisplayStretch {
        channels: vec![channel(0.0, 0.2)],
    };
    // The midtones curve maps the midtones value to 0.5.
    let display = mono_row(&[0.2]).display_components(Some(&stretch)).unwrap();
    assert!((display.components[0] - 0.5).abs() < 1e-6);
}

#[test]
fn shows_nan_pixels_as_black_with_and_without_stretch() {
    // Aligned stacks carry NaN where no frame had data; the display must stay within 0...1.
    let source = mono_row(&[f32::NAN, 0.5]);
    let stretch = DisplayStretch {
        channels: vec![channel(0.1, 0.3)],
    };
    assert_eq!(source.display_components(None).unwrap().components[0], 0.0);
    let stretched = source.display_components(Some(&stretch)).unwrap();
    assert_eq!(stretched.components[0], 0.0);
    assert!(stretched.components[1] > 0.0);
}

#[test]
fn a_stretch_with_the_wrong_number_of_channels_is_an_error() {
    let stretch = DisplayStretch {
        channels: vec![channel(0.0, 0.5)],
    };
    let rgb = image(1, 1, 3, &[0.1, 0.2, 0.3]);
    let expected = ImageError::StretchChannelCount {
        expected: 3,
        actual: 1,
    };
    assert_eq!(
        rgb.display_components(Some(&stretch)),
        Err(expected.clone())
    );
    assert_eq!(rgb.display_rgba8(Some(&stretch)), Err(expected));
}

#[test]
fn mono_fills_all_color_bytes_with_the_srgb_encoded_value() {
    let bytes = mono_row(&[0.0, 0.5, 1.0]).display_rgba8(None).unwrap();
    assert_eq!(bytes.len(), 12);
    assert_eq!(bytes[0..4], [0, 0, 0, 255]);
    // sRGB(0.5 linear) = 0.7354 -> 188 (187.5 before rounding)
    assert!((i32::from(bytes[4]) - 188).abs() <= 1);
    assert!(bytes[4] == bytes[5] && bytes[5] == bytes[6]);
    assert_eq!(bytes[8..12], [255, 255, 255, 255]);
}

#[test]
fn rgb_keeps_the_channels_apart() {
    // Planar: all red, then all green, then all blue; one pixel.
    let bytes = image(1, 1, 3, &[1.0, 0.0, 0.5])
        .display_rgba8(None)
        .unwrap();
    assert_eq!(bytes[0], 255);
    assert_eq!(bytes[1], 0);
    assert!((i32::from(bytes[2]) - 188).abs() <= 1);
    assert_eq!(bytes[3], 255);
}

#[test]
fn values_outside_the_range_and_nan_are_clamped() {
    let bytes = mono_row(&[-2.0, 7.0, f32::NAN])
        .display_rgba8(None)
        .unwrap();
    assert_eq!(bytes[0], 0);
    assert_eq!(bytes[4], 255);
    assert_eq!(bytes[8], 0);
}

#[test]
fn a_stretch_is_applied_before_encoding() {
    // Shadows at 0.2, highlights at 1, midtones 0.5 (a straight line): 0.2 -> 0, 0.6 -> 0.5 linear -> 188.
    let stretch = DisplayStretch {
        channels: vec![channel(0.2, 0.5)],
    };
    let bytes = mono_row(&[0.2, 0.6]).display_rgba8(Some(&stretch)).unwrap();
    assert_eq!(bytes[0], 0);
    assert!((i32::from(bytes[4]) - 188).abs() <= 1);
}
