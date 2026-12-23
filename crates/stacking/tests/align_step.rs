//! Ports of the step tests of `AlignmentTests.swift` (SIDEREA-247): the alignment of rendered frames, the skip reasons, the
//! reported numbers and the reuse of a saved alignment.

mod align_support;

use std::path::{Path, PathBuf};

use align_support::{
    HEIGHT, Random, SceneStar, TempDir, WIDTH, collected, recording_context, render, write_frames,
};
use stack_core::{ImageBuffer, Interpolation, SimilarityTransform, StarDetector};
use stack_io::{FitsReader, ImageReader};
use stack_stacking::alignment::{AlignmentStep, StarMatcher};
use stack_stacking::alignment_report::{AlignmentResults, AlignmentStatus};
use stack_stacking::error::StackingError;
use stack_stacking::step::{StackingEvent, StackingRun, StackingStep};

const DEGREE: f64 = std::f64::consts::PI / 180.0;

fn detector() -> StarDetector {
    StarDetector::default()
}

fn read(path: &Path) -> ImageBuffer {
    FitsReader.read(path).expect("a readable frame")
}

/// 45 (or `count`) stars of a reference and the same stars where a frame sees them: reference to frame is `truth`.
fn scene_stars(
    truth: &SimilarityTransform,
    seed: u64,
    count: usize,
    amplitude_base: f64,
    amplitude_range: f64,
) -> (Vec<SceneStar>, Vec<SceneStar>) {
    let mut random = Random::new(seed);
    let (mut reference_stars, mut frame_stars) = (Vec::new(), Vec::new());
    while reference_stars.len() < count {
        let x = 15.0 + random.next() * (WIDTH as f64 - 30.0);
        let y = 15.0 + random.next() * (HEIGHT as f64 - 30.0);
        let (moved_x, moved_y) = truth.apply(x, y);
        if !(moved_x > 15.0
            && moved_x < (WIDTH - 15) as f64
            && moved_y > 15.0
            && moved_y < (HEIGHT - 15) as f64)
        {
            continue;
        }
        let amplitude = (amplitude_base + amplitude_range * random.next()) as f32;
        reference_stars.push((x, y, amplitude));
        frame_stars.push((moved_x, moved_y, amplitude));
    }
    (reference_stars, frame_stars)
}

/// 30 stars at random positions of the frame.
fn random_stars(seed: u64) -> Vec<SceneStar> {
    let mut random = Random::new(seed);
    (0..30)
        .map(|_| {
            let x = 15.0 + random.next() * 226.0;
            let y = 15.0 + random.next() * 162.0;
            (x, y, (0.2 + 0.4 * random.next()) as f32)
        })
        .collect()
}

/// A reference and a frame whose stars sit where `truth` moves the reference's.
fn scene(truth: &SimilarityTransform, seed: u64) -> (ImageBuffer, ImageBuffer) {
    let (reference_stars, frame_stars) = scene_stars(truth, seed, 45, 0.15, 0.5);
    (
        render(&reference_stars, 1, 1.8),
        render(&frame_stars, 2, 1.8),
    )
}

fn skipped_reasons(events: &[StackingEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Skipped { reason, .. } => Some(reason.english().to_string()),
            _ => None,
        })
        .collect()
}

fn aligned_results(events: &[StackingEvent]) -> AlignmentResults {
    let mut results = AlignmentResults::new();
    for event in events {
        results.record(event);
    }
    results
}

fn step_with_reference(reference: &Path) -> AlignmentStep {
    AlignmentStep {
        reference: Some(reference.to_path_buf()),
        ..AlignmentStep::default()
    }
}

