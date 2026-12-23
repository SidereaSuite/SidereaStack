//! Port of `IntegrationStepTests` (IntegrationTests.swift, SIDEREA-247) plus the cancellation and memory checks of the Rust step.
//! None of the Swift tests of that suite uses `StackingPipeline`; the pipeline's use of the step is tested by the pipeline.

mod integ_support;

use integ_support::{
    TempDir, assert_close, integrate, integrate_cancellable, integrate_with_events, mono, rgb,
    skipped_frames, write_frames,
};
use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::integration_step::IntegrationStep;
use stack_stacking::sigma_clipping::SigmaClipping;
use stack_stacking::step::{FrameRejection, StackingEvent, StackingStep};

fn ncombine(image: &ImageBuffer) -> Option<&str> {
    image
        .metadata
        .header_cards
        .get("NCOMBINE")
        .map(String::as_str)
}

fn progress(events: &[StackingEvent], name: &str) -> Vec<(usize, usize)> {
    events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Progress {
                step,
                completed,
                total,
                ..
            } if step == name => Some((*completed, *total)),
            _ => None,
        })
        .collect()
}

fn absolute() -> IntegrationStep {
    IntegrationStep {
        normalizes: false,
        ..IntegrationStep::default()
    }
}

#[test]
fn normalizes_rejects_outliers_and_works_block_wise() {
    let directory = TempDir::new();
    let (width, height) = (4, 3);
    // 12 pixels per channel, rising with the index, so every channel has a spread (MAD > 0).
    let base: Vec<f32> = (0..width * height * 3)
        .map(|index| 0.1 + 0.02 * (index % 12) as f32 + 0.1 * (index / 12) as f32)
        .collect();
    let frame = |pixels: Vec<f32>| rgb(pixels, width, height);
    let mut images = vec![frame(base.clone()); 12];
    images[1] = frame(base.iter().map(|value| value * 0.5 + 0.2).collect()); // other sky background and contrast
    let mut hit = base.clone();
    let outlier_index = 12 + 11; // brightest pixel of channel 1, so it does not move median or MAD
    hit[outlier_index] += 5.0;
    images[2] = frame(hit);
    let wrong_size = ImageBuffer::filled(2, 2, 3, 0.5).expect("an image");

    let mut urls = write_frames(&images, directory.path());
    let odd_one = directory.path().join("odd.fits");
    FitsWriter
        .write(&wrong_size, &odd_one)
        .expect("a FITS file");
    urls.insert(3, odd_one.clone());

    // A budget of one byte forces single-row blocks.
    let step = IntegrationStep {
        makes_rejection_map: true,
        memory_budget: 1,
        ..IntegrationStep::default()
    };
    let (result, events) = integrate_with_events(&urls, &step);
    let result = result.expect("an integrated image");

    for (value, expected) in result.image.pixels().iter().zip(&base) {
        assert_close(*value, *expected, 1e-5);
    }
    let map = result.rejection_map.expect("a rejection map");
    assert_close(map.pixels()[outlier_index], 1.0 / 12.0, 1e-6);
    assert_eq!(ncombine(&result.image), Some("12"));

    assert!(progress(&events, &step.name()).contains(&(3, 3)));
    assert_eq!(skipped_frames(&events), vec![odd_one]);
}

#[test]
fn a_frame_of_another_size_is_skipped_with_the_reason() {
    let directory = TempDir::new();
    let urls = write_frames(
        &[
            mono(vec![0.1, 0.2, 0.3, 0.4], 2, 2),
            mono(vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6], 3, 2),
            mono(vec![0.1, 0.2, 0.3, 0.4], 2, 2),
        ],
        directory.path(),
    );

    let (result, events) = integrate_with_events(&urls, &absolute());

    assert_eq!(ncombine(&result.expect("an image").image), Some("2"));
    let reasons: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Skipped { reason, .. } => Some(reason.english().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(
        reasons,
        ["Size or channel count differs from the first frame (expected 2\u{d7}2, 1 channels)"]
    );
}

