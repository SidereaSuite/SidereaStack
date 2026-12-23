//! Swift: `MasterFrameStepTests` (`MasterFrameTests.swift`), the parts that run `MasterFrameStep` directly. Not ported here: the
//! tests that build masters through `StackingPipeline` (the pipeline agent).

mod step_a_support;

use std::path::{Path, PathBuf};

use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata, median};
use stack_io::{FitsReader, ImageFormatRegistry, ImageReader};
use stack_stacking::error::StackingError;
use stack_stacking::master_frame_step::{MasterFrameKind, MasterFrameStep};
use stack_stacking::step::{DisplayOnly, StackingContext, StackingStep, StepVariant};
use step_a_support::{
    Events, TempDir, filled, image, perform, perform_cached, perform_portable, with, write_fits,
    write_frames,
};

fn rggb(metadata: ImageMetadata) -> ImageMetadata {
    ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        ..metadata
    }
}

fn metadata(exposure: Option<f64>, frame_type: Option<FrameType>) -> ImageMetadata {
    rggb(ImageMetadata {
        exposure_time: exposure,
        frame_type,
        ..ImageMetadata::default()
    })
}

fn frame(pixels: Vec<f32>, metadata: ImageMetadata) -> ImageBuffer {
    with(image(4, 4, 1, pixels), metadata)
}

fn constant(value: f32, metadata: ImageMetadata) -> ImageBuffer {
    with(filled(4, 4, 1, value), metadata)
}

fn close(value: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (value - expected).abs() < tolerance,
        "{what}: {value} vs {expected}"
    );
}

fn median_of(values: &[f32]) -> f32 {
    let mut values = values.to_vec();
    median(&mut values).expect("values")
}

fn read(path: &Path) -> ImageBuffer {
    FitsReader.read(path).expect("a readable file")
}

/// Builds a master of `kind` from `frames` and reads it back with the events of the run; the working directory is deleted when the run
/// ends.
fn build_master(
    kind: MasterFrameKind,
    frames: &[PathBuf],
    directory: &Path,
) -> (ImageBuffer, Vec<stack_stacking::step::StackingEvent>) {
    let events = Events::default();
    let master = perform(
        directory,
        ImageFormatRegistry::portable(),
        &events,
        |context| {
            let file = MasterFrameStep::new(kind).run(frames, context)?;
            Ok(FitsReader.read(&file)?)
        },
    )
    .expect("a master");
    (master, events.all())
}

fn card<'a>(image: &'a ImageBuffer, key: &str) -> Option<&'a str> {
    image.metadata.header_cards.get(key).map(String::as_str)
}

#[test]
fn master_dark_holds_only_the_dark_signal_and_is_marked_as_master() {
    let directory = TempDir::new();
    let bias_level = 0.1_f32;
    let dark_metadata = metadata(Some(60.0), Some(FrameType::Dark));
    let signal: Vec<f32> = (0..16).map(|index| 0.01 * index as f32).collect();
    // Frames differ by small noise that averages out; the clipped mean is still exact for this symmetric set.
    let darks: Vec<ImageBuffer> = [-0.002_f32, 0.0, 0.002]
        .iter()
        .map(|noise| {
            frame(
                signal
                    .iter()
                    .map(|value| value + bias_level + noise)
                    .collect(),
                dark_metadata.clone(),
            )
        })
        .collect();
    let frames = write_frames(&darks, directory.path());
    let bias = directory.join("bias.fits");
    write_fits(&constant(bias_level, ImageMetadata::default()), &bias);

    let master_file = perform_portable(directory.path(), |context| {
        let file = MasterFrameStep::new(MasterFrameKind::Dark {
            bias: Some(bias.clone()),
        })
        .run(&frames, context)?;
        // The working directory is deleted after the run; keep the master.
        let kept = directory.join("kept.fits");
        std::fs::copy(&file, &kept).expect("a copy");
        Ok(kept)
    })
    .expect("a master");

    let master = read(&master_file);
    for (index, (value, expected)) in master.pixels().iter().zip(&signal).enumerate() {
        close(*value, *expected, 1e-5, &format!("pixel {index}"));
    }
    assert!(MasterFrameStep::is_master(&master.metadata));
    assert_eq!(card(&master, "BIASSUB"), Some("T"));
    assert!(MasterFrameStep::is_bias_subtracted(&master.metadata));
    assert_eq!(master.metadata.frame_type, Some(FrameType::Dark));
    assert_eq!(master.metadata.exposure_time, Some(60.0));
    assert_eq!(master.metadata.bayer_pattern, Some(BayerPattern::Rggb));
    assert!(!MasterFrameStep::is_master(&darks[0].metadata));
}

