//! Port of `MaskOverlayTests` and `StepMaskOverlayTests` (MaskOverlayTests.swift).

mod common;

use stack_core::{ImageBuffer, MaskOverlay, MaskTint, StepMask, StepMaskKind};

const TINT: MaskTint = MaskTint {
    red: 1.0,
    green: 0.5,
    blue: 0.0,
    opacity: 0.5,
};

fn overlay(mask: &[f32], tint: MaskTint) -> MaskOverlay {
    MaskOverlay::new(mask, mask.len(), 1, tint).unwrap()
}

fn pixel(overlay: &MaskOverlay, index: usize) -> Vec<u8> {
    overlay.rgba()[index * 4..index * 4 + 4].to_vec()
}

#[test]
fn where_the_mask_is_one_the_pixel_is_left_clear() {
    assert_eq!(pixel(&overlay(&[1.0], TINT), 0), [0, 0, 0, 0]);
}

#[test]
fn where_the_mask_is_zero_the_pixel_carries_the_full_tint_premultiplied() {
    // alpha 0.5 -> 128 (127.5 rounds up); the colour is multiplied by it: 1 -> 128, 0.5 -> 64, 0 -> 0.
    assert_eq!(pixel(&overlay(&[0.0], TINT), 0), [128, 64, 0, 128]);
}

#[test]
fn a_ramp_gives_a_gradation_of_the_tint() {
    let result = overlay(&[0.75, 0.5, 0.25], TINT);
    // The protected amount is 1 - mask: 0.25, 0.5, 0.75 of the opacity 0.5.
    assert_eq!(result.rgba()[3], 32);
    assert_eq!(result.rgba()[7], 64);
    assert_eq!(result.rgba()[11], 96);
    // Premultiplied: the red channel (tint 1) equals the alpha, green (tint 0.5) is half of it.
    assert_eq!(result.rgba()[8], 96);
    assert_eq!(result.rgba()[9], 48);
}

#[test]
fn the_tint_shows_what_the_mask_protects_not_what_it_takes() {
    let (more, less) = (
        overlay(&[0.2], TINT).rgba()[3],
        overlay(&[0.8], TINT).rgba()[3],
    );
    assert!(more > less);
}

#[test]
fn a_nan_mask_value_counts_as_protected() {
    assert_eq!(
        pixel(&overlay(&[f32::NAN], TINT), 0),
        pixel(&overlay(&[0.0], TINT), 0)
    );
}

#[test]
fn values_outside_zero_to_one_are_clamped() {
    let zero = pixel(&overlay(&[0.0], TINT), 0);
    assert_eq!(pixel(&overlay(&[-0.5], TINT), 0), zero);
    assert_eq!(pixel(&overlay(&[1.5], TINT), 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&overlay(&[f32::INFINITY], TINT), 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&overlay(&[f32::NEG_INFINITY], TINT), 0), zero);
}

#[test]
fn the_opacity_scales_the_alpha() {
    let tint = |opacity| MaskTint {
        red: 1.0,
        green: 1.0,
        blue: 1.0,
        opacity,
    };
    assert_eq!(pixel(&overlay(&[0.0], tint(1.0)), 0), [255, 255, 255, 255]);
    assert_eq!(pixel(&overlay(&[0.0], tint(0.5)), 0), [128, 128, 128, 128]);
    assert_eq!(pixel(&overlay(&[0.0], tint(0.0)), 0), [0, 0, 0, 0]);
}

#[test]
fn a_tint_outside_its_range_is_brought_back() {
    let wild = MaskTint {
        red: 3.0,
        green: -1.0,
        blue: f32::NAN,
        opacity: 7.0,
    };
    assert_eq!(pixel(&overlay(&[0.0], wild), 0), [255, 0, 0, 255]);
}

