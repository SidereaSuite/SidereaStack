//! Ports of `StackingCacheTests.swift` that need no step beyond the foundation: the step cache of `StackingContext::cached`
//! and `ProjectCache`. (The tests with calibration/debayer/alignment and the whole pipeline are in the step and pipeline tests.)

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use common::TempDir;
use stack_core::ImageBuffer;
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageReader, ImageWriter};
use stack_stacking::error::StackingError;
use stack_stacking::log_text::LogText;
use stack_stacking::project_cache::{CacheSizes, ProjectCache};
use stack_stacking::step::{StackingContext, StackingEvent, StackingRun, StackingStep};
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder};

/// How many frames each test step transformed, by step id: a step that was reused transforms none.
#[derive(Clone, Default)]
struct Calls(Arc<Mutex<BTreeMap<String, usize>>>);

impl Calls {
    fn bump(&self, id: &str) {
        *self
            .0
            .lock()
            .expect("calls")
            .entry(id.to_string())
            .or_default() += 1;
    }

    fn get(&self, id: &str) -> usize {
        self.0.lock().expect("calls").get(id).copied().unwrap_or(0)
    }
}

/// Adds `amount` to every pixel. A frame whose first pixel equals `rejects` is skipped.
#[derive(Debug, Clone)]
struct AddStep {
    id: String,
    amount: f32,
    rejects: Option<f32>,
    #[allow(dead_code)]
    calls: DisplayCalls,
}

/// The call counter is no setting of the step: it prints nothing into the cache key.
#[derive(Clone, Default)]
struct DisplayCalls(Calls);

impl std::fmt::Debug for DisplayCalls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("calls")
    }
}

impl AddStep {
    fn new(id: &str, amount: f32, calls: &Calls) -> AddStep {
        AddStep {
            id: id.to_string(),
            amount,
            rejects: None,
            calls: DisplayCalls(calls.clone()),
        }
    }
}

impl StackingStep for AddStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        self.id.clone()
    }

    fn name(&self) -> String {
        self.id.clone()
    }

    fn log_name(&self) -> String {
        self.id.clone()
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        context.process_frames(frames, self, |_, image| {
            self.calls.0.bump(&self.id);
            if self.rejects.is_some_and(|value| image.pixels()[0] == value) {
                return Err(StackingError::NoBayerPattern);
            }
            let pixels = image
                .pixels()
                .iter()
                .map(|value| value + self.amount)
                .collect();
            Ok(
                ImageBuffer::new(image.width(), image.height(), image.channel_count(), pixels)
                    .expect("same geometry"),
            )
        })
    }
}

/// Reports its first frame as skipped and passes all frames on.
#[derive(Debug)]
struct SkippingStep;

impl SkippingStep {
    fn reason() -> LogText {
        LogText::new("Size differs")
    }
}

impl StackingStep for SkippingStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        "skipping".to_string()
    }

    fn name(&self) -> String {
        "skipping".to_string()
    }

    fn log_name(&self) -> String {
        "skipping".to_string()
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        context.report(StackingEvent::Skipped {
            frame: frames[0].clone(),
            reason: SkippingStep::reason(),
        });
        context.process_frames(frames, self, |_, image| Ok(image))
    }
}

/// What a run reported.
#[derive(Clone, Default)]
struct EventLog(Arc<Mutex<Vec<StackingEvent>>>);

