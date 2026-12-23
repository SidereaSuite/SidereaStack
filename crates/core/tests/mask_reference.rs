//! Comparison with the Swift core (SIDEREA-244): the distance transform, the painted mask and the brush that paints it, the
//! planes of the step mask kinds and the overlay of a mask run on the inputs of the committed small set and must match the
//! Swift results within the tolerance class of each case (`core.distance-transform.*`, `core.paint-stroke.*`,
//! `core.painted-mask.*`, `core.step-mask.*`, `core.mask-overlay.*`).

use stack_core::{
    DistanceTransform, ImageBuffer, MaskOverlay, MaskTint, PaintBrush, PaintMode, PaintStroke,
    PaintedMask, StepMask, StepMaskKind,
};
use stack_reference::{Array, Case, ReferenceSet};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

fn mask_of(input: &Array) -> PaintedMask {
    PaintedMask::from_values(input.width, input.height, input.data.clone()).unwrap()
}

fn plane_array(width: usize, height: usize, data: Vec<f32>) -> Array {
    Array::planar(width, height, 1, data)
}

fn number(value: &serde_json::Value, key: &str) -> f64 {
    value[key]
        .as_f64()
        .unwrap_or_else(|| panic!("{key} is a number"))
}

/// One stroke of the case parameters (`size`, `softness`, `opacity`, `points`) on `mask`.
fn stroke(mode: PaintMode, parameters: &serde_json::Value, mask: &PaintedMask) -> PaintedMask {
    let brush = PaintBrush::new(
        mode,
        number(parameters, "size"),
        number(parameters, "softness"),
        number(parameters, "opacity"),
    );
    let mut stroke = PaintStroke::new(brush, mask);
    for point in parameters["points"].as_array().unwrap() {
        stroke.add(point[0].as_f64().unwrap(), point[1].as_f64().unwrap());
    }
    stroke.mask().clone()
}

#[test]
fn the_brush_paints_and_erases_like_swift() {
    let case = case("core.paint-stroke.paint-and-erase");
    let expected = case.output("painted-mask");
    let blank = PaintedMask::new(expected.width, expected.height, 0.0).unwrap();
    let painted = stroke(PaintMode::Paint, &case.parameters["paint"], &blank);
    let result = stroke(PaintMode::Erase, &case.parameters["erase"], &painted);
    case.assert_output(
        "painted-mask",
        &plane_array(result.width(), result.height(), result.values().to_vec()),
    );
}

#[test]
fn resampling_a_mask_matches_swift() {
    for id in [
        "core.painted-mask.resampled-down",
        "core.painted-mask.resampled-up",
    ] {
        let case = case(id);
        let mask = mask_of(case.input("painted-mask"));
        let width = number(&case.parameters, "width") as usize;
        let height = number(&case.parameters, "height") as usize;
        let result = mask.resampled(width, height).unwrap();
        case.assert_output(
            "result",
            &plane_array(width, height, result.values().to_vec()),
        );
    }
}

#[test]
fn the_distance_transform_matches_swift() {
    for id in [
        "core.distance-transform.cap-6",
        "core.distance-transform.cap-100",
    ] {
        let case = case(id);
        let valid = case.input("valid");
        let flags: Vec<bool> = valid.data.iter().map(|&value| value != 0.0).collect();
        let cap = number(&case.parameters, "cap") as f32;
        let result =
            DistanceTransform::edge_distance(&flags, valid.width, valid.height, cap).unwrap();
        case.assert_output("result", &plane_array(valid.width, valid.height, result));
    }
}

#[test]
fn the_planes_of_the_step_mask_kinds_match_swift() {
    for name in [
        "stars",
        "stars-wide",
        "outside-stars",
        "painted",
        "outside-painted",
    ] {
        let case = case(&format!("core.step-mask.{name}"));
        let kind: StepMaskKind = serde_json::from_value(case.parameters["kind"].clone()).unwrap();
        let painted = matches!(kind, StepMaskKind::Painted | StepMaskKind::OutsidePainted)
            .then(|| mask_of(case.input("painted-mask")));
        let mask = StepMask::new(
            kind,
            number(&case.parameters, "growth"),
            number(&case.parameters, "softness"),
            painted,
        );
        let rgb = case.input("rgb");
        let image =
            ImageBuffer::new(rgb.width, rgb.height, rgb.channels, rgb.data.clone()).unwrap();
        let plane = mask.plane_for(&image).expect("a plane");
        case.assert_output("plane", &plane_array(rgb.width, rgb.height, plane));
    }
}

#[test]
fn the_overlay_of_a_mask_matches_swift() {
    let case = case("core.mask-overlay.red");
    let mask = case.input("painted-mask");
    let tint = MaskTint {
        red: number(&case.parameters, "red") as f32,
        green: number(&case.parameters, "green") as f32,
        blue: number(&case.parameters, "blue") as f32,
        opacity: number(&case.parameters, "opacity") as f32,
    };
    let overlay = MaskOverlay::new(&mask.data, mask.width, mask.height, tint).unwrap();
    let rgba: Vec<f32> = overlay.rgba().iter().map(|&byte| f32::from(byte)).collect();
    case.assert_output(
        "rgba",
        &Array::interleaved(mask.width, mask.height, 4, rgba),
    );
}
