//! Swift: `FrameAnalysisTests` (SIDEREA-254). What a light's measurement says: stars, FWHM, roundness, signal and the sky.

mod analysis_support;
mod common;

use analysis_support::{Placement, sky, star_field, unlabelled_mosaic};
use common::TempDir;
use stack_core::{BayerPattern, ImageBuffer};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::{FrameAnalysis, FrameMeasurement, FrameMetrics, StarMark};

fn field(width: usize, height: usize, columns: usize, rows: usize, sigma: f64) -> ImageBuffer {
    star_field(width, height, columns, rows, sigma, None, 0.6)
}

fn measure(image: &ImageBuffer) -> FrameMeasurement {
    FrameAnalysis::measure(image, None)
}

#[test]
fn counts_every_star_without_the_alignment_cap() {
    let metrics = measure(&field(1200, 900, 30, 20, 1.5)).metrics;
    assert_eq!(metrics.stars, 600);
}

#[test]
fn measures_fwhm_at_full_resolution() {
    // Sigma 1.5 px is a FWHM of 3.53 px. The frame is wider than the review's 2048 px preview, which would have shrunk it.
    let metrics = measure(&field(2600, 400, 26, 3, 1.5)).metrics;
    assert_eq!(metrics.stars, 78);
    assert!((metrics.fwhm.expect("a FWHM") - 3.53).abs() < 0.3);
}

#[test]
fn roundness_is_the_median_axis_ratio() {
    let image = star_field(600, 400, 10, 6, 3.0, Some(1.8), 0.6);
    let metrics = measure(&image).metrics;
    assert!((metrics.roundness.expect("a roundness") - 1.67).abs() < 0.1);
}

#[test]
fn faint_round_stars_give_no_roundness() {
    // Peak 0.03 over a noise of 0.002 is an SNR of about 15: the stars are found, but their shape is too noisy to grade.
    let measurement = measure(&star_field(600, 400, 10, 6, 1.5, None, 0.03));
    assert_eq!(measurement.metrics.stars, 60);
    assert!(measurement.metrics.fwhm.is_some() && measurement.metrics.signal.is_some());
    assert_eq!(measurement.metrics.roundness, None);
}

#[test]
fn too_few_bright_stars_give_no_roundness() {
    let enough = FrameAnalysis::MINIMUM_ROUNDNESS_STARS;
    let few = measure(&star_field(600, 400, enough - 1, 1, 3.0, Some(1.8), 0.6)).metrics;
    assert_eq!(few.stars, enough - 1);
    assert_eq!(few.roundness, None);
    let bright = measure(&star_field(600, 400, enough, 1, 3.0, Some(1.8), 0.6)).metrics;
    assert!(bright.roundness.is_some());
}

#[test]
fn roundness_counts_only_the_bright_stars_among_many_faint_ones() {
    let mut placements = Vec::new();
    // 96 faint round stars (SNR about 15) on a 75 px grid ...
    for row in 0..8 {
        for column in 0..12 {
            placements.push(Placement::round(
                37.5 + 75.0 * column as f64,
                37.5 + 75.0 * row as f64,
                1.5,
                0.03,
            ));
        }
    }
    // ... and 15 bright elongated ones between them.
    for row in 0..3 {
        for column in 0..5 {
            placements.push(Placement {
                x: 75.0 + 150.0 * column as f64,
                y: 75.0 + 150.0 * row as f64,
                sigma_x: 3.0,
                sigma_y: 1.8,
                amplitude: 0.6,
            });
        }
    }
    let metrics = measure(&sky(900, 600, &placements, 0.05)).metrics;
    // Almost all of the 96 faint stars are found next to the 15 bright ones; they must not pull the median down.
    assert!(metrics.stars > 100);
    assert!((metrics.roundness.expect("a roundness") - 1.67).abs() < 0.1);
}

#[test]
fn signal_is_the_median_flux_of_the_brightest_stars() {
    let bright = measure(&star_field(600, 400, 10, 6, 1.5, None, 0.6)).metrics;
    let faint = measure(&star_field(600, 400, 10, 6, 1.5, None, 0.06)).metrics;
    assert!(faint.signal.unwrap() < 0.2 * bright.signal.unwrap());
}

