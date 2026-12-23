//! Port of `WCSTests.swift`: projection, geometry, following the pixels, the FITS pixel convention and the keyword list.
//! (The cases that need cropping or resampling of a buffer wait for the tickets that port those operations.)

use std::f64::consts::PI;

use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, SipInverse, Term, Wcs};
use stack_core::{RightAngleTransform, SkyCoordinate};

/// 3.2 arcseconds per pixel around M42, north up and east left in a top-down buffer of 1000 x 800 pixels.
const SCALE: f64 = 3.2 / 3600.0;

fn orion(sip: Option<Sip>) -> Wcs {
    Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: PixelPoint { x: 499.5, y: 399.5 },
        cd: Matrix {
            m11: -SCALE,
            m12: 0.0,
            m21: 0.0,
            m22: -SCALE,
        },
        sip,
    }
}

fn pole_wcs(ra: f64, dec: f64, crpix: f64) -> Wcs {
    Wcs {
        crval: SkyCoordinate::new(ra, dec),
        crpix: PixelPoint { x: crpix, y: crpix },
        cd: Matrix {
            m11: -SCALE,
            m12: 0.0,
            m21: 0.0,
            m22: -SCALE,
        },
        sip: None,
    }
}

fn term(p: u32, q: u32, coefficient: f64) -> Term {
    Term { p, q, coefficient }
}

fn distortion(with_inverse: bool) -> Sip {
    let a = Polynomial::new(
        2,
        vec![term(2, 0, 2e-5), term(1, 1, -3e-5), term(0, 2, 1e-5)],
    );
    let b = Polynomial::new(
        2,
        vec![term(2, 0, -1e-5), term(1, 1, 2.5e-5), term(0, 2, 4e-5)],
    );
    // Rough inverses: the solver refines them, they only have to be near.
    let inverse = with_inverse.then(|| SipInverse {
        ap: Polynomial::new(2, vec![term(2, 0, -2e-5)]),
        bp: Polynomial::new(2, vec![term(0, 2, -4e-5)]),
    });
    Sip { a, b, inverse }
}

fn at(x: f64, y: f64) -> PixelPoint {
    PixelPoint { x, y }
}

fn expect_same(lhs: SkyCoordinate, rhs: SkyCoordinate, tolerance: f64) {
    let separation = lhs.angular_separation(&rhs);
    assert!(
        separation < tolerance,
        "{lhs:?} and {rhs:?} are {separation} degrees apart"
    );
}

fn deg(radians: f64) -> f64 {
    radians * 180.0 / PI
}

fn rad(degrees: f64) -> f64 {
    degrees * PI / 180.0
}

// MARK: Projection

#[test]
fn the_reference_pixel_is_the_reference_position() {
    let wcs = orion(None);
    let sky = wcs.sky_coordinate(wcs.crpix);
    assert!((sky.ra - 83.82).abs() < 1e-12 && (sky.dec - -5.39).abs() < 1e-12);
}

#[test]
fn hundred_pixels_east_land_at_the_tangent_plane_right_ascension() {
    // East is left in a normal picture. On the tangent plane tan(dRA) = xi / cos(dec0) for a point due east of the center.
    let wcs = orion(None);
    let sky = wcs.sky_coordinate(at(wcs.crpix.x - 100.0, wcs.crpix.y));
    let xi = rad(100.0 * SCALE);
    let expected = 83.82 + deg(xi.atan2(rad(-5.39).cos()));
    assert!((sky.ra - expected).abs() < 1e-12);
    // In plain terms: 100 px * 3.2" = 0.0889 degrees, and a degree of right ascension is cos(dec) degrees on the sky.
    assert!(((sky.ra - 83.82) * rad(-5.39).cos() - 0.08889).abs() < 1e-4);
    // The tangent line due east is a great circle: it bends towards the equator, sin dec = sin dec0 / sqrt(1 + xi^2).
    assert!((sky.dec - deg((rad(-5.39).sin() / (1.0 + xi * xi).sqrt()).asin())).abs() < 1e-12);
    assert!(sky.dec > -5.39);
}