impl EventLog {
    fn sink(&self) -> impl Fn(StackingEvent) + Send + Sync + 'static {
        let events = Arc::clone(&self.0);
        move |event| events.lock().expect("events").push(event)
    }

    fn events(&self) -> Vec<StackingEvent> {
        self.0.lock().expect("events").clone()
    }

    /// The `(completed, total)` pairs reported for one step.
    fn progress_of(&self, step: &str) -> Vec<(usize, usize)> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Progress {
                    step: name,
                    completed,
                    total,
                    ..
                } if name == step => Some((completed, total)),
                _ => None,
            })
            .collect()
    }

    fn finished_steps(&self) -> Vec<String> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::StepFinished { step, reused } => Some(format!("{step}:{reused}")),
                _ => None,
            })
            .collect()
    }

    fn started_steps(&self) -> Vec<String> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::StepStarted { step, frame_count } => {
                    Some(format!("{step}:{frame_count}"))
                }
                _ => None,
            })
            .collect()
    }

    fn skipped_reasons(&self) -> Vec<LogText> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Skipped { reason, .. } => Some(reason),
                _ => None,
            })
            .collect()
    }

    fn skipped_frames(&self) -> Vec<PathBuf> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                StackingEvent::Skipped { frame, .. } => Some(frame),
                _ => None,
            })
            .collect()
    }
}

fn write_frames(values: &[f32], directory: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(directory).expect("a folder");
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let path = directory.join(format!("frame{index}.fits"));
            FitsWriter
                .write(
                    &ImageBuffer::filled(4, 3, 1, *value).expect("an image"),
                    &path,
                )
                .expect("a frame");
            path
        })
        .collect()
}

fn first_pixel(path: &Path) -> f32 {
    FitsReader.read(path).expect("a readable file").pixels()[0]
}

fn later(path: &Path) {
    let file = std::fs::File::options()
        .write(true)
        .open(path)
        .expect("a file");
    file.set_modified(SystemTime::now() + Duration::from_secs(60))
        .expect("a modification time");
}

fn context(cache: &Path, events: &EventLog) -> StackingContext {
    let _ = cache;
    StackingContext::new(".", Arc::new(ImageFormatRegistry::portable())).with_report(events.sink())
}

/// Runs the steps one after another on `frames` in the cache folder, like the pipeline does.
fn run(steps: &[AddStep], frames: &[PathBuf], cache: &Path, events: &EventLog) -> Vec<PathBuf> {
    StackingRun::perform(cache, Some(cache), context(cache, events), |context| {
        let mut files = frames.to_vec();
        for step in steps {
            files = context.cached_files(step, &files)?;
        }
        Ok(files)
    })
    .expect("a run")
}

#[test]
fn announces_every_step_with_its_frame_count_and_whether_the_cache_was_used() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
    ];

    let first = EventLog::default();
    run(&steps, &frames, &cache, &first);
    let second = EventLog::default();
    run(
        &[steps[0].clone(), AddStep::new("b", 3.0, &calls)],
        &frames,
        &cache,
        &second,
    );

    assert_eq!(first.started_steps(), ["a:2", "b:2"]);
    assert_eq!(first.finished_steps(), ["a:false", "b:false"]);
    assert_eq!(second.started_steps(), ["a:2", "b:2"]);
    assert_eq!(second.finished_steps(), ["a:true", "b:false"]);
}

#[test]
fn reuses_steps_whose_frames_and_settings_are_unchanged() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
    ];

    let first = run(&steps, &frames, &cache, &EventLog::default());
    let second = run(&steps, &frames, &cache, &EventLog::default());

    assert_eq!((calls.get("a"), calls.get("b")), (2, 2));
    assert_eq!(second, first);
    assert_eq!(first_pixel(&second[1]), 0.2 + 3.0);
    // The files outlive the run.
    assert!(first.iter().all(|file| file.exists()));
}

#[test]
fn a_changed_setting_drops_that_step_and_everything_behind_it() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let mut steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
        AddStep::new("c", 3.0, &calls),
    ];
    run(&steps, &frames, &cache, &EventLog::default());

    steps[1].amount = 5.0;
    let changed = run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!((calls.get("a"), calls.get("b"), calls.get("c")), (2, 4, 4));
    assert_eq!(first_pixel(&changed[0]), 0.1 + 1.0 + 5.0 + 3.0);

    // The first step now: everything behind it follows, although their own settings stayed.
    steps[0].amount = 7.0;
    run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!((calls.get("a"), calls.get("b"), calls.get("c")), (4, 6, 6));
}

