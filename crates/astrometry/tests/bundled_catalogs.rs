//! Swift: BundledCatalogTests, BundledStarColorsTests, StarColorCatalogTests (the file format), the provider test and the
//! credits. The bundled files are read unchanged from the Swift package's resource folder.

mod common;

use std::sync::Arc;
use std::time::Instant;

use common::{Random, bundled, bundled_colors, resource_dir};
use stack_astrometry::{
    CREDITS_DE, CREDITS_EN, CatalogCoordinate, CatalogError, CatalogStar, DeepSkyType, StarCatalog,
    StarCatalogInfo, StarColor, StarColorCatalog, StarColorCatalogInfo, TYCHO_VALID_COLOR_RANGE,
    credits, encode_star_catalog, encode_star_color_catalog, tycho_temperature_kelvin,
};
use stack_core::CatalogStarColorRegistry;

fn orion() -> CatalogCoordinate {
    CatalogCoordinate::new(83.82, -5.39)
}

// MARK: Bundled star, deep-sky and named-star catalogs

#[test]
fn named_stars_sit_at_their_known_positions() {
    let catalogs = bundled();
    // J2000 positions (SIMBAD / Hipparcos), degrees.
    for (name, ra, dec) in [
        ("Sirius", 101.28716, -16.71612),
        ("Betelgeuse", 88.79294, 7.40706),
        ("Vega", 279.23473, 38.78369),
    ] {
        let star = catalogs.named_stars.star_named(name).unwrap();
        assert!(
            star.coordinate()
                .separation(&CatalogCoordinate::new(ra, dec))
                < 0.01,
            "{name}"
        );
    }
    assert_eq!(
        catalogs
            .named_stars
            .star_named("Polaris")
            .unwrap()
            .display_name("de"),
        "Polarstern"
    );
    assert!(catalogs.named_stars.stars.len() > 400);
}

#[test]
fn andromeda_galaxy_has_its_german_name() {
    let catalogs = bundled();
    let m31 = catalogs.deep_sky.object_named("M 31").unwrap();
    assert_eq!(m31.designation, "NGC 224");
    assert_eq!(m31.german_name.as_deref(), Some("Andromedagalaxie"));
    assert_eq!(m31.kind, DeepSkyType::Galaxy);
    assert!(
        m31.coordinate()
            .separation(&CatalogCoordinate::new(10.6847, 41.2692))
            < 0.01
    );
    assert_eq!(
        catalogs.deep_sky.object_named("M 42").unwrap().designation,
        "NGC 1976"
    );
    assert_eq!(
        catalogs.deep_sky.object_named("m42").unwrap().designation,
        "NGC 1976"
    );
    assert!(
        catalogs
            .deep_sky
            .objects
            .iter()
            .filter(|o| o.messier.is_some())
            .count()
            >= 108
    );
    assert!(catalogs.deep_sky.objects.len() > 10_000);
    // A cone around the Orion nebula finds it, and the Horsehead region next to it.
    let found = catalogs.deep_sky.objects_in_cone(orion(), 0.5);
    assert!(found.iter().any(|o| o.designation == "NGC 1976"));
}

#[test]
fn star_catalog_has_the_expected_size() {
    let stars = &bundled().stars;
    assert!(
        (900_000..=1_300_000).contains(&stars.count),
        "star count {}",
        stars.count
    );
    assert_eq!(stars.info.source_name, "Tycho-2");
    assert_eq!(stars.info.epoch, 2000.0);
    assert_eq!(stars.info.magnitude_limit, 11.0);
    // Nothing fainter than the limit got in (small slack for the V conversion of the last milli-magnitude).
    assert!(
        stars
            .stars_in_cone(orion(), 5.0, f64::INFINITY)
            .iter()
            .all(|s| s.magnitude <= 11.0005)
    );
}

