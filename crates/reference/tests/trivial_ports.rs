//! Four operations simple enough to port in a few lines, compared with the Swift results from the committed set. They show
//! the intended use of the helper end to end (load, compute, compare), and tampering with a reference file turns them red
//! at the changed value (`SIDEREA-232`: run once with a changed byte in `testdata/reference/small/data/`).

use stack_reference::{Array, Case, ReferenceSet};

fn case(id: &str) -> Case {
    ReferenceSet::small()
        .expect("small reference set")
        .case(id)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// `ImageBuffer.resampled(by:)` with a shift by whole pixels: output (x, y) is source (x + tx, y + ty), NaN outside.
#[test]
fn integer_shift_copies_pixels_and_leaves_the_border_without_data() {
    let case = case("core.resample.integer-shift");
    let input = case.input("rgb");
    let tx = case.parameters["transform"]["tx"].as_f64().unwrap() as i64;
    let ty = case.parameters["transform"]["ty"].as_f64().unwrap() as i64;
    let mut data = vec![f32::NAN; input.data.len()];
    for channel in 0..input.channels {
        for y in 0..input.height {
            for x in 0..input.width {
                let (sx, sy) = (x as i64 + tx, y as i64 + ty);
                if (0..input.width as i64).contains(&sx) && (0..input.height as i64).contains(&sy) {
                    data[channel * input.width * input.height + y * input.width + x] =
                        input.at(channel, sx as usize, sy as usize);
                }
            }
        }
    }
    case.assert_output(
        "result",
        &Array::planar(input.width, input.height, input.channels, data),
    );
}

/// `displayComponents()` without a stretch: clamp to 0...1, NaN shows as 0, RGB gets an opaque fourth component.
#[test]
fn unstretched_display_clamps_and_adds_an_alpha_component() {
    let case = case("core.display-components.unstretched");
    let input = case.input("edge");
    let mut data = vec![1.0_f32; input.width * input.height * 4];
    for channel in 0..input.channels {
        for y in 0..input.height {
            for x in 0..input.width {
                let value = input.at(channel, x, y);
                data[(y * input.width + x) * 4 + channel] = if value.is_nan() {
                    0.0
                } else {
                    value.clamp(0.0, 1.0)
                };
            }
        }
    }
    case.assert_output(
        "components",
        &Array::interleaved(input.width, input.height, 4, data),
    );
}

/// `ImageBuffer.subtracting(_:scaledBy:)`: `light - factor * dark`, two Float32 roundings like the Swift code.
#[test]
fn scaled_dark_subtraction() {
    let case = case("stacking.calibration.subtract-scaled");
    let factor = case.parameters["factor"].as_f64().unwrap() as f32;
    let (light, dark) = (
        case.input("calibration-light"),
        case.input("calibration-dark"),
    );
    let data = light
        .data
        .iter()
        .zip(&dark.data)
        .map(|(light, dark)| light - factor * dark)
        .collect();
    case.assert_output(
        "result",
        &Array::planar(light.width, light.height, light.channels, data),
    );
}

/// `InvertModule`: `1 - x`.
#[test]
fn invert_module() {
    let case = case("module.invert.default");
    let input = case.input("rgb");
    let data = input.data.iter().map(|value| 1.0 - value).collect();
    case.assert_output(
        "result",
        &Array::planar(input.width, input.height, input.channels, data),
    );
}
