//! Port of `StarletTransformTests` (StarletTests.swift).

use stack_core::{ImageBuffer, ImageError, StarletTransform};

/// A deterministic, structureless plane (no random generator involved).
fn test_plane(width: usize, height: usize) -> Vec<f32> {
    (0..width * height)
        .map(|index| ((index as f64 * 12.9898).sin() * 0.5 + 0.5) as f32)
        .collect()
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .fold(0.0_f32, |m, (x, y)| m.max((x - y).abs()))
}

#[test]
fn reconstructs_exactly_for_every_layer_count() {
    let plane = test_plane(37, 23);
    for layers in 1..=6 {
        let transform = StarletTransform::new(&plane, 37, 23, layers).unwrap();
        assert_eq!(transform.details.len(), layers);
        assert!(
            largest_difference(&transform.reconstructed(), &plane) < 1e-5,
            "layers {layers}"
        );
    }
}

#[test]
fn reconstructs_images_smaller_than_the_kernel() {
    for (width, height) in [(1, 1), (2, 1), (1, 5), (3, 2)] {
        let plane = test_plane(width, height);
        let transform = StarletTransform::new(&plane, width, height, 6).unwrap();
        assert!(
            largest_difference(&transform.reconstructed(), &plane) < 1e-5,
            "size {width}x{height}"
        );
    }
}

#[test]
fn a_flat_plane_has_no_detail() {
    let plane = vec![0.37_f32; 20 * 14];
    let transform = StarletTransform::new(&plane, 20, 14, 5).unwrap();
    for layer in &transform.details {
        assert!(layer.iter().all(|v| v.abs() < 1e-6));
    }
    assert!(transform.residual.iter().all(|v| (v - 0.37).abs() < 1e-6));
}

#[test]
fn noise_ratios_match_the_impulse_response() {
    // For white noise of sigma = 1 the std of layer j is the root of the summed squares of that layer's filter, which is the
    // layer's response to a single unit pixel (far enough from the border to feel no mirroring).
    let size = 301;
    let mut plane = vec![0.0_f32; size * size];
    plane[150 * size + 150] = 1.0;
    let transform = StarletTransform::new(&plane, size, size, 6).unwrap();
    for (layer, details) in transform.details.iter().enumerate() {
        let squares: f64 = details.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
        let sum: f64 = details.iter().map(|&v| f64::from(v)).sum();
        let ratio = squares.sqrt();
        let expected = f64::from(StarletTransform::NOISE_RATIOS[layer]);
        assert!(
            (ratio - expected).abs() / expected < 0.002,
            "layer {}: {ratio} vs {expected}",
            layer + 1
        );
        // Every detail layer is a difference of two normalized smoothings, so it carries no net flux.
        assert!(sum.abs() < 1e-4, "layer {} sum {sum}", layer + 1);
    }
}

#[test]
fn an_image_buffer_exposes_the_transform_of_one_channel() {
    let mut image = ImageBuffer::filled(9, 7, 3, 0.0).unwrap();
    let plane = test_plane(9, 7);
    image.pixels_mut()[63..126].copy_from_slice(&plane);
    let from_image = image.starlet_transform(1, 3).unwrap();
    assert_eq!(from_image, StarletTransform::new(&plane, 9, 7, 3).unwrap());
}

#[test]
fn refuses_no_layers_and_a_plane_of_the_wrong_size() {
    assert_eq!(
        StarletTransform::new(&[0.0; 4], 2, 2, 0),
        Err(ImageError::ZeroParameter("layers"))
    );
    assert!(matches!(
        StarletTransform::new(&[0.0; 3], 2, 2, 1),
        Err(ImageError::SizeMismatch { .. })
    ));
}