#[test]
fn every_kind_of_master_carries_the_earliest_capture_date_of_its_frames() {
    // In file order: no readable date, a later one, the earliest, and an earlier one that names a zone, which is no readable DATE-OBS
    // (see `CaptureTime::parse`). The master takes the text of the earliest readable one, not the first frame's, so it has the same
    // date the master name takes (`master_capture_date`).
    let earliest = "2026-04-20T22:00:00.000";
    let dates = [
        "not a date",
        "2026-04-20T22:10:00.000",
        earliest,
        "2026-04-19T23:00:00+02:00",
    ];
    for kind in [
        MasterFrameKind::Bias,
        MasterFrameKind::Dark { bias: None },
        MasterFrameKind::Flat { bias: None },
    ] {
        let directory = TempDir::new();
        let frames = write_frames(
            &dates
                .iter()
                .map(|date| {
                    let mut meta = metadata(Some(60.0), None);
                    meta.date_obs = Some((*date).to_string());
                    constant(0.2, meta)
                })
                .collect::<Vec<_>>(),
            directory.path(),
        );

        let (master, _) = build_master(kind.clone(), &frames, directory.path());

        assert_eq!(
            master.metadata.date_obs.as_deref(),
            Some(earliest),
            "{kind:?}"
        );
    }
}

#[test]
fn a_master_takes_the_median_exposure_of_its_frames_not_the_first_ones() {
    // Frames of one set can differ a little (59.99, 60.01): the master's exposure scales a dark, so it must not depend on file order.
    for exposures in [
        [59.99, 60.0, 60.01],
        [60.01, 60.0, 59.99],
        [60.0, 60.01, 59.99],
    ] {
        let directory = TempDir::new();
        let frames = write_frames(
            &exposures
                .iter()
                .map(|exposure| constant(0.2, metadata(Some(*exposure), None)))
                .collect::<Vec<_>>(),
            directory.path(),
        );

        let (master, _) = build_master(
            MasterFrameKind::Dark { bias: None },
            &frames,
            directory.path(),
        );

        assert_eq!(master.metadata.exposure_time, Some(60.0), "{exposures:?}");
    }
}

#[test]
fn a_master_without_any_readable_date_keeps_the_date_of_its_first_frame() {
    let directory = TempDir::new();
    let frames = write_frames(
        &["not a date", "2026-04-19T23:00:00+02:00"]
            .iter()
            .map(|date| {
                let mut meta = metadata(None, None);
                meta.date_obs = Some((*date).to_string());
                constant(0.2, meta)
            })
            .collect::<Vec<_>>(),
        directory.path(),
    );

    let (master, _) = build_master(MasterFrameKind::Bias, &frames, directory.path());

    assert_eq!(master.metadata.date_obs.as_deref(), Some("not a date"));
}

#[test]
fn the_plan_picks_the_date_obs_and_the_camera_clock_of_the_master() {
    let directory = TempDir::new();
    let frames = write_frames(
        &["2026-04-20T22:10:00", "2026-04-20T22:00:00"]
            .iter()
            .map(|date| {
                let mut meta = metadata(Some(60.0), None);
                meta.date_obs = Some((*date).to_string());
                constant(0.2, meta)
            })
            .collect::<Vec<_>>(),
        directory.path(),
    );
    let step = MasterFrameStep {
        earliest_date_obs: Some("2026-04-20T21:59:59".to_string()),
        uses_camera_clock: true,
        ..MasterFrameStep::new(MasterFrameKind::Bias)
    };

    let master = perform_portable(directory.path(), |context| {
        Ok(read(&step.run(&frames, context)?))
    })
    .expect("a master");

    assert_eq!(
        master.metadata.date_obs.as_deref(),
        Some("2026-04-20T21:59:59")
    );
    assert_eq!(card(&master, "TIMESYS"), Some("'LOCAL'"));
    assert!(MasterFrameStep::master_uses_camera_clock(&master.metadata));
}

