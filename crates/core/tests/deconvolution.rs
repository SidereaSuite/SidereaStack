//! Port of `PSFEstimationTests`, `NoiseEstimateTests`, `DeconvolutionTests` and `EllipticalPSFTests` (DeconvolutionTests.swift).

mod common;

use common::sky::{Generator, Source, SyntheticSky};
use stack_core::{
    ChannelStatistics, Deconvolution, DeconvolutionError, DeconvolutionSettings, EllipticalKernel,
    GaussianPsf, ImageBuffer, NoiseEstimate, PsfEstimate, PsfEstimator, RichardsonLucy, Star,
    StarDetector,
};

const PI: f64 = std::f64::consts::PI;

fn median_fwhm(image: &ImageBuffer) -> f64 {
    let mut widths: Vec<f64> = StarDetector {
        max_stars: 200,
        ..StarDetector::default()
    }
    .detect(image)
    .iter()
    .map(|star| f64::from(star.fwhm))
    .collect();
    widths.sort_by(f64::total_cmp);
    if widths.is_empty() {
        f64::NAN
    } else {
        widths[widths.len() / 2]
    }
}

fn median_elongation(image: &ImageBuffer) -> f64 {
    let mut values: Vec<f64> = StarDetector {
        max_stars: 200,
        ..StarDetector::default()
    }
    .detect(image)
    .iter()
    .map(|star| f64::from(star.elongation))
    .collect();
    values.sort_by(f64::total_cmp);
    if values.is_empty() {
        f64::NAN
    } else {
        values[values.len() / 2]
    }
}

