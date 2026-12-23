//! Port of `LuminanceCombineModuleTests` (LuminanceCombineModuleTests.swift). The second image arrives as a resolved
//! image of the values, as the app hands it to the module.
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use std::collections::BTreeMap;

use stack_core::{
    ImageBuffer, ImageMetadata, ImageReference, ParameterKind, ParameterValue, ParameterValues,
    ProcessingModule,
};
use stack_modules::LuminanceCombineModule;
use support::invalid_parameter_id;

fn color(r: f32, g: f32, b: f32, width: usize, height: usize) -> ImageBuffer {
    let count = width * height;
    let mut pixels = vec![r; count];
    pixels.extend(vec![g; count]);
    pixels.extend(vec![b; count]);
    ImageBuffer::new(width, height, 3, pixels).unwrap()
}

fn small_color(r: f32, g: f32, b: f32) -> ImageBuffer {
    color(r, g, b, 2, 2)
}

fn values(method: &str, amount: f64, other: Option<&ImageBuffer>) -> ParameterValues {
    let module = LuminanceCombineModule::new();
    let mut values = ParameterValues::from_defaults(module.parameters());
    values.set("method", ParameterValue::Choice(method.to_string()));
    values.set("amount", ParameterValue::Number(amount));
    values.set(
        "image",
        ParameterValue::Image(Some(ImageReference {
            title: "Stack CL".to_string(),
            path: None,
        })),
    );
    match other {
        Some(other) => {
            values.resolving_images(BTreeMap::from([("image".to_string(), other.clone())]))
        }
        None => values,
    }
}

#[test]
fn declares_an_image_a_method_and_one_amount_slider() {
    let module = LuminanceCombineModule::new();
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["image", "method", "amount"]);
    assert_eq!(module.id(), "builtin.luminance-combine");
    assert_eq!(module.category(), stack_core::ModuleCategory::Color);
    assert!(matches!(module.parameters()[0].kind, ParameterKind::Image));
    let ParameterKind::Choice { options } = &module.parameters()[1].kind else {
        panic!("the second parameter is no choice");
    };
    let option_ids: Vec<&str> = options.iter().map(|option| option.id.as_str()).collect();
    assert_eq!(option_ids, ["luminanceColor", "mix"]);
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Choice("luminanceColor".into())
    );
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Image(None)
    );
}

#[test]
fn luminance_plus_color_takes_the_brightness_of_the_other_image_and_the_color_of_this_one() {
    let dusty = small_color(0.4, 0.2, 0.1);
    let clear = small_color(0.5, 0.5, 0.5);
    let result = LuminanceCombineModule::new()
        .apply(&dusty, &values("luminanceColor", 1.0, Some(&clear)))
        .unwrap();
    let count = result.pixels_per_channel();
    let weights = ImageBuffer::LUMINANCE_WEIGHTS;
    let p = result.pixels();
    let luminance = weights.0 * p[0] + weights.1 * p[count] + weights.2 * p[2 * count];
    assert!((luminance - 0.5).abs() < 1e-5);
    assert!((p[0] / p[count] - 2.0).abs() < 1e-4);
}

#[test]
fn strength_zero_returns_the_image_unchanged() {
    let dusty = small_color(0.4, 0.2, 0.1);
    let result = LuminanceCombineModule::new()
        .apply(
            &dusty,
            &values("luminanceColor", 0.0, Some(&small_color(0.9, 0.9, 0.9))),
        )
        .unwrap();
    assert_eq!(result, dusty);
}

#[test]
fn mix_blends_all_channels_and_works_on_mono_images() {
    let a = ImageBuffer::new(2, 1, 1, vec![0.2, 0.4]).unwrap();
    let b = ImageBuffer::new(2, 1, 1, vec![0.6, 0.8]).unwrap();
    let result = LuminanceCombineModule::new()
        .apply(&a, &values("mix", 0.5, Some(&b)))
        .unwrap();
    assert!((result.pixels()[0] - 0.4).abs() < 1e-6);
    assert!((result.pixels()[1] - 0.6).abs() < 1e-6);
}

#[test]
fn keeps_the_metadata_of_the_active_image() {
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        filter: Some("DB".into()),
        ..ImageMetadata::default()
    };
    let dusty = small_color(0.4, 0.2, 0.1).with_metadata(metadata.clone());
    for method in ["luminanceColor", "mix"] {
        let result = LuminanceCombineModule::new()
            .apply(
                &dusty,
                &values(method, 0.5, Some(&small_color(0.5, 0.5, 0.5))),
            )
            .unwrap();
        assert_eq!(result.metadata, metadata, "{method}");
    }
}

#[test]
fn without_a_chosen_image_it_asks_for_one() {
    let module = LuminanceCombineModule::new();
    let mut unchosen = ParameterValues::from_defaults(module.parameters());
    unchosen.set("amount", ParameterValue::Number(1.0));
    let result = module.apply(&small_color(0.1, 0.1, 0.1), &unchosen);
    assert_eq!(invalid_parameter_id(result), "image");
}

#[test]
fn a_chosen_image_that_is_not_available_asks_for_another_one() {
    let result = LuminanceCombineModule::new().apply(
        &small_color(0.1, 0.1, 0.1),
        &values("luminanceColor", 1.0, None),
    );
    assert_eq!(invalid_parameter_id(result), "image");
}

#[test]
fn images_of_different_size_are_refused_in_both_methods() {
    let small = small_color(0.1, 0.1, 0.1);
    let large = color(0.1, 0.1, 0.1, 4, 2);
    for method in ["luminanceColor", "mix"] {
        let result =
            LuminanceCombineModule::new().apply(&small, &values(method, 1.0, Some(&large)));
        assert_eq!(invalid_parameter_id(result), "image", "{method}");
    }
}

#[test]
fn the_size_message_names_both_sizes() {
    let result = LuminanceCombineModule::new().apply(
        &small_color(0.1, 0.1, 0.1),
        &values("mix", 1.0, Some(&color(0.1, 0.1, 0.1, 4, 2))),
    );
    let reason = support::invalid_parameter_reason(result);
    assert!(
        reason.starts_with("The images differ in size (2 \u{d7} 2 and 4 \u{d7} 2)."),
        "{reason}"
    );
}

#[test]
fn images_with_a_different_number_of_channels_are_refused() {
    let mono = ImageBuffer::filled(2, 2, 1, 0.3).unwrap();
    for method in ["luminanceColor", "mix"] {
        let result = LuminanceCombineModule::new().apply(
            &mono,
            &values(method, 1.0, Some(&small_color(0.1, 0.1, 0.1))),
        );
        assert_eq!(invalid_parameter_id(result), "image", "{method}");
    }
}

#[test]
fn luminance_plus_color_refuses_mono_images_but_mix_takes_them() {
    let mono = ImageBuffer::filled(2, 2, 1, 0.3).unwrap();
    let other = ImageBuffer::filled(2, 2, 1, 0.5).unwrap();
    let module = LuminanceCombineModule::new();
    let refused = module.apply(&mono, &values("luminanceColor", 1.0, Some(&other)));
    assert_eq!(invalid_parameter_id(refused), "method");
    let mixed = module
        .apply(&mono, &values("mix", 1.0, Some(&other)))
        .unwrap();
    assert_eq!(mixed.pixels()[0], 0.5);
}