#[test]
fn reports_how_each_frame_was_matched_to_the_first() {
    let directory = TempDir::new();
    let base: Vec<f32> = (0..12).map(|index| 0.1 + 0.02 * index as f32).collect();
    let images: Vec<ImageBuffer> = [
        base.clone(),
        base.iter().map(|value| value * 0.5 + 0.2).collect(),
        base.clone(),
    ]
    .into_iter()
    .map(|pixels| mono(pixels, 4, 3))
    .collect();
    let urls = write_frames(&images, directory.path());

    let (result, events) = integrate_with_events(&urls, &IntegrationStep::default());
    result.expect("an image");

    let reported: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Normalization(list) => Some(list.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(reported.len(), 1);
    let list = &reported[0];
    assert_eq!(
        list.iter()
            .map(|item| item.frame.clone())
            .collect::<Vec<_>>(),
        urls
    );
    // The second frame has half the contrast on a raised sky: stretched by 2 and pulled down by 0.4.
    assert!((list[0].scale - 1.0).abs() < 1e-5 && list[0].offset.abs() < 1e-5);
    assert!((list[1].scale - 2.0).abs() < 1e-4 && (list[1].offset + 0.4).abs() < 1e-4);
    assert!((list[2].scale - 1.0).abs() < 1e-5 && list[2].offset.abs() < 1e-5);
}

#[test]
fn without_normalization_nothing_is_reported_about_it() {
    let directory = TempDir::new();
    let image = mono(vec![0.1, 0.2, 0.3, 0.4], 2, 2);
    let urls = write_frames(&[image.clone(), image], directory.path());

    let (result, events) = integrate_with_events(&urls, &absolute());
    result.expect("an image");

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, StackingEvent::Normalization(_)))
    );
}

#[test]
fn without_normalization_absolute_levels_survive() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    // Three exposures of the same scene at different background levels.
    let images: Vec<ImageBuffer> = [0.0_f32, 0.1, 0.2]
        .iter()
        .map(|level| mono(base.iter().map(|value| value + level).collect(), 3, 2))
        .collect();
    let urls = write_frames(&images, directory.path());

    let absolute = integrate(&urls, &absolute()).expect("an image");
    for (value, expected) in absolute.image.pixels().iter().zip(base) {
        assert_close(*value, expected + 0.1, 1e-5);
    }

    // Normalized, every frame is matched to the first one, so its level wins.
    let normalized = integrate(&urls, &IntegrationStep::default()).expect("an image");
    for (value, expected) in normalized.image.pixels().iter().zip(base) {
        assert_close(*value, expected, 1e-5);
    }
}

#[test]
fn nan_columns_are_left_out_of_the_mean_of_that_column() {
    let directory = TempDir::new();
    let (width, height) = (3, 2);
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    // Frame i is the base plus 0.01 * i; frames 0 and 1 have no data in column 1 (e.g. an alignment border).
    let images: Vec<ImageBuffer> = (0..6)
        .map(|index| {
            let mut pixels: Vec<f32> = base
                .iter()
                .map(|value| value + 0.01 * index as f32)
                .collect();
            if index < 2 {
                pixels[1] = f32::NAN;
                pixels[4] = f32::NAN;
            }
            mono(pixels, width, height)
        })
        .collect();
    let urls = write_frames(&images, directory.path());

    let step = IntegrationStep {
        makes_rejection_map: true,
        ..absolute()
    };
    let result = integrate(&urls, &step).expect("an image");

    for (index, value) in result.image.pixels().iter().enumerate() {
        let used: &[f32] = if index % width == 1 {
            &[2.0, 3.0, 4.0, 5.0]
        } else {
            &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0]
        };
        let expected = base[index] + 0.01 * used.iter().sum::<f32>() / used.len() as f32;
        assert_close(*value, expected, 1e-5);
    }
    // NaN is "no data", not a rejection.
    assert!(
        result
            .rejection_map
            .expect("a rejection map")
            .pixels()
            .iter()
            .all(|value| *value == 0.0)
    );
    assert_eq!(ncombine(&result.image), Some("6"));
}

