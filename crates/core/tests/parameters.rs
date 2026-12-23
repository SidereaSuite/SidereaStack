//! Port of `ParameterValuesTests`, `ChoiceParameterTests`, `ToggleParameterTests`, `ParameterScaleTests` (CoreTests.swift) and
//! `ParameterChannelTests`, plus the JSON of descriptors and values that the Rust side adds (SIDEREA-236).

use serde_json::json;
use stack_core::{
    CurveChannelSwitch, HistogramMarker, ImageReference, ImportedSpectralCurve, ParameterChannel,
    ParameterCondition, ParameterDescriptor, ParameterOption, ParameterScale, ParameterValue,
    ParameterValues, ToneCurve, ToneCurveSet,
};

fn number(values: &ParameterValues, id: &str) -> f64 {
    values.number(id).expect("a number")
}

#[test]
fn starts_with_declared_defaults() {
    let values = ParameterValues::from_defaults(&[ParameterDescriptor::number(
        "gain", "Gain", 0.0, 2.0, 1.5,
    )]);
    assert_eq!(number(&values, "gain"), 1.5);
}

#[test]
fn overrides_defaults() {
    let mut values = ParameterValues::from_defaults(&[ParameterDescriptor::number(
        "gain", "Gain", 0.0, 2.0, 1.5,
    )]);
    values.set("gain", ParameterValue::Number(0.25));
    assert_eq!(number(&values, "gain"), 0.25);
}

#[test]
fn a_missing_or_mistyped_value_is_an_error_not_a_panic() {
    let mut values = ParameterValues::new();
    assert!(values.number("gain").is_err());
    values.set("gain", ParameterValue::Choice("x".to_string()));
    let error = values.number("gain").unwrap_err();
    assert_eq!(
        error.to_string(),
        "Parameter 'gain' is missing or is not a number"
    );
    assert!(values.choice("gain").is_ok());
    assert!(values.bool("gain").is_err());
    assert!(values.curves("gain").is_err());
}

#[test]
fn scales_only_pixel_numbers() {
    let descriptors = [
        ParameterDescriptor::number("margin", "Margin", 0.0, 1000.0, 0.0)
            .step(1.0)
            .pixels(),
        ParameterDescriptor::number("gain", "Gain", 0.0, 10.0, 1.0),
        ParameterDescriptor::choice("mode", "Mode", vec![ParameterOption::new("a", "A")], "a"),
    ];
    let mut values = ParameterValues::from_defaults(&descriptors);
    values.set("margin", ParameterValue::Number(101.0));
    values.set("gain", ParameterValue::Number(3.0));
    let scaled = values.scaling_pixels(&descriptors, 0.25);
    assert_eq!(number(&scaled, "margin"), 25.0); // 25.25 rounds to the nearest pixel
    assert_eq!(number(&scaled, "gain"), 3.0);
    assert_eq!(scaled.choice("mode"), Ok("a"));
}

#[test]
fn keeps_fractional_pixel_lengths_unrounded() {
    let descriptors = [
        ParameterDescriptor::number("sigma", "Sigma", 0.3, 20.0, 1.5)
            .logarithmic()
            .pixels(),
        ParameterDescriptor::number("fine", "Fine", 0.0, 10.0, 1.0)
            .step(0.5)
            .pixels(),
        ParameterDescriptor::number("whole", "Whole", 0.0, 100.0, 0.0)
            .step(1.0)
            .pixels(),
    ];
    let mut values = ParameterValues::from_defaults(&descriptors);
    values.set("sigma", ParameterValue::Number(1.5));
    values.set("fine", ParameterValue::Number(3.0));
    values.set("whole", ParameterValue::Number(7.0));
    let scaled = values.scaling_pixels(&descriptors, 0.3);
    assert!((number(&scaled, "sigma") - 0.45).abs() < 1e-12); // not rounded to 0
    assert!((number(&scaled, "fine") - 0.9).abs() < 1e-12); // a half-pixel step is no whole-pixel step
    assert_eq!(number(&scaled, "whole"), 2.0); // 2.1 rounds to the nearest pixel
}

