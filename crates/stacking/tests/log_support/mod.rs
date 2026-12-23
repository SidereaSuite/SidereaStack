//! Helpers of the run log tests (`tests/log_*.rs`).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use stack_core::{BayerPattern, ImageMetadata};
use stack_stacking::stacking_log::{LogClock, StackingLog};
use stack_stacking::time::{CaptureTime, Zone};
use stack_stacking::{FrameGroup, FrameInfo, SessionFrame, StackingSession};

/// A folder of its own under the system's temporary folder, removed when dropped (Swift: `makeTestDirectory`).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-log-tests-{}-{}",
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

/// A clock the test moves by hand.
#[derive(Clone)]
pub struct FakeClock(Arc<Mutex<f64>>);

impl FakeClock {
    pub fn new(start: f64) -> FakeClock {
        FakeClock(Arc::new(Mutex::new(start)))
    }

    pub fn advance(&self, seconds: f64) {
        *self.0.lock().unwrap() += seconds;
    }

    pub fn now(&self) -> f64 {
        *self.0.lock().unwrap()
    }

    pub fn clock(&self) -> LogClock {
        let clock = self.clone();
        Box::new(move || clock.now())
    }
}

pub fn utc() -> Zone {
    Zone::utc()
}

/// 2026-10-28 14:03:12 UTC.
pub fn start() -> f64 {
    CaptureTime::parse("2026-10-28T14:03:12").expect("a date") as f64
}

pub fn fixed_log(at: f64, zone: Zone) -> StackingLog {
    StackingLog::new(Box::new(move || at), zone)
}

pub fn frame(
    name: &str,
    exposure: f64,
    gain: Option<f64>,
    temperature: Option<f64>,
    filter: Option<&str>,
) -> SessionFrame {
    frame_sized(name, exposure, gain, temperature, filter, 6248, 4176)
}

pub fn frame_sized(
    name: &str,
    exposure: f64,
    gain: Option<f64>,
    temperature: Option<f64>,
    filter: Option<&str>,
    width: usize,
    height: usize,
) -> SessionFrame {
    SessionFrame::new(
        format!("/data/{name}"),
        FrameInfo {
            width,
            height,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: Some(exposure),
                gain,
                sensor_temperature: temperature,
                filter: filter.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

pub fn plain_frame(name: &str, exposure: f64, filter: Option<&str>) -> SessionFrame {
    frame(name, exposure, None, None, filter)
}

/// Two lights and two flats of one filter, like the Swift tests' `session`.
pub fn session() -> StackingSession {
    let mut session = StackingSession::new();
    for name in ["light1.fits", "light2.fits"] {
        session.restore(
            frame(name, 180.0, Some(100.0), Some(-10.0), Some("L")),
            FrameGroup::Lights,
        );
    }
    session.restore(
        frame("flat1.fits", 1.5, Some(100.0), None, Some("L")),
        FrameGroup::Flats,
    );
    session.restore(
        frame("flat2.fits", 1.56, Some(100.0), None, Some("L")),
        FrameGroup::Flats,
    );
    session
}

/// The lines of a rendered log with runs of spaces collapsed, so a test does not depend on column widths.
pub fn lines_of(text: &str) -> Vec<String> {
    text.split('\n')
        .map(|line| {
            line.split(' ')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

pub fn path(name: &str) -> PathBuf {
    PathBuf::from(format!("/data/{name}"))
}
