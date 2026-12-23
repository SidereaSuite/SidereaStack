//! Port of `GaussianBlurTests` (GaussianBlurTests.swift).

mod common;

use stack_core::{FrameType, GaussianBlur, ImageBuffer, ImageError, ImageMetadata};

/// A deterministic, structureless plane in 0...1.
fn test_plane(width: usize, height: usize) -> Vec<f32> {
    (0..width * height)
        .map(|index| ((index as f64 * 12.9898).sin() * 0.5 + 0.5) as f32)
        .collect()
}

/// Index `i` reflected into `0..count` without repeating the edge pixel, by plain folding.
fn reflected(i: i64, count: usize) -> usize {
    if count == 1 {
        return 0;
    }
    let mut index = i;
    while index < 0 || index >= count as i64 {
        if index < 0 {
            index = -index;
        }
        if index >= count as i64 {
            index = 2 * (count as i64 - 1) - index;
        }
    }
    index as usize
}

/// The blur written the slow, obvious way in f64: a full 2D sum over the window, mirrored borders, NaN left out.
fn reference(plane: &[f32], width: usize, height: usize, sigma: f64) -> Vec<f32> {
    let radius = (3.0 * sigma).ceil() as i64;
    let mut result = vec![0.0_f32; plane.len()];
    for y in 0..height {
        for x in 0..width {
            if plane[y * width + x].is_nan() {
                result[y * width + x] = f32::NAN;
                continue;
            }
            let (mut sum, mut weights) = (0.0_f64, 0.0_f64);
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let value = plane[reflected(y as i64 + dy, height) * width
                        + reflected(x as i64 + dx, width)];
                    if value.is_nan() {
                        continue;
                    }
                    let weight = (-((dx * dx + dy * dy) as f64) / (2.0 * sigma * sigma)).exp();
                    sum += weight * f64::from(value);
                    weights += weight;
                }
            }
            result[y * width + x] = (sum / weights) as f32;
        }
    }
    result
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    let mut largest = 0.0_f32;
    for (&x, &y) in a.iter().zip(b) {
        if x.is_nan() != y.is_nan() {
            return f32::INFINITY;
        }
        if x.is_nan() {
            continue;
        }
        largest = largest.max((x - y).abs());
    }
    largest
}

fn blurred(plane: &[f32], width: usize, height: usize, sigma: f64) -> Vec<f32> {
    GaussianBlur::blurred(plane, width, height, sigma).unwrap()
}

#[test]
fn kernel_is_normalized_symmetric_and_three_sigma_wide() {
    for sigma in [0.3, 1.0, 1.5, 4.2, 20.0] {
        let kernel = GaussianBlur::kernel(sigma);
        let radius = (3.0_f64 * sigma).ceil() as usize;
        assert_eq!(kernel.len(), 2 * radius + 1, "sigma {sigma}");
        let sum: f64 = kernel.iter().map(|&value| f64::from(value)).sum();
        assert!((sum - 1.0).abs() < 1e-6, "sigma {sigma}");
        for offset in 0..=radius {
            assert_eq!(kernel[radius - offset], kernel[radius + offset]);
        }
        assert_eq!(
            kernel[radius],
            kernel.iter().copied().fold(f32::MIN, f32::max)
        );
    }
}

#[test]
fn kernel_follows_the_gaussian_shape() {
    let sigma = 2.0;
    let kernel = GaussianBlur::kernel(sigma);
    let radius = kernel.len() / 2;
    // The ratio of two taps is independent of the normalization.
    for offset in 1..=radius {
        let expected = (-((offset * offset) as f64) / (2.0 * sigma * sigma)).exp();
        let actual = f64::from(kernel[radius + offset]) / f64::from(kernel[radius]);
        assert!((actual - expected).abs() < 1e-5, "offset {offset}");
    }
}