#[test]
fn never_scales_below_the_lower_bound_of_the_range() {
    let descriptors = [
        ParameterDescriptor::number("sigma", "Sigma", 0.3, 20.0, 1.5)
            .logarithmic()
            .pixels(),
        ParameterDescriptor::number("margin", "Margin", 2.0, 100.0, 2.0)
            .step(1.0)
            .pixels(),
    ];
    let mut values = ParameterValues::from_defaults(&descriptors);
    values.set("sigma", ParameterValue::Number(1.0));
    values.set("margin", ParameterValue::Number(5.0));
    let scaled = values.scaling_pixels(&descriptors, 0.1);
    assert_eq!(number(&scaled, "sigma"), 0.3); // 0.1 would fall below the minimum
    assert_eq!(number(&scaled, "margin"), 2.0); // 0.5 rounds to 1 (or 0), the range starts at 2
}

#[test]
fn reports_pixel_lengths_that_a_shrunk_copy_had_to_raise() {
    let descriptors = [
        ParameterDescriptor::number("size", "Size", 1.0, 50.0, 1.0)
            .step(1.0)
            .pixels(),
        ParameterDescriptor::number("gain", "Gain", 0.0, 10.0, 0.0),
    ];
    let mut values = ParameterValues::from_defaults(&descriptors);
    values.set("size", ParameterValue::Number(1.0));
    assert!(values.has_pixels_below_lower_bound(&descriptors, 0.25)); // 0.25 rounds to 0, the range starts at 1
    assert!(!values.has_pixels_below_lower_bound(&descriptors, 1.0)); // not shrunk at all
    values.set("size", ParameterValue::Number(8.0));
    assert!(!values.has_pixels_below_lower_bound(&descriptors, 0.25)); // 2 px fits
    values.set("gain", ParameterValue::Number(0.0));
    assert!(!values.has_pixels_below_lower_bound(&descriptors, 0.25)); // gain has no pixel unit
}

#[test]
fn reports_fractional_pixel_lengths_without_rounding() {
    for step in [None, Some(0.1)] {
        let mut descriptor = ParameterDescriptor::number("sigma", "Sigma", 0.3, 20.0, 1.5).pixels();
        if let Some(step) = step {
            descriptor = descriptor.step(step);
        }
        let descriptors = [descriptor];
        let mut values = ParameterValues::from_defaults(&descriptors);
        values.set("sigma", ParameterValue::Number(0.5));
        assert!(values.has_pixels_below_lower_bound(&descriptors, 0.25)); // 0.125 stays 0.125, below 0.3
        values.set("sigma", ParameterValue::Number(1.2));
        assert!(!values.has_pixels_below_lower_bound(&descriptors, 0.25)); // 0.3 is not below 0.3
    }
}

#[test]
fn reports_when_only_one_of_several_pixel_lengths_had_to_be_raised() {
    let descriptors = [
        ParameterDescriptor::number("sigma", "Sigma", 0.3, 20.0, 1.5).pixels(),
        ParameterDescriptor::number("margin", "Margin", 2.0, 100.0, 2.0)
            .step(1.0)
            .pixels(),
    ];
    let mut values = ParameterValues::from_defaults(&descriptors);
    values.set("sigma", ParameterValue::Number(8.0)); // 2 px after shrinking, fits
    values.set("margin", ParameterValue::Number(4.0)); // 1 px after shrinking, the range starts at 2
    assert!(values.has_pixels_below_lower_bound(&descriptors, 0.25));
    values.set("margin", ParameterValue::Number(8.0));
    assert!(!values.has_pixels_below_lower_bound(&descriptors, 0.25));
}

#[test]
fn choice_defaults_to_the_default_option_and_reads_back_a_set_value() {
    let descriptor = ParameterDescriptor::choice(
        "pattern",
        "Pattern",
        vec![
            ParameterOption::new("auto", "Automatic"),
            ParameterOption::new("rggb", "RGGB"),
        ],
        "auto",
    );
    let mut values = ParameterValues::from_defaults(std::slice::from_ref(&descriptor));
    assert_eq!(values.choice("pattern"), Ok("auto"));
    values.set("pattern", ParameterValue::Choice("rggb".to_string()));
    assert_eq!(values.choice("pattern"), Ok("rggb"));
}