#[test]
fn bundled_stars_contain_the_bright_named_stars() {
    // Every IAU-named star brighter than mag 7 should be there within 3 arcseconds. Stars the source lacks (Tycho-2 is
    // incomplete for the very brightest) are allowed, but only a few.
    let catalogs = bundled();
    let bright: Vec<_> = catalogs
        .named_stars
        .stars
        .iter()
        .filter(|s| s.magnitude < 7.0)
        .collect();
    let missing: Vec<&str> = bright
        .iter()
        .filter(|star| {
            catalogs
                .stars
                .stars_in_cone(star.coordinate(), 3.0 / 3600.0, f64::INFINITY)
                .is_empty()
        })
        .map(|star| star.name.as_str())
        .collect();
    assert!(
        (missing.len() as f64) / (bright.len() as f64) < 0.05,
        "named stars without a catalog star: {missing:?}"
    );
}

#[test]
fn stars_around_an_astro_field_are_plausible() {
    // A 1 degree field in Orion (M 42) holds some tens of stars to mag 11 (the nebula hides the rest).
    let n = bundled()
        .stars
        .stars_in_cone(orion(), 0.5, f64::INFINITY)
        .len();
    assert!((20..=2000).contains(&n), "stars in field: {n}");
}

#[test]
fn loading_budget() {
    // The requirement is under one second on a recent Mac in a release build; the dev profile optimizes this crate too.
    let path = resource_dir().join("stars.sdrstars");
    let started = Instant::now();
    let catalog = StarCatalog::load(&path).unwrap();
    let seconds = started.elapsed().as_secs_f64();
    assert!(catalog.count > 900_000);
    assert!(seconds < 2.0, "loading took {seconds} s");
}

#[test]
fn credits_name_every_source_in_both_languages() {
    let sources = [
        "Tycho-2",
        "Høg",
        "OpenNGC",
        "CC BY-SA 4.0",
        "IAU",
        "Delporte",
        "Roman",
        "VI/42",
        "Casagrande",
        "A&A 512",
    ];
    for needle in sources {
        assert!(CREDITS_EN.contains(needle), "credits miss {needle}");
        // The German text is the same credits in German words: the sources and the licence stay as they are.
        assert!(CREDITS_DE.contains(needle), "German credits miss {needle}");
    }
    assert!(CREDITS_DE.contains("Sternpositionen") && !CREDITS_EN.contains("Sternpositionen"));
    // One German line per English line, so a credit added to one language only is caught.
    assert_eq!(CREDITS_DE.lines().count(), CREDITS_EN.lines().count());
    assert_eq!(credits("de"), CREDITS_DE);
    assert_eq!(credits("en"), CREDITS_EN);
    assert_eq!(credits("fr"), CREDITS_EN);
    let licences = std::fs::read_to_string(resource_dir().join("CATALOG-LICENSES.md")).unwrap();
    for needle in [
        "Tycho-2",
        "OpenNGC",
        "CC BY-SA 4.0",
        "IAU Catalog of Star Names",
        "ShareAlike",
        "Delporte",
        "Roman",
        "VI/42",
        "tycho2-colors.sdrcolors",
        "Casagrande",
        "A&A 512, A54",
    ] {
        assert!(licences.contains(needle), "licences miss {needle}");
    }
    // The files carry their own attribution too.
    let catalogs = bundled();
    assert_eq!(catalogs.deep_sky.info.license, "CC-BY-SA-4.0");
    assert!(catalogs.named_stars.info.source_name.contains("IAU"));
    assert!(!catalogs.stars.info.citation.is_empty() && !catalogs.stars.info.source_url.is_empty());
}

// MARK: The shipped file is read and written unchanged

#[test]
fn rewriting_the_bundled_star_catalog_gives_the_same_bytes() {
    // The strongest check that the reader decodes and the writer encodes exactly what the Swift tool wrote: every star is
    // read from the shipped file, written again (header, grid tables, columns, checksum) and compared byte for byte.
    let original = std::fs::read(resource_dir().join("stars.sdrstars")).unwrap();
    let catalog = StarCatalog::from_bytes(&original).unwrap();
    let mut stars: Vec<CatalogStar> = Vec::with_capacity(catalog.count);
    catalog.for_each_star(|star| stars.push(star));
    assert_eq!(stars.len(), catalog.count);
    let rewritten = encode_star_catalog(&stars, &catalog.info);
    assert_eq!(rewritten.len(), original.len());
    assert!(
        rewritten == original,
        "the rewritten star catalog differs from the shipped file"
    );
}

