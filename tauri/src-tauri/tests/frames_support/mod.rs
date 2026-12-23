//! Helpers of the tests of the Frames step (SIDEREA-257): temp folders, tiny synthetic FITS frames and masters. Nothing here touches
//! the user's data: every path lives under the system's temporary folder and is removed when the test ends.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use stack_app_lib::frames::{FramesEvent, FramesState};
use stack_core::{FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageWriter};
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder};

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-frames-tests-{}-{}",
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

/// What a frame says in its header.
#[derive(Clone)]
pub struct Spec {
    pub frame_type: Option<FrameType>,
    pub exposure: Option<f64>,
    pub filter: Option<&'static str>,
    pub date_obs: Option<String>,
    pub gain: Option<f64>,
    pub width: usize,
    pub height: usize,
    pub value: f32,
}

impl Spec {
    pub fn of(frame_type: FrameType) -> Spec {
        Spec {
            frame_type: Some(frame_type),
            exposure: Some(30.0),
            filter: None,
            date_obs: None,
            gain: None,
            width: 8,
            height: 6,
            value: 0.1,
        }
    }

    pub fn light() -> Spec {
        Spec::of(FrameType::Light)
    }

    pub fn dark() -> Spec {
        Spec::of(FrameType::Dark)
    }

    pub fn flat() -> Spec {
        Spec::of(FrameType::Flat)
    }

    pub fn bias() -> Spec {
        Spec::of(FrameType::Bias)
    }

    pub fn exposure(mut self, seconds: f64) -> Spec {
        self.exposure = Some(seconds);
        self
    }

    pub fn filter(mut self, filter: &'static str) -> Spec {
        self.filter = Some(filter);
        self
    }

    pub fn night(mut self, date_obs: &str) -> Spec {
        self.date_obs = Some(date_obs.to_string());
        self
    }

    pub fn size(mut self, width: usize, height: usize) -> Spec {
        self.width = width;
        self.height = height;
        self
    }

    fn metadata(&self) -> ImageMetadata {
        ImageMetadata {
            exposure_time: self.exposure,
            frame_type: self.frame_type,
            filter: self.filter.map(str::to_string),
            date_obs: self.date_obs.clone(),
            gain: self.gain,
            ..ImageMetadata::default()
        }
    }
}

pub fn write_frame(folder: &Path, name: &str, spec: &Spec) -> PathBuf {
    std::fs::create_dir_all(folder).expect("a frame folder");
    let path = folder.join(name);
    let image = ImageBuffer::filled(spec.width, spec.height, 1, spec.value)
        .expect("an image")
        .with_metadata(spec.metadata());
    FitsWriter.write(&image, &path).expect("a FITS frame");
    path
}

/// A finished master (`MASTER = T`) of a kind, for the library.
pub fn write_master(
    folder: &Path,
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
) -> PathBuf {
    std::fs::create_dir_all(folder).expect("a master folder");
    let path = folder.join(name);
    let mut cards = BTreeMap::new();
    cards.insert("MASTER".to_string(), "T".to_string());
    let metadata = ImageMetadata {
        frame_type: Some(frame_type),
        exposure_time: Some(120.0),
        gain: Some(100.0),
        filter: filter.map(str::to_string),
        header_cards: cards,
        ..ImageMetadata::default()
    };
    let image = ImageBuffer::filled(4, 4, 1, 0.2)
        .expect("an image")
        .with_metadata(metadata);
    FitsWriter.write(&image, &path).expect("a FITS master");
    path
}

/// A new project folder (`<root>/<name>`) and the state following it.
pub fn project(root: &TempDir, name: &str) -> (PathBuf, Arc<FramesState>) {
    project_in(root, name, Zone::utc())
}

/// The same, with `zone` as the one a project is read in when its manifest names none.
pub fn project_in(root: &TempDir, name: &str, zone: Zone) -> (PathBuf, Arc<FramesState>) {
    let folder = root.join(name);
    let project_folder = ProjectFolder::new(&folder);
    FrameProject::create(&project_folder, name, &NoBookmarks).expect("a project");
    forget_zone(&project_folder);
    let state = Arc::new(FramesState::new(root.join("DefaultMasters"), zone));
    state.follow(Some(&folder)).expect("the project opens");
    (folder, state)
}

/// Takes the zone out of a manifest, the way a manifest of an older project names none.
pub fn forget_zone(folder: &ProjectFolder) {
    let path = folder.manifest_url();
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("a manifest")).expect("JSON");
    manifest
        .as_object_mut()
        .expect("an object")
        .remove("timeZone");
    std::fs::write(&path, serde_json::to_vec(&manifest).unwrap()).expect("a manifest");
}

/// The events a state sent, collected for the test.
#[derive(Clone, Default)]
pub struct Events(pub Arc<Mutex<Vec<FramesEvent>>>);

impl Events {
    pub fn sink(&self) -> Arc<dyn Fn(FramesEvent) + Send + Sync> {
        let events = Arc::clone(&self.0);
        Arc::new(move |event| events.lock().unwrap().push(event))
    }

    pub fn all(&self) -> Vec<FramesEvent> {
        self.0.lock().unwrap().clone()
    }
}

/// Adds the files and waits until the import has ended.
pub fn add_and_wait(state: &Arc<FramesState>, paths: Vec<PathBuf>, events: &Events) {
    state
        .add_frames(paths, events.sink())
        .expect("the import starts");
    state.wait_for_import();
}
