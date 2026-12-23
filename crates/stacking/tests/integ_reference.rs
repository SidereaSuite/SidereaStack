//! Comparison with the Swift core (SIDEREA-232, SIDEREA-247): the cases `stacking.sigma-clipping.*` and
//! `stacking.integration.*` of the committed reference set. The integration cases run over FITS frames the test writes from the
//! case's inputs, like the Swift writer did.

mod integ_support;

use integ_support::{TempDir, write_frames};
use serde_json::{Value, json};
use stack_core::ImageBuffer;
use stack_reference::{Array, Case, ReferenceSet};
use stack_stacking::integration_step::IntegrationStep;
use stack_stacking::sigma_clipping::SigmaClipping;

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn clipping(case: &Case) -> SigmaClipping {
    SigmaClipping {
        low_sigma: case.parameters["low_sigma"].as_f64().expect("low_sigma") as f32,
        high_sigma: case.parameters["high_sigma"].as_f64().expect("high_sigma") as f32,
        max_iterations: case.parameters["max_iterations"]
            .as_u64()
            .expect("max_iterations") as usize,
    }
}

/// Clips every column of the case's stack (one column per pixel stack, one row per frame).
fn check_sigma_clipping(id: &str, expected: SigmaClipping) {
    let case = case(id);
    assert_eq!(clipping(&case), expected, "{id} runs with other thresholds");
    let stack = case.input("clipping-stack");
    let (columns, samples) = (stack.width, stack.height);
    let (mut mean, mut rejected) = (Vec::new(), Vec::new());
    let (mut low, mut high) = (Vec::new(), Vec::new());
    for column in 0..columns {
        let mut values: Vec<f32> = (0..samples)
            .map(|sample| stack.data[sample * columns + column])
            .collect();
        let result = expected.clip(&mut values);
        mean.push(result.mean);
        rejected.push(result.rejected as f32);
        match result.kept {
            Some(kept) => {
                low.push(*kept.start());
                high.push(*kept.end());
            }
            None => {
                low.push(f32::NAN);
                high.push(f32::NAN);
            }
        }
    }
    for (name, data) in [
        ("mean", mean),
        ("rejected", rejected),
        ("kept-low", low),
        ("kept-high", high),
    ] {
        case.assert_output(name, &Array::planar(columns, 1, 1, data));
    }
}

#[test]
fn sigma_clipping_with_the_default_thresholds_matches_swift() {
    check_sigma_clipping("stacking.sigma-clipping.default", SigmaClipping::default());
}

#[test]
fn sigma_clipping_with_tight_thresholds_matches_swift() {
    check_sigma_clipping(
        "stacking.sigma-clipping.tight",
        SigmaClipping {
            low_sigma: 2.0,
            high_sigma: 2.0,
            max_iterations: 3,
        },
    );
}

fn check_integration(id: &str, step: IntegrationStep) {
    let case = case(id);
    assert_eq!(case.parameters["normalizes"], json!(step.normalizes));
    assert_eq!(clipping(&case), step.clipping);
    let directory = TempDir::new();
    let images: Vec<ImageBuffer> = case
        .inputs
        .iter()
        .filter(|input| input.name.starts_with("integration-frame-"))
        .map(|input| {
            ImageBuffer::new(
                input.width,
                input.height,
                input.channels,
                input.data.clone(),
            )
            .expect("a reference input is a valid image")
        })
        .collect();
    assert!(!images.is_empty(), "{id} has no frames");
    let urls = write_frames(&images, directory.path());
    let events = integ_support::Events::default();

    let result = {
        use stack_stacking::step::StackingStep;
        step.run(&urls, &integ_support::context(&events))
            .unwrap_or_else(|error| panic!("{id}: {error}"))
    };

    let image = &result.image;
    case.assert_output(
        "image",
        &Array::planar(
            image.width(),
            image.height(),
            image.channel_count(),
            image.pixels().to_vec(),
        ),
    );
    assert_eq!(
        image
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some(images.len().to_string().as_str())
    );
    let map = result.rejection_map.as_ref().expect("a rejection map");
    case.assert_output(
        "rejection-map",
        &Array::planar(
            map.width(),
            map.height(),
            map.channel_count(),
            map.pixels().to_vec(),
        ),
    );
    let coverage = result.coverage.as_ref().expect("a coverage image");
    case.assert_output(
        "coverage",
        &Array::planar(
            coverage.width(),
            coverage.height(),
            coverage.channel_count(),
            coverage.pixels().to_vec(),
        ),
    );
    let rejections: Vec<Value> = result
        .rejections
        .iter()
        .map(|rejection| json!({ "low": rejection.low, "high": rejection.high }))
        .collect();
    case.assert_values(&json!({ "rejections": rejections }));
}

#[test]
fn integration_with_normalization_matches_swift() {
    check_integration(
        "stacking.integration.normalized",
        IntegrationStep {
            makes_rejection_map: true,
            makes_coverage: true,
            ..IntegrationStep::default()
        },
    );
}

#[test]
fn integration_without_normalization_and_tight_clipping_matches_swift() {
    check_integration(
        "stacking.integration.not-normalized-tight",
        IntegrationStep {
            clipping: SigmaClipping {
                low_sigma: 2.0,
                high_sigma: 2.0,
                max_iterations: 5,
            },
            normalizes: false,
            makes_rejection_map: true,
            empty_value: f32::NAN,
            makes_coverage: true,
            ..IntegrationStep::default()
        },
    );
}
