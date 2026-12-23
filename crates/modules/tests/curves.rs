//! Port of `CurvesModuleTests` (CurvesModuleTests.swift).

use stack_core::{
    ImageBuffer, ParameterKind, ParameterValue, ParameterValues, ProcessingModule, ToneCurve,
    ToneCurveSet,
};
use stack_modules::{CurvesModule, builtin_modules};

fn module() -> CurvesModule {
    CurvesModule::new()
}

fn values(effect: &str, curves: ToneCurveSet) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module().parameters());
    values.set("effect", ParameterValue::Choice(effect.to_string()));
    values.set("curve", ParameterValue::Curve(curves));
    values
}

fn identity_set() -> ToneCurveSet {
    ToneCurveSet {
        master: ToneCurve::identity(),
        red: ToneCurve::identity(),
        green: ToneCurve::identity(),
        blue: ToneCurve::identity(),
        pivot: 0.25,
    }
}

fn color(r: f32, g: f32, b: f32) -> ImageBuffer {
    let mut pixels = vec![r; 4];
    pixels.extend([g; 4]);
    pixels.extend([b; 4]);
    ImageBuffer::new(2, 2, 3, pixels).unwrap()
}

fn bits(image: &ImageBuffer) -> Vec<u32> {
    image.pixels().iter().map(|value| value.to_bits()).collect()
}

#[test]
fn is_registered_with_its_id_and_category() {
    assert!(builtin_modules().iter().any(|module| {
        module.id() == "builtin.curves"
            && module.category() == stack_core::ModuleCategory::Intensity
    }));
}

#[test]
fn declares_an_effect_and_a_curve_with_the_per_channel_switch() {
    let module = module();
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["effect", "curve"]);
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Choice("brightness".into())
    );
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Curve(ToneCurveSet::start())
    );
    let ParameterKind::Curve { per_channel } = &module.parameters()[1].kind else {
        panic!("the curve parameter is no curve");
    };
    let switch = per_channel.as_ref().unwrap();
    assert_eq!(
        (switch.parameter_id.as_str(), switch.option_id.as_str()),
        ("effect", "channels")
    );
    assert!(module.has_own_window());
}

#[test]
fn a_straight_line_leaves_the_image_bit_identical() {
    let mut image = color(0.2, 0.4, 0.1);
    image.pixels_mut()[0] = f32::NAN;
    for effect in ["brightness", "rgb", "channels"] {
        let result = module()
            .apply(&image, &values(effect, identity_set()))
            .unwrap();
        assert_eq!(bits(&result), bits(&image), "{effect}");
    }
}

#[test]
fn brightness_keeps_the_color_ratios() {
    let image = color(0.30, 0.20, 0.10);
    let result = module()
        .apply(&image, &values("brightness", ToneCurveSet::start()))
        .unwrap();
    let count = result.pixels_per_channel();
    let p = result.pixels();
    let (r, g, b) = (p[0], p[count], p[2 * count]);
    assert!((r / g - 1.5).abs() < 1e-5);
    assert!((g / b - 2.0).abs() < 1e-5);
    assert_ne!(r, 0.30);
    let weights = ImageBuffer::LUMINANCE_WEIGHTS;
    let luminance = weights.0 * r + weights.1 * g + weights.2 * b;
    let own = weights.0 * 0.30 + weights.1 * 0.20 + weights.2 * 0.10;
    assert!((luminance - ToneCurveSet::start().master.value_at(own)).abs() < 1e-5);
}

#[test]
fn brightness_does_not_divide_by_zero_at_black() {
    let result = module()
        .apply(
            &color(0.0, 0.0, 0.0),
            &values("brightness", ToneCurveSet::start()),
        )
        .unwrap();
    assert!(result.pixels().iter().all(|value| value.is_finite()));
}

#[test]
fn rgb_acts_on_every_channel_alike() {
    let result = module()
        .apply(&color(0.3, 0.2, 0.1), &values("rgb", ToneCurveSet::start()))
        .unwrap();
    let count = result.pixels_per_channel();
    let curve = ToneCurveSet::start().master;
    assert_eq!(result.pixels()[0], curve.value_at(0.3));
    assert_eq!(result.pixels()[count], curve.value_at(0.2));
    assert_eq!(result.pixels()[2 * count], curve.value_at(0.1));
}

#[test]
fn single_channels_are_independent() {
    let mut set = identity_set();
    set.green = ToneCurve::s_curve(0.25, 0.5);
    let result = module()
        .apply(&color(0.3, 0.2, 0.1), &values("channels", set.clone()))
        .unwrap();
    let count = result.pixels_per_channel();
    assert_eq!(result.pixels()[0], 0.3);
    assert_eq!(result.pixels()[2 * count], 0.1);
    assert_eq!(result.pixels()[count], set.green.value_at(0.2));
    assert_ne!(result.pixels()[count], 0.2);
}

#[test]
fn a_mono_image_uses_the_master_curve_whatever_the_effect() {
    let image = ImageBuffer::filled(2, 2, 1, 0.3).unwrap();
    for effect in ["brightness", "rgb", "channels"] {
        let result = module()
            .apply(&image, &values(effect, ToneCurveSet::start()))
            .unwrap();
        assert_eq!(
            result.pixels()[0],
            ToneCurveSet::start().master.value_at(0.3),
            "{effect}"
        );
    }
}

#[test]
fn nan_stays_nan_and_out_of_range_input_is_clamped() {
    let image = ImageBuffer::new(2, 2, 1, vec![f32::NAN, -0.5, 1.5, 0.3]).unwrap();
    let result = module()
        .apply(&image, &values("brightness", ToneCurveSet::start()))
        .unwrap();
    let curve = ToneCurveSet::start().master;
    assert!(result.pixels()[0].is_nan());
    assert_eq!(result.pixels()[1], curve.value_at(0.0));
    assert_eq!(result.pixels()[2], curve.value_at(1.0));
}
