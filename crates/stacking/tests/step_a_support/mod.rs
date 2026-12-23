//! Helpers of the tests of the calibration, debayer, RAW and master-frame steps (SIDEREA-247, `step_*` files of agent A).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::error::StackingError;
use stack_stacking::step::{StackingContext, StackingEvent, StackingRun};

/// A folder of its own under the system's temporary folder, removed when dropped (Swift: `makeTestDirectory`).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-step-a-tests-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn image(width: usize, height: usize, channels: usize, pixels: Vec<f32>) -> ImageBuffer {
    ImageBuffer::new(width, height, channels, pixels).expect("a valid image")
}

pub fn filled(width: usize, height: usize, channels: usize, value: f32) -> ImageBuffer {
    ImageBuffer::filled(width, height, channels, value).expect("a valid image")
}

/// `image` with the given metadata.
pub fn with(image: ImageBuffer, metadata: ImageMetadata) -> ImageBuffer {
    image.with_metadata(metadata)
}

pub fn bayer(pattern: BayerPattern) -> ImageMetadata {
    ImageMetadata {
        bayer_pattern: Some(pattern),
        ..ImageMetadata::default()
    }
}

pub fn exposure(seconds: f64) -> ImageMetadata {
    ImageMetadata {
        exposure_time: Some(seconds),
        ..ImageMetadata::default()
    }
}

pub fn typed(frame_type: FrameType) -> ImageMetadata {
    ImageMetadata {
        frame_type: Some(frame_type),
        ..ImageMetadata::default()
    }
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

pub fn write_fits(image: &ImageBuffer, path: &Path) {
    FitsWriter.write(image, path).expect("a FITS file");
}

/// What a run reported, in order.
#[derive(Clone, Default)]
pub struct Events(Arc<Mutex<Vec<StackingEvent>>>);

impl Events {
    pub fn all(&self) -> Vec<StackingEvent> {
        self.0.lock().expect("the event list").clone()
    }

    pub fn record(&self, event: StackingEvent) {
        self.0.lock().expect("the event list").push(event);
    }

    /// The frames reported as skipped, in the order of the events.
    pub fn skipped(&self) -> Vec<(PathBuf, String)> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Skipped { frame, reason } => {
                    Some((frame, reason.english().to_string()))
                }
                _ => None,
            })
            .collect()
    }

    /// Whether a step finished with its files taken from the cache.
    pub fn any_reused(&self) -> bool {
        self.all()
            .iter()
            .any(|event| matches!(event, StackingEvent::StepFinished { reused: true, .. }))
    }

    /// The messages of the log, English.
    pub fn messages(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Message(text) => Some(text.english().to_string()),
                _ => None,
            })
            .collect()
    }
}

/// A context for `formats` in `working_directory` that records its events into `events`.
pub fn context_with(
    working_directory: &Path,
    formats: ImageFormatRegistry,
    events: &Events,
) -> StackingContext {
    let events = events.clone();
    StackingContext::new(working_directory, Arc::new(formats))
        .with_report(move |event| events.record(event))
}

/// Swift: `StackingRun.perform(in:)`: a run in a fresh working directory under `parent` that is removed afterwards; `body` gets the
/// context, which records its events into `events`.
pub fn perform<T>(
    parent: &Path,
    formats: ImageFormatRegistry,
    events: &Events,
    body: impl FnOnce(&StackingContext) -> Result<T, StackingError>,
) -> Result<T, StackingError> {
    let context = context_with(parent, formats, events);
    StackingRun::perform(parent, None, context, body)
}

/// The same with the portable formats (FITS and XISF) and a throw-away event list.
pub fn perform_portable<T>(
    parent: &Path,
    body: impl FnOnce(&StackingContext) -> Result<T, StackingError>,
) -> Result<T, StackingError> {
    perform(
        parent,
        ImageFormatRegistry::portable(),
        &Events::default(),
        body,
    )
}

/// Swift: `StackingRun.perform(cacheDirectory:)`: a run whose steps live in `cache`, which outlives it.
pub fn perform_cached<T>(
    parent: &Path,
    cache: &Path,
    formats: ImageFormatRegistry,
    events: &Events,
    body: impl FnOnce(&StackingContext) -> Result<T, StackingError>,
) -> Result<T, StackingError> {
    let context = context_with(parent, formats, events);
    StackingRun::perform(parent, Some(cache), context, body)
}