#[test]
fn aligns_a_shifted_and_rotated_frame_onto_the_reference() {
    // Reference to frame is `truth`.
    let truth = SimilarityTransform {
        scale: 1.0,
        rotation: 3.0 * DEGREE,
        tx: 6.4,
        ty: -4.7,
    };
    let (reference_stars, frame_stars) = scene_stars(&truth, 5, 45, 0.15, 0.5);
    let reference = render(&reference_stars, 1, 1.8);
    let frame = render(&frame_stars, 2, 1.8);
    let directory = TempDir::new();
    // The reference is the second file.
    let urls = write_frames(&[frame, reference.clone()], directory.path());
    let (context, _) = recording_context(directory.path());

    let aligned: Vec<ImageBuffer> =
        StackingRun::perform(directory.path(), None, context, |context| {
            let files = step_with_reference(&urls[1]).run(&urls, context)?;
            Ok(files.iter().map(|file| read(file)).collect())
        })
        .expect("a run");

    assert_eq!(aligned.len(), 2);
    // The reference comes out unchanged.
    assert_eq!(aligned[1].pixels(), reference.pixels());
    let result = &aligned[0];
    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (WIDTH, HEIGHT, 3)
    );
    // Where the frame covered the field, it now matches the reference (bilinear smooths the stars a little).
    let (mut covered, mut worst) = (0, 0.0_f32);
    for index in 0..WIDTH * HEIGHT {
        let value = result.pixels()[index];
        if !value.is_nan() {
            covered += 1;
            worst = worst.max((value - reference.pixels()[index]).abs());
        }
    }
    assert!(worst < 0.06, "worst deviation {worst}");
    assert!(covered > WIDTH * HEIGHT * 8 / 10, "covered {covered}");
    // The corner the frame did not see is NaN in every channel; the middle has data.
    for channel in 0..3 {
        assert!(result.pixels()[channel * WIDTH * HEIGHT].is_nan());
    }
    assert!(!result.pixels()[HEIGHT / 2 * WIDTH + WIDTH / 2].is_nan());
}

#[test]
fn skips_a_frame_without_matching_stars_and_says_why() {
    let reference = render(&random_stars(11), 1, 1.8);
    let blank = render(&[], 3, 1.8);
    let directory = TempDir::new();
    let urls = write_frames(&[reference, blank], directory.path());
    let (context, events) = recording_context(directory.path());

    let outputs = StackingRun::perform(directory.path(), None, context, |context| {
        step_with_reference(&urls[0]).run(&urls, context)
    })
    .expect("a run");

    assert_eq!(outputs.len(), 1);
    let reasons = skipped_reasons(&collected(&events));
    assert_eq!(reasons.len(), 1);
    assert!(reasons[0].contains("0 found"), "{}", reasons[0]);
}

#[test]
fn chooses_the_sharpest_frame_as_reference_when_none_is_given() {
    let truth = SimilarityTransform {
        scale: 1.0,
        rotation: 2.0 * DEGREE,
        tx: 5.5,
        ty: -3.2,
    };
    let (reference_stars, frame_stars) = scene_stars(&truth, 21, 40, 0.2, 0.5);
    // First file, blurry; second file, sharp: the expected reference.
    let soft = render(&frame_stars, 2, 2.8);
    let sharp = render(&reference_stars, 1, 1.6);
    let directory = TempDir::new();
    let urls = write_frames(&[soft.clone(), sharp.clone()], directory.path());
    let (context, _) = recording_context(directory.path());

    let aligned: Vec<ImageBuffer> =
        StackingRun::perform(directory.path(), None, context, |context| {
            let files = AlignmentStep::default().run(&urls, context)?;
            Ok(files.iter().map(|file| read(file)).collect())
        })
        .expect("a run");

    assert_eq!(aligned.len(), 2);
    // The sharp frame is the reference, unchanged.
    assert_eq!(aligned[1].pixels(), sharp.pixels());
    // The soft one was moved onto it, and its uncovered corner is NaN.
    assert_ne!(aligned[0].pixels(), soft.pixels());
    assert!(aligned[0].pixels()[0].is_nan());
}

