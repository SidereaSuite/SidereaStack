//! Port of `StarRemovalTests` (StarRemovalTests.swift).
// Indexed pixel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

use stack_core::{ImageBuffer, Star, StarDetector, StarRemoval};

const WIDTH: usize = 220;
const HEIGHT: usize = 160;
const NOISE_SIGMA: f32 = 0.004;

#[derive(Clone, Copy)]
struct Spec {
    x: f64,
    y: f64,
    amplitude: f32,
    sigma: f64,
}

const SPECS: [Spec; 4] = [
    Spec {
        x: 40.3,
        y: 40.4,
        amplitude: 0.5,
        sigma: 2.0,
    },
    Spec {
        x: 120.6,
        y: 50.2,
        amplitude: 0.4,
        sigma: 2.4,
    },
    Spec {
        x: 70.2,
        y: 110.7,
        amplitude: 0.3,
        sigma: 2.0,
    },
    Spec {
        x: 170.5,
        y: 120.3,
        amplitude: 0.45,
        sigma: 1.8,
    },
];

/// Deterministic noise: a seeded LCG feeding Box-Muller.
struct Noise(u64);

impl Noise {
    fn new() -> Noise {
        Noise(0x2545_F491_4F6C_DD1D)
    }

    fn uniform(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    }

    fn gaussian(&mut self) -> f32 {
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        (radius * (2.0 * std::f64::consts::PI * self.uniform()).cos()) as f32
    }
}

/// The star-free sky: a gradient with a wide faint cloud, no noise.
fn truth(x: usize, y: usize, cloud: f32) -> f32 {
    let dx = x as f64 - 110.0;
    let dy = y as f64 - 80.0;
    0.1 + 0.04 * x as f32 / WIDTH as f32
        + cloud * (-(dx * dx + dy * dy) / (2.0 * 30.0 * 30.0)).exp() as f32
}

fn sky(x: usize, y: usize) -> f32 {
    truth(x, y, 0.05)
}

/// Sky plus noise plus Gaussian stars; channel `c` gets the stars scaled by `gains[c]`.
fn scene_with(gains: &[f32], stars: &[Spec], clip: f32, cloud: f32) -> ImageBuffer {
    let mut noise = Noise::new();
    let plane = WIDTH * HEIGHT;
    let mut pixels = vec![0.0_f32; plane * gains.len()];
    for channel in 0..gains.len() {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                pixels[channel * plane + y * WIDTH + x] =
                    truth(x, y, cloud) + NOISE_SIGMA * noise.gaussian();
            }
        }
        for star in stars {
            let reach = (6.0 * star.sigma).ceil() as i64;
            for y in (star.y as i64 - reach).max(0)..=(star.y as i64 + reach).min(HEIGHT as i64 - 1)
            {
                for x in
                    (star.x as i64 - reach).max(0)..=(star.x as i64 + reach).min(WIDTH as i64 - 1)
                {
                    let (dx, dy) = (x as f64 - star.x, y as f64 - star.y);
                    pixels[channel * plane + y as usize * WIDTH + x as usize] += gains[channel]
                        * star.amplitude
                        * (-(dx * dx + dy * dy) / (2.0 * star.sigma * star.sigma)).exp() as f32;
                }
            }
        }
        for index in 0..plane {
            pixels[channel * plane + index] = pixels[channel * plane + index].min(clip);
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, gains.len(), pixels).unwrap()
}

fn scene() -> ImageBuffer {
    scene_with(&[1.0], &SPECS, f32::INFINITY, 0.05)
}

fn detector() -> StarDetector {
    StarDetector {
        detection_sigma: 4.0,
        max_stars: 1000,
        max_elongation: 5.0,
        ..StarDetector::default()
    }
}

fn removed(image: &ImageBuffer, growth: f64, strength: f32) -> (Vec<Star>, ImageBuffer) {
    let stars = StarRemoval::removable(&detector().detect(image));
    let starless = StarRemoval::starless(image, &stars, growth, strength);
    (stars, starless)
}

