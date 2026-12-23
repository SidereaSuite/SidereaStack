//! Swift: PlateSolverTests and PlateSolverFieldTests. Solves synthetic fields cut from the real bundled catalog.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::field::{FieldOptions, HEIGHT, SyntheticField, WIDTH, field_wcs, noise_stars};
use common::{angle_difference, bundled};
use stack_astrometry::{
    PlateSolution, PlateSolveFailure, PlateSolver, SolveControl, SolveHints, SolveOptions,
};
use stack_core::wcs::{Polynomial, Sip, Term, Wcs};
use stack_core::{ImageMetadata, SkyCoordinate};

fn solver() -> PlateSolver {
    PlateSolver::new(Arc::clone(&bundled().stars))
}

fn options(time_limit: f64) -> SolveOptions {
    SolveOptions {
        time_limit,
        ..SolveOptions::default()
    }
}

fn solve_with(
    solver: &PlateSolver,
    field: &SyntheticField,
    hints: &SolveHints,
    options: &SolveOptions,
) -> Result<PlateSolution, PlateSolveFailure> {
    solver.solve(
        &field.stars,
        WIDTH,
        HEIGHT,
        hints,
        options,
        &SolveControl::default(),
    )
}

/// Checks centre (arcminute), scale (percent), rotation (degrees) and mirroring against the truth.
fn expect_solved(solution: &PlateSolution, truth: &Wcs) {
    let truth_center = truth.center(WIDTH, HEIGHT);
    let center = solution.wcs.center(WIDTH, HEIGHT);
    let off = center.angular_separation(&truth_center);
    assert!(off < 1.0 / 60.0, "centre off by {} arcmin", off * 60.0);
    assert!(
        (solution.pixel_scale / truth.pixel_scale() - 1.0).abs() < 0.01,
        "scale {} vs {}",
        solution.pixel_scale,
        truth.pixel_scale()
    );
    assert!(
        angle_difference(solution.wcs.rotation_degrees(), truth.rotation_degrees()) < 0.1,
        "rotation {} vs {}",
        solution.wcs.rotation_degrees(),
        truth.rotation_degrees()
    );
    assert_eq!(solution.wcs.is_mirrored(), truth.is_mirrored());
}

fn hints_for(
    field: &SyntheticField,
    offset_degrees: f64,
    radius: f64,
    scale_factor: f64,
) -> SolveHints {
    let center = field.truth.center(WIDTH, HEIGHT);
    let scale = field.truth.pixel_scale();
    SolveHints {
        pointing: Some(SkyCoordinate::new(
            center.ra + offset_degrees / center.dec.to_radians().cos().max(0.05),
            (center.dec + 0.3).min(90.0),
        )),
        pointing_radius_degrees: radius,
        pixel_scale_arcsec: Some((scale / scale_factor)..=(scale * scale_factor)),
    }
}

fn orion(scale: f64, rotation: f64, mirrored: bool, seed: u64) -> SyntheticField {
    let wcs = field_wcs(
        SkyCoordinate::new(83.8, -5.4),
        scale,
        rotation,
        mirrored,
        None,
    );
    SyntheticField::make(
        &bundled().stars,
        wcs,
        &FieldOptions {
            seed,
            ..FieldOptions::default()
        },
    )
}

fn field(
    center: SkyCoordinate,
    scale: f64,
    rotation: f64,
    mirrored: bool,
    seed: u64,
    sip: Option<Sip>,
    count: usize,
) -> SyntheticField {
    let wcs = field_wcs(center, scale, rotation, mirrored, sip);
    SyntheticField::make(
        &bundled().stars,
        wcs,
        &FieldOptions {
            count,
            seed,
            ..FieldOptions::default()
        },
    )
}

fn solve_hinted(
    field: &SyntheticField,
    center: SkyCoordinate,
    radius: f64,
    options: &SolveOptions,
) -> Result<PlateSolution, PlateSolveFailure> {
    let scale = field.truth.pixel_scale();
    let hints = SolveHints {
        pointing: Some(center),
        pointing_radius_degrees: radius,
        pixel_scale_arcsec: Some((scale / 2.0)..=(scale * 2.0)),
    };
    solve_with(&solver(), field, &hints, options)
}

