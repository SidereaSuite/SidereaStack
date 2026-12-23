//! Port of the alignment part of `ParallelPassCancellationTests.swift` (SIDEREA-247): cancelling a run stops the parallel star
//! search (and the resampling pass) within one frame, not only once the whole pass is over. The integration's part of the Swift
//! suite (`parallelMap`) belongs to the integration port.

mod align_support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use align_support::{SceneStar, TempDir, render, write_frames};
use stack_core::ImageBuffer;
use stack_io::ImageFormatRegistry;
use stack_stacking::alignment::AlignmentStep;
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::step::{StackingContext, StackingEvent, StackingRun, StackingStep};

const PATIENCE: Duration = Duration::from_secs(60);

/// Parks the first caller until `release()`; later callers pass at once. Counts every caller.
#[derive(Default)]
struct Gate {
    entered: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Gate {
    fn count(&self) -> usize {
        self.entered.load(Ordering::SeqCst)
    }

    fn enter(&self) {
        if self.entered.fetch_add(1, Ordering::SeqCst) != 0 {
            return;
        }
        let open = self.open.lock().expect("the gate");
        let (_open, timeout) = self
            .opened
            .wait_timeout_while(open, PATIENCE, |open| !*open)
            .expect("the gate");
        assert!(!timeout.timed_out(), "The gate was never opened");
    }

    /// Polls instead of parking, so a busy machine cannot starve the wait.
    fn wait_for_start(&self) {
        let deadline = Instant::now() + PATIENCE;
        while self.count() == 0 {
            assert!(Instant::now() < deadline, "Nothing entered the gate");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn release(&self) {
        *self.open.lock().expect("the gate") = true;
        self.opened.notify_all();
    }
}

/// Runs `step` over `frames` one frame at a time on a thread of its own; `gate_on` picks the event that parks the first frame.
fn cancelled_run(
    step: AlignmentStep,
    frames: Vec<std::path::PathBuf>,
    directory: &std::path::Path,
    gate_on: fn(&StackingEvent) -> bool,
) -> (Result<Vec<std::path::PathBuf>, StackingError>, usize) {
    let gate = Arc::new(Gate::default());
    let cancellation = CancellationFlag::new();
    let sink = Arc::clone(&gate);
    let context = StackingContext::new(directory, Arc::new(ImageFormatRegistry::portable()))
        .with_max_concurrent_frames(1)
        .with_cancellation(cancellation.clone())
        .with_report(move |event| {
            if gate_on(&event) {
                sink.enter();
            }
        });
    let parent = directory.to_path_buf();
    let run = std::thread::spawn(move || {
        StackingRun::perform(&parent, None, context, |context| step.run(&frames, context))
    });
    gate.wait_for_start();
    cancellation.cancel();
    gate.release();
    let result = run.join().expect("the run");
    (result, gate.count())
}

#[test]
fn the_star_search_of_the_alignment_stops_when_the_run_is_cancelled() {
    let input = TempDir::new();
    let parent = TempDir::new();
    let blank = ImageBuffer::filled(16, 16, 1, 0.1).expect("an image");
    let frames = write_frames(&vec![blank; 40], input.path());

    // One frame at a time: the first one parks in its star report, the others wait for its slot.
    let (result, entered) =
        cancelled_run(AlignmentStep::default(), frames, parent.path(), |event| {
            matches!(event, StackingEvent::StarsDetected { .. })
        });

    assert_eq!(result, Err(StackingError::Cancelled));
    // The frame in flight when the run was cancelled, none after it.
    assert_eq!(entered, 1);
}

#[test]
fn the_resampling_pass_of_the_alignment_stops_when_the_run_is_cancelled() {
    let input = TempDir::new();
    let parent = TempDir::new();
    // Twelve stars spread over the frame; the frames are copies of one scene, so every one of them is "the reference".
    let stars: Vec<SceneStar> = (0..12)
        .map(|index| {
            (
                20.0 + 18.0 * f64::from(index),
                30.0 + f64::from(index * 37 % 120),
                0.5,
            )
        })
        .collect();
    let scene = render(&stars, 1, 1.8);
    let frames = write_frames(&vec![scene; 40], input.path());
    let step = AlignmentStep {
        reference: Some(frames[0].clone()),
        ..AlignmentStep::default()
    };

    // The first frame parks in its alignment report, in the second pass; the frames after it are never started.
    let (result, entered) = cancelled_run(step, frames, parent.path(), |event| {
        matches!(event, StackingEvent::Aligned(_))
    });

    assert_eq!(result, Err(StackingError::Cancelled));
    assert_eq!(entered, 1);
}