#[test]
fn up_is_north_and_right_is_west() {
    let wcs = orion(None);
    let up = wcs.sky_coordinate(at(wcs.crpix.x, wcs.crpix.y - 100.0));
    assert!(up.dec > -5.39 && (up.ra - 83.82).abs() < 1e-9);
    assert!((up.dec - (-5.39 + deg((rad(100.0 * SCALE)).atan()))).abs() < 1e-9);
    let right = wcs.sky_coordinate(at(wcs.crpix.x + 100.0, wcs.crpix.y));
    assert!(right.ra < 83.82);
}

#[test]
fn pixel_and_sky_round_trip_to_a_nanopixel() {
    let wcs = orion(None);
    for (x, y) in [
        (0.0, 0.0),
        (999.0, 799.0),
        (123.456, 654.321),
        (499.5, 399.5),
        (-300.25, 1200.75),
    ] {
        let back = wcs.pixel(wcs.sky_coordinate(at(x, y))).unwrap();
        assert!(
            (back.x - x).abs() < 1e-9 && (back.y - y).abs() < 1e-9,
            "({x}, {y})"
        );
    }
}

#[test]
fn distorted_pixels_round_trip_with_and_without_the_inverse_guess() {
    for with_inverse in [false, true] {
        let wcs = orion(Some(distortion(with_inverse)));
        for (x, y) in [
            (0.0, 0.0),
            (999.0, 799.0),
            (123.456, 654.321),
            (499.5, 399.5),
            (950.0, 20.0),
        ] {
            let back = wcs.pixel(wcs.sky_coordinate(at(x, y))).unwrap();
            assert!(
                (back.x - x).abs() < 1e-9 && (back.y - y).abs() < 1e-9,
                "({x}, {y}) inverse {with_inverse}"
            );
        }
    }
}

#[test]
fn the_distortion_moves_a_pixel_by_its_polynomial() {
    // A_2_0 = 1e-4 turns the offset (100, 50) into (101, 50): the same sky as that pixel without distortion.
    let a = Polynomial::new(2, vec![term(2, 0, 1e-4)]);
    let flat = orion(None);
    let bent = orion(Some(Sip {
        a,
        b: Polynomial::new(2, vec![]),
        inverse: None,
    }));
    let pixel = at(flat.crpix.x + 100.0, flat.crpix.y + 50.0);
    let shifted = at(flat.crpix.x + 101.0, flat.crpix.y + 50.0);
    expect_same(
        bent.sky_coordinate(pixel),
        flat.sky_coordinate(shifted),
        1e-12,
    );
}

#[test]
fn a_field_across_the_pole_round_trips() {
    let wcs = pole_wcs(10.0, 89.9, 500.0);
    // 500 px * 3.2" = 0.44 degrees: the top of this picture is past the pole, on the other side of the sky's meridian.
    let top = wcs.sky_coordinate(at(500.0, 0.0));
    assert!((top.ra - 190.0).abs() < 1e-6 && top.dec > 89.5 && top.dec < 89.7);
    for (x, y) in [
        (500.0, 0.0),
        (0.0, 0.0),
        (1000.0, 0.0),
        (250.0, 100.0),
        (700.0, 900.0),
    ] {
        let back = wcs.pixel(wcs.sky_coordinate(at(x, y))).unwrap();
        assert!(
            (back.x - x).abs() < 1e-9 && (back.y - y).abs() < 1e-9,
            "({x}, {y})"
        );
    }
}

#[test]
fn a_reference_at_the_pole_round_trips() {
    let wcs = pole_wcs(0.0, 90.0, 100.0);
    let sky = wcs.sky_coordinate(at(150.0, 100.0));
    assert!((sky.dec - (90.0 - 50.0 * SCALE)).abs() < 1e-6);
    let back = wcs.pixel(sky).unwrap();
    assert!((back.x - 150.0).abs() < 1e-8 && (back.y - 100.0).abs() < 1e-8);
}