#[test]
fn rejection_fraction_counts_all_frames_and_is_zero_elsewhere() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    let images: Vec<ImageBuffer> = (0..8)
        .map(|index| {
            let mut pixels = base.to_vec();
            if index < 2 {
                // Column 1 has data in only 6 of 8 frames.
                pixels[1] = f32::NAN;
                pixels[4] = f32::NAN;
            }
            if index == 7 {
                pixels[4] += 5.0; // and one of those 6 is an outlier
            }
            mono(pixels, 3, 2)
        })
        .collect();
    let urls = write_frames(&images, directory.path());

    // Six values can only exceed about 2 sigma, so the upper threshold is lowered to catch the outlier.
    let step = IntegrationStep {
        clipping: SigmaClipping {
            low_sigma: 4.0,
            high_sigma: 1.5,
            ..SigmaClipping::default()
        },
        makes_rejection_map: true,
        ..absolute()
    };
    let result = integrate(&urls, &step).expect("an image");

    let map = result.rejection_map.expect("a rejection map");
    for (index, value) in map.pixels().iter().enumerate() {
        // 1 rejected of all 8 frames, not of the 6 with data
        assert_close(*value, if index == 4 { 1.0 / 8.0 } else { 0.0 }, 1e-6);
    }
    for (value, expected) in result.image.pixels().iter().zip(base) {
        assert_close(*value, expected, 1e-5);
    }
}

#[test]
fn a_single_outlier_is_the_only_non_zero_rejection_value() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    let mut images = vec![mono(base.to_vec(), 3, 2); 12];
    let mut hit = base;
    hit[2] += 5.0;
    images[5] = mono(hit.to_vec(), 3, 2);
    let urls = write_frames(&images, directory.path());

    let step = IntegrationStep {
        makes_rejection_map: true,
        ..absolute()
    };
    let result = integrate(&urls, &step).expect("an image");

    let map = result.rejection_map.expect("a rejection map");
    for (index, value) in map.pixels().iter().enumerate() {
        assert_close(*value, if index == 2 { 1.0 / 12.0 } else { 0.0 }, 1e-6);
    }
    for (value, expected) in result.image.pixels().iter().zip(base) {
        assert_close(*value, expected, 1e-6);
    }
    // Without the request there is no map.
    assert!(
        integrate(&urls, &absolute())
            .expect("an image")
            .rejection_map
            .is_none()
    );
}

#[test]
fn counts_low_and_high_rejections_per_frame() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    let mut images = vec![mono(base.to_vec(), 3, 2); 12];
    let mut bright = base;
    bright[2] += 5.0; // a satellite trail in frame 5
    images[5] = mono(bright.to_vec(), 3, 2);
    let mut dark = base;
    dark[4] -= 5.0; // and a dead pixel in frame 8
    images[8] = mono(dark.to_vec(), 3, 2);
    // A frame that has no data at a pixel (alignment border) is not a rejection: checked at the pixel where frame 5's trail is
    // rejected, so the clipper really runs there and has to skip the NaN.
    let mut border = base;
    border[2] = f32::NAN;
    images[10] = mono(border.to_vec(), 3, 2);
    let urls = write_frames(&images, directory.path());

    // Twelve values reach at most 3.2 sigma from the median, so the low side is tightened to catch the dead pixel.
    let step = IntegrationStep {
        clipping: SigmaClipping {
            low_sigma: 2.0,
            high_sigma: 3.0,
            ..SigmaClipping::default()
        },
        ..absolute()
    };
    let (result, events) = integrate_with_events(&urls, &step);
    let result = result.expect("an image");

    assert_eq!(
        result
            .rejections
            .iter()
            .map(|r| r.frame.clone())
            .collect::<Vec<_>>(),
        urls
    );
    assert_eq!(
        result.rejections.iter().map(|r| r.high).collect::<Vec<_>>(),
        (0..12)
            .map(|index| usize::from(index == 5))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        result.rejections.iter().map(|r| r.low).collect::<Vec<_>>(),
        (0..12)
            .map(|index| usize::from(index == 8))
            .collect::<Vec<_>>()
    );
    let reported: Vec<(Vec<FrameRejection>, usize)> = events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Rejections {
                counts,
                samples_per_frame,
            } => Some((counts.clone(), *samples_per_frame)),
            _ => None,
        })
        .collect();
    assert_eq!(reported.len(), 1);
    assert_eq!(reported[0].0, result.rejections);
    assert_eq!(reported[0].1, 6);
}