// MARK: Ordinary fields

#[test]
fn solves_orion_with_hints() {
    let f = orion(2.4, 25.0, false, 1);
    let solution = solve_with(
        &solver(),
        &f,
        &hints_for(&f, 1.5, 4.0, 2.0),
        &options(120.0),
    )
    .unwrap();
    expect_solved(&solution, &f.truth);
    assert!(solution.used_hints);
    assert!(solution.matched_stars >= 20);
    assert!(solution.rms_arcsec < 2.0);
    assert!(solution.wcs.sip.is_none());
}

#[test]
fn solves_a_mirrored_orion_with_hints() {
    let f = orion(2.4, -140.0, true, 2);
    let solution = solve_with(
        &solver(),
        &f,
        &hints_for(&f, 1.5, 4.0, 2.0),
        &options(120.0),
    )
    .unwrap();
    expect_solved(&solution, &f.truth);
    assert!(solution.wcs.is_mirrored());
}

#[test]
fn solves_orion_blind_with_a_scale_range() {
    let f = orion(6.0, 80.0, false, 3);
    let hints = SolveHints {
        pixel_scale_arcsec: Some(4.0..=9.0),
        ..SolveHints::default()
    };
    let solution = solve_with(&solver(), &f, &hints, &options(120.0)).unwrap();
    expect_solved(&solution, &f.truth);
    assert!(!solution.used_hints);
}

#[test]
fn solves_without_any_hint_across_the_whole_default_scale_range() {
    // No pointing and no scale: the solver searches the whole sky over the default scale range (0.5 ... 30 "/px). A field
    // of 40 stars keeps it short; 12 "/px puts the truth inside the range, away from both ends, so it is the default
    // range that has to carry the solve.
    let wcs = field_wcs(SkyCoordinate::new(83.8, -5.4), 12.0, 80.0, false, None);
    let f = SyntheticField::make(
        &bundled().stars,
        wcs,
        &FieldOptions {
            count: 40,
            seed: 3,
            ..FieldOptions::default()
        },
    );
    let solution = solve_with(&solver(), &f, &SolveHints::default(), &options(120.0)).unwrap();
    expect_solved(&solution, &f.truth);
    assert!(!solution.used_hints);
    assert!(PlateSolver::DEFAULT_SCALE_RANGE.contains(&solution.pixel_scale));
}

// MARK: Special skies

#[test]
fn solves_near_the_pole() {
    let center = SkyCoordinate::new(40.0, 89.0);
    let f = field(center, 4.0, 60.0, false, 4, None, 120);
    let solution = solve_hinted(&f, SkyCoordinate::new(100.0, 88.2), 3.0, &options(120.0)).unwrap();
    expect_solved(&solution, &f.truth);
}

#[test]
fn solves_across_right_ascension_zero() {
    let center = SkyCoordinate::new(359.9, 22.0);
    let f = field(center, 4.0, -30.0, true, 6, None, 120);
    let solution = solve_hinted(&f, SkyCoordinate::new(1.5, 22.5), 3.0, &options(120.0)).unwrap();
    expect_solved(&solution, &f.truth);
}

#[test]
fn solves_wide_fields() {
    for (scale, center) in [
        (6.0, SkyCoordinate::new(120.0, 20.0)),
        (9.6, SkyCoordinate::new(300.0, 30.0)),
    ] {
        let f = field(center, scale, 100.0, false, 8, None, 150);
        let hint = SkyCoordinate::new(center.ra + 2.0, center.dec - 1.0);
        let solution = solve_hinted(&f, hint, 6.0, &options(120.0)).unwrap();
        expect_solved(&solution, &f.truth);
    }
}

