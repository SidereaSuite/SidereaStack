//! Swift: ConstellationTests. The constellation lookup (Delporte 1930 boundaries as tabulated by Roman 1987, equinox B1875)
//! and the precession in front of it.

mod common;

use common::bundled_constellations;
use stack_astrometry::precession::{B1875_JULIAN_DAY, J2000_JULIAN_DAY, precess};
use stack_astrometry::{CatalogError, ConstellationCatalog};
use stack_core::SkyCoordinate;

/// Julian date of the Besselian epoch B1950.0, the equinox of Roman's own test positions.
const B1950_JULIAN_DAY: f64 = 2_433_282.423_5;

fn sky(
    hours: f64,
    minutes: f64,
    seconds: f64,
    degrees: f64,
    arcminutes: f64,
    arcseconds: f64,
) -> SkyCoordinate {
    let sign = if degrees < 0.0 || (degrees == 0.0 && arcminutes < 0.0) {
        -1.0
    } else {
        1.0
    };
    let dec = sign * (degrees.abs() + arcminutes.abs() / 60.0 + arcseconds / 3600.0);
    SkyCoordinate::new((hours + minutes / 60.0 + seconds / 3600.0) * 15.0, dec)
}

/// The bundled table is in B1875 hours and degrees; this asks it directly, with no precession in between.
fn b1875(hours: f64, degrees: f64) -> Option<String> {
    bundled_constellations()
        .constellation_at_equinox(SkyCoordinate::new(hours * 15.0, degrees), B1875_JULIAN_DAY)
        .map(|c| c.abbreviation.clone())
}

fn abbreviation(position: SkyCoordinate) -> Option<String> {
    bundled_constellations()
        .constellation(position)
        .map(|c| c.abbreviation.clone())
}

#[test]
fn famous_objects_are_in_their_constellations() {
    let known = [
        ("M31", sky(0.0, 42.0, 44.3, 41.0, 16.0, 9.0), "And"),
        ("M42", sky(5.0, 35.0, 17.3, -5.0, 23.0, 28.0), "Ori"),
        ("Polaris", sky(2.0, 31.0, 49.1, 89.0, 15.0, 51.0), "UMi"),
        ("Sirius", sky(6.0, 45.0, 8.9, -16.0, 42.0, 58.0), "CMa"),
        ("Acrux", sky(12.0, 26.0, 35.9, -63.0, 5.0, 56.0), "Cru"),
        ("Vega", sky(18.0, 36.0, 56.3, 38.0, 47.0, 1.0), "Lyr"),
        ("Antares", sky(16.0, 29.0, 24.5, -26.0, 25.0, 55.0), "Sco"),
        ("Markab", sky(23.0, 4.0, 45.7, 15.0, 12.0, 19.0), "Peg"),
        ("Alpheratz", sky(0.0, 8.0, 23.3, 29.0, 5.0, 26.0), "And"),
        ("M13", sky(16.0, 41.0, 41.2, 36.0, 27.0, 37.0), "Her"),
        (
            "Omega Centauri",
            sky(13.0, 26.0, 47.3, -47.0, 28.0, 46.0),
            "Cen",
        ),
    ];
    for (name, position, expected) in known {
        assert_eq!(abbreviation(position).as_deref(), Some(expected), "{name}");
    }
}

#[test]
fn the_name_comes_in_both_languages() {
    let catalog = bundled_constellations();
    let orion = catalog
        .constellation(sky(5.0, 35.0, 0.0, -5.0, 23.0, 0.0))
        .unwrap();
    assert!(
        orion.abbreviation == "Ori" && orion.name("en") == "Orion" && orion.name("de") == "Orion"
    );
    let bear = catalog
        .constellation(sky(11.0, 0.0, 0.0, 55.0, 0.0, 0.0))
        .unwrap();
    assert_eq!(bear.abbreviation, "UMa");
    assert_eq!(bear.name("en"), "Ursa Major");
    assert_eq!(bear.name("de"), "Großer Bär");
    // A language without names falls back to English.
    assert_eq!(bear.name("fr"), "Ursa Major");
}