#[test]
fn signal_ignores_the_stars_beyond_the_brightest_200() {
    // 220 bright stars and 220 faint ones: the median over the brightest 200 is that of the bright ones alone.
    let placements = |offset: f64, amplitude: f32| -> Vec<Placement> {
        (0..10)
            .flat_map(|row| {
                (0..22).map(move |column| {
                    Placement::round(
                        offset + 40.0 * column as f64,
                        offset + 40.0 * row as f64,
                        1.5,
                        amplitude,
                    )
                })
            })
            .collect()
    };
    let bright_only = measure(&sky(900, 420, &placements(20.0, 0.6), 0.05)).metrics;
    let mut both = placements(20.0, 0.6);
    both.extend(placements(40.0, 0.06));
    let with_faint = measure(&sky(900, 420, &both, 0.05)).metrics;
    assert_eq!(bright_only.stars, 220);
    assert_eq!(with_faint.stars, 440);
    let expected = bright_only.signal.unwrap();
    assert!((with_faint.signal.unwrap() - expected).abs() < 0.05 * expected);
}

#[test]
fn hot_pixels_on_a_mosaic_are_no_stars() {
    let stars: Vec<Placement> = (0..2)
        .flat_map(|row| {
            (0..3).map(move |column| {
                Placement::round(
                    50.0 + 100.0 * column as f64,
                    50.0 + 100.0 * row as f64,
                    2.5,
                    0.5,
                )
            })
        })
        .collect();
    let mut mosaic = sky(300, 200, &stars, 0.1);
    // About 50 isolated hot pixels away from the stars; without a correction the debayer spreads each into a small round blob
    // that the detector takes for a sharp star.
    let mut hot = 0;
    for i in 0..10 {
        for j in 0..6 {
            let (x, y) = (12 + 29 * i, 12 + 33 * j);
            if stars
                .iter()
                .all(|star| (star.x - x as f64).hypot(star.y - y as f64) > 20.0)
            {
                mosaic.pixels_mut()[y * 300 + x] = 1.0;
                hot += 1;
            }
        }
    }
    assert!(hot >= 40);
    mosaic.metadata.bayer_pattern = Some(BayerPattern::Rggb);
    assert_eq!(measure(&mosaic).metrics.stars, 6);
}

#[test]
fn a_mosaic_is_debayered_before_it_is_measured() {
    // RGGB cells of 0.1 / 0.2 / 0.4 with white stars on top: the background is the mean of the three channel medians.
    let mut mosaic = unlabelled_mosaic();
    mosaic.metadata.bayer_pattern = Some(BayerPattern::Rggb);
    let metrics = measure(&mosaic).metrics;
    assert!((metrics.background - (0.1 + 0.2 + 0.4) / 3.0).abs() < 0.01);
    assert_eq!(metrics.stars, 6);
}

#[test]
fn the_override_debayers_a_mono_frame_without_a_pattern_like_the_stack() {
    let mosaic = unlabelled_mosaic();
    let mut labelled = mosaic.clone();
    labelled.metadata.bayer_pattern = Some(BayerPattern::Rggb);

    let plain = measure(&mosaic).metrics;
    let overridden = FrameAnalysis::measure(&mosaic, Some(BayerPattern::Rggb));

    // Measured as a mosaic, the sky is the median of the cells (0.2); debayered it is the mean of the channel medians.
    assert!((plain.background - 0.2).abs() < 0.01);
    assert!((overridden.metrics.background - (0.1 + 0.2 + 0.4) / 3.0).abs() < 0.01);
    // The same numbers as for a file whose header names the pattern.
    assert_eq!(overridden.metrics, measure(&labelled).metrics);
    assert_eq!(overridden.stars.len(), measure(&labelled).stars.len());
}