#[test]
fn solves_about_one_degree() {
    // 1 x 0.7 degrees in Orion holds some 35 catalog stars: about the smallest field that solves reliably in an average sky.
    let center = SkyCoordinate::new(83.8, -5.4);
    let f = field(center, 1.2, 5.0, false, 4, None, 120);
    let solution = solve_hinted(&f, center, 2.0, &options(120.0)).unwrap();
    expect_solved(&solution, &f.truth);
}

#[test]
fn a_half_degree_field_has_too_few_catalog_stars() {
    // 0.5 x 0.33 degrees: about 9 catalog stars even in Orion, too few for four-star patterns that survive missing stars.
    let center = SkyCoordinate::new(83.8, -5.4);
    let f = field(center, 0.5, 5.0, false, 4, None, 120);
    let result = solve_hinted(
        &f,
        center,
        1.0,
        &SolveOptions {
            time_limit: 60.0,
            blind_fallback: false,
            ..SolveOptions::default()
        },
    );
    match result {
        Ok(_) => panic!("a 0.5 degree field should not solve"),
        Err(failure) => assert!(
            failure.reason() == "no-match" || failure.reason() == "not-enough-stars",
            "{failure}"
        ),
    }
}

// MARK: Distortion

fn test_sip() -> Sip {
    // About 3.4 pixels of second-order distortion at the corners.
    Sip {
        a: Polynomial::new(
            2,
            vec![
                Term {
                    p: 2,
                    q: 0,
                    coefficient: 1.5e-6,
                },
                Term {
                    p: 1,
                    q: 1,
                    coefficient: -0.8e-6,
                },
            ],
        ),
        b: Polynomial::new(
            2,
            vec![
                Term {
                    p: 0,
                    q: 2,
                    coefficient: 1.2e-6,
                },
                Term {
                    p: 1,
                    q: 1,
                    coefficient: 0.6e-6,
                },
            ],
        ),
        inverse: None,
    }
}

#[test]
fn fits_a_sip_distortion_and_lowers_the_residual() {
    let center = SkyCoordinate::new(83.8, -5.4);
    let f = field(center, 5.0, 12.0, false, 12, Some(test_sip()), 200);
    let with_sip = solve_hinted(&f, center, 3.0, &options(120.0)).unwrap();
    let plain = solve_hinted(
        &f,
        center,
        3.0,
        &SolveOptions {
            time_limit: 120.0,
            fit_distortion: false,
            ..SolveOptions::default()
        },
    )
    .unwrap();
    assert!(with_sip.wcs.sip.is_some());
    assert!(plain.wcs.sip.is_none());
    assert!(with_sip.matched_stars >= 25);
    assert!(
        with_sip.rms_arcsec < 0.7 * plain.rms_arcsec,
        "rms with SIP {}, plain {}",
        with_sip.rms_arcsec,
        plain.rms_arcsec
    );
    // The distorted solution predicts the corners much better than the plain one.
    let corner = stack_core::wcs::PixelPoint {
        x: 2900.0,
        y: 1900.0,
    };
    let truth_sky = f.truth.sky_coordinate(corner);
    assert!(
        with_sip
            .wcs
            .sky_coordinate(corner)
            .angular_separation(&truth_sky)
            * 3600.0
            < 2.5 * 5.0
    );
    expect_solved(&with_sip, &f.truth);
}

#[test]
fn plain_fields_stay_without_distortion() {
    let center = SkyCoordinate::new(83.8, -5.4);
    let f = field(center, 5.0, 12.0, false, 13, None, 200);
    let solution = solve_hinted(&f, center, 3.0, &options(120.0)).unwrap();
    assert!(solution.wcs.sip.is_none());
}

// MARK: Failures

#[test]
fn random_stars_do_not_match() {
    let hints = SolveHints {
        pointing: Some(SkyCoordinate::new(83.8, -5.4)),
        pointing_radius_degrees: 3.0,
        pixel_scale_arcsec: Some(1.5..=4.0),
    };
    let result = solver().solve(
        &noise_stars(80, 9),
        WIDTH,
        HEIGHT,
        &hints,
        &SolveOptions {
            time_limit: 120.0,
            blind_fallback: false,
            ..SolveOptions::default()
        },
        &SolveControl::default(),
    );
    match result {
        Err(failure @ PlateSolveFailure::NoMatch { quads_tried }) => {
            assert!(quads_tried > 100, "{quads_tried} quads");
            assert_eq!(failure.reason(), "no-match");
        }
        other => panic!("random stars must not solve: {other:?}"),
    }
}