/// The eight positions of Roman's published test input (equinox B1950, hours and degrees) with the constellations of its
/// output.
#[test]
fn romans_published_test_positions_give_his_constellations() {
    let cases = [
        (9.0, 65.0, "UMa"),
        (23.5, -20.0, "Aqr"),
        (5.12, 9.12, "Ori"),
        (9.4555, -19.9, "Hya"),
        (12.8888, 22.0, "Com"),
        (15.6687, -12.1234, "Lib"),
        (19.0, -40.0, "CrA"),
        (6.2222, -81.1234, "Men"),
    ];
    for (hours, degrees, expected) in cases {
        let position = SkyCoordinate::new(hours * 15.0, degrees);
        let found = bundled_constellations().constellation_at_equinox(position, B1950_JULIAN_DAY);
        assert_eq!(
            found.map(|c| c.abbreviation.as_str()),
            Some(expected),
            "RA {hours} h, Dec {degrees}"
        );
    }
}

#[test]
fn a_boundary_belongs_to_the_region_on_its_eastern_and_northern_side() {
    // Table rows (B1875): "0 8 85 Cep" and "8 14.5 86.5 UMi"; at declination 87 the border between them is at 8 h.
    assert_eq!(b1875(7.9999, 87.0).as_deref(), Some("Cep"));
    assert_eq!(b1875(8.0, 87.0).as_deref(), Some("UMi"));
    // The southern border of "0 24 88 UMi": exactly 88 is north of it, just below is not.
    assert_eq!(b1875(3.0, 88.0).as_deref(), Some("UMi"));
    assert_eq!(b1875(3.0, 87.9999).as_deref(), Some("Cep"));
    // The upper right ascension limit is excluded.
    assert_eq!(b1875(22.9999, 86.5).as_deref(), Some("UMi"));
    assert_eq!(b1875(23.0, 86.5).as_deref(), Some("Cep"));
    assert_eq!(b1875(7.9999, 85.0).as_deref(), Some("Cep"));
    assert_eq!(b1875(8.0, 85.0).as_deref(), Some("Cam"));
}

#[test]
fn the_table_wraps_at_zero_hours() {
    // Cepheus fills 23.5833 h to 24 h at declination 66...: both sides of the 0 h line are Cepheus there.
    assert_eq!(b1875(23.9999, 70.0).as_deref(), Some("Cep"));
    assert_eq!(b1875(0.0, 70.0).as_deref(), Some("Cep"));
    // Whatever the catalog's right ascension, an RA of 360 degrees is 0 h, not past the table.
    let wrapped = SkyCoordinate::new(360.0, 70.0);
    assert_eq!(
        bundled_constellations()
            .constellation_at_equinox(wrapped, B1875_JULIAN_DAY)
            .map(|c| c.abbreviation.as_str()),
        Some("Cep")
    );
}

#[test]
fn the_poles_are_in_their_constellations() {
    assert_eq!(b1875(0.0, 90.0).as_deref(), Some("UMi"));
    assert_eq!(b1875(12.0, 90.0).as_deref(), Some("UMi"));
    assert_eq!(b1875(23.9999, 90.0).as_deref(), Some("UMi"));
    let mut hours = 0.0;
    while hours < 24.0 {
        assert_eq!(
            b1875(hours, -90.0).as_deref(),
            Some("Oct"),
            "south pole at {hours} h"
        );
        assert_eq!(
            b1875(hours, -89.5).as_deref(),
            Some("Oct"),
            "south cap at {hours} h"
        );
        hours += 1.5;
    }
    // The J2000 poles precess to somewhere inside the same caps.
    assert_eq!(
        abbreviation(SkyCoordinate::new(200.0, 90.0)).as_deref(),
        Some("UMi")
    );
    assert_eq!(
        abbreviation(SkyCoordinate::new(200.0, -90.0)).as_deref(),
        Some("Oct")
    );
}

#[test]
fn positions_just_either_side_of_zero_hours_in_j2000_agree_with_the_table() {
    // J2000 RA 359.99 and 0.01 degrees at +34: the B1875 right ascension is 1.6 degrees smaller, so both land before 24 h, in
    // the row "23.75 24 31.3333 And".
    assert_eq!(
        abbreviation(SkyCoordinate::new(359.99, 34.0)).as_deref(),
        Some("And")
    );
    assert_eq!(
        abbreviation(SkyCoordinate::new(0.01, 34.0)).as_deref(),
        Some("And")
    );
}

