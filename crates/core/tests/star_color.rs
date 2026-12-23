//! Port of `StarColorModelTests`, `CatalogColorFitTests` and `CatalogStarColorRegistryTests`.

use std::sync::Arc;

use stack_core::{
    CatalogFitError, CatalogFitStar, CatalogStarColor, CatalogStarColorRegistry, ChannelResponse,
    MINIMUM_STARS, SpectralCurve, StarColorModel, StarColorRatios, fit_catalog_colors,
};

/// hc / k_B in nm · K (CODATA 2018).
const SECOND_RADIATION: f64 = 1.438776877e7;

fn triangle(at: f64) -> SpectralCurve {
    SpectralCurve::new(vec![(at - 5.0, 0.0), (at, 1.0), (at + 5.0, 0.0)]).unwrap()
}

fn boxed(from: f64, to: f64) -> SpectralCurve {
    SpectralCurve::new(vec![(from, 1.0), (to, 1.0)]).unwrap()
}

/// Photon flux of a black body per unit wavelength up to a constant.
fn photon_flux(wavelength: f64, temperature: f64) -> f64 {
    wavelength.powf(-4.0) / (SECOND_RADIATION / (wavelength * temperature)).exp_m1()
}

/// The integral of curve times photon flux by the midpoint rule with 0.002 nm panels; shares no code with the model.
fn reference_integral(curve: &SpectralCurve, temperature: f64) -> f64 {
    let panel = 0.002;
    let first = curve.samples().first().unwrap().0;
    let last = curve.samples().last().unwrap().0;
    let count = ((last - first) / panel).round() as usize;
    let mut sum = 0.0;
    for index in 0..count {
        let wavelength = first + (index as f64 + 0.5) * (last - first) / count as f64;
        sum += curve.value_at_nm(wavelength) * photon_flux(wavelength, temperature);
    }
    sum * (last - first) / count as f64
}

#[test]
fn a_triangle_on_a_grid_wavelength_gives_the_integral_of_its_own_shape() {
    let (red, green, blue) = (triangle(650.0), triangle(550.0), triangle(450.0));
    let response = ChannelResponse::new(red.clone(), green.clone(), blue.clone());
    for temperature in [3500.0, 5778.0, 9000.0, 15000.0] {
        let ratios = StarColorModel::expected_ratios(temperature, &response).unwrap();
        let expected_red =
            reference_integral(&red, temperature) / reference_integral(&green, temperature);
        let expected_blue =
            reference_integral(&blue, temperature) / reference_integral(&green, temperature);
        assert!(
            (ratios.red_over_green / expected_red - 1.0).abs() < 1e-9,
            "red at {temperature} K"
        );
        assert!(
            (ratios.blue_over_green / expected_blue - 1.0).abs() < 1e-9,
            "blue at {temperature} K"
        );
    }
}

#[test]
fn narrow_passbands_between_the_old_grid_points_are_integrated_exactly() {
    // Three 3 nm boxes, none containing a multiple of 5 nm (H-alpha, O III, blue). The old 5 nm grid found no sample in the
    // red and blue box. Hand-computed values at 5000 K, see StarColorModelTests.swift.
    let response = ChannelResponse::new(
        boxed(656.0, 659.0),
        boxed(499.0, 502.0),
        boxed(451.0, 454.0),
    );
    let ratios = StarColorModel::expected_ratios(5000.0, &response).unwrap();
    assert!(
        (ratios.red_over_green / 1.33771 - 1.0).abs() < 1e-4,
        "{}",
        ratios.red_over_green
    );
    assert!(
        (ratios.blue_over_green / 0.81216 - 1.0).abs() < 1e-4,
        "{}",
        ratios.blue_over_green
    );
    for temperature in [3500.0, 5000.0, 5778.0, 9000.0] {
        let result = StarColorModel::expected_ratios(temperature, &response).unwrap();
        let expected_red = reference_integral(&response.red, temperature)
            / reference_integral(&response.green, temperature);
        let expected_blue = reference_integral(&response.blue, temperature)
            / reference_integral(&response.green, temperature);
        assert!(
            (result.red_over_green / expected_red - 1.0).abs() < 1e-9,
            "red at {temperature} K"
        );
        assert!(
            (result.blue_over_green / expected_blue - 1.0).abs() < 1e-9,
            "blue at {temperature} K"
        );
    }
}