#[test]
fn rewriting_the_bundled_color_catalog_gives_the_same_bytes() {
    let original = std::fs::read(resource_dir().join("tycho2-colors.sdrcolors")).unwrap();
    let catalog = StarColorCatalog::from_bytes(&original).unwrap();
    let mut stars: Vec<StarColor> = Vec::with_capacity(catalog.count);
    catalog.for_each_star(|star| stars.push(star));
    let rewritten = encode_star_color_catalog(&stars, &catalog.info);
    assert_eq!(rewritten.len(), original.len());
    assert!(
        rewritten == original,
        "the rewritten color catalog differs from the shipped file"
    );
}

// MARK: Bundled star colors

#[test]
fn the_bundled_file_is_the_tycho2_color_catalog() {
    let colors = bundled_colors();
    assert!(colors.info.source_name == "Tycho-2" && colors.info.color_name == "BT-VT");
    assert!(colors.info.epoch == 2000.0 && colors.info.magnitude_limit == 11.0);
    assert!(
        !colors.info.citation.is_empty()
            && !colors.info.license.is_empty()
            && !colors.info.source_url.is_empty()
    );
    // The star catalog holds every Tycho-2 star to V = 11; the color file those of them that have both BT and VT.
    let stars = &bundled().stars;
    assert!(
        (900_000..=1_000_000).contains(&colors.count),
        "color star count {}",
        colors.count
    );
    assert!(
        colors.count <= stars.count && colors.count as f64 > 0.99 * stars.count as f64,
        "{} against {}",
        colors.count,
        stars.count
    );
}

#[test]
fn every_color_star_is_a_star_of_the_star_catalog_with_the_same_magnitude() {
    // The two files are made from the same rows, so a field has the same stars at the same places and magnitudes in both.
    let colors = bundled_colors();
    let stars = &bundled().stars;
    for center in [
        orion(),
        CatalogCoordinate::new(305.0, 40.0),
        CatalogCoordinate::new(192.86, 27.13),
    ] {
        let field = colors.stars_in_cone(center, 3.0);
        let reference = stars.stars_in_cone(center, 3.0, f64::INFINITY);
        assert!(field.len() > 100);
        assert!(
            field.len() as f64 > 0.98 * reference.len() as f64 && field.len() <= reference.len(),
            "{} against {}",
            field.len(),
            reference.len()
        );
        for star in field.iter().take(300) {
            // A close double may have two star catalog entries within the radius; one of them has to be this star.
            let twin = reference.iter().any(|r| {
                r.coordinate().separation(&star.coordinate()) < 0.5 / 3600.0
                    && (r.magnitude - star.magnitude).abs() < 0.002
            });
            assert!(
                twin,
                "no star catalog star of magnitude {} at {}, {}",
                star.magnitude, star.ra_degrees, star.dec_degrees
            );
        }
    }
}

#[test]
fn most_colors_have_a_temperature_and_they_look_like_stars() {
    // A field of the Milky Way in Cygnus: stars to V = 11 are mostly F to K type; their temperatures come out between
    // 4300 and 7700 K.
    let colors: &'static StarColorCatalog = bundled_colors();
    let center = CatalogCoordinate::new(305.0, 40.0);
    let provider = shared_provider(colors);
    let field = provider(305.0, 40.0, 4.0);
    let all = colors.stars_in_cone(center, 4.0);
    assert!(field.len() > 500 && field.len() <= all.len());
    assert!(
        field.len() as f64 > 0.7 * all.len() as f64,
        "{} of {} have a temperature",
        field.len(),
        all.len()
    );
    let mut kelvins: Vec<f64> = field.iter().map(|s| s.temperature_kelvin).collect();
    kelvins.sort_by(f64::total_cmp);
    assert!(kelvins[0] >= 4326.0 && *kelvins.last().unwrap() <= 7641.0);
    let median = kelvins[kelvins.len() / 2];
    assert!(
        (4800.0..=6600.0).contains(&median),
        "median temperature {median} K"
    );
}

