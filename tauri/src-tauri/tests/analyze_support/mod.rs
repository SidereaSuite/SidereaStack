//! Helpers of the tests of the Analyze step (SIDEREA-259): a project in a temp folder with synthetic lights, the store behind the state,
//! and an analyzer that measures what the test says instead of looking at stars. Nothing here touches the user's data.
#![allow(dead_code)]

#[path = "../frames_support/mod.rs"]
pub mod frames_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub use frames_support::{Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::analyze::state::{AnalyzeEvent, AnalyzeState, Sink};
use stack_app_lib::frames::store::ProjectStore;
use stack_app_lib::stack::activity::Activity;
use stack_stacking::time::Zone;
use stack_stacking::{
    FrameAnalyzer, FrameMeasurement, FrameMetrics, FrameProject, NoBookmarks, ProjectFolder,
};

/// What the fake analyzer says about a light, by file name.
pub type Numbers = BTreeMap<String, FrameMetrics>;

pub fn metrics(stars: usize, fwhm: f64, background: f64) -> FrameMetrics {
    FrameMetrics {
        stars,
        fwhm: Some(fwhm),
        background,
        roundness: Some(1.05),
        signal: Some(stars as f64 * 10.0),
    }
}

/// The project folder of `frames` (name, spec) written and imported, opened as a store.
pub fn open_store(
    root: &TempDir,
    frames: &[(&str, Spec)],
) -> (PathBuf, Arc<Mutex<Option<ProjectStore>>>) {
    let (folder, state) = project(root, "Analysis");
    let events = frames_support::Events::default();
    let paths: Vec<PathBuf> = frames
        .iter()
        .map(|(name, spec)| write_frame(&root.join("sky"), name, spec))
        .collect();
    add_and_wait(&state, paths, &events);
    state.save().expect("the project is saved");
    let project_folder = ProjectFolder::new(&folder);
    let opened =
        FrameProject::open(&project_folder, &NoBookmarks, &Zone::utc()).expect("the project opens");
    (
        folder,
        Arc::new(Mutex::new(Some(ProjectStore::new(project_folder, opened)))),
    )
}

/// A state over `store` whose analyzers measure by `numbers` (a light without an entry fails). `calls` counts the measurements, and
/// `gate`, when given, holds each measurement until the test lets it go.
pub fn analyze_state(
    store: &Arc<Mutex<Option<ProjectStore>>>,
    activity: &Activity,
    numbers: Numbers,
    calls: &Arc<AtomicUsize>,
    gate: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
) -> Arc<AnalyzeState> {
    let calls = Arc::clone(calls);
    let factory: stack_app_lib::analyze::state::AnalyzerFactory = Arc::new(move |analysis_store| {
        let numbers = numbers.clone();
        let calls = Arc::clone(&calls);
        let gate = gate.clone();
        FrameAnalyzer::with_measure(analysis_store, 2, move |path: &Path, _bayer| {
            calls.fetch_add(1, Ordering::SeqCst);
            if let Some(gate) = &gate {
                let (open, signal) = &**gate;
                let mut open = open.lock().unwrap();
                while !*open {
                    open = signal.wait(open).unwrap();
                }
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            numbers
                .get(&name)
                .map(|metrics| FrameMeasurement {
                    metrics: *metrics,
                    stars: Vec::new(),
                })
                .ok_or_else(|| "The frame could not be read.".to_string())
        })
    });
    let access: Arc<dyn stack_app_lib::analyze::access::ProjectAccess> = Arc::clone(store) as _;
    Arc::new(AnalyzeState::new(access, activity.clone(), None).with_analyzer_factory(factory))
}

/// The events a state sent, collected for the test.
#[derive(Clone, Default)]
pub struct Events(pub Arc<Mutex<Vec<AnalyzeEvent>>>);

impl Events {
    pub fn sink(&self) -> Sink {
        let events = Arc::clone(&self.0);
        Arc::new(move |event| events.lock().unwrap().push(event))
    }

    pub fn all(&self) -> Vec<AnalyzeEvent> {
        self.0.lock().unwrap().clone()
    }
}

/// Waits until `condition` holds (the analysis runs on its own thread).
pub fn wait_until(what: &str, condition: impl Fn() -> bool) {
    for _ in 0..400 {
        if condition() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("timed out waiting for: {what}");
}