#[test]
fn reports_alignment_failure_when_no_frame_has_enough_stars() {
    // Two readable frames with a few stars each, fewer than the matcher needs: not "no frames", but "not enough stars".
    let mut random = Random::new(31);
    let few: Vec<SceneStar> = (0..4)
        .map(|_| {
            let x = 15.0 + random.next() * 226.0;
            let y = 15.0 + random.next() * 162.0;
            (x, y, 0.4)
        })
        .collect();
    let fewer = few[..2].to_vec();
    let frames = [render(&fewer, 1, 1.8), render(&few, 2, 1.8)];
    let richest = frames
        .iter()
        .map(|frame| detector().detect(frame).len())
        .max()
        .expect("frames");
    assert!(richest > 0 && richest < StarMatcher::default().minimum_matches);

    let directory = TempDir::new();
    let urls = write_frames(&frames, directory.path());
    let (context, _) = recording_context(directory.path());

    let error = StackingRun::perform(directory.path(), None, context, |context| {
        AlignmentStep::default().run(&urls, context)
    })
    .expect_err("no alignment");
    assert_eq!(error, StackingError::AlignmentFailed { matched: richest });
}

#[test]
fn reports_no_frames_when_nothing_can_be_read() {
    let directory = TempDir::new();
    let urls = vec![
        directory.path().join("missing0.fits"),
        directory.path().join("missing1.fits"),
    ];
    let (context, _) = recording_context(directory.path());

    let error = StackingRun::perform(directory.path(), None, context, |context| {
        AlignmentStep::default().run(&urls, context)
    })
    .expect_err("nothing to align");
    assert_eq!(error, StackingError::NoFrames);
}

#[test]
fn skips_frames_of_another_size_or_channel_count_and_says_why() {
    let reference = render(&random_stars(41), 1, 1.8);
    let smaller = ImageBuffer::filled(WIDTH / 2, HEIGHT / 2, 3, 0.1).expect("an image");
    let mono = ImageBuffer::filled(WIDTH, HEIGHT, 1, 0.1).expect("an image");
    let directory = TempDir::new();
    let urls = write_frames(&[reference, smaller, mono], directory.path());
    let (context, events) = recording_context(directory.path());

    let outputs = StackingRun::perform(directory.path(), None, context, |context| {
        step_with_reference(&urls[0]).run(&urls, context)
    })
    .expect("a run");

    assert_eq!(outputs.len(), 1);
    let expected = StackingError::FrameSizeMismatch {
        width: WIDTH,
        height: HEIGHT,
        channel_count: 3,
    }
    .to_string();
    assert_eq!(
        skipped_reasons(&collected(&events)),
        vec![expected.clone(), expected]
    );
}

#[test]
fn fails_when_the_given_reference_has_no_stars() {
    // A blank reference first.
    let directory = TempDir::new();
    let urls = write_frames(
        &[render(&[], 3, 1.8), render(&random_stars(51), 1, 1.8)],
        directory.path(),
    );
    let (context, _) = recording_context(directory.path());

    let error = StackingRun::perform(directory.path(), None, context, |context| {
        step_with_reference(&urls[0]).run(&urls, context)
    })
    .expect_err("no stars");
    assert_eq!(error, StackingError::AlignmentFailed { matched: 0 });
}

// MARK: Reported numbers (SIDEREA-104)

#[test]
fn reports_stars_matches_and_transform_of_every_aligned_frame() {
    let truth = SimilarityTransform {
        scale: 1.001,
        rotation: 3.0 * DEGREE,
        tx: 6.4,
        ty: -4.7,
    };
    let (reference, frame) = scene(&truth, 5);
    let directory = TempDir::new();
    let urls = write_frames(&[frame.clone(), reference.clone()], directory.path());
    let (context, events) = recording_context(directory.path());

    StackingRun::perform(directory.path(), None, context, |context| {
        step_with_reference(&urls[1]).run(&urls, context)
    })
    .expect("a run");

    let results = aligned_results(&collected(&events));
    let moved = results.get(&urls[0]).expect("the moved frame");
    assert_eq!(moved.status, AlignmentStatus::Aligned);
    assert_eq!(moved.stars, detector().detect(&frame).len());
    assert!(moved.matched.unwrap_or(0) >= 25);
    let geometry = moved.geometry.expect("a geometry");
    let center = ((WIDTH - 1) as f64 / 2.0, (HEIGHT - 1) as f64 / 2.0);
    let expected = truth.apply(center.0, center.1);
    assert!((geometry.shift_x - (expected.0 - center.0)).abs() < 0.1);
    assert!((geometry.shift_y - (expected.1 - center.1)).abs() < 0.1);
    assert!((geometry.rotation - 3.0).abs() < 0.05);
    assert!((geometry.scale - 1.001).abs() < 0.001);

    let itself = results.get(&urls[1]).expect("the reference");
    assert_eq!(itself.status, AlignmentStatus::Reference);
    assert_eq!(itself.stars, detector().detect(&reference).len());
    assert!(itself.geometry.is_none());
}

