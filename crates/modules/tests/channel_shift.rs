//! Port of `ChannelShiftModuleTests` (ChannelShiftModuleTests.swift).
// Indexed channel loops read like the Swift tests they are ported from.
#![allow(clippy::needless_range_loop)]

mod support;

use stack_core::{
    ChannelOffset, ChannelShift, ImageBuffer, ParameterValue, ParameterValues, ProcessingModule,
};
use stack_modules::{ChannelShiftModule, formatted_offset};
use support::{invalid_parameter_id, invalid_parameter_reason};

fn module() -> ChannelShiftModule {
    ChannelShiftModule::new()
}

/// Gaussian stars on a 0.05 sky with a little noise; the channels have the same stars, channel `i` moved by `shifts[i]`
/// pixels.
fn star_field(shifts: &[(f64, f64)]) -> ImageBuffer {
    star_field_with(shifts.len(), |channel, _| shifts[channel])
}

/// Like `star_field`, with the shift of a channel given per star (the index counts the stars row by row).
fn star_field_with(channels: usize, shift_of: impl Fn(usize, usize) -> (f64, f64)) -> ImageBuffer {
    let size = 200_usize;
    let mut state: u64 = 5;
    let mut uniform = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((z ^ (z >> 31)) >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    };
    let mut centers: Vec<(f64, f64, f32)> = Vec::new();
    let mut index = 0_usize;
    for gy in (30..size - 20).step_by(30) {
        for gx in (30..size - 20).step_by(30) {
            centers.push((
                gx as f64 + ((index * 7) % 5) as f64 - 2.3,
                gy as f64 + ((index * 11) % 5) as f64 - 2.1,
                0.2 + 0.4 * ((index * 13) % 10) as f32 / 9.0,
            ));
            index += 1;
        }
    }
    let mut pixels: Vec<f32> = Vec::new();
    for channel in 0..channels {
        let mut plane = vec![0.05_f32; size * size];
        for (star_index, &(star_x, star_y, peak)) in centers.iter().enumerate() {
            let shift = shift_of(channel, star_index);
            let (cx, cy) = (star_x + shift.0, star_y + shift.1);
            for y in (cy as i64 - 9)..=(cy as i64 + 9) {
                for x in (cx as i64 - 9)..=(cx as i64 + 9) {
                    let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                    plane[y as usize * size + x as usize] +=
                        peak * (-(dx * dx + dy * dy) / (2.0 * 1.8 * 1.8)).exp() as f32;
                }
            }
        }
        pixels.extend(
            plane
                .into_iter()
                .map(|value| value + 0.001 * (uniform() - 0.5) as f32),
        );
    }
    ImageBuffer::new(size, size, channels, pixels).unwrap()
}

/// The intensity-weighted center of the stars of one channel, to compare channels with each other.
fn centroid_offset(image: &ImageBuffer, channel: usize, from: usize) -> (f64, f64) {
    let centroid = |channel: usize| {
        let plane = &image.pixels()[image.channel_range(channel)];
        let (mut sum, mut sx, mut sy) = (0.0, 0.0, 0.0);
        for (index, &raw) in plane.iter().enumerate() {
            // Only the stars count: the noise of the sky would pull the centroid toward the middle of the picture.
            let value = if raw > 0.06 {
                f64::from(raw - 0.05)
            } else {
                0.0
            };
            sum += value;
            sx += value * (index % image.width()) as f64;
            sy += value * (index / image.width()) as f64;
        }
        (sx / sum, sy / sum)
    };
    let (a, b) = (centroid(channel), centroid(from));
    (a.0 - b.0, a.1 - b.1)
}

fn values(overrides: &[(&str, ParameterValue)]) -> ParameterValues {
    let mut values = ParameterValues::from_defaults(module().parameters());
    for (id, value) in overrides {
        values.set(*id, value.clone());
    }
    values
}

fn manual(overrides: &[(&str, f64)]) -> ParameterValues {
    let mut all = vec![("mode", ParameterValue::Choice("manual".into()))];
    all.extend(
        overrides
            .iter()
            .map(|(id, value)| (*id, ParameterValue::Number(*value))),
    );
    values(&all)
}

fn bright() -> ImageBuffer {
    star_field(&[(1.4, -0.6), (0.0, 0.0), (-0.8, 0.5)])
}

#[test]
fn measures_the_offset_of_each_channel_from_the_reference() {
    let offsets = ChannelShift::measure(&bright(), 1, &ChannelShift::default_detector()).unwrap();
    assert_eq!(offsets[1], ChannelOffset::ZERO);
    assert!((offsets[0].x - 1.4).abs() < 0.1 && (offsets[0].y + 0.6).abs() < 0.1);
    assert!((offsets[2].x + 0.8).abs() < 0.1 && (offsets[2].y - 0.5).abs() < 0.1);
}

#[test]
fn automatic_lines_the_channels_up() {
    let image = bright();
    let result = module().apply(&image, &values(&[])).unwrap();
    for channel in [0, 2] {
        let offset = centroid_offset(&result, channel, 1);
        assert!(
            offset.0.abs() < 0.05 && offset.1.abs() < 0.05,
            "{channel}: {offset:?}"
        );
    }
    // The reference channel is not touched.
    assert_eq!(
        result.pixels()[result.channel_range(1)],
        image.pixels()[image.channel_range(1)]
    );
}

