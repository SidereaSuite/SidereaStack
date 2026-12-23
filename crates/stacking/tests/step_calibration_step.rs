//! Swift: `CalibrationStepTests` and `CalibrationStepRunTests` (`CalibrationTests.swift`), plus the naming and cache rules of the step.

mod step_a_support;

use std::path::{Path, PathBuf};

use stack_core::{BayerPattern, ImageBuffer, ImageMetadata};
use stack_io::{FitsReader, ImageReader};
use stack_stacking::calibration_math::MINIMUM_FLAT_VALUE;
use stack_stacking::calibration_step::CalibrationStep;
use stack_stacking::error::StackingError;
use stack_stacking::step::{DisplayOnly, StackingStep, StepVariant};
use step_a_support::{TempDir, filled, image, perform_portable, with, write_fits, write_frames};

const SIZE: usize = 4;

fn frame(pixels: Vec<f32>, metadata: ImageMetadata) -> ImageBuffer {
    with(image(SIZE, SIZE, 1, pixels), metadata)
}

fn plain(pixels: Vec<f32>) -> ImageBuffer {
    frame(pixels, ImageMetadata::default())
}

fn constant(value: f32) -> ImageBuffer {
    plain(vec![value; 16])
}

fn light_pixels() -> Vec<f32> {
    (0..16).map(|index| 0.5 + 0.01 * index as f32).collect()
}

fn bias_subtracted(exposure: Option<f64>) -> ImageMetadata {
    let mut metadata = ImageMetadata {
        exposure_time: exposure,
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("BIASSUB".to_string(), "T".to_string());
    metadata
}

fn exposure(seconds: f64) -> ImageMetadata {
    ImageMetadata {
        exposure_time: Some(seconds),
        ..ImageMetadata::default()
    }
}

fn calibrate(
    light: &ImageBuffer,
    bias: Option<&ImageBuffer>,
    dark: Option<&ImageBuffer>,
    flat: Option<&ImageBuffer>,
) -> Result<ImageBuffer, StackingError> {
    CalibrationStep::calibrate(light, bias, dark, flat, false, 5.0)
}

fn close(value: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (value - expected).abs() < tolerance,
        "{what}: {value} vs {expected}"
    );
}

#[test]
fn recovers_the_sky_from_bias_scalable_dark_and_flat() {
    let (sky, bias_level) = (0.3_f32, 0.1_f32);
    let dark_signal: Vec<f32> = (0..16).map(|index| 0.001 * index as f32).collect(); // per 60 s
    let mut flat_values = vec![1.0_f32; 16];
    flat_values[0] = 0.5; // dim corner
    flat_values[15] = 0.01; // below the threshold: must stay undivided
    // The light was exposed twice as long as the dark: twice the dark signal.
    let light = frame(
        (0..16)
            .map(|index| sky * flat_values[index] + bias_level + 2.0 * dark_signal[index])
            .collect(),
        exposure(120.0),
    );
    let dark = frame(dark_signal, bias_subtracted(Some(60.0)));

    let result = CalibrationStep::calibrate(
        &light,
        Some(&constant(bias_level)),
        Some(&dark),
        Some(&plain(flat_values)),
        false,
        5.0,
    )
    .expect("a calibrated light");

    for index in 1..15 {
        close(result.pixels()[index], sky, 1e-5, &format!("pixel {index}"));
    }
    close(result.pixels()[0], sky, 1e-5, "dim corner");
    close(result.pixels()[15], sky * 0.01, 1e-5, "dead pixel");
    assert_eq!(result.metadata.exposure_time, Some(120.0));
}

#[test]
fn does_not_subtract_the_bias_twice_when_the_dark_contains_it() {
    let (sky, bias_level, dark_signal) = (0.3_f32, 0.1_f32, 0.02_f32);
    let light = constant(sky + bias_level + dark_signal);
    let dark = constant(bias_level + dark_signal);

    let result =
        calibrate(&light, Some(&constant(bias_level)), Some(&dark), None).expect("a result");

    for value in result.pixels() {
        close(*value, sky, 1e-5, "pixel");
    }
}

// MARK: Missing masters

#[test]
fn subtracts_only_the_bias_when_it_is_the_only_master() {
    let result =
        calibrate(&plain(light_pixels()), Some(&constant(0.1)), None, None).expect("a result");
    for (index, light) in light_pixels().iter().enumerate() {
        close(
            result.pixels()[index],
            light - 0.1,
            1e-6,
            &format!("pixel {index}"),
        );
    }
}