#[test]
fn reports_the_chosen_reference_with_its_stars_and_fwhm() {
    let truth = SimilarityTransform {
        rotation: 2.0 * DEGREE,
        tx: 5.5,
        ty: -3.2,
        ..SimilarityTransform::IDENTITY
    };
    let (reference, frame) = scene(&truth, 21);
    let directory = TempDir::new();
    let urls = write_frames(&[frame, reference], directory.path());

    for given in [Some(urls[1].clone()), None] {
        let (context, events) = recording_context(directory.path());
        StackingRun::perform(directory.path(), None, context, |context| {
            AlignmentStep {
                reference: given.clone(),
                ..AlignmentStep::default()
            }
            .run(&urls, context)
        })
        .expect("a run");
        let chosen: Vec<(PathBuf, usize, f64)> = collected(&events)
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::ReferenceChosen { frame, stars, fwhm } => Some((frame, stars, fwhm)),
                _ => None,
            })
            .collect();
        assert_eq!(chosen.len(), 1);
        let (frame, stars, fwhm) = &chosen[0];
        // The automatic choice picks one of the two.
        assert!(*frame == urls[1] || given.is_none());
        assert!(*stars > 0);
        assert!(*fwhm > 1.0 && *fwhm < 6.0, "fwhm {fwhm}");
    }
}

#[test]
fn counts_the_stars_of_every_frame_while_looking_for_the_reference() {
    let truth = SimilarityTransform {
        tx: 4.0,
        ty: -2.0,
        ..SimilarityTransform::IDENTITY
    };
    let (reference, frame) = scene(&truth, 8);
    let directory = TempDir::new();
    let urls = write_frames(&[frame.clone(), reference.clone()], directory.path());
    let (context, events) = recording_context(directory.path());

    StackingRun::perform(directory.path(), None, context, |context| {
        AlignmentStep::default().run(&urls, context)
    })
    .expect("a run");

    // The frames are measured in parallel, so their events may arrive in either order.
    let mut counted: Vec<(usize, usize)> = collected(&events)
        .into_iter()
        .filter_map(|event| match event {
            StackingEvent::StarsDetected { frame, stars } => {
                Some((urls.iter().position(|url| *url == frame)?, stars))
            }
            _ => None,
        })
        .collect();
    counted.sort_unstable();
    assert_eq!(
        counted,
        vec![
            (0, detector().detect(&frame).len()),
            (1, detector().detect(&reference).len())
        ]
    );
}

#[test]
fn a_frame_that_cannot_be_matched_reports_its_detected_and_matched_stars() {
    let reference = render(&random_stars(61), 1, 1.8);
    // The Swift test draws the second field from the same generator after the first.
    let mut random = Random::new(61);
    let mut next_field = || -> Vec<SceneStar> {
        (0..30)
            .map(|_| {
                let x = 15.0 + random.next() * 226.0;
                let y = 15.0 + random.next() * 162.0;
                (x, y, (0.2 + 0.4 * random.next()) as f32)
            })
            .collect()
    };
    let _field = next_field();
    let unrelated = next_field();
    let other = render(&unrelated, 3, 1.8);
    let blank = render(&[], 4, 1.8);
    let directory = TempDir::new();
    let urls = write_frames(&[reference, other.clone(), blank], directory.path());
    let (context, events) = recording_context(directory.path());

    let outputs = StackingRun::perform(directory.path(), None, context, |context| {
        step_with_reference(&urls[0]).run(&urls, context)
    })
    .expect("a run");

    assert_eq!(outputs.len(), 1);
    let results = aligned_results(&collected(&events));
    let unmatched = results.get(&urls[1]).expect("the unrelated frame");
    assert_eq!(unmatched.status, AlignmentStatus::NotMatched);
    assert_eq!(unmatched.stars, detector().detect(&other).len());
    assert!(unmatched.stars > 10);
    let matched = unmatched.matched.expect("a matched count");
    assert!(matched < StarMatcher::default().minimum_matches);
    assert!(unmatched.geometry.is_none());
    let empty = results.get(&urls[2]).expect("the blank frame");
    assert_eq!(empty.status, AlignmentStatus::NotMatched);
    assert_eq!((empty.stars, empty.matched), (0, Some(0)));
}

