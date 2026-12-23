//! Port of `SpectralCurveTests`, `ChannelResponseTests` and the curve parts of `ImportedSpectralCurveTests`.

use stack_core::{
    ChannelResponse, FilterDoesNotOverlap, ImportedSpectralCurve, SpectralCurve, SpectralCurveError,
};

fn curve(pairs: &[(f64, f64)]) -> SpectralCurve {
    SpectralCurve::new(pairs.to_vec()).unwrap()
}

#[test]
fn interpolates_linearly_and_is_zero_outside_the_range() {
    let curve = curve(&[(400.0, 0.0), (500.0, 1.0), (700.0, 0.5)]);
    assert_eq!(curve.value_at_nm(400.0), 0.0);
    assert_eq!(curve.value_at_nm(500.0), 1.0);
    assert_eq!(curve.value_at_nm(700.0), 0.5);
    assert!((curve.value_at_nm(450.0) - 0.5).abs() < 1e-12);
    assert!((curve.value_at_nm(600.0) - 0.75).abs() < 1e-12);
    assert_eq!(curve.value_at_nm(399.9), 0.0);
    assert_eq!(curve.value_at_nm(700.1), 0.0);
    assert_eq!(curve.value_at_nm(f64::NAN), 0.0);
}

#[test]
fn parses_comma_and_semicolon_lines_header_comments_and_blank_lines() {
    let text = "# sensor QE, made-up numbers\nwavelength_nm,qe\n\n400,0.1\n500;0.8\n600 , 0.5";
    let parsed = SpectralCurve::from_csv(text).unwrap();
    assert_eq!(parsed.samples().len(), 3);
    assert_eq!(parsed.samples()[1], (500.0, 0.8));
    assert_eq!(parsed.samples()[2], (600.0, 0.5));
    assert!((parsed.value_at_nm(450.0) - 0.45).abs() < 1e-12);
}

#[test]
fn windows_line_breaks_count_as_one_line() {
    let error = SpectralCurve::from_csv("400,1\r\n500,1\r\n600,abc\r\n").unwrap_err();
    assert_eq!(error, SpectralCurveError::NotNumeric { line: 3 });
}

#[test]
fn rejects_bad_rows_with_their_line_number() {
    let csv = |text: &str| SpectralCurve::from_csv(text).unwrap_err();
    assert_eq!(
        csv("400,1\n500,1\n450,1\n"),
        SpectralCurveError::NotIncreasing { line: 3 }
    );
    assert_eq!(
        csv("400,1\n400,2\n"),
        SpectralCurveError::NotIncreasing { line: 2 }
    );
    assert_eq!(
        csv("400,1\n500,1\n600,abc\n"),
        SpectralCurveError::NotNumeric { line: 3 }
    );
    assert_eq!(
        csv("400,1\n500,1\nfoo,2\n"),
        SpectralCurveError::NotNumeric { line: 3 }
    );
    assert_eq!(
        csv("400,1\n500\n600,1\n"),
        SpectralCurveError::NotNumeric { line: 2 }
    );
    assert_eq!(
        csv("400,1\n500,-0.1\n600,1\n"),
        SpectralCurveError::Negative { line: 2 }
    );
    assert_eq!(
        csv("wavelength,value\n400,1\n"),
        SpectralCurveError::TooFewPoints { count: 1 }
    );
    assert_eq!(
        csv("# nothing\n"),
        SpectralCurveError::TooFewPoints { count: 0 }
    );
}

#[test]
fn the_sample_constructor_checks_the_same_rules() {
    assert!(SpectralCurve::new(vec![(500.0, 1.0), (400.0, 1.0)]).is_err());
    assert!(SpectralCurve::new(vec![(400.0, 1.0)]).is_err());
}