#[test]
fn a_changed_frame_drops_the_cache() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
    ];
    run(&steps, &frames, &cache, &EventLog::default());

    // Same size and name, written later.
    later(&frames[0]);
    run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!((calls.get("a"), calls.get("b")), (4, 4));

    // Another list of frames is another key, too.
    run(&steps, &frames[1..], &cache, &EventLog::default());
    assert_eq!((calls.get("a"), calls.get("b")), (5, 5));
}

#[test]
fn a_failed_step_removes_only_its_own_folder() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
    ];

    // A step that fails as a whole (a failing frame is only skipped).
    let failed = StackingRun::perform(
        &cache,
        Some(&cache),
        context(&cache, &EventLog::default()),
        |context| {
            let first = context.cached_files(&steps[0], &frames)?;
            context
                .cached(&steps[1], &first, |_| Err(StackingError::NoFrames))
                .map(|_| ())
        },
    );

    assert_eq!(failed, Err(StackingError::NoFrames));
    assert!(cache.join("a/cache.json").exists());
    assert!(!cache.join("b").exists());
    run(&steps, &frames, &cache, &EventLog::default());
    // "a" was reused, "b" ran now.
    assert_eq!((calls.get("a"), calls.get("b")), (2, 2));
}

#[test]
fn a_reused_step_reports_its_skipped_frames_again() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.9], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let mut step = AddStep::new("a", 1.0, &calls);
    step.rejects = Some(0.9);

    let first_events = EventLog::default();
    let first = run(&[step.clone()], &frames, &cache, &first_events);
    let second_events = EventLog::default();
    let second = run(&[step], &frames, &cache, &second_events);

    assert_eq!(first.len(), 1);
    assert_eq!(second, first);
    assert_eq!(calls.get("a"), 2);
    assert_eq!(first_events.skipped_frames(), [frames[1].clone()]);
    assert_eq!(second_events.skipped_frames(), [frames[1].clone()]);
    // The reused step reports its progress as done, once, and does not run the frames again.
    assert_eq!(second_events.progress_of("a"), [(2, 2)]);
}

#[test]
fn a_reused_step_keeps_the_reason_of_a_skipped_frame() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");

    let first_events = EventLog::default();
    StackingRun::perform(
        &cache,
        Some(&cache),
        context(&cache, &first_events),
        |context| context.cached_files(&SkippingStep, &frames),
    )
    .expect("a run");
    let second_events = EventLog::default();
    StackingRun::perform(
        &cache,
        Some(&cache),
        context(&cache, &second_events),
        |context| context.cached_files(&SkippingStep, &frames),
    )
    .expect("a run");

    assert_eq!(first_events.skipped_reasons(), [SkippingStep::reason()]);
    assert_eq!(second_events.finished_steps(), ["skipping:true"]);
    assert_eq!(second_events.skipped_reasons(), [SkippingStep::reason()]);
}

#[test]
fn the_cache_knows_its_size_and_clears_everything_but_the_history() {
    let root = TempDir::new();
    let cache = ProjectCache::new(root.join("cache"));
    std::fs::create_dir_all(cache.history_url()).expect("history");
    std::fs::create_dir_all(cache.url.join("align")).expect("align");
    std::fs::write(cache.history_url().join("step.fits"), vec![0; 100]).expect("a file");
    std::fs::write(cache.url.join("align/0.fits"), vec![0; 30]).expect("a file");
    std::fs::write(cache.url.join("cache-note.txt"), vec![0; 20]).expect("a file");
    std::fs::create_dir_all(cache.analysis_url()).expect("analysis");
    std::fs::write(
        cache.analysis_url().join("0123456789abcdef.json"),
        vec![0; 30],
    )
    .expect("a file");

    assert_eq!(
        cache.sizes(),
        CacheSizes {
            stacking: 50,
            history: 100,
            analysis: 30
        }
    );
    assert_eq!(cache.sizes().total(), 180);

    cache.clear_stacking().expect("cleared");

    assert_eq!(
        cache.sizes(),
        CacheSizes {
            stacking: 0,
            history: 100,
            analysis: 30
        }
    );
    assert!(!cache.url.join("align").exists());
    assert_eq!(
        ProjectCache::new(root.join("nothing")).sizes(),
        CacheSizes {
            stacking: 0,
            history: 0,
            analysis: 0
        }
    );
}