#[test]
fn five_stars_are_not_enough() {
    let result = solver().solve(
        &noise_stars(5, 9),
        WIDTH,
        HEIGHT,
        &SolveHints::default(),
        &SolveOptions::default(),
        &SolveControl::default(),
    );
    let failure = result.unwrap_err();
    assert_eq!(failure, PlateSolveFailure::NotEnoughStars { found: 5 });
    assert_eq!(failure.reason(), "not-enough-stars");
    assert!(failure.to_string().contains('5'));
}

#[test]
fn blended_and_non_finite_stars_do_not_count() {
    // Ten stars on top of each other are one star after the blend filter; non-finite ones are dropped.
    let mut stars = noise_stars(6, 9);
    for i in 0..10 {
        stars.push(stack_astrometry::DetectedStar {
            x: 500.0 + f64::from(i) * 0.1,
            y: 500.0,
            flux: 1.0,
        });
    }
    stars.push(stack_astrometry::DetectedStar {
        x: f64::NAN,
        y: 1.0,
        flux: 1.0,
    });
    let result = solver().solve(
        &stars,
        WIDTH,
        HEIGHT,
        &SolveHints::default(),
        &SolveOptions::default(),
        &SolveControl::default(),
    );
    assert_eq!(
        result.unwrap_err(),
        PlateSolveFailure::NotEnoughStars { found: 6 + 1 }
    );
}

#[test]
fn a_cancelled_solve_stops_quickly() {
    let cancel = AtomicBool::new(true);
    let started = std::time::Instant::now();
    let result = solver().solve(
        &noise_stars(60, 9),
        WIDTH,
        HEIGHT,
        &SolveHints::default(),
        &options(120.0),
        &SolveControl {
            cancel: Some(&cancel),
            progress: None,
        },
    );
    let failure = result.unwrap_err();
    assert_eq!(failure, PlateSolveFailure::Cancelled);
    assert_eq!(failure.reason(), "cancelled");
    assert!(started.elapsed().as_secs_f64() < 3.0);
}

#[test]
fn cancelling_a_running_solve_stops_it() {
    let solver = solver();
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    // Noise never matches, so the blind search would keep building and walking bands until the time limit. The progress
    // callback fires once the first band is built and the search is under way; cancelling from there must stop the solve at
    // a later checkpoint.
    let progress = |value: f64| {
        if value > 0.0 {
            cancel.store(true, Ordering::Relaxed);
        }
    };
    let result = solver.solve(
        &noise_stars(60, 9),
        WIDTH,
        HEIGHT,
        &SolveHints::default(),
        &options(60.0),
        &SolveControl {
            cancel: Some(&cancel),
            progress: Some(&progress),
        },
    );
    assert_eq!(result.unwrap_err(), PlateSolveFailure::Cancelled);
    // It had started (a band was built) but did not go on to build the rest.
    assert!(solver.bands_built() >= 1);
    assert!(
        solver.bands_built() <= 2,
        "built {} bands",
        solver.bands_built()
    );
    assert!(started.elapsed().as_secs_f64() < 30.0);
}

#[test]
fn a_tiny_time_limit_times_out() {
    let f = orion(2.4, 25.0, false, 1);
    let result = solve_with(
        &solver(),
        &f,
        &hints_for(&f, 1.5, 4.0, 2.0),
        &options(0.001),
    );
    let failure = result.unwrap_err();
    assert_eq!(failure, PlateSolveFailure::TimedOut);
    assert_eq!(failure.reason(), "timed-out");
}

// MARK: Hints

