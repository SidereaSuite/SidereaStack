//! Ports of `StackingRunTests.swift`: the frame loop of `StackingContext::process_frames`, the working directory of
//! `StackingRun::perform`, progress, cancellation and the full-disk error.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::TempDir;
use stack_core::ImageBuffer;
use stack_io::{
    FitsReader, FitsWriter, ImageFileError, ImageFormatRegistry, ImageReader, ImageWriter,
};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::step::{StackingContext, StackingEvent, StackingRun, StackingStep};

#[derive(Debug)]
struct DoublingStep;

impl StackingStep for DoublingStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        "double".to_string()
    }

    fn name(&self) -> String {
        "Double".to_string()
    }

    fn log_name(&self) -> String {
        "Double".to_string()
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        context.process_frames(frames, self, |_, image| Ok(doubled(image)))
    }
}

fn doubled(image: ImageBuffer) -> ImageBuffer {
    let metadata = image.metadata.clone();
    let pixels = image.pixels().iter().map(|value| value * 2.0).collect();
    ImageBuffer::new(image.width(), image.height(), image.channel_count(), pixels)
        .expect("same geometry")
        .with_metadata(metadata)
}

fn write_frames(values: impl IntoIterator<Item = f32>, directory: &Path) -> Vec<PathBuf> {
    values
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            let path = directory.join(format!("frame{index}.fits"));
            FitsWriter
                .write(
                    &ImageBuffer::filled(1, 1, 1, value).expect("a pixel"),
                    &path,
                )
                .expect("a frame");
            path
        })
        .collect()
}

fn first_pixel(path: &Path) -> f32 {
    FitsReader.read(path).expect("a readable frame").pixels()[0]
}

fn context(max_concurrent_frames: usize) -> (StackingContext, Arc<Mutex<Vec<StackingEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let context = StackingContext::new(".", Arc::new(ImageFormatRegistry::portable()))
        .with_max_concurrent_frames(max_concurrent_frames)
        .with_report(move |event| sink.lock().expect("events").push(event));
    (context, events)
}

fn skipped(events: &Arc<Mutex<Vec<StackingEvent>>>) -> Vec<PathBuf> {
    events
        .lock()
        .expect("events")
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Skipped { frame, .. } => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

fn entries(folder: &Path) -> usize {
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

#[test]
fn skips_unreadable_frames_and_keeps_the_order_of_the_rest() {
    let input = TempDir::new();
    let mut frames = write_frames([1.0, 2.0, 3.0], input.path());
    let broken = input.join("broken.fits");
    std::fs::write(&broken, b"not a fits file").expect("a file");
    frames.insert(1, broken.clone());
    let (context, events) = context(2);

    let values = StackingRun::perform(input.path(), None, context, |context| {
        Ok(DoublingStep
            .run(&frames, context)?
            .iter()
            .map(|file| first_pixel(file))
            .collect::<Vec<_>>())
    })
    .expect("a run");

    assert_eq!(values, vec![2.0, 4.0, 6.0]);
    assert_eq!(skipped(&events), vec![broken]);
}

#[test]
fn removes_the_working_directory_when_the_run_fails() {
    let parent = TempDir::new();
    let (context, _) = context(2);

    let result: Result<(), StackingError> =
        StackingRun::perform(parent.path(), None, context, |context| {
            std::fs::write(context.working_directory.join("partial.fits"), b"").expect("a file");
            Err(StackingError::NoFrames)
        });

    assert_eq!(result, Err(StackingError::NoFrames));
    assert_eq!(entries(parent.path()), 0);
}

#[test]
fn aborts_with_cancelled_and_cleans_up_when_the_run_is_cancelled() {
    let input = TempDir::new();
    let parent = TempDir::new();
    let frame_count = 30;
    let frames = write_frames((0..frame_count).map(|value| value as f32), input.path());
    let entered = Arc::new(AtomicUsize::new(0));
    let working_directory = Arc::new(Mutex::new(None));
    let flag = CancellationFlag::new();
    let (context, _) = context(2);
    let context = context.with_cancellation(flag.clone());

    let canceller = {
        let entered = Arc::clone(&entered);
        let flag = flag.clone();
        std::thread::spawn(move || {
            // Cancel as soon as the first frame has reached the transform instead of waiting a fixed time.
            let mut waits = 0;
            while entered.load(Ordering::SeqCst) == 0 && waits < 1000 {
                std::thread::sleep(Duration::from_millis(5));
                waits += 1;
            }
            flag.cancel();
        })
    };
    let result = StackingRun::perform(parent.path(), None, context, |context| {
        *working_directory.lock().expect("directory") = Some(context.working_directory.clone());
        context.process_frames(&frames, &DoublingStep, |_, image| {
            entered.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(20));
            Ok(image)
        })
    });
    canceller.join().expect("the canceller");

    assert_eq!(result, Err(StackingError::Cancelled));
    assert!(entered.load(Ordering::SeqCst) < frame_count);
    let directory = working_directory
        .lock()
        .expect("directory")
        .clone()
        .expect("the body ran");
    assert!(!directory.exists());
    assert_eq!(entries(parent.path()), 0);
}

#[test]
fn ends_with_cancelled_instead_of_skipping_when_the_transform_is_cancelled() {
    let input = TempDir::new();
    let frames = write_frames([0.0, 1.0, 2.0], input.path());
    let (context, events) = context(2);

    let result = StackingRun::perform(input.path(), None, context, |context| {
        context.process_frames(&frames, &DoublingStep, |_, _| Err(StackingError::Cancelled))
    });

    assert_eq!(result, Err(StackingError::Cancelled));
    assert!(skipped(&events).is_empty());
}

#[test]
fn ends_the_run_with_the_disk_full_error_instead_of_skipping_every_frame() {
    let input = TempDir::new();
    let frames = write_frames((0..6).map(|value| value as f32), input.path());
    let (context, events) = context(2);
    let full = StackingError::File(ImageFileError::OutOfSpace("full.fits".to_string()));

    let result = StackingRun::perform(input.path(), None, context, |context| {
        context.process_frames(&frames, &DoublingStep, |_, _| Err(full.clone()))
    });

    assert_eq!(result, Err(full));
    assert!(skipped(&events).is_empty());
}

#[test]
fn reports_progress_from_zero_to_total_counting_skipped_frames() {
    let input = TempDir::new();
    let mut frames = write_frames([1.0, 2.0, 3.0], input.path());
    let broken = input.join("broken.fits");
    std::fs::write(&broken, b"not a fits file").expect("a file");
    frames.insert(1, broken);
    let (context, events) = context(2);

    StackingRun::perform(input.path(), None, context, |context| {
        DoublingStep.run(&frames, context)
    })
    .expect("a run");

    let progress: Vec<(String, usize, usize)> = events
        .lock()
        .expect("events")
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Progress {
                step,
                completed,
                total,
                ..
            } => Some((step.clone(), *completed, *total)),
            _ => None,
        })
        .collect();
    assert_eq!(
        progress.iter().map(|entry| entry.1).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4]
    );
    assert!(
        progress
            .iter()
            .all(|(step, _, total)| *total == 4 && step == "Double")
    );
}

