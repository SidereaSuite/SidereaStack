//! Port of `RecombineStarsModuleTests` (RecombineStarsModuleTests.swift).

mod support;

use std::collections::BTreeMap;

use stack_core::{
    ImageBuffer, ImageMetadata, ModuleError, ParameterKind, ParameterValue, ParameterValues,
    ProcessingModule,
};
use stack_modules::{RecombineStarsModule, builtin_modules};
use support::invalid_parameter_id;

fn module() -> RecombineStarsModule {
    RecombineStarsModule::new()
}

fn mono(pixels: &[f32]) -> ImageBuffer {
    ImageBuffer::new(pixels.len(), 1, 1, pixels.to_vec()).unwrap()
}

fn mono_with(pixels: &[f32], metadata: ImageMetadata) -> ImageBuffer {
    mono(pixels).with_metadata(metadata)
}

/// Two pixels, three channels; the red, green and blue values of both pixels.
fn color(red: &[f32], green: &[f32], blue: &[f32]) -> ImageBuffer {
    let pixels = [red, green, blue].concat();
    ImageBuffer::new(red.len(), 1, 3, pixels).unwrap()
}

fn values(blend: &str, strength: f64, stars: Option<ImageBuffer>) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module().parameters());
    values.set("blend", ParameterValue::Choice(blend.to_string()));
    values.set("strength", ParameterValue::Number(strength));
    match stars {
        Some(stars) => values.resolving_images(BTreeMap::from([("image".to_string(), stars)])),
        None => values,
    }
}

fn screen(stars: ImageBuffer) -> ParameterValues {
    values("screen", 1.0, Some(stars))
}

fn expect_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() <= 1e-6, "{a} is not {e}");
    }
}

#[test]
fn declares_a_star_image_a_blend_mode_and_a_strength_slider() {
    let module = module();
    assert_eq!(module.id(), "builtin.star-recombine");
    let ids: Vec<&str> = module.parameters().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["image", "blend", "strength"]);
    assert!(matches!(module.parameters()[0].kind, ParameterKind::Image));
    match &module.parameters()[1].kind {
        ParameterKind::Choice { options } => {
            let option_ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
            assert_eq!(option_ids, ["screen", "add"]);
        }
        other => panic!("second parameter is not a choice: {other:?}"),
    }
    assert_eq!(
        module.parameters()[1].default_value,
        ParameterValue::Choice("screen".to_string())
    );
    assert_eq!(
        module.parameters()[2].default_value,
        ParameterValue::Number(1.0)
    );
}

#[test]
fn is_registered_with_its_stable_id() {
    assert!(
        builtin_modules()
            .iter()
            .any(|m| m.id() == "builtin.star-recombine")
    );
    assert_eq!(RecombineStarsModule::ID, "builtin.star-recombine");
}

#[test]
fn screen_lightens_with_one_minus_one_minus_a_times_one_minus_b() {
    let result = module()
        .apply(
            &mono(&[0.2, 0.5, 0.8, 0.0]),
            &screen(mono(&[0.5, 0.5, 0.5, 0.3])),
        )
        .unwrap();
    expect_close(result.pixels(), &[0.6, 0.75, 0.9, 0.3]);
}

#[test]
fn screen_with_a_mono_star_image_goes_onto_every_channel_of_a_color_image() {
    let image = color(&[0.2, 0.5], &[0.4, 0.6], &[0.8, 0.0]);
    let result = module().apply(&image, &screen(mono(&[0.5, 0.25]))).unwrap();
    assert_eq!(result.channel_count(), 3);
    expect_close(result.pixels(), &[0.6, 0.625, 0.7, 0.7, 0.9, 0.25]);
}

#[test]
fn screen_of_values_outside_zero_to_one_follows_the_formula_unclipped() {
    let image = mono(&[-0.2, 1.5, 0.5, 0.5]);
    let stars = mono(&[0.5, 0.5, -0.2, 1.5]);
    let full = module().apply(&image, &screen(stars.clone())).unwrap();
    expect_close(full.pixels(), &[0.4, 1.25, 0.4, 1.25]);
    let half = module()
        .apply(&image, &values("screen", 0.5, Some(stars)))
        .unwrap();
    expect_close(half.pixels(), &[0.1, 1.375, 0.45, 0.875]);
}

#[test]
fn add_sums_the_light_and_does_not_clip() {
    let result = module()
        .apply(
            &mono(&[0.2, 0.7]),
            &values("add", 1.0, Some(mono(&[0.5, 0.6]))),
        )
        .unwrap();
    expect_close(result.pixels(), &[0.7, 1.3]);
}