#[test]
fn a_master_of_fits_frames_carries_no_camera_clock_and_a_creation_date() {
    let directory = TempDir::new();
    let frames = write_frames(
        &[
            constant(0.2, metadata(None, None)),
            constant(0.2, metadata(None, None)),
        ],
        directory.path(),
    );

    let (master, _) = build_master(MasterFrameKind::Bias, &frames, directory.path());

    assert_eq!(card(&master, "TIMESYS"), None);
    assert!(!MasterFrameStep::master_uses_camera_clock(&master.metadata));
    // The `DATE` card: UTC, whole seconds, no zone.
    let date = card(&master, "DATE")
        .expect("a creation date")
        .trim_matches('\'');
    assert_eq!(date.len(), 19, "{date}");
    assert!(
        stack_stacking::time::CaptureTime::parse(date).is_some(),
        "{date}"
    );
    assert_eq!(card(&master, "BIASSUB"), None);
}

#[test]
fn a_master_takes_the_mean_sensor_temperature_of_its_frames() {
    let directory = TempDir::new();
    let frames = write_frames(
        &[-10.0, -9.0, -5.0]
            .iter()
            .map(|temperature| {
                let mut meta = metadata(Some(60.0), None);
                meta.sensor_temperature = Some(*temperature);
                constant(0.2, meta)
            })
            .collect::<Vec<_>>(),
        directory.path(),
    );

    let (master, _) = build_master(
        MasterFrameKind::Dark { bias: None },
        &frames,
        directory.path(),
    );

    let temperature = master.metadata.sensor_temperature.expect("a temperature");
    assert!((temperature - (-8.0)).abs() < 1e-9, "{temperature}");
}