#[test]
fn rejection_counts_of_an_rgb_stack_cover_every_channel() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    let planes: Vec<f32> = base
        .iter()
        .copied()
        .chain(base.iter().map(|value| value + 0.1))
        .chain(base.iter().map(|value| value + 0.2))
        .collect();
    let mut images = vec![rgb(planes.clone(), 3, 2); 12];
    let mut hit = planes;
    hit[6 + 2] += 5.0; // a trail in frame 3, green channel
    images[3] = rgb(hit, 3, 2);
    let urls = write_frames(&images, directory.path());

    let (result, events) = integrate_with_events(&urls, &absolute());
    let result = result.expect("an image");

    assert_eq!(
        result.rejections.iter().map(|r| r.high).collect::<Vec<_>>(),
        (0..12)
            .map(|index| usize::from(index == 3))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        result.rejections.iter().map(|r| r.low).collect::<Vec<_>>(),
        vec![0; 12]
    );
    let samples: Vec<usize> = events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Rejections {
                samples_per_frame, ..
            } => Some(*samples_per_frame),
            _ => None,
        })
        .collect();
    assert_eq!(samples, [18]); // 3 x 2 pixels x 3 channels
}

#[test]
fn a_pixel_without_data_in_any_frame_is_zero_and_not_rejected() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    let mut pixels = base;
    pixels[0] = f32::NAN;
    let urls = write_frames(&vec![mono(pixels.to_vec(), 3, 2); 4], directory.path());

    // With the default normalization: NaN must not leak into the statistics or the result.
    let step = IntegrationStep {
        makes_rejection_map: true,
        ..IntegrationStep::default()
    };
    let result = integrate(&urls, &step).expect("an image");

    assert_eq!(result.image.pixels()[0], 0.0);
    assert_eq!(
        result.rejection_map.expect("a rejection map").pixels()[0],
        0.0
    );
    for (value, expected) in result.image.pixels().iter().zip(base).skip(1) {
        assert_close(*value, expected, 1e-6);
    }
}

#[test]
fn an_empty_value_of_nan_leaves_pixels_without_data_as_nan() {
    let directory = TempDir::new();
    let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    let mut pixels = base;
    pixels[0] = f32::NAN;
    let urls = write_frames(&vec![mono(pixels.to_vec(), 3, 2); 4], directory.path());

    let step = IntegrationStep {
        empty_value: f32::NAN,
        ..IntegrationStep::default()
    };
    let result = integrate(&urls, &step).expect("an image");

    assert!(result.image.pixels()[0].is_nan());
    for (value, expected) in result.image.pixels().iter().zip(base).skip(1) {
        assert_close(*value, expected, 1e-6);
    }
    // Without the option the pixel is 0, and there is no coverage.
    let plain = integrate(&urls, &IntegrationStep::default()).expect("an image");
    assert_eq!(plain.image.pixels()[0], 0.0);
    assert!(plain.coverage.is_none());
}

