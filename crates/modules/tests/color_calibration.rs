//! Port of `ColorCalibrationModuleTests` (ColorModuleTests.swift) and `CatalogColorCalibrationTests`. The Tycho-2 color
//! tests (`BundledStarColorsCalibrationTests`) belong to the astrometry crate, which holds that catalog.
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use std::sync::{Arc, Mutex};

use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{
    CatalogStarColor, CatalogStarColorProvider, CatalogStarColorRegistry, ChannelResponse,
    ImageBuffer, ImageMetadata, ImportedSpectralCurve, ParameterKind, ParameterValue,
    ParameterValues, ProcessingModule, SkyCoordinate, SpectralCurve, StarColorModel, StarDetector,
};
use stack_modules::{ColorCalibrationModule, SpectralCurveLibrary};
use support::{CELL, COLUMNS, ROWS, Random, SyntheticStarField, invalid_parameter_reason};

fn manual_values(
    module: &ColorCalibrationModule,
    mode: &str,
    red: f64,
    green: f64,
    blue: f64,
) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module.parameters());
    values.set("mode", ParameterValue::Choice(mode.to_string()));
    values.set("red", ParameterValue::Number(red));
    values.set("green", ParameterValue::Number(green));
    values.set("blue", ParameterValue::Number(blue));
    values
}

fn values(module: &ColorCalibrationModule, mode: &str) -> ParameterValues {
    manual_values(module, mode, 1.0, 1.0, 1.0)
}

fn expect_close(actual: f32, expected: f32, tolerance: f32, label: &str) {
    assert!(
        (actual - expected).abs() <= tolerance * expected,
        "{label}: {actual} is not within {} % of {expected}",
        tolerance * 100.0
    );
}

fn detected(image: &ImageBuffer) -> usize {
    StarDetector {
        max_stars: 500,
        ..StarDetector::default()
    }
    .detect(image)
    .len()
}

fn stars_module() -> ColorCalibrationModule {
    ColorCalibrationModule::with_catalog_star_colors(None)
}

// Stars mode

#[test]
fn estimated_factors_invert_the_cast() {
    let image = SyntheticStarField::new().make();
    let factors = ColorCalibrationModule::estimate_factors(&image).unwrap();
    expect_close(factors[0], 1.0 / 1.3, 0.03, "red");
    expect_close(factors[1], 1.0, 1e-6, "green");
    expect_close(factors[2], 1.0 / 0.7, 0.03, "blue");
}

#[test]
fn too_few_stars_are_reported_with_the_count_in_the_right_number() {
    let message = |stars: usize| {
        let image = SyntheticStarField {
            normal_stars: stars,
            ..SyntheticStarField::new()
        }
        .make();
        invalid_parameter_reason(ColorCalibrationModule::estimate_factors(&image))
    };
    assert!(
        message(1).starts_with("Only 1 usable star found, at least 5 are needed."),
        "{}",
        message(1)
    );
    assert!(
        message(3).starts_with("Only 3 usable stars found, at least 5 are needed."),
        "{}",
        message(3)
    );
}

#[test]
fn the_average_star_is_neutral_afterwards() {
    let module = stars_module();
    let image = SyntheticStarField::new().make();
    let result = module.apply(&image, &values(&module, "stars")).unwrap();
    let remaining = ColorCalibrationModule::estimate_factors(&result).unwrap();
    expect_close(remaining[0], 1.0, 0.03, "red");
    expect_close(remaining[1], 1.0, 1e-6, "green");
    expect_close(remaining[2], 1.0, 0.03, "blue");
}

#[test]
fn a_neutral_image_needs_no_correction() {
    let image = SyntheticStarField {
        cast: [1.0, 1.0, 1.0],
        ..SyntheticStarField::new()
    }
    .make();
    let factors = ColorCalibrationModule::estimate_factors(&image).unwrap();
    expect_close(factors[0], 1.0, 0.02, "red");
    expect_close(factors[2], 1.0, 0.02, "blue");
}

#[test]
fn saturated_stars_are_ignored() {
    let clean = SyntheticStarField::new().make();
    let with_clipped = SyntheticStarField {
        saturated_stars: 5,
        red_clipped_stars: 5,
        ..SyntheticStarField::new()
    }
    .make();
    // The detector alone does not catch the stars that clip in one channel only: it works on the mean of the channels.
    assert!(detected(&with_clipped) >= detected(&clean) + 5);

    let usable_clean = ColorCalibrationModule::usable_stars(&clean).len();
    let usable_clipped = ColorCalibrationModule::usable_stars(&with_clipped).len();
    assert!(usable_clean >= 15);
    assert_eq!(usable_clipped, usable_clean);

    let factors_clean = ColorCalibrationModule::estimate_factors(&clean).unwrap();
    let factors_clipped = ColorCalibrationModule::estimate_factors(&with_clipped).unwrap();
    for channel in 0..3 {
        assert!((factors_clipped[channel] - factors_clean[channel]).abs() < 1e-5);
    }
}

