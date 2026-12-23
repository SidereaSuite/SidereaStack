//! Port of `ToneCurveTests` (SidereaCoreTests/ToneCurveTests.swift): interpolation, S-curves, presets, the automatic
//! pivot and the point editing. The file format has its tests in `parameters.rs`.

use stack_core::{CurveChannel, CurvePoint, CurveStrength, ImageBuffer, ToneCurve, ToneCurveSet};

fn curve(pairs: &[(f64, f64)]) -> ToneCurve {
    ToneCurve::new(pairs.iter().map(|&(x, y)| CurvePoint { x, y }).collect()).unwrap()
}

#[test]
fn passes_through_every_point() {
    let c = curve(&[(0.0, 0.0), (0.1, 0.05), (0.4, 0.5), (0.8, 0.9), (1.0, 1.0)]);
    for point in c.points() {
        assert!((f64::from(c.value_at(point.x as f32)) - point.y).abs() < 1e-6);
    }
}

#[test]
fn stays_between_neighbouring_points_with_close_points() {
    // A steep step between close points is where an ordinary cubic overshoots.
    let c = curve(&[
        (0.0, 0.0),
        (0.30, 0.10),
        (0.32, 0.80),
        (0.34, 0.82),
        (1.0, 1.0),
    ]);
    let mut previous = 0.0_f32;
    for step in 0..=2000 {
        let y = c.value_at(step as f32 / 2000.0);
        assert!(y >= previous - 1e-6, "step {step}: {y} after {previous}");
        assert!((0.0..=1.0).contains(&y));
        previous = y;
    }
}

#[test]
fn never_leaves_the_range_of_two_points() {
    let c = curve(&[(0.0, 0.2), (0.5, 0.2), (0.6, 0.9), (1.0, 0.9)]);
    for step in 0..=1000 {
        let y = c.value_at(step as f32 / 1000.0);
        assert!((0.2 - 1e-6..=0.9 + 1e-6).contains(&y), "{y}");
    }
}

#[test]
fn moved_endpoints_clip_to_black_and_white_point() {
    let c = curve(&[(0.1, 0.0), (0.5, 0.5), (0.9, 1.0)]);
    assert_eq!(c.value_at(0.05), 0.0);
    assert_eq!(c.value_at(0.95), 1.0);
}

#[test]
fn clamps_input_and_keeps_nan() {
    let c = ToneCurve::s_curve(0.25, 0.3);
    assert_eq!(c.value_at(-3.0), c.value_at(0.0));
    assert_eq!(c.value_at(7.0), c.value_at(1.0));
    assert!(c.value_at(f32::NAN).is_nan());
}

#[test]
fn rejects_invalid_points() {
    let point = |x: f64, y: f64| CurvePoint { x, y };
    assert!(ToneCurve::new(vec![point(0.0, 0.0)]).is_err());
    assert!(ToneCurve::new(vec![point(0.0, 0.0), point(0.0, 1.0)]).is_err());
    assert!(ToneCurve::new(vec![point(0.0, 0.0), point(1.0, 1.5)]).is_err());
    let too_many: Vec<CurvePoint> = (0..17)
        .map(|i| point(f64::from(i) / 16.0, f64::from(i) / 16.0))
        .collect();
    assert!(ToneCurve::new(too_many).is_err());
}

#[test]
fn s_curve_has_shadows_lower_and_highlights_higher_around_the_fixed_pivot() {
    let c = ToneCurve::s_curve(0.2, 0.3);
    assert!((c.value_at(0.2) - 0.2).abs() < 1e-6);
    assert!(c.value_at(0.1) < 0.1);
    assert!(c.value_at(0.6) > 0.6);
    assert!(c.value_at(0.0) == 0.0 && c.value_at(1.0) == 1.0);
}

#[test]
fn pivot_of_the_presets_is_kept() {
    let start = ToneCurveSet::s_curves(0.4, 0.15);
    let set = start.applying_preset(CurveStrength::Strong);
    assert_eq!(set.pivot, 0.4);
    assert!((set.master.value_at(0.4) - 0.4).abs() < 1e-6);
    assert!(set.master.value_at(0.2) < start.master.value_at(0.2));
}

#[test]
fn identity_is_recognized() {
    assert!(ToneCurve::identity().is_identity());
    assert!(!ToneCurve::s_curve(0.3, 0.15).is_identity());
}

#[test]
fn auto_pivot_sits_just_above_the_background_of_sky_and_object() {
    // Sky at 0.1 with a little noise, a bright object on 10 % of the pixels.
    let pixels: Vec<f32> = (0..10_000)
        .map(|index| {
            if index % 10 == 0 {
                0.8
            } else {
                0.1 + (index % 7) as f32 * 0.002
            }
        })
        .collect();
    let image = ImageBuffer::new(100, 100, 1, pixels).unwrap();
    let pivot = image.auto_curve_pivot();
    assert!(pivot > 0.1 && pivot < 0.2, "{pivot}");
}

#[test]
fn auto_pivot_stays_inside_the_range_and_falls_back_for_nan() {
    let flat = |value: f32| {
        ImageBuffer::filled(4, 4, 1, value)
            .unwrap()
            .auto_curve_pivot()
    };
    assert_eq!(flat(0.0), *ToneCurve::PIVOT_RANGE.start());
    assert_eq!(flat(1.0), *ToneCurve::PIVOT_RANGE.end());
    assert_eq!(flat(f32::NAN), ToneCurve::DEFAULT_PIVOT);
}