#[test]
fn coverage_is_the_share_of_frames_that_had_data_at_each_pixel() {
    let directory = TempDir::new();
    // Four 3x2 RGB frames. Pixel 0 has no data anywhere, pixel 1 in one frame, pixel 2 in two, the rest in all.
    let gaps: [&[usize]; 4] = [&[0], &[0, 1, 2], &[0, 1, 2], &[0, 1]];
    let images: Vec<ImageBuffer> = gaps
        .iter()
        .map(|missing| {
            let mut pixels = vec![0.4_f32; 3 * 6];
            for channel in 0..3 {
                for index in *missing {
                    pixels[channel * 6 + index] = f32::NAN;
                }
            }
            rgb(pixels, 3, 2)
        })
        .collect();
    let urls = write_frames(&images, directory.path());

    let step = IntegrationStep {
        empty_value: f32::NAN,
        makes_coverage: true,
        ..absolute()
    };
    let result = integrate(&urls, &step).expect("an image");

    let coverage = result.coverage.expect("a coverage image");
    assert_eq!(
        (
            coverage.channel_count(),
            coverage.width(),
            coverage.height()
        ),
        (1, 3, 2)
    );
    assert_eq!(coverage.pixels(), [0.0, 0.25, 0.5, 1.0, 1.0, 1.0]);
    assert!(result.image.pixels()[0].is_nan() && result.image.pixels()[6].is_nan());
    assert_close(result.image.pixels()[1], 0.4, 1e-6);
}

#[test]
fn a_constant_channel_keeps_its_scale_instead_of_dividing_by_zero() {
    let directory = TempDir::new();
    let spread = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    // Channel 1 is flat (MAD 0); frame i sits 0.05 * i above the first one.
    let images: Vec<ImageBuffer> = (0..4)
        .map(|index| {
            let offset = 0.05 * index as f32;
            let pixels: Vec<f32> = spread
                .iter()
                .map(|value| value + offset)
                .chain([0.3 + offset; 6])
                .chain(spread.iter().map(|value| value * 2.0 + offset))
                .collect();
            rgb(pixels, 3, 2)
        })
        .collect();
    let urls = write_frames(&images, directory.path());

    let result = integrate(&urls, &IntegrationStep::default()).expect("an image");

    let expected: Vec<f32> = spread
        .iter()
        .copied()
        .chain([0.3; 6])
        .chain(spread.iter().map(|value| value * 2.0))
        .collect();
    for (value, expected) in result.image.pixels().iter().zip(expected) {
        assert_close(*value, expected, 1e-5); // NaN would fail this too
    }
}

#[test]
fn a_flat_reference_channel_leaves_the_scale_of_the_other_frames_alone() {
    let directory = TempDir::new();
    let spread = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
    // The reference (first frame) is flat in channel 1; the others have a spread there, which must not be flattened to scale 0.
    let images: Vec<ImageBuffer> = (0..4)
        .map(|index| {
            let channel_one: Vec<f32> = if index == 0 {
                vec![0.3; 6]
            } else {
                spread.to_vec()
            };
            let pixels: Vec<f32> = spread
                .iter()
                .copied()
                .chain(channel_one)
                .chain(spread.iter().copied())
                .collect();
            rgb(pixels, 3, 2)
        })
        .collect();
    let urls = write_frames(&images, directory.path());

    let result = integrate(&urls, &IntegrationStep::default()).expect("an image");

    let channel_one = &result.image.pixels()[6..12];
    let (low, high) = channel_one
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), value| {
            (low.min(*value), high.max(*value))
        });
    assert!(high - low > 0.1, "{channel_one:?}");
}