#[test]
fn a_blurred_impulse_is_the_gaussian_profile() {
    let size = 61;
    let sigma = 2.0;
    let mut plane = vec![0.0_f32; size * size];
    plane[30 * size + 30] = 1.0;
    let result = blurred(&plane, size, size, sigma);
    let kernel = GaussianBlur::kernel(sigma);
    let radius = (kernel.len() / 2) as i64;
    let mut total = 0.0_f64;
    for y in 0..size {
        for x in 0..size {
            let value = result[y * size + x];
            total += f64::from(value);
            let (dx, dy) = (x as i64 - 30, y as i64 - 30);
            let expected = if dx.abs() <= radius && dy.abs() <= radius {
                kernel[(radius + dx) as usize] * kernel[(radius + dy) as usize]
            } else {
                0.0
            };
            assert!((value - expected).abs() < 1e-6, "x {x} y {y}");
        }
    }
    assert!((total - 1.0).abs() < 1e-5);
    // And it is close to the continuous Gaussian 1 / (2 pi sigma^2) * exp(-r^2 / 2 sigma^2).
    let peak = 1.0 / (2.0 * std::f64::consts::PI * sigma * sigma);
    assert!((f64::from(result[30 * size + 30]) / peak - 1.0).abs() < 0.03);
}

#[test]
fn a_constant_plane_stays_constant_including_the_edges() {
    for (width, height) in [(40, 25), (1, 1), (2, 7), (3, 3)] {
        let plane = vec![0.37_f32; width * height];
        for sigma in [0.3, 1.5, 6.0] {
            let result = blurred(&plane, width, height, sigma);
            assert!(
                largest_difference(&result, &plane) < 1e-6,
                "size {width}x{height} sigma {sigma}"
            );
        }
    }
}

#[test]
fn matches_the_direct_sum_with_mirrored_borders() {
    // Sizes include planes smaller than the kernel, where the mirror folds more than once.
    for (width, height) in [(17, 11), (5, 4), (2, 3), (1, 6), (6, 1)] {
        let plane = test_plane(width, height);
        for sigma in [0.5, 1.5, 3.0] {
            let result = blurred(&plane, width, height, sigma);
            let expected = reference(&plane, width, height, sigma);
            assert!(
                largest_difference(&result, &expected) < 1e-5,
                "size {width}x{height} sigma {sigma}"
            );
        }
    }
}

#[test]
fn preserves_the_mean_of_an_image_with_mirrored_edges() {
    // The mirror (no repeated edge pixel) is symmetric, so a smooth ramp keeps its mean.
    let (width, height) = (30, 20);
    let mut plane = vec![0.0_f32; width * height];
    for y in 0..height {
        for x in 0..width {
            plane[y * width + x] = x as f32 / 29.0;
        }
    }
    let result = blurred(&plane, width, height, 2.0);
    let before: f64 = plane.iter().map(|&v| f64::from(v)).sum();
    let after: f64 = result.iter().map(|&v| f64::from(v)).sum();
    assert!((before - after).abs() / (plane.len() as f64) < 1e-3);
}

#[test]
fn nan_pixels_stay_nan_and_are_left_out_of_their_neighbours() {
    let (width, height) = (15, 15);
    let mut plane = vec![0.5_f32; width * height];
    plane[7 * width + 7] = f32::NAN;
    plane[0] = f32::NAN;
    plane[3 * width + 4] = f32::NAN;
    let result = blurred(&plane, width, height, 2.0);
    for index in 0..plane.len() {
        if plane[index].is_nan() {
            assert!(result[index].is_nan(), "index {index}");
        } else {
            // A constant plane with holes stays constant: the weights are renormalized, not zero-filled.
            assert!((result[index] - 0.5).abs() < 1e-5, "index {index}");
        }
    }
}

#[test]
fn nan_handling_matches_the_direct_sum() {
    let (width, height) = (19, 13);
    let mut plane = test_plane(width, height);
    for index in (5..plane.len()).step_by(17) {
        plane[index] = f32::NAN;
    }
    for x in 4..9 {
        plane[6 * width + x] = f32::NAN;
    }
    for sigma in [0.5, 1.5, 3.0] {
        let result = blurred(&plane, width, height, sigma);
        let expected = reference(&plane, width, height, sigma);
        assert!(
            largest_difference(&result, &expected) < 1e-5,
            "sigma {sigma}"
        );
    }
}

#[test]
fn a_plane_without_data_stays_without_data() {
    let plane = vec![f32::NAN; 9 * 6];
    assert!(blurred(&plane, 9, 6, 1.5).iter().all(|v| v.is_nan()));
}

