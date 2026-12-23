//! Helpers of the alignment tests (SIDEREA-247): the seeded generator and the scene renderer of `AlignmentTests.swift`, a
//! temporary folder and frame files.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use stack_core::{ImageBuffer, Star};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::step::{StackingContext, StackingEvent};

/// A folder of its own under the system's temporary folder, removed when dropped (Swift: `makeTestDirectory`).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-align-tests-{}-{}",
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

/// Deterministic uniform numbers in 0..<1 (seeded LCG), so scenes are identical on every run and platform.
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    pub fn next(&mut self) -> f64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    pub fn gaussian(&mut self) -> f32 {
        let first = self.next();
        let second = self.next();
        ((-2.0 * first.ln()).sqrt() * (2.0 * std::f64::consts::PI * second).cos()) as f32
    }
}

pub fn star(x: f64, y: f64, flux: f32, peak: f32, fwhm: f32) -> Star {
    Star {
        x,
        y,
        flux,
        peak,
        fwhm,
        elongation: 1.0,
        snr: 0.0,
        angle: 0.0,
        is_large: false,
    }
}

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 192;

/// A star of a rendered scene: position and peak amplitude.
pub type SceneStar = (f64, f64, f32);

/// Gaussian stars on a flat sky with noise, in three channels (a debayered frame).
pub fn render(stars: &[SceneStar], noise_seed: u64, sigma: f64) -> ImageBuffer {
    let mut random = Random::new(noise_seed);
    let mut pixels = vec![0.0_f32; WIDTH * HEIGHT * 3];
    for pixel in pixels.iter_mut() {
        *pixel = 0.1 + 0.003 * random.gaussian();
    }
    for &(star_x, star_y, amplitude) in stars {
        let y_range = (star_y as i64 - 9).max(0)..=(star_y as i64 + 9).min(HEIGHT as i64 - 1);
        for y in y_range {
            for x in (star_x as i64 - 9).max(0)..=(star_x as i64 + 9).min(WIDTH as i64 - 1) {
                let (dx, dy) = (x as f64 - star_x, y as f64 - star_y);
                let value = amplitude * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() as f32;
                for channel in 0..3 {
                    pixels[channel * WIDTH * HEIGHT + y as usize * WIDTH + x as usize] += value;
                }
            }
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, 3, pixels).expect("an image")
}

/// Writes the images as `frame0.fits`, `frame1.fits`, … into `directory`.
pub fn write_frames(images: &[ImageBuffer], directory: &Path) -> Vec<PathBuf> {
    images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let path = directory.join(format!("frame{index}.fits"));
            FitsWriter.write(image, &path).expect("a frame");
            path
        })
        .collect()
}

/// A context over the portable formats that records every event.
pub fn recording_context(
    working_directory: &Path,
) -> (StackingContext, Arc<Mutex<Vec<StackingEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let context =
        StackingContext::new(working_directory, Arc::new(ImageFormatRegistry::portable()))
            .with_report(move |event| sink.lock().expect("events").push(event));
    (context, events)
}

pub fn collected(events: &Arc<Mutex<Vec<StackingEvent>>>) -> Vec<StackingEvent> {
    events.lock().expect("events").clone()
}
