//! Helpers of the pipeline tests (SIDEREA-247): a session from files like Swift's `StackingSession.add`, and a synthetic night
//! (lights with shifted stars, darks and flats as RGGB mosaics) like the ones the Swift pipeline tests write.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::cancellation::CancellationFlag;
use stack_stacking::error::StackingError;
use stack_stacking::stacking_pipeline::{BuiltMaster, StackedResult, StackingPipeline};
use stack_stacking::stacking_session::SessionFrame;
use stack_stacking::stacking_settings::{StackingSettings, TrailRemoval};
use stack_stacking::step::{EventSink, StackingEvent};
use stack_stacking::{FrameGroup, StackingSession};

/// Reads the header of every file and sorts it into its group by IMAGETYP (a frame that names none is a light).
pub fn session_of(files: &[PathBuf]) -> StackingSession {
    let formats = ImageFormatRegistry::portable();
    let mut session = StackingSession::new();
    for file in files {
        let info = StackingSession::read_info(file, &formats).expect("a readable frame");
        let group = match info.metadata.frame_type {
            Some(FrameType::Dark | FrameType::DarkFlat) => FrameGroup::Darks,
            Some(FrameType::Flat) => FrameGroup::Flats,
            Some(FrameType::Bias) => FrameGroup::Bias,
            _ => FrameGroup::Lights,
        };
        session.restore(SessionFrame::new(file.clone(), info), group);
    }
    session
}

/// The same pseudo random numbers as Swift's `SceneRandom`: a seeded linear congruential generator.
pub struct SceneRandom(pub u64);

impl SceneRandom {
    pub fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
}

pub const WIDTH: usize = 96;
pub const HEIGHT: usize = 72;
pub const BIAS_LEVEL: f32 = 0.05;
pub const SHIFTS: [(f64, f64); 5] = [
    (0.0, 0.0),
    (2.5, -1.5),
    (-3.0, 2.0),
    (1.0, 3.5),
    (-2.0, -2.5),
];

#[derive(Clone, Copy)]
pub struct SceneStar {
    pub x: f64,
    pub y: f64,
    pub amplitude: f32,
}

/// The star field shared by every scene.
pub fn stars() -> Vec<SceneStar> {
    let mut random = SceneRandom(3);
    (0..16)
        .map(|_| SceneStar {
            x: 12.0 + random.next() * (WIDTH - 24) as f64,
            y: 12.0 + random.next() * (HEIGHT - 24) as f64,
            amplitude: (0.2 + 0.5 * random.next()) as f32,
        })
        .collect()
}

/// A raw RGGB mosaic: Gaussian stars on a sky, seen through a vignetting flat field, plus bias and dark signal.
pub fn mosaic(stars: &[SceneStar], frame_type: FrameType, exposure: f64, seed: u64) -> ImageBuffer {
    let mut random = SceneRandom(seed);
    let mut pixels = vec![0f32; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut signal: f32 = match frame_type {
                FrameType::Light => 0.12,
                FrameType::Flat => 0.5,
                _ => 0.0,
            };
            if frame_type == FrameType::Light {
                for star in stars {
                    let dx = x as f64 - star.x;
                    let dy = y as f64 - star.y;
                    if dx.abs() < 8.0 && dy.abs() < 8.0 {
                        signal += star.amplitude
                            * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                    }
                }
            }
            if matches!(frame_type, FrameType::Light | FrameType::Flat) {
                let dx = x as f64 / WIDTH as f64 - 0.5;
                let dy = y as f64 / HEIGHT as f64 - 0.5;
                signal *= (1.0 - 0.5 * (dx * dx + dy * dy)) as f32;
            }
            let dark: f32 = if frame_type == FrameType::Bias {
                0.0
            } else {
                0.01
            };
            pixels[y * WIDTH + x] =
                BIAS_LEVEL + dark + signal + 0.02 * (random.next() - 0.5) as f32;
        }
    }
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(exposure),
        frame_type: Some(frame_type),
        ..ImageMetadata::default()
    };
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .expect("an image")
        .with_metadata(metadata)
}