#[test]
fn subtracts_only_the_dark_when_it_is_the_only_master_and_not_bias_subtracted() {
    // No BIASSUB: the dark is subtracted as is, unscaled, even though the exposure times differ.
    let light = frame(light_pixels(), exposure(120.0));
    let dark = frame(vec![0.2; 16], exposure(60.0));

    let result = calibrate(&light, None, Some(&dark), None).expect("a result");

    for (index, value) in light_pixels().iter().enumerate() {
        close(
            result.pixels()[index],
            value - 0.2,
            1e-6,
            &format!("pixel {index}"),
        );
    }
}

#[test]
fn divides_by_the_flat_when_it_is_the_only_master() {
    let flat = plain(
        (0..16)
            .map(|index| if index % 2 == 0 { 0.5 } else { 1.0 })
            .collect(),
    );

    let result = calibrate(&plain(light_pixels()), None, None, Some(&flat)).expect("a result");

    for (index, value) in light_pixels().iter().enumerate() {
        let divisor = if index % 2 == 0 { 0.5 } else { 1.0 };
        close(
            result.pixels()[index],
            value / divisor,
            1e-6,
            &format!("pixel {index}"),
        );
    }
}

#[test]
fn returns_the_light_unchanged_without_any_master() {
    let light = frame(
        light_pixels(),
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            exposure_time: Some(90.0),
            ..ImageMetadata::default()
        },
    );

    let result = calibrate(&light, None, None, None).expect("a result");

    assert_eq!(result, light);
}

#[test]
fn scales_a_bias_subtracted_dark_without_a_bias() {
    let light = frame(light_pixels(), exposure(120.0));
    let dark = frame(vec![0.02; 16], bias_subtracted(Some(60.0)));

    let result = calibrate(&light, None, Some(&dark), None).expect("a result");

    for (index, value) in light_pixels().iter().enumerate() {
        close(
            result.pixels()[index],
            value - 0.04,
            1e-6,
            &format!("pixel {index}"),
        );
    }
}

// MARK: Dark scaling and flat threshold

#[test]
fn uses_factor_one_for_a_bias_subtracted_dark_when_an_exposure_time_is_unknown() {
    let cases = [
        (exposure(120.0), bias_subtracted(None)), // dark unknown
        (ImageMetadata::default(), bias_subtracted(Some(60.0))), // light unknown
    ];
    for (light_metadata, dark_metadata) in cases {
        let result = calibrate(
            &frame(light_pixels(), light_metadata),
            None,
            Some(&frame(vec![0.02; 16], dark_metadata)),
            None,
        )
        .expect("a result");
        for (index, value) in light_pixels().iter().enumerate() {
            close(
                result.pixels()[index],
                value - 0.02,
                1e-6,
                &format!("pixel {index}"),
            );
        }
    }
}

#[test]
fn uses_factor_one_for_a_bias_subtracted_dark_with_zero_exposure() {
    let light = frame(light_pixels(), exposure(120.0));
    let dark = frame(vec![0.02; 16], bias_subtracted(Some(0.0)));

    let result = calibrate(&light, None, Some(&dark), None).expect("a result");

    for (index, value) in light_pixels().iter().enumerate() {
        close(
            result.pixels()[index],
            value - 0.02,
            1e-6,
            &format!("pixel {index}"),
        );
    }
}

#[test]
fn does_not_divide_by_a_flat_value_exactly_at_the_threshold() {
    // The threshold is exclusive: only flat values strictly above the minimum are divided by.
    let mut flat_values = vec![0.5_f32; 16];
    flat_values[0] = MINIMUM_FLAT_VALUE;
    flat_values[1] = MINIMUM_FLAT_VALUE.next_up();

    let result = calibrate(
        &plain(light_pixels()),
        None,
        None,
        Some(&plain(flat_values)),
    )
    .expect("a result");

    assert_eq!(result.pixels()[0], light_pixels()[0]);
    assert_eq!(
        result.pixels()[1],
        light_pixels()[1] / MINIMUM_FLAT_VALUE.next_up()
    );
}

#[test]
fn leaves_pixels_with_a_nan_flat_value_untouched() {
    let mut flat_values = vec![0.5_f32; 16];
    flat_values[5] = f32::NAN;

    let result = calibrate(
        &plain(light_pixels()),
        None,
        None,
        Some(&plain(flat_values)),
    )
    .expect("a result");

    assert_eq!(result.pixels()[5], light_pixels()[5]);
    close(result.pixels()[6], light_pixels()[6] / 0.5, 1e-6, "pixel 6");
}

// MARK: Frame mismatch