#[test]
fn right_ascension_wraps_around_zero() {
    let wcs = pole_wcs(0.01, 0.0, 500.0);
    // 500 px to the right is west: 0.444 degrees below 0.01, which is 359.57 and not -0.43.
    let west = wcs.sky_coordinate(at(1000.0, 500.0));
    assert!(west.ra > 359.5 && west.ra < 359.6);
    let back = wcs.pixel(west).unwrap();
    assert!((back.x - 1000.0).abs() < 1e-9 && (back.y - 500.0).abs() < 1e-9);
}

#[test]
fn the_far_hemisphere_has_no_pixel() {
    let wcs = orion(None);
    assert!(wcs.pixel(SkyCoordinate::new(83.82 + 180.0, 5.39)).is_none()); // the antipode
    assert!(wcs.pixel(SkyCoordinate::new(83.82 + 90.0, 0.0)).is_none()); // 90 away or more
    assert!(wcs.pixel(SkyCoordinate::new(83.82 + 120.0, 20.0)).is_none());
    assert!(wcs.pixel(SkyCoordinate::new(83.82 + 60.0, 0.0)).is_some());
}

#[test]
fn a_singular_matrix_has_no_sky_to_pixel() {
    let mut wcs = orion(None);
    wcs.cd = Matrix {
        m11: 0.0,
        m12: 0.0,
        m21: 0.0,
        m22: 0.0,
    };
    assert!(wcs.pixel(SkyCoordinate::new(83.82, -5.39)).is_none());
}

#[test]
fn a_matrix_has_a_determinant_an_inverse_and_a_product() {
    let m = Matrix {
        m11: 2.0,
        m12: 1.0,
        m21: 0.0,
        m22: 4.0,
    };
    assert_eq!(m.determinant(), 8.0);
    assert_eq!(m * m.inverse().unwrap(), Matrix::IDENTITY);
    let singular = Matrix {
        m11: 1.0,
        m12: 2.0,
        m21: 2.0,
        m22: 4.0,
    };
    assert_eq!(singular.inverse(), None);
    let infinite = Matrix {
        m11: f64::INFINITY,
        ..Matrix::IDENTITY
    };
    assert_eq!(infinite.inverse(), None);
}

#[test]
fn a_polynomial_keeps_its_terms_sorted_without_zeros() {
    let polynomial = Polynomial::new(
        2,
        vec![
            term(1, 1, 3.0),
            term(0, 2, 0.0),
            term(2, 0, 1.0),
            term(0, 1, 2.0),
        ],
    );
    assert_eq!(
        polynomial.terms(),
        [term(0, 1, 2.0), term(1, 1, 3.0), term(2, 0, 1.0)]
    );
    assert_eq!(polynomial.order(), 2);
    // 2 v + 3 u v + u^2 at (u, v) = (2, 3)
    assert_eq!(polynomial.value(2.0, 3.0), 6.0 + 18.0 + 4.0);
}

// MARK: Geometry

#[test]
fn pixel_scale_is_the_square_root_of_the_pixel_area() {
    assert!((orion(None).pixel_scale() - 3.2).abs() < 1e-12);
    let mut skewed = orion(None);
    skewed.cd = Matrix {
        m11: -SCALE * 2.0,
        m12: 0.0,
        m21: 0.0,
        m22: -SCALE / 2.0,
    };
    assert!((skewed.pixel_scale() - 3.2).abs() < 1e-12);
}

#[test]
fn a_normal_picture_has_north_up_and_is_not_mirrored() {
    assert!(orion(None).rotation_degrees().abs() < 1e-9);
    assert!(!orion(None).is_mirrored());
}