/// The provider of the bundled colors; the catalog is shared by the test binary, so a second `Arc` over a reload is used.
fn shared_provider(_colors: &StarColorCatalog) -> stack_core::CatalogStarColorProvider {
    let reloaded = StarColorCatalog::load(resource_dir().join("tycho2-colors.sdrcolors")).unwrap();
    Arc::new(reloaded).star_color_provider()
}

#[test]
fn installing_fills_a_registry_with_the_bundled_colors() {
    let registry = CatalogStarColorRegistry::new();
    assert!(registry.provider().is_none());
    let reloaded = StarColorCatalog::load(resource_dir().join("tycho2-colors.sdrcolors")).unwrap();
    Arc::new(reloaded).install_in(&registry);
    let provider = registry.provider().unwrap();
    assert!(provider(orion().ra_degrees, orion().dec_degrees, 3.0).len() > 100);
    assert!(provider(orion().ra_degrees, orion().dec_degrees, 0.0).len() <= 1);
}

#[test]
fn color_loading_budget() {
    let started = Instant::now();
    let colors = StarColorCatalog::load(resource_dir().join("tycho2-colors.sdrcolors")).unwrap();
    let seconds = started.elapsed().as_secs_f64();
    assert!(colors.count > 900_000);
    assert!(seconds < 2.0, "loading took {seconds} s");
}

// MARK: The color catalog format (synthetic sky)

fn color_info() -> StarColorCatalogInfo {
    StarColorCatalogInfo {
        source_name: "Synthetic".to_string(),
        source_url: "https://example.invalid/stars".to_string(),
        citation: "Nobody 2026".to_string(),
        license: "none".to_string(),
        epoch: 2000.0,
        selection: "synthetic stars".to_string(),
        color_name: "BT-VT".to_string(),
        magnitude_limit: 12.0,
    }
}

/// A random sky; every star is identified by its color (`index / 1000 - 15`, so up to 30 000 stars), including stars at the
/// poles and around RA 0 degrees.
fn synthetic_color_sky(count: usize) -> Vec<StarColor> {
    assert!(count < 30_000);
    let mut random = Random::new(42);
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
            StarColor {
                ra_degrees: if ra < 0.0 { ra + 360.0 } else { ra },
                dec_degrees: dec,
                magnitude: 9.0 + random.range(0.0, 3.0),
                color: i as f64 / 1000.0 - 15.0,
            }
        })
        .collect()
}

fn color_id(star: &StarColor) -> i64 {
    ((star.color + 15.0) * 1000.0).round() as i64
}

fn encoded_colors(sky: &[StarColor]) -> Vec<u8> {
    encode_star_color_catalog(sky, &color_info())
}

#[test]
fn color_round_trip_keeps_info_count_positions_and_colors() {
    let sky = synthetic_color_sky(5_000);
    let data = encoded_colors(&sky);
    let catalog = StarColorCatalog::from_bytes(&data).unwrap();
    assert_eq!(catalog.info, color_info());
    assert_eq!(catalog.format_version, 1);
    assert_eq!(catalog.count, 5_000);
    assert_eq!(catalog.byte_count, data.len());
    let mut decoded = std::collections::HashMap::new();
    catalog.for_each_star(|star| {
        decoded.insert(color_id(&star), star);
    });
    assert_eq!(decoded.len(), 5_000);
    let mut worst = 0.0_f64;
    for star in &sky {
        let d = decoded[&color_id(star)];
        worst = worst.max(star.coordinate().separation(&d.coordinate()));
        assert!((d.magnitude - star.magnitude).abs() < 0.0006);
        assert!((d.color - star.color).abs() < 0.0006);
    }
    assert!(
        worst < 0.1 / 3600.0,
        "worst quantisation error {} arcsec",
        worst * 3600.0
    );
}

