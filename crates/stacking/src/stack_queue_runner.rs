//! Swift: `Queue/StackQueueRunner.swift`. Works through a `StackQueue` one entry at a time (SIDEREA-157). What an entry does is the
//! injected `run` (in the apps `ProjectStackRun::run`, see [`project_run`]), so the order, the isolation of failures and the
//! cancelling are tested with fake runs.
//!
//! The runner owns the queue while it works: change it through the runner (`add`, `remove`, `clear_finished`), and watch it through
//! `on_change`, which gets the whole queue after every change. Nothing starts by itself: `start()` begins, and the queue stops when
//! nothing waits any more.
//!
//! Differences from Swift: blocking code. `start()` runs a worker thread that calls `run` on itself, so a run is cancelled through
//! the `CancellationFlag` it gets (Swift cancels the task). The callbacks are called under the runner's lock, in the order the
//! changes happen; they must not call the runner. A run that panics ends `failed` instead of taking the queue down. Thread
//! priorities have no equivalent in the standard library, so there is no "user initiated" test.

use crate::l10n::tr;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::cancellation::CancellationFlag;
use crate::frame_project_file::FileBookmarking;
use crate::project_folder::ProjectFolder;
use crate::project_results::current_moment;
use crate::project_stack_run::{Configuration, ProjectRunError, ProjectStackRun};
use crate::stack_queue::{EntryStatus, StackQueue, StackQueueEntry};
use crate::stack_variant::Uuid;

/// What a finished run reports (Swift: `StackQueueRunner.Outcome`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    /// The files the run saved; they become the entry's `Finished` status.
    pub result_paths: Vec<String>,
    pub duration_seconds: Option<f64>,
    /// The lights the run stacked, for the seconds-per-light measurement.
    pub light_count: Option<usize>,
    /// Things that went wrong after the stacks were made; they are shown with the finished entry.
    pub warnings: Vec<String>,
}