/// Standard deviation of the first channel inside the square (`x`, `y`, `size`).
fn noise_of(image: &ImageBuffer, x: usize, y: usize, size: usize) -> f64 {
    let mut values = Vec::new();
    for row in y..y + size {
        for column in x..x + size {
            values.push(f64::from(image.pixels()[row * image.width() + column]));
        }
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    (values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / values.len() as f64).sqrt()
}

fn settings(strength: f64) -> DeconvolutionSettings {
    DeconvolutionSettings {
        strength,
        ..DeconvolutionSettings::default()
    }
}

fn measure(image: &ImageBuffer) -> Option<PsfEstimate> {
    Deconvolution::measure_psf(image)
}

mod psf_estimation {
    use super::*;

    #[test]
    fn finds_the_known_fwhm_of_the_stars() {
        let image = SyntheticSky::new(1.7).image(1);
        let estimate = measure(&image).expect("an estimate");
        let expected = 1.7 * PsfEstimator::FWHM_PER_SIGMA;
        assert!(
            (estimate.fwhm - expected).abs() / expected < 0.06,
            "measured {}, expected {expected}",
            estimate.fwhm
        );
        assert!(estimate.ellipticity < 1.1);
        assert!(estimate.star_count >= PsfEstimator::MINIMUM_STARS);
    }

    #[test]
    fn the_fwhm_per_sigma_constant_is_the_formula() {
        assert_eq!(
            PsfEstimator::FWHM_PER_SIGMA,
            2.0 * (2.0 * 2.0_f64.ln()).sqrt()
        );
    }

    #[test]
    fn a_wider_star_field_gives_a_wider_psf() {
        let narrow = measure(&SyntheticSky::new(1.4).image(1)).unwrap();
        let wide = measure(&SyntheticSky::new(2.6).image(1)).unwrap();
        assert!(wide.fwhm > narrow.fwhm * 1.5);
    }

    #[test]
    fn odd_stars_do_not_move_the_median() {
        // Three of nine stars are much wider (out-of-focus blobs, merged pairs): the robust estimate stays at the common
        // width.
        let sky = SyntheticSky::new(1.7);
        let mut image = sky.image(1);
        let width = image.width() as i64;
        let height = image.height() as i64;
        // Widen the first three stars by adding a broad Gaussian on top of each.
        for source in sky.sources.iter().take(3) {
            for y in source.y as i64 - 20..=source.y as i64 + 20 {
                for x in source.x as i64 - 20..=source.x as i64 + 20 {
                    if x < 0 || y < 0 || x >= width || y >= height {
                        continue;
                    }
                    let (dx, dy) = (x as f64 - source.x, y as f64 - source.y);
                    image.pixels_mut()[(y * width + x) as usize] +=
                        0.25 * ((-(dx * dx + dy * dy) / (2.0 * 4.5 * 4.5)).exp() as f32);
                }
            }
        }
        let estimate = measure(&image).expect("an estimate");
        let expected = 1.7 * PsfEstimator::FWHM_PER_SIGMA;
        assert!(
            (estimate.fwhm - expected).abs() / expected < 0.12,
            "measured {}, expected {expected}",
            estimate.fwhm
        );
    }

    #[test]
    fn saturated_stars_are_not_measured() {
        // Every star clipped at 1: nothing usable is left.
        let mut sky = SyntheticSky::new(1.7);
        for source in &mut sky.sources {
            source.peak = 5.0;
        }
        let mut image = sky.image(1);
        for value in image.pixels_mut() {
            *value = value.min(1.0);
        }
        assert!(measure(&image).is_none());
    }

    #[test]
    fn too_few_stars_give_no_estimate() {
        let mut sky = SyntheticSky::new(1.7);
        sky.sources.truncate(3);
        assert!(measure(&sky.image(1)).is_none());
    }

    #[test]
    fn a_streaked_image_reports_its_ellipticity() {
        // Stars stretched along x (tracking error): sigma x = 2.6, sigma y = 1.7.
        let sky = SyntheticSky::new(1.7);
        let mut image = ImageBuffer::filled(sky.width, sky.height, 1, sky.sky).unwrap();
        let mut generator = Generator::new(3);
        for source in &sky.sources {
            for y in source.y as i64 - 10..=source.y as i64 + 10 {
                for x in source.x as i64 - 14..=source.x as i64 + 14 {
                    let (dx, dy) = (x as f64 - source.x, y as f64 - source.y);
                    image.pixels_mut()[y as usize * sky.width + x as usize] += source.peak
                        * ((-dx * dx / (2.0 * 2.6 * 2.6) - dy * dy / (2.0 * 1.7 * 1.7)).exp()
                            as f32);
                }
            }
        }
        for value in image.pixels_mut() {
            *value += sky.noise * generator.gaussian();
        }
        let estimate = measure(&image).expect("an estimate");
        assert!(
            estimate.ellipticity > 1.35 && estimate.ellipticity < 1.7,
            "ellipticity {}",
            estimate.ellipticity
        );
    }
}

fn star(x: f64, y: f64, angle: f32, elongation: f32, is_large: bool) -> Star {
    Star {
        x,
        y,
        flux: 10.0,
        peak: 0.3,
        fwhm: 3.0,
        elongation,
        snr: 40.0,
        angle,
        is_large,
    }
}

mod star_selection {
    use super::*;

    #[test]
    fn large_and_crowded_stars_are_not_usable() {
        // Six clean stars, one large star and a pair that sits within four widths of each other.
        let mut stars: Vec<Star> = (0..6)
            .map(|i| star(50.0 + 60.0 * i as f64, 50.0, 0.0, 1.0, false))
            .collect();
        stars.push(star(50.0, 200.0, 0.0, 1.0, true));
        stars.push(star(200.0, 300.0, 0.0, 1.0, false));
        stars.push(star(205.0, 300.0, 0.0, 1.0, false));
        assert_eq!(PsfEstimator::usable_stars(&stars).len(), 6);
    }

    #[test]
    fn axes_just_either_side_of_the_wrap_average_to_the_wrap() {
        // 0.1 and pi - 0.1 radians point almost the same way: the common axis is 0 (= pi), not pi / 2.
        let stars = [
            star(10.0, 10.0, 0.1, 1.5, false),
            star(90.0, 10.0, (PI - 0.1) as f32, 1.5, false),
        ];
        let angle = PsfEstimator::axis_direction(&stars);
        let from_wrap = angle.min(PI - angle);
        assert!(from_wrap < 0.01, "angle {angle}");
    }
}

mod noise_estimate {
    use super::*;

    #[test]
    fn recovers_the_noise_of_a_flat_image() {
        let mut generator = Generator::new(5);
        let plane: Vec<f32> = (0..200 * 200)
            .map(|_| 0.1 + 0.01 * generator.gaussian())
            .collect();
        let sigma = NoiseEstimate::sigma(&plane, 200, 200);
        assert!((sigma - 0.01).abs() < 0.001, "sigma {sigma}");
    }

    #[test]
    fn stars_do_not_inflate_the_estimate() {
        let sky = SyntheticSky::new(1.97);
        let image = sky.image(1);
        let sigma = NoiseEstimate::sigma(image.pixels(), image.width(), image.height());
        assert!((sigma - sky.noise).abs() < 0.0004, "sigma {sigma}");
    }

    #[test]
    fn a_patch_of_structure_does_not_inflate_the_estimate() {
        // A tenth of the image is a hard checkerboard (a bright nebula's knots): the median ignores it, a mean would not.
        let mut generator = Generator::new(9);
        let mut plane: Vec<f32> = (0..100 * 100)
            .map(|_| 0.1 + 0.01 * generator.gaussian())
            .collect();
        for y in 10..40 {
            for x in 10..40 {
                if (x + y) % 2 == 0 {
                    plane[y * 100 + x] += 0.5;
                }
            }
        }
        let sigma = NoiseEstimate::sigma(&plane, 100, 100);
        assert!((sigma - 0.01).abs() < 0.002, "sigma {sigma}");
    }

    #[test]
    fn ignores_pixels_without_data() {
        let mut generator = Generator::new(5);
        let mut plane: Vec<f32> = (0..100 * 100)
            .map(|_| 0.1 + 0.01 * generator.gaussian())
            .collect();
        for value in plane.iter_mut().take(100 * 20) {
            *value = f32::NAN;
        }
        plane[5000] = f32::INFINITY;
        let sigma = NoiseEstimate::sigma(&plane, 100, 100);
        assert!(
            sigma.is_finite() && (sigma - 0.01).abs() < 0.002,
            "sigma {sigma}"
        );
    }
}

mod restoration {
    use super::*;

    #[test]
    fn restores_the_width_of_the_stars() {
        // True stars of sigma 1.0 blurred by a PSF of sigma 1.7 appear with sigma 1.97.
        let observed = SyntheticSky::new(1.97).image(1);
        let before = median_fwhm(&observed);
        let result = Deconvolution::apply(&observed, &settings(1.0)).unwrap();
        let after = median_fwhm(&result);
        assert!(after < before * 0.8, "FWHM {before} -> {after}");
        assert!(after > 1.5, "over-sharpened to {after}");
    }

    #[test]
    fn more_strength_sharpens_more() {
        let observed = SyntheticSky::new(1.97).image(1);
        let weak = median_fwhm(&Deconvolution::apply(&observed, &settings(0.3)).unwrap());
        let strong = median_fwhm(&Deconvolution::apply(&observed, &settings(0.9)).unwrap());
        assert!(strong < weak);
        assert!(weak < median_fwhm(&observed));
    }

    #[test]
    fn a_manual_fwhm_overrides_the_measurement() {
        let observed = SyntheticSky::new(1.97).image(1);
        let measured = Deconvolution::apply(&observed, &settings(1.0)).unwrap();
        let manual = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                manual_fwhm: Some(2.0),
                ..settings(1.0)
            },
        )
        .unwrap();
        assert!(
            median_fwhm(&manual) > median_fwhm(&measured),
            "a narrower PSF restores less"
        );
    }

    #[test]
    fn strength_zero_leaves_the_image_bit_for_bit() {
        let mut observed = SyntheticSky::new(1.97).image(1);
        observed.pixels_mut()[10] = f32::NAN;
        let result = Deconvolution::apply(&observed, &settings(0.0)).unwrap();
        let bits = |image: &ImageBuffer| -> Vec<u32> {
            image.pixels().iter().map(|v| v.to_bits()).collect()
        };
        assert_eq!(bits(&result), bits(&observed));
    }

    #[test]
    fn does_not_ring_around_a_saturated_star() {
        let mut sky = SyntheticSky::sized(200, 200, 1.97);
        sky.sources = SyntheticSky::grid(200, 200, 40)
            .into_iter()
            .filter(|s| (s.x - 80.0).abs() > 25.0 || (s.y - 80.0).abs() > 25.0)
            .collect();
        sky.sources.push(Source {
            x: 80.0,
            y: 80.0,
            peak: 6.0,
        });
        let mut observed = sky.image(1);
        for value in observed.pixels_mut() {
            *value = value.min(1.0);
        }

        // Lowest and highest value in the ring around the saturated star (7 to 22 px), where the ripples of a restoration
        // would be.
        let ring = |image: &ImageBuffer| -> (f32, f32) {
            let (mut lowest, mut highest) = (f32::INFINITY, f32::NEG_INFINITY);
            for y in 0..200 {
                for x in 0..200 {
                    let (dx, dy) = (x as f64 - 80.0, y as f64 - 80.0);
                    let distance = (dx * dx + dy * dy).sqrt();
                    if (7.0..=22.0).contains(&distance) {
                        lowest = lowest.min(image.pixels()[y * 200 + x]);
                        highest = highest.max(image.pixels()[y * 200 + x]);
                    }
                }
            }
            (lowest, highest)
        };
        let protected = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                star_protection: 1.0,
                ..settings(1.0)
            },
        )
        .unwrap();
        let unprotected = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                star_protection: 0.0,
                ..settings(1.0)
            },
        )
        .unwrap();
        let dip = |image: &ImageBuffer| sky.sky - ring(image).0;
        let rise = |image: &ImageBuffer| ring(image).1 - ring(&observed).1;
        // Noise alone dips about 4 sigma below the sky; ringing goes well beyond (measured: 0.047 unprotected, 0.0076
        // protected).
        assert!(dip(&protected) < 0.012, "protected dip {}", dip(&protected));
        assert!(
            dip(&unprotected) > dip(&protected) * 1.5,
            "unprotected {}, protected {}",
            dip(&unprotected),
            dip(&protected)
        );
        // Nor do bright ripples rise above what the ring held before.
        assert!(
            rise(&protected) < 0.01,
            "protected rise {}",
            rise(&protected)
        );
        assert!(
            rise(&unprotected) > rise(&protected) + 0.005,
            "unprotected {}, protected {}",
            rise(&unprotected),
            rise(&protected)
        );
        // The other stars are still sharpened.
        assert!(median_fwhm(&protected) < median_fwhm(&observed) * 0.9);
        // The saturated star itself stays as it was.
        assert!(
            (protected.pixels()[80 * 200 + 80] - observed.pixels()[80 * 200 + 80]).abs() < 0.05
        );
    }

    #[test]
    fn does_not_amplify_the_noise_of_the_sky() {
        // The corner (x, y in 0..30) holds no star.
        let observed = SyntheticSky::new(1.97).image(1);
        let before = noise_of(&observed, 2, 2, 26);
        let damped = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                noise_damping: 1.0,
                ..settings(1.0)
            },
        )
        .unwrap();
        let undamped = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                noise_damping: 0.0,
                ..settings(1.0)
            },
        )
        .unwrap();
        let damped_noise = noise_of(&damped, 2, 2, 26);
        let undamped_noise = noise_of(&undamped, 2, 2, 26);
        assert!(
            damped_noise < before * 1.6,
            "noise {before} -> {damped_noise}"
        );
        assert!(
            damped_noise < undamped_noise,
            "damped {damped_noise}, undamped {undamped_noise}"
        );
    }

    #[test]
    fn non_finite_pixels_stay_and_do_not_spread() {
        let mut observed = SyntheticSky::new(1.97).image(1);
        let width = observed.width();
        for y in 0..20 {
            for x in 0..width {
                observed.pixels_mut()[y * width + x] = f32::NAN;
            }
        }
        observed.pixels_mut()[120 * width + 100] = f32::INFINITY;
        observed.pixels_mut()[130 * width + 100] = f32::NEG_INFINITY;
        let result = Deconvolution::apply(&observed, &settings(1.0)).unwrap();
        assert_eq!(result.pixels().len(), observed.pixels().len());
        for (index, (&before, &after)) in observed.pixels().iter().zip(result.pixels()).enumerate()
        {
            if before.is_finite() {
                assert!(after.is_finite(), "pixel {index} became {after}");
            } else {
                assert_eq!(after.to_bits(), before.to_bits());
            }
        }
    }

    #[test]
    fn a_color_image_keeps_its_color_on_luminance() {
        let observed = SyntheticSky::new(1.97).image(3);
        let result = Deconvolution::apply(&observed, &settings(1.0)).unwrap();
        assert!(result.channel_count() == 3 && result.width() == observed.width());
        // At a bright star's core the channel ratios stay those of the input.
        let star = SyntheticSky::new(1.97)
            .sources
            .into_iter()
            .max_by(|a, b| a.peak.total_cmp(&b.peak))
            .unwrap();
        let index = star.y.round() as usize * observed.width() + star.x.round() as usize;
        let count = observed.pixels_per_channel();
        let ratio = |image: &ImageBuffer| {
            (image.pixels()[index] - 0.05) / (image.pixels()[2 * count + index] - 0.05 * 0.7)
        };
        let (before, after) = (ratio(&observed), ratio(&result));
        assert!(
            (before - after).abs() / before < 0.2,
            "red/blue ratio {before} -> {after}"
        );
        assert!(median_fwhm(&result) < median_fwhm(&observed) * 0.85);
    }

    #[test]
    fn each_channel_mode_sharpens_every_channel() {
        let observed = SyntheticSky::new(1.97).image(3);
        let result = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                on_luminance: false,
                ..settings(1.0)
            },
        )
        .unwrap();
        assert!(median_fwhm(&result) < median_fwhm(&observed) * 0.85);
    }

    #[test]
    fn restores_a_plane_with_negative_values() {
        // The multiplicative update needs positive data: the plane is shifted for the iteration and shifted back.
        let (width, height) = (48, 48);
        let mut plane = vec![-0.05_f32; width * height];
        for y in 0..height {
            for x in 0..width {
                let (dx, dy) = (x as f64 - 24.0, y as f64 - 24.0);
                plane[y * width + x] +=
                    0.5 * (-(dx * dx + dy * dy) / (2.0 * 2.0 * 2.0)).exp() as f32;
            }
        }
        let result = RichardsonLucy::restore(&plane, width, height, 1.5, 10.0, 0.002, 0.5).unwrap();
        assert!(result.iter().all(|v| v.is_finite()));
        let flux = |values: &[f32]| values.iter().map(|&v| f64::from(v) + 0.05).sum::<f64>();
        assert!((flux(&result) - flux(&plane)).abs() / flux(&plane) < 0.02);
        // The peak got sharper, the sky stays below zero where it was.
        assert!(result[24 * width + 24] > plane[24 * width + 24]);
        assert!((result[0] + 0.05).abs() < 0.01);
    }

    #[test]
    fn luminance_and_channel_modes_give_different_results() {
        let observed = SyntheticSky::new(1.97).image(3);
        let luminance = Deconvolution::apply(&observed, &settings(0.5)).unwrap();
        let channels = Deconvolution::apply(
            &observed,
            &DeconvolutionSettings {
                on_luminance: false,
                ..settings(0.5)
            },
        )
        .unwrap();
        assert_ne!(luminance.pixels(), channels.pixels());
    }

    #[test]
    fn fails_without_usable_stars() {
        let flat = ImageBuffer::filled(64, 64, 1, 0.05).unwrap();
        assert!(matches!(
            Deconvolution::apply(&flat, &DeconvolutionSettings::default()),
            Err(DeconvolutionError::TooFewStars { .. })
        ));
    }

    #[test]
    fn fails_when_the_stars_are_already_as_sharp_as_the_pixels() {
        let sharp = SyntheticSky::new(0.6).image(1);
        match Deconvolution::apply(&sharp, &DeconvolutionSettings::default()) {
            Err(DeconvolutionError::AlreadySharp { fwhm }) => {
                assert!(fwhm < Deconvolution::MINIMUM_FWHM);
            }
            other => panic!("expected AlreadySharp, got {other:?}"),
        }
    }

    #[test]
    fn recognizes_an_already_stretched_image() {
        let channel = |median| ChannelStatistics { median, mad: 0.03 };
        assert!(!Deconvolution::looks_stretched(&[channel(0.02)]));
        assert!(Deconvolution::looks_stretched(&[channel(0.25)]));
        assert!(Deconvolution::looks_stretched(&[
            channel(0.22),
            channel(0.2),
            channel(0.24)
        ]));
        assert!(!Deconvolution::looks_stretched(&[]));
    }
}