#[test]
fn an_incomplete_last_block_gives_the_same_result_as_one_block() {
    let directory = TempDir::new();
    let (width, height, frame_count) = (3, 5, 12);
    let base: Vec<f32> = (0..width * height)
        .map(|index| 0.1 + 0.03 * index as f32)
        .collect();
    let mut images = vec![mono(base.clone(), width, height); frame_count];
    images[1] = mono(
        base.iter().map(|value| value * 0.5 + 0.2).collect(),
        width,
        height,
    );
    let mut hit = base;
    hit[width * 4 + 1] += 5.0; // in the last, incomplete block
    images[2] = mono(hit, width, height);
    let urls = write_frames(&images, directory.path());

    let whole = integrate(
        &urls,
        &IntegrationStep {
            makes_rejection_map: true,
            memory_budget: usize::MAX,
            ..IntegrationStep::default()
        },
    )
    .expect("an image");
    // Two rows of every frame fit exactly: blocks of 2, 2 and 1 rows.
    let two_rows = frame_count * width * size_of::<f32>() * 2;
    let step = IntegrationStep {
        makes_rejection_map: true,
        memory_budget: two_rows,
        minimum_blocks: 1,
        ..IntegrationStep::default()
    };
    let (blocked, events) = integrate_with_events(&urls, &step);
    let blocked = blocked.expect("an image");

    assert_eq!(blocked.image.pixels(), whole.image.pixels());
    let blocked_map = blocked.rejection_map.expect("a rejection map");
    assert_eq!(
        blocked_map.pixels(),
        whole.rejection_map.expect("a rejection map").pixels()
    );
    assert!(blocked_map.pixels()[width * 4 + 1] > 0.0);
    assert!(progress(&events, &IntegrationStep::default().name()).contains(&(3, 3)));
}

/// The integration is cut into `minimum_blocks` (24 by default) blocks of rows, with a generous memory budget:
///   rows per block = min(height, budget rows, ceil(height / 24)),  blocks = ceil(height / rows per block)
/// height 48 -> ceil(48 / 24) = 2 rows per block -> 48 / 2 = 24 blocks
/// height 10 -> ceil(10 / 24) = 1 row per block  -> 10 blocks (as many as there are rows)
/// height 1  -> ceil(1 / 24)  = 1 row per block  -> 1 block
#[test]
fn cuts_the_integration_into_at_least_the_minimum_number_of_blocks_but_never_more_than_rows() {
    for (height, expected_blocks) in [(48, 24), (10, 10), (1, 1)] {
        let directory = TempDir::new();
        let (width, frame_count) = (3, 4);
        // Every frame is the same ramp plus its own offset, so the mean differs per pixel and per frame.
        let images: Vec<ImageBuffer> = (0..frame_count)
            .map(|frame| {
                mono(
                    (0..width * height)
                        .map(|index| 0.1 + 0.01 * index as f32 + 0.02 * frame as f32)
                        .collect(),
                    width,
                    height,
                )
            })
            .collect();
        let urls = write_frames(&images, directory.path());

        let step = IntegrationStep {
            memory_budget: usize::MAX,
            ..absolute()
        };
        let (blocked, events) = integrate_with_events(&urls, &step);
        let blocked = blocked.expect("an image");
        let whole = integrate(
            &urls,
            &IntegrationStep {
                minimum_blocks: 1,
                ..step.clone()
            },
        )
        .expect("an image");

        // One report before the first block and one after each block, all of them against the same total.
        let reports = progress(&events, &step.name());
        assert_eq!(
            reports.iter().map(|report| report.1).collect::<Vec<_>>(),
            vec![expected_blocks; expected_blocks + 1],
            "height {height}"
        );
        assert_eq!(
            reports.iter().map(|report| report.0).collect::<Vec<_>>(),
            (0..=expected_blocks).collect::<Vec<_>>()
        );
        assert_eq!(blocked.image.pixels(), whole.image.pixels());
        assert_eq!(blocked.image.pixels().len(), width * height);
    }
}