#[test]
#[should_panic(expected = "not one of its options")]
fn a_choice_default_must_be_one_of_the_options() {
    ParameterDescriptor::choice(
        "pattern",
        "Pattern",
        vec![ParameterOption::new("a", "A")],
        "b",
    );
}

#[test]
fn toggle_defaults_to_the_default_and_pixel_scaling_leaves_it_alone() {
    let descriptor = ParameterDescriptor::toggle("luminanceOnly", "Luminance only", true);
    let descriptors = [descriptor];
    let mut values = ParameterValues::from_defaults(&descriptors);
    assert_eq!(values.bool("luminanceOnly"), Ok(true));
    assert_eq!(
        values
            .scaling_pixels(&descriptors, 0.5)
            .bool("luminanceOnly"),
        Ok(true)
    );
    values.set("luminanceOnly", ParameterValue::Toggle(false));
    assert_eq!(values.bool("luminanceOnly"), Ok(false));
}

#[test]
fn logarithmic_scale_maps_positions_on_a_log_axis() {
    let (min, max) = (1.0, 1000.0);
    let scale = ParameterScale::Logarithmic;
    // Endpoints map exactly; the slider midpoint is the geometric mean sqrt(1 * 1000).
    assert_eq!(scale.value_at_position(0.0, min, max), 1.0);
    assert_eq!(scale.value_at_position(1.0, min, max), 1000.0);
    assert!((scale.value_at_position(0.5, min, max) - 31.6228).abs() < 1e-3);
    assert!((scale.position_of(10.0, min, max) - 1.0 / 3.0).abs() < 1e-12);
    // Round trip, including clamping of out-of-range input.
    for value in [1.0, 2.5, 100.0, 999.0] {
        let back = scale.value_at_position(scale.position_of(value, min, max), min, max);
        assert!((back - value).abs() < 1e-9 * value);
    }
    assert_eq!(scale.position_of(5000.0, min, max), 1.0);
    // Linear stays the plain proportional mapping.
    assert_eq!(ParameterScale::Linear.position_of(250.75, min, max), 0.25);
}

#[test]
fn linear_scale_round_trips_between_value_and_position() {
    let (min, max) = (1.0, 1000.0);
    let scale = ParameterScale::Linear;
    for value in [1.0, 2.5, 250.75, 999.0, 1000.0] {
        let back = scale.value_at_position(scale.position_of(value, min, max), min, max);
        assert!((back - value).abs() < 1e-9 * value);
    }
    assert_eq!(scale.value_at_position(0.25, min, max), 250.75);
}

#[test]
fn both_scales_clamp_positions_and_values_outside_the_range() {
    let (min, max) = (1.0, 1000.0);
    for scale in [ParameterScale::Linear, ParameterScale::Logarithmic] {
        assert_eq!(scale.value_at_position(-0.5, min, max), 1.0);
        assert_eq!(scale.value_at_position(1.5, min, max), 1000.0);
        assert_eq!(scale.position_of(0.5, min, max), 0.0);
        assert_eq!(scale.position_of(5000.0, min, max), 1.0);
    }
}

#[test]
fn logarithmic_scale_over_four_decades_centers_on_one() {
    let (min, max) = (0.01, 100.0);
    let scale = ParameterScale::Logarithmic;
    assert!((scale.value_at_position(0.5, min, max) - 1.0).abs() < 1e-12);
    assert!((scale.position_of(0.1, min, max) - 0.25).abs() < 1e-12);
    assert!((scale.position_of(10.0, min, max) - 0.75).abs() < 1e-12);
}

#[test]
#[should_panic(expected = "needs a positive lower bound")]
fn a_logarithmic_range_needs_a_positive_lower_bound() {
    ParameterDescriptor::number("x", "X", 0.0, 1.0, 0.5).logarithmic();
}