#[test]
fn a_tiny_sigma_is_the_identity() {
    let plane = test_plane(20, 12);
    for sigma in [0.01, 0.1] {
        let result = blurred(&plane, 20, 12, sigma);
        assert!(largest_difference(&result, &plane) < 1e-6, "sigma {sigma}");
    }
    // Zero and negative widths blur nothing.
    assert_eq!(blurred(&plane, 20, 12, 0.0), plane);
    assert_eq!(blurred(&plane, 20, 12, -1.0), plane);
}

#[test]
fn blurring_reduces_the_contrast_of_an_edge() {
    let (width, height) = (40, 8);
    let mut plane = vec![0.0_f32; width * height];
    for y in 0..height {
        for x in 20..width {
            plane[y * width + x] = 1.0;
        }
    }
    let result = blurred(&plane, width, height, 2.0);
    assert!(result[3 * width + 19] > 0.2 && result[3 * width + 19] < 0.5);
    assert!(result[3 * width + 20] > 0.5 && result[3 * width + 20] < 0.8);
    assert!(result[3 * width + 2].abs() < 1e-3);
    assert!((result[3 * width + 37] - 1.0).abs() < 1e-3);
}

#[test]
fn blurs_every_channel_of_an_image_on_its_own_and_keeps_the_metadata() {
    let mut metadata = ImageMetadata {
        exposure_time: Some(30.0),
        frame_type: Some(FrameType::Light),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("OBJECT".to_string(), "'M 31'".to_string());
    let mut image = ImageBuffer::filled(12, 10, 3, 0.0)
        .unwrap()
        .with_metadata(metadata.clone());
    // An impulse in the red channel only, and one in blue.
    image.pixels_mut()[5 * 12 + 6] = 1.0;
    image.pixels_mut()[2 * 120 + 2 * 12 + 3] = 0.5;
    let result = image.gaussian_blurred(1.0);
    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (12, 10, 3)
    );
    assert_eq!(result.metadata, metadata);
    for channel in 0..3 {
        let plane = image.channel(channel).unwrap();
        let expected = blurred(plane, 12, 10, 1.0);
        assert_eq!(
            largest_difference(result.channel(channel).unwrap(), &expected),
            0.0
        );
    }
    // The green channel had no signal and gets none from the others.
    assert!(result.channel(1).unwrap().iter().all(|&v| v == 0.0));
}

#[test]
fn matches_the_direct_sum_around_the_width_of_a_register_block() {
    // The blur works on blocks of 16 columns and finishes the rest of a row one by one: widths on both sides of the block,
    // and a few blocks plus a rest, in both directions (the vertical pass blocks the width, the horizontal one the same).
    for (width, height) in [
        (15, 20),
        (16, 20),
        (17, 20),
        (31, 9),
        (32, 9),
        (33, 9),
        (50, 40),
        (20, 33),
    ] {
        let plane = test_plane(width, height);
        for sigma in [0.7, 2.0] {
            let result = blurred(&plane, width, height, sigma);
            let expected = reference(&plane, width, height, sigma);
            assert!(
                largest_difference(&result, &expected) < 1e-5,
                "size {width}x{height} sigma {sigma}"
            );
        }
    }
}

#[test]
fn an_image_with_gaps_in_one_channel_blurs_each_channel_like_a_plane() {
    // Channels with and without NaN take different paths and share the buffer of the horizontal pass.
    let (width, height) = (37, 21);
    let mut image = ImageBuffer::filled(width, height, 3, 0.0).unwrap();
    for (index, value) in image.pixels_mut().iter_mut().enumerate() {
        *value = ((index as f64 * 3.7).sin() * 0.5 + 0.5) as f32;
    }
    image.pixels_mut()[width * height + 5 * width + 9] = f32::NAN;
    let result = image.gaussian_blurred(1.5);
    for channel in 0..3 {
        let expected = blurred(image.channel(channel).unwrap(), width, height, 1.5);
        assert_eq!(
            largest_difference(result.channel(channel).unwrap(), &expected),
            0.0,
            "channel {channel}"
        );
    }
}

#[test]
fn refuses_a_plane_that_does_not_match_its_dimensions() {
    assert_eq!(
        GaussianBlur::blurred(&[0.0; 5], 2, 3, 1.0),
        Err(ImageError::SizeMismatch {
            expected: 6,
            actual: 5
        })
    );
    assert!(matches!(
        GaussianBlur::blurred(&[], 0, 3, 1.0),
        Err(ImageError::EmptyImage { .. })
    ));
}
