//! Swift: `FrameAnalyzer.swift` (SIDEREA-254). Measures lights for the Analyze step and shares the work between everyone who asks: the
//! Analyze step, a stack that finds lights without a measurement, a second window. A light is measured at most once at a time,
//! whoever asks and however often; later callers wait for the running measurement and get its result. At most `max_concurrent`
//! measurements run across all callers, because a full-resolution frame takes a lot of memory while it is measured.
//!
//! A measurement belongs to the analyzer, not to the caller that started it: cancelling a caller only stops *its* waiting (the call
//! returns `StackingError::Cancelled`). A measurement that is already running always finishes and is stored, since another caller may
//! be waiting for it or will ask for it next; one that has not started yet is dropped when its last caller leaves. A measurement runs
//! on a thread of its own, not on the caller's. The store keys a record by the path as given, so callers must pass the same path
//! form each time (the project's frame paths). A measurement is also tied to the Bayer override it is made with (SIDEREA-123): the
//! same light asked for with another override is another measurement, stored and shared apart.
//!
//! Differences from Swift: the callers are threads (blocking calls) instead of tasks, and a caller's cancellation is a
//! `CancellationFlag` that the waiting call looks at every `CANCEL_POLL` instead of a task's cancellation handler.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use stack_core::BayerPattern;
use stack_io::ImageFormatRegistry;

use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::frame_analysis::{FrameAnalysis, FrameAnalysisOutcome, FrameMeasurement};
use crate::frame_analysis_store::{AnalysisStamp, FrameAnalysisStore};
use crate::step::StackingContext;

/// How often a waiting caller looks at its cancellation flag.
const CANCEL_POLL: Duration = Duration::from_millis(5);

/// Measures one light with a Bayer override; `Err` is the text a failed outcome carries (Swift: a thrown error's
/// `localizedDescription`).
pub type MeasureFn =
    dyn Fn(&Path, Option<BayerPattern>) -> Result<FrameMeasurement, String> + Send + Sync;

/// A light and the Bayer override it is measured with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    bayer_override: Option<BayerPattern>,
}

/// What a waiting caller receives: the position of the light in the caller's list and its outcome.
type Delivery = (usize, FrameAnalysisOutcome);

/// One light that is queued or being measured, and the callers waiting for its outcome.
#[derive(Default)]
struct Flight {
    started: bool,
    waiters: HashMap<u64, (usize, Sender<Delivery>)>,
}

#[derive(Default)]
struct State {
    flights: HashMap<Key, Flight>,
    /// Flights that wait for a free slot, oldest first.
    queue: VecDeque<Key>,
    running: usize,
    next_waiter: u64,
}

struct Inner {
    store: FrameAnalysisStore,
    max_concurrent: usize,
    measure: Arc<MeasureFn>,
    state: Mutex<State>,
}

/// Measures lights for the Analyze step; clones share the work.
#[derive(Clone)]
pub struct FrameAnalyzer {
    inner: Arc<Inner>,
}

impl FrameAnalyzer {
    /// A full-resolution frame needs about 550 MB while it is measured (mosaic, RGB and luminance): one per core, as many as the
    /// memory allows, never fewer than two (`StackingContext::default_concurrent_frames`).
    pub fn default_concurrency() -> usize {
        StackingContext::default_concurrent_frames()
    }

    /// An analyzer that reads the lights from disk (`ImageFormatRegistry::raw_sensor`) and measures them with `FrameAnalysis`.
    pub fn new(store: FrameAnalysisStore) -> FrameAnalyzer {
        let formats = ImageFormatRegistry::raw_sensor();
        FrameAnalyzer::with_measure(store, Self::default_concurrency(), move |path, bayer| {
            FrameAnalysis::analyze(path, bayer, &formats).map_err(|error| error.to_string())
        })
    }

    /// An analyzer with its own measurement (tests that count or gate the calls).
    pub fn with_measure(
        store: FrameAnalysisStore,
        max_concurrent: usize,
        measure: impl Fn(&Path, Option<BayerPattern>) -> Result<FrameMeasurement, String>
        + Send
        + Sync
        + 'static,
    ) -> FrameAnalyzer {
        FrameAnalyzer {
            inner: Arc::new(Inner {
                store,
                max_concurrent: max_concurrent.max(1),
                measure: Arc::new(measure),
                state: Mutex::new(State::default()),
            }),
        }
    }

    pub fn store(&self) -> &FrameAnalysisStore {
        &self.inner.store
    }

    /// True while a measurement is running or waiting for a slot.
    pub fn is_measuring(&self) -> bool {
        !self.inner.lock().flights.is_empty()
    }

    /// How many lights wait for a free slot (tests: a caller has really registered).
    pub fn queued_count(&self) -> usize {
        self.inner.lock().queue.len()
    }