#[test]
fn a_passband_that_hits_one_grid_point_by_chance_is_not_weighted_by_the_point_count() {
    let narrow = ChannelResponse::new(
        boxed(653.0, 656.0),
        boxed(499.0, 502.0),
        boxed(451.0, 454.0),
    );
    let wide = ChannelResponse::new(
        boxed(652.0, 659.0),
        boxed(499.0, 502.0),
        boxed(451.0, 454.0),
    );
    let narrow_ratio = StarColorModel::expected_ratios(5000.0, &narrow)
        .unwrap()
        .red_over_green;
    let wide_ratio = StarColorModel::expected_ratios(5000.0, &wide)
        .unwrap()
        .red_over_green;
    assert!(
        (wide_ratio / narrow_ratio - 7.0 / 3.0).abs() < 0.02,
        "{}",
        wide_ratio / narrow_ratio
    );
}

#[test]
fn identical_curves_give_equal_channels() {
    let flat = || SpectralCurve::new(vec![(300.0, 1.0), (1100.0, 1.0)]).unwrap();
    let ratios =
        StarColorModel::expected_ratios(6000.0, &ChannelResponse::new(flat(), flat(), flat()))
            .unwrap();
    assert!((ratios.red_over_green - 1.0).abs() < 1e-12);
    assert!((ratios.blue_over_green - 1.0).abs() < 1e-12);
}

#[test]
fn hotter_stars_are_bluer() {
    let ratios: Vec<StarColorRatios> = [3000.0, 4500.0, 6000.0, 8000.0, 12000.0, 25000.0]
        .iter()
        .map(|&t| StarColorModel::expected_ratios(t, &ChannelResponse::generic_rgb()).unwrap())
        .collect();
    for pair in ratios.windows(2) {
        assert!(pair[1].blue_over_green > pair[0].blue_over_green);
        assert!(pair[1].red_over_green < pair[0].red_over_green);
    }
}

#[test]
fn rejects_temperatures_and_responses_that_give_no_ratio() {
    let generic = ChannelResponse::generic_rgb();
    assert!(StarColorModel::expected_ratios(0.0, &generic).is_none());
    assert!(StarColorModel::expected_ratios(-5.0, &generic).is_none());
    assert!(StarColorModel::expected_ratios(f64::NAN, &generic).is_none());
    // A green curve outside 300...1100 nm collects nothing.
    let outside = SpectralCurve::new(vec![(1200.0, 1.0), (1300.0, 1.0)]).unwrap();
    let response = ChannelResponse::new(generic.red.clone(), outside, generic.blue.clone());
    assert!(StarColorModel::expected_ratios(6000.0, &response).is_none());
}

#[test]
fn the_generic_response_is_three_overlapping_bands_in_the_right_order() {
    let peak = |curve: &SpectralCurve| {
        curve
            .samples()
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
    };
    let response = ChannelResponse::generic_rgb();
    assert!(peak(&response.blue) < peak(&response.green));
    assert!(peak(&response.green) < peak(&response.red));
    assert!(response.green.value_at_nm(500.0) > 0.2 && response.green.value_at_nm(580.0) > 0.2);
}

// CatalogColorFit

fn stars(count: usize, gains: [f64; 3], noise: f64) -> Vec<CatalogFitStar> {
    (0..count)
        .map(|index| {
            let step = (index % 7) as f64;
            let expected = StarColorRatios {
                red_over_green: 0.8 + 0.1 * step,
                blue_over_green: 1.6 - 0.15 * step,
            };
            let wobble = |phase: f64| 1.0 + noise * (index as f64 * phase).sin();
            let green = 1000.0 + 50.0 * index as f64;
            CatalogFitStar {
                measured_red: green * expected.red_over_green * gains[0] * wobble(1.7) / gains[1],
                measured_green: green,
                measured_blue: green * expected.blue_over_green * gains[2] * wobble(2.9) / gains[1],
                expected,
            }
        })
        .collect()
}

fn unit_ratios() -> StarColorRatios {
    StarColorRatios {
        red_over_green: 1.0,
        blue_over_green: 1.0,
    }
}

#[test]
fn recovers_the_gains_of_an_exact_field() {
    let result = fit_catalog_colors(&stars(20, [1.3, 1.0, 0.7], 0.0)).unwrap();
    assert!(
        (result.red_factor * 1.3 - 1.0).abs() < 1e-9,
        "{}",
        result.red_factor
    );
    assert!(
        (result.blue_factor * 0.7 - 1.0).abs() < 1e-9,
        "{}",
        result.blue_factor
    );
    assert_eq!(result.stars_used, 20);
    assert_eq!(result.stars_rejected, 0);
}

