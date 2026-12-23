//! Swift: StarCatalogTests, CatalogCoordinateTests.

mod common;

use std::collections::{HashMap, HashSet};

use common::Random;
use stack_astrometry::{
    CatalogCoordinate, CatalogError, CatalogStar, StarCatalog, StarCatalogInfo, crc32,
    encode_star_catalog,
};

fn test_info() -> StarCatalogInfo {
    StarCatalogInfo {
        source_name: "Synthetic".to_string(),
        source_url: "https://example.invalid/sky".to_string(),
        citation: "Nobody 2026".to_string(),
        license: "none".to_string(),
        epoch: 2000.0,
        magnitude_limit: 12.0,
    }
}

/// A random sky with every star identifiable by its magnitude (`index / 1000`), including stars at the poles and around
/// RA 0 degrees.
fn synthetic_sky(count: usize, seed: u64) -> Vec<CatalogStar> {
    let mut random = Random::new(seed);
    (0..count)
        .map(|i| {
            let (ra, dec) = match i % 10 {
                0 => (random.range(0.0, 360.0), random.range(89.0, 90.0)),
                1 => (random.range(0.0, 360.0), random.range(-90.0, -89.0)),
                2 => (random.range(-1.5, 1.5), random.range(-60.0, 60.0)),
                _ => (
                    random.range(0.0, 360.0),
                    random.range(-1.0, 1.0).asin().to_degrees(),
                ),
            };
            CatalogStar {
                ra_degrees: if ra < 0.0 { ra + 360.0 } else { ra },
                dec_degrees: dec,
                magnitude: i as f64 / 1000.0,
            }
        })
        .collect()
}

fn id(star: &CatalogStar) -> i64 {
    (star.magnitude * 1000.0).round() as i64
}

fn encoded(sky: &[CatalogStar]) -> Vec<u8> {
    encode_star_catalog(sky, &test_info())
}

#[test]
fn round_trip_keeps_info_count_and_positions() {
    let sky = synthetic_sky(5_000, 42);
    let catalog = StarCatalog::from_bytes(&encoded(&sky)).unwrap();
    assert_eq!(catalog.info, test_info());
    assert_eq!(catalog.format_version, 1);
    assert_eq!(catalog.count, 5_000);

    let mut decoded: HashMap<i64, CatalogStar> = HashMap::new();
    catalog.for_each_star(|star| {
        decoded.insert(id(&star), star);
    });
    assert_eq!(decoded.len(), 5_000);
    let mut worst = 0.0_f64;
    for star in &sky {
        let d = decoded[&id(star)];
        worst = worst.max(star.coordinate().separation(&d.coordinate()));
        assert!((d.magnitude - star.magnitude).abs() < 0.0006);
    }
    // The requirement is 0.1 arcsecond; the format gives about a third of that.
    assert!(
        worst < 0.1 / 3600.0,
        "worst quantisation error {} arcsec",
        worst * 3600.0
    );
}

#[test]
fn encoding_is_independent_of_input_order() {
    let sky = synthetic_sky(800, 42);
    let mut reversed = sky.clone();
    reversed.reverse();
    assert_eq!(encoded(&sky), encoded(&reversed));
}

#[test]
fn cone_query_matches_brute_force() {
    let sky = synthetic_sky(20_000, 42);
    let catalog = StarCatalog::from_bytes(&encoded(&sky)).unwrap();
    let mut random = Random::new(7);
    let mut centers = vec![
        CatalogCoordinate::new(0.0, 90.0),
        CatalogCoordinate::new(200.0, -90.0),
        CatalogCoordinate::new(0.2, 0.0),
        CatalogCoordinate::new(359.9, 10.0),
        CatalogCoordinate::new(45.0, 89.5),
        CatalogCoordinate::new(270.0, -89.7),
    ];
    for _ in 0..150 {
        centers.push(CatalogCoordinate::new(
            random.range(0.0, 360.0),
            random.range(-1.0, 1.0).asin().to_degrees(),
        ));
    }
    let mut checked = 0;
    for (k, center) in centers.iter().enumerate() {
        let radius = [0.05, 0.5, 2.0, 7.0, 25.0][k % 5];
        let limit = if k % 3 == 0 { 12.0 } else { f64::INFINITY };
        let found: HashSet<i64> = catalog
            .stars_in_cone(*center, radius, limit)
            .iter()
            .map(id)
            .collect();
        // Stars within a quantisation error of the edge may go either way.
        let margin = 0.2 / 3600.0;
        let sure: HashSet<i64> = sky
            .iter()
            .filter(|s| {
                s.coordinate().separation(center) <= radius - margin && s.magnitude <= limit
            })
            .map(id)
            .collect();
        let possible: HashSet<i64> = sky
            .iter()
            .filter(|s| {
                s.coordinate().separation(center) <= radius + margin && s.magnitude <= limit + 0.001
            })
            .map(id)
            .collect();
        assert!(
            sure.is_subset(&found),
            "cone {k} at {center:?} r={radius} lost {} stars",
            sure.difference(&found).count()
        );
        assert!(
            found.is_subset(&possible),
            "cone {k} at {center:?} r={radius} returned {} stars outside",
            found.difference(&possible).count()
        );
        checked += sure.len();
    }
    assert!(
        checked > 500,
        "the test cones should contain stars, otherwise they test nothing"
    );
}

#[test]
fn whole_sky_cone_returns_everything() {
    let catalog = StarCatalog::from_bytes(&encoded(&synthetic_sky(3_000, 42))).unwrap();
    let all = catalog.stars_in_cone(CatalogCoordinate::new(12.0, 34.0), 180.0, f64::INFINITY);
    assert_eq!(all.len(), 3_000);
}