fn distance_to_nearest_star(x: usize, y: usize) -> f64 {
    SPECS
        .iter()
        .map(|spec| (x as f64 - spec.x).hypot(y as f64 - spec.y))
        .fold(f64::INFINITY, f64::min)
}

fn changed_far_away(image: &ImageBuffer, starless: &ImageBuffer) -> usize {
    let mut changed = 0;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            if distance_to_nearest_star(x, y) > 20.0
                && starless.pixels()[y * WIDTH + x] != image.pixels()[y * WIDTH + x]
            {
                changed += 1;
            }
        }
    }
    changed
}

#[test]
fn removes_every_star_down_to_the_sky_behind_it() {
    let image = scene();
    let (stars, starless) = removed(&image, 3.0, 1.0);
    assert_eq!(stars.len(), SPECS.len());
    for spec in &SPECS {
        // Around the star's center the fill must match the sky that was there, within the noise.
        let mut worst = 0.0_f32;
        for dy in -3_i64..=3 {
            for dx in -3_i64..=3 {
                let x = (spec.x.round() as i64 + dx) as usize;
                let y = (spec.y.round() as i64 + dy) as usize;
                worst = worst.max((starless.pixels()[y * WIDTH + x] - sky(x, y)).abs());
            }
        }
        assert!(
            worst < 5.0 * NOISE_SIGMA,
            "star at {}, {}: worst error {worst}",
            spec.x,
            spec.y
        );
    }
}

/// `scene()` with every value `value * scale + offset`.
fn rescaled(scale: f32, offset: f32) -> ImageBuffer {
    let mut image = scene();
    for value in image.pixels_mut() {
        *value = *value * scale + offset;
    }
    image
}

fn expect_removed_down_to_the_sky(scale: f32, offset: f32, label: &str) {
    let image = rescaled(scale, offset);
    let (stars, starless) = removed(&image, 3.0, 1.0);
    assert_eq!(
        stars.len(),
        SPECS.len(),
        "{label}: found {} stars",
        stars.len()
    );
    for spec in &SPECS {
        let mut worst = 0.0_f32;
        for dy in -3_i64..=3 {
            for dx in -3_i64..=3 {
                let x = (spec.x.round() as i64 + dx) as usize;
                let y = (spec.y.round() as i64 + dy) as usize;
                worst = worst
                    .max((starless.pixels()[y * WIDTH + x] - (sky(x, y) * scale + offset)).abs());
            }
        }
        assert!(
            worst < 5.0 * NOISE_SIGMA * scale,
            "{label}, star at {}, {}: worst error {worst}",
            spec.x,
            spec.y
        );
    }
    assert_eq!(changed_far_away(&image, &starless), 0, "{label}");
}

#[test]
fn removes_the_stars_from_a_sky_shifted_below_zero() {
    // Every value 0.2 lower: the sky lies between -0.1 and 0.0, which a stretch or a background subtraction can leave behind.
    expect_removed_down_to_the_sky(1.0, -0.2, "shifted by -0.2");
    let negative = rescaled(1.0, -0.2)
        .pixels()
        .iter()
        .filter(|&&v| v < 0.0)
        .count();
    assert!(negative > WIDTH * HEIGHT / 2);
}

#[test]
fn removes_the_stars_from_an_image_whose_sky_lies_above_one() {
    // Every value eight times as large: the sky itself lies between 0.8 and 1.6, the stars far above 1, and the noise is
    // eight times larger.
    expect_removed_down_to_the_sky(8.0, 0.0, "scaled by 8");
    let above = rescaled(8.0, 0.0)
        .pixels()
        .iter()
        .filter(|&&v| v > 1.0)
        .count();
    assert!(above > WIDTH * HEIGHT / 2);
}

#[test]
fn leaves_everything_far_from_the_stars_bit_for_bit() {
    let image = scene();
    let (_, starless) = removed(&image, 3.0, 1.0);
    assert_eq!(changed_far_away(&image, &starless), 0);
}