#[test]
fn a_few_odd_colored_stars_do_not_move_the_factors() {
    let clean = SyntheticStarField::new().make();
    let with_odd = SyntheticStarField {
        odd_colored_stars: 4,
        ..SyntheticStarField::new()
    }
    .make();
    // The odd stars are measured and counted: it is the median that keeps them from deciding the result.
    assert_eq!(
        ColorCalibrationModule::usable_stars(&with_odd).len(),
        ColorCalibrationModule::usable_stars(&clean).len() + 4
    );
    let factors_clean = ColorCalibrationModule::estimate_factors(&clean).unwrap();
    let factors_odd = ColorCalibrationModule::estimate_factors(&with_odd).unwrap();
    expect_close(factors_odd[0], factors_clean[0], 0.01, "red");
    expect_close(factors_odd[2], factors_clean[2], 0.01, "blue");
}

#[test]
fn stars_without_positive_flux_in_a_channel_are_not_counted() {
    let clean = SyntheticStarField::new().make();
    let without_blue = SyntheticStarField {
        stars_without_blue: 3,
        ..SyntheticStarField::new()
    }
    .make();
    // The detector finds them on the mean of the channels, the calibration leaves them out.
    assert!(detected(&without_blue) >= detected(&clean) + 3);
    assert_eq!(
        ColorCalibrationModule::usable_stars(&without_blue).len(),
        ColorCalibrationModule::usable_stars(&clean).len()
    );
}

#[test]
fn manual_factors_are_applied_exactly() {
    let module = stars_module();
    let input = ImageBuffer::new(2, 1, 3, vec![0.2, 0.4, 0.1, 0.3, 0.6, 0.8]).unwrap();
    let result = module
        .apply(&input, &manual_values(&module, "manual", 1.5, 1.0, 0.5))
        .unwrap();
    let expected = [0.2 * 1.5, 0.4 * 1.5, 0.1, 0.3, 0.6 * 0.5, 0.8 * 0.5];
    for (actual, expected) in result.pixels().iter().zip(expected) {
        assert_eq!(*actual, expected);
    }
}

#[test]
fn manual_mode_needs_no_stars() {
    let module = stars_module();
    let input = ImageBuffer::filled(8, 8, 3, 0.2).unwrap();
    let result = module.apply(&input, &values(&module, "manual")).unwrap();
    assert_eq!(result.pixels(), input.pixels());
}

#[test]
fn too_few_stars_throws() {
    let module = stars_module();
    let few = SyntheticStarField {
        normal_stars: 3,
        ..SyntheticStarField::new()
    }
    .make();
    assert!(module.apply(&few, &values(&module, "stars")).is_err());
    let none = ImageBuffer::filled(64, 64, 3, 0.1).unwrap();
    assert!(module.apply(&none, &values(&module, "stars")).is_err());
}

#[test]
fn rejects_mono_images_in_both_modes() {
    let module = stars_module();
    let mono = ImageBuffer::filled(4, 4, 1, 0.1).unwrap();
    assert!(module.apply(&mono, &values(&module, "stars")).is_err());
    assert!(module.apply(&mono, &values(&module, "manual")).is_err());
}

#[test]
fn keeps_pixels_without_data_and_the_metadata() {
    let module = stars_module();
    let mut input = SyntheticStarField::new().make();
    input.metadata = ImageMetadata {
        exposure_time: Some(120.0),
        frame_type: Some(stack_core::FrameType::Light),
        header_cards: [("OBJECT".to_string(), "'M 42'".to_string())].into(),
        ..ImageMetadata::default()
    };
    let plane = input.pixels_per_channel();
    input.pixels_mut()[3] = f32::NAN; // red only, in a corner far from every star
    input.pixels_mut()[plane + 5] = f32::NAN; // green only
    let result = module.apply(&input, &values(&module, "stars")).unwrap();
    assert!(result.pixels()[3].is_nan());
    assert!(result.pixels()[plane + 5].is_nan());
    assert_eq!(
        result
            .pixels()
            .iter()
            .filter(|value| value.is_nan())
            .count(),
        2
    );
    assert_eq!(result.metadata, input.metadata);
    // A pixel with data is scaled, not left alone: the red channel of this cast is brought down.
    assert!(result.pixels()[100] < input.pixels()[100]);
}

// Catalog mode

