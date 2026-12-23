//! The value types of the curve parameters (`ToneCurve`, `ToneCurveSet`, `ImportedSpectralCurve`): the validation and the
//! file format of ToneCurveTests.swift and ImportedSpectralCurveTests.swift. The interpolation is not part of this crate yet.

use serde_json::json;
use stack_core::{
    CurvePoint, ImportedSpectralCurve, SpectralCurveError, ToneCurve, ToneCurveProblem,
    ToneCurveSet,
};

fn point(x: f64, y: f64) -> CurvePoint {
    CurvePoint { x, y }
}

#[test]
fn rejects_invalid_points() {
    assert_eq!(
        ToneCurve::new(vec![point(0.0, 0.0)]),
        Err(ToneCurveProblem::PointCount)
    );
    assert_eq!(
        ToneCurve::new(vec![point(0.0, 0.0), point(0.0, 1.0)]),
        Err(ToneCurveProblem::NotAscending)
    );
    assert_eq!(
        ToneCurve::new(vec![point(0.0, 0.0), point(1.0, 1.5)]),
        Err(ToneCurveProblem::OutOfRange)
    );
    assert_eq!(
        ToneCurve::new(vec![point(0.0, 0.0), point(f64::NAN, 0.5)]),
        Err(ToneCurveProblem::OutOfRange)
    );
    let too_many = (0..17)
        .map(|i| point(f64::from(i) / 16.0, f64::from(i) / 16.0))
        .collect();
    assert_eq!(ToneCurve::new(too_many), Err(ToneCurveProblem::PointCount));
}

#[test]
fn accepts_two_to_sixteen_ascending_points_with_moved_end_points() {
    assert!(ToneCurve::new(vec![point(0.1, 0.0), point(0.9, 1.0)]).is_ok());
    let sixteen = (0..16)
        .map(|i| point(f64::from(i) / 16.0, f64::from(i) / 16.0))
        .collect();
    assert_eq!(ToneCurve::new(sixteen).unwrap().points().len(), 16);
}

#[test]
fn s_curve_has_shadows_lower_and_highlights_higher_around_the_fixed_pivot() {
    let curve = ToneCurve::s_curve(0.2, 0.3);
    let points = curve.points();
    assert_eq!(points.len(), 5);
    assert_eq!((points[0], points[4]), (point(0.0, 0.0), point(1.0, 1.0)));
    // The pivot is on the diagonal, the shadow point below it, the highlight point above it.
    assert_eq!(points[2], point(0.2, 0.2));
    assert_eq!(points[1].x, 0.1);
    assert!((points[1].y - 0.07).abs() < 1e-12);
    assert!(points[3].y > points[3].x);
}

#[test]
fn the_pivot_of_an_s_curve_stays_in_its_range() {
    assert_eq!(ToneCurve::s_curve(0.0, 0.3).points()[2].x, 0.02);
    assert_eq!(ToneCurve::s_curve(5.0, 0.3).points()[2].x, 0.9);
}

#[test]
fn identity_is_recognized() {
    assert!(ToneCurve::identity().is_identity());
    assert!(!ToneCurve::s_curve(0.3, 0.15).is_identity());
}

#[test]
fn the_start_curves_are_a_light_s_curve_around_the_default_pivot() {
    let start = ToneCurveSet::start();
    assert_eq!(start.pivot, 0.25);
    assert_eq!(start.master, ToneCurve::s_curve(0.25, 0.15));
    assert_eq!(
        (&start.red, &start.green, &start.blue),
        (&start.master, &start.master, &start.master)
    );
}

#[test]
fn a_curve_set_survives_coding() {
    let set = ToneCurveSet::s_curves(0.33, 0.5);
    let decoded: ToneCurveSet =
        serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
    assert_eq!(decoded, set);
    let value = serde_json::to_value(&set).unwrap();
    assert_eq!(value["pivot"], 0.33);
    assert_eq!(value["master"]["points"][0], json!({"x": 0.0, "y": 0.0}));
}

#[test]
fn decoding_refuses_an_invalid_curve() {
    let text = r#"{"points":[{"x":0.5,"y":0},{"x":0.2,"y":1}]}"#;
    assert!(serde_json::from_str::<ToneCurve>(text).is_err());
}

#[test]
fn a_spectral_curve_round_trips_as_name_and_wavelength_value_pairs() {
    let curve =
        ImportedSpectralCurve::new("L-eNhance", vec![(400.0, 0.0), (500.7, 0.9), (700.0, 0.05)])
            .unwrap();
    let text = serde_json::to_string(&curve).unwrap();
    assert!(text.contains("[500.7,0.9]"), "{text}");
    assert_eq!(
        serde_json::from_str::<ImportedSpectralCurve>(&text).unwrap(),
        curve
    );
    assert_eq!(curve.name(), "L-eNhance");
}

#[test]
fn a_spectral_curve_with_decreasing_wavelengths_or_a_broken_pair_is_refused_on_decoding() {
    for text in [
        r#"{"name":"x","samples":[[500,1],[400,1]]}"#,
        r#"{"name":"x","samples":[[400,1,2],[500,1]]}"#,
        r#"{"name":"x","samples":[[400,1]]}"#,
    ] {
        assert!(
            serde_json::from_str::<ImportedSpectralCurve>(text).is_err(),
            "{text}"
        );
    }
}

#[test]
fn spectral_samples_name_the_line_that_is_wrong() {
    let new = |samples: Vec<(f64, f64)>| ImportedSpectralCurve::new("x", samples);
    assert_eq!(
        new(vec![(400.0, 1.0)]),
        Err(SpectralCurveError::TooFewPoints { count: 1 })
    );
    assert_eq!(
        new(vec![(400.0, 1.0), (f64::NAN, 1.0)]),
        Err(SpectralCurveError::NotNumeric { line: 2 })
    );
    assert_eq!(
        new(vec![(400.0, 1.0), (500.0, -1.0)]),
        Err(SpectralCurveError::Negative { line: 2 })
    );
    assert_eq!(
        new(vec![(400.0, 1.0), (500.0, 1.0), (500.0, 1.0)]),
        Err(SpectralCurveError::NotIncreasing { line: 3 })
    );
    assert_eq!(
        new(vec![(400.0, 1.0), (500.0, 1.0), (500.0, 1.0)])
            .unwrap_err()
            .to_string(),
        "The wavelengths must increase strictly; line 3 does not."
    );
}

#[test]
fn equal_spectral_curves_differ_in_name_or_samples() {
    let make = |name: &str, last: f64| {
        ImportedSpectralCurve::new(name, vec![(400.0, 0.0), (700.0, last)]).unwrap()
    };
    assert_eq!(make("a", 1.0), make("a", 1.0));
    assert_ne!(make("a", 1.0), make("b", 1.0));
    assert_ne!(make("a", 1.0), make("a", 0.5));
}
