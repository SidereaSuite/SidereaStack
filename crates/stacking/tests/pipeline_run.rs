//! Port of the whole-run tests of Swift's `PipelineTests` (SIDEREA-247) that need no analysis, mosaic or variants: raw frames
//! to an RGB image, the step announcements, saving disk space, the step cache across runs.

mod common;
mod pipeline_support;

use common::TempDir;
use pipeline_support::*;
use stack_io::{ImageReader, ImageWriter};
use stack_stacking::project_masters::ProjectMasters;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_settings::StackingSettings;

#[test]
fn stacks_a_synthetic_night_from_raw_frames_to_an_rgb_image() {
    let root = TempDir::new();
    let session = night_session(root.path());
    assert_eq!(
        session.frames_of(stack_stacking::FrameGroup::Lights).len(),
        5
    );
    assert_eq!(session.frames_of(stack_stacking::FrameGroup::Bias).len(), 3);
    let masters = root.path().join("saved-masters");
    let settings = StackingSettings {
        project_masters: Some(ProjectMasters {
            url: masters.clone(),
        }),
        ..no_trails()
    };

    let (result, events) = perform(&session, &settings);

    let image = result.image();
    assert_eq!((image.width(), image.height()), (WIDTH, HEIGHT));
    assert_eq!(image.channel_count(), 3);
    assert_eq!(
        image
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("5")
    );
    assert!(image.pixels().iter().all(|value| !value.is_nan()));
    assert!(result.rejection_map().is_none());
    // Calibration removed the bias and dark level: the sky is back near 0.12 (times the flat's vignetting) in the middle.
    let middle = image.pixels()[(HEIGHT / 2) * WIDTH + WIDTH / 2];
    assert!(middle > 0.09 && middle < 0.15, "middle = {middle}");

    // The steps announced beforehand are the ones that reported progress, in that order.
    let announced = StackingPipeline::steps(&session, &settings);
    assert_eq!(events.reported_steps(), announced);
    assert_eq!(announced.len(), 7); // three masters, calibrate, debayer, align, integrate
    assert!(events.messages().len() >= 4); // three masters built, one save
    let mut saved: Vec<String> = std::fs::read_dir(&masters)
        .expect("the masters folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    saved.sort();
    assert_eq!(
        saved,
        ["master-bias.fits", "master-dark.fits", "master-flat.fits"]
    );
}

// MARK: Space estimate, saving disk space and the step cache

use stack_stacking::stacking_pipeline::StackingPipeline as Pipeline;
use stack_stacking::stacking_space::StackingSpace;

fn stacking_settings_with_cache(cache: &std::path::Path) -> StackingSettings {
    StackingSettings {
        cache_directory: Some(cache.to_path_buf()),
        ..no_trails()
    }
}

#[test]
fn the_space_estimate_matches_what_a_run_leaves_in_the_cache_and_nothing_is_needed_once_it_is_there()
 {
    let root = TempDir::new();
    let session = night_session(root.path());
    let cache = root.join("cache");
    let settings = stacking_settings_with_cache(&cache);
    let plan = Pipeline::space_plan(&session, &settings);

    // Before the run nothing is there: the whole plan has to be written.
    assert!(
        StackingSpace::estimate(&plan, &StackingSpace::cached_steps(&cache))
            .reused_steps
            .is_empty()
    );

    perform(&session, &settings);

    // The steps the plan names are the folders the run made, and each holds what the estimate says plus the FITS headers.
    let saved = StackingSpace::cached_steps(&cache);
    assert_eq!(
        plan.steps
            .iter()
            .map(|step| step.id.as_str())
            .collect::<Vec<_>>(),
        [
            "master-bias",
            "master-dark",
            "master-flat",
            "calibrate",
            "debayer",
            "align"
        ]
    );
    for step in &plan.steps {
        let entry = saved.get(&step.id).unwrap_or_else(|| panic!("{}", step.id));
        let headers = entry.bytes - step.output_bytes;
        assert!(entry.is_intact, "{}", step.id);
        assert!(
            (0..=5 * 3 * 2880).contains(&headers),
            "{}: {} against {}",
            step.id,
            entry.bytes,
            step.output_bytes
        );
    }
    // Everything is there: only the saved stack is left to write.
    let again = StackingSpace::estimate(&plan, &saved);
    assert_eq!(
        again.reused_steps,
        plan.steps
            .iter()
            .map(|step| step.id.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(again.needed_bytes, plan.final_bytes);
    // The run's second half is stale when the first light is gone from the cache: the steps from it on are written again.
    let mut without_calibration = saved.clone();
    without_calibration.remove("calibrate");
    assert_eq!(
        StackingSpace::estimate(&plan, &without_calibration).reused_steps,
        ["master-bias", "master-dark", "master-flat"]
    );
}

#[test]
fn saving_disk_space_gives_the_same_pixels_and_leaves_only_the_last_steps_frames_on_the_disk() {
    let root = TempDir::new();
    let session = night_session(root.path());
    let normal = root.join("cache-normal");
    let saving = root.join("cache-saving");

    let reference = perform(&session, &stacking_settings_with_cache(&normal)).0;
    let result = perform(
        &session,
        &StackingSettings {
            saves_disk_space: true,
            ..stacking_settings_with_cache(&saving)
        },
    )
    .0;

    // The same image, to the last bit.
    assert_eq!(result.image().pixels(), reference.image().pixels());
    assert_eq!(
        result
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("5")
    );
    // Calibrate and debayer were deleted frame by frame as the next step wrote its own; the alignment's frames are the ones left.
    assert_eq!(fits_files(&normal, "calibrate").len(), 5);
    assert_eq!(fits_files(&normal, "debayer").len(), 5);
    assert!(fits_files(&saving, "calibrate").is_empty());
    assert!(fits_files(&saving, "debayer").is_empty());
    assert_eq!(fits_files(&saving, "align").len(), 5);
    // Every step still counts as intact, so a later run can reuse them.
    let kept = StackingSpace::cached_steps(&saving);
    assert!(kept.values().all(|step| step.is_intact), "{kept:?}");
}

#[test]
fn a_later_run_reuses_every_step_and_a_changed_integration_only_integrates_again() {
    let root = TempDir::new();
    let session = night_session(root.path());
    let settings = StackingSettings {
        saves_disk_space: true,
        ..stacking_settings_with_cache(&root.join("cache"))
    };
    let first = perform(&session, &settings).0;

    let (again, again_events) = perform(&session, &settings);
    assert_eq!(again.image().pixels(), first.image().pixels());
    let reused = again_events.finished();
    assert!(
        ["Calibrate Lights", "Debayer", "Align"]
            .iter()
            .all(|step| reused.get(*step) == Some(&true)),
        "{reused:?}"
    );

    // Another sigma clipping: the saved steps are still used, the aligned frames were never deleted.
    let other = StackingSettings {
        clipping: stack_stacking::sigma_clipping::SigmaClipping {
            low_sigma: 2.0,
            high_sigma: 2.0,
            ..settings.clipping
        },
        ..settings.clone()
    };
    let (changed, changed_events) = perform(&session, &other);
    let reused = changed_events.finished();
    assert!(
        ["Calibrate Lights", "Debayer", "Align"]
            .iter()
            .all(|step| reused.get(*step) == Some(&true)),
        "{reused:?}"
    );
    assert_eq!(
        changed
            .image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("5")
    );
}

#[test]
fn a_step_that_must_run_again_starts_over_from_the_frames_of_the_user_when_its_input_was_deleted() {
    let root = TempDir::new();
    let session = night_session(root.path());
    let saving = root.join("cache-saving");
    let saving_settings = |pattern| StackingSettings {
        bayer_override: pattern,
        saves_disk_space: true,
        ..stacking_settings_with_cache(&saving)
    };
    perform(&session, &saving_settings(None));

    // Another Bayer pattern setting makes the debayer run again, and its input, the calibrated frames, is gone. (The same pattern
    // as the headers', so the pixels do not change.)
    let (run, events) = perform(
        &session,
        &saving_settings(Some(stack_core::BayerPattern::Rggb)),
    );
    let (expected, _) = perform(
        &session,
        &StackingSettings {
            bayer_override: Some(stack_core::BayerPattern::Rggb),
            ..no_trails()
        },
    );

    assert_eq!(run.image().pixels(), expected.image().pixels());
    assert_eq!(
        run.image()
            .metadata
            .header_cards
            .get("NCOMBINE")
            .map(String::as_str),
        Some("5")
    );
    assert!(
        events
            .messages()
            .iter()
            .any(|text| text.contains("starts over")),
        "{:?}",
        events.messages()
    );
    // The folders of the user's frames are untouched.
    assert_eq!(std::fs::read_dir(root.join("lights")).unwrap().count(), 5);
}

#[test]
fn saving_disk_space_lowers_the_estimate_to_what_the_biggest_step_needs() {
    let root = TempDir::new();
    let session = night_session(root.path());
    let needed = |saves: bool| -> i64 {
        let settings = StackingSettings {
            saves_disk_space: saves,
            ..stacking_settings_with_cache(&root.join("none"))
        };
        StackingSpace::estimate(
            &Pipeline::space_plan(&session, &settings),
            &Default::default(),
        )
        .needed_bytes
    };
    let frame = (WIDTH * HEIGHT * 4) as i64; // a calibrated light: mono
    let (all, saving) = (needed(false), needed(true));
    // Without saving, calibrate (1), debayer (3) and align (3) stay: 7 frames of the lights. With it, the steps never overlap: 3.
    assert_eq!(all - saving, 4 * 5 * frame);
}

// MARK: The cache over the whole pipeline (Swift's `StackingCacheTests`, the two whole-pipeline tests)

use stack_stacking::alignment::AlignmentStep;
use stack_stacking::calibration_step::CalibrationStep;
use stack_stacking::debayer_step::DebayerStep;
use stack_stacking::master_frame_step::{MasterFrameKind, MasterFrameStep};
use stack_stacking::step::StackingStep;

fn reused_steps(events: &Events) -> Vec<String> {
    events
        .finished()
        .into_iter()
        .filter(|(_, reused)| *reused)
        .map(|(step, _)| step)
        .collect()
}

#[test]
fn a_second_stack_reuses_masters_calibration_debayer_and_alignment() {
    let root = TempDir::new();
    let session = night_without_bias(root.path());
    let settings = stacking_settings_with_cache(&root.join("cache"));
    let all_steps = [
        MasterFrameStep::new(MasterFrameKind::Dark { bias: None }).name(),
        MasterFrameStep::new(MasterFrameKind::Flat { bias: None }).name(),
        CalibrationStep::default().name(),
        DebayerStep::default().name(),
        AlignmentStep::default().name(),
    ];

    let (first, first_events) = perform(&session, &settings);
    let (second, second_events) = perform(&session, &settings);

    assert!(reused_steps(&first_events).is_empty());
    let reused = reused_steps(&second_events);
    assert_eq!(reused.len(), 5, "{reused:?}");
    for name in &all_steps {
        assert!(
            reused.iter().any(|step| step.contains(name.as_str())),
            "{name}: {reused:?}"
        );
    }
    assert_eq!(second.image().pixels(), first.image().pixels());
}

#[test]
fn a_changed_dark_rebuilds_its_master_and_everything_behind_it_but_not_the_flat() {
    let root = TempDir::new();
    let session = night_without_bias(root.path());
    let settings = stacking_settings_with_cache(&root.join("cache"));
    perform(&session, &settings);

    // One dark is written again, later.
    let dark = root.join("darks/frame0.fits");
    let mut image = stack_io::FitsReader.read(&dark).unwrap();
    image
        .pixels_mut()
        .iter_mut()
        .for_each(|value| *value += 0.01);
    stack_io::FitsWriter.write(&image, &dark).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&dark).unwrap();
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    let (_, events) = perform(&session, &settings);

    // The master flat does not depend on the darks; the master dark and all that follows it ran again.
    let reused = reused_steps(&events);
    assert_eq!(reused.len(), 1, "{reused:?}");
    assert!(reused[0].contains(&MasterFrameStep::new(MasterFrameKind::Flat { bias: None }).name()));

    // Another Bayer pattern: debayer and alignment run again, the masters and the calibration do not.
    let pattern = StackingSettings {
        bayer_override: Some(stack_core::BayerPattern::Bggr),
        ..settings
    };
    let (_, pattern_events) = perform(&session, &pattern);
    let reused = reused_steps(&pattern_events);
    assert_eq!(reused.len(), 3, "{reused:?}");
    assert!(
        !reused
            .iter()
            .any(|step| step.contains(&DebayerStep::default().name())
                || step.contains(&AlignmentStep::default().name())),
        "{reused:?}"
    );
}