#[test]
fn north_to_the_right_is_minus_ninety_degrees() {
    // North along +x, so east is up: the picture is turned clockwise by 90 degrees, the angle from up to north is -90.
    let mut wcs = orion(None);
    wcs.cd = Matrix {
        m11: 0.0,
        m12: -SCALE,
        m21: SCALE,
        m22: 0.0,
    };
    assert!((wcs.rotation_degrees() - -90.0).abs() < 1e-9);
    assert!(!wcs.is_mirrored());
    let north = wcs.sky_coordinate(at(wcs.crpix.x + 100.0, wcs.crpix.y));
    assert!(north.dec > -5.39 && (north.ra - 83.82).abs() < 1e-9);
}

#[test]
fn a_rotated_picture_reports_its_angle() {
    // The standard matrix -s*I with the pixel directions turned counterclockwise by theta on the screen.
    for degrees in [30.0, -30.0, 90.0, 150.0, -179.0, 10.0] {
        let angle = rad(degrees);
        let mut wcs = orion(None);
        wcs.cd = Matrix {
            m11: -SCALE * angle.cos(),
            m12: SCALE * angle.sin(),
            m21: -SCALE * angle.sin(),
            m22: -SCALE * angle.cos(),
        };
        assert!((wcs.rotation_degrees() - degrees).abs() < 1e-9, "{degrees}");
        assert!((wcs.pixel_scale() - 3.2).abs() < 1e-12 && !wcs.is_mirrored());
    }
}

#[test]
fn a_mirrored_picture_is_recognized_and_keeps_its_rotation() {
    let mut wcs = orion(None);
    wcs.cd = Matrix {
        m11: -SCALE,
        m12: 0.0,
        m21: 0.0,
        m22: SCALE,
    }; // north down, east left
    assert!(wcs.is_mirrored());
    assert!((wcs.rotation_degrees().abs() - 180.0).abs() < 1e-9);
    wcs.cd = Matrix {
        m11: SCALE,
        m12: 0.0,
        m21: 0.0,
        m22: -SCALE,
    }; // north up, east right
    assert!(wcs.is_mirrored());
    assert!(wcs.rotation_degrees().abs() < 1e-9);
}

#[test]
fn field_size_and_center_of_the_image() {
    let wcs = orion(None);
    let (width, height) = wcs.field_size(1000, 800);
    assert!((width - 1000.0 * SCALE).abs() < 1000.0 * SCALE * 1e-4);
    assert!((height - 800.0 * SCALE).abs() < 800.0 * SCALE * 1e-4);
    expect_same(
        wcs.center(1000, 800),
        SkyCoordinate::new(83.82, -5.39),
        1e-12,
    );
    // An odd size has a center pixel of its own.
    expect_same(
        wcs.center(1001, 801),
        wcs.sky_coordinate(at(500.0, 400.0)),
        1e-12,
    );
}

// MARK: Following the pixels

/// What a module must keep true: output pixel (x, y) shows what source pixel `source(x, y)` showed.
fn expect_follows(
    transformed: &Wcs,
    original: &Wcs,
    source: impl Fn(f64, f64) -> (f64, f64),
    comment: &str,
) {
    for (x, y) in [(0.0, 0.0), (3.0, 1.0), (5.0, 3.0), (2.0, 2.0), (-2.0, 7.0)] {
        let from = source(x, y);
        let got = transformed.sky_coordinate(at(x, y));
        let want = original.sky_coordinate(at(from.0, from.1));
        assert!(
            got.angular_separation(&want) < 1e-11,
            "{comment} at ({x}, {y})"
        );
    }
}

#[test]
fn flipping_vertically_keeps_every_stars_position() {
    let wcs = orion(Some(distortion(false)));
    let flipped = wcs.flipped_vertically(800);
    // A star at (100, 250) in the buffer is at (100, 800 - 1 - 250) in the flipped one and has the same sky position.
    expect_same(
        flipped.sky_coordinate(at(100.0, 549.0)),
        wcs.sky_coordinate(at(100.0, 250.0)),
        1e-9,
    );
    assert!(flipped.is_mirrored());
    // The reference pixel moves with the stars.
    assert!((flipped.crpix.y - (799.0 - 399.5)).abs() < 1e-12);
    // Flipping twice is the identity.
    assert_eq!(flipped.flipped_vertically(800), wcs);
}