#[test]
fn throws_when_a_master_differs_in_size_or_channel_count() {
    let rgb_light = filled(SIZE, SIZE, 3, 0.5);
    let mismatches = [
        (plain(light_pixels()), filled(SIZE + 1, SIZE, 1, 0.5)),
        (plain(light_pixels()), filled(SIZE, SIZE + 1, 1, 0.5)),
        (rgb_light, constant(0.5)),
    ];
    for slot in 0..3 {
        for (light, master) in &mismatches {
            let result = CalibrationStep::calibrate(
                light,
                (slot == 0).then_some(master),
                (slot == 1).then_some(master),
                (slot == 2).then_some(master),
                false,
                5.0,
            );
            assert_eq!(
                result.err(),
                Some(StackingError::CalibrationFrameMismatch),
                "slot {slot}"
            );
        }
    }
}

// MARK: Run

#[test]
fn writes_calibrated_lights_into_the_working_directory_and_keeps_their_metadata() {
    let input = TempDir::new();
    let parent = TempDir::new();
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Grbg),
        exposure_time: Some(120.0),
        ..ImageMetadata::default()
    };
    let light_pixels: Vec<Vec<f32>> = vec![
        (0..16).map(|index| 0.5 + 0.01 * index as f32).collect(),
        (0..16).map(|index| 0.6 - 0.01 * index as f32).collect(),
    ];
    let lights = write_frames(
        &light_pixels
            .iter()
            .map(|pixels| frame(pixels.clone(), metadata.clone()))
            .collect::<Vec<_>>(),
        input.path(),
    );
    let (bias, dark, flat) = (
        input.join("bias.fits"),
        input.join("dark.fits"),
        input.join("flat.fits"),
    );
    write_fits(&constant(0.1), &bias);
    write_fits(&frame(vec![0.01; 16], bias_subtracted(Some(60.0))), &dark);
    write_fits(
        &plain(
            (0..16)
                .map(|index| if index == 0 { 0.5 } else { 1.0 })
                .collect(),
        ),
        &flat,
    );
    let step = CalibrationStep {
        master_bias: Some(bias),
        master_dark: Some(dark),
        master_flat: Some(flat),
        corrects_cosmetics: false,
        ..CalibrationStep::default()
    };

    perform_portable(parent.path(), |context| {
        let outputs = step.run(&lights, context)?;

        assert_eq!(outputs.len(), 2);
        for (output, source) in outputs.iter().zip(&light_pixels) {
            assert_eq!(
                output
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(|name| name.to_str()),
                Some("calibrate")
            );
            assert_eq!(
                output.parent().and_then(Path::parent),
                Some(context.working_directory.as_path())
            );
            let result = FitsReader.read(output).expect("a calibrated frame");
            assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Grbg));
            assert_eq!(result.metadata.exposure_time, Some(120.0));
            for (index, light) in source.iter().enumerate() {
                // Dark signal 0.01 per 60 s, exposed 120 s: 0.02 after the bias.
                let expected = (light - 0.1 - 0.02) / if index == 0 { 0.5 } else { 1.0 };
                close(
                    result.pixels()[index],
                    expected,
                    1e-5,
                    &format!("pixel {index}"),
                );
            }
        }
        Ok(())
    })
    .expect("a run");
}

#[test]
fn the_step_corrects_hot_pixels_only_when_asked_to() {
    let input = TempDir::new();
    let parent = TempDir::new();
    // A quiet mono light with one hot pixel; no masters, so the cosmetic correction is the only change.
    let mut pixels: Vec<f32> = (0..64)
        .map(|index| 0.3 + 0.01 * ((index % 8 * 7 + index / 8 * 13) as f32).sin())
        .collect();
    let clean = pixels.clone();
    pixels[3 * 8 + 3] = 1.0;
    let lights = write_frames(&[image(8, 8, 1, pixels)], input.path());

    let run = |corrects_cosmetics: bool, cosmetic_sigma: f32| -> ImageBuffer {
        let step = CalibrationStep {
            corrects_cosmetics,
            cosmetic_sigma,
            ..CalibrationStep::default()
        };
        perform_portable(parent.path(), |context| {
            let outputs = step.run(&lights, context)?;
            Ok(FitsReader.read(&outputs[0])?)
        })
        .expect("a calibrated light")
    };

    let corrected = run(true, 5.0);
    close(
        corrected.pixels()[3 * 8 + 3],
        clean[3 * 8 + 3],
        0.02,
        "hot pixel",
    );
    assert_eq!(run(false, 5.0).pixels()[3 * 8 + 3], 1.0);
    // A sigma no pixel can reach leaves the hot pixel alone, so the setting arrives in the correction.
    assert_eq!(run(true, 1e9).pixels()[3 * 8 + 3], 1.0);
}

#[test]
fn a_new_step_corrects_cosmetics_at_five_sigma() {
    let step = CalibrationStep::default();
    assert!(step.corrects_cosmetics);
    assert_eq!(step.cosmetic_sigma, 5.0);
}