#[test]
fn color_encoding_is_independent_of_input_order() {
    let sky = synthetic_color_sky(800);
    let mut reversed = sky.clone();
    reversed.reverse();
    assert_eq!(encoded_colors(&sky), encoded_colors(&reversed));
}

#[test]
fn non_finite_color_stars_are_dropped() {
    let mut sky = synthetic_color_sky(50);
    sky.push(StarColor {
        ra_degrees: f64::NAN,
        dec_degrees: 10.0,
        magnitude: 10.0,
        color: 1.0,
    });
    sky.push(StarColor {
        ra_degrees: 10.0,
        dec_degrees: 10.0,
        magnitude: f64::INFINITY,
        color: 1.0,
    });
    sky.push(StarColor {
        ra_degrees: 10.0,
        dec_degrees: 10.0,
        magnitude: 10.0,
        color: f64::NAN,
    });
    assert_eq!(
        StarColorCatalog::from_bytes(&encoded_colors(&sky))
            .unwrap()
            .count,
        50
    );
}

#[test]
fn color_cone_query_matches_brute_force() {
    let sky = synthetic_color_sky(20_000);
    let catalog = StarColorCatalog::from_bytes(&encoded_colors(&sky)).unwrap();
    let mut everything = Vec::new();
    catalog.for_each_star(|star| everything.push(star));
    assert_eq!(everything.len(), 20_000);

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
    let mut non_empty = 0;
    for (k, center) in centers.iter().enumerate() {
        let radius = [0.5, 2.0, 5.0, 20.0, 60.0, 179.0][k % 6];
        let found: std::collections::HashSet<i64> = catalog
            .stars_in_cone(*center, radius)
            .iter()
            .map(color_id)
            .collect();
        let expected: std::collections::HashSet<i64> = everything
            .iter()
            .filter(|s| s.coordinate().separation(center) <= radius)
            .map(color_id)
            .collect();
        assert_eq!(found, expected, "cone {center:?} r {radius}");
        if !expected.is_empty() {
            non_empty += 1;
        }
    }
    assert!(non_empty > 100);
    assert!(catalog.stars_in_cone(centers[0], -1.0).is_empty());
}

#[test]
fn a_damaged_checksum_is_rejected() {
    let data = encoded_colors(&synthetic_color_sky(500));
    for position in [data.len() - 1, data.len() / 2, 30] {
        let mut damaged = data.clone();
        damaged[position] ^= 0x40;
        assert_eq!(
            StarColorCatalog::from_bytes(&damaged).err(),
            Some(CatalogError::ChecksumMismatch),
            "byte {position}"
        );
    }
}

#[test]
fn a_truncated_color_file_is_rejected_at_every_length() {
    let data = encoded_colors(&synthetic_color_sky(500));
    for length in [0, 3, 7] {
        assert_eq!(
            StarColorCatalog::from_bytes(&data[..length]).err(),
            Some(CatalogError::NotACatalog),
            "length {length}"
        );
    }
    for length in [
        8,
        23,
        24,
        100,
        400,
        data.len() / 2,
        data.len() - 4,
        data.len() - 1,
    ] {
        assert_eq!(
            StarColorCatalog::from_bytes(&data[..length]).err(),
            Some(CatalogError::Truncated),
            "length {length}"
        );
    }
}