#[test]
fn master_bias_is_the_mean_of_the_frames_and_keeps_the_pattern() {
    let directory = TempDir::new();
    let meta = rggb(ImageMetadata::default());
    let base: Vec<f32> = (0..16).map(|index| 0.1 + 0.001 * index as f32).collect();
    // Symmetric noise, so the mean of the five frames is the base exactly.
    let biases: Vec<ImageBuffer> = [-0.004_f32, -0.002, 0.0, 0.002, 0.004]
        .iter()
        .map(|noise| {
            frame(
                base.iter().map(|value| value + noise).collect(),
                meta.clone(),
            )
        })
        .collect();
    let frames = write_frames(&biases, directory.path());

    let (master, _) = build_master(MasterFrameKind::Bias, &frames, directory.path());

    for (index, (value, expected)) in master.pixels().iter().zip(&base).enumerate() {
        close(*value, *expected, 1e-5, &format!("pixel {index}"));
    }
    assert!(MasterFrameStep::is_master(&master.metadata));
    assert_eq!(master.metadata.frame_type, Some(FrameType::Bias));
    assert_eq!(card(&master, "BIASSUB"), None);
    assert_eq!(master.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

#[test]
fn master_flat_subtracts_the_bias_and_removes_the_level_difference_between_frames() {
    let directory = TempDir::new();
    let bias_level = 0.05_f32;
    let meta = metadata(None, Some(FrameType::Flat));
    // Per CFA position a different level ([y % 2][x % 2]), a vignetting-like ramp along x, and a different overall brightness per frame
    // (1, 2, 1.5). After bias subtraction and per-cell normalization all frames are the same image, so the master is the ramp divided
    // by its cell median.
    let levels = [[0.2_f32, 0.4], [0.6, 0.8]];
    let ramp = |x: usize| 1.0 + 0.1 * x as f32;
    let flats: Vec<ImageBuffer> = [1.0_f32, 2.0, 1.5]
        .iter()
        .map(|factor| {
            let pixels = (0..16)
                .map(|index| {
                    bias_level + factor * levels[(index / 4) % 2][index % 2] * ramp(index % 4)
                })
                .collect();
            frame(pixels, meta.clone())
        })
        .collect();
    let frames = write_frames(&flats, directory.path());
    let bias = directory.join("bias.fits");
    write_fits(&constant(bias_level, ImageMetadata::default()), &bias);

    let (master, _) = build_master(
        MasterFrameKind::Flat { bias: Some(bias) },
        &frames,
        directory.path(),
    );

    // Cell medians of the ramp: x in {0, 2} -> 1.1, x in {1, 3} -> 1.2.
    let cell_median = [1.1_f32, 1.2];
    for y in 0..4 {
        for x in 0..4 {
            close(
                master.pixels()[y * 4 + x],
                ramp(x) / cell_median[x % 2],
                1e-5,
                &format!("({x}, {y})"),
            );
        }
    }
    for cell_y in 0..2 {
        for cell_x in 0..2 {
            let mut cell = Vec::new();
            for y in (cell_y..4).step_by(2) {
                for x in (cell_x..4).step_by(2) {
                    cell.push(master.pixels()[y * 4 + x]);
                }
            }
            close(
                median_of(&cell),
                1.0,
                1e-5,
                &format!("cell ({cell_x}, {cell_y})"),
            );
        }
    }
    assert!(MasterFrameStep::is_master(&master.metadata));
    assert_eq!(master.metadata.frame_type, Some(FrameType::Flat));
    assert_eq!(card(&master, "BIASSUB"), None);
    assert_eq!(master.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

#[test]
fn a_flat_without_a_bias_is_normalized_per_cell_all_the_same() {
    let directory = TempDir::new();
    let meta = metadata(None, Some(FrameType::Flat));
    let levels = [[0.2_f32, 0.4], [0.6, 0.8]];
    let frames = write_frames(
        &[1.0_f32, 2.0]
            .iter()
            .map(|factor| {
                frame(
                    (0..16)
                        .map(|index| factor * levels[(index / 4) % 2][index % 2])
                        .collect(),
                    meta.clone(),
                )
            })
            .collect::<Vec<_>>(),
        directory.path(),
    );

    let (master, _) = build_master(
        MasterFrameKind::Flat { bias: None },
        &frames,
        directory.path(),
    );

    for value in master.pixels() {
        close(*value, 1.0, 1e-5, "pixel");
    }
}

#[test]
fn master_dark_without_bias_integrates_the_original_frames_as_they_are() {
    let directory = TempDir::new();
    let meta = metadata(Some(60.0), Some(FrameType::Dark));
    let level: Vec<f32> = (0..16).map(|index| 0.1 + 0.01 * index as f32).collect();
    let darks: Vec<ImageBuffer> = [-0.002_f32, 0.0, 0.002]
        .iter()
        .map(|noise| {
            frame(
                level.iter().map(|value| value + noise).collect(),
                meta.clone(),
            )
        })
        .collect();
    let frames = write_frames(&darks, directory.path());

    let (master, folder_files) = perform_portable(directory.path(), |context| {
        let file =
            MasterFrameStep::new(MasterFrameKind::Dark { bias: None }).run(&frames, context)?;
        let folder = context.working_directory.join("master-dark");
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .expect("the step folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        Ok((read(&file), names))
    })
    .expect("a master");

    // No per-frame copies were written: the integration reads the input files themselves. The master is the only file in the step's
    // folder, so the cache removes it together with the step.
    assert_eq!(folder_files, ["master-dark.fits"]);
    for (index, (value, expected)) in master.pixels().iter().zip(&level).enumerate() {
        close(*value, *expected, 1e-5, &format!("pixel {index}"));
    }
    assert!(MasterFrameStep::is_master(&master.metadata));
    assert_eq!(card(&master, "BIASSUB"), None);
    assert_eq!(master.metadata.frame_type, Some(FrameType::Dark));
    assert_eq!(master.metadata.exposure_time, Some(60.0));
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn cached_build(
    step: &MasterFrameStep,
    frames: &[PathBuf],
    parent: &Path,
    cache: &Path,
    events: &Events,
) -> Vec<PathBuf> {
    perform_cached(
        parent,
        cache,
        ImageFormatRegistry::portable(),
        events,
        |context: &StackingContext| {
            context
                .cached(step, frames, |inner| Ok(vec![step.run(frames, inner)?]))
                .map(|(files, _)| files)
        },
    )
    .expect("a cached master")
}

#[test]
fn a_master_built_in_the_project_cache_leaves_only_the_master_and_its_record() {
    let directory = TempDir::new();
    let cache = directory.join("cache");
    let meta = metadata(Some(60.0), Some(FrameType::Dark));
    let darks: Vec<ImageBuffer> = [0.29_f32, 0.3, 0.31, 0.3, 0.3, 0.3]
        .iter()
        .map(|value| constant(*value, meta.clone()))
        .collect();
    let frames = write_frames(&darks, directory.path());
    let bias = directory.join("bias.fits");
    write_fits(&constant(0.1, ImageMetadata::default()), &bias);
    let step = MasterFrameStep::new(MasterFrameKind::Dark {
        bias: Some(bias.clone()),
    });
    let folder = cache.join("master-dark");

    let first_events = Events::default();
    let first = cached_build(&step, &frames, directory.path(), &cache, &first_events);
    let second_events = Events::default();
    let second = cached_build(&step, &frames, directory.path(), &cache, &second_events);

    // The bias-subtracted copies are gone once the master is written; the second run takes the master from the cache.
    assert_eq!(names_in(&folder), ["cache.json", "master-dark.fits"]);
    assert_eq!(first.len(), 1);
    assert_eq!(second, first);
    assert!(second_events.any_reused());
    assert!(!first_events.any_reused());
    assert!(
        read(&second[0])
            .pixels()
            .iter()
            .all(|value| (value - 0.2).abs() < 1e-4)
    );
    assert!(frames.iter().chain([&bias]).all(|file| file.exists()));
}

#[test]
fn a_master_built_from_the_original_frames_in_the_project_cache_leaves_the_users_frames_in_place() {
    // A bias, and a dark without a bias, integrate the user's files themselves; the cleanup after writing the master must only delete
    // copies inside the step's folder, never these.
    for (kind, frame_type) in [
        (MasterFrameKind::Bias, FrameType::Bias),
        (MasterFrameKind::Dark { bias: None }, FrameType::Dark),
    ] {
        let directory = TempDir::new();
        let cache = directory.join("cache");
        let meta = metadata(Some(60.0), Some(frame_type));
        let frames = write_frames(
            &[0.1_f32, 0.11, 0.12]
                .iter()
                .map(|value| constant(*value, meta.clone()))
                .collect::<Vec<_>>(),
            directory.path(),
        );
        let step = MasterFrameStep::new(kind);

        cached_build(&step, &frames, directory.path(), &cache, &Events::default());

        assert!(frames.iter().all(|file| file.exists()), "{}", step.id());
    }
}

#[test]
fn a_flat_built_in_the_project_cache_also_leaves_only_the_master_and_the_skipped_frames_stay_reported()
 {
    let directory = TempDir::new();
    let cache = directory.join("cache");
    let meta = metadata(None, Some(FrameType::Flat));
    let mut images: Vec<ImageBuffer> = (0..3).map(|_| constant(0.6, meta.clone())).collect();
    images.push(filled(2, 2, 1, 0.9));
    let frames = write_frames(&images, directory.path());
    let bias = directory.join("bias.fits");
    write_fits(&constant(0.1, ImageMetadata::default()), &bias);
    let step = MasterFrameStep::new(MasterFrameKind::Flat {
        bias: Some(bias.clone()),
    });

    let first = Events::default();
    let second = Events::default();
    cached_build(&step, &frames, directory.path(), &cache, &first);
    cached_build(&step, &frames, directory.path(), &cache, &second);

    assert_eq!(
        names_in(&cache.join("master-flat")),
        ["cache.json", "master-flat.fits"]
    );
    assert!(frames.iter().chain([&bias]).all(|file| file.exists()));
    // The second run takes the master from the cache, so its skip is the one replayed from the step's record.
    assert!(!first.any_reused());
    assert!(second.any_reused());
    let paths = |events: &Events| -> Vec<PathBuf> {
        events
            .skipped()
            .into_iter()
            .map(|(frame, _)| frame)
            .collect()
    };
    assert_eq!(paths(&first), [frames[3].clone()]);
    assert_eq!(paths(&second), [frames[3].clone()]);
}

#[test]
fn skips_darks_whose_size_or_channel_count_differs_from_the_bias() {
    let directory = TempDir::new();
    let meta = metadata(None, Some(FrameType::Dark));
    let mut images: Vec<ImageBuffer> = (0..3).map(|_| constant(0.3, meta.clone())).collect();
    images.push(filled(2, 2, 1, 0.9));
    images.push(filled(4, 4, 3, 0.9));
    let frames = write_frames(&images, directory.path());
    let bias = directory.join("bias.fits");
    write_fits(&constant(0.1, ImageMetadata::default()), &bias);

    let (master, events) = build_master(
        MasterFrameKind::Dark { bias: Some(bias) },
        &frames,
        directory.path(),
    );

    let skipped: Vec<(PathBuf, String)> = events
        .into_iter()
        .filter_map(|event| match event {
            stack_stacking::step::StackingEvent::Skipped { frame, reason } => {
                Some((frame, reason.english().to_string()))
            }
            _ => None,
        })
        .collect();
    let mut skipped_frames: Vec<PathBuf> = skipped.iter().map(|(frame, _)| frame.clone()).collect();
    skipped_frames.sort();
    assert_eq!(skipped_frames, frames[3..]);
    let mismatch = StackingError::CalibrationFrameMismatch.english_description();
    assert!(skipped.iter().all(|(_, reason)| *reason == mismatch));
    // Only the three matching darks are integrated: 0.3 - 0.1.
    for value in master.pixels() {
        close(*value, 0.2, 1e-5, "pixel");
    }
}

#[test]
fn throws_no_frames_when_every_dark_differs_from_the_bias() {
    let directory = TempDir::new();
    let darks: Vec<ImageBuffer> = (0..3).map(|_| filled(2, 2, 1, 0.3)).collect();
    let frames = write_frames(&darks, directory.path());
    let bias = directory.join("bias.fits");
    write_fits(&constant(0.1, ImageMetadata::default()), &bias);
    let events = Events::default();

    let result = perform(
        directory.path(),
        ImageFormatRegistry::portable(),
        &events,
        |context| {
            MasterFrameStep::new(MasterFrameKind::Dark {
                bias: Some(bias.clone()),
            })
            .run(&frames, context)
        },
    );

    assert_eq!(result.err(), Some(StackingError::NoFrames));
    let mut skipped: Vec<PathBuf> = events
        .skipped()
        .into_iter()
        .map(|(frame, _)| frame)
        .collect();
    skipped.sort();
    assert_eq!(skipped, frames);
}

#[test]
fn an_unreadable_bias_ends_the_step() {
    let directory = TempDir::new();
    let frames = write_frames(&[constant(0.3, metadata(None, None))], directory.path());

    let result = perform_portable(directory.path(), |context| {
        MasterFrameStep::new(MasterFrameKind::Flat {
            bias: Some(directory.join("missing.fits")),
        })
        .run(&frames, context)
    });

    assert!(matches!(result, Err(StackingError::File(_))), "{result:?}");
}

#[test]
fn id_name_and_cache_inputs_follow_the_kind_the_set_and_the_session() {
    let bias = PathBuf::from("/m/master-bias.fits");
    assert_eq!(
        MasterFrameStep::new(MasterFrameKind::Bias).id(),
        "master-bias"
    );
    assert_eq!(
        MasterFrameStep::new(MasterFrameKind::Bias).name(),
        "Master Bias"
    );
    assert!(
        MasterFrameStep::new(MasterFrameKind::Bias)
            .cache_inputs()
            .is_empty()
    );

    let flat = MasterFrameStep {
        set: Some("CL".to_string()),
        session: Some("night-2026-04-20".to_string()),
        session_title: DisplayOnly(Some("20 Apr 2026".to_string())),
        ..MasterFrameStep::new(MasterFrameKind::Flat {
            bias: Some(bias.clone()),
        })
    };
    assert_eq!(flat.id(), "master-flat-CL-night-2026-04-20");
    assert_eq!(flat.name(), "Master Flat CL \u{b7} 20 Apr 2026");
    assert_eq!(flat.cache_inputs(), std::slice::from_ref(&bias));

    let dark = MasterFrameStep {
        set: Some("180 s".to_string()),
        variant: Some(StepVariant {
            tag: "v1a2b3c4d".to_string(),
            title: "Without flats".to_string(),
        }),
        ..MasterFrameStep::new(MasterFrameKind::Dark {
            bias: Some(bias.clone()),
        })
    };
    assert_eq!(dark.id(), "master-dark-180s-v1a2b3c4d");
    assert_eq!(dark.name(), "Master Dark 180 s \u{b7} Without flats");
    assert_eq!(dark.cache_inputs(), [bias]);

    // The title of the session is no part of the cache key, the camera clock and the plan's DATE-OBS are.
    let mut renamed = flat.clone();
    renamed.session_title = DisplayOnly(Some("Another".to_string()));
    assert_eq!(renamed.cache_key(), flat.cache_key());
    let mut local = flat.clone();
    local.uses_camera_clock = true;
    assert_ne!(local.cache_key(), flat.cache_key());
    let mut dated = flat.clone();
    dated.earliest_date_obs = Some("2026-04-20T22:00:00".to_string());
    assert_ne!(dated.cache_key(), flat.cache_key());
}