#[test]
fn condition_is_met_only_by_its_option() {
    let condition = ParameterCondition::new("channels", "separate");
    let mut values = ParameterValues::new();
    // Without the parameter, or of another kind, it is not met.
    assert!(!condition.is_met_by(&values));
    values.set("channels", ParameterValue::Number(1.0));
    assert!(!condition.is_met_by(&values));
    values.set("channels", ParameterValue::Choice("separate".to_string()));
    assert!(condition.is_met_by(&values));
    values.set("channels", ParameterValue::Choice("linked".to_string()));
    assert!(!condition.is_met_by(&values));
}

#[test]
fn channel_indices_are_those_of_an_rgb_image() {
    let indices: Vec<usize> = ParameterChannel::ALL.iter().map(|c| c.index()).collect();
    assert_eq!(indices, [0, 1, 2]);
    assert_eq!(
        ParameterChannel::from_index(2),
        Some(ParameterChannel::Blue)
    );
    assert_eq!(ParameterChannel::from_index(3), None);
}

#[test]
fn per_channel_ids_append_the_channel_name() {
    assert_eq!(ParameterChannel::parameter_id("shadows", None), "shadows");
    assert_eq!(
        ParameterChannel::parameter_id("shadows", Some(ParameterChannel::Red)),
        "shadows.red"
    );
    assert_eq!(
        ParameterChannel::parameter_id("shadows", Some(ParameterChannel::Green)),
        "shadows.green"
    );
    assert_eq!(
        ParameterChannel::parameter_id("shadows", Some(ParameterChannel::Blue)),
        "shadows.blue"
    );
}

#[test]
fn descriptors_carry_channel_and_condition_through_the_builders() {
    let condition = ParameterCondition::new("channels", "separate");
    let number = ParameterDescriptor::number("a", "A", 0.0, 1.0, 0.0)
        .for_channel(Some(ParameterChannel::Green))
        .shown_when(Some(condition.clone()))
        .histogram_marker(HistogramMarker::Midtones);
    assert_eq!(number.channel, Some(ParameterChannel::Green));
    assert_eq!(number.shown_when, Some(condition));
    assert_eq!(number.histogram_marker, Some(HistogramMarker::Midtones));
    let choice = ParameterDescriptor::choice("b", "B", vec![ParameterOption::new("x", "X")], "x");
    assert_eq!(choice.channel, None);
    assert_eq!(choice.shown_when, None);
}

// JSON of the descriptors: what the UI draws its controls from.

#[test]
fn a_number_descriptor_serializes_with_its_range_scale_and_markers() {
    let descriptor = ParameterDescriptor::number("midtones.red", "Midtones", 0.001, 0.999, 0.5)
        .histogram_marker(HistogramMarker::Midtones)
        .for_channel(Some(ParameterChannel::Red))
        .shown_when(Some(ParameterCondition::new("channels", "separate")));
    assert_eq!(
        serde_json::to_value(&descriptor).unwrap(),
        json!({
            "id": "midtones.red",
            "label": "Midtones",
            "kind": {"type": "number", "min": 0.001, "max": 0.999, "scale": "linear"},
            "default": {"number": 0.5},
            "histogramMarker": "midtones",
            "channel": "red",
            "shownWhen": {"parameterId": "channels", "optionId": "separate"},
        })
    );
}

#[test]
fn logarithmic_pixel_numbers_serialize_with_step_and_unit() {
    let descriptor = ParameterDescriptor::number("sigma", "Sigma", 0.3, 20.0, 1.5)
        .step(0.1)
        .logarithmic()
        .pixels();
    let value = serde_json::to_value(&descriptor).unwrap();
    assert_eq!(
        value["kind"],
        json!({"type": "number", "min": 0.3, "max": 20.0, "step": 0.1, "scale": "logarithmic"})
    );
    assert_eq!(value["unit"], "pixels");
}