/// A synthetic RGB field of stars with known temperatures: every star is rendered with the color the model expects for its
/// temperature, multiplied by a known per-channel gain, the distortion the Catalog mode has to find. The catalog lists each
/// star at the sky position the WCS gives its pixel.
struct CatalogStarField {
    gains: [f64; 3],
    normal_stars: usize,
    /// Stars that clip in all channels, listed in the catalog with a correct temperature.
    saturated_stars: usize,
    /// Stars rendered as a 5000 K star but listed with a much higher temperature (a wrong catalog entry).
    outlier_stars: usize,
    response: ChannelResponse,
}

const FIELD_WIDTH: usize = CELL * COLUMNS;
const FIELD_HEIGHT: usize = CELL * ROWS;

/// North up, east left, 2 arcseconds per pixel, rows top-down.
fn field_wcs() -> Wcs {
    Wcs {
        crval: SkyCoordinate::new(150.0, 30.0),
        crpix: PixelPoint { x: 119.5, y: 99.5 },
        cd: Matrix {
            m11: -2.0 / 3600.0,
            m12: 0.0,
            m21: 0.0,
            m22: -2.0 / 3600.0,
        },
        sip: None,
    }
}

impl CatalogStarField {
    fn new() -> CatalogStarField {
        CatalogStarField {
            gains: [1.3, 1.0, 0.7],
            normal_stars: 20,
            saturated_stars: 0,
            outlier_stars: 0,
            response: ChannelResponse::generic_rgb(),
        }
    }

    fn with_response(response: ChannelResponse) -> CatalogStarField {
        CatalogStarField {
            response,
            ..CatalogStarField::new()
        }
    }

    fn make(&self, with_wcs: bool) -> (ImageBuffer, Vec<CatalogStarColor>) {
        let mut generator = Random(5);
        let count = FIELD_WIDTH * FIELD_HEIGHT;
        let mut image = ImageBuffer::filled(FIELD_WIDTH, FIELD_HEIGHT, 3, 0.0).unwrap();
        for index in 0..count {
            let noise = (generator.next() - 0.5) * 0.004;
            for channel in 0..3 {
                image.pixels_mut()[channel * count + index] =
                    ((0.05 + noise) * self.gains[channel]) as f32;
            }
        }
        let mut catalog = Vec::new();
        let total = self.normal_stars + self.saturated_stars + self.outlier_stars;
        assert!(total <= COLUMNS * ROWS);
        let wcs = field_wcs();
        for star in 0..total {
            let center_x =
                ((star % COLUMNS) * CELL + CELL / 2) as f64 + (generator.next() - 0.5) * 8.0;
            let center_y =
                ((star / COLUMNS) * CELL + CELL / 2) as f64 + (generator.next() - 0.5) * 8.0;
            let sigma = 1.4 + generator.next() * 0.4;
            let is_saturated =
                star >= self.normal_stars && star < self.normal_stars + self.saturated_stars;
            let is_outlier = star >= self.normal_stars + self.saturated_stars;
            let rendered_temperature = if is_outlier {
                5000.0
            } else {
                4500.0 + ((star * 7) % 20) as f64 * 250.0
            };
            let listed_temperature = if is_outlier {
                25000.0
            } else {
                rendered_temperature
            };
            let amplitude = if is_saturated {
                3.0
            } else {
                0.08 + 0.02 * (star % 5) as f64
            };
            let ratios =
                StarColorModel::expected_ratios(rendered_temperature, &self.response).unwrap();
            let channel_amplitude = [
                amplitude * ratios.red_over_green * self.gains[0],
                amplitude * self.gains[1],
                amplitude * ratios.blue_over_green * self.gains[2],
            ];
            for y in (center_y as i64 - 12)..=(center_y as i64 + 12) {
                for x in (center_x as i64 - 12)..=(center_x as i64 + 12) {
                    let (dx, dy) = (x as f64 - center_x, y as f64 - center_y);
                    let profile = (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp();
                    for channel in 0..3 {
                        image.pixels_mut()
                            [channel * count + y as usize * FIELD_WIDTH + x as usize] +=
                            (channel_amplitude[channel] * profile) as f32;
                    }
                }
            }
            let sky = wcs.sky_coordinate(PixelPoint {
                x: center_x,
                y: center_y,
            });
            catalog.push(CatalogStarColor {
                right_ascension_degrees: sky.ra,
                declination_degrees: sky.dec,
                temperature_kelvin: listed_temperature,
            });
        }
        if self.saturated_stars > 0 {
            for value in image.pixels_mut() {
                if *value > 1.0 {
                    *value = 1.0;
                }
            }
        }
        if with_wcs {
            image.metadata.wcs = Some(wcs);
        }
        (image, catalog)
    }
}

fn given(catalog: &[CatalogStarColor]) -> CatalogStarColorProvider {
    let catalog = catalog.to_vec();
    Arc::new(move |_, _, _| catalog.clone())
}

fn module_with(catalog: &[CatalogStarColor]) -> ColorCalibrationModule {
    ColorCalibrationModule::with_catalog_star_colors(Some(given(catalog)))
}

fn failure_message(module: &ColorCalibrationModule, image: &ImageBuffer) -> Option<String> {
    match module.apply(image, &values(module, "catalog")) {
        Err(stack_core::ModuleError::InvalidParameter { reason, .. }) => Some(reason),
        _ => None,
    }
}

#[test]
fn the_mode_is_offered_as_a_catalog_choice() {
    let module = ColorCalibrationModule::new();
    let descriptor = module.parameters().iter().find(|p| p.id == "mode").unwrap();
    let ParameterKind::Choice { options } = &descriptor.kind else {
        panic!("mode is not a choice");
    };
    let ids: Vec<&str> = options.iter().map(|option| option.id.as_str()).collect();
    assert_eq!(ids, ["automatic", "stars", "manual", "catalog"]);
    assert_eq!(
        descriptor.default_value,
        ParameterValue::Choice("automatic".into())
    );
}

#[test]
fn automatic_with_a_plate_solution_and_catalog_stars_gives_the_catalog_result() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog);
    let from_catalog = module.apply(&image, &values(&module, "catalog")).unwrap();
    let (automatic, note) = module
        .apply_noting(&image, &values(&module, "automatic"))
        .unwrap();
    assert_eq!(automatic.pixels(), from_catalog.pixels());
    let note = note.unwrap();
    assert!(note.starts_with("Automatic \u{2192} Catalog,"), "{note}");
    assert!(note.ends_with(" stars"), "{note}");
}