#[test]
fn precessing_forward_through_zero_hours_wraps_the_right_ascension() {
    // B1875 359.9 degrees is 1.6 degrees west of the J2000 equinox's 0 h line, so it comes out at about 1.5, not 361.5.
    let forward = precess(
        SkyCoordinate::new(359.9, 0.0),
        B1875_JULIAN_DAY,
        J2000_JULIAN_DAY,
    );
    assert!((0.0..360.0).contains(&forward.ra));
    assert!((forward.ra - 1.5).abs() < 0.02, "RA {}", forward.ra);
    // And backward it wraps the other way, from just past 0 to just below 360.
    let backward = precess(
        SkyCoordinate::new(0.1, 0.0),
        J2000_JULIAN_DAY,
        B1875_JULIAN_DAY,
    );
    assert!((backward.ra - 358.5).abs() < 0.02, "RA {}", backward.ra);
}

#[test]
fn every_point_of_the_sky_is_in_exactly_one_of_the_88_constellations() {
    let catalog = bundled_constellations();
    let mut seen = std::collections::HashSet::new();
    for ra in 0..360 {
        for dec in -90..=90 {
            let position = SkyCoordinate::new(f64::from(ra), f64::from(dec));
            let found = catalog.constellation(position);
            assert!(found.is_some(), "no constellation at RA {ra}, Dec {dec}");
            if let Some(found) = found {
                seen.insert(found.abbreviation.clone());
            }
        }
    }
    assert_eq!(seen.len(), 88, "found {} constellations", seen.len());
}

#[test]
fn a_broken_table_is_refused() {
    let names = br#"{"constellations":[{"abbreviation":"Ori","en":"Orion","de":"Orion"}]}"#;
    // A row with a constellation that has no name.
    assert!(matches!(
        ConstellationCatalog::new(" 0.0000 24.0000 -90.0000 Xyz\n", names),
        Err(CatalogError::Malformed(_))
    ));
    // A row that is not four fields.
    assert!(matches!(
        ConstellationCatalog::new(" 0.0000 24.0000 Ori\n", names),
        Err(CatalogError::Malformed(_))
    ));
    // A table that leaves the south pole uncovered.
    assert!(matches!(
        ConstellationCatalog::new(" 0.0000 24.0000 -80.0000 Ori\n", names),
        Err(CatalogError::Malformed(_))
    ));
}

#[test]
fn precession_from_j2000_to_b1875_moves_an_equator_point_by_the_known_rates() {
    // At RA 0 h, Dec 0 the general precession in right ascension is m = 3.075 s/yr (46.1"/yr) and in declination
    // n = 20.04"/yr; 124.9986 Julian years back from J2000 to B1875 is 1.6 degrees west and 0.7 degrees south.
    let moved = precess(
        SkyCoordinate::new(0.0, 0.0),
        J2000_JULIAN_DAY,
        B1875_JULIAN_DAY,
    );
    assert!((moved.ra - (360.0 - 1.600)).abs() < 0.01, "RA {}", moved.ra);
    assert!((moved.dec - (-0.696)).abs() < 0.01, "Dec {}", moved.dec);
    // Six hours on, declination is unchanged to first order and right ascension still moves by m.
    let six_hours = precess(
        SkyCoordinate::new(90.0, 0.0),
        J2000_JULIAN_DAY,
        B1875_JULIAN_DAY,
    );
    assert!(
        (six_hours.ra - (90.0 - 1.600)).abs() < 0.01,
        "RA {}",
        six_hours.ra
    );
    assert!(six_hours.dec.abs() < 0.01, "Dec {}", six_hours.dec);
}

#[test]
fn precession_is_reversible_and_neutral_for_the_same_equinox() {
    let start = SkyCoordinate::new(83.82, -5.39);
    let same = precess(start, J2000_JULIAN_DAY, J2000_JULIAN_DAY);
    assert!(start.angular_separation(&same) < 1e-9);
    let there = precess(start, J2000_JULIAN_DAY, B1875_JULIAN_DAY);
    assert!(start.angular_separation(&there) > 1.0);
    let back = precess(there, B1875_JULIAN_DAY, J2000_JULIAN_DAY);
    assert!(start.angular_separation(&back) < 1e-6);
}