mod elliptical_psf {
    use super::*;

    /// A 240 x 240 sky of 25 stars on the grid of `SyntheticSky`, every star an elliptical Gaussian: sigma `sigma_major` along
    /// its long axis, `sigma_minor` across it, the long axis at `angles(star_index)` radians from +x towards +y (rows run
    /// down). With `true_sigma` > 0 the stars are a round true star of that sigma blurred by the elliptical PSF, so their axes
    /// are sqrt(sigma^2 + true_sigma^2).
    fn elliptical_sky(
        sigma_major: f64,
        sigma_minor: f64,
        true_sigma: f64,
        angles: impl Fn(usize) -> f64,
    ) -> ImageBuffer {
        let sky = SyntheticSky::sized(240, 240, 0.0);
        let major = (sigma_major * sigma_major + true_sigma * true_sigma).sqrt();
        let minor = (sigma_minor * sigma_minor + true_sigma * true_sigma).sqrt();
        let mut generator = Generator::new(21);
        let mut image = ImageBuffer::filled(sky.width, sky.height, 1, sky.sky).unwrap();
        for (index, source) in sky.sources.iter().enumerate() {
            let (cosine, sine) = (angles(index).cos(), angles(index).sin());
            for y in source.y as i64 - 14..=source.y as i64 + 14 {
                for x in source.x as i64 - 14..=source.x as i64 + 14 {
                    let (dx, dy) = (x as f64 - source.x, y as f64 - source.y);
                    let along = dx * cosine + dy * sine;
                    let across = -dx * sine + dy * cosine;
                    image.pixels_mut()[y as usize * sky.width + x as usize] += source.peak
                        * ((-along * along / (2.0 * major * major)
                            - across * across / (2.0 * minor * minor))
                            .exp() as f32);
                }
            }
        }
        for value in image.pixels_mut() {
            *value += sky.noise * generator.gaussian();
        }
        image
    }

