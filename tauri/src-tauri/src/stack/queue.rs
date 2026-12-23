//! The stack queue (SIDEREA-259; Swift: `StackQueueModel`, `StackQueueWindow`): project folders that are stacked one after another while
//! the person keeps working. The runner, the entries and the saved file are the core's (`StackQueueRunner`, `StackQueueStore`); this
//! adds what the app decides: the file's place, the pre-check of a folder, the estimate of the time left, waiting while the main window
//! stacks, and the state the window draws.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Duration;

use serde::Serialize;
use stack_stacking::project_results::current_moment;
use stack_stacking::project_stack_run::Configuration;
use stack_stacking::stack_queue::{EntryStatus, StackQueue, StackQueueEntry};
use stack_stacking::stack_queue_estimate::{Measurement, StackQueueEstimate};
use stack_stacking::stack_queue_file::StackQueueStore;
use stack_stacking::stack_queue_runner::{Callbacks, StackQueueRunner, project_run};
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder, ProjectStackRun};

use super::activity::Activity;
use super::run::Emit;
use crate::l10n::{tr, trf};

/// The name of the event the queue tells the window with.
pub const EVENT: &str = "stack-queue-event";

/// How often a queue that waits for the main window's stack asks again.
const BLOCKED_POLL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryDto {
    pub id: String,
    pub name: String,
    pub folder_path: String,
    /// "waiting", "running", "finished", "failed" or "cancelled".
    pub status: &'static str,
    pub fraction: Option<f64>,
    pub step_name: Option<String>,
    pub result_paths: Vec<String>,
    pub message: Option<String>,
    pub warnings: Vec<String>,
    /// The project is open in the main window with unsaved changes: the queue stacks the saved state.
    pub saved_state_only: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueDto {
    pub entries: Vec<EntryDto>,
    /// Entries that wait or run.
    pub open_count: usize,
    pub has_finished: bool,
    pub is_working: bool,
    pub is_stopping: bool,
    /// The queue waits for the stack of the main window to end.
    pub is_blocked_by_main_stack: bool,
    pub remaining_seconds: Option<f64>,
    /// "Queue 3 · about 1 h 20 min left"; empty without open entries.
    pub status_text: String,
    /// The folder the queue stacks right now (or is about to), so the main window can lock it.
    pub running_folder: Option<String>,
    pub can_start: bool,
}

/// What the queue needs from the app.
pub struct QueueEnvironment {
    pub file: PathBuf,
    pub configuration: Configuration,
    pub activity: Activity,
    pub emit: Emit,
}

struct Shared {
    store: StackQueueStore,
    activity: Activity,
    emit: Emit,
    configuration: Configuration,
    measurement: Mutex<Measurement>,
    stopping: AtomicBool,
    /// Mirrors `StackQueueRunner::is_working`: the runner calls its hooks with its own lock held, so a hook must not ask the runner.
    working: AtomicBool,
    /// Held while the queue works, so the system does not nap the app or sleep under a long run (the queue's thread belongs to the core).
    awake: Mutex<Option<super::keep_awake::Awake>>,
    /// The project folder the main window has open, and whether it has unsaved changes.
    open_project: Mutex<Option<(PathBuf, bool)>>,
    runner: OnceLock<StackQueueRunner>,
    /// Where the results of a finished entry are mirrored to (iCloud Drive), if the app says so.
    mirror: Mutex<Option<super::mirror::MirrorRoot>>,
}

pub struct QueueService {
    shared: Arc<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// "1 h 20 min": hours and minutes, never less than a minute (Swift: `StackQueueModel.duration`).
pub fn duration_text(seconds: f64) -> String {
    let minutes = ((seconds / 60.0).round() as i64).max(1);
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

impl Shared {
    fn runner(&self) -> &StackQueueRunner {
        self.runner
            .get()
            .expect("the runner is set when the service is made")
    }

    fn dto(&self) -> QueueDto {
        self.dto_of(&self.runner().queue())
    }

    fn dto_of(&self, queue: &StackQueue) -> QueueDto {
        let is_working = self.working.load(Ordering::SeqCst);
        let open = lock(&self.open_project).clone();
        let key_of = |path: &str| StackQueue::folder_key(Path::new(path));
        let entries: Vec<EntryDto> = queue
            .entries()
            .iter()
            .map(|entry| {
                entry_dto(
                    entry,
                    open.as_ref().is_some_and(|(folder, dirty)| {
                        *dirty && StackQueue::folder_key(folder) == key_of(&entry.folder_path)
                    }),
                )
            })
            .collect();
        let open_count = queue
            .entries()
            .iter()
            .filter(|entry| !entry.is_done())
            .count();
        let blocked =
            is_working && self.activity.current().is_some() && queue.next_waiting().is_some();
        let remaining = StackQueueEstimate::remaining_seconds(
            queue,
            lock(&self.measurement).seconds_per_light(),
            current_moment(),
        );
        let status_text = if open_count == 0 {
            String::new()
        } else {
            match remaining {
                Some(seconds) => trf(
                    "Queue %lld · about %@ left",
                    &[&open_count, &duration_text(seconds)],
                ),
                None => trf("Queue %lld", &[&open_count]),
            }
        };
        // The queue stacks this folder now, or next when nothing runs and the main window does not either.
        let running_folder = queue
            .running()
            .map(|entry| entry.folder_path.clone())
            .or_else(|| {
                (is_working && !blocked)
                    .then(|| queue.next_waiting().map(|entry| entry.folder_path.clone()))
                    .flatten()
            });
        QueueDto {
            has_finished: queue.entries().iter().any(StackQueueEntry::is_done),
            can_start: queue.next_waiting().is_some(),
            entries,
            open_count,
            is_working,
            is_stopping: is_working && self.stopping.load(Ordering::SeqCst),
            is_blocked_by_main_stack: blocked,
            remaining_seconds: remaining,
            status_text,
            running_folder,
        }
    }

    fn announce_queue(&self, queue: &StackQueue) {
        if let Ok(value) = serde_json::to_value(self.dto_of(queue)) {
            (self.emit)(EVENT, value);
        }
    }

    fn announce(&self) {
        self.announce_queue(&self.runner().queue());
    }
}

fn entry_dto(entry: &StackQueueEntry, saved_state_only: bool) -> EntryDto {
    let mut dto = EntryDto {
        id: entry.id.to_string(),
        name: entry.name.clone(),
        folder_path: entry.folder_path.clone(),
        status: "waiting",
        fraction: None,
        step_name: None,
        result_paths: Vec::new(),
        message: None,
        warnings: entry.warnings.clone(),
        saved_state_only,
    };
    match &entry.status {
        EntryStatus::Waiting => {}
        EntryStatus::Running {
            fraction,
            step_name,
        } => {
            dto.status = "running";
            dto.fraction = Some(*fraction);
            dto.step_name = step_name.clone();
        }
        EntryStatus::Finished { result_paths } => {
            dto.status = "finished";
            dto.result_paths = result_paths.clone();
        }
        EntryStatus::Failed { message } => {
            dto.status = "failed";
            dto.message = Some(message.clone());
        }
        EntryStatus::Cancelled => dto.status = "cancelled",
    }
    dto
}

impl QueueService {
    /// Loads the saved queue (an entry that ran when the app ended waits again) and makes the runner.
    pub fn new(environment: QueueEnvironment) -> QueueService {
        let store = StackQueueStore::new(environment.file);
        let queue = store.load();
        let shared = Arc::new(Shared {
            store,
            activity: environment.activity,
            emit: environment.emit,
            configuration: environment.configuration,
            measurement: Mutex::new(Measurement::new()),
            stopping: AtomicBool::new(false),
            working: AtomicBool::new(false),
            awake: Mutex::new(None),
            open_project: Mutex::new(None),
            runner: OnceLock::new(),
            mirror: Mutex::new(None),
        });
        let weak: Weak<Shared> = Arc::downgrade(&shared);
        let callbacks = Callbacks {
            on_change: {
                let weak = weak.clone();
                Box::new(move |queue| {
                    if let Some(shared) = weak.upgrade() {
                        // The file is the queue's: a failed save loses nothing of the run itself.
                        let _ = shared.store.save(queue);
                        shared.announce_queue(queue);
                    }
                })
            },
            on_working_change: {
                let weak = weak.clone();
                Box::new(move |working| {
                    if let Some(shared) = weak.upgrade() {
                        shared.activity.set_queue_working(working);
                        shared.working.store(working, Ordering::SeqCst);
                        *lock(&shared.awake) =
                            working.then(|| super::keep_awake::Awake::hold("Stacking the queue"));
                        if !working {
                            shared.stopping.store(false, Ordering::SeqCst);
                        }
                        // The runner holds its lock while it calls this hook, so the announcement reads the queue from another thread.
                        std::thread::spawn(move || shared.announce());
                    }
                })
            },
            on_entry_finished: {
                let weak = weak.clone();
                Box::new(move |_, outcome| {
                    if let (Some(shared), Some(seconds), Some(lights)) = (
                        weak.upgrade(),
                        outcome.duration_seconds,
                        outcome.light_count,
                    ) {
                        lock(&shared.measurement).record(seconds, lights);
                    }
                })
            },
            is_blocked: {
                let weak = weak.clone();
                Box::new(move || {
                    weak.upgrade()
                        .is_some_and(|shared| shared.activity.current().is_some())
                })
            },
        };
        let inner = project_run(shared.configuration.clone(), Arc::new(NoBookmarks));
        // An entry that stacked is mirrored when the app asks for it; a failure becomes a warning of the entry (there is no window to tell).
        let run: stack_stacking::stack_queue_runner::Run = {
            let weak = weak.clone();
            let zone = shared.configuration.time_zone.clone();
            Arc::new(move |entry, cancellation, progress| {
                let mut outcome = inner(entry, cancellation, progress)?;
                let mirror = weak
                    .upgrade()
                    .and_then(|shared| lock(&shared.mirror).clone());
                if let Some(root) = mirror {
                    let folder = ProjectFolder::new(&entry.folder_path);
                    if let Ok(project) = FrameProject::open(&folder, &NoBookmarks, &zone) {
                        outcome
                            .warnings
                            .extend(super::mirror::after_run(&root, &project, &folder));
                    }
                }
                Ok(outcome)
            })
        };
        let runner = StackQueueRunner::new(queue, BLOCKED_POLL, callbacks, run);
        let _ = shared.runner.set(runner);
        QueueService { shared }
    }

    /// Tells where the results of a finished entry are mirrored to (SIDEREA-138).
    pub fn set_mirror(&self, root: super::mirror::MirrorRoot) {
        *lock(&self.shared.mirror) = Some(root);
    }

    pub fn state(&self) -> QueueDto {
        self.shared.dto()
    }

    /// Whether a run of the queue is under way or waits to start (quitting asks).
    pub fn is_working(&self) -> bool {
        self.shared.working.load(Ordering::SeqCst)
    }

    /// Whether an entry runs right now.
    pub fn is_running(&self) -> bool {
        self.shared.runner().queue().running().is_some()
    }

    /// Tells the queue which project the main window has open and whether it has unsaved changes (the row says "stacks the saved state").
    pub fn set_open_project(&self, folder: Option<(PathBuf, bool)>) {
        *lock(&self.shared.open_project) = folder;
        self.shared.announce();
    }

    /// Why the project in `folder` cannot be opened in the main window right now (the queue is stacking it), `None` when it can.
    pub fn refusal_for_opening(&self, folder: &Path) -> Option<String> {
        let dto = self.state();
        let key = StackQueue::folder_key(folder);
        dto.running_folder
            .filter(|running| StackQueue::folder_key(Path::new(running)) == key)
            .and_then(|running| {
                let queue = self.shared.runner().queue();
                queue
                    .entries()
                    .iter()
                    .find(|entry| entry.folder_path == running)
                    .map(|entry| {
                        trf(
                            "The stack queue is stacking “%@” right now. Open it again when the run is through, or cancel it in the Stack Queue window.",
                            &[&entry.name],
                        )
                    })
            })
    }

    /// Adds project folders; the answers are what went wrong with them, one text each. A folder is checked at once, so a project that cannot
    /// be stacked without a window (nothing to stack, a mosaic that is not solved) fails now and not hours later.
    pub fn add(&self, folders: &[(PathBuf, Option<String>)]) -> Vec<String> {
        let runner = self.shared.runner();
        let mut problems = Vec::new();
        for (path, name) in folders {
            let folder = ProjectFolder::new(path);
            let label = path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            if !folder.has_manifest() {
                problems.push(trf(
                    "“%@” is not a Siderea Stack project folder.",
                    &[&label],
                ));
                continue;
            }
            let lights = StackQueueEstimate::light_count(&folder);
            let Some(id) = runner.add(path, name.as_deref(), lights) else {
                problems.push(trf("“%@” is in the stack queue already.", &[&label]));
                continue;
            };
            if let Err(error) =
                ProjectStackRun::check(&folder, &NoBookmarks, &self.shared.configuration)
            {
                runner.fail(&id, &error.to_string());
            }
        }
        problems
    }

    pub fn remove(&self, id: &str) {
        if let Some(id) = self.entry_id(id) {
            self.shared.runner().remove(&id);
        }
    }

    pub fn clear_finished(&self) {
        self.shared.runner().clear_finished();
    }

    pub fn start(&self) {
        self.shared.stopping.store(false, Ordering::SeqCst);
        self.shared.runner().start();
    }

    /// Finishes the running project, then waits ("Stop After Current").
    pub fn stop_after_current(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.shared.runner().stop(true);
        self.shared.announce();
    }

    /// Cancels the running project and stops; the waiting ones stay ("Cancel All").
    pub fn cancel_all(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.shared.runner().stop(false);
        self.shared.announce();
    }

    pub fn cancel(&self, id: &str) {
        if let Some(id) = self.entry_id(id) {
            self.shared.runner().cancel(&id);
        }
    }

    /// Quitting: the running entry is cancelled, the waiting ones stay in the queue's file.
    pub fn stop_for_quit(&self) {
        self.shared.runner().stop(false);
        self.shared.runner().wait_until_idle();
    }

    pub fn wait_until_idle(&self) {
        self.shared.runner().wait_until_idle();
    }

    fn entry_id(&self, id: &str) -> Option<stack_stacking::stack_variant::Uuid> {
        self.shared
            .runner()
            .queue()
            .entries()
            .iter()
            .find(|entry| entry.id.to_string() == id)
            .map(|entry| entry.id.clone())
    }
}

/// The note the queue shows when the main window's stack blocks it.
pub fn blocked_note() -> String {
    tr("waiting for the stack in the main window to end")
}