#[test]
fn fill_keeps_the_grain_of_the_sky() {
    let image = scene();
    let (_, starless) = removed(&image, 3.0, 1.0);
    // The standard deviation of the fill around the star against the true sky must be about the sky's noise, not 0 (a smooth
    // blotch).
    let spec = SPECS[0];
    let (mut sum, mut squares, mut count) = (0.0_f64, 0.0_f64, 0.0_f64);
    for dy in -5_i64..=5 {
        for dx in -5_i64..=5 {
            if dx * dx + dy * dy > 20 {
                continue;
            }
            let x = (spec.x.round() as i64 + dx) as usize;
            let y = (spec.y.round() as i64 + dy) as usize;
            let difference = f64::from(starless.pixels()[y * WIDTH + x] - sky(x, y));
            sum += difference;
            squares += difference * difference;
            count += 1.0;
        }
    }
    let deviation = (squares / count - (sum / count) * (sum / count)).sqrt();
    assert!(
        deviation > 0.5 * f64::from(NOISE_SIGMA) && deviation < 2.0 * f64::from(NOISE_SIGMA),
        "deviation {deviation}"
    );
}

#[test]
fn stars_plus_starless_gives_the_original_and_stars_are_never_negative() {
    let image = scene();
    let (_, starless) = removed(&image, 3.0, 1.0);
    let stars = StarRemoval::stars(&image, &starless).unwrap();
    assert_eq!(stars.width(), image.width());
    assert_eq!(stars.channel_count(), image.channel_count());
    let (mut negative, mut mismatched, mut far_away_stars) = (0, 0, 0);
    for index in 0..image.pixels().len() {
        if stars.pixels()[index] < 0.0 {
            negative += 1;
        }
        let (x, y) = (index % WIDTH, index / WIDTH);
        // Wherever the clamp did not act the sum is the original (to a float rounding).
        if image.pixels()[index] >= starless.pixels()[index]
            && (starless.pixels()[index] + stars.pixels()[index] - image.pixels()[index]).abs()
                > 1e-6
        {
            mismatched += 1;
        }
        if distance_to_nearest_star(x, y) > 20.0 && stars.pixels()[index] != 0.0 {
            far_away_stars += 1;
        }
    }
    assert_eq!(negative, 0);
    assert_eq!(mismatched, 0);
    assert_eq!(far_away_stars, 0);
    // The stars image holds the light of the stars: its sum is about their flux.
    let expected: f64 = SPECS
        .iter()
        .map(|spec| {
            2.0 * std::f64::consts::PI * spec.sigma * spec.sigma * f64::from(spec.amplitude)
        })
        .sum();
    let total: f64 = stars.pixels().iter().map(|&v| f64::from(v)).sum();
    assert!(
        (total - expected).abs() < 0.15 * expected,
        "total {total}, expected {expected}"
    );
}

#[test]
fn the_same_input_gives_the_same_result() {
    let image = scene();
    assert_eq!(removed(&image, 3.0, 1.0).1, removed(&image, 3.0, 1.0).1);
}

#[test]
fn pixels_without_data_stay_without_data() {
    let mut image = scene();
    // A blank band on the right, and a few NaN pixels right beside a star.
    for y in 0..HEIGHT {
        for x in 195..WIDTH {
            image.pixels_mut()[y * WIDTH + x] = f32::NAN;
        }
    }
    image.pixels_mut()[41 * WIDTH + 47] = f32::NAN;
    image.pixels_mut()[39 * WIDTH + 33] = f32::NAN;
    let (stars, starless) = removed(&image, 3.0, 1.0);
    assert!(!stars.is_empty());
    for index in 0..image.pixels().len() {
        assert_eq!(
            image.pixels()[index].is_nan(),
            starless.pixels()[index].is_nan()
        );
    }
    let companion = StarRemoval::stars(&image, &starless).unwrap();
    for index in 0..image.pixels().len() {
        assert_eq!(
            image.pixels()[index].is_nan(),
            companion.pixels()[index].is_nan()
        );
    }
}