    /// Smallest difference between two directions of an axis (angles modulo pi), in radians.
    fn axis_difference(a: f64, b: f64) -> f64 {
        let difference = (a - b).rem_euclid(PI);
        difference.min(PI - difference)
    }

    const DEGREE: f64 = PI / 180.0;

    #[test]
    fn the_estimator_measures_the_axes_and_the_angle_of_an_elliptical_psf() {
        let angle = 30.0 * DEGREE;
        let image = elliptical_sky(2.4, 1.8, 0.0, |_| angle);
        let estimate = measure(&image).expect("an estimate");
        let major = PsfEstimator::FWHM_PER_SIGMA * 2.4;
        let minor = PsfEstimator::FWHM_PER_SIGMA * 1.8;
        // 6 % is what the width measurement of a star holds on a noisy field (the cut correction of the detector).
        assert!(
            (estimate.major_fwhm() - major).abs() / major < 0.06,
            "major {}, expected {major}",
            estimate.major_fwhm()
        );
        assert!(
            (estimate.minor_fwhm() - minor).abs() / minor < 0.06,
            "minor {}, expected {minor}",
            estimate.minor_fwhm()
        );
        assert!(
            (estimate.ellipticity - 2.4 / 1.8).abs() < 0.08,
            "ellipticity {}",
            estimate.ellipticity
        );
        // 3 degrees is far above what 25 stars of an SNR of 75 or more scatter by, and far below the 60 degrees that a wrong
        // axis or a mirrored y would give.
        assert!(
            axis_difference(estimate.angle, angle) < 3.0 * DEGREE,
            "angle {} degrees, expected 30",
            estimate.angle / DEGREE
        );
    }

