//! Port of `DebayerModuleTests` (ModuleTests.swift).

mod geometry;
mod support;

use geometry::{cards, mono};
use stack_core::{
    BayerPattern, FrameType, ImageBuffer, ImageMetadata, ModuleCategory, ParameterKind,
    ParameterValue, ParameterValues, ProcessingModule,
};
use stack_modules::DebayerModule;
use support::{invalid_parameter_id, invalid_parameter_reason, values_of};

fn module() -> DebayerModule {
    DebayerModule::new()
}

fn defaults() -> ParameterValues {
    ParameterValues::from_defaults(module().parameters())
}

fn plane(image: &ImageBuffer, channel: usize) -> &[f32] {
    &image.pixels()[image.channel_range(channel)]
}

/// A 2x2 RGGB cell with a different value per sample: red 0.8, green 0.5 / 0.4, blue 0.2.
fn mosaic(header_pattern: Option<BayerPattern>) -> ImageBuffer {
    mono(2, 2, &[0.8, 0.5, 0.4, 0.2]).with_metadata(ImageMetadata {
        bayer_pattern: header_pattern,
        ..ImageMetadata::default()
    })
}

fn assert_all_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert!((actual - expected).abs() < 1e-6, "{actual} vs {expected}");
    }
}

#[test]
fn declares_the_swift_parameters() {
    let module = module();
    assert_eq!(module.id(), "builtin.debayer");
    assert_eq!(module.name(), "Debayer");
    assert_eq!(module.icon(), "grid");
    assert_eq!(module.category(), ModuleCategory::Calibration);
    assert_eq!(module.parameters().len(), 1);
    assert_eq!(module.parameters()[0].id, "pattern");
    assert_eq!(module.parameters()[0].label, "Bayer pattern");
    assert_eq!(
        module.parameters()[0].default_value,
        ParameterValue::Choice("auto".into())
    );
    let ParameterKind::Choice { options } = &module.parameters()[0].kind else {
        panic!("a choice");
    };
    let listed: Vec<(&str, &str)> = options
        .iter()
        .map(|o| (o.id.as_str(), o.label.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            ("auto", "From file header"),
            ("rggb", "RGGB"),
            ("bggr", "BGGR"),
            ("grbg", "GRBG"),
            ("gbrg", "GBRG"),
        ]
    );
    // One mosaic channel becomes three: there is no original to blend the result into.
    assert!(!module.supports_mask());
}

#[test]
fn automatic_pattern_needs_one_in_the_header() {
    let image = ImageBuffer::filled(2, 2, 1, 0.0).unwrap();
    let result = module().apply(&image, &defaults());
    assert_eq!(
        invalid_parameter_reason(result),
        "The file header names no Bayer pattern. Choose one."
    );
}

#[test]
fn automatic_pattern_uses_the_header_pattern() {
    let result = module()
        .apply(&mosaic(Some(BayerPattern::Rggb)), &defaults())
        .unwrap();
    assert_eq!(result.channel_count(), 3);
    // Red and blue each have one sample in the cell, so they fill the whole 2x2 image.
    assert_all_close(plane(&result, 0), &[0.8; 4]);
    assert_all_close(plane(&result, 2), &[0.2; 4]);
    // Green keeps its two samples and takes their mean (0.45) at the red and blue sites.
    assert_all_close(plane(&result, 1), &[0.45, 0.5, 0.4, 0.45]);
}

#[test]
fn explicit_pattern_beats_the_header_pattern() {
    let values = values_of(&module(), &[], &[("pattern", "bggr")]);
    let result = module()
        .apply(&mosaic(Some(BayerPattern::Rggb)), &values)
        .unwrap();
    // Read as BGGR the first sample is blue and the last one red: the opposite of the header.
    assert_all_close(plane(&result, 0), &[0.2; 4]);
    assert_all_close(plane(&result, 2), &[0.8; 4]);
}

#[test]
fn an_explicit_pattern_works_without_a_header_pattern() {
    let values = values_of(&module(), &[], &[("pattern", "rggb")]);
    let result = module().apply(&mosaic(None), &values).unwrap();
    assert_all_close(plane(&result, 0), &[0.8; 4]);
}

#[test]
fn rejects_an_image_that_is_already_in_color() {
    let image = ImageBuffer::filled(2, 2, 3, 0.0)
        .unwrap()
        .with_metadata(ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..ImageMetadata::default()
        });
    assert_eq!(
        invalid_parameter_id(module().apply(&image, &defaults())),
        "pattern"
    );
}

#[test]
fn keeps_the_metadata_except_the_bayer_pattern() {
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Grbg),
        exposure_time: Some(60.0),
        frame_type: Some(FrameType::Light),
        header_cards: cards(&[("OBJECT", "'M 31'")]),
        ..ImageMetadata::default()
    };
    let image = mono(2, 2, &[0.8, 0.5, 0.4, 0.2]).with_metadata(metadata.clone());
    let result = module().apply(&image, &defaults()).unwrap();
    let mut expected = metadata;
    expected.bayer_pattern = None;
    assert_eq!(result.metadata, expected);
}