#[test]
fn rgb_channels_keep_their_own_color_of_the_sky() {
    let image = scene_with(&[1.0, 0.7, 0.4], &SPECS, f32::INFINITY, 0.05);
    let (stars, starless) = removed(&image, 3.0, 1.0);
    assert_eq!(stars.len(), SPECS.len());
    let plane = WIDTH * HEIGHT;
    let spec = SPECS[0];
    let (x, y) = (spec.x.round() as usize, spec.y.round() as usize);
    for channel in 0..3 {
        assert!(
            (starless.pixels()[channel * plane + y * WIDTH + x] - sky(x, y)).abs()
                < 5.0 * NOISE_SIGMA
        );
    }
    assert_eq!(starless.channel_count(), 3);
}

#[test]
fn strength_zero_leaves_the_image_and_half_strength_leaves_half_the_star() {
    let image = scene();
    let stars = detector().detect(&image);
    assert_eq!(StarRemoval::starless(&image, &stars, 3.0, 0.0), image);
    let half = StarRemoval::starless(&image, &stars, 3.0, 0.5);
    let spec = SPECS[0];
    let index = spec.y.round() as usize * WIDTH + spec.x.round() as usize;
    let full = StarRemoval::starless(&image, &stars, 3.0, 1.0);
    let expected = (image.pixels()[index] + full.pixels()[index]) / 2.0;
    // Halfway between the star and its removal, up to the grain, which has the same weight.
    assert!((half.pixels()[index] - expected).abs() < 0.02);
    assert!(half.pixels()[index] > full.pixels()[index] + 0.1);
}

#[test]
fn without_stars_the_image_is_returned_as_it_is() {
    let image = scene_with(&[1.0], &[], f32::INFINITY, 0.05);
    assert_eq!(StarRemoval::starless(&image, &[], 3.0, 1.0), image);
}

#[test]
fn more_mask_growth_changes_more_pixels() {
    let image = scene();
    let stars = detector().detect(&image);
    let changed = |growth: f64| {
        let result = StarRemoval::starless(&image, &stars, growth, 1.0);
        result
            .pixels()
            .iter()
            .zip(image.pixels())
            .filter(|(a, b)| a != b)
            .count()
    };
    let (small, large) = (changed(0.0), changed(8.0));
    assert!(
        large > small * 2,
        "{small} pixels at growth 0, {large} at 8"
    );
}

#[test]
fn a_star_close_to_the_border_is_filled_from_the_side_that_has_data() {
    let near = [Spec {
        x: 12.4,
        y: 70.3,
        amplitude: 0.5,
        sigma: 2.0,
    }];
    let image = scene_with(&[1.0], &near, f32::INFINITY, 0.05);
    let (stars, starless) = removed(&image, 3.0, 1.0);
    assert_eq!(stars.len(), 1);
    let (x, y) = (12, 70);
    assert!((starless.pixels()[y * WIDTH + x] - sky(x, y)).abs() < 5.0 * NOISE_SIGMA);
}

#[test]
fn overlapping_stars_are_both_removed() {
    let pair = [
        Spec {
            x: 100.2,
            y: 80.3,
            amplitude: 0.5,
            sigma: 2.0,
        },
        Spec {
            x: 106.4,
            y: 82.6,
            amplitude: 0.4,
            sigma: 2.0,
        },
    ];
    let image = scene_with(&[1.0], &pair, f32::INFINITY, 0.05);
    let (_, starless) = removed(&image, 3.0, 1.0);
    for spec in &pair {
        let (x, y) = (spec.x.round() as usize, spec.y.round() as usize);
        assert!((starless.pixels()[y * WIDTH + x] - sky(x, y)).abs() < 10.0 * NOISE_SIGMA);
    }
}