#[test]
fn every_right_angle_transform_keeps_the_sky() {
    let (width, height) = (6, 4);
    for transform in RightAngleTransform::ALL {
        for sip in [None, Some(distortion(true))] {
            let has_sip = sip.is_some();
            let wcs = orion(sip);
            let result = wcs.transformed(transform, width, height);
            expect_follows(
                &result,
                &wcs,
                |x, y| {
                    let from = transform.source_pixel(x as i64, y as i64, width, height);
                    (from.0 as f64, from.1 as f64)
                },
                &format!("{transform:?} sip {has_sip}"),
            );
            // Pixels outside the image follow the same rule: it is a linear map.
            let far = at(7.0, -3.0);
            let reference = transform.source_pixel(0, 0, width, height);
            let step = transform.source_pixel(1, 0, width, height);
            let step_y = transform.source_pixel(0, 1, width, height);
            let source = at(
                reference.0 as f64
                    + far.x * (step.0 - reference.0) as f64
                    + far.y * (step_y.0 - reference.0) as f64,
                reference.1 as f64
                    + far.x * (step.1 - reference.1) as f64
                    + far.y * (step_y.1 - reference.1) as f64,
            );
            expect_same(
                result.sky_coordinate(far),
                wcs.sky_coordinate(source),
                1e-11,
            );
            // And the sky-to-pixel direction agrees, with the distortion solved.
            let back = result.pixel(wcs.sky_coordinate(source)).unwrap();
            assert!((back.x - far.x).abs() < 1e-8 && (back.y - far.y).abs() < 1e-8);
        }
    }
}

#[test]
fn rotating_a_quarter_turn_turns_the_north_direction() {
    let result = orion(None).transformed(RightAngleTransform::RotateClockwise, 1000, 800);
    // Turned clockwise, north (up before) points to the right: the angle from up to north is -90 degrees.
    assert!((result.rotation_degrees() - -90.0).abs() < 1e-9);
    assert!(!result.is_mirrored());
    assert!((result.pixel_scale() - 3.2).abs() < 1e-12);
}

#[test]
fn cropping_moves_the_reference_pixel() {
    let wcs = orion(Some(distortion(false)));
    let cropped = wcs.cropped(100, 50);
    assert_eq!(cropped.crpix, at(399.5, 349.5));
    expect_follows(&cropped, &wcs, |x, y| (x + 100.0, y + 50.0), "crop");
    assert_eq!(cropped.pixel_scale(), wcs.pixel_scale());
}

#[test]
fn binning_scales_the_pixels_and_keeps_the_block_centers() {
    let wcs = orion(Some(distortion(true)));
    let binned = wcs.binned(2).unwrap();
    assert!((binned.pixel_scale() - 6.4).abs() < 1e-12);
    // New pixel 0 is the mean of old pixels 0 and 1, which sits at 0.5.
    expect_follows(
        &binned,
        &wcs,
        |x, y| (2.0 * x + 0.5, 2.0 * y + 0.5),
        "bin 2",
    );
    expect_follows(
        &wcs.binned(3).unwrap(),
        &wcs,
        |x, y| (3.0 * x + 1.0, 3.0 * y + 1.0),
        "bin 3",
    );
    assert!(wcs.binned(0).is_none());
}

#[test]
fn a_singular_remap_has_no_result() {
    let singular = Matrix {
        m11: 1.0,
        m12: 1.0,
        m21: 1.0,
        m22: 1.0,
    };
    assert!(orion(None).remapped(singular, at(0.0, 0.0)).is_none());
}