#[test]
fn a_reused_alignment_reports_the_numbers_of_the_run_that_made_it() {
    let truth = SimilarityTransform {
        rotation: DEGREE,
        tx: 3.0,
        ty: 2.0,
        ..SimilarityTransform::IDENTITY
    };
    let (reference, frame) = scene(&truth, 14);
    let directory = TempDir::new();
    let cache = directory.path().join("cache");
    let urls = write_frames(&[frame, reference], directory.path());

    let run = || -> (AlignmentResults, Vec<bool>) {
        let (context, events) = recording_context(directory.path());
        StackingRun::perform(directory.path(), Some(&cache), context, |context| {
            let step = step_with_reference(&urls[1]);
            context.cached(&step, &urls, |inner| step.run(&urls, inner))
        })
        .expect("a run");
        let all = collected(&events);
        let finished = all
            .iter()
            .filter_map(|event| match event {
                StackingEvent::StepFinished { reused, .. } => Some(*reused),
                _ => None,
            })
            .collect();
        (aligned_results(&all), finished)
    };

    let (first, first_finished) = run();
    let (second, second_finished) = run();

    assert_eq!(first_finished, vec![false]);
    assert_eq!(second_finished, vec![true]);
    assert_eq!(first.frames().len(), 2);
    assert_eq!(second, first);
    assert_eq!(
        second.reference().map(|choice| choice.frame.clone()),
        Some(urls[1].clone())
    );
}

#[test]
fn resampling_by_whole_pixels_copies_the_image_and_marks_the_uncovered_edge_nan() {
    let image =
        ImageBuffer::new(8, 6, 1, (0..48).map(|index| index as f32).collect()).expect("an image");
    // Output (x, y) reads the source at (x + 2, y): the right two columns have no source.
    for interpolation in [Interpolation::Bilinear, Interpolation::Lanczos3] {
        let result = image
            .resampled(
                SimilarityTransform {
                    tx: 2.0,
                    ..SimilarityTransform::IDENTITY
                },
                interpolation,
                None,
                false,
            )
            .expect("a resampled image");
        for y in 0..6 {
            for x in 0..8 {
                let value = result.pixels()[y * 8 + x];
                if x < 6 {
                    assert_eq!(value, image.pixels()[y * 8 + x + 2]);
                } else {
                    assert!(value.is_nan());
                }
            }
        }
    }
}

#[test]
fn the_step_names_its_set_and_variant_and_keys_its_cache_by_the_reference() {
    let step = AlignmentStep::default();
    assert_eq!(step.id(), "align");
    assert_eq!(step.name(), "Align");
    assert!(step.cache_inputs().is_empty());

    let set = AlignmentStep {
        set: Some("Ha".to_string()),
        reference: Some(PathBuf::from("/frames/r.fits")),
        ..AlignmentStep::default()
    };
    assert_eq!(set.id(), "align-Ha");
    assert_eq!(set.name(), "Align Ha");
    assert_eq!(set.cache_inputs(), vec![PathBuf::from("/frames/r.fits")]);
    // The matcher and the detector are part of the cache key.
    assert!(set.cache_key().contains("minimum_matches: 6"));
    assert!(set.cache_key().contains("max_stars: 1500"));
    assert_ne!(
        set.cache_key(),
        AlignmentStep {
            matcher: StarMatcher {
                minimum_matches: 7,
                ..StarMatcher::default()
            },
            ..set.clone()
        }
        .cache_key()
    );
}
