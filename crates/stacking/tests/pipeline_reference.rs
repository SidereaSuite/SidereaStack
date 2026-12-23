//! Comparison with the Swift pipeline (SIDEREA-232, SIDEREA-247): the cases `stacking.pipeline.mono` and `stacking.pipeline.color`
//! of the committed small set, a complete `StackingPipeline.run` over lights, darks and flats (see `StackingPipelineCases.swift`).
//! The steps announced, the alignment numbers of every light, the reference, the rejections per frame and the stacked image are
//! compared.

mod common;
mod pipeline_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::TempDir;
use pipeline_support::Events;
use serde_json::{Value, json};
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_reference::{Array, Case, ReferenceSet};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::step::StackingEvent;

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// A frame of the case with the header Swift's run saw.
fn frame(input: &Array) -> ImageBuffer {
    let mut metadata = ImageMetadata::default();
    if let Some(pattern) = input.metadata_str("bayer_pattern") {
        metadata.bayer_pattern = BayerPattern::from_fits_value(pattern);
    }
    metadata.exposure_time = input.metadata.get("exposure_time").and_then(Value::as_f64);
    if let Some(frame_type) = input.metadata_str("frame_type") {
        metadata.frame_type = FrameType::from_fits_value(frame_type);
    }
    metadata.date_obs = input.metadata_str("date_obs").map(str::to_string);
    ImageBuffer::new(
        input.width,
        input.height,
        input.channels,
        input.data.clone(),
    )
    .expect("a reference input is a valid image")
    .with_metadata(metadata)
}

/// The file name without the `<index>-` prefixes the steps put before a frame's name on its way through the pipeline.
fn original_name(path: &Path) -> String {
    let mut name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    while let Some((prefix, rest)) = name.split_once('-') {
        if prefix.is_empty() || !prefix.bytes().all(|byte| byte.is_ascii_digit()) {
            break;
        }
        name = rest.to_string();
    }
    name
}

fn by_index(list: &mut [Value]) {
    list.sort_by_key(|entry| entry["index"].as_u64().unwrap_or(0));
}

fn check_pipeline(name: &str) {
    let case = case(&format!("stacking.pipeline.{name}"));
    let directory = TempDir::new();
    // `<kind>-<NN>` -> (kind, index); the inputs are named `pipeline-<name>-<kind>-<NN>`.
    let mut origin: Vec<(PathBuf, String, usize)> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    for input in &case.inputs {
        let rest = input
            .name
            .strip_prefix(&format!("pipeline-{name}-"))
            .expect("an input name");
        let (kind, index) = rest.rsplit_once('-').expect("kind and index");
        let index: usize = index.parse().expect("an index");
        let path: PathBuf = directory
            .path()
            .join(format!("{kind}s"))
            .join(format!("{kind}-{index:02}.fits"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        FitsWriter.write(&frame(input), &path).expect("a frame");
        origin.push((path.clone(), kind.to_string(), index));
        files.push(path);
    }
    let session = pipeline_support::session_of(&files);
    let settings = StackingSettings {
        trail_removal: TrailRemoval::Off,
        ..StackingSettings::default()
    };
    let steps = StackingPipeline::steps(&session, &settings);

    let events = Events::default();
    let results = StackingPipeline::run(
        &session,
        &settings,
        Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
    .expect("a run");
    assert_eq!(results.len(), 1);

    let find = |path: &Path| -> (String, usize) {
        origin
            .iter()
            .find(|(candidate, _, _)| original_name(candidate) == original_name(path))
            .map(|(_, kind, index)| (kind.clone(), *index))
            .unwrap_or_else(|| panic!("an event names {path:?}, which is not an input"))
    };
    let mut aligned = Vec::new();
    let mut chosen = Value::Null;
    let mut rejections = Vec::new();
    let mut skipped = Vec::new();
    for event in events.all() {
        match event {
            StackingEvent::Aligned(found) => aligned.push(json!({
                "index": find(&found.frame).1,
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
            StackingEvent::ReferenceChosen { frame, stars, fwhm } => {
                chosen = json!({"index": find(&frame).1, "stars": stars, "fwhm": fwhm});
            }
            StackingEvent::Rejections { counts, .. }
                if counts.iter().any(|count| find(&count.frame).0 == "light") =>
            {
                rejections = counts
                    .iter()
                    .map(|count| json!({"index": find(&count.frame).1, "low": count.low, "high": count.high}))
                    .collect();
            }
            StackingEvent::Skipped { frame, reason } => {
                let (kind, index) = find(&frame);
                skipped.push(json!({"kind": kind, "index": index, "reason": reason.english()}));
            }
            _ => {}
        }
    }
    by_index(&mut aligned);
    by_index(&mut rejections);
    let result = &results[0];
    case.assert_values(&json!({
        "steps": steps,
        "ncombine": result.frame_count(),
        "frames": aligned,
        "reference": chosen,
        "rejections": rejections,
        "skipped": skipped,
    }));
    let image = result.image();
    case.assert_output(
        "stack",
        &Array::planar(
            image.width(),
            image.height(),
            image.channel_count(),
            image.pixels().to_vec(),
        ),
    );
}

#[test]
fn a_mono_run_over_lights_darks_and_flats_matches_swift() {
    check_pipeline("mono");
}

#[test]
fn a_color_run_over_a_bayer_mosaic_matches_swift() {
    check_pipeline("color");
}