#[test]
fn another_version_a_missing_magic_and_appended_bytes_are_rejected() {
    let data = encoded_colors(&synthetic_color_sky(100));
    let mut future = data.clone();
    future[8..12].copy_from_slice(&[2, 0, 0, 0]);
    assert_eq!(
        StarColorCatalog::from_bytes(&future).err(),
        Some(CatalogError::UnsupportedVersion {
            found: 2,
            supported: 1
        })
    );

    let mut wrong_magic = data.clone();
    wrong_magic[0] = 0x58;
    assert_eq!(
        StarColorCatalog::from_bytes(&wrong_magic).err(),
        Some(CatalogError::NotACatalog)
    );

    // A star catalog is another kind of file.
    let star_file = encode_star_catalog(
        &[CatalogStar {
            ra_degrees: 1.0,
            dec_degrees: 1.0,
            magnitude: 5.0,
        }],
        &StarCatalogInfo {
            source_name: "s".to_string(),
            source_url: String::new(),
            citation: String::new(),
            license: String::new(),
            epoch: 2000.0,
            magnitude_limit: 6.0,
        },
    );
    assert_eq!(
        StarColorCatalog::from_bytes(&star_file).err(),
        Some(CatalogError::NotACatalog)
    );

    // The checksum covers every byte to the end of the file, so appended bytes read as damage.
    let mut padded = data;
    padded.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(
        StarColorCatalog::from_bytes(&padded).err(),
        Some(CatalogError::ChecksumMismatch)
    );
}

#[test]
fn an_empty_color_catalog_round_trips() {
    let catalog = StarColorCatalog::from_bytes(&encoded_colors(&[])).unwrap();
    assert_eq!(catalog.count, 0);
    assert!(
        catalog
            .stars_in_cone(CatalogCoordinate::new(10.0, 10.0), 90.0)
            .is_empty()
    );
}

#[test]
fn load_reads_a_file_and_keeps_working_after_it_is_deleted() {
    let data = encoded_colors(&synthetic_color_sky(2_000));
    let path = std::env::temp_dir().join(format!("star-colors-{}.sdrcolors", std::process::id()));
    std::fs::write(&path, data).unwrap();
    let catalog = StarColorCatalog::load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(catalog.count, 2_000);
    assert_eq!(
        catalog
            .stars_in_cone(CatalogCoordinate::new(0.0, 0.0), 179.9)
            .len(),
        2_000
    );
    assert!(StarColorCatalog::load(&path).is_err());
}

#[test]
fn load_rejects_a_file_that_ends_early() {
    let data = encoded_colors(&synthetic_color_sky(2_000));
    let path = std::env::temp_dir().join(format!(
        "star-colors-short-{}.sdrcolors",
        std::process::id()
    ));
    std::fs::write(&path, &data[..data.len() - 1_000]).unwrap();
    let result = StarColorCatalog::load(&path).err();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(result, Some(CatalogError::Truncated));
}

#[test]
fn the_provider_gives_temperatures_and_drops_stars_that_have_none() {
    let stars = [
        StarColor {
            ra_degrees: 100.0,
            dec_degrees: 20.0,
            magnitude: 10.0,
            color: 0.73,
        },
        StarColor {
            ra_degrees: 100.1,
            dec_degrees: 20.1,
            magnitude: 11.0,
            color: 1.0,
        },
        StarColor {
            ra_degrees: 100.2,
            dec_degrees: 19.9,
            magnitude: 11.0,
            color: 1.6,
        }, // too red for the relation
        StarColor {
            ra_degrees: 99.9,
            dec_degrees: 20.05,
            magnitude: 11.0,
            color: 0.1,
        }, // too blue
        StarColor {
            ra_degrees: 250.0,
            dec_degrees: -40.0,
            magnitude: 10.0,
            color: 1.0,
        }, // elsewhere
    ];
    let catalog = StarColorCatalog::from_bytes(&encoded_colors(&stars)).unwrap();
    let provider = Arc::new(catalog).star_color_provider();
    let found = provider(100.0, 20.0, 1.0);
    assert_eq!(found.len(), 2);
    let sun = tycho_temperature_kelvin(0.73).unwrap();
    let other = tycho_temperature_kelvin(1.0).unwrap();
    for star in &found {
        assert!(star.temperature_kelvin == sun || star.temperature_kelvin == other);
        assert!(
            (star.right_ascension_degrees - 100.05).abs() < 0.06
                && (star.declination_degrees - 20.05).abs() < 0.06
        );
    }
    assert!(
        found.iter().any(|s| s.temperature_kelvin == sun)
            && found.iter().any(|s| s.temperature_kelvin == other)
    );
    let near_sun = found.iter().find(|s| s.temperature_kelvin == sun).unwrap();
    assert!(
        (near_sun.right_ascension_degrees - 100.0).abs() < 1e-4
            && (near_sun.declination_degrees - 20.0).abs() < 1e-4
    );
    assert_eq!(provider(250.0, -40.0, 0.5).len(), 1);
    assert!(provider(0.0, 0.0, 1.0).is_empty());
}

