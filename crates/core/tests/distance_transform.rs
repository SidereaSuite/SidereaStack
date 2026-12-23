//! Port of `DistanceTransformTests` (DistanceTransformTests.swift).

use stack_core::DistanceTransform;

/// A `size` x `size` image, all valid, except for the pixels `invalid` says are not.
fn distances(size: usize, cap: f32, invalid: impl Fn(usize, usize) -> bool) -> Vec<f32> {
    let mut valid = vec![true; size * size];
    for y in 0..size {
        for x in 0..size {
            if invalid(x, y) {
                valid[y * size + x] = false;
            }
        }
    }
    DistanceTransform::edge_distance(&valid, size, size, cap).unwrap()
}

#[test]
fn square_with_an_invalid_ring_has_its_center_four_pixels_from_the_ring() {
    // 9 x 9 with the outermost pixels invalid: a 7 x 7 valid square whose center (4, 4) is 4 pixels from the ring.
    let result = distances(9, 1000.0, |x, y| x == 0 || y == 0 || x == 8 || y == 8);
    assert!((result[4 * 9 + 4] - 4.0).abs() <= 4.0 * 0.08);
    // Along the row towards the ring the distance falls 3, 2, 1.
    assert!((result[4 * 9 + 3] - 3.0).abs() <= 3.0 * 0.08);
    assert!((result[4 * 9 + 2] - 2.0).abs() <= 2.0 * 0.08);
    assert!((result[4 * 9 + 1] - 1.0).abs() <= 0.08);
    assert_eq!(result[4 * 9], 0.0);
}

#[test]
fn the_image_border_counts_as_invalid() {
    // Nothing invalid: the nearest "invalid" is outside the image, one pixel past the edge.
    let result = distances(9, 1000.0, |_, _| false);
    assert!((result[4] - 1.0).abs() <= 0.08); // top edge
    assert!((result[4 * 9 + 8] - 1.0).abs() <= 0.08); // right edge
    assert!((result[4 * 9 + 4] - 5.0).abs() <= 5.0 * 0.08); // center
}

#[test]
fn invalid_pixels_get_zero() {
    let result = distances(9, 1000.0, |x, y| x == 3 && y == 5);
    assert_eq!(result[5 * 9 + 3], 0.0);
    assert_eq!(result.iter().filter(|&&v| v == 0.0).count(), 1);
}

#[test]
fn the_cap_limits_the_distance() {
    let result = distances(21, 5.0, |_, _| false);
    assert_eq!(result.iter().copied().fold(f32::MIN, f32::max), 5.0);
    assert_eq!(result[10 * 21 + 10], 5.0);
    // Below the cap the values are untouched.
    assert!((result[10 * 21 + 2] - 3.0).abs() <= 3.0 * 0.08);
}

#[test]
fn distance_from_a_single_invalid_pixel_is_within_chamfer_tolerance_in_every_direction() {
    // Invalid pixel in the middle: the forward pass reaches pixels below and right of it, the backward pass those above and
    // left.
    let (size, center) = (41_usize, 20_i64);
    let result = distances(size, 1000.0, |x, y| {
        x as i64 == center && y as i64 == center
    });
    let mut checked = 0;
    for y in 0..size {
        for x in 0..size {
            if x as i64 == center && y as i64 == center {
                continue;
            }
            let euclidean =
                ((x as f32 - center as f32).powi(2) + (y as f32 - center as f32).powi(2)).sqrt();
            // Only where the invalid pixel, not the image border, is the nearest invalid thing.
            let border = (x + 1).min(y + 1).min(size - x).min(size - y) as f32;
            if euclidean * 1.15 >= border {
                continue;
            }
            assert!(
                (result[y * size + x] - euclidean).abs() <= euclidean * 0.08,
                "pixel ({x}, {y})"
            );
            checked += 1;
        }
    }
    assert!(checked > 300);
}

#[test]
fn a_plane_that_does_not_match_its_size_is_an_error() {
    assert!(DistanceTransform::edge_distance(&[true; 5], 2, 2, 1.0).is_err());
    assert!(DistanceTransform::edge_distance(&[], 0, 2, 1.0).is_err());
}