#[test]
fn the_override_takes_precedence_over_the_pattern_in_the_header() {
    // The stack's debayer step reads `override ?? header`, so the analysis does too.
    let mosaic = unlabelled_mosaic();
    let mut wrong = mosaic.clone();
    wrong.metadata.bayer_pattern = Some(BayerPattern::Grbg);
    let mut right = mosaic;
    right.metadata.bayer_pattern = Some(BayerPattern::Rggb);

    let grbg = measure(&wrong).metrics;
    let rggb = measure(&right).metrics;
    assert!((grbg.background - rggb.background).abs() > 0.01);
    assert_eq!(
        FrameAnalysis::measure(&wrong, Some(BayerPattern::Rggb)).metrics,
        rggb
    );
}

#[test]
fn an_override_does_not_touch_an_rgb_frame() {
    let rgb = ImageBuffer::filled(40, 40, 3, 0.1).unwrap();
    assert_eq!(
        FrameAnalysis::measure(&rgb, Some(BayerPattern::Rggb)),
        FrameAnalysis::measure(&rgb, None)
    );
}

#[test]
fn an_empty_sky_has_no_stars_and_no_shape_values() {
    let metrics = measure(&ImageBuffer::filled(200, 150, 1, 0.05).unwrap()).metrics;
    assert_eq!(metrics.stars, 0);
    assert!(metrics.fwhm.is_none() && metrics.roundness.is_none() && metrics.signal.is_none());
}

#[test]
fn keeps_the_brightest_stars_for_the_preview() {
    let image = field(1200, 900, 30, 20, 1.5);
    let measurement = measure(&image);
    assert_eq!(measurement.metrics.stars, 600);
    assert_eq!(measurement.stars.len(), FrameAnalysis::SHAPE_STARS);
    // Brightest first and in frame pixels: the stars of a 1200 x 900 frame lie inside it.
    let detected = FrameAnalysis::detector().detect(&image);
    let expected = &detected[..FrameAnalysis::SHAPE_STARS];
    assert_eq!(
        measurement.stars,
        expected
            .iter()
            .map(|star| StarMark {
                x: star.x,
                y: star.y,
                fwhm: star.fwhm,
                elongation: star.elongation
            })
            .collect::<Vec<_>>()
    );
    assert!(
        measurement
            .stars
            .iter()
            .all(|star| star.x > 0.0 && star.x < 1200.0 && star.y > 0.0 && star.y < 900.0)
    );
}

#[test]
fn analyze_reads_a_fits_file() {
    let directory = TempDir::new();
    let path = directory.join("light.fits");
    FitsWriter
        .write(&field(600, 400, 10, 6, 1.5), &path)
        .unwrap();
    let measurement =
        FrameAnalysis::analyze(&path, None, &ImageFormatRegistry::raw_sensor()).unwrap();
    assert_eq!(measurement.metrics.stars, 60);
}

#[test]
fn analyze_applies_the_override_to_a_mono_fits_without_bayerpat() {
    let directory = TempDir::new();
    let path = directory.join("mono.fits");
    FitsWriter.write(&unlabelled_mosaic(), &path).unwrap();
    let formats = ImageFormatRegistry::raw_sensor();

    let plain = FrameAnalysis::analyze(&path, None, &formats).unwrap();
    assert!((plain.metrics.background - 0.2).abs() < 0.01);
    let overridden = FrameAnalysis::analyze(&path, Some(BayerPattern::Rggb), &formats).unwrap();
    assert!((overridden.metrics.background - (0.1 + 0.2 + 0.4) / 3.0).abs() < 0.01);
}

#[test]
fn metrics_round_trip_through_json() {
    let metrics = FrameMetrics {
        stars: 120,
        fwhm: Some(3.2),
        background: 0.07,
        roundness: Some(1.1),
        signal: Some(4.5),
    };
    let decoded: FrameMetrics =
        serde_json::from_str(&serde_json::to_string(&metrics).unwrap()).unwrap();
    assert_eq!(decoded, metrics);
    let measurement = FrameMeasurement {
        metrics,
        stars: vec![StarMark {
            x: 10.5,
            y: 20.25,
            fwhm: 3.1,
            elongation: 1.05,
        }],
    };
    let decoded: FrameMeasurement =
        serde_json::from_str(&serde_json::to_string(&measurement).unwrap()).unwrap();
    assert_eq!(decoded, measurement);
}