/// Writes the images as `frame<N>.fits` into `directory` and returns the files.
pub fn write_frames(images: &[ImageBuffer], directory: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(directory).expect("a folder");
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

/// `count` shifted lights, each seeing the same sky pointed a little differently.
pub fn write_lights(count: usize, directory: &Path) -> Vec<PathBuf> {
    let field = stars();
    let images: Vec<ImageBuffer> = (0..count)
        .map(|index| {
            let shift = SHIFTS[index];
            let shifted: Vec<SceneStar> = field
                .iter()
                .map(|star| SceneStar {
                    x: star.x + shift.0,
                    y: star.y + shift.1,
                    amplitude: star.amplitude,
                })
                .collect();
            mosaic(&shifted, FrameType::Light, 60.0, 10 + index as u64)
        })
        .collect();
    write_frames(&images, directory)
}

/// A flat-colored frame of any size, written as `name` into `directory`.
pub fn write_flat(
    name: &str,
    directory: &Path,
    width: usize,
    height: usize,
    channels: usize,
    frame_type: FrameType,
) -> PathBuf {
    std::fs::create_dir_all(directory).expect("a folder");
    let path = directory.join(name);
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(60.0),
        frame_type: Some(frame_type),
        ..ImageMetadata::default()
    };
    let image = ImageBuffer::filled(width, height, channels, 0.5)
        .expect("an image")
        .with_metadata(metadata);
    FitsWriter.write(&image, &path).expect("a frame");
    path
}

/// Five shifted lights with three bias, dark and flat frames each, in the folders `lights`, `bias`, `darks` and `flats`, and the
/// session that holds them.
pub fn night_session(root: &Path) -> StackingSession {
    let mut files = write_lights(5, &root.join("lights"));
    for (folder, frame_type, exposure, seed) in [
        ("bias", FrameType::Bias, 0.0, 20),
        ("darks", FrameType::Dark, 60.0, 30),
        ("flats", FrameType::Flat, 2.0, 40),
    ] {
        let images: Vec<ImageBuffer> = (0..3)
            .map(|index| mosaic(&[], frame_type, exposure, seed + index))
            .collect();
        files.extend(write_frames(&images, &root.join(folder)));
    }
    session_of(&files)
}

/// What a run reported.
#[derive(Clone, Default)]
pub struct Events(pub std::sync::Arc<std::sync::Mutex<Vec<StackingEvent>>>);

impl Events {
    pub fn sink(&self) -> EventSink {
        let events = std::sync::Arc::clone(&self.0);
        std::sync::Arc::new(move |event| events.lock().expect("events").push(event))
    }

    pub fn all(&self) -> Vec<StackingEvent> {
        self.0.lock().expect("events").clone()
    }

    /// The step names in the order they first reported progress.
    pub fn reported_steps(&self) -> Vec<String> {
        let mut reported: Vec<String> = Vec::new();
        for event in self.all() {
            if let StackingEvent::Progress { step, .. } = event
                && reported.last() != Some(&step)
            {
                reported.push(step);
            }
        }
        reported
    }

    /// `step -> reused` for every step that finished.
    pub fn finished(&self) -> std::collections::BTreeMap<String, bool> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::StepFinished { step, reused } => Some((step, reused)),
                _ => None,
            })
            .collect()
    }

    pub fn messages(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Message(text) => Some(text.english().to_string()),
                _ => None,
            })
            .collect()
    }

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
}

/// Runs the pipeline on `session` and returns the one result and what it reported.
pub fn perform(session: &StackingSession, settings: &StackingSettings) -> (StackedResult, Events) {
    let events = Events::default();
    let results = StackingPipeline::run(
        session,
        settings,
        std::sync::Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
    .expect("a run");
    assert_eq!(results.len(), 1);
    (results.into_iter().next().expect("a result"), events)
}

pub fn no_trails() -> StackingSettings {
    StackingSettings {
        trail_removal: TrailRemoval::Off,
        ..StackingSettings::default()
    }
}

/// The FITS files in a step's folder of the cache.
pub fn fits_files(cache: &Path, step: &str) -> Vec<String> {
    std::fs::read_dir(cache.join(step))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.ends_with(".fits"))
                .collect()
        })
        .unwrap_or_default()
}

