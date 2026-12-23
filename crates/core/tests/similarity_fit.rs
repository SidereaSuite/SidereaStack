//! Port of `SimilarityTransformFitTests` (SimilarityTransformTests.swift): the least-squares fit of a similarity transform.

use stack_core::SimilarityTransform;

const TRUTH: SimilarityTransform = SimilarityTransform {
    scale: 1.5,
    rotation: 0.4,
    tx: 12.0,
    ty: -7.0,
};

const POINTS: [(f64, f64); 5] = [
    (0.0, 0.0),
    (100.0, 20.0),
    (30.0, 80.0),
    (-40.0, 55.0),
    (70.0, -10.0),
];

fn moved(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    points.iter().map(|&(x, y)| TRUTH.apply(x, y)).collect()
}

fn assert_recovered(fitted: Option<SimilarityTransform>) {
    let fitted = fitted.expect("a transform");
    assert!((fitted.scale - TRUTH.scale).abs() < 1e-9);
    assert!((fitted.rotation - TRUTH.rotation).abs() < 1e-9);
    assert!((fitted.tx - TRUTH.tx).abs() < 1e-9);
    assert!((fitted.ty - TRUTH.ty).abs() < 1e-9);
}

#[test]
fn recovers_a_known_transform_from_two_points() {
    let source = &POINTS[..2];
    assert_recovered(SimilarityTransform::fit(source, &moved(source)));
}

#[test]
fn recovers_a_known_transform_from_many_points() {
    assert_recovered(SimilarityTransform::fit(&POINTS, &moved(&POINTS)));
}

#[test]
fn returns_none_for_a_single_point() {
    assert_eq!(SimilarityTransform::fit(&[(1.0, 2.0)], &[(3.0, 4.0)]), None);
}

#[test]
fn returns_none_when_all_source_points_coincide() {
    assert_eq!(
        SimilarityTransform::fit(&[(5.0, 5.0), (5.0, 5.0)], &[(1.0, 2.0), (30.0, 40.0)]),
        None
    );
}