#[test]
fn every_parameter_kind_serializes_with_its_type_and_default() {
    let curve_switch = CurveChannelSwitch {
        parameter_id: "mode".to_string(),
        option_id: "rgb".to_string(),
    };
    let kinds = [
        (
            ParameterDescriptor::choice(
                "mode",
                "Mode",
                vec![ParameterOption::new("auto", "Automatic")],
                "auto",
            ),
            json!({"type": "choice", "options": [{"id": "auto", "label": "Automatic"}]}),
            json!({"choice": "auto"}),
        ),
        (
            ParameterDescriptor::toggle("t", "T", true),
            json!({"type": "toggle"}),
            json!({"toggle": true}),
        ),
        (
            ParameterDescriptor::image("second", "Second image"),
            json!({"type": "image"}),
            json!({"image": null}),
        ),
        (
            ParameterDescriptor::spectral_curve("own", "Own curve"),
            json!({"type": "spectralCurve"}),
            json!({"spectralCurve": null}),
        ),
        (
            ParameterDescriptor::curve("c", "Curves", ToneCurveSet::start(), Some(curve_switch)),
            json!({"type": "curve", "perChannel": {"parameterId": "mode", "optionId": "rgb"}}),
            serde_json::to_value(ParameterValue::Curve(ToneCurveSet::start())).unwrap(),
        ),
    ];
    for (descriptor, kind, default) in kinds {
        let value = serde_json::to_value(&descriptor).unwrap();
        assert_eq!(value["kind"], kind, "{}", descriptor.id);
        assert_eq!(value["default"], default, "{}", descriptor.id);
    }
}

// JSON of the values: the format of histories and edit projects the Swift app wrote (EditProjectFile.StoredValue).

#[test]
fn values_read_what_the_swift_app_stored() {
    let stored = json!({
        "gain": {"number": 1.5},
        "pattern": {"choice": "rggb"},
        "invert": {"toggle": true},
        "second": {"image": {"title": "Stack CL", "path": "/Users/x/stack.fits"}},
        "unsaved": {"image": {"title": "Untitled"}},
        "none": {"image": null},
        "own": {"spectralCurve": {"name": "Filter", "samples": [[400, 0.1], [500, 0.9], [600, 0.2]]}},
        "noOwn": {"spectralCurve": null},
        "curves": {"curve": serde_json::to_value(ToneCurveSet::start()).unwrap()},
    });
    let values: ParameterValues = serde_json::from_value(stored).unwrap();
    assert_eq!(values.number("gain"), Ok(1.5));
    assert_eq!(values.choice("pattern"), Ok("rggb"));
    assert_eq!(values.bool("invert"), Ok(true));
    assert_eq!(
        values.get("second"),
        Some(&ParameterValue::Image(Some(ImageReference {
            title: "Stack CL".to_string(),
            path: Some("/Users/x/stack.fits".to_string()),
        })))
    );
    assert_eq!(
        values.get("unsaved"),
        Some(&ParameterValue::Image(Some(ImageReference {
            title: "Untitled".to_string(),
            path: None,
        })))
    );
    assert_eq!(values.get("none"), Some(&ParameterValue::Image(None)));
    let own = ImportedSpectralCurve::new("Filter", vec![(400.0, 0.1), (500.0, 0.9), (600.0, 0.2)]);
    assert_eq!(
        values.get("own"),
        Some(&ParameterValue::SpectralCurve(Some(own.unwrap())))
    );
    assert_eq!(
        values.get("noOwn"),
        Some(&ParameterValue::SpectralCurve(None))
    );
    assert_eq!(values.curves("curves"), Ok(&ToneCurveSet::start()));
}

#[test]
fn values_write_the_keys_the_swift_app_reads() {
    let mut values = ParameterValues::new();
    values.set("gain", ParameterValue::Number(2.0));
    values.set("mode", ParameterValue::Choice("manual".to_string()));
    values.set("flag", ParameterValue::Toggle(false));
    values.set("second", ParameterValue::Image(None));
    values.set(
        "ref",
        ParameterValue::Image(Some(ImageReference {
            title: "Stack".to_string(),
            path: None,
        })),
    );
    values.set(
        "own",
        ParameterValue::SpectralCurve(Some(
            ImportedSpectralCurve::new("F", vec![(400.0, 0.5), (700.0, 1.0)]).unwrap(),
        )),
    );
    assert_eq!(
        serde_json::to_value(&values).unwrap(),
        json!({
            "gain": {"number": 2.0},
            "mode": {"choice": "manual"},
            "flag": {"toggle": false},
            "second": {"image": null},
            "ref": {"image": {"title": "Stack"}},
            "own": {"spectralCurve": {"name": "F", "samples": [[400.0, 0.5], [700.0, 1.0]]}},
        })
    );
}