    /// The outcome of every light in `paths`, measured with `bayer_override` (`StackingSettings::bayer_override`). Stored outcomes are
    /// returned without measuring, a light another caller is measuring is awaited, the rest is measured (a failed read becomes
    /// `Failed`) and stored. `on_each` is called once per light as its outcome is known, stored ones first; a measured outcome is
    /// already in the store then. Blocks until every outcome is known. When `cancel` is set the call stops waiting and returns
    /// `StackingError::Cancelled`; the measurements it started keep running (see the module's text), and the outcomes of a
    /// cancelled call are stored but not returned.
    pub fn analyze(
        &self,
        paths: &[PathBuf],
        bayer_override: Option<BayerPattern>,
        cancel: &CancellationFlag,
        on_each: &mut dyn FnMut(&Path, &FrameAnalysisOutcome),
    ) -> Result<BTreeMap<PathBuf, FrameAnalysisOutcome>, StackingError> {
        cancel.check()?;
        let mut seen = std::collections::HashSet::new();
        let unique: Vec<&PathBuf> = paths.iter().filter(|path| seen.insert(*path)).collect();

        let owned: Vec<PathBuf> = unique.iter().map(|path| (*path).clone()).collect();
        let mut outcomes = self.inner.store.outcomes(&owned, bayer_override);
        for path in &owned {
            if let Some(outcome) = outcomes.get(path) {
                on_each(path, outcome);
            }
        }
        let missing: Vec<&PathBuf> = owned
            .iter()
            .filter(|path| !outcomes.contains_key(*path))
            .collect();
        if missing.is_empty() {
            return Ok(outcomes);
        }

        let (sender, receiver) = mpsc::channel::<Delivery>();
        let mut registered: Vec<(Key, u64)> = Vec::new();
        for (index, path) in missing.iter().enumerate() {
            let key = Key {
                path: (*path).clone(),
                bayer_override,
            };
            let id = self.inner.join(&key, index, sender.clone());
            registered.push((key, id));
        }
        drop(sender);

        let mut remaining = missing.len();
        while remaining > 0 {
            if cancel.is_cancelled() {
                for (key, id) in &registered {
                    self.inner.leave(key, *id);
                }
                return Err(StackingError::Cancelled);
            }
            match receiver.recv_timeout(CANCEL_POLL) {
                Ok((index, outcome)) => {
                    remaining -= 1;
                    let path = missing[index];
                    on_each(path, &outcome);
                    outcomes.insert(path.clone(), outcome);
                }
                Err(RecvTimeoutError::Timeout) => {}
                // Every sender is gone without an outcome for each light: only a panic in the analyzer itself gets here.
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(StackingError::Other(
                        "The frame analysis stopped unexpectedly.".to_string(),
                    ));
                }
            }
        }
        Ok(outcomes)
    }
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers a caller as a waiter of `key`'s flight, starting the flight when nobody has. Returns the waiter's id.
    fn join(self: &Arc<Inner>, key: &Key, index: usize, sender: Sender<Delivery>) -> u64 {
        let mut state = self.lock();
        let id = state.next_waiter;
        state.next_waiter += 1;
        if !state.flights.contains_key(key) {
            // Another caller may have finished this light between the caller's first look at the store and now.
            if let Some(stored) = self.store.outcome(&key.path, key.bayer_override) {
                let _ = sender.send((index, stored));
                return id;
            }
            state.flights.insert(key.clone(), Flight::default());
            state.queue.push_back(key.clone());
        }
        if let Some(flight) = state.flights.get_mut(key) {
            flight.waiters.insert(id, (index, sender));
        }
        self.start_queued(&mut state);
        id
    }

    /// A caller stops waiting. A flight nobody waits for and that has not started is dropped; a running one finishes.
    fn leave(&self, key: &Key, id: u64) {
        let mut state = self.lock();
        let Some(flight) = state.flights.get_mut(key) else {
            return;
        };
        // Nothing to do when the flight finished first and already delivered to this waiter.
        if flight.waiters.remove(&id).is_none() {
            return;
        }
        if flight.waiters.is_empty() && !flight.started {
            state.flights.remove(key);
            state.queue.retain(|queued| queued != key);
        }
    }

    /// Starts queued flights while a slot is free. A measurement is long, blocking work, so it runs on a thread of its own: no
    /// caller's cancellation can reach it. It saves its outcome and then reports back to `finish`.
    fn start_queued(self: &Arc<Inner>, state: &mut State) {
        while state.running < self.max_concurrent {
            let Some(key) = state.queue.pop_front() else {
                break;
            };
            let Some(flight) = state.flights.get_mut(&key) else {
                continue;
            };
            flight.started = true;
            state.running += 1;
            let inner = Arc::clone(self);
            let worker_key = key.clone();
            let spawned = std::thread::Builder::new()
                .name("frame-analysis".to_string())
                .spawn(move || inner.measure_and_finish(&worker_key));
            if spawned.is_err() {
                // No thread to measure on: the waiters get a failure now (as a failed read would) and the slot is free again.
                let waiters = state
                    .flights
                    .remove(&key)
                    .map(|flight| flight.waiters)
                    .unwrap_or_default();
                state.running -= 1;
                let outcome =
                    FrameAnalysisOutcome::Failed("Could not start a measurement.".to_string());
                for (index, sender) in waiters.into_values() {
                    let _ = sender.send((index, outcome.clone()));
                }
            }
        }
    }

    fn measure_and_finish(self: &Arc<Inner>, key: &Key) {
        // Taken before the light is read: a light that changes while it is measured (or is still being written by the capture
        // software, which reads as a truncated file) then mismatches on the next lookup.
        let stamp = AnalysisStamp::of(&key.path);
        let measure = Arc::clone(&self.measure);
        let outcome = match catch_unwind(AssertUnwindSafe(|| {
            measure(&key.path, key.bayer_override)
        })) {
            Ok(Ok(measurement)) => FrameAnalysisOutcome::Measured(measurement),
            Ok(Err(reason)) => FrameAnalysisOutcome::Failed(reason),
            Err(_) => FrameAnalysisOutcome::Failed("The measurement stopped unexpectedly.".into()),
        };
        // A record that cannot be written still reaches the waiting callers; it is measured again next time.
        let _ = self
            .store
            .save_with_stamp(&outcome, &key.path, &stamp, key.bayer_override);
        let mut state = self.lock();
        state.running -= 1;
        // Removed before the waiters are told, so a caller that comes back at once finds the stored record.
        let waiters = state
            .flights
            .remove(key)
            .map(|flight| flight.waiters)
            .unwrap_or_default();
        for (index, sender) in waiters.into_values() {
            let _ = sender.send((index, outcome.clone()));
        }
        self.start_queued(&mut state);
    }
}