#[test]
fn automatic_without_a_plate_solution_gives_the_stars_result() {
    let (image, catalog) = CatalogStarField::new().make(false);
    let module = module_with(&catalog);
    let stars = module.apply(&image, &values(&module, "stars")).unwrap();
    let (automatic, note) = module
        .apply_noting(&image, &values(&module, "automatic"))
        .unwrap();
    assert_eq!(automatic.pixels(), stars.pixels());
    assert_eq!(
        note.as_deref(),
        Some("Automatic \u{2192} Stars (no plate solution)")
    );
}

#[test]
fn automatic_with_fewer_than_five_matched_stars_gives_the_stars_result() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog[..3]);
    let stars = module.apply(&image, &values(&module, "stars")).unwrap();
    let (automatic, note) = module
        .apply_noting(&image, &values(&module, "automatic"))
        .unwrap();
    assert_eq!(automatic.pixels(), stars.pixels());
    assert_eq!(
        note.as_deref(),
        Some("Automatic \u{2192} Stars (too few catalog stars)")
    );
    // The explicit Catalog mode still refuses instead of falling back.
    assert!(failure_message(&module, &image).is_some());
}

#[test]
fn automatic_without_installed_catalog_colors_gives_the_stars_result() {
    let (image, _) = CatalogStarField::new().make(true);
    let module = ColorCalibrationModule::with_catalog_star_colors(None);
    let (automatic, note) = module
        .apply_noting(&image, &values(&module, "automatic"))
        .unwrap();
    let stars = module.apply(&image, &values(&module, "stars")).unwrap();
    assert_eq!(automatic.pixels(), stars.pixels());
    assert_eq!(
        note.as_deref(),
        Some("Automatic \u{2192} Stars (no catalog star colors installed)")
    );
}

#[test]
fn a_saved_stars_step_stays_stars_and_the_explicit_modes_carry_no_note() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog);
    let (stars, stars_note) = module
        .apply_noting(&image, &values(&module, "stars"))
        .unwrap();
    let (from_catalog, catalog_note) = module
        .apply_noting(&image, &values(&module, "catalog"))
        .unwrap();
    assert_ne!(stars.pixels(), from_catalog.pixels());
    assert!(stars_note.is_none() && catalog_note.is_none());
}

#[test]
fn a_star_with_two_catalog_stars_within_the_radius_is_a_blend_and_left_out() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let matched = |catalog: &[CatalogStarColor]| {
        let module = module_with(catalog);
        let (_, note) = module
            .apply_noting(&image, &values(&module, "automatic"))
            .unwrap();
        note.unwrap()
    };
    let clean = matched(&catalog);
    // Eight stars get a second, very hot catalog neighbour at the same position, listed first.
    let mut blended: Vec<CatalogStarColor> = catalog[..8]
        .iter()
        .map(|star| CatalogStarColor {
            temperature_kelvin: 25000.0,
            ..*star
        })
        .collect();
    blended.extend(catalog.iter().copied());
    let with_blends = matched(&blended);
    let count = |note: &str| -> usize {
        note.trim_start_matches("Automatic \u{2192} Catalog, ")
            .trim_end_matches(" stars")
            .parse()
            .unwrap()
    };
    assert_eq!(
        count(&with_blends),
        count(&clean) - 8,
        "{clean} / {with_blends}"
    );
}