#[test]
fn a_truncated_frame_is_skipped_before_integrating() {
    for normalizes in [true, false] {
        let directory = TempDir::new();
        let base = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6];
        let images: Vec<ImageBuffer> = [0.0_f32, 0.1, 0.2]
            .iter()
            .map(|level| mono(base.iter().map(|value| value + level).collect(), 3, 2))
            .collect();
        let good = write_frames(&images, directory.path());
        // A valid header over a data section that stops after two pixels: the header says nothing, reading the rows fails.
        let truncated = directory.path().join("truncated.fits");
        let bytes = std::fs::read(&good[0]).expect("a frame");
        std::fs::write(&truncated, &bytes[..2880 + 8]).expect("a truncated frame");

        let step = IntegrationStep {
            normalizes,
            ..IntegrationStep::default()
        };
        let (result, events) = integrate_with_events(
            &[
                good[0].clone(),
                truncated.clone(),
                good[1].clone(),
                good[2].clone(),
            ],
            &step,
        );

        let image = result.expect("an image").image;
        // Without normalization the mean of the three good frames; normalized they all match the first one.
        let offset = if normalizes { 0.0 } else { 0.1 };
        for (value, expected) in image.pixels().iter().zip(base) {
            assert_close(*value, expected + offset, 1e-5);
        }
        assert_eq!(ncombine(&image), Some("3"));
        assert_eq!(
            skipped_frames(&events),
            vec![truncated],
            "normalizes {normalizes}"
        );
    }
}

#[test]
fn fails_with_no_frames_when_every_frame_is_truncated_without_normalization() {
    let directory = TempDir::new();
    let full = write_frames(
        &[ImageBuffer::filled(2, 2, 1, 0.5).expect("an image")],
        directory.path(),
    )
    .remove(0);
    let truncated = directory.path().join("truncated.fits");
    let bytes = std::fs::read(&full).expect("a frame");
    std::fs::write(&truncated, &bytes[..2880]).expect("a truncated frame");

    let result = integrate(&[truncated], &absolute());

    assert_eq!(result.err(), Some(StackingError::NoFrames));
}

#[test]
fn fails_with_no_frames_without_any_usable_frame() {
    let directory = TempDir::new();
    let garbage = directory.path().join("garbage.fits");
    std::fs::write(&garbage, b"this is not a FITS file").expect("a file");
    // A readable header over a missing data section: passes the size check, but is dropped by the data section check.
    let full = write_frames(
        &[ImageBuffer::filled(2, 2, 1, 0.5).expect("an image")],
        directory.path(),
    )
    .remove(0);
    let truncated = directory.path().join("truncated.fits");
    let bytes = std::fs::read(&full).expect("a frame");
    std::fs::write(&truncated, &bytes[..2880]).expect("a truncated frame");

    assert_eq!(
        integrate(&[], &IntegrationStep::default()).err(),
        Some(StackingError::NoFrames)
    );

    let (result, events) =
        integrate_with_events(std::slice::from_ref(&garbage), &IntegrationStep::default());
    assert_eq!(result.err(), Some(StackingError::NoFrames));
    assert!(skipped_frames(&events).contains(&garbage));

    assert_eq!(
        integrate(&[truncated], &IntegrationStep::default()).err(),
        Some(StackingError::NoFrames)
    );
}

// --- Rust additions: cancellation, memory, defaults ---

#[test]
fn a_cancel_takes_effect_within_one_block() {
    let directory = TempDir::new();
    let images: Vec<ImageBuffer> = (0..4)
        .map(|frame| mono(vec![0.1 + 0.01 * frame as f32; 3 * 48], 3, 48))
        .collect();
    let urls = write_frames(&images, directory.path());
    let flag = CancellationFlag::new();
    let canceller = flag.clone();
    let step = IntegrationStep {
        memory_budget: usize::MAX,
        ..absolute()
    };

    // 48 rows in 24 blocks; the flag is raised when the first block reports: no further block may report.
    let (result, events) = integrate_cancellable(&urls, &step, flag, move |event| {
        if matches!(event, StackingEvent::Progress { completed: 1, .. }) {
            canceller.cancel();
        }
    });

    assert_eq!(result.err(), Some(StackingError::Cancelled));
    let reports = progress(&events, &step.name());
    assert_eq!(reports, [(0, 24), (1, 24)]);
}

#[test]
fn a_run_that_is_cancelled_beforehand_does_nothing() {
    let directory = TempDir::new();
    let urls = write_frames(
        &[mono(vec![0.1; 6], 3, 2), mono(vec![0.2; 6], 3, 2)],
        directory.path(),
    );
    let flag = CancellationFlag::new();
    flag.cancel();

    let (result, events) = integrate_cancellable(&urls, &IntegrationStep::default(), flag, |_| {});

    assert_eq!(result.err(), Some(StackingError::Cancelled));
    assert!(events.is_empty());
}