#[test]
fn automatic_reports_what_it_measured() {
    let (_, note) = module().apply_noting(&bright(), &values(&[])).unwrap();
    let note = note.unwrap();
    // The note uses the shared offset format: U+2212 for minus, never the ASCII hyphen.
    assert!(note.contains("R \u{2212}"), "{note}");
    assert!(!note.contains('-'));
    assert!(note.contains("B +"));
    assert!(note.starts_with("Automatic: "));
}

#[test]
fn manual_moves_a_channel_by_the_typed_shift() {
    let image = star_field(&[(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]);
    let result = module()
        .apply(&image, &manual(&[("redX", 1.5), ("redY", -0.5)]))
        .unwrap();
    let offset = centroid_offset(&result, 0, 1);
    // The resampled channel's star tails fall below the test's threshold earlier, which moves its centroid by a few hundredths.
    assert!(
        (offset.0 - 1.5).abs() < 0.1 && (offset.1 + 0.5).abs() < 0.1,
        "{offset:?}"
    );
    assert_eq!(
        result.pixels()[result.channel_range(2)],
        image.pixels()[image.channel_range(2)]
    );
}

#[test]
fn manual_with_zero_shifts_leaves_the_image_as_it_is() {
    let image = star_field(&[(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)]);
    assert_eq!(module().apply(&image, &manual(&[])).unwrap(), image);
}

#[test]
fn the_region_preview_gets_the_measurement_of_the_whole_image() {
    let image = bright();
    let settled = module()
        .parameters_for_region_preview(&image, &values(&[]))
        .unwrap();
    assert_eq!(settled.choice("mode").unwrap(), "manual");
    assert!((settled.number("redX").unwrap() + 1.4).abs() < 0.1);
    // Running the settled values gives what the automatic mode gives.
    let direct = module().apply(&image, &values(&[])).unwrap();
    let via_preview = module().apply(&image, &settled).unwrap();
    assert_eq!(direct, via_preview);
    assert!(module().previews_full_resolution_region() && module().shows_channel_tiles());
}

#[test]
fn the_region_preview_keeps_manual_values_as_they_are() {
    let parameters = manual(&[("redX", 1.0)]);
    let settled = module()
        .parameters_for_region_preview(&bright(), &parameters)
        .unwrap();
    assert_eq!(settled, parameters);
}

#[test]
fn an_empty_image_tells_to_use_manual() {
    let image = ImageBuffer::filled(64, 64, 3, 0.1).unwrap();
    let result = module().apply(&image, &values(&[]));
    assert!(
        invalid_parameter_reason(result).starts_with("Too few stars found in all three channels")
    );
}

#[test]
fn a_mono_image_is_refused() {
    let image = ImageBuffer::filled(64, 64, 1, 0.1).unwrap();
    let result = module().apply(&image, &values(&[]));
    assert_eq!(invalid_parameter_id(result), "mode");
    let result = module().apply(&image, &values(&[]));
    assert!(invalid_parameter_reason(result).starts_with("Channel Shift needs a color image"));
}

#[test]
fn matches_that_do_not_agree_on_one_offset_are_no_measurement() {
    // The red stars lie 0, 2, 4, 6, 8 and 10 px from the green ones in turn: every star has a partner, but at most six of
    // them agree with the median, fewer than the eight an offset needs.
    let image = star_field_with(3, |channel, star| {
        if channel == 0 {
            ((star % 6) as f64 * 2.0, 0.0)
        } else {
            (0.0, 0.0)
        }
    });
    assert!(ChannelShift::measure(&image, 1, &ChannelShift::default_detector()).is_none());
}

#[test]
fn manual_shifts_only_show_in_manual_mode() {
    let module = module();
    let shown = module
        .parameters()
        .iter()
        .filter(|descriptor| {
            descriptor
                .shown_when
                .as_ref()
                .is_some_and(|c| c.option_id == "manual")
        })
        .count();
    assert_eq!(shown, 6);
    let reference = module
        .parameters()
        .iter()
        .find(|p| p.id == "reference")
        .unwrap();
    assert_eq!(
        reference.shown_when.as_ref().unwrap().option_id,
        "automatic"
    );
}

#[test]
fn offsets_are_formatted_with_a_true_minus_and_two_decimals() {
    assert_eq!(formatted_offset(0.424), "+0.42");
    assert_eq!(formatted_offset(-0.1), "\u{2212}0.10");
    // The sign follows the rounded value.
    assert_eq!(formatted_offset(-0.004), "+0.00");
    assert_eq!(formatted_offset(-0.0), "+0.00");
}

#[test]
fn shifting_needs_one_shift_per_channel() {
    let image = ImageBuffer::filled(8, 8, 3, 0.1).unwrap();
    assert!(ChannelShift::shifted(&image, &[ChannelOffset::ZERO]).is_err());
}