#[test]
fn recovers_the_channel_gains_from_the_catalog_colors() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog);
    let factors = module.catalog_factors(&image, None).unwrap();
    assert!(
        (f64::from(factors[0]) * 1.3 - 1.0).abs() < 0.02,
        "red {}",
        factors[0]
    );
    assert_eq!(factors[1], 1.0);
    assert!(
        (f64::from(factors[2]) * 0.7 - 1.0).abs() < 0.02,
        "blue {}",
        factors[2]
    );

    // Applied, the stars have the catalog's colors: nothing is left to correct.
    let result = module.apply(&image, &values(&module, "catalog")).unwrap();
    let remaining = module.catalog_factors(&result, None).unwrap();
    assert!(
        (remaining[0] - 1.0).abs() < 0.03,
        "red left {}",
        remaining[0]
    );
    assert!(
        (remaining[2] - 1.0).abs() < 0.03,
        "blue left {}",
        remaining[2]
    );
}

#[test]
fn a_saturated_star_and_a_wrong_catalog_entry_do_not_change_the_result() {
    let (clean_image, clean_catalog) = CatalogStarField::new().make(true);
    let (dirty_image, dirty_catalog) = CatalogStarField {
        saturated_stars: 2,
        outlier_stars: 2,
        ..CatalogStarField::new()
    }
    .make(true);
    let clean = module_with(&clean_catalog)
        .catalog_factors(&clean_image, None)
        .unwrap();
    let dirty = module_with(&dirty_catalog)
        .catalog_factors(&dirty_image, None)
        .unwrap();
    assert!(
        (f64::from(clean[0]) * 1.3 - 1.0).abs() < 0.02
            && (f64::from(clean[2]) * 0.7 - 1.0).abs() < 0.02,
        "clean factors {clean:?}"
    );
    assert!(
        (dirty[0] / clean[0] - 1.0).abs() < 0.005,
        "red {} vs {}",
        dirty[0],
        clean[0]
    );
    assert!(
        (dirty[2] / clean[2] - 1.0).abs() < 0.005,
        "blue {} vs {}",
        dirty[2],
        clean[2]
    );
}

#[test]
fn asks_the_provider_for_the_field_of_the_image() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let calls: Arc<Mutex<Vec<(f64, f64, f64)>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&calls);
    let module =
        ColorCalibrationModule::with_catalog_star_colors(Some(Arc::new(move |ra, dec, radius| {
            recorder.lock().unwrap().push((ra, dec, radius));
            catalog.clone()
        })));
    module.catalog_factors(&image, None).unwrap();
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    let call = calls[0];
    assert!((call.0 - 150.0).abs() < 0.001 && (call.1 - 30.0).abs() < 0.001);
    // Half the diagonal: sqrt(120^2 + 100^2) pixels at 2 arcseconds.
    let half_diagonal = (120.0_f64 * 120.0 + 100.0 * 100.0).sqrt() * 2.0 / 3600.0;
    assert!(
        call.2 >= half_diagonal - 1e-4 && call.2 < half_diagonal * 1.2,
        "radius {} vs {half_diagonal}",
        call.2
    );
}

#[test]
fn too_few_matched_stars_throw_with_the_count_in_the_right_number() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let message = |stars: usize| failure_message(&module_with(&catalog[..stars]), &image);
    assert!(
        message(1)
            .unwrap()
            .starts_with("Only 1 star of the image matched")
    );
    assert!(
        message(4)
            .unwrap()
            .starts_with("Only 4 stars of the image matched")
    );
}

#[test]
fn an_image_without_world_coordinates_is_refused_not_calibrated_by_stars() {
    let (image, catalog) = CatalogStarField::new().make(false);
    let message = failure_message(&module_with(&catalog), &image).unwrap();
    assert!(message.contains("plate solution"), "{message}");
}

#[test]
fn no_provider_and_an_empty_field_are_reported_clearly() {
    let (image, _) = CatalogStarField::new().make(true);
    // An explicit None: ColorCalibrationModule::new() reads the shared registry.
    let without_provider = failure_message(
        &ColorCalibrationModule::with_catalog_star_colors(None),
        &image,
    )
    .unwrap();
    assert!(
        without_provider.starts_with("No catalog star colors are installed"),
        "{without_provider}"
    );
    let empty = failure_message(&module_with(&[]), &image).unwrap();
    assert!(
        empty.starts_with("The catalog has no star colors for this part of the sky"),
        "{empty}"
    );
}

