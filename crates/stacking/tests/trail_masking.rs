//! Port of the masking and `coincides` tests of `TrailDetectionTests.swift`.

use stack_core::ImageBuffer;
use stack_stacking::trail_detection::{Trail, TrailSegment, masked_by_trails};

fn segment(x0: f64, y0: f64, x1: f64, y1: f64) -> TrailSegment {
    TrailSegment { x0, y0, x1, y1 }
}

fn nan_count(image: &ImageBuffer) -> usize {
    image.pixels().iter().filter(|value| value.is_nan()).count()
}

#[test]
fn the_mask_is_a_strip_of_one_point_five_times_the_width_plus_two_along_the_segments() {
    let trail = Trail {
        theta: std::f64::consts::FRAC_PI_2,
        rho: 100.0,
        segments: vec![segment(50.0, 100.0, 250.0, 100.0)],
        width: 4.0,
    };
    let image = ImageBuffer::filled(300, 200, 1, 0.5).unwrap();
    let (masked, pixels) = masked_by_trails(&image, &[trail]);

    // 1.5 * 4 + 2 = 8 px across, so the pixel rows within 4 of the line (9 of them); padded by 4 px at both ends: x from 46 to 254.
    let blanked: Vec<(usize, usize)> = masked
        .pixels()
        .iter()
        .enumerate()
        .filter(|(_, value)| value.is_nan())
        .map(|(index, _)| (index % 300, index / 300))
        .collect();
    assert_eq!(pixels, blanked.len());
    assert!(
        blanked.len().abs_diff(9 * 209) <= 20,
        "blanked {}",
        blanked.len()
    );
    assert!(
        blanked
            .iter()
            .all(|&(x, y)| (y as f64 - 100.0).abs() <= 4.0 && (46..=254).contains(&x))
    );
    let at = |x: usize, y: usize| masked.pixels()[y * 300 + x].is_nan();
    assert!(at(150, 96) && !at(150, 94));
    assert!(at(150, 104) && !at(150, 106));
    assert!(at(48, 100) && !at(44, 100));
    assert!(at(252, 100) && !at(256, 100));
}

#[test]
fn masking_keeps_what_was_nan_and_counts_only_new_pixels() {
    let trail = Trail {
        theta: 0.0,
        rho: 60.0,
        segments: vec![segment(60.0, 20.0, 60.0, 80.0)],
        width: 2.0,
    };
    let mut image = ImageBuffer::filled(120, 100, 1, 0.5).unwrap();
    for y in 30..50 {
        image.pixels_mut()[y * 120 + 60] = f32::NAN;
    }
    let already_blank = nan_count(&image);
    let (masked, pixels) = masked_by_trails(&image, std::slice::from_ref(&trail));

    assert_eq!(nan_count(&masked) - already_blank, pixels);
    assert!(pixels > 0);
    let (unchanged, none) = masked_by_trails(&image, &[]);
    assert_eq!(none, 0);
    assert_eq!(unchanged.pixels().len(), image.pixels().len());
    assert!(
        unchanged
            .pixels()
            .iter()
            .zip(image.pixels())
            .all(|(a, b)| a.to_bits() == b.to_bits())
    );
}

#[test]
fn two_trails_of_one_frame_are_both_masked_and_counted_once() {
    let a = Trail {
        theta: std::f64::consts::FRAC_PI_2,
        rho: 50.0,
        segments: vec![segment(10.0, 50.0, 190.0, 50.0)],
        width: 3.0,
    };
    let b = Trail {
        theta: 0.0,
        rho: 100.0,
        segments: vec![segment(100.0, 10.0, 100.0, 90.0)],
        width: 3.0,
    };
    let image = ImageBuffer::filled(200, 100, 1, 0.5).unwrap();
    let (masked, pixels) = masked_by_trails(&image, &[a.clone(), b.clone()]);
    assert_eq!(nan_count(&masked), pixels);
    assert!(masked.pixels()[50 * 200 + 40].is_nan() && masked.pixels()[20 * 200 + 100].is_nan());
    // The crossing is blanked once, not twice.
    let alone = masked_by_trails(&image, &[a]).1 + masked_by_trails(&image, &[b]).1;
    assert!(pixels < alone);
}

#[test]
fn a_line_seen_again_in_the_next_frame_coincides_and_another_does_not() {
    /// The trail on the line (theta, rho), lit from position `low` to `high` along it.
    fn trail(theta: f64, rho: f64, low: f64, high: f64) -> Trail {
        let point = |s: f64| {
            (
                rho * theta.cos() - s * theta.sin(),
                rho * theta.sin() + s * theta.cos(),
            )
        };
        let (a, b) = (point(low), point(high));
        Trail {
            theta,
            rho,
            segments: vec![segment(a.0, a.1, b.0, b.1)],
            width: 3.0,
        }
    }
    let first = trail(1.0, 80.0, -100.0, 100.0);
    // The same line half a pixel off, one ten pixels to the side and one lit somewhere else along the same line.
    assert!(first.coincides(&trail(1.0, 80.5, -100.0, 100.0), 3.0));
    assert!(!first.coincides(&trail(1.0, 90.0, -100.0, 100.0), 3.0));
    assert!(!first.coincides(&trail(1.0, 80.0, 300.0, 400.0), 3.0));
    // Half of it lit again counts, a fifth does not.
    assert!(first.coincides(&trail(1.0, 80.0, 0.0, 100.0), 3.0));
    assert!(!first.coincides(&trail(1.0, 80.0, 60.0, 100.0), 3.0));
}
