//! Port of `StarMaskTests` (StarMaskTests.swift).

use stack_core::{Star, StarMask};

const WIDTH: usize = 80;
const HEIGHT: usize = 60;

fn star(x: f64, y: f64, fwhm: f32) -> Star {
    Star {
        x,
        y,
        flux: 1.0,
        peak: 1.0,
        fwhm,
        elongation: 1.0,
        snr: 0.0,
        angle: 0.0,
        is_large: false,
    }
}

fn make(stars: &[Star], growth: f64) -> Vec<f32> {
    StarMask::make(stars, WIDTH, HEIGHT, growth, StarMask::DEFAULT_SOFTNESS).unwrap()
}

#[test]
fn without_stars_the_mask_is_empty() {
    let mask = make(&[], 3.0);
    assert_eq!(mask.len(), WIDTH * HEIGHT);
    assert!(mask.iter().all(|&v| v == 0.0));
}

#[test]
fn is_one_on_the_star_and_zero_far_away() {
    let mask = make(&[star(30.0, 30.0, 4.0)], 2.0);
    assert_eq!(mask[30 * WIDTH + 30], 1.0);
    assert_eq!(mask[30 * WIDTH + 70], 0.0);
    assert_eq!(mask[5 * WIDTH + 5], 0.0);
    assert!(mask.iter().all(|&v| (0.0..=1.0).contains(&v)));
}

#[test]
fn falls_off_smoothly_across_the_rim() {
    // Radius 1.5 * 4 + 2 = 8 px; the rim is at x = 38. The feathered mask passes 0.5 there and never jumps by more than half.
    let mask = make(&[star(30.0, 30.0, 4.0)], 2.0);
    let rim = mask[30 * WIDTH + 38];
    assert!(rim > 0.3 && rim < 0.7);
    let mut largest_step = 0.0_f32;
    for x in 30..60 {
        largest_step = largest_step.max((mask[30 * WIDTH + x] - mask[30 * WIDTH + x + 1]).abs());
    }
    assert!(largest_step < 0.35);
}

#[test]
fn a_larger_growth_covers_more() {
    let small = make(&[star(30.0, 30.0, 4.0)], 0.0);
    let large = make(&[star(30.0, 30.0, 4.0)], 6.0);
    assert!(large.iter().sum::<f32>() > small.iter().sum::<f32>());
}

#[test]
fn a_star_at_the_border_is_clipped_not_wrapped() {
    let mask = make(&[star(0.0, 0.0, 4.0)], 2.0);
    assert!(mask[0] > 0.9);
    assert_eq!(mask[(HEIGHT - 1) * WIDTH + WIDTH - 1], 0.0);
    assert_eq!(mask[(HEIGHT - 1) * WIDTH], 0.0);
    assert_eq!(mask[WIDTH - 1], 0.0);
}

#[test]
fn a_softness_of_zero_leaves_the_hard_edge() {
    let mask = StarMask::make(&[star(30.0, 30.0, 4.0)], WIDTH, HEIGHT, 2.0, 0.0).unwrap();
    assert!(mask.iter().all(|&v| v == 0.0 || v == 1.0));
}

#[test]
fn a_star_at_the_far_corner_is_clipped_too() {
    let mask = make(&[star(79.0, 59.0, 4.0)], 2.0);
    assert!(mask[(HEIGHT - 1) * WIDTH + WIDTH - 1] > 0.9);
    assert_eq!(mask[0], 0.0);
}