#[test]
fn clearing_all_but_the_history_also_drops_the_measurements() {
    let root = TempDir::new();
    let cache = ProjectCache::new(root.join("cache"));
    std::fs::create_dir_all(cache.history_url()).expect("history");
    std::fs::create_dir_all(cache.analysis_url()).expect("analysis");
    std::fs::create_dir_all(cache.url.join("align")).expect("align");
    std::fs::write(cache.history_url().join("step.fits"), vec![0; 100]).expect("a file");
    std::fs::write(
        cache.analysis_url().join("0123456789abcdef.json"),
        vec![0; 30],
    )
    .expect("a file");
    std::fs::write(cache.url.join("align/0.fits"), vec![0; 50]).expect("a file");

    cache.clear_all_but_history().expect("cleared");

    assert_eq!(
        cache.sizes(),
        CacheSizes {
            stacking: 0,
            history: 100,
            analysis: 0
        }
    );
}

#[test]
fn clearing_a_project_that_was_never_stacked_or_analyzed_does_not_fail() {
    let root = TempDir::new();
    // No cache folder at all: a project that was never stacked.
    ProjectCache::new(root.join("nothing"))
        .clear_all_but_history()
        .expect("nothing to clear");
    // Only the history: a project that was edited but never analyzed.
    let cache = ProjectCache::new(root.join("cache"));
    std::fs::create_dir_all(cache.history_url()).expect("history");
    std::fs::write(cache.history_url().join("step.fits"), vec![0; 100]).expect("a file");

    cache.clear_all_but_history().expect("cleared");

    assert_eq!(
        cache.sizes(),
        CacheSizes {
            stacking: 0,
            history: 100,
            analysis: 0
        }
    );
}

#[test]
fn a_cancelled_step_leaves_no_half_written_folder_and_keeps_the_steps_before() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let first = AddStep::new("a", 1.0, &calls);
    let second = AddStep::new("b", 2.0, &calls);

    let result = StackingRun::perform(
        &cache,
        Some(&cache),
        context(&cache, &EventLog::default()),
        |context| {
            let files = context.cached_files(&first, &frames)?;
            context
                .cached(&second, &files, |inner| {
                    // One output is on disk when the run is cancelled.
                    let directory = inner.working_directory.join("b");
                    std::fs::create_dir_all(&directory).expect("a folder");
                    std::fs::write(directory.join("00000-frame0.fits"), [1]).expect("a file");
                    Err(StackingError::Cancelled)
                })
                .map(|_| ())
        },
    );

    assert_eq!(result, Err(StackingError::Cancelled));
    assert!(!cache.join("b").exists());
    assert!(cache.join("a/cache.json").exists());
    run(&[first, second], &frames, &cache, &EventLog::default());
    assert_eq!((calls.get("a"), calls.get("b")), (2, 2));
}

#[test]
fn a_deleted_or_changed_output_runs_the_step_again() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [AddStep::new("a", 1.0, &calls)];
    let outputs = run(&steps, &frames, &cache, &EventLog::default());

    std::fs::remove_file(&outputs[1]).expect("deleted");
    run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!(calls.get("a"), 4);

    std::fs::write(&outputs[0], [1, 2, 3]).expect("changed");
    run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!(calls.get("a"), 6);
    assert_eq!(first_pixel(&outputs[0]), 0.1 + 1.0);
}

