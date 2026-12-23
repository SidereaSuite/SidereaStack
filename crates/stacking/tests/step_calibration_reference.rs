//! Comparison with the Swift calibration (SIDEREA-232/247): the cases `stacking.calibration.*` of the committed small set. Each runs
//! the Rust pixel math on the inputs Swift used and compares pointwise with what Swift produced.

use serde_json::Value;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_reference::{Array, Case, ReferenceSet};
use stack_stacking::calibration_math::{CalibrationMath, MINIMUM_FLAT_VALUE};
use stack_stacking::calibration_step::CalibrationStep;

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// An input of a case as the image Swift made it, with the metadata the stacking needs (pattern, exposure time, frame type, cards).
fn buffer(input: &Array) -> ImageBuffer {
    let mut metadata = ImageMetadata::default();
    if let Some(pattern) = input.metadata_str("bayer_pattern") {
        metadata.bayer_pattern = BayerPattern::from_fits_value(pattern);
    }
    metadata.exposure_time = input.metadata.get("exposure_time").and_then(Value::as_f64);
    if let Some(frame_type) = input.metadata_str("frame_type") {
        metadata.frame_type = FrameType::from_fits_value(frame_type);
    }
    if let Some(cards) = input
        .metadata
        .get("header_cards")
        .and_then(Value::as_object)
    {
        for (key, value) in cards {
            if let Some(text) = value.as_str() {
                metadata.header_cards.insert(key.clone(), text.to_string());
            }
        }
    }
    ImageBuffer::new(
        input.width,
        input.height,
        input.channels,
        input.data.clone(),
    )
    .expect("a reference input is a valid image")
    .with_metadata(metadata)
}

fn result(image: &ImageBuffer) -> Array {
    Array::planar(
        image.width(),
        image.height(),
        image.channel_count(),
        image.pixels().to_vec(),
    )
}

#[test]
fn subtracting_a_scaled_dark_matches_swift() {
    let case = case("stacking.calibration.subtract-scaled");
    let factor = case.parameters["factor"].as_f64().expect("a factor") as f32;
    let light = buffer(case.input("calibration-light"));
    let dark = buffer(case.input("calibration-dark"));
    let actual = light.subtracting_scaled(&dark, factor).expect("a result");
    case.assert_output("result", &result(&actual));
}

#[test]
fn normalizing_a_mosaic_to_the_median_per_cell_matches_swift() {
    let case = case("stacking.calibration.normalize-median-cfa");
    let flat = buffer(case.input("calibration-flat"));
    assert!(
        flat.metadata.bayer_pattern.is_some(),
        "the input names its pattern"
    );
    case.assert_output("result", &result(&flat.normalized_to_median()));
}

#[test]
fn normalizing_a_mono_image_to_the_median_matches_swift() {
    let case = case("stacking.calibration.normalize-median-mono");
    let flat = buffer(case.input("calibration-flat-mono"));
    assert!(flat.metadata.bayer_pattern.is_none());
    case.assert_output("result", &result(&flat.normalized_to_median()));
}

#[test]
fn dividing_by_the_flat_matches_swift() {
    let case = case("stacking.calibration.divide-flat");
    let minimum = case.parameters["minimum_flat_value"]
        .as_f64()
        .expect("a limit") as f32;
    assert_eq!(minimum, MINIMUM_FLAT_VALUE);
    let light = buffer(case.input("calibration-light"));
    let flat = buffer(case.input("calibration-flat-normalized"));
    let actual = light.dividing_by_flat(&flat).expect("a result");
    case.assert_output("result", &result(&actual));
}

#[test]
fn correcting_outliers_of_a_mosaic_matches_swift() {
    let case = case("stacking.calibration.correct-outliers-cfa");
    let sigma = case.parameters["sigma"].as_f64().expect("a sigma") as f32;
    let light = buffer(case.input("calibration-light"));
    assert!(light.metadata.bayer_pattern.is_some());
    case.assert_output("result", &result(&light.correcting_outliers(sigma)));
}

#[test]
fn correcting_outliers_of_a_mono_image_matches_swift() {
    let case = case("stacking.calibration.correct-outliers-mono");
    let sigma = case.parameters["sigma"].as_f64().expect("a sigma") as f32;
    let light = buffer(case.input("calibration-light-mono"));
    assert!(light.metadata.bayer_pattern.is_none());
    case.assert_output("result", &result(&light.correcting_outliers(sigma)));
}

#[test]
fn the_whole_calibration_with_a_bias_subtracted_dark_matches_swift() {
    let case = case("stacking.calibration.calibrate-bias-subtracted-dark");
    let sigma = case.parameters["cosmetic_sigma"].as_f64().expect("a sigma") as f32;
    let corrects = case.parameters["corrects_cosmetics"]
        .as_bool()
        .expect("a switch");
    let light = buffer(case.input("calibration-light"));
    let bias = buffer(case.input("calibration-bias"));
    let dark = buffer(case.input("calibration-dark-bias-subtracted"));
    let flat = buffer(case.input("calibration-flat-normalized"));
    let actual = CalibrationStep::calibrate(
        &light,
        Some(&bias),
        Some(&dark),
        Some(&flat),
        corrects,
        sigma,
    )
    .expect("a calibrated light");
    case.assert_output("result", &result(&actual));
    assert_eq!(
        actual.metadata, light.metadata,
        "the light keeps its metadata"
    );
}

#[test]
fn the_whole_calibration_with_a_dark_that_contains_the_bias_matches_swift() {
    let case = case("stacking.calibration.calibrate-dark-with-bias");
    let corrects = case.parameters["corrects_cosmetics"]
        .as_bool()
        .expect("a switch");
    let light = buffer(case.input("calibration-light"));
    let dark = buffer(case.input("calibration-dark"));
    let flat = buffer(case.input("calibration-flat-normalized"));
    let actual = CalibrationStep::calibrate(&light, None, Some(&dark), Some(&flat), corrects, 5.0)
        .expect("a calibrated light");
    case.assert_output("result", &result(&actual));
}