#[test]
fn hints_make_the_solve_cheaper() {
    let f = field(
        SkyCoordinate::new(120.0, 20.0),
        12.0,
        40.0,
        false,
        14,
        None,
        150,
    );
    let scale = f.truth.pixel_scale();
    let center = f.truth.center(WIDTH, HEIGHT);
    let range = (scale / 1.3)..=(scale * 1.3);
    let hinted = solve_with(
        &solver(),
        &f,
        &SolveHints {
            pointing: Some(center),
            pointing_radius_degrees: 3.0,
            pixel_scale_arcsec: Some(range.clone()),
        },
        &options(120.0),
    )
    .unwrap();
    let blind = solve_with(
        &solver(),
        &f,
        &SolveHints {
            pixel_scale_arcsec: Some(range),
            ..SolveHints::default()
        },
        &options(120.0),
    )
    .unwrap();
    assert!(hinted.used_hints);
    assert!(!blind.used_hints);
    // Counts, not clocks: they do not depend on how busy the machine is. A patch around the pointing offers far fewer
    // catalog quads than the whole sky, so far fewer candidates need testing.
    assert!(
        hinted.candidates_checked * 2 <= blind.candidates_checked,
        "hinted {} candidates vs blind {}",
        hinted.candidates_checked,
        blind.candidates_checked
    );
    expect_solved(&hinted, &f.truth);
    expect_solved(&blind, &f.truth);
}

#[test]
fn a_wrong_pointing_falls_back_to_the_blind_search() {
    let f = field(
        SkyCoordinate::new(120.0, 20.0),
        12.0,
        40.0,
        false,
        14,
        None,
        150,
    );
    let scale = f.truth.pixel_scale();
    let center = f.truth.center(WIDTH, HEIGHT);
    let wrong = SkyCoordinate::new(center.ra + 40.0, center.dec);
    let solver = solver();
    let hints = SolveHints {
        pointing: Some(wrong),
        pointing_radius_degrees: 3.0,
        pixel_scale_arcsec: Some((scale / 1.3)..=(scale * 1.3)),
    };
    let solution = solve_with(&solver, &f, &hints, &options(120.0)).unwrap();
    assert!(!solution.used_hints);
    expect_solved(&solution, &f.truth);
    // Without the fallback the wrong hint is a failure.
    let strict = SolveOptions {
        time_limit: 120.0,
        blind_fallback: false,
        ..SolveOptions::default()
    };
    assert!(matches!(
        solve_with(&solver, &f, &hints, &strict),
        Err(PlateSolveFailure::NoMatch { .. })
    ));
}

#[test]
fn a_second_solve_reuses_the_index() {
    let f = orion(2.4, 25.0, false, 21);
    let solver = solver();
    solve_with(&solver, &f, &hints_for(&f, 1.5, 4.0, 2.0), &options(120.0)).unwrap();
    let built_after_first = solver.bands_built();
    assert!(built_after_first > 0);
    solve_with(&solver, &f, &hints_for(&f, 1.5, 4.0, 2.0), &options(120.0)).unwrap();
    assert_eq!(solver.bands_built(), built_after_first);
    solver.clear_caches();
    solve_with(&solver, &f, &hints_for(&f, 1.5, 4.0, 2.0), &options(120.0)).unwrap();
    assert!(solver.bands_built() > built_after_first);
}

#[test]
fn hints_from_metadata() {
    let metadata = ImageMetadata {
        pointing: Some(SkyCoordinate::new(83.8, -5.4)),
        focal_length: Some(500.0),
        pixel_size: Some(3.76),
        ..ImageMetadata::default()
    };
    let hints = SolveHints::from_metadata(&metadata, 2.0, 15.0);
    assert_eq!(hints.pointing, metadata.pointing);
    let expected = 206.265 * 3.76 / 500.0;
    let range = hints.pixel_scale_arcsec.unwrap();
    assert!((range.start() - expected / 2.0).abs() < 1e-12);
    assert!((range.end() - expected * 2.0).abs() < 1e-12);
    assert!(
        SolveHints::from_metadata(&ImageMetadata::default(), 2.0, 15.0)
            .pixel_scale_arcsec
            .is_none()
    );
}