#[test]
fn auto_pivot_of_a_color_image_follows_its_luminance() {
    // Gray 0.1 in all channels: the luminance weights sum to 1.
    let image = ImageBuffer::filled(4, 4, 3, 0.1).unwrap();
    assert!((image.auto_curve_pivot() - 0.1).abs() < 1e-6);
}

#[test]
fn curve_set_survives_coding() {
    let set = ToneCurveSet::s_curves(0.33, 0.5);
    let decoded: ToneCurveSet =
        serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
    assert_eq!(decoded, set);
}

// Editing

#[test]
fn hit_test_finds_the_nearest_point_within_the_radius() {
    let c = curve(&[(0.0, 0.0), (0.5, 0.5), (0.52, 0.6), (1.0, 1.0)]);
    assert_eq!(c.point_index_near(0.51, 0.58, 0.05), Some(2));
    assert_eq!(c.point_index_near(0.3, 0.9, 0.05), None);
}

#[test]
fn a_curve_is_near_a_position_vertically() {
    let c = ToneCurve::identity();
    assert!(c.is_near_curve(0.5, 0.51, 0.02));
    assert!(!c.is_near_curve(0.5, 0.6, 0.02));
}

#[test]
fn click_on_the_curve_inserts_a_point_on_the_curve() {
    let c = ToneCurve::s_curve(0.25, 0.3);
    let (inserted, index) = c.inserting_point_at_input(0.4).unwrap();
    assert_eq!(inserted.points().len(), 6);
    assert_eq!(inserted.points()[index].x, 0.4);
    assert!((f64::from(c.value_at(0.4)) - inserted.points()[index].y).abs() < 1e-6);
    assert!(
        inserted
            .points()
            .windows(2)
            .all(|pair| pair[0].x < pair[1].x)
    );
}

#[test]
fn inserting_stops_at_sixteen_points_and_on_an_existing_input() {
    let full: Vec<CurvePoint> = (0..16)
        .map(|i| CurvePoint {
            x: f64::from(i) / 15.0,
            y: f64::from(i) / 15.0,
        })
        .collect();
    assert!(
        ToneCurve::new(full)
            .unwrap()
            .inserting_point_at_input(0.01)
            .is_none()
    );
    assert!(
        ToneCurve::s_curve(0.25, 0.3)
            .inserting_point_at_input(0.25)
            .is_none()
    );
}

#[test]
fn removing_keeps_at_least_two_points() {
    let c = ToneCurve::s_curve(0.25, 0.3);
    assert_eq!(c.removing_point(2).map(|c| c.points().len()), Some(4));
    assert!(ToneCurve::identity().removing_point(0).is_none());
    assert!(c.removing_point(9).is_none());
}

#[test]
fn a_point_cannot_be_dragged_past_its_neighbour() {
    let c = curve(&[(0.0, 0.0), (0.3, 0.3), (0.6, 0.6), (1.0, 1.0)]);
    let moved = c.moving_point(1, 0.9, 2.0).unwrap();
    assert!(moved.points()[1].x < moved.points()[2].x);
    assert_eq!(moved.points()[1].x, 0.6 - ToneCurve::MINIMUM_POINT_GAP);
    assert_eq!(moved.points()[1].y, 1.0);
    let first = c.moving_point(0, -1.0, -1.0).unwrap();
    assert!(first.points()[0].x == 0.0 && first.points()[0].y == 0.0);
    let back = c.moving_point(2, 0.0, 0.6).unwrap();
    assert_eq!(back.points()[2].x, 0.3 + ToneCurve::MINIMUM_POINT_GAP);
    assert!(c.moving_point(7, 0.5, 0.5).is_none());
}

#[test]
fn arrow_steps_move_by_the_given_amount() {
    let c = curve(&[(0.0, 0.0), (0.3, 0.3), (1.0, 1.0)]);
    let stepped = c.stepping_point(1, 0.01, -0.01).unwrap();
    assert!((stepped.points()[1].x - 0.31).abs() < 1e-12);
    assert!((stepped.points()[1].y - 0.29).abs() < 1e-12);
}

#[test]
fn resetting_one_channel_leaves_the_others() {
    let set = ToneCurveSet::s_curves(0.25, 0.3).resetting(CurveChannel::Green);
    assert!(set.curve(CurveChannel::Green).is_identity());
    assert!(!set.curve(CurveChannel::Red).is_identity());
    assert!(!set.curve(CurveChannel::Master).is_identity());
}

// The helpers of ImageBuffer the Curves module is made of.

#[test]
fn a_straight_line_leaves_the_image_bit_identical() {
    let image = ImageBuffer::new(2, 1, 3, vec![f32::NAN, 0.4, 0.2, 0.1, 0.7, 1.2]).unwrap();
    let identity = ToneCurve::identity();
    let bits = |image: &ImageBuffer| {
        image
            .pixels()
            .iter()
            .map(|v| v.to_bits())
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&image.applying_curve(&identity)), bits(&image));
    assert_eq!(
        bits(&image.applying_curve_to_luminance(&identity).unwrap()),
        bits(&image)
    );
    let three = [identity.clone(), identity.clone(), identity];
    assert_eq!(bits(&image.applying_curves(&three).unwrap()), bits(&image));
}

#[test]
fn per_channel_curves_need_one_curve_per_channel_and_luminance_curves_a_color_image() {
    let color = ImageBuffer::filled(2, 1, 3, 0.3).unwrap();
    assert!(color.applying_curves(&[ToneCurve::identity()]).is_err());
    let mono = ImageBuffer::filled(2, 1, 1, 0.3).unwrap();
    assert!(
        mono.applying_curve_to_luminance(&ToneCurve::s_curve(0.25, 0.3))
            .is_err()
    );
}