#[test]
fn a_saturated_star_with_a_halo_is_only_removed_when_large_stars_are_included() {
    // A star of amplitude 3 clipped at 1: a flat top with a wide halo around it.
    let big = [Spec {
        x: 110.4,
        y: 80.6,
        amplitude: 3.0,
        sigma: 6.0,
    }];
    let image = scene_with(&[1.0], &big, 1.0, 0.05);
    let (x, y) = (110, 81);
    assert!(image.pixels()[y * WIDTH + x] >= 1.0);

    let ordinary = StarDetector {
        detection_sigma: 4.0,
        max_stars: 1000,
        max_elongation: 3.0,
        ..StarDetector::default()
    };
    assert!(ordinary.detect(&image).is_empty());
    let untouched = StarRemoval::starless(&image, &ordinary.detect(&image), 3.0, 1.0);
    assert!(untouched.pixels()[y * WIDTH + x] >= 1.0);

    let large = StarDetector {
        include_large_stars: true,
        ..ordinary
    };
    let stars = large.detect(&image);
    assert_eq!(stars.len(), 1);
    let starless = StarRemoval::starless(&image, &stars, 3.0, 1.0);
    for (dx, dy) in [(0_i64, 0_i64), (3, -2), (-4, 4), (6, 0)] {
        let (sx, sy) = ((x as i64 + dx) as usize, (y as i64 + dy) as usize);
        assert!(
            (starless.pixels()[sy * WIDTH + sx] - sky(sx, sy)).abs() < 0.05,
            "at {dx}, {dy}"
        );
    }
}

fn star(fwhm: f32, elongation: f32, snr: f32) -> Star {
    Star {
        x: 10.0,
        y: 10.0,
        flux: 1.0,
        peak: 1.0,
        fwhm,
        elongation,
        snr,
        angle: 0.0,
        is_large: false,
    }
}

#[test]
fn removable_keeps_round_stars_and_bright_pairs_and_drops_wide_faint_blobs() {
    let mut stars: Vec<Star> = (0..20).map(|_| star(4.0, 1.0, 30.0)).collect();
    let knot = star(12.0, 1.0, 8.0);
    let faint_elongated = star(4.0, 2.5, 8.0);
    let bright_pair = star(11.0, 3.4, 900.0);
    let wide_bright_star = star(11.0, 1.0, 500.0);
    let large = Star {
        x: 5.0,
        y: 5.0,
        fwhm: 40.0,
        snr: 0.0,
        is_large: true,
        ..star(40.0, 1.0, 0.0)
    };
    stars.extend([knot, faint_elongated, bright_pair, wide_bright_star, large]);
    let kept = StarRemoval::removable(&stars);
    assert_eq!(kept.len(), 20 + 3);
    assert!(!kept.contains(&knot) && !kept.contains(&faint_elongated));
    assert!(
        kept.contains(&bright_pair) && kept.contains(&wide_bright_star) && kept.contains(&large)
    );
}

#[test]
fn a_bright_star_with_wide_wings_is_masked_out_to_where_the_wings_are_gone() {
    // A bright star with a slowly falling profile (Moffat-like): a mask of 1.5 FWHM would leave the wings standing.
    let mut image = scene_with(&[1.0], &[], f32::INFINITY, 0.0);
    let (wx, wy) = (110.3_f64, 80.4_f64);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let r2 = (x as f64 - wx) * (x as f64 - wx) + (y as f64 - wy) * (y as f64 - wy);
            image.pixels_mut()[y * WIDTH + x] += 8.0 * (1.0 + r2 / 6.0).powf(-1.6) as f32;
        }
    }
    let (stars, starless) = removed(&image, 3.0, 1.0);
    assert_eq!(stars.len(), 1);
    // Between the nominal mask radius and well outside it the wings must be gone: the mean of what is left over the sky is far
    // below what the wings were (about 0.01 in this ring).
    let (mut sum, mut count) = (0.0_f64, 0.0_f64);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let r = (x as f64 - wx).hypot(y as f64 - wy);
            if r > 16.0 && r < 40.0 {
                sum += f64::from(starless.pixels()[y * WIDTH + x] - truth(x, y, 0.0));
                count += 1.0;
            }
        }
    }
    let leftover = sum / count;
    assert!(leftover < 0.003, "mean leftover of the wings {leftover}");
}

#[test]
fn stars_of_a_starless_image_with_another_layout_is_an_error() {
    let image = scene();
    let other = ImageBuffer::filled(10, 10, 1, 0.0).unwrap();
    assert!(StarRemoval::stars(&image, &other).is_err());
}