#[test]
fn magnitude_limit_cuts_faint_stars() {
    // magnitudes 0 ... 3
    let catalog = StarCatalog::from_bytes(&encoded(&synthetic_sky(3_000, 42))).unwrap();
    let bright = catalog.stars_in_cone(CatalogCoordinate::new(0.0, 0.0), 180.0, 1.0);
    assert_eq!(bright.len(), 1_001); // indices 0 ... 1000
    assert!(bright.iter().all(|s| s.magnitude <= 1.0005));
}

#[test]
fn empty_catalog_answers_empty() {
    let catalog = StarCatalog::from_bytes(&encoded(&[])).unwrap();
    assert_eq!(catalog.count, 0);
    assert!(
        catalog
            .stars_in_cone(CatalogCoordinate::new(1.0, 1.0), 10.0, f64::INFINITY)
            .is_empty()
    );
}

// MARK: Damaged files

#[test]
fn flipped_bit_is_a_checksum_error() {
    let mut data = encoded(&synthetic_sky(500, 42));
    let position = data.len() - 20;
    data[position] ^= 0x04;
    assert_eq!(
        StarCatalog::from_bytes(&data).err(),
        Some(CatalogError::ChecksumMismatch)
    );
}

#[test]
fn other_format_version_is_refused_with_both_versions() {
    let mut data = encoded(&synthetic_sky(100, 42));
    data[8] = 2;
    let error = StarCatalog::from_bytes(&data).err().unwrap();
    assert_eq!(
        error,
        CatalogError::UnsupportedVersion {
            found: 2,
            supported: 1
        }
    );
    let message = error.to_string();
    assert!(message.contains('2') && message.contains('1'));
}

#[test]
fn foreign_data_is_not_a_catalog() {
    assert_eq!(
        StarCatalog::from_bytes(b"hello, this is not a catalog").err(),
        Some(CatalogError::NotACatalog)
    );
    assert_eq!(
        StarCatalog::from_bytes(&[]).err(),
        Some(CatalogError::NotACatalog)
    );
}

#[test]
fn truncated_file_is_detected() {
    let data = encoded(&synthetic_sky(500, 42));
    assert_eq!(
        StarCatalog::from_bytes(&data[..20]).err(),
        Some(CatalogError::Truncated)
    );
    // Cut inside the star arrays: the sizes no longer add up (the checksum is checked first and fails).
    assert_eq!(
        StarCatalog::from_bytes(&data[..data.len() - 100]).err(),
        Some(CatalogError::ChecksumMismatch)
    );
}

#[test]
fn crc_matches_the_standard_check_value() {
    // CRC-32 of "123456789" is 0xCBF43926 (zlib / PNG).
    assert_eq!(crc32::checksum(b"123456789", 0), 0xCBF4_3926);
    // The slicing-by-8 loop and the byte loop agree: 25 bytes take three 8-byte steps and a tail.
    let long = b"123456789ABCDEFGHIJKLMNOP";
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in long {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    assert_eq!(crc32::checksum(long, 0), !crc);
}

#[test]
fn a_catalog_loads_from_a_file_path() {
    let path =
        std::env::temp_dir().join(format!("stack-astrometry-{}.sdrstars", std::process::id()));
    std::fs::write(&path, encoded(&synthetic_sky(200, 42))).unwrap();
    let catalog = StarCatalog::load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(catalog.count, 200);
    assert!(matches!(
        StarCatalog::load(&path),
        Err(CatalogError::Io { .. })
    ));
}

// MARK: Coordinates

#[test]
fn separation_of_known_pairs() {
    let a = CatalogCoordinate::new(10.0, 0.0);
    assert!((a.separation(&CatalogCoordinate::new(11.0, 0.0)) - 1.0).abs() < 1e-12);
    assert!(
        (CatalogCoordinate::new(0.0, 90.0).separation(&CatalogCoordinate::new(123.0, -90.0))
            - 180.0)
            .abs()
            < 1e-9
    );
    // Tiny distances stay accurate (a plain acos formula loses them): 1 arcsecond in declination.
    assert!(
        (a.separation(&CatalogCoordinate::new(10.0, 1.0 / 3600.0)) - 1.0 / 3600.0).abs() < 1e-12
    );
    // 359.5 and 0.5 degrees are one degree apart at the equator.
    assert!(
        (CatalogCoordinate::new(359.5, 0.0).separation(&CatalogCoordinate::new(0.5, 0.0)) - 1.0)
            .abs()
            < 1e-12
    );
}

#[test]
fn init_normalizes_right_ascension_and_clamps_declination() {
    assert_eq!(CatalogCoordinate::new(-10.0, 0.0).ra_degrees, 350.0);
    assert_eq!(CatalogCoordinate::new(725.0, 0.0).ra_degrees, 5.0);
    assert_eq!(CatalogCoordinate::new(0.0, 95.0).dec_degrees, 90.0);
}

#[test]
fn unit_vector_round_trips() {
    for (ra, dec) in [
        (0.0, 0.0),
        (101.287, -16.716),
        (359.99, 89.9),
        (180.0, -90.0),
    ] {
        let c = CatalogCoordinate::new(ra, dec);
        let back = CatalogCoordinate::from_unit_vector(c.unit_vector());
        assert!(c.separation(&back) < 1e-9);
        let v = c.unit_vector();
        assert!(((v.x * v.x + v.y * v.y + v.z * v.z) - 1.0).abs() < 1e-12);
    }
}