    #[test]
    fn the_angle_averages_across_the_wrap_at_180_degrees() {
        // The stars' long axes scatter around 175 degrees in steps of 3: 169, 172, 175, 178 and 181 (= 1). The common axis is
        // 175; the plain mean of the numbers would be 139.
        let image = elliptical_sky(2.4, 1.8, 0.0, |index| {
            (175.0 + ((index % 5) as f64 - 2.0) * 3.0) * DEGREE
        });
        let estimate = measure(&image).expect("an estimate");
        assert!(
            axis_difference(estimate.angle, 175.0 * DEGREE) < 3.0 * DEGREE,
            "angle {} degrees, expected 175",
            estimate.angle / DEGREE
        );
        assert!((0.0..PI).contains(&estimate.angle));
    }

    #[test]
    fn an_axis_just_below_180_degrees_stays_there() {
        let angle = 170.0 * DEGREE;
        let image = elliptical_sky(2.4, 1.8, 0.0, |_| angle);
        let estimate = measure(&image).expect("an estimate");
        assert!(
            axis_difference(estimate.angle, angle) < 3.0 * DEGREE,
            "angle {} degrees, expected 170",
            estimate.angle / DEGREE
        );
    }

    #[test]
    fn the_kernel_has_the_requested_second_moments() {
        // fwhm 5 px, ellipticity 1.5, long axis at 0.6 rad: sigma^2 mean = (5 / 2.3548)^2 = 4.508,
        // smajor^2 = 2 * 2.25 / 3.25 * sigma^2 and sminor^2 = 2 / 3.25 * sigma^2.
        let psf = GaussianPsf::new(5.0, 1.5, 0.6);
        let size = 61;
        let mut impulse = vec![0.0_f32; size * size];
        impulse[(size / 2) * size + size / 2] = 1.0;
        let kernel = EllipticalKernel::new(&psf)
            .apply(&impulse, size, size)
            .unwrap();
        let (mut sum, mut xx, mut yy, mut xy) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for y in 0..size {
            for x in 0..size {
                let weight = f64::from(kernel[y * size + x]);
                let dx = x as f64 - (size / 2) as f64;
                let dy = y as f64 - (size / 2) as f64;
                sum += weight;
                xx += weight * dx * dx;
                yy += weight * dy * dy;
                xy += weight * dx * dy;
            }
        }
        let sigma_squared = (5.0 / PsfEstimator::FWHM_PER_SIGMA).powi(2);
        let major = 2.0 * 2.25 / 3.25 * sigma_squared;
        let minor = 2.0 / 3.25 * sigma_squared;
        let (c, s) = (0.6_f64.cos(), 0.6_f64.sin());
        let expected_xx = major * c * c + minor * s * s;
        let expected_yy = major * s * s + minor * c * c;
        let expected_xy = (major - minor) * c * s;
        assert!((sum - 1.0).abs() < 1e-5, "sum {sum}");
        // A cut at 3 sigma along each axis keeps 97.3 % of a Gaussian's variance, so the moments sit up to 3 % low; 4 % allows
        // for the corners.
        assert!(
            (xx - expected_xx).abs() / expected_xx < 0.04,
            "xx {xx}, expected {expected_xx}"
        );
        assert!(
            (yy - expected_yy).abs() / expected_yy < 0.04,
            "yy {yy}, expected {expected_yy}"
        );
        assert!(
            (xy - expected_xy).abs() / expected_xy < 0.04,
            "xy {xy}, expected {expected_xy}"
        );
    }