#[test]
fn the_layout_is_row_by_row_four_bytes_a_pixel() {
    let result = MaskOverlay::new(&[1.0, 0.0, 0.0, 1.0], 2, 2, TINT).unwrap();
    assert_eq!((result.width(), result.height()), (2, 2));
    assert_eq!(result.rgba().len(), 16);
    assert_eq!(pixel(&result, 0), [0, 0, 0, 0]);
    assert_eq!(pixel(&result, 1)[3], 128);
    assert_eq!(pixel(&result, 2)[3], 128);
    assert_eq!(pixel(&result, 3), [0, 0, 0, 0]);
}

#[test]
fn a_mask_that_does_not_cover_the_image_is_an_error() {
    assert!(MaskOverlay::new(&[0.0; 3], 2, 2, TINT).is_err());
    assert!(MaskOverlay::new(&[], 0, 1, TINT).is_err());
}

// MARK: StepMaskOverlayTests

const WIDTH: usize = 120;
const HEIGHT: usize = 80;
const RED: MaskTint = MaskTint {
    red: 1.0,
    green: 0.0,
    blue: 0.0,
    opacity: 1.0,
};

/// A sky of 0.1 with seeded noise and one Gaussian star at (40, 40).
fn scene() -> ImageBuffer {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut pixels = vec![0.0_f32; WIDTH * HEIGHT];
    for value in &mut pixels {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *value = 0.1 + ((state >> 40) as f32 / (1 << 24) as f32 - 0.5) * 0.01;
    }
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let squared = ((x as i64 - 40).pow(2) + (y as i64 - 40).pow(2)) as f64;
            if squared <= 100.0 {
                pixels[y * WIDTH + x] += 0.5 * (-squared / 8.0).exp() as f32;
            }
        }
    }
    common::image(WIDTH, HEIGHT, 1, &pixels)
}

fn overlay_of(mask: &StepMask, image: &ImageBuffer) -> MaskOverlay {
    let plane = mask.plane_for(image).unwrap();
    MaskOverlay::new(&plane, image.width(), image.height(), RED).unwrap()
}

#[test]
fn the_star_mask_tints_the_sky_and_leaves_the_star_clear() {
    let result = overlay_of(&StepMask::of_kind(StepMaskKind::Stars), &scene());
    assert_eq!(result.rgba()[(40 * WIDTH + 40) * 4 + 3], 0);
    assert_eq!(result.rgba()[(5 * WIDTH + 100) * 4 + 3], 255);
}

#[test]
fn the_complement_tints_the_star_and_leaves_the_sky_clear() {
    let result = overlay_of(&StepMask::of_kind(StepMaskKind::OutsideStars), &scene());
    assert_eq!(result.rgba()[(40 * WIDTH + 40) * 4 + 3], 255);
    assert_eq!(result.rgba()[(5 * WIDTH + 100) * 4 + 3], 0);
}

#[test]
fn the_soft_edge_appears_as_a_gradation() {
    let mask = StepMask::new(StepMaskKind::Stars, 2.0, 1.0, None);
    let result = overlay_of(&mask, &scene());
    let alphas: Vec<u8> = (40..90)
        .map(|x| result.rgba()[(40 * WIDTH + x) * 4 + 3])
        .collect();
    // Walking away from the star the alpha rises from (nearly, a very soft edge reaches the star's middle) 0 to 255 through
    // values in between.
    assert!(alphas[0] < 8 && *alphas.last().unwrap() == 255);
    assert!(alphas.iter().any(|&a| a > 0 && a < 255));
    assert!(alphas.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn plane_from_known_stars_equals_plane_from_the_image() {
    let image = scene();
    let mask = StepMask::new(StepMaskKind::OutsideStars, 5.0, 0.3, None);
    let stars = StepMask::detect_stars(&image);
    assert!(!stars.is_empty());
    assert_eq!(mask.plane(WIDTH, HEIGHT, &stars), mask.plane_for(&image));
    assert_eq!(StepMask::none().plane(WIDTH, HEIGHT, &stars), None);
}