/// How a run ends when it does not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The run saw its cancellation flag and stopped (Swift: `CancellationError`).
    Cancelled,
    /// The user's message of what went wrong.
    Failed(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Cancelled => f.write_str(&tr("Cancelled")),
            RunError::Failed(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for RunError {}

impl From<ProjectRunError> for RunError {
    fn from(error: ProjectRunError) -> RunError {
        if error.is_cancelled() {
            RunError::Cancelled
        } else {
            RunError::Failed(error.to_string())
        }
    }
}

/// How far a run is (0...1 of everything it does) and the step that reported last.
pub type Progress = Arc<dyn Fn(f64, Option<String>) + Send + Sync>;
/// Stacks the entry's project. Cancelling the entry sets the flag; return `RunError::Cancelled` (or any error) once it is set.
pub type Run = Arc<
    dyn Fn(&StackQueueEntry, &CancellationFlag, Progress) -> Result<Outcome, RunError>
        + Send
        + Sync,
>;

/// The run the apps use: `ProjectStackRun::run` on the entry's project folder, with its files as the entry's results.
pub fn project_run(
    configuration: Configuration,
    bookmarks: Arc<dyn FileBookmarking + Send + Sync>,
) -> Run {
    Arc::new(move |entry, cancellation, progress| {
        let folder = ProjectFolder::new(&entry.folder_path);
        let result = ProjectStackRun::run(
            &folder,
            bookmarks.as_ref(),
            &configuration,
            cancellation,
            |_| {},
            move |fraction, step| progress(fraction, step),
        )?;
        Ok(Outcome {
            result_paths: result
                .result_files
                .iter()
                .map(|file| file.to_string_lossy().into_owned())
                .collect(),
            duration_seconds: Some(result.duration_seconds),
            light_count: Some(result.light_count),
            warnings: result.warnings,
        })
    })
}

type ChangeCallback = Box<dyn Fn(&StackQueue) + Send + Sync>;
type WorkingCallback = Box<dyn Fn(bool) + Send + Sync>;
type FinishedCallback = Box<dyn Fn(&StackQueueEntry, &Outcome) + Send + Sync>;

/// The hooks of a runner; all optional.
pub struct Callbacks {
    /// Called with the queue after every change.
    pub on_change: ChangeCallback,
    /// Called with true when the runner starts working through the queue and with false when it stops (the queue is through, or was
    /// stopped and the running entry has ended), in that order.
    pub on_working_change: WorkingCallback,
    /// Called with an entry that finished and what its run returned, to measure the seconds per light.
    pub on_entry_finished: FinishedCallback,
    /// True while something else stacks (the main window's run): no entry starts until it is false. Asked before each entry.
    pub is_blocked: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Default for Callbacks {
    fn default() -> Callbacks {
        Callbacks {
            on_change: Box::new(|_| {}),
            on_working_change: Box::new(|_| {}),
            on_entry_finished: Box::new(|_, _| {}),
            is_blocked: Box::new(|| false),
        }
    }
}

struct State {
    queue: StackQueue,
    /// A worker thread is working through the queue (it also is while it waits for `is_blocked`).
    working: bool,
    stop_requested: bool,
    /// The running entry and the flag its run watches.
    current: Option<(Uuid, CancellationFlag)>,
    cancelled_by_user: bool,
}

struct Inner {
    state: Mutex<State>,
    /// Signalled when the worker stops and when `stop` or `start` change what it should do.
    changed: Condvar,
    run: Run,
    blocked_poll_interval: Duration,
    callbacks: Callbacks,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A callback that panicked must not make the queue unusable.
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Works through a `StackQueue` on a thread of its own.
#[derive(Clone)]
pub struct StackQueueRunner {
    inner: Arc<Inner>,
}

impl StackQueueRunner {
    /// `queue` is what the queue holds to begin with (from `StackQueueStore::load`); `blocked_poll_interval` is how often
    /// `is_blocked` is asked again while the queue waits.
    pub fn new(
        queue: StackQueue,
        blocked_poll_interval: Duration,
        callbacks: Callbacks,
        run: Run,
    ) -> StackQueueRunner {
        StackQueueRunner {
            inner: Arc::new(Inner {
                state: Mutex::new(State {
                    queue,
                    working: false,
                    stop_requested: false,
                    current: None,
                    cancelled_by_user: false,
                }),
                changed: Condvar::new(),
                run,
                blocked_poll_interval,
                callbacks,
            }),
        }
    }

    /// The queue as it stands now.
    pub fn queue(&self) -> StackQueue {
        self.inner.lock().queue.clone()
    }

    /// Whether the runner is working through the queue (it also is while it waits for `is_blocked`).
    pub fn is_working(&self) -> bool {
        self.inner.lock().working
    }

    // MARK: Changing the queue

    /// Appends a project folder; `None` when it already waits or runs. A queue that is working picks it up in turn.
    pub fn add(
        &self,
        folder: &std::path::Path,
        name: Option<&str>,
        light_count: Option<usize>,
    ) -> Option<Uuid> {
        let mut state = self.inner.lock();
        let id = state.queue.add(
            folder,
            name,
            light_count,
            current_moment(),
            Uuid::generate(),
        );
        if id.is_some() {
            (self.inner.callbacks.on_change)(&state.queue);
        }
        id
    }

    /// Takes an entry out; false for the running one.
    pub fn remove(&self, id: &Uuid) -> bool {
        let mut state = self.inner.lock();
        let removed = state.queue.remove(id);
        if removed {
            (self.inner.callbacks.on_change)(&state.queue);
        }
        removed
    }

    pub fn clear_finished(&self) {
        let mut state = self.inner.lock();
        let before = state.queue.entries().len();
        state.queue.clear_finished();
        if state.queue.entries().len() != before {
            (self.inner.callbacks.on_change)(&state.queue);
        }
    }

    /// Marks an entry that has not started as failed (a check before its turn found that it cannot run). An entry that already runs
    /// or is over is left alone: a check that comes back late must not end a run.
    pub fn fail(&self, id: &Uuid, message: &str) {
        let mut state = self.inner.lock();
        if state
            .queue
            .entry(id)
            .is_some_and(StackQueueEntry::is_waiting)
        {
            state.queue.mark_failed(id, message, current_moment());
            (self.inner.callbacks.on_change)(&state.queue);
        }
    }

    // MARK: Running

    /// Begins with the next waiting entry and goes on until none is left. Also lifts a `stop(true)`.
    pub fn start(&self) {
        let mut state = self.inner.lock();
        state.stop_requested = false;
        if state.working {
            self.inner.changed.notify_all();
            return;
        }
        state.working = true;
        let inner = Arc::clone(&self.inner);
        thread::Builder::new()
            .name("stack-queue".to_string())
            .spawn(move || work(&inner))
            .expect("a thread for the stack queue");
        (self.inner.callbacks.on_working_change)(true);
    }

    /// Cancels the entry with this id if it is the running one; any other id is ignored (a row's Cancel must not cancel its
    /// neighbour when the queue has moved on).
    pub fn cancel(&self, id: &Uuid) {
        let mut state = self.inner.lock();
        if state
            .current
            .as_ref()
            .is_some_and(|(current, _)| current == id)
        {
            cancel_current(&mut state);
        }
    }

    /// Cancels the running entry (it ends `Cancelled`); the queue goes on with the next one.
    pub fn cancel_current(&self) {
        cancel_current(&mut self.inner.lock());
    }

    /// Starts no further entry. With `after_current` the running entry is left to finish ("Stop Queue"), without it the entry is
    /// cancelled too ("Cancel All"). The waiting entries stay; `start()` goes on with them.
    pub fn stop(&self, after_current: bool) {
        let mut state = self.inner.lock();
        state.stop_requested = true;
        if !after_current {
            cancel_current(&mut state);
        }
        self.inner.changed.notify_all();
    }

    /// Returns when the runner has stopped working: the queue is through, or was stopped and the running entry has ended.
    pub fn wait_until_idle(&self) {
        let mut state = self.inner.lock();
        while state.working {
            state = self
                .inner
                .changed
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

fn cancel_current(state: &mut State) {
    if let Some((_, flag)) = &state.current {
        state.cancelled_by_user = true;
        flag.cancel();
    }
}

/// The worker thread: entry after entry until none waits or a stop was requested.
fn work(inner: &Arc<Inner>) {
    loop {
        let next = {
            let state = inner.lock();
            if state.stop_requested {
                None
            } else {
                state.queue.next_waiting().cloned()
            }
        };
        let Some(next) = next else { break };
        if (inner.callbacks.is_blocked)() {
            // Wakes early when `stop` or `start` change what the worker should do.
            let state = inner.lock();
            let _ = inner
                .changed
                .wait_timeout(state, inner.blocked_poll_interval);
            continue;
        }
        // An entry that cannot start (another one is marked running) would be asked for again at once: stop instead of spinning.
        if !run_entry(inner, &next) {
            break;
        }
    }
    let mut state = inner.lock();
    // A `start()` that came between the last look and here found the worker still working; it asked to go on, so look again.
    if !state.stop_requested
        && state.queue.next_waiting().is_some()
        && state.queue.running().is_none()
    {
        drop(state);
        return work(inner);
    }
    state.working = false;
    (inner.callbacks.on_working_change)(false);
    inner.changed.notify_all();
}

/// False when the entry could not be marked running.
fn run_entry(inner: &Arc<Inner>, entry: &StackQueueEntry) -> bool {
    let flag = CancellationFlag::new();
    {
        let mut state = inner.lock();
        if !state.queue.mark_running(&entry.id, current_moment()) {
            return false;
        }
        state.current = Some((entry.id.clone(), flag.clone()));
        state.cancelled_by_user = false;
        (inner.callbacks.on_change)(&state.queue);
    }
    let progress: Progress = {
        let inner = Arc::clone(inner);
        let id = entry.id.clone();
        Arc::new(move |fraction, step_name| apply_progress(&inner, &id, fraction, step_name))
    };
    let run = Arc::clone(&inner.run);
    let result = panic::catch_unwind(AssertUnwindSafe(|| run(entry, &flag, progress)))
        .unwrap_or_else(|_| {
            Err(RunError::Failed(
                "The run stopped unexpectedly.".to_string(),
            ))
        });

    let mut state = inner.lock();
    state.current = None;
    let now = current_moment();
    match result {
        Ok(outcome) => {
            state.queue.mark_finished(
                &entry.id,
                outcome.result_paths.clone(),
                outcome.warnings.clone(),
                now,
            );
            (inner.callbacks.on_change)(&state.queue);
            if let Some(finished) = state.queue.entry(&entry.id) {
                (inner.callbacks.on_entry_finished)(finished, &outcome);
            }
        }
        Err(error) => {
            // A run that was cancelled may end in any error its steps throw on the way out.
            match error {
                RunError::Failed(message) if !state.cancelled_by_user => {
                    state.queue.mark_failed(&entry.id, message, now);
                }
                _ => state.queue.mark_cancelled(&entry.id, now),
            }
            (inner.callbacks.on_change)(&state.queue);
        }
    }
    state.cancelled_by_user = false;
    true
}

/// Takes a progress report of the entry that is running; the bar never goes back.
fn apply_progress(inner: &Inner, id: &Uuid, fraction: f64, step_name: Option<String>) {
    let mut state = inner.lock();
    let Some(entry) = state.queue.running().filter(|entry| &entry.id == id) else {
        return;
    };
    let EntryStatus::Running {
        fraction: before,
        step_name: before_name,
    } = &entry.status
    else {
        return;
    };
    let next = if fraction >= *before {
        (fraction.clamp(0.0, 1.0), step_name)
    } else {
        (*before, before_name.clone())
    };
    // The pipeline reports for every frame; only a change is worth telling.
    if next.0 == *before && next.1 == *before_name {
        return;
    }
    state.queue.set_progress(id, next.0, next.1);
    (inner.callbacks.on_change)(&state.queue);
}