    #[test]
    fn the_true_psf_restores_trailed_stars_toward_round_and_a_round_kernel_stretches_them() {
        // Round true stars (sigma 1.0) blurred by an elliptical PSF (sigma 2.4 / 1.8 at 30 degrees) appear with axes
        // sqrt(2.4^2 + 1) = 2.6 and sqrt(1.8^2 + 1) = 2.059: an elongation of 1.263. With the true PSF as the manual one the
        // restoration takes the blur off both axes in proportion and moves the stars toward the round true ones. A round
        // kernel of the same mean width takes the same variance off the short axis as off the long one, so it can only make
        // the stars more elongated.
        let image = elliptical_sky(2.4, 1.8, 1.0, |_| 30.0 * DEGREE);
        let before = median_elongation(&image);
        assert!(
            (before - 1.263).abs() < 0.06,
            "the field itself: elongation {before}, expected 1.263"
        );

        let mean_fwhm = PsfEstimator::FWHM_PER_SIGMA * ((2.4 * 2.4 + 1.8 * 1.8) / 2.0_f64).sqrt();
        let elliptical = Deconvolution::apply(
            &image,
            &DeconvolutionSettings {
                manual_fwhm: Some(mean_fwhm),
                manual_ellipticity: 2.4 / 1.8,
                manual_angle: 30.0 * DEGREE,
                ..settings(1.0)
            },
        )
        .unwrap();
        let round = Deconvolution::apply(
            &image,
            &DeconvolutionSettings {
                manual_fwhm: Some(mean_fwhm),
                ..settings(1.0)
            },
        )
        .unwrap();
        let after_elliptical = median_elongation(&elliptical);
        let after_round = median_elongation(&round);
        // The iteration is stopped at 30 steps and the detector's width cut limits what it can read, so the limits are modest.
        assert!(
            after_elliptical < before - 0.04,
            "elliptical kernel: elongation {before} -> {after_elliptical}"
        );
        assert!(
            after_round > before + 0.1,
            "round kernel: elongation {before} -> {after_round}"
        );
        assert!(
            after_elliptical < after_round - 0.2,
            "elliptical {after_elliptical}, round {after_round}"
        );
    }