/// The only test that touches the shared registry; it leaves it empty.
#[test]
fn the_default_module_uses_the_installed_provider_and_a_cleared_registry_gives_the_error_again() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let registry = CatalogStarColorRegistry::shared();
    registry.clear();
    let module = ColorCalibrationModule::new();
    let before = failure_message(&module, &image).unwrap();
    assert!(
        before.starts_with("No catalog star colors are installed"),
        "{before}"
    );

    // The module made before the provider existed sees it: it asks at apply time.
    registry.set(Some(given(&catalog)));
    let calibrated = module.apply(&image, &values(&module, "catalog"));
    let explicit = module_with(&catalog).apply(&image, &values(&module, "catalog"));

    // A provider given to the module wins over the registry, and an explicit None over a filled one.
    let empty_given = failure_message(&module_with(&[]), &image);
    let nil_given = failure_message(
        &ColorCalibrationModule::with_catalog_star_colors(None),
        &image,
    );

    registry.clear();
    let after = failure_message(&module, &image);

    let (calibrated, explicit) = (calibrated.unwrap(), explicit.unwrap());
    assert_eq!(calibrated.pixels(), explicit.pixels());
    assert_ne!(calibrated.pixels(), image.pixels());
    assert!(
        empty_given
            .unwrap()
            .starts_with("The catalog has no star colors for this part of the sky")
    );
    assert!(
        nil_given
            .unwrap()
            .starts_with("No catalog star colors are installed")
    );
    assert!(
        after
            .unwrap()
            .starts_with("No catalog star colors are installed")
    );
}

#[test]
fn mono_images_are_refused() {
    let mono = ImageBuffer::filled(4, 4, 1, 0.1).unwrap();
    let module = module_with(&[]);
    assert!(module.apply(&mono, &values(&module, "catalog")).is_err());
}

#[test]
fn stars_and_manual_modes_never_ask_the_provider_and_behave_as_before() {
    let (image, _) = CatalogStarField::new().make(true);
    let asked = Arc::new(Mutex::new(false));
    let recorder = Arc::clone(&asked);
    let with_provider =
        ColorCalibrationModule::with_catalog_star_colors(Some(Arc::new(move |_, _, _| {
            *recorder.lock().unwrap() = true;
            Vec::new()
        })));
    let plain = ColorCalibrationModule::new();
    let via_plain = plain.apply(&image, &values(&plain, "stars")).unwrap();
    let via_provider = with_provider
        .apply(&image, &values(&with_provider, "stars"))
        .unwrap();
    assert_eq!(via_plain.pixels(), via_provider.pixels());
    assert_ne!(via_plain.pixels(), image.pixels());

    let mut manual = values(&with_provider, "manual");
    manual.set("red", ParameterValue::Number(2.0));
    let doubled = with_provider.apply(&image, &manual).unwrap();
    assert_eq!(doubled.pixels()[7], image.pixels()[7] * 2.0);
    assert!(
        !*asked.lock().unwrap(),
        "the provider was asked outside the Catalog mode"
    );
}

// Camera and filter

fn osc_behind_the_uv_ir_cut() -> ChannelResponse {
    ChannelResponse::with_filters(
        SpectralCurveLibrary::camera("osc-nominal").unwrap(),
        &[SpectralCurveLibrary::filter("uv-ir-cut-nominal")
            .unwrap()
            .clone()],
    )
    .unwrap()
}

fn choosing(camera: &str, filter: &str, mode: &str) -> ParameterValues {
    let mut chosen = values(
        &ColorCalibrationModule::with_catalog_star_colors(None),
        mode,
    );
    chosen.set("camera", ParameterValue::Choice(camera.to_string()));
    chosen.set("filter", ParameterValue::Choice(filter.to_string()));
    chosen
}

#[test]
fn camera_and_filter_are_offered_as_choices_and_the_module_keeps_its_id() {
    let module = ColorCalibrationModule::new();
    assert_eq!(module.id(), "builtin.color-calibration");
    let options_of = |id: &str| {
        let descriptor = module.parameters().iter().find(|p| p.id == id).unwrap();
        let ParameterKind::Choice { options } = &descriptor.kind else {
            panic!("{id} is not a choice");
        };
        (
            options
                .iter()
                .map(|option| option.id.clone())
                .collect::<Vec<_>>(),
            descriptor.default_value.clone(),
        )
    };
    let (cameras, camera_default) = options_of("camera");
    assert_eq!(cameras, ["generic-rgb", "osc-nominal"]);
    assert_eq!(camera_default, ParameterValue::Choice("generic-rgb".into()));
    let (filters, filter_default) = options_of("filter");
    assert_eq!(
        filters,
        [
            "none",
            "uv-ir-cut-nominal",
            "dual-ha-oiii-3nm-nominal",
            "tri-ha-oiii-sii-3nm-nominal"
        ]
    );
    assert_eq!(filter_default, ParameterValue::Choice("none".into()));
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "mode", "camera", "filter", "ownCurve", "red", "green", "blue"
        ]
    );
}