#[test]
fn a_light_that_differs_from_a_master_is_skipped_instead_of_aborting_the_step() {
    let input = TempDir::new();
    let parent = TempDir::new();
    let lights = write_frames(
        &[
            filled(SIZE, SIZE, 1, 0.5),
            filled(2, 2, 1, 0.5),
            filled(SIZE, SIZE, 1, 0.6),
        ],
        input.path(),
    );
    let bias = input.join("bias.fits");
    write_fits(&constant(0.1), &bias);
    let step = CalibrationStep {
        master_bias: Some(bias),
        corrects_cosmetics: false,
        ..CalibrationStep::default()
    };
    let events = step_a_support::Events::default();

    let outputs = step_a_support::perform(
        parent.path(),
        stack_io::ImageFormatRegistry::portable(),
        &events,
        |context| step.run(&lights, context),
    )
    .expect("a run");

    let names: Vec<_> = outputs
        .iter()
        .map(|output| {
            output
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, ["00000-frame0.fits", "00002-frame2.fits"]);
    let skipped = events.skipped();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].0, lights[1]);
    assert_eq!(
        skipped[0].1,
        StackingError::CalibrationFrameMismatch.english_description()
    );
}

#[test]
fn a_master_that_cannot_be_read_ends_the_step() {
    let input = TempDir::new();
    let parent = TempDir::new();
    let lights = write_frames(&[constant(0.5)], input.path());
    let step = CalibrationStep {
        master_bias: Some(input.join("missing.fits")),
        ..CalibrationStep::default()
    };

    let result = perform_portable(parent.path(), |context| step.run(&lights, context));

    assert!(matches!(result, Err(StackingError::File(_))), "{result:?}");
}

// MARK: Log, name and cache

fn named_step() -> CalibrationStep {
    CalibrationStep {
        master_bias: Some(PathBuf::from("/m/master-bias.fits")),
        master_flat: Some(PathBuf::from("/m/Flat CL.fits")),
        set: Some("CL".to_string()),
        ..CalibrationStep::default()
    }
}

#[test]
fn the_log_details_name_the_masters_the_step_applies() {
    let step = named_step();
    let lines = step.log_details();

    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert!(line.contains(&step.name()));
    assert!(line.contains("master-bias.fits"));
    assert!(line.contains("Flat CL.fits"));
    assert!(!line.contains("master-dark"));
    assert_eq!(CalibrationStep::default().log_details().len(), 1);
}

/// The run log is fixed English text (like the rest of the file), whatever language the app runs in.
#[test]
fn the_log_details_are_fixed_english_text() {
    let step = named_step();
    assert_eq!(
        step.log_details(),
        [format!(
            "{}: bias master-bias.fits, dark none, flat Flat CL.fits",
            step.name()
        )]
    );
    assert_eq!(
        CalibrationStep::default().log_details(),
        ["Calibrate Lights: bias none, dark none, flat none"]
    );
}

#[test]
fn id_and_name_carry_the_set_the_session_and_the_variant() {
    assert_eq!(CalibrationStep::default().id(), "calibrate");
    assert_eq!(CalibrationStep::default().name(), "Calibrate Lights");
    let step = CalibrationStep {
        set: Some("CL, 180 s".to_string()),
        session: Some("night-2026-04-20".to_string()),
        session_title: DisplayOnly(Some("20 Apr 2026".to_string())),
        variant: Some(StepVariant {
            tag: "v1a2b3c4d".to_string(),
            title: "Without darks".to_string(),
        }),
        ..CalibrationStep::default()
    };
    assert_eq!(step.id(), "calibrate-CL,180s-night-2026-04-20-v1a2b3c4d");
    assert_eq!(
        step.name(),
        "Calibrate Lights CL, 180 s \u{b7} 20 Apr 2026 \u{b7} Without darks"
    );
}

#[test]
fn the_cache_inputs_are_the_three_masters_and_the_session_title_is_no_part_of_the_cache_key() {
    let step = CalibrationStep {
        master_bias: Some(PathBuf::from("/m/bias.fits")),
        master_dark: Some(PathBuf::from("/m/dark.fits")),
        master_flat: Some(PathBuf::from("/m/flat.fits")),
        ..CalibrationStep::default()
    };
    assert_eq!(
        step.cache_inputs(),
        [
            PathBuf::from("/m/bias.fits"),
            PathBuf::from("/m/dark.fits"),
            PathBuf::from("/m/flat.fits")
        ]
    );
    assert!(CalibrationStep::default().cache_inputs().is_empty());

    let mut renamed = step.clone();
    renamed.session_title = DisplayOnly(Some("Another title".to_string()));
    assert_eq!(renamed.cache_key(), step.cache_key());
    let mut stricter = step.clone();
    stricter.cosmetic_sigma = 3.0;
    assert_ne!(stricter.cache_key(), step.cache_key());
}