    #[test]
    fn the_measured_psf_keeps_trailed_stars_as_trailed_as_they_were_where_a_round_kernel_stretches_them_further()
     {
        // The estimator measures the stars as they appear (axes 2.6 and 2.059), which are wider than the PSF that made them, so
        // the restoration overshoots; what the PSF's shape decides is whether the stars are distorted. The elliptical kernel
        // shrinks both axes in proportion and leaves the elongation where it was (1.263, 0.03 of scatter allowed); the round
        // kernel of the same mean width over-corrects the short axis and makes them clearly more elongated.
        let image = elliptical_sky(2.4, 1.8, 1.0, |_| 30.0 * DEGREE);
        let before = median_elongation(&image);
        let measured = measure(&image).expect("an estimate");
        let elliptical = Deconvolution::apply(&image, &settings(1.0)).unwrap();
        let round = Deconvolution::apply(
            &image,
            &DeconvolutionSettings {
                manual_fwhm: Some(measured.fwhm),
                ..settings(1.0)
            },
        )
        .unwrap();
        let after_elliptical = median_elongation(&elliptical);
        let after_round = median_elongation(&round);
        assert!(
            after_elliptical < before + 0.03,
            "measured elliptical PSF: elongation {before} -> {after_elliptical}"
        );
        assert!(
            after_round > before + 0.15,
            "round kernel: elongation {before} -> {after_round}"
        );
    }

