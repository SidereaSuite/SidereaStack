//! Swift: `DebayerStepTests` (`DebayerTests.swift`), plus the naming rules of the step.

mod step_a_support;

use std::path::Path;

use stack_core::{BayerPattern, ImageBuffer};
use stack_io::{FitsReader, ImageReader};
use stack_stacking::debayer_step::DebayerStep;
use stack_stacking::error::StackingError;
use stack_stacking::step::{StackingStep, StepVariant};
use step_a_support::{Events, TempDir, perform_portable};

const RGB: [f32; 3] = [0.8, 0.5, 0.2];

/// A 4x4 float FITS file as a capture program writes it: BAYERPAT 'RGGB' describes the first row in *file* order, and the file
/// starts with the bottom row of the picture.
fn write_bayer_fits(path: &Path, bayer_pattern: Option<&str>) {
    let mut cards = vec![
        "SIMPLE  = T".to_string(),
        "BITPIX  = -32".to_string(),
        "NAXIS   = 2".to_string(),
        "NAXIS1  = 4".to_string(),
        "NAXIS2  = 4".to_string(),
    ];
    if let Some(pattern) = bayer_pattern {
        cards.push(format!("BAYERPAT= '{pattern}'"));
    }
    cards.push("END".to_string());
    let mut bytes: Vec<u8> = cards
        .iter()
        .flat_map(|card| format!("{card:<80}").into_bytes())
        .collect();
    bytes.resize(bytes.len().next_multiple_of(2880), b' ');
    // File row 0 is RGRG..., row 1 GBGB..., and so on.
    for file_row in 0..4 {
        for column in 0..4 {
            let value = match (file_row % 2, column % 2) {
                (0, 0) => RGB[0],
                (0, _) | (_, 0) => RGB[1],
                _ => RGB[2],
            };
            bytes.extend(value.to_bits().to_be_bytes());
        }
    }
    bytes.resize(bytes.len().next_multiple_of(2880), 0);
    std::fs::write(path, bytes).expect("a FITS file");
}

fn read(path: &Path) -> ImageBuffer {
    FitsReader.read(path).expect("a readable file")
}

fn assert_channels_are_rgb(image: &ImageBuffer) {
    for (channel, expected) in RGB.iter().enumerate() {
        for value in &image.pixels()[image.channel_range(channel)] {
            assert!(
                (value - expected).abs() < 1e-6,
                "channel {channel}: {value}"
            );
        }
    }
}

#[test]
fn uses_the_pattern_of_the_file_in_buffer_orientation() {
    let directory = TempDir::new();
    let path = directory.join("light.fits");
    write_bayer_fits(&path, Some("RGGB"));

    // The reader flips the rows (4 is even), so the buffer starts with a G B row: the pattern becomes GBRG.
    let image = read(&path);
    let pattern = image.metadata.bayer_pattern.expect("a pattern");
    assert_eq!(pattern, BayerPattern::Gbrg);

    assert_channels_are_rgb(&image.debayered(pattern).expect("an RGB image"));

    // The same through the step: the pattern comes from the file, the output carries none.
    let outputs = perform_portable(directory.path(), |context| {
        Ok(DebayerStep::default()
            .run(std::slice::from_ref(&path), context)?
            .iter()
            .map(|file| read(file))
            .collect::<Vec<_>>())
    })
    .expect("a run");
    let output = outputs.first().expect("an output");
    assert_eq!(output.channel_count(), 3);
    assert_eq!(output.metadata.bayer_pattern, None);
    assert_channels_are_rgb(output);
}

#[test]
fn skips_frames_without_any_pattern_unless_overridden() {
    let directory = TempDir::new();
    let path = directory.join("light.fits");
    write_bayer_fits(&path, None);
    let events = Events::default();

    let skipped = step_a_support::perform(
        directory.path(),
        stack_io::ImageFormatRegistry::portable(),
        &events,
        |context| DebayerStep::default().run(std::slice::from_ref(&path), context),
    )
    .expect("a run");
    assert!(skipped.is_empty());
    let reported = events.skipped();
    assert_eq!(reported.len(), 1);
    assert_eq!(reported[0].0, path);
    assert_eq!(
        reported[0].1,
        StackingError::NoBayerPattern.english_description()
    );

    let overridden = perform_portable(directory.path(), |context| {
        DebayerStep {
            pattern_override: Some(BayerPattern::Gbrg),
            ..DebayerStep::default()
        }
        .run(std::slice::from_ref(&path), context)
        .map(|files| files.len())
    })
    .expect("a run");
    assert_eq!(overridden, 1);
}

#[test]
fn a_color_frame_is_skipped_instead_of_aborting_the_step() {
    let directory = TempDir::new();
    let color = directory.join("color.fits");
    step_a_support::write_fits(&step_a_support::filled(4, 4, 3, 0.5), &color);
    let events = Events::default();

    let outputs = step_a_support::perform(
        directory.path(),
        stack_io::ImageFormatRegistry::portable(),
        &events,
        |context| {
            DebayerStep {
                pattern_override: Some(BayerPattern::Rggb),
                ..DebayerStep::default()
            }
            .run(std::slice::from_ref(&color), context)
        },
    )
    .expect("a run");

    assert!(outputs.is_empty());
    assert_eq!(events.skipped().len(), 1);
}

#[test]
fn pattern_override_beats_the_file_header() {
    let directory = TempDir::new();
    let path = directory.join("light.fits");
    write_bayer_fits(&path, Some("RGGB")); // the header reads as GBRG in buffer orientation

    let image = read(&path);
    let outputs = perform_portable(directory.path(), |context| {
        Ok(DebayerStep {
            pattern_override: Some(BayerPattern::Rggb),
            ..DebayerStep::default()
        }
        .run(std::slice::from_ref(&path), context)?
        .iter()
        .map(|file| read(file))
        .collect::<Vec<_>>())
    })
    .expect("a run");
    let output = outputs.first().expect("an output");

    // The output follows the override, not the header ...
    let expected = image.debayered(BayerPattern::Rggb).expect("an RGB image");
    assert_eq!(output.pixels().len(), expected.pixels().len());
    for (actual, wanted) in output.pixels().iter().zip(expected.pixels()) {
        assert!((actual - wanted).abs() < 1e-6);
    }
    // ... which shows in the first red sample: it sits on a green site of the real mosaic.
    assert!((output.pixels()[0] - RGB[1]).abs() < 1e-6);
}

#[test]
fn id_and_name_carry_the_set_and_the_variant() {
    assert_eq!(DebayerStep::default().id(), "debayer");
    assert_eq!(DebayerStep::default().name(), "Debayer");
    let step = DebayerStep {
        set: Some("Ha".to_string()),
        variant: Some(StepVariant {
            tag: "v1a2b3c4d".to_string(),
            title: "Without darks".to_string(),
        }),
        ..DebayerStep::default()
    };
    assert_eq!(step.id(), "debayer-Ha-v1a2b3c4d");
    assert_eq!(step.name(), "Debayer Ha \u{b7} Without darks");
    assert_ne!(
        step.cache_key(),
        DebayerStep {
            pattern_override: Some(BayerPattern::Rggb),
            ..step.clone()
        }
        .cache_key()
    );
}