#[test]
fn strength_blends_between_the_image_and_the_full_effect() {
    let result = module()
        .apply(&mono(&[0.2]), &values("add", 0.25, Some(mono(&[0.4]))))
        .unwrap();
    expect_close(result.pixels(), &[0.3]);
}

#[test]
fn strength_one_is_the_full_effect() {
    let result = module()
        .apply(
            &mono(&[0.2, 0.9]),
            &values("screen", 1.0, Some(mono(&[0.5, 0.5]))),
        )
        .unwrap();
    expect_close(result.pixels(), &[0.6, 0.95]);
}

#[test]
fn strength_zero_returns_the_image_bit_for_bit() {
    let image = mono_with(
        &[0.2, f32::NAN, 0.123_456_79],
        ImageMetadata {
            exposure_time: Some(120.0),
            ..ImageMetadata::default()
        },
    );
    for blend in ["screen", "add"] {
        let result = module()
            .apply(&image, &values(blend, 0.0, Some(mono(&[0.9, 0.9, 0.9]))))
            .unwrap();
        let bits = |image: &ImageBuffer| -> Vec<u32> {
            image.pixels().iter().map(|v| v.to_bits()).collect()
        };
        assert_eq!(bits(&result), bits(&image));
        assert_eq!(result.metadata, image.metadata);
    }
}

#[test]
fn a_mono_star_image_goes_onto_every_channel_of_a_color_image() {
    let image = color(&[0.1, 0.2], &[0.3, 0.4], &[0.5, 0.6]);
    let result = module()
        .apply(&image, &values("add", 1.0, Some(mono(&[0.25, 0.5]))))
        .unwrap();
    assert_eq!(result.channel_count(), 3);
    expect_close(result.pixels(), &[0.35, 0.7, 0.55, 0.9, 0.75, 1.1]);
}

#[test]
fn a_color_star_image_goes_onto_its_own_channels() {
    let image = color(&[0.1, 0.2], &[0.3, 0.4], &[0.5, 0.6]);
    let stars = color(&[0.1, 0.0], &[0.0, 0.2], &[0.3, 0.0]);
    let result = module()
        .apply(&image, &values("add", 1.0, Some(stars)))
        .unwrap();
    expect_close(result.pixels(), &[0.2, 0.2, 0.3, 0.6, 0.8, 0.6]);
}

#[test]
fn a_color_star_image_on_a_mono_image_is_refused() {
    let stars = color(&[0.1, 0.1], &[0.1, 0.1], &[0.1, 0.1]);
    assert_eq!(
        invalid_parameter_id(module().apply(&mono(&[0.1, 0.2]), &screen(stars))),
        "image"
    );
}

#[test]
fn a_different_size_is_refused() {
    let image = mono(&[0.1, 0.2]);
    assert_eq!(
        invalid_parameter_id(module().apply(&image, &screen(mono(&[0.1, 0.2, 0.3])))),
        "image"
    );
    let taller = ImageBuffer::new(2, 2, 1, vec![0.0; 4]).unwrap();
    assert_eq!(
        invalid_parameter_id(module().apply(&image, &screen(taller))),
        "image"
    );
}

#[test]
fn a_missing_star_image_is_refused() {
    let result: Result<ImageBuffer, ModuleError> =
        module().apply(&mono(&[0.1]), &values("screen", 1.0, None));
    assert_eq!(invalid_parameter_id(result), "image");
}

#[test]
fn no_data_stays_no_data() {
    let result = module()
        .apply(
            &mono(&[f32::NAN, 0.2, 0.2]),
            &values("add", 1.0, Some(mono(&[0.5, f32::NAN, 0.5]))),
        )
        .unwrap();
    assert!(result.pixels()[0].is_nan());
    assert_eq!(result.pixels()[1], 0.2);
    expect_close(&[result.pixels()[2]], &[0.7]);
}

#[test]
fn the_result_keeps_the_metadata_of_the_active_image() {
    let image = mono_with(
        &[0.1, 0.2],
        ImageMetadata {
            exposure_time: Some(300.0),
            ..ImageMetadata::default()
        },
    );
    let stars = mono_with(
        &[0.3, 0.3],
        ImageMetadata {
            exposure_time: Some(5.0),
            ..ImageMetadata::default()
        },
    );
    let result = module().apply(&image, &screen(stars)).unwrap();
    assert_eq!(result.metadata, image.metadata);
    assert_eq!(result.metadata.exposure_time, Some(300.0));
}