    #[test]
    fn a_round_field_is_restored_exactly_as_before() {
        // Round stars measure an ellipticity below the threshold (a few percent of noise), and then the old separable kernel
        // runs: the result equals Richardson-Lucy with the Gaussian of the measured FWHM, bit for bit.
        let image = SyntheticSky::new(1.97).image(1);
        let estimate = measure(&image).expect("an estimate");
        assert!(
            estimate.ellipticity < GaussianPsf::ROUND_ELLIPTICITY,
            "ellipticity {}",
            estimate.ellipticity
        );
        let result = Deconvolution::apply(
            &image,
            &DeconvolutionSettings {
                strength: 1.0,
                noise_damping: 0.5,
                star_protection: 0.0,
                ..DeconvolutionSettings::default()
            },
        )
        .unwrap();
        let plane = image.channel(0).unwrap();
        let expected = RichardsonLucy::restore(
            plane,
            image.width(),
            image.height(),
            estimate.fwhm / PsfEstimator::FWHM_PER_SIGMA,
            Deconvolution::MAXIMUM_ITERATIONS as f64,
            NoiseEstimate::sigma(plane, image.width(), image.height()),
            0.5,
        )
        .unwrap();
        let bits = |values: &[f32]| -> Vec<u32> { values.iter().map(|v| v.to_bits()).collect() };
        assert_eq!(bits(result.pixels()), bits(&expected));
    }

    #[test]
    fn a_manual_ellipticity_shapes_the_kernel() {
        // The same blurred field, restored with a round and with an elongated manual PSF at the field's own angle: different
        // pixels, and the elongated one leaves the stars rounder.
        let image = elliptical_sky(2.4, 1.8, 1.0, |_| 30.0 * DEGREE);
        let round = Deconvolution::apply(
            &image,
            &DeconvolutionSettings {
                manual_fwhm: Some(5.0),
                ..settings(1.0)
            },
        )
        .unwrap();
        let elongated = Deconvolution::apply(
            &image,
            &DeconvolutionSettings {
                manual_fwhm: Some(5.0),
                manual_ellipticity: 1.33,
                manual_angle: 30.0 * DEGREE,
                ..settings(1.0)
            },
        )
        .unwrap();
        assert_ne!(round.pixels(), elongated.pixels());
        assert!(median_elongation(&elongated) < median_elongation(&round) - 0.05);
    }
}