/// A finished master of `frame_type` (MASTER = T), flat 0.5, of the scene's size.
pub fn write_master(name: &str, directory: &Path, frame_type: FrameType) -> PathBuf {
    std::fs::create_dir_all(directory).expect("a folder");
    let path = directory.join(name);
    let mut metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        frame_type: Some(frame_type),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("MASTER".to_string(), "T".to_string());
    let image = ImageBuffer::filled(WIDTH, HEIGHT, 1, 0.5)
        .expect("an image")
        .with_metadata(metadata);
    FitsWriter.write(&image, &path).expect("a master");
    path
}

/// Like `write_flat` with a filter card, for the flats of `session_without_lights`.
pub fn write_typed(
    name: &str,
    directory: &Path,
    width: usize,
    height: usize,
    channels: usize,
    frame_type: FrameType,
    filter: Option<&str>,
) -> PathBuf {
    std::fs::create_dir_all(directory).expect("a folder");
    let path = directory.join(name);
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(60.0),
        frame_type: Some(frame_type),
        filter: filter.map(str::to_string),
        ..ImageMetadata::default()
    };
    let image = ImageBuffer::filled(width, height, channels, 0.5)
        .expect("an image")
        .with_metadata(metadata);
    FitsWriter.write(&image, &path).expect("a frame");
    path
}

/// Two bias, two darks and two flats (filter L) of the scene's size, no lights.
pub fn session_without_lights(root: &Path) -> StackingSession {
    let mut files = Vec::new();
    for (folder, frame_type) in [
        ("bias", FrameType::Bias),
        ("darks", FrameType::Dark),
        ("flats", FrameType::Flat),
    ] {
        for index in 0..2 {
            let filter = (frame_type == FrameType::Flat).then_some("L");
            files.push(write_typed(
                &format!("{folder}{index}.fits"),
                &root.join(folder),
                WIDTH,
                HEIGHT,
                1,
                frame_type,
                filter,
            ));
        }
    }
    session_of(&files)
}

/// What `StackingPipeline::build_masters` returned and reported.
pub fn build_masters(
    session: &StackingSession,
    settings: &StackingSettings,
) -> (Vec<BuiltMaster>, Events) {
    let events = Events::default();
    let masters = StackingPipeline::build_masters(
        session,
        settings,
        std::sync::Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        events.sink(),
    )
    .expect("masters");
    (masters, events)
}

/// The run's error (the run is expected to fail).
pub fn run_error(session: &StackingSession, settings: &StackingSettings) -> StackingError {
    StackingPipeline::run(
        session,
        settings,
        std::sync::Arc::new(ImageFormatRegistry::portable()),
        &CancellationFlag::new(),
        std::sync::Arc::new(|_| {}),
    )
    .expect_err("a failing run")
}

/// The files of every frame of a session (all groups).
pub fn frames_of(session: &StackingSession) -> Vec<PathBuf> {
    session
        .all_frames()
        .map(|frame| frame.url.clone())
        .collect()
}

/// Five shifted lights with three dark and three flat frames, no bias (the night of Swift's `StackingCacheTests`).
pub fn night_without_bias(root: &Path) -> StackingSession {
    let mut files = write_lights(5, &root.join("lights"));
    for (folder, frame_type, exposure, seed) in [
        ("darks", FrameType::Dark, 60.0, 30),
        ("flats", FrameType::Flat, 2.0, 40),
    ] {
        let images: Vec<ImageBuffer> = (0..3)
            .map(|index| mosaic(&[], frame_type, exposure, seed + index))
            .collect();
        files.extend(write_frames(&images, &root.join(folder)));
    }
    session_of(&files)
}
