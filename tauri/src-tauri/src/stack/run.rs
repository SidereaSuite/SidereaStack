//! The stack run of the Stack step (SIDEREA-259; Swift: `StackingModel`): the work on a thread of its own, what it tells the window, and
//! what it leaves in the project. No Tauri types: the window is reached through an `Emit` closure and the result windows through a
//! `ResultOpener`, so the whole path from project folder to result file runs in tests.
//!
//! What the window learns, and how often. Progress comes from the pipeline's threads at any rate, so it never goes to the window one by one:
//! the run keeps the state, a ticker emits at most five light events a second (`stack-event`: phase, overall progress, the steps, the
//! counts of log lines and alignments) and every change of the phase at once. The log and the lists are fetched by the window when a count
//! moved (`state` with the number of lines it has already), so a window that was hidden or minimized asks once on its return and gets
//! everything it missed. The computation never waits for the window.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;
use stack_core::ImageBuffer;
use stack_stacking::alignment_report::{AlignmentResults, AlignmentStatus};
use stack_stacking::project_results::current_moment;
use stack_stacking::project_stack_run::{
    Configuration, Failure, Inputs, Outcome, Phase, ProgressTracker, ProjectRunError, Update,
};
use stack_stacking::stacking_pipeline::{StackingPipeline, stackable_frame_count};
use stack_stacking::step::StackingEvent;
use stack_stacking::{CancellationFlag, FrameAnalyzer, ProjectStackRun, StackStartBlocker};

use super::activity::{Activity, Job, JobGuard};
use super::host::{Current, ProjectHost};
use super::mirror::{self, MirrorRoot};
use super::mosaic;
use super::overview;
use crate::analyze::RunNotes;
use crate::l10n::{tr, trf};

/// The name of the event the run tells the window with.
pub const EVENT: &str = "stack-event";

/// How often a light event may go to the window while a run reports progress.
const EMIT_INTERVAL: Duration = Duration::from_millis(200);

/// Sends an event to the window.
pub type Emit = Arc<dyn Fn(&str, Value) + Send + Sync>;

/// Puts a finished stack into a window of the canvas.
pub trait ResultOpener: Send + Sync {
    /// `file` is the result file in the project's `results` folder; `title` names the window. The answer is what the window needs to
    /// adopt the new window (`OpenedDto` as JSON); `None` when it could not be opened (the result file is saved anyway).
    fn open(&self, image: ImageBuffer, file: Option<&Path>, title: &str) -> Option<Value>;
}

/// Opens nothing: a run without a window (the tests, the queue).
pub struct NoOpener;

impl ResultOpener for NoOpener {
    fn open(&self, _image: ImageBuffer, _file: Option<&Path>, _title: &str) -> Option<Value> {
        None
    }
}