#[test]
fn never_runs_more_transforms_at_once_than_max_concurrent_frames() {
    let input = TempDir::new();
    let frames = write_frames((0..8).map(|value| value as f32), input.path());
    let (context, _) = context(2);
    let running = Arc::new(Mutex::new((0_usize, 0_usize)));

    StackingRun::perform(input.path(), None, context, |context| {
        context.process_frames(&frames, &DoublingStep, |_, image| {
            {
                let mut state = running.lock().expect("state");
                state.0 += 1;
                state.1 = state.1.max(state.0);
            }
            std::thread::sleep(Duration::from_millis(30));
            running.lock().expect("state").0 -= 1;
            Ok(image)
        })
    })
    .expect("a run");

    let peak = running.lock().expect("state").1;
    assert!(peak <= 2, "peak {peak}");
    assert!(peak > 1, "peak {peak}");
}

#[test]
fn removes_the_working_directory_after_a_successful_run() {
    let parent = TempDir::new();
    let (context, _) = context(2);
    let working_directory = Arc::new(Mutex::new(None));

    let result = StackingRun::perform(parent.path(), None, context, |context| {
        *working_directory.lock().expect("directory") = Some(context.working_directory.clone());
        std::fs::write(context.working_directory.join("partial.fits"), b"").expect("a file");
        Ok(42)
    });

    assert_eq!(result, Ok(42));
    let directory = working_directory
        .lock()
        .expect("directory")
        .clone()
        .expect("the body ran");
    assert!(!directory.exists());
    assert_eq!(entries(parent.path()), 0);
}

#[test]
fn keeps_a_cache_directory_after_the_run() {
    let parent = TempDir::new();
    let cache = parent.join("cache");
    let (context, _) = context(2);

    StackingRun::perform(parent.path(), Some(&cache), context, |context| {
        std::fs::write(context.working_directory.join("kept.fits"), b"").expect("a file");
        Ok(())
    })
    .expect("a run");

    assert!(cache.join("kept.fits").exists());
}

#[test]
fn returns_no_files_and_reports_zero_progress_for_an_empty_frame_list() {
    let parent = TempDir::new();
    let (context, events) = context(2);

    let outputs = StackingRun::perform(parent.path(), None, context, |context| {
        DoublingStep.run(&[], context)
    })
    .expect("a run");

    assert!(outputs.is_empty());
    assert_eq!(
        *events.lock().expect("events"),
        vec![StackingEvent::Progress {
            step: "Double".to_string(),
            log_name: "Double".to_string(),
            completed: 0,
            total: 0
        }]
    );
}

#[test]
fn returns_no_files_without_failing_when_every_frame_is_unreadable() {
    let input = TempDir::new();
    let broken: Vec<PathBuf> = (0..2)
        .map(|index| {
            let path = input.join(&format!("broken{index}.fits"));
            std::fs::write(&path, b"not a fits file").expect("a file");
            path
        })
        .collect();
    let (context, events) = context(2);

    let outputs = StackingRun::perform(input.path(), None, context, |context| {
        DoublingStep.run(&broken, context)
    })
    .expect("a run");

    assert!(outputs.is_empty());
    let mut found = skipped(&events);
    found.sort();
    assert_eq!(found, broken);
}

#[test]
fn writes_frames_with_the_same_name_from_different_folders_to_different_files() {
    let first = TempDir::new();
    let second = TempDir::new();
    let frames: Vec<PathBuf> = [(&first, 1.0), (&second, 2.0)]
        .iter()
        .flat_map(|(folder, value)| write_frames([*value], folder.path()))
        .collect();
    assert_eq!(frames[0].file_name(), frames[1].file_name());
    let parent = TempDir::new();
    let (context, _) = context(2);

    let (outputs, values) = StackingRun::perform(parent.path(), None, context, |context| {
        let outputs = DoublingStep.run(&frames, context)?;
        let values = outputs
            .iter()
            .map(|file| first_pixel(file))
            .collect::<Vec<_>>();
        Ok((outputs, values))
    })
    .expect("a run");

    assert_eq!(outputs.len(), 2);
    assert_ne!(outputs[0], outputs[1]);
    assert_eq!(values, vec![2.0, 4.0]);
}