// MARK: Tycho color temperature (Casagrande et al. 2010)

#[test]
fn the_suns_colour_gives_the_suns_temperature() {
    // Table 7: (B - V)T = 0.730 for 5777 K. The paper prints the colour to three decimals, 0.001 mag is 2.5 K here.
    let sun = tycho_temperature_kelvin(0.730).unwrap();
    assert!((sun - 5777.0).abs() < 1.5, "{sun} K");
}

#[test]
fn values_of_the_relation() {
    // Computed from the Table 4 coefficients: 5040 / (0.5839 + 0.4 X - 0.0067 X^2).
    for (color, kelvin) in [(0.19, 7640.3), (0.5, 6443.2), (1.0, 5157.6), (1.49, 4326.1)] {
        let value = tycho_temperature_kelvin(color).unwrap();
        assert!(
            (value - kelvin).abs() < 0.1,
            "BT-VT {color}: {value} K, expected {kelvin}"
        );
    }
}

#[test]
fn the_solar_twins_of_table_2_have_the_mean_colour_and_temperature_the_paper_states() {
    // Table 2 of the paper: BT, VT and the IRFM temperature of the ten twins.
    let twins = [
        (9.483, 8.706, 5760.0),
        (8.498, 7.786, 5763.0),
        (8.613, 7.868, 5739.0),
        (9.522, 8.783, 5803.0),
        (9.122, 8.378, 5791.0),
        (8.793, 8.066, 5758.0),
        (9.462, 8.748, 5801.0),
        (10.048, 9.280, 5853.0),
        (9.532, 8.820, 5660.0),
        (9.708, 8.996, 5864.0),
    ];
    let colors: Vec<f64> = twins.iter().map(|t| t.0 - t.1).collect();
    let mean_color = colors.iter().sum::<f64>() / colors.len() as f64;
    let spread = (colors.iter().map(|c| (c - mean_color).powi(2)).sum::<f64>()
        / (colors.len() as f64 - 1.0))
        .sqrt();
    // Table 7, footnote a: 0.735 +- 0.024.
    assert!(
        (mean_color - 0.735).abs() < 0.0005 && (spread - 0.024).abs() < 0.0005,
        "mean {mean_color} sd {spread}"
    );
    // Section 3.2: the mean of the twins' IRFM temperatures is 5779 K.
    assert!((twins.iter().map(|t| t.2).sum::<f64>() / 10.0 - 5779.0).abs() < 0.5);

    // The relation at the twins' colours stays within the paper's scatter (79 K) of the Sun's temperature on average, and
    // each twin within a few sigma of its own IRFM temperature.
    let kelvins: Vec<f64> = colors
        .iter()
        .map(|c| tycho_temperature_kelvin(*c).unwrap())
        .collect();
    let mean_kelvin = kelvins.iter().sum::<f64>() / 10.0;
    assert!((mean_kelvin - 5777.0).abs() < 79.0, "mean {mean_kelvin} K");
    for (k, twin) in kelvins.iter().zip(&twins) {
        assert!(
            (k - twin.2).abs() < 3.0 * 79.0,
            "{}: {k} K against {} K",
            twin.0 - twin.1,
            twin.2
        );
    }
}

