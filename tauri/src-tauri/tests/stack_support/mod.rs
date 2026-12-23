//! Helpers of the tests of the Stack step (SIDEREA-259): temp folders and small synthetic star fields. Nothing here touches the user's data:
//! every path lives under the system's temporary folder and is removed when the test ends.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use stack_app_lib::stack::host::StoreHost;
use stack_app_lib::stack::run::{Emit, ResultOpener};
use stack_core::{FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::{
    FrameProject, NoBookmarks, ProjectFolder, StackingSession, UnrecognizedFrames,
};

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-stack-tests-{}-{}",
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

pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 96;
const SHIFTS: [(f64, f64); 6] = [
    (0.0, 0.0),
    (1.2, -0.8),
    (-1.5, 1.1),
    (0.7, 1.6),
    (-0.9, -1.3),
    (2.0, 0.4),
];

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
}

/// A star field with 14 stars (a light) or noise alone (a dark), shifted a little so the alignment has work to do.
pub fn frame(frame_type: FrameType, date_obs: &str, shift: (f64, f64), seed: u64) -> ImageBuffer {
    let mut star_random = Random(3);
    let stars: Vec<(f64, f64, f32)> = (0..14)
        .map(|_| {
            (
                10.0 + star_random.next() * (WIDTH - 20) as f64,
                10.0 + star_random.next() * (HEIGHT - 20) as f64,
                (0.2 + 0.5 * star_random.next()) as f32,
            )
        })
        .collect();
    let mut random = Random(seed);
    let mut pixels = vec![0f32; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut signal = 0.0_f32;
            if frame_type == FrameType::Light {
                signal = 0.12;
                for (star_x, star_y, amplitude) in &stars {
                    let dx = x as f64 - (star_x + shift.0);
                    let dy = y as f64 - (star_y + shift.1);
                    if dx.abs() < 8.0 && dy.abs() < 8.0 {
                        signal +=
                            amplitude * (-(dx * dx + dy * dy) / (2.0 * 1.5 * 1.5)).exp() as f32;
                    }
                }
            }
            pixels[y * WIDTH + x] = 0.06 + signal + 0.02 * (random.next() - 0.5) as f32;
        }
    }
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        frame_type: Some(frame_type),
        date_obs: Some(date_obs.to_string()),
        ..ImageMetadata::default()
    };
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels)
        .expect("an image")
        .with_metadata(metadata)
}

/// Writes `lights` lights and `darks` darks below `root/frames` and the project into `root/Project`.
pub fn project_folder(root: &Path, lights: usize, darks: usize) -> (ProjectFolder, FrameProject) {
    let directory = root.join("frames");
    std::fs::create_dir_all(&directory).expect("a frames folder");
    let mut urls: Vec<PathBuf> = Vec::new();
    let mut write = |image: &ImageBuffer, name: String| {
        let path = directory.join(name);
        FitsWriter.write(image, &path).expect("a FITS frame");
        urls.push(path);
    };
    for index in 0..lights {
        write(
            &frame(
                FrameType::Light,
                &format!("2026-04-20T22:{index:02}:00"),
                SHIFTS[index % SHIFTS.len()],
                10 + index as u64,
            ),
            format!("light-{index}.fits"),
        );
    }
    for index in 0..darks {
        write(
            &frame(
                FrameType::Dark,
                &format!("2026-04-20T18:00:{index:02}"),
                (0.0, 0.0),
                300 + index as u64,
            ),
            format!("dark-{index}.fits"),
        );
    }
    let mut project = FrameProject::new("Stack Test");
    let scan = StackingSession::scan(
        &urls,
        &Default::default(),
        UnrecognizedFrames::Unsorted,
        &ImageFormatRegistry::portable(),
    );
    project.merge(&scan);
    let folder = ProjectFolder::new(root.join("Project"));
    project.write(&folder, &NoBookmarks).expect("the manifest");
    (folder, project)
}

pub fn host(root: &Path, lights: usize, darks: usize) -> (Arc<StoreHost>, ProjectFolder) {
    let (folder, project) = project_folder(root, lights, darks);
    (Arc::new(StoreHost::new(folder.clone(), project)), folder)
}

/// The events a run sent to the window.
#[derive(Clone, Default)]
pub struct Events(pub Arc<Mutex<Vec<(String, Value)>>>);

impl Events {
    pub fn emit(&self) -> Emit {
        let events = Arc::clone(&self.0);
        Arc::new(move |name, value| events.lock().unwrap().push((name.to_string(), value)))
    }

    pub fn all(&self) -> Vec<Value> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|(_, value)| value.clone())
            .collect()
    }

    pub fn phases(&self) -> Vec<String> {
        let mut phases: Vec<String> = Vec::new();
        for value in self.all() {
            let phase = value["phase"].as_str().unwrap_or("").to_string();
            if phases.last() != Some(&phase) {
                phases.push(phase);
            }
        }
        phases
    }
}

/// Opens nothing but remembers what it was asked to open.
/// A result that was opened: its file, its title and the size of the picture.
pub type OpenedResult = (PathBuf, String, (usize, usize));

#[derive(Clone, Default)]
pub struct RecordingOpener(pub Arc<Mutex<Vec<OpenedResult>>>);

impl ResultOpener for RecordingOpener {
    fn open(&self, image: ImageBuffer, file: Option<&Path>, title: &str) -> Option<Value> {
        self.0.lock().unwrap().push((
            file.map(Path::to_path_buf).unwrap_or_default(),
            title.to_string(),
            (image.width(), image.height()),
        ));
        Some(serde_json::json!({"title": title}))
    }
}

/// The files below `folder`, recursively, as paths relative to it.
pub fn files_below(folder: &Path) -> Vec<String> {
    fn walk(folder: &Path, root: &Path, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, found);
            } else {
                found.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut found = Vec::new();
    walk(folder, folder, &mut found);
    found.sort();
    found
}