#[test]
fn a_broken_or_empty_record_runs_the_step_again() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [AddStep::new("a", 1.0, &calls)];
    run(&steps, &frames, &cache, &EventLog::default());
    let record = cache.join("a/cache.json");

    // Garbage instead of JSON.
    std::fs::write(&record, b"not json {").expect("garbage");
    let after_garbage = run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!(calls.get("a"), 4);
    assert_eq!(first_pixel(&after_garbage[0]), 0.1 + 1.0);

    // Cut to zero bytes.
    std::fs::write(&record, b"").expect("empty");
    let after_empty = run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!(calls.get("a"), 6);
    assert_eq!(first_pixel(&after_empty[1]), 0.2 + 1.0);

    // The step wrote a valid record again, so the next run reuses it.
    run(&steps, &frames, &cache, &EventLog::default());
    assert_eq!(calls.get("a"), 6);
}

#[test]
fn clearing_the_cache_runs_everything_again_and_leaves_the_rest_of_the_project() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let folder = ProjectFolder::new(root.join("Project"));
    FrameProject::create(&folder, "Project", &NoBookmarks).expect("a project");
    let calls = Calls::default();
    let steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
    ];
    run(&steps, &frames, &folder.cache_url(), &EventLog::default());
    // What else lives in the project: a master, a result, the open image's history.
    std::fs::write(folder.masters_url().join("master-dark.fits"), [1]).expect("a master");
    std::fs::write(folder.results_url().join("stack.fits"), [2]).expect("a result");
    let cache = ProjectCache::new(folder.cache_url());
    std::fs::create_dir_all(cache.history_url()).expect("history");
    std::fs::write(cache.history_url().join("step.fits"), [3]).expect("history file");
    let manifest = std::fs::read(folder.manifest_url()).expect("manifest");

    cache.clear_stacking().expect("cleared");

    assert!(!folder.cache_url().join("a").exists());
    assert!(!folder.cache_url().join("b").exists());
    assert_eq!(
        std::fs::read(folder.manifest_url()).expect("manifest"),
        manifest
    );
    assert!(folder.masters_url().join("master-dark.fits").exists());
    assert!(folder.results_url().join("stack.fits").exists());
    assert!(cache.history_url().join("step.fits").exists());

    run(&steps, &frames, &folder.cache_url(), &EventLog::default());
    assert_eq!((calls.get("a"), calls.get("b")), (4, 4));
}

#[test]
fn a_step_that_was_consumed_to_save_disk_space_keeps_the_steps_after_it_intact() {
    let root = TempDir::new();
    let frames = write_frames(&[0.1, 0.2], &root.join("frames"));
    let cache = root.join("cache");
    let calls = Calls::default();
    let steps = [
        AddStep::new("a", 1.0, &calls),
        AddStep::new("b", 2.0, &calls),
    ];
    let make = |events: &EventLog| {
        StackingRun::perform(
            &cache,
            Some(&cache),
            context(&cache, events).with_consumes_inputs(true),
            |context| {
                let mut files = frames.clone();
                for step in &steps {
                    files = context.cached_files(step, &files)?;
                }
                Ok(files)
            },
        )
    };
    let first = make(&EventLog::default()).expect("a run");
    // The frames of step "a" were deleted when "b" had written its own; the user's frames stay.
    assert!(!cache.join("a/00000-frame0.fits").exists());
    assert!(cache.join("a/00000-frame0.fits.consumed").exists());
    assert!(frames.iter().all(|frame| frame.exists()));

    // Nothing changed: both steps are reused although the files of "a" are gone.
    let second_events = EventLog::default();
    let second = make(&second_events).expect("a run");
    assert_eq!(second, first);
    assert_eq!(second_events.finished_steps(), ["a:true", "b:true"]);
    assert_eq!((calls.get("a"), calls.get("b")), (2, 2));
}