// MARK: What the window sees

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRow {
    pub log_name: String,
    /// The title the step reports under on the screen, once it reported.
    pub title: Option<String>,
    pub completed: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    /// Unix milliseconds.
    pub at: i64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultInfo {
    pub path: String,
    pub name: String,
    pub title: String,
    pub filter: Option<String>,
    pub frame_count: usize,
    pub variant: Option<String>,
    pub mosaic: bool,
    pub has_report: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltInfo {
    pub title: String,
    pub frame_count: usize,
    pub saved_to: Option<String>,
    pub added_to_library: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlignmentRow {
    pub path: String,
    pub name: String,
    pub stars: usize,
    pub matched: Option<usize>,
    pub shift_x: Option<f64>,
    pub shift_y: Option<f64>,
    pub rotation: Option<f64>,
    pub scale: Option<f64>,
    /// "detected", "reference", "aligned" or "notMatched".
    pub status: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedRow {
    pub path: String,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectionMapInfo {
    pub index: usize,
    pub filter: Option<String>,
    pub variant: Option<String>,
}

/// "idle" before the first run of the session; then "running", "saving" while the stacks are written and adopted, and the three ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunPhase {
    Idle,
    Running,
    Saving,
    Done,
    Failed,
    Cancelled,
}

impl RunPhase {
    pub fn is_active(self) -> bool {
        matches!(self, RunPhase::Running | RunPhase::Saving)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunState {
    pub run_id: u64,
    pub phase: RunPhase,
    /// Unix milliseconds.
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub frame_count: usize,
    pub masters_only: bool,
    pub overall: f64,
    pub current_step: Option<String>,
    pub steps: Vec<StepRow>,
    pub log_count: usize,
    pub alignment_count: usize,
    /// Why a run failed.
    pub message: Option<String>,
    pub duration_seconds: Option<f64>,
    pub results: Vec<ResultInfo>,
    pub built_masters: Vec<BuiltInfo>,
    pub warnings: Vec<String>,
    pub log_file: Option<String>,
    pub rejection_maps: Vec<RejectionMapInfo>,
    pub project_folder: Option<String>,
}

/// The state with what a light event leaves out.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunDetails {
    pub state: RunState,
    /// The log lines from the number the window already has.
    pub log: Vec<LogLine>,
    pub alignments: Vec<AlignmentRow>,
    pub reference: Option<String>,
    pub skipped: Vec<SkippedRow>,
    /// The windows the run opened since the window last asked; it adopts them (once).
    pub opened: Vec<Value>,
}

struct Rejection {
    filter: Option<String>,
    variant: Option<String>,
    image: Arc<ImageBuffer>,
}

#[derive(Default)]
struct Shared {
    run_id: u64,
    phase: Option<RunPhase>,
    started_at: Option<i64>,
    finished_at: Option<i64>,
    frame_count: usize,
    masters_only: bool,
    overall: f64,
    current_step: Option<String>,
    steps: Vec<StepRow>,
    log: Vec<LogLine>,
    alignments: AlignmentResults,
    skips: BTreeMap<PathBuf, String>,
    message: Option<String>,
    duration_seconds: Option<f64>,
    results: Vec<ResultInfo>,
    built_masters: Vec<BuiltInfo>,
    warnings: Vec<String>,
    log_file: Option<PathBuf>,
    rejections: Vec<Rejection>,
    opened: Vec<Value>,
    project_folder: Option<PathBuf>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(0))
}

/// "3:07" or "1:02:03": the time a run took (Swift: `StackingModel.duration`).
pub fn duration_text(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as i64;
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds % 3600 / 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

/// What the run needs from the app.
pub struct StartRequest {
    /// The names the user typed for the masters this run builds, by slot key.
    pub typed_names: BTreeMap<String, String>,
    pub configuration: Configuration,
    pub opener: Arc<dyn ResultOpener>,
}

/// The skipped frames and alignment results of the last run, for the notes in the Frames table.
#[derive(Debug, Clone, Default)]
pub struct FrameNotes {
    pub skips: BTreeMap<PathBuf, String>,
    pub alignments: AlignmentResults,
}

/// Hears what the run left in the frame tables (skipped frames, stars per frame): at the start (nothing) and at the end of a run.
pub type NotesSink = Arc<dyn Fn(RunNotes) + Send + Sync>;

pub struct StackRunner {
    host: Arc<dyn ProjectHost>,
    activity: Activity,
    emit: Emit,
    shared: Arc<Mutex<Shared>>,
    cancellation: Mutex<CancellationFlag>,
    worker: Mutex<Option<JoinHandle<()>>>,
    next_run: AtomicU64,
    notes_sink: Option<NotesSink>,
    mirror: Option<MirrorRoot>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StackRunner {
    pub fn new(host: Arc<dyn ProjectHost>, activity: Activity, emit: Emit) -> StackRunner {
        StackRunner {
            host,
            activity,
            emit,
            shared: Arc::new(Mutex::new(Shared::default())),
            cancellation: Mutex::new(CancellationFlag::new()),
            worker: Mutex::new(None),
            next_run: AtomicU64::new(1),
            notes_sink: None,
            mirror: None,
        }
    }

    /// Tells where the notes of a run go (the Frames and Analyze tables).
    pub fn with_notes_sink(mut self, sink: NotesSink) -> StackRunner {
        self.notes_sink = Some(sink);
        self
    }

    /// Tells where the results of a finished run are mirrored to (iCloud Drive; SIDEREA-138).
    pub fn with_mirror(mut self, root: MirrorRoot) -> StackRunner {
        self.mirror = Some(root);
        self
    }

    pub fn activity(&self) -> &Activity {
        &self.activity
    }

    pub fn is_running(&self) -> bool {
        self.activity.is_stack_running()
    }

    /// Asks the run to stop; it ends with "Cancelled" and leaves no result behind.
    pub fn cancel(&self) {
        lock(&self.cancellation).cancel();
    }

    /// Waits for the run to end (the tests; the app quits only after the question).
    pub fn wait(&self) {
        let handle = lock(&self.worker).take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    /// The skip reasons and alignment results of the last run.
    pub fn notes(&self) -> FrameNotes {
        let shared = lock(&self.shared);
        FrameNotes {
            skips: shared.skips.clone(),
            alignments: shared.alignments.clone(),
        }
    }

    /// Forgets the notes of the last run (Delete of the cache, a new project).
    pub fn forget_notes(&self) {
        let mut shared = lock(&self.shared);
        shared.skips.clear();
        shared.alignments = AlignmentResults::new();
        drop(shared);
        publish_notes(self.notes_sink.as_ref(), &self.shared);
    }

    fn state_of(shared: &Shared) -> RunState {
        RunState {
            run_id: shared.run_id,
            phase: shared.phase.unwrap_or(RunPhase::Idle),
            started_at: shared.started_at,
            finished_at: shared.finished_at,
            frame_count: shared.frame_count,
            masters_only: shared.masters_only,
            overall: shared.overall,
            current_step: shared.current_step.clone(),
            steps: shared.steps.clone(),
            log_count: shared.log.len(),
            alignment_count: shared.alignments.frames().len(),
            message: shared.message.clone(),
            duration_seconds: shared.duration_seconds,
            results: shared.results.clone(),
            built_masters: shared.built_masters.clone(),
            warnings: shared.warnings.clone(),
            log_file: shared
                .log_file
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            rejection_maps: shared
                .rejections
                .iter()
                .enumerate()
                .map(|(index, map)| RejectionMapInfo {
                    index,
                    filter: map.filter.clone(),
                    variant: map.variant.clone(),
                })
                .collect(),
            project_folder: shared
                .project_folder
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
        }
    }

    /// The light state: what an event carries.
    pub fn state(&self) -> RunState {
        Self::state_of(&lock(&self.shared))
    }

    /// Everything the window needs to draw: the state, the log lines after `log_from`, the lists. The windows the run opened are handed
    /// over once.
    pub fn details(&self, log_from: usize) -> RunDetails {
        let mut shared = lock(&self.shared);
        let alignments = shared
            .alignments
            .frames()
            .iter()
            .map(|frame| AlignmentRow {
                path: frame.frame.to_string_lossy().into_owned(),
                name: file_name(&frame.frame),
                stars: frame.stars,
                matched: frame.matched,
                shift_x: frame.geometry.map(|geometry| geometry.shift_x),
                shift_y: frame.geometry.map(|geometry| geometry.shift_y),
                rotation: frame.geometry.map(|geometry| geometry.rotation),
                scale: frame.geometry.map(|geometry| geometry.scale),
                status: match frame.status {
                    AlignmentStatus::Detected => "detected",
                    AlignmentStatus::Reference => "reference",
                    AlignmentStatus::Aligned => "aligned",
                    AlignmentStatus::NotMatched => "notMatched",
                },
            })
            .collect();
        let reference = shared
            .alignments
            .reference()
            .map(|choice| file_name(&choice.frame));
        let skipped = shared
            .skips
            .iter()
            .map(|(path, reason)| SkippedRow {
                path: path.to_string_lossy().into_owned(),
                name: file_name(path),
                reason: reason.clone(),
            })
            .collect();
        let log = shared.log.iter().skip(log_from).cloned().collect();
        let opened = std::mem::take(&mut shared.opened);
        RunDetails {
            state: Self::state_of(&shared),
            log,
            alignments,
            reference,
            skipped,
            opened,
        }
    }

    /// The rejection map of the last run, to save it.
    pub fn rejection_map(&self, index: usize) -> Option<(Arc<ImageBuffer>, String)> {
        let shared = lock(&self.shared);
        let map = shared.rejections.get(index)?;
        let label = [map.filter.clone(), map.variant.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        Some((Arc::clone(&map.image), label))
    }

    fn emit_state(&self) {
        emit_state(&self.emit, &self.shared);
    }

    /// Starts a run of the open project. Fails at once, with the text the Start button shows, when none can start; everything after that
    /// (the checks of the files, the work) happens on the run's thread and ends in the state.
    pub fn start(&self, request: StartRequest) -> Result<u64, String> {
        let current = self
            .host
            .current()
            .ok_or_else(|| tr("No project is open."))?;
        if self.host.is_importing() {
            return Err(StackStartBlocker::Importing.message());
        }
        let guard = self
            .activity
            .begin(Job::Stack)
            .map_err(|running| match running {
                Job::Stack => StackStartBlocker::Running.message(),
                Job::Analysis => tr("Not while a stack or the stack queue is running."),
            })?;
        // A finished run's worker is over; the next one replaces it.
        self.wait();
        let run_id = self.next_run.fetch_add(1, Ordering::SeqCst);
        let cancellation = CancellationFlag::new();
        *lock(&self.cancellation) = cancellation.clone();
        {
            let mut shared = lock(&self.shared);
            *shared = Shared {
                run_id,
                phase: Some(RunPhase::Running),
                started_at: Some(now_ms()),
                project_folder: Some(current.folder.url.clone()),
                ..Shared::default()
            };
        }
        self.emit_state();

        let context = Context {
            shared: Arc::clone(&self.shared),
            emit: Arc::clone(&self.emit),
            notes_sink: self.notes_sink.clone(),
            mirror: self.mirror.clone(),
        };
        context.publish_notes();
        let handle = std::thread::spawn(move || {
            super::keep_awake::while_awake("Stacking", move || {
                work(&context, guard, &current, &request, &cancellation);
            });
        });
        *lock(&self.worker) = Some(handle);
        Ok(run_id)
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// What the run knows of each frame, for the tables.
fn publish_notes(sink: Option<&NotesSink>, shared: &Mutex<Shared>) {
    let Some(sink) = sink else {
        return;
    };
    let notes = {
        let shared = lock(shared);
        RunNotes {
            skipped: shared.skips.clone(),
            aligned_stars: shared
                .alignments
                .frames()
                .iter()
                .map(|frame| (frame.frame.clone(), frame.stars))
                .collect(),
            tiles: BTreeMap::new(),
        }
    };
    sink(notes);
}

fn emit_state(emit: &Emit, shared: &Mutex<Shared>) {
    let state = StackRunner::state_of(&lock(shared));
    if let Ok(value) = serde_json::to_value(&state) {
        emit(EVENT, value);
    }
}

#[derive(Clone)]
struct Context {
    shared: Arc<Mutex<Shared>>,
    emit: Emit,
    notes_sink: Option<NotesSink>,
    mirror: Option<MirrorRoot>,
}

impl Context {
    fn log(&self, text: String) {
        lock(&self.shared).log.push(LogLine { at: now_ms(), text });
    }

    fn publish_notes(&self) {
        publish_notes(self.notes_sink.as_ref(), &self.shared);
    }

    fn phase(&self, phase: RunPhase) {
        lock(&self.shared).phase = Some(phase);
        emit_state(&self.emit, &self.shared);
    }
}

/// The run, on its thread: prepare, perform, adopt the results, end.
fn work(
    context: &Context,
    guard: JobGuard,
    current: &Current,
    request: &StartRequest,
    cancellation: &CancellationFlag,
) {
    let running = Arc::new(AtomicBool::new(true));
    let ticker = {
        let (context, running) = (context.clone(), Arc::clone(&running));
        std::thread::spawn(move || {
            let mut last = (usize::MAX, usize::MAX, f64::NAN);
            while running.load(Ordering::SeqCst) {
                std::thread::sleep(EMIT_INTERVAL);
                let seen = {
                    let shared = lock(&context.shared);
                    (
                        shared.log.len(),
                        shared.alignments.frames().len(),
                        shared.overall,
                    )
                };
                if seen != last && running.load(Ordering::SeqCst) {
                    last = seen;
                    emit_state(&context.emit, &context.shared);
                }
            }
        })
    };

    let result = prepare_and_perform(context, current, request, cancellation);
    match result {
        Ok(outcome) => adopt(context, current, request, outcome),
        Err(error) => end_with_error(context, &error),
    }
    // The gate is freed before the end is announced, so the window that reacts to it can start the next run.
    drop(guard);
    running.store(false, Ordering::SeqCst);
    let _ = ticker.join();
    context.publish_notes();
    emit_state(&context.emit, &context.shared);
}

fn prepare_and_perform(
    context: &Context,
    current: &Current,
    request: &StartRequest,
    cancellation: &CancellationFlag,
) -> Result<Outcome, ProjectRunError> {
    cancellation.check()?;
    let typed = overview::typed_names(&request.typed_names);
    let inputs = prepare_live(current, &request.configuration, typed)?;
    // Preparing takes a while for a big project; a run cancelled meanwhile never starts.
    cancellation.check()?;
    {
        let mut shared = lock(&context.shared);
        shared.masters_only = inputs.masters_only;
        shared.frame_count = stackable_frame_count(&inputs.session);
    }
    let tracker = ProgressTracker::default();
    let sink_context = context.clone();
    ProjectStackRun::perform(
        &inputs,
        current_moment(),
        cancellation,
        Arc::new(move |update| handle_update(&sink_context, &tracker, update)),
    )
}

/// What the Stack step's Start does before the pipeline (`ProjectStackRun::prepare` for the project as the window has it, saved or not).
pub fn prepare_live(
    current: &Current,
    configuration: &Configuration,
    typed_names: BTreeMap<stack_stacking::calibration_sets::MasterSlot, String>,
) -> Result<Inputs, ProjectRunError> {
    let folder = &current.folder;
    let mut project = current.project.clone();
    let session = project.stacked_session();
    let stacked_count = stackable_frame_count(&session);
    let masters_only = session.builds_masters_only();
    if let Some(blocker) = StackStartBlocker::reason(
        false,
        false,
        stacked_count,
        StackingPipeline::has_work(
            &session,
            &stack_stacking::stacking_settings::StackingSettings::default(),
        ),
        None,
    ) {
        return Err(ProjectRunError::Failure(Failure::CannotStart(
            blocker.message(),
        )));
    }
    let mut mosaic_overview = None;
    if project.stack_settings.mosaic && !masters_only {
        let read = mosaic::load_adopting(&mut project, folder, configuration.mosaic_limits);
        if let Some(message) = read.blocking_message() {
            return Err(ProjectRunError::Failure(Failure::MosaicNotReady(message)));
        }
        mosaic_overview = Some(read);
    }
    let library = ProjectStackRun::library(configuration.master_library_folder.as_deref());
    let candidates = ProjectStackRun::candidate_masters(Some(folder), &library)?;
    let settings = ProjectStackRun::settings(
        &project,
        Some(folder),
        configuration
            .master_library_folder
            .as_ref()
            .map(|_| &library),
        &typed_names,
        Some(FrameAnalyzer::new(folder.analysis())),
        mosaic_overview.as_ref().map(|overview| &overview.layout),
        configuration.mosaic_limits,
    );
    let report_matrix = (!masters_only).then(|| {
        project.calibration_matrix(
            &candidates,
            &ProjectStackRun::warnings(&project, Some(folder)),
            &|session, premade| StackingPipeline::built_master_slots(session, premade),
        )
    });
    Ok(Inputs {
        project,
        session,
        folder: Some(folder.clone()),
        library,
        settings,
        typed_names,
        candidates,
        report_matrix,
        masters_only,
        mosaic_overview,
        catalog_directory: configuration.catalog_directory.clone(),
        time_zone: configuration.time_zone.clone(),
        app_label: configuration.app_label.clone(),
    })
}

fn handle_update(context: &Context, tracker: &ProgressTracker, update: Update) {
    if let Some((overall, step)) = tracker.handle(&update) {
        let mut shared = lock(&context.shared);
        shared.overall = overall;
        if step.is_some() {
            shared.current_step = step;
        }
    }
    match update {
        Update::Started { frame_count } => {
            lock(&context.shared).frame_count = frame_count;
            context.log(trf("Started with %lld frames", &[&frame_count]));
        }
        Update::Steps(names) => {
            lock(&context.shared).steps = names
                .into_iter()
                .map(|log_name| StepRow {
                    log_name,
                    title: None,
                    completed: 0,
                    total: 0,
                })
                .collect();
        }
        Update::LogFile(path) => lock(&context.shared).log_file = path,
        Update::Phase(Phase::Saving) => context.phase(RunPhase::Saving),
        Update::Phase(Phase::Running) => {}
        Update::Event(event) => handle_event(context, event),
        Update::Done { seconds } => {
            context.log(trf("Done in %@", &[&duration_text(seconds)]));
            lock(&context.shared).duration_seconds = Some(seconds);
        }
        Update::Cancelled => context.log(tr("Cancelled")),
        Update::Failed { message } => context.log(trf("Failed: %@", &[&message])),
        Update::Finished => {}
    }
}

fn handle_event(context: &Context, event: StackingEvent) {
    match event {
        StackingEvent::Progress {
            step,
            log_name,
            completed,
            total,
        } => {
            let mut shared = lock(&context.shared);
            if let Some(row) = shared.steps.iter_mut().find(|row| row.log_name == log_name) {
                // Frames finish out of order; the bar never goes back.
                row.completed = row.completed.max(completed);
                row.total = total;
                row.title = Some(step);
            }
        }
        StackingEvent::Skipped { frame, reason } => {
            let text = reason.localized().to_string();
            context.log(trf("Skipped %@: %@", &[&file_name(&frame), &text]));
            lock(&context.shared).skips.insert(frame, text);
        }
        StackingEvent::Message(text) => context.log(text.localized().to_string()),
        StackingEvent::TrailsMasked {
            frame, left_alone, ..
        } if left_alone > 0 => {
            context.log(trf(
                "%@: left alone %lld straight line(s) that other frames have at the same place (a diffraction spike, a hot column)",
                &[&file_name(&frame), &left_alone],
            ));
        }
        event @ (StackingEvent::StarsDetected { .. }
        | StackingEvent::ReferenceChosen { .. }
        | StackingEvent::Aligned(_)) => lock(&context.shared).alignments.record(&event),
        _ => {}
    }
}

fn end_with_error(context: &Context, error: &ProjectRunError) {
    let cancelled = error.is_cancelled();
    let mut shared = lock(&context.shared);
    // `perform` already logged its own end; a run that failed while preparing did not.
    let logged = shared.log.last().is_some_and(|line| {
        line.text == tr("Cancelled") || line.text.starts_with(&trf("Failed: %@", &[&""]))
    });
    if !logged {
        let text = if cancelled {
            tr("Cancelled")
        } else {
            trf("Failed: %@", &[&error.to_string()])
        };
        shared.log.push(LogLine { at: now_ms(), text });
    }
    shared.finished_at = Some(now_ms());
    shared.phase = Some(if cancelled {
        RunPhase::Cancelled
    } else {
        RunPhase::Failed
    });
    shared.message = (!cancelled).then(|| error.to_string());
}

/// The run made its stacks (and `perform` saved them to the project's `results` folder): opens them as windows, and ends.
fn adopt(context: &Context, current: &Current, request: &StartRequest, outcome: Outcome) {
    let session = current.project.stacked_session();
    let object = ProjectStackRun::object(&session);
    let mut results = Vec::new();
    let mut opened = Vec::new();
    let mut rejections = Vec::new();
    for stack in outcome.stacks {
        let title = stack_title(
            object.as_deref(),
            stack.frame_count,
            stack.filter.as_deref(),
            stack.variant.as_ref().map(|variant| variant.name.as_str()),
            stack.mosaic.as_ref().map(|info| info.placements.len()),
        );
        if let Some(map) = stack.rejection_map {
            rejections.push(Rejection {
                filter: stack.filter.clone(),
                variant: stack.variant.as_ref().map(|variant| variant.name.clone()),
                image: Arc::new(map),
            });
        }
        if let Some(window) = request
            .opener
            .open(stack.image, stack.result_file.as_deref(), &title)
        {
            opened.push(window);
        }
        if let Some(file) = &stack.result_file {
            results.push(ResultInfo {
                path: file.to_string_lossy().into_owned(),
                name: file_name(file),
                title,
                filter: stack.filter,
                frame_count: stack.frame_count,
                variant: stack.variant.map(|variant| variant.name),
                mosaic: stack.mosaic.is_some(),
                has_report: stack.report_file.is_some(),
            });
        }
    }
    let mut shared = lock(&context.shared);
    shared.results = results;
    shared.rejections = rejections;
    shared.opened.extend(opened);
    shared.built_masters = outcome
        .masters
        .iter()
        .map(|master| BuiltInfo {
            title: master.title.clone(),
            frame_count: master.frame_count,
            saved_to: master
                .saved_to
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            added_to_library: master.added_to_library,
        })
        .collect();
    shared.warnings = outcome.warnings;
    // The results are saved: the copy for the viewer app follows, and a failure of it is a warning of the run, not of the results.
    drop(shared);
    let failure = context
        .mirror
        .as_ref()
        .and_then(|root| mirror::after_run(root, &current.project, &current.folder));
    let mut shared = lock(&context.shared);
    shared.warnings.extend(failure);
    shared.log_file = outcome.log_file.or(shared.log_file.take());
    shared.duration_seconds = Some(outcome.duration_seconds);
    shared.finished_at = Some(now_ms());
    shared.phase = Some(RunPhase::Done);
}

/// "Stack · M31 · 48 frames", "Mosaic · M42 · 6 tiles", with "· CL" for one filter among several and the variant's name after it.
pub fn stack_title(
    object: Option<&str>,
    frames: usize,
    filter: Option<&str>,
    variant: Option<&str>,
    tiles: Option<usize>,
) -> String {
    let base = match (tiles, object) {
        (Some(tiles), Some(object)) => trf("Mosaic · %@ · %lld tiles", &[&object, &tiles]),
        (Some(tiles), None) => trf("Mosaic · %lld tiles", &[&tiles]),
        (None, Some(object)) => trf("Stack · %@ · %lld frames", &[&object, &frames]),
        (None, None) => trf("Stack · %lld frames", &[&frames]),
    };
    // A mosaic's variant never exists; the filter and the variant follow the base.
    [
        Some(base),
        filter.map(str::to_string),
        variant.map(str::to_string),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" \u{B7} ")
}