#[test]
fn the_chosen_camera_and_filter_predict_the_star_colors() {
    // The stars are rendered for the nominal color sensor behind the UV/IR-cut; the gains are what the fit has to find.
    let (image, catalog) = CatalogStarField::with_response(osc_behind_the_uv_ir_cut()).make(true);
    let module = module_with(&catalog);
    let right = module
        .catalog_factors(
            &image,
            Some(&choosing("osc-nominal", "uv-ir-cut-nominal", "catalog")),
        )
        .unwrap();
    assert!(
        (f64::from(right[0]) * 1.3 - 1.0).abs() < 0.02,
        "red {}",
        right[0]
    );
    assert!(
        (f64::from(right[2]) * 0.7 - 1.0).abs() < 0.02,
        "blue {}",
        right[2]
    );
    // Without the choice the generic bands are assumed, and the factors are measurably off.
    let generic = module
        .catalog_factors(&image, Some(&choosing("generic-rgb", "none", "catalog")))
        .unwrap();
    assert!(
        (generic[0] / right[0] - 1.0).abs() > 0.03 || (generic[2] / right[2] - 1.0).abs() > 0.03,
        "generic {generic:?} vs {right:?}"
    );
    // Applying runs through the same choice, in the explicit and in the Automatic mode.
    let applied = module
        .apply(
            &image,
            &choosing("osc-nominal", "uv-ir-cut-nominal", "catalog"),
        )
        .unwrap();
    let (automatic, _) = module
        .apply_noting(
            &image,
            &choosing("osc-nominal", "uv-ir-cut-nominal", "automatic"),
        )
        .unwrap();
    assert_eq!(automatic.pixels(), applied.pixels());
    assert_eq!(applied.pixels()[7], image.pixels()[7] * right[0]);
}

#[test]
fn a_narrow_band_filter_reaches_the_prediction() {
    // Behind the dual-band filter the red channel sees only H-alpha and the green one only O III (plus H-alpha): a 3 nm
    // passband that lies between the points of a 5 nm grid.
    let sensor = SpectralCurveLibrary::camera("osc-nominal").unwrap();
    let dual = SpectralCurveLibrary::filter("dual-ha-oiii-3nm-nominal")
        .unwrap()
        .clone();
    let (image, catalog) =
        CatalogStarField::with_response(ChannelResponse::with_filters(sensor, &[dual]).unwrap())
            .make(true);
    let module = module_with(&catalog);
    let factors = module
        .catalog_factors(
            &image,
            Some(&choosing(
                "osc-nominal",
                "dual-ha-oiii-3nm-nominal",
                "catalog",
            )),
        )
        .unwrap();
    assert!(
        (f64::from(factors[0]) * 1.3 - 1.0).abs() < 0.03,
        "red {}",
        factors[0]
    );
    assert!(
        (f64::from(factors[2]) * 0.7 - 1.0).abs() < 0.03,
        "blue {}",
        factors[2]
    );
}

#[test]
fn defaults_and_steps_saved_before_the_choice_replay_the_same() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog);
    let defaults = values(&module, "catalog");
    // A step saved before camera and filter existed has neither key.
    let mut old = ParameterValues::new();
    for (id, value) in defaults.entries() {
        if id != "camera" && id != "filter" {
            old.set(id.clone(), value.clone());
        }
    }
    let via_defaults = module.apply(&image, &defaults).unwrap();
    let via_old = module.apply(&image, &old).unwrap();
    let via_explicit = module
        .apply(&image, &choosing("generic-rgb", "none", "catalog"))
        .unwrap();
    let via_given_response = module_with(&catalog)
        .with_response(ChannelResponse::generic_rgb())
        .apply(&image, &defaults)
        .unwrap();
    assert_eq!(via_defaults.pixels(), via_old.pixels());
    assert_eq!(via_defaults.pixels(), via_explicit.pixels());
    assert_eq!(via_defaults.pixels(), via_given_response.pixels());
    assert_ne!(via_defaults.pixels(), image.pixels());
    // And a different camera does change the result, so the equality above is not a module that ignores the choice.
    let osc = module
        .apply(&image, &choosing("osc-nominal", "none", "catalog"))
        .unwrap();
    assert_ne!(osc.pixels(), via_defaults.pixels());
}

fn own_curve() -> SpectralCurve {
    // A red-blocking filter that passes 0.5 below 600 nm and nothing above.
    SpectralCurve::from_csv("wavelength_nm,transmission\n300,0.5\n599,0.5\n600,0\n1100,0\n")
        .unwrap()
}