#[test]
fn a_cancel_during_the_normalization_pass_ends_the_run() {
    let directory = TempDir::new();
    let images: Vec<ImageBuffer> = (0..30)
        .map(|frame| {
            mono(
                (0..3 * 48)
                    .map(|index| 0.1 + 0.001 * (index % 7) as f32 + 0.0001 * frame as f32)
                    .collect(),
                3,
                48,
            )
        })
        .collect();
    let urls = write_frames(&images, directory.path());
    let flag = CancellationFlag::new();
    // The first thing a run reports is the skip of an unreadable frame: that report raises the flag, so the run is cancelled
    // before the normalization statistics are taken.
    let garbage = directory.path().join("garbage.fits");
    std::fs::write(&garbage, b"nothing").expect("a file");
    let mut with_garbage = urls.clone();
    with_garbage.insert(1, garbage);
    let canceller = flag.clone();

    let (result, events) = integrate_cancellable(
        &with_garbage,
        &IntegrationStep::default(),
        flag,
        move |event| {
            if matches!(event, StackingEvent::Skipped { .. }) {
                canceller.cancel();
            }
        },
    );

    // The skip is reported after the header pass; the next check (before the statistics are taken) ends the run.
    assert_eq!(result.err(), Some(StackingError::Cancelled));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, StackingEvent::Normalization(_)))
    );
}

#[test]
fn the_blocks_stay_within_the_memory_budget() {
    let directory = TempDir::new();
    let (width, height, frame_count) = (64, 200, 10);
    let images: Vec<ImageBuffer> = (0..frame_count)
        .map(|frame| {
            mono(
                (0..width * height)
                    .map(|index| 0.1 + 0.0001 * (index % 97) as f32 + 0.001 * frame as f32)
                    .collect(),
                width,
                height,
            )
        })
        .collect();
    let urls = write_frames(&images, directory.path());

    // Room for 20 rows of every frame: 200 rows make 10 blocks, however many frames there are.
    let budget = frame_count * width * size_of::<f32>() * 20;
    let step = IntegrationStep {
        memory_budget: budget,
        minimum_blocks: 1,
        ..absolute()
    };
    let (result, events) = integrate_with_events(&urls, &step);
    let blocked = result.expect("an image");
    let reports = progress(&events, &step.name());
    assert_eq!(reports.last(), Some(&(10, 10)));
    // A block holds one slice of every frame: its size is what the budget allows, not the size of the frames.
    let block_bytes = frame_count * width * size_of::<f32>() * (height / 10);
    assert!(block_bytes <= budget);

    let whole = integrate(
        &urls,
        &IntegrationStep {
            memory_budget: usize::MAX,
            ..step
        },
    )
    .expect("an image");
    assert_eq!(blocked.image.pixels(), whole.image.pixels());
}

#[test]
fn the_default_memory_budget_is_an_eighth_of_the_physical_memory() {
    let budget = IntegrationStep::default_memory_budget();
    // Any machine that builds this has more than 64 MB and less than 16 TB of memory.
    assert!((8 << 20..2 << 40).contains(&budget), "{budget}");
    assert_eq!(IntegrationStep::default().memory_budget, budget);
    assert_eq!(IntegrationStep::default().minimum_blocks, 24);
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .expect("sysctl");
        let memory: usize = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .expect("a byte count");
        assert_eq!(budget, memory / 8);
    }
}

#[test]
fn the_step_names_itself_like_swift() {
    let step = IntegrationStep {
        set: Some("Ha".to_string()),
        ..IntegrationStep::default()
    };
    assert_eq!(IntegrationStep::default().id(), "integrate");
    assert_eq!(IntegrationStep::default().name(), "Integrate");
    assert_eq!(step.id(), "integrate-Ha");
    assert_eq!(step.name(), "Integrate Ha");
}
