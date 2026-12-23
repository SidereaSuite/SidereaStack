//! Helpers of the integration tests (SIDEREA-247, `integ_*`): temporary folders, FITS frames and a run of the step that records
//! its events.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use stack_core::ImageBuffer;
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::integration_step::{IntegrationResult, IntegrationStep};
use stack_stacking::step::{StackingContext, StackingEvent, StackingStep};

/// A folder of its own under the system's temporary folder, removed when dropped (Swift: `makeTestDirectory`).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-integ-tests-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn mono(pixels: Vec<f32>, width: usize, height: usize) -> ImageBuffer {
    ImageBuffer::new(width, height, 1, pixels).expect("a valid image")
}

pub fn rgb(pixels: Vec<f32>, width: usize, height: usize) -> ImageBuffer {
    ImageBuffer::new(width, height, 3, pixels).expect("a valid image")
}

/// Writes `images` as FITS files into `directory`, named frame0.fits, frame1.fits, ... (Swift: `writeFrames`).
pub fn write_frames(images: &[ImageBuffer], directory: &Path) -> Vec<PathBuf> {
    images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let path = directory.join(format!("frame{index}.fits"));
            FitsWriter.write(image, &path).expect("a FITS file");
            path
        })
        .collect()
}

/// What a run of the step reported, in order.
#[derive(Clone, Default)]
pub struct Events(Arc<Mutex<Vec<StackingEvent>>>);

impl Events {
    pub fn all(&self) -> Vec<StackingEvent> {
        self.0.lock().expect("the event list").clone()
    }

    pub fn record(&self, event: StackingEvent) {
        self.0.lock().expect("the event list").push(event);
    }
}

/// A context that records its events; the working directory is unused by the integration.
pub fn context(events: &Events) -> StackingContext {
    let events = events.clone();
    StackingContext::new(
        std::env::temp_dir(),
        Arc::new(ImageFormatRegistry::portable()),
    )
    .with_report(move |event| events.record(event))
}

pub fn integrate(
    urls: &[PathBuf],
    step: &IntegrationStep,
) -> Result<IntegrationResult, StackingError> {
    integrate_with_events(urls, step).0
}

pub fn integrate_with_events(
    urls: &[PathBuf],
    step: &IntegrationStep,
) -> (Result<IntegrationResult, StackingError>, Vec<StackingEvent>) {
    let events = Events::default();
    let result = step.run(urls, &context(&events));
    (result, events.all())
}

pub fn integrate_cancellable(
    urls: &[PathBuf],
    step: &IntegrationStep,
    cancellation: CancellationFlag,
    on_event: impl Fn(&StackingEvent) + Send + Sync + 'static,
) -> (Result<IntegrationResult, StackingError>, Vec<StackingEvent>) {
    let events = Events::default();
    let recorder = events.clone();
    let context = context(&Events::default())
        .with_cancellation(cancellation)
        .with_report(move |event| {
            on_event(&event);
            recorder.record(event);
        });
    let result = step.run(urls, &context);
    (result, events.all())
}

pub fn assert_close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

pub fn skipped_frames(events: &[StackingEvent]) -> Vec<PathBuf> {
    events
        .iter()
        .filter_map(|event| match event {
            StackingEvent::Skipped { frame, .. } => Some(frame.clone()),
            _ => None,
        })
        .collect()
}
