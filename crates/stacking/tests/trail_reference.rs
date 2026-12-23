//! Comparison with the Swift trail detection (SIDEREA-232/247): the cases `stacking.trail.*` of the committed small set. Each runs the
//! Rust `TrailDetector` on the frame Swift used and compares the trails (angle, offset, width and the ends of every lit segment, class
//! measured) and the mask `maskedByTrails` makes of them (which pixels are NaN: exact, and how many it blanked).

use serde_json::{Value, json};
use stack_core::ImageBuffer;
use stack_reference::{Array, Case, ReferenceSet};
use stack_stacking::trail_detection::{Trail, TrailDetector, masked_by_trails};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The detector Swift ran with: the settings of the case's `detector` parameters.
fn detector(case: &Case) -> TrailDetector {
    let parameters = &case.parameters["detector"];
    let number = |key: &str| {
        parameters[key]
            .as_f64()
            .unwrap_or_else(|| panic!("{}: no detector setting {key}", case.id))
    };
    TrailDetector {
        detection_sigma: number("detection_sigma") as f32,
        min_length_fraction: number("min_length_fraction"),
        min_length_pixels: number("min_length_pixels"),
        min_fill: number("min_fill"),
        max_gap: number("max_gap") as usize,
        min_aspect: number("min_aspect"),
        max_working_dimension: number("max_working_dimension") as usize,
        max_trails: number("max_trails") as usize,
    }
}

fn values(trails: &[Trail], blanked: usize) -> Value {
    json!({
        "trails": trails.iter().map(|trail| json!({
            "theta": trail.theta,
            "rho": trail.rho,
            "width": trail.width,
            "segments": trail.segments.iter().map(|s| json!([s.x0, s.y0, s.x1, s.y1])).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "blanked": blanked,
    })
}

fn check(id: &str) -> (Vec<Trail>, usize) {
    let case = case(id);
    let input = &case.inputs[0];
    let image = ImageBuffer::new(
        input.width,
        input.height,
        input.channels,
        input.data.clone(),
    )
    .expect("a reference input is a valid image");
    let trails = detector(&case).detect(&image);
    let (masked, blanked) = masked_by_trails(&image, &trails);

    case.assert_values(&values(&trails, blanked));
    case.assert_output(
        "masked",
        &Array::planar(
            masked.width(),
            masked.height(),
            masked.channel_count(),
            masked.pixels().to_vec(),
        ),
    );
    (trails, blanked)
}

#[test]
fn one_streak_across_the_frame_gives_swifts_line_and_mask() {
    let (trails, blanked) = check("stacking.trail.mono-single");
    assert_eq!(trails.len(), 1);
    assert!(blanked > 1000);
}

#[test]
fn two_crossing_streaks_of_different_width_give_swifts_lines_and_mask() {
    let (trails, _) = check("stacking.trail.mono-crossing");
    assert_eq!(trails.len(), 2);
    assert!((trails[0].width - trails[1].width).abs() > 1.0);
}

#[test]
fn a_streak_through_a_star_field_gives_swifts_line_and_mask() {
    let (trails, _) = check("stacking.trail.star-field");
    assert_eq!(trails.len(), 1);
}

#[test]
fn a_frame_searched_at_half_size_gives_swifts_lines_and_mask() {
    let (trails, _) = check("stacking.trail.diagonal-scaled");
    assert_eq!(trails.len(), 2);
}

#[test]
fn an_rgb_frame_with_a_partial_streak_gives_swifts_line_and_mask_in_every_channel() {
    let (trails, _) = check("stacking.trail.rgb-partial");
    assert_eq!(trails.len(), 1);
    assert_eq!(trails[0].segments.len(), 1);
}

#[test]
fn a_frame_with_empty_borders_gives_swifts_line_and_mask() {
    let (trails, _) = check("stacking.trail.nan-borders");
    assert_eq!(trails.len(), 1);
}