#[test]
fn outliers_are_clipped_and_do_not_move_the_result() {
    let mut field = stars(30, [1.3, 1.0, 0.7], 0.02);
    let clean = fit_catalog_colors(&field).unwrap();
    for index in 0..4 {
        field.push(CatalogFitStar {
            measured_red: 3000.0,
            measured_green: 1000.0,
            measured_blue: f64::from(300 + 700 * index),
            expected: unit_ratios(),
        });
    }
    let result = fit_catalog_colors(&field).unwrap();
    assert!(
        result.stars_rejected >= 4,
        "rejected {}",
        result.stars_rejected
    );
    assert!((result.red_factor / clean.red_factor - 1.0).abs() < 0.005);
    assert!((result.blue_factor / clean.blue_factor - 1.0).abs() < 0.005);
    assert!((result.red_factor * 1.3 - 1.0).abs() < 0.02);
    assert!((result.blue_factor * 0.7 - 1.0).abs() < 0.02);
}

#[test]
fn stars_with_no_usable_flux_are_skipped_not_counted() {
    let mut field = stars(6, [1.2, 1.0, 0.9], 0.0);
    let star = |red: f64, green: f64, blue: f64| CatalogFitStar {
        measured_red: red,
        measured_green: green,
        measured_blue: blue,
        expected: unit_ratios(),
    };
    field.push(star(0.0, 10.0, 5.0));
    field.push(star(5.0, -1.0, 5.0));
    field.push(star(f64::NAN, 1.0, 5.0));
    let result = fit_catalog_colors(&field).unwrap();
    assert_eq!(result.stars_used, 6);
    // Skipped stars are not counted as rejected either.
    assert_eq!(result.stars_rejected, 0);
    assert!((result.red_factor * 1.2 - 1.0).abs() < 1e-9);
}

#[test]
fn too_few_stars_is_an_error() {
    assert_eq!(MINIMUM_STARS, 5);
    assert_eq!(
        fit_catalog_colors(&stars(4, [1.3, 1.0, 0.7], 0.0)),
        Err(CatalogFitError::TooFewStars {
            count: 4,
            needed: 5
        })
    );
    assert_eq!(
        fit_catalog_colors(&[]),
        Err(CatalogFitError::TooFewStars {
            count: 0,
            needed: 5
        })
    );
}

// CatalogStarColorRegistry (own instances: tests run in parallel, `shared` belongs to the module tests).

fn sample_star() -> CatalogStarColor {
    CatalogStarColor {
        right_ascension_degrees: 10.0,
        declination_degrees: 20.0,
        temperature_kelvin: 5800.0,
    }
}

#[test]
fn the_registry_starts_empty_and_hands_back_what_was_set() {
    let registry = CatalogStarColorRegistry::new();
    assert!(registry.provider().is_none());
    registry.set(Some(Arc::new(|_, _, _| vec![sample_star()])));
    let provider = registry.provider().unwrap();
    assert_eq!(provider(0.0, 0.0, 1.0), vec![sample_star()]);
}

#[test]
fn clear_and_set_none_remove_the_provider_and_a_second_set_replaces_it() {
    let registry = CatalogStarColorRegistry::new();
    registry.set(Some(Arc::new(|_, _, _| vec![sample_star()])));
    registry.clear();
    assert!(registry.provider().is_none());
    registry.set(Some(Arc::new(|_, _, _| vec![sample_star()])));
    registry.set(None);
    assert!(registry.provider().is_none());
    registry.set(Some(Arc::new(|_, _, _| vec![])));
    registry.set(Some(Arc::new(|_, _, _| vec![sample_star(), sample_star()])));
    assert_eq!(registry.provider().unwrap()(0.0, 0.0, 1.0).len(), 2);
}

#[test]
fn the_shared_instance_is_one() {
    assert!(std::ptr::eq(
        CatalogStarColorRegistry::shared(),
        CatalogStarColorRegistry::shared()
    ));
}

#[test]
fn concurrent_sets_and_reads_are_safe() {
    let registry = Arc::new(CatalogStarColorRegistry::new());
    let handles: Vec<_> = (0..4)
        .map(|worker| {
            let registry = Arc::clone(&registry);
            std::thread::spawn(move || {
                for index in 0..500 {
                    match (index + worker) % 3 {
                        0 => registry.set(Some(Arc::new(|_, _, _| vec![sample_star()]))),
                        1 => registry.clear(),
                        _ => {
                            let _ = registry.provider().map(|provider| provider(0.0, 0.0, 1.0));
                        }
                    }
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    registry.clear();
    assert!(registry.provider().is_none());
}