// MARK: FITS pixel space

#[test]
fn a_fits_file_counts_from_the_bottom_one_based() {
    // A file of height 800 with CRPIX (500, 400), north up: the reference is the pixel in column 500 (1-based) and
    // 400th row from the bottom, which is row index 800 - 400 = 400 from the top (0-based), column index 499.
    let file = Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: at(500.0, 400.0),
        cd: Matrix {
            m11: -SCALE,
            m12: 0.0,
            m21: 0.0,
            m22: SCALE,
        },
        sip: None,
    };
    let memory = Wcs::from_fits(&file, 800, true);
    assert_eq!(memory.crpix, at(499.0, 400.0));
    // The file's north-up matrix (+scale in CD2_2) is the top-down buffer's matrix with the second column negated.
    assert_eq!(
        memory.cd,
        Matrix {
            m11: -SCALE,
            m12: 0.0,
            m21: 0.0,
            m22: -SCALE
        }
    );
    assert!(!memory.is_mirrored() && memory.rotation_degrees().abs() < 1e-9);
    // The bottom-left pixel of the file (1, 1) is the buffer's last row, first column.
    let in_file = Wcs {
        sip: None,
        ..file.clone()
    };
    expect_same(
        memory.sky_coordinate(at(0.0, 799.0)),
        in_file.sky_coordinate(at(1.0, 1.0)),
        1e-9,
    );
    assert_eq!(memory.for_fits(800, true), file);
}

#[test]
fn a_top_down_file_only_shifts_by_one() {
    let file = Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: at(500.0, 400.0),
        cd: Matrix {
            m11: -SCALE,
            m12: 0.0,
            m21: 0.0,
            m22: -SCALE,
        },
        sip: None,
    };
    let memory = Wcs::from_fits(&file, 800, false);
    assert!(memory.crpix == at(499.0, 399.0) && memory.cd == file.cd);
    assert_eq!(memory.for_fits(800, false), file);
}

#[test]
fn the_sip_coefficients_follow_the_flip() {
    let wcs = orion(Some(distortion(true)));
    let file = wcs.for_fits(800, true);
    // u runs the same way, v the opposite way: A_p_q picks up (-1)^q, B_p_q (-1)^(q+1).
    let (sip, file_sip) = (wcs.sip.as_ref().unwrap(), file.sip.as_ref().unwrap());
    for (memory_term, file_term) in sip.a.terms().iter().zip(file_sip.a.terms()) {
        let sign = if memory_term.q % 2 == 0 { 1.0 } else { -1.0 };
        assert_eq!(file_term.coefficient, memory_term.coefficient * sign);
    }
    for (memory_term, file_term) in sip.b.terms().iter().zip(file_sip.b.terms()) {
        let sign = if memory_term.q % 2 == 0 { -1.0 } else { 1.0 };
        assert_eq!(file_term.coefficient, memory_term.coefficient * sign);
    }
    assert_eq!(Wcs::from_fits(&file, 800, true), wcs);
}

// MARK: Keywords

#[test]
fn recognizes_world_coordinate_keywords() {
    for keyword in [
        "CTYPE1", "CTYPE2", "CRVAL1", "CRPIX2", "CUNIT1", "CDELT1", "CROTA2", "CD1_1", "CD2_2",
        "PC1_2", "PV2_1", "LONPOLE", "RADESYS", "EQUINOX", "A_ORDER", "B_2_0", "AP_1_1",
        "BP_ORDER", "WCSAXES",
    ] {
        assert!(Wcs::is_world_coordinate_keyword(keyword), "{keyword}");
    }
    for keyword in [
        "EXPTIME", "OBJECT", "CD", "CDATE", "A_FACTOR", "B_2", "PCOUNT", "CRPIX", "BAYERPAT",
        "CCD-TEMP", "AIRMASS",
    ] {
        assert!(!Wcs::is_world_coordinate_keyword(keyword), "{keyword}");
    }
}