#[test]
fn a_filter_curve_of_your_own_is_multiplied_in() {
    let own = own_curve();
    let response =
        ChannelResponse::with_filters(&ChannelResponse::generic_rgb(), std::slice::from_ref(&own))
            .unwrap();
    let (image, catalog) = CatalogStarField::with_response(response).make(true);
    let given_module = module_with(&catalog).with_extra_filters(vec![own]);
    let factors = given_module
        .catalog_factors(&image, Some(&values(&given_module, "catalog")))
        .unwrap();
    assert!(
        (f64::from(factors[0]) * 1.3 - 1.0).abs() < 0.03,
        "red {}",
        factors[0]
    );
    assert!(
        (f64::from(factors[2]) * 0.7 - 1.0).abs() < 0.03,
        "blue {}",
        factors[2]
    );
    let without = module_with(&catalog);
    let plain = without
        .catalog_factors(&image, Some(&values(&without, "catalog")))
        .unwrap();
    assert!(
        (plain[0] / factors[0] - 1.0).abs() > 0.05,
        "plain {plain:?} vs {factors:?}"
    );
}

#[test]
fn an_unknown_choice_or_a_filter_that_blocks_everything_is_refused_with_a_message() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog);
    for unknown in [
        choosing("no-such-camera", "none", "catalog"),
        choosing("generic-rgb", "no-such-filter", "catalog"),
    ] {
        let reason = invalid_parameter_reason(module.apply(&image, &unknown));
        assert!(
            reason.starts_with("This camera or filter is not known"),
            "{reason}"
        );
    }
    let far = SpectralCurve::new(vec![(1200.0, 1.0), (1300.0, 1.0)]).unwrap();
    let blocked = module_with(&catalog).with_extra_filters(vec![far]);
    let reason = invalid_parameter_reason(blocked.apply(&image, &values(&blocked, "catalog")));
    assert!(
        reason.starts_with("The filter does not let light through"),
        "{reason}"
    );
    // The Stars and Manual modes never look at the camera or the filter.
    blocked.apply(&image, &values(&blocked, "stars")).unwrap();
}

// Own curve parameter

fn imported_curve() -> ImportedSpectralCurve {
    ImportedSpectralCurve::with_curve("red-blocking", own_curve())
}

#[test]
fn the_own_curve_is_a_parameter_that_starts_with_none_imported() {
    let module = ColorCalibrationModule::new();
    let descriptor = module
        .parameters()
        .iter()
        .find(|p| p.id == "ownCurve")
        .unwrap();
    assert!(matches!(descriptor.kind, ParameterKind::SpectralCurve));
    assert_eq!(
        descriptor.default_value,
        ParameterValue::SpectralCurve(None)
    );
}

#[test]
fn an_imported_curve_in_the_parameter_gives_the_result_of_the_same_curve_as_extra_filter() {
    let imported = imported_curve();
    let response =
        ChannelResponse::with_filters(&ChannelResponse::generic_rgb(), &[imported.curve().clone()])
            .unwrap();
    let (image, catalog) = CatalogStarField::with_response(response).make(true);
    let via_parameter = module_with(&catalog);
    let mut parameters = values(&via_parameter, "catalog");
    parameters.set(
        "ownCurve",
        ParameterValue::SpectralCurve(Some(imported.clone())),
    );
    let via_extra = module_with(&catalog).with_extra_filters(vec![imported.curve().clone()]);

    let from_parameter = via_parameter.apply(&image, &parameters).unwrap();
    let from_extra = via_extra
        .apply(&image, &values(&via_extra, "catalog"))
        .unwrap();
    let without = via_parameter
        .apply(&image, &values(&via_parameter, "catalog"))
        .unwrap();

    assert_eq!(from_parameter.pixels(), from_extra.pixels());
    // The curve changes the prediction, so the equality is not a module that ignores it.
    assert_ne!(from_parameter.pixels(), without.pixels());
    let factors = via_parameter
        .catalog_factors(&image, Some(&parameters))
        .unwrap();
    assert!(
        (f64::from(factors[0]) * 1.3 - 1.0).abs() < 0.03,
        "red {}",
        factors[0]
    );
    assert!(
        (f64::from(factors[2]) * 0.7 - 1.0).abs() < 0.03,
        "blue {}",
        factors[2]
    );
}

#[test]
fn a_step_saved_without_the_own_curve_key_reads_as_none_imported() {
    let (image, catalog) = CatalogStarField::new().make(true);
    let module = module_with(&catalog);
    let defaults = values(&module, "catalog");
    let mut old = ParameterValues::new();
    for (id, value) in defaults.entries() {
        if id != "ownCurve" {
            old.set(id.clone(), value.clone());
        }
    }
    let via_defaults = module.apply(&image, &defaults).unwrap();
    let via_old = module.apply(&image, &old).unwrap();
    assert_eq!(via_old.pixels(), via_defaults.pixels());
    assert_ne!(via_old.pixels(), image.pixels());
}