/// The colour that gives `kelvin` by bisection; the relation falls as the colour grows.
fn color_for_kelvin(kelvin: f64) -> f64 {
    let (mut low, mut high) = (
        *TYCHO_VALID_COLOR_RANGE.start(),
        *TYCHO_VALID_COLOR_RANGE.end(),
    );
    for _ in 0..60 {
        let mid = (low + high) / 2.0;
        if tycho_temperature_kelvin(mid).unwrap() > kelvin {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) / 2.0
}

#[test]
fn the_reversed_relation_returns_the_solar_colour_and_every_colour() {
    // Table 7 again, the other way: 5777 K at [Fe/H] = 0 is (B - V)T = 0.730.
    assert!((color_for_kelvin(5777.0) - 0.730).abs() < 0.0005);
    for step in 0..=130 {
        let x = 0.19 + f64::from(step) * 0.01;
        let t = tycho_temperature_kelvin(x).unwrap();
        assert!((color_for_kelvin(t) - x).abs() < 1e-9, "BT-VT {x}");
    }
}

#[test]
fn redder_means_cooler_across_the_whole_range() {
    let mut previous = f64::INFINITY;
    for step in 0..=130 {
        let x = 0.19 + f64::from(step) * 0.01;
        let value = tycho_temperature_kelvin(x).unwrap();
        assert!(
            value < previous,
            "not decreasing at BT-VT {x}: {value} after {previous}"
        );
        previous = value;
    }
}

#[test]
fn outside_the_validity_range_there_is_no_temperature() {
    for color in [
        0.18,
        0.0,
        -0.5,
        1.5,
        2.5,
        5.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(tycho_temperature_kelvin(color).is_none(), "BT-VT {color}");
    }
    assert!(tycho_temperature_kelvin(0.19).is_some());
    assert!(tycho_temperature_kelvin(1.49).is_some());
    assert_eq!(
        (
            *TYCHO_VALID_COLOR_RANGE.start(),
            *TYCHO_VALID_COLOR_RANGE.end()
        ),
        (0.19, 1.49)
    );
}

// MARK: Deep-sky and named-star JSON

#[test]
fn the_json_catalogs_are_refused_with_the_right_error() {
    use stack_astrometry::{DeepSkyCatalog, NamedStarCatalog};
    assert_eq!(
        DeepSkyCatalog::from_bytes(b"not json").err(),
        Some(CatalogError::NotACatalog)
    );
    assert_eq!(
        DeepSkyCatalog::from_bytes(br#"{"formatVersion":2,"items":[],"source":{}}"#).err(),
        Some(CatalogError::UnsupportedVersion {
            found: 2,
            supported: 1
        })
    );
    assert!(matches!(
        NamedStarCatalog::from_bytes(br#"{"formatVersion":1,"items":[{"x":1}]}"#).err(),
        Some(CatalogError::Malformed(_))
    ));
}

#[test]
fn the_bundled_json_catalogs_round_trip_through_the_writer() {
    use stack_astrometry::{DeepSkyCatalog, NamedStarCatalog};
    let catalogs = bundled();
    let deep_sky = DeepSkyCatalog::from_bytes(&catalogs.deep_sky.encoded()).unwrap();
    assert_eq!(deep_sky.objects.len(), catalogs.deep_sky.objects.len());
    assert_eq!(deep_sky.info, catalogs.deep_sky.info);
    let m42 = deep_sky.object_named("M 42").unwrap();
    assert_eq!(m42, catalogs.deep_sky.object_named("M 42").unwrap());
    let names = NamedStarCatalog::from_bytes(&catalogs.named_stars.encoded()).unwrap();
    assert_eq!(names.stars.len(), catalogs.named_stars.stars.len());
    assert_eq!(
        names.star_named("sirius"),
        catalogs.named_stars.star_named("Sirius")
    );
}

#[test]
fn deep_sky_display_names_follow_the_language() {
    let mut object =
        stack_astrometry::DeepSkyObject::new("NGC 1976", DeepSkyType::EmissionNebula, 83.8, -5.4);
    object.messier = Some(42);
    assert_eq!(object.short_designation(), "M 42");
    assert_eq!(object.display_name("en"), "M 42");
    object.english_name = Some("Orion Nebula".to_string());
    assert_eq!(object.display_name("de"), "Orion Nebula");
    object.german_name = Some("Orionnebel".to_string());
    assert_eq!(object.display_name("de"), "Orionnebel");
    assert_eq!(object.display_name("en"), "Orion Nebula");
}
