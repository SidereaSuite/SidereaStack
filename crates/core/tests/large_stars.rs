//! Port of `LargeStarDetectionTests` (StarDetectionTests.swift).

use stack_core::{ImageBuffer, StarDetector, StarMask};

const WIDTH: usize = 240;
const HEIGHT: usize = 200;

fn image(amplitude: f32, sigma: f64, clip: f32) -> ImageBuffer {
    let mut image = ImageBuffer::filled(WIDTH, HEIGHT, 1, 0.0).unwrap();
    let mut state: u64 = 0x2545F4914F6CDD1D;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = ((state >> 40) as f32 / (1 << 24) as f32 - 0.5) * 0.01;
            let (dx, dy) = (x as f64 - 120.3, y as f64 - 100.4);
            let profile = (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() as f32;
            image.pixels_mut()[y * WIDTH + x] = (0.1 + noise + amplitude * profile).min(clip);
        }
    }
    image
}

fn with_large(detector_on: bool) -> StarDetector {
    StarDetector {
        include_large_stars: detector_on,
        ..StarDetector::default()
    }
}

#[test]
fn a_saturated_halo_star_is_only_found_on_request() {
    let saturated = image(5.0, 7.0, 1.0);
    assert!(with_large(false).detect(&saturated).is_empty());
    let stars = with_large(true).detect(&saturated);
    assert_eq!(stars.len(), 1);
    let star = stars[0];
    assert!(star.is_large);
    assert!((star.x - 120.3).abs() < 0.5 && (star.y - 100.4).abs() < 0.5);
    // The disc of the mask has the area of the group the star was found in: far larger than a normal star's.
    assert!(StarMask::FWHM_MULTIPLE * f64::from(star.fwhm) > 15.0);
}

#[test]
fn the_option_does_not_change_what_ordinary_stars_look_like() {
    let ordinary = image(0.5, 2.0, f32::INFINITY);
    let off = with_large(false).detect(&ordinary);
    let on = with_large(true).detect(&ordinary);
    assert_eq!(off.len(), 1);
    assert!(!off[0].is_large);
    assert_eq!(off, on);
}

#[test]
fn a_big_group_that_is_not_saturated_is_not_a_star() {
    // A wide unsaturated blob: nebulosity, which stays out even with large stars on.
    let blob = image(0.5, 30.0, f32::INFINITY);
    assert!(with_large(true).detect(&blob).is_empty());
}