#[test]
fn the_product_is_sampled_on_the_union_of_the_points_within_both_ranges() {
    let sensor = curve(&[(400.0, 0.0), (500.0, 1.0), (700.0, 0.5)]);
    let filter = curve(&[(450.0, 2.0), (600.0, 1.0), (800.0, 1.0)]);
    let product = sensor.multiplied_by(&filter).unwrap();
    let wavelengths: Vec<f64> = product.samples().iter().map(|sample| sample.0).collect();
    assert_eq!(wavelengths, [450.0, 500.0, 600.0, 700.0]);
    // Sensor: 0.5, 1, 0.75, 0.5. Filter: 2, 2 - 50/150 = 5/3, 1, 1.
    let expected = [1.0, 5.0 / 3.0, 0.75, 0.5];
    for (sample, value) in product.samples().iter().zip(expected) {
        assert!((sample.1 - value).abs() < 1e-12, "{sample:?}");
    }
    assert!(product.value_at_nm(449.9) == 0.0 && product.value_at_nm(700.1) == 0.0);
    // Between the points it is linear, which is not the exact product: at 475 nm the true value is 1.375, the
    // interpolation 4/3.
    assert!((product.value_at_nm(475.0) - 4.0 / 3.0).abs() < 1e-12);
    assert_eq!(filter.multiplied_by(&sensor).unwrap(), product);
}

#[test]
fn a_curve_that_does_not_overlap_has_no_product() {
    let low = curve(&[(400.0, 1.0), (500.0, 1.0)]);
    assert!(
        low.multiplied_by(&curve(&[(600.0, 1.0), (700.0, 1.0)]))
            .is_none()
    );
    // Touching in one wavelength is no passband either.
    assert!(
        low.multiplied_by(&curve(&[(500.0, 1.0), (700.0, 1.0)]))
            .is_none()
    );
}

#[test]
fn a_filter_multiplies_every_channel_on_the_union_of_the_points() {
    let sensor = ChannelResponse::new(
        curve(&[(400.0, 0.2), (700.0, 0.8)]),
        curve(&[(400.0, 0.5), (700.0, 0.5)]),
        curve(&[(300.0, 1.0), (500.0, 0.0)]),
    );
    assert_eq!(ChannelResponse::with_filters(&sensor, &[]).unwrap(), sensor);
    let filter = curve(&[(450.0, 0.5), (650.0, 0.5)]);
    let built = ChannelResponse::with_filters(&sensor, &[filter]).unwrap();
    let red: Vec<f64> = built.red.samples().iter().map(|s| s.0).collect();
    assert_eq!(red, [450.0, 650.0]);
    assert!((built.red.value_at_nm(450.0) - 0.15).abs() < 1e-12);
    assert!((built.red.value_at_nm(650.0) - 0.35).abs() < 1e-12);
    assert!(built.red.value_at_nm(449.0) == 0.0 && built.red.value_at_nm(651.0) == 0.0);
    assert!((built.green.value_at_nm(550.0) - 0.25).abs() < 1e-12);
    let blue: Vec<f64> = built.blue.samples().iter().map(|s| s.0).collect();
    assert_eq!(blue, [450.0, 500.0]);
    assert!((built.blue.value_at_nm(450.0) - 0.125).abs() < 1e-12);
    assert_eq!(built.blue.value_at_nm(500.0), 0.0);
}

#[test]
fn several_filters_multiply_together() {
    let flat = || curve(&[(400.0, 1.0), (800.0, 1.0)]);
    let sensor = ChannelResponse::new(flat(), flat(), flat());
    let first = curve(&[(400.0, 0.5), (800.0, 0.5)]);
    let second = curve(&[(500.0, 0.4), (700.0, 0.4)]);
    let built = ChannelResponse::with_filters(&sensor, &[first, second]).unwrap();
    assert!((built.green.value_at_nm(600.0) - 0.2).abs() < 1e-12);
    assert_eq!(built.green.value_at_nm(450.0), 0.0);
}

#[test]
fn a_filter_outside_the_sensor_range_is_an_error() {
    let flat = || curve(&[(400.0, 1.0), (500.0, 1.0)]);
    let sensor = ChannelResponse::new(flat(), flat(), flat());
    let far_away = curve(&[(600.0, 1.0), (700.0, 1.0)]);
    assert_eq!(
        ChannelResponse::with_filters(&sensor, &[far_away]),
        Err(FilterDoesNotOverlap)
    );
}

#[test]
fn imported_curves_are_equal_when_name_and_samples_are() {
    let make = |name: &str, last: f64| {
        ImportedSpectralCurve::new(name, vec![(400.0, 0.0), (700.0, last)]).unwrap()
    };
    assert_eq!(make("a", 1.0), make("a", 1.0));
    assert_ne!(make("a", 1.0), make("b", 1.0));
    assert_ne!(make("a", 1.0), make("a", 0.5));
    let imported = make("a", 1.0);
    assert_eq!(imported.curve().value_at_nm(550.0), 0.5);
}
