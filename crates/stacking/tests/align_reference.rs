//! Comparison with the Swift core (SIDEREA-232, SIDEREA-247): the cases `stacking.alignment.bilinear` and
//! `stacking.alignment.lanczos3` of the committed reference set (the star detector, the matcher and the resampling on one frame
//! pair) and `stacking.alignstep.*` (the whole `AlignmentStep` over small FITS frames, see `AlignmentStepCases.swift`).

mod align_support;

use std::path::{Path, PathBuf};

use align_support::{TempDir, collected, recording_context};
use serde_json::{Value, json};
use stack_core::{ImageBuffer, Interpolation, SimilarityTransform, StarDetector};
use stack_io::{FitsReader, FitsWriter, ImageReader, ImageWriter};
use stack_reference::{Array, Case, ReferenceSet};
use stack_stacking::alignment::{AlignmentStep, StarMatcher};
use stack_stacking::step::{StackingEvent, StackingStep, trace};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn image(array: &Array) -> ImageBuffer {
    ImageBuffer::new(
        array.width,
        array.height,
        array.channels,
        array.data.clone(),
    )
    .expect("an image of the case")
}

fn transform_json(transform: &SimilarityTransform) -> Value {
    json!({
        "scale": transform.scale,
        "rotation": transform.rotation,
        "tx": transform.tx,
        "ty": transform.ty,
    })
}

/// The detector, the matcher and the resampling over the case's frame pair, compared with what Swift stored.
fn check_alignment(name: &str, interpolation: Interpolation) {
    let case = case(&format!("stacking.alignment.{name}"));
    assert_eq!(
        case.parameters["interpolation"].as_str(),
        Some(name),
        "{name} runs with another interpolation"
    );
    let reference = image(case.input("alignment-reference"));
    let frame = image(case.input("alignment-frame"));
    let detector = StarDetector {
        max_stars: case.parameters["detector_max_stars"]
            .as_u64()
            .expect("detector_max_stars") as usize,
        ..StarDetector::default()
    };
    let reference_stars = detector.detect(&reference);
    let frame_stars = detector.detect(&frame);
    let (transform, matches) = StarMatcher::default()
        .transform(&reference_stars, &frame_stars)
        .expect("the matcher finds the transform of the case");

    case.assert_values(&json!({
        "reference_stars": reference_stars.len(),
        "frame_stars": frame_stars.len(),
        "matches": matches,
        "transform": transform_json(&transform),
    }));
    let aligned = frame
        .resampled(transform, interpolation, None, false)
        .expect("a resampled frame");
    case.assert_output(
        "aligned",
        &Array::planar(
            aligned.width(),
            aligned.height(),
            aligned.channel_count(),
            aligned.pixels().to_vec(),
        ),
    );
}

#[test]
fn the_bilinear_alignment_matches_swift() {
    check_alignment("bilinear", Interpolation::Bilinear);
}

#[test]
fn the_lanczos3_alignment_matches_swift() {
    check_alignment("lanczos3", Interpolation::Lanczos3);
}

// MARK: AlignmentStep over FITS frames (AlignmentStepCases.swift)

fn index_of(frames: &[PathBuf], frame: &Path) -> usize {
    frames
        .iter()
        .position(|candidate| candidate == frame)
        .unwrap_or_else(|| panic!("an event names {frame:?}, which is not an input"))
}

fn by_index(list: &mut [Value]) {
    list.sort_by_key(|entry| entry["index"].as_u64().unwrap_or(0));
}

/// Runs the step the way `AlignmentStepCases.swift` did and compares the numbers of every frame, the reference it chose, the
/// skipped frames and the pixels of every aligned frame.
fn check_alignment_step(name: &str) {
    let case = case(&format!("stacking.alignstep.{name}"));
    let interpolation = match case.parameters["interpolation"].as_str() {
        Some("bilinear") => Interpolation::Bilinear,
        Some("lanczos3") => Interpolation::Lanczos3,
        other => panic!("unknown interpolation {other:?}"),
    };
    let directory = TempDir::new();
    let frames: Vec<PathBuf> = case
        .inputs
        .iter()
        .enumerate()
        .map(|(index, array)| {
            let path = directory.path().join(format!("frame-{index:02}.fits"));
            FitsWriter.write(&image(array), &path).expect("a frame");
            path
        })
        .collect();
    let reference = case.parameters["reference"]
        .as_u64()
        .map(|index| frames[index as usize].clone());
    let step = AlignmentStep {
        reference,
        interpolation,
        ..AlignmentStep::default()
    };

    let (context, events) = recording_context(&directory.path().join("work"));
    let files = step.run(&frames, &context).expect("the alignment runs");

    let mut aligned = Vec::new();
    let mut detected = Vec::new();
    let mut skipped = Vec::new();
    let mut chosen = Value::Null;
    for event in collected(&events) {
        match event {
            StackingEvent::Aligned(found) => aligned.push(json!({
                "index": index_of(&frames, &found.frame),
                "stars": found.stars,
                "matched": found.matched,
                "status": serde_json::to_value(found.status).expect("a status"),
                "geometry": found.geometry.map(|geometry| json!({
                    "shift_x": geometry.shift_x,
                    "shift_y": geometry.shift_y,
                    "rotation": geometry.rotation,
                    "scale": geometry.scale,
                })),
            })),
            StackingEvent::StarsDetected { frame, stars } => {
                detected.push(json!({"index": index_of(&frames, &frame), "stars": stars}));
            }
            StackingEvent::Skipped { frame, reason } => skipped.push(json!({
                "index": index_of(&frames, &frame),
                "reason": reason.english(),
            })),
            StackingEvent::ReferenceChosen { frame, stars, fwhm } => {
                chosen = json!({"index": index_of(&frames, &frame), "stars": stars, "fwhm": fwhm});
            }
            _ => {}
        }
    }
    by_index(&mut aligned);
    by_index(&mut detected);
    by_index(&mut skipped);
    let origins = trace(&frames, &files);
    let outputs: Vec<usize> = origins
        .iter()
        .map(|origin| index_of(&frames, origin))
        .collect();
    case.assert_values(&json!({
        "frames": aligned,
        "stars_detected": detected,
        "reference": chosen,
        "skipped": skipped,
        "outputs": outputs,
    }));
    for (file, index) in files.iter().zip(&outputs) {
        let result = FitsReader.read(file).expect("an aligned frame");
        case.assert_output(
            &format!("aligned-{index:02}"),
            &Array::planar(
                result.width(),
                result.height(),
                result.channel_count(),
                result.pixels().to_vec(),
            ),
        );
    }
}

#[test]
fn the_alignment_step_with_a_given_reference_matches_swift_frame_by_frame() {
    check_alignment_step("manual");
}

#[test]
fn the_alignment_step_with_an_automatic_reference_matches_swift_frame_by_frame() {
    check_alignment_step("automatic");
}

#[test]
fn the_cases_run_the_default_step_settings() {
    // The detector of the cases is the one `AlignmentStep` uses; a change of its default would make the cases stale.
    assert_eq!(AlignmentStep::default().detector.max_stars, 1500);
}