#[test]
fn values_round_trip_through_json() {
    let mut values = ParameterValues::new();
    values.set("curves", ParameterValue::Curve(ToneCurveSet::start()));
    values.set("n", ParameterValue::Number(0.1));
    let text = serde_json::to_string(&values).unwrap();
    assert_eq!(
        serde_json::from_str::<ParameterValues>(&text).unwrap(),
        values
    );
}

#[test]
fn a_value_of_an_unknown_kind_is_refused() {
    assert!(serde_json::from_value::<ParameterValues>(json!({"x": {"color": "red"}})).is_err());
}

#[test]
fn a_stored_curve_that_is_not_a_curve_is_refused() {
    let curve = |points: serde_json::Value| json!({"points": points});
    let bad = [
        curve(json!([{"x": 0, "y": 0}])),
        curve(json!([{"x": 0, "y": 0}, {"x": 0, "y": 1}])),
        curve(json!([{"x": 0, "y": 0}, {"x": 1.5, "y": 1}])),
    ];
    for points in bad {
        assert!(
            serde_json::from_value::<ToneCurve>(points.clone()).is_err(),
            "{points}"
        );
    }
    let good = curve(json!([{"x": 0, "y": 0}, {"x": 1, "y": 1}]));
    assert_eq!(
        serde_json::from_value::<ToneCurve>(good).unwrap(),
        ToneCurve::identity()
    );
}

#[test]
fn a_stored_spectral_curve_that_is_not_a_curve_is_refused() {
    let curve = |samples: serde_json::Value| json!({"name": "F", "samples": samples});
    let bad = [
        curve(json!([[400, 1]])),
        curve(json!([[400, 1], [400, 2]])),
        curve(json!([[400, 1], [500, -1]])),
        curve(json!([[400, 1, 7], [500, 1]])),
    ];
    for samples in bad {
        assert!(
            serde_json::from_value::<ImportedSpectralCurve>(samples.clone()).is_err(),
            "{samples}"
        );
    }
}

#[test]
fn resolved_images_are_carried_but_neither_compared_nor_stored() {
    use stack_core::ImageBuffer;
    let image = ImageBuffer::filled(2, 2, 1, 0.5).unwrap();
    let plain = ParameterValues::new();
    let carrying = plain
        .clone()
        .resolving_images([("second".to_string(), image.clone())].into());
    assert_eq!(carrying.resolved_image("second"), Some(&image));
    assert_eq!(carrying, plain);
    assert_eq!(serde_json::to_value(&carrying).unwrap(), json!({}));
    assert!(
        carrying
            .stripping_resolved_images()
            .resolved_image("second")
            .is_none()
    );
}

#[test]
fn shared_images_are_carried_without_a_copy_and_mapped_into_new_ones() {
    use stack_core::ImageBuffer;
    use std::sync::Arc;
    let image = Arc::new(ImageBuffer::filled(4, 4, 1, 0.5).unwrap());
    let carrying = ParameterValues::new()
        .resolving_shared_images([("second".to_string(), Arc::clone(&image))].into());
    // The pixels are the very ones of the other window, also in a clone made for a preview.
    assert!(std::ptr::eq(
        carrying.clone().resolved_image("second").unwrap(),
        image.as_ref()
    ));

    let mapped = carrying.mapping_images(|other| other.downsampled_by(2).unwrap());
    assert_eq!(mapped.resolved_image("second").unwrap().width(), 2);
    // The original values keep the full image.
    assert_eq!(carrying.resolved_image("second").unwrap().width(), 4);
}
