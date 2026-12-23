//! Swift: `FrameAnalyzerTests` (SIDEREA-254). The flight table of the analyzer: shared measurements, the cap on concurrent ones, the
//! stored outcomes and what a cancelled caller leaves behind. Callers are threads here, a cancellation is a `CancellationFlag`.

mod common;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::TempDir;
use stack_core::BayerPattern;
use stack_stacking::{
    CancellationFlag, FrameAnalysisOutcome, FrameAnalysisStore, FrameAnalyzer, FrameMeasurement,
    FrameMetrics, StackingError, StarMark,
};

fn sample() -> FrameMeasurement {
    FrameMeasurement {
        metrics: FrameMetrics {
            stars: 300,
            fwhm: Some(2.5),
            background: 0.05,
            roundness: Some(1.1),
            signal: Some(4000.0),
        },
        stars: vec![StarMark {
            x: 1.0,
            y: 2.0,
            fwhm: 2.5,
            elongation: 1.1,
        }],
    }
}

fn measured() -> FrameAnalysisOutcome {
    FrameAnalysisOutcome::Measured(sample())
}

/// A project folder with `count` light files and a store in its `cache/analysis`.
fn fixture(count: usize) -> (TempDir, Vec<PathBuf>, FrameAnalysisStore) {
    let root = TempDir::new();
    let urls = (0..count)
        .map(|index| {
            let url = root.join(&format!("light{index}.fits"));
            fs::write(&url, [0u8; 4]).unwrap();
            url
        })
        .collect();
    let store = FrameAnalysisStore::new(root.join("cache/analysis"));
    (root, urls, store)
}

/// Polls `condition` until it holds; fails the test instead of hanging when it never does.
fn eventually(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !condition() {
        assert!(Instant::now() < deadline, "The condition never became true");
        thread::sleep(Duration::from_millis(5));
    }
}

fn analyze(
    analyzer: &FrameAnalyzer,
    paths: &[PathBuf],
) -> Result<BTreeMap<PathBuf, FrameAnalysisOutcome>, StackingError> {
    analyzer.analyze(paths, None, &CancellationFlag::new(), &mut |_, _| {})
}

/// Counts the calls of an injected measure closure and the most that ran at the same time. With `rendezvous` the first
/// measurements wait (bounded) until two of them are inside at once, so a test sees the cap reached without depending on how the
/// threads happen to be scheduled.
struct Probe {
    state: Mutex<ProbeState>,
    delay: Duration,
    rendezvous: bool,
}

#[derive(Default)]
struct ProbeState {
    calls: HashMap<PathBuf, usize>,
    current: usize,
    peak: usize,
}

impl Probe {
    fn new(delay_ms: u64, rendezvous: bool) -> Arc<Probe> {
        Arc::new(Probe {
            state: Mutex::default(),
            delay: Duration::from_millis(delay_ms),
            rendezvous,
        })
    }

    fn calls(&self, url: &Path) -> Option<usize> {
        self.state.lock().unwrap().calls.get(url).copied()
    }

    fn peak(&self) -> usize {
        self.state.lock().unwrap().peak
    }

    fn measure(&self, url: &Path) -> Result<FrameMeasurement, String> {
        {
            let mut state = self.state.lock().unwrap();
            *state.calls.entry(url.to_path_buf()).or_default() += 1;
            state.current += 1;
            state.peak = state.peak.max(state.current);
        }
        if self.rendezvous {
            let deadline = Instant::now() + Duration::from_secs(30);
            while self.state.lock().unwrap().peak < 2 && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(1));
            }
        }
        thread::sleep(self.delay);
        self.state.lock().unwrap().current -= 1;
        Ok(sample())
    }

    fn analyzer(self: &Arc<Probe>, store: &FrameAnalysisStore, max: usize) -> FrameAnalyzer {
        let probe = Arc::clone(self);
        FrameAnalyzer::with_measure(store.clone(), max, move |url, _| probe.measure(url))
    }
}

/// A measure closure that records its start and then blocks until the test opens the gate.
struct Gate {
    permits: Mutex<usize>,
    opened: Condvar,
    calls: Mutex<HashMap<PathBuf, usize>>,
}

impl Gate {
    fn new() -> Arc<Gate> {
        Arc::new(Gate {
            permits: Mutex::new(0),
            opened: Condvar::new(),
            calls: Mutex::default(),
        })
    }

    fn measure(&self, url: &Path) -> Result<FrameMeasurement, String> {
        *self
            .calls
            .lock()
            .unwrap()
            .entry(url.to_path_buf())
            .or_default() += 1;
        // Only there so a bug cannot hang the run.
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut permits = self.permits.lock().unwrap();
        while *permits == 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "The gate was never opened");
            permits = self.opened.wait_timeout(permits, left).unwrap().0;
        }
        *permits -= 1;
        Ok(sample())
    }

    fn count(&self, url: &Path) -> Option<usize> {
        self.calls.lock().unwrap().get(url).copied()
    }

    fn total(&self) -> usize {
        self.calls.lock().unwrap().values().sum()
    }

    fn wait_for_start(&self) {
        eventually(|| !self.calls.lock().unwrap().is_empty());
    }

    /// Lets `count` measurements (running now or later) finish.
    fn release(&self, count: usize) {
        *self.permits.lock().unwrap() += count;
        self.opened.notify_all();
    }

    fn analyzer(self: &Arc<Gate>, store: &FrameAnalysisStore, max: usize) -> FrameAnalyzer {
        let gate = Arc::clone(self);
        FrameAnalyzer::with_measure(store.clone(), max, move |url, _| gate.measure(url))
    }
}

#[test]
fn the_bayer_override_reaches_the_measurement_and_a_change_measures_again() {
    let (_root, urls, store) = fixture(1);
    let seen: Arc<Mutex<Vec<Option<BayerPattern>>>> = Arc::default();
    let log = Arc::clone(&seen);
    let analyzer = FrameAnalyzer::with_measure(store.clone(), 2, move |_, bayer| {
        log.lock().unwrap().push(bayer);
        Ok(sample())
    });
    let cancel = CancellationFlag::new();

    analyzer
        .analyze(&urls, None, &cancel, &mut |_, _| {})
        .unwrap();
    analyzer
        .analyze(&urls, Some(BayerPattern::Rggb), &cancel, &mut |_, _| {})
        .unwrap();
    // The record of a light holds the latest measurement: asking again for the same override measures nothing.
    analyzer
        .analyze(&urls, Some(BayerPattern::Rggb), &cancel, &mut |_, _| {})
        .unwrap();

    assert_eq!(*seen.lock().unwrap(), vec![None, Some(BayerPattern::Rggb)]);
    assert!(store.outcome(&urls[0], Some(BayerPattern::Rggb)).is_some());
    assert!(store.outcome(&urls[0], None).is_none());
}

#[test]
fn a_stored_frame_is_not_measured_again() {
    let (_root, urls, store) = fixture(3);
    let probe = Probe::new(0, false);
    let analyzer = probe.analyzer(&store, 2);

    let first = analyze(&analyzer, &urls).unwrap();
    let second = analyze(&analyzer, &urls).unwrap();

    assert_eq!(first.len(), 3);
    assert_eq!(second, first);
    assert!(urls.iter().all(|url| probe.calls(url) == Some(1)));
    assert!(
        urls.iter()
            .all(|url| store.outcome(url, None) == Some(measured()))
    );
    assert!(!analyzer.is_measuring());
}

#[test]
fn two_callers_share_one_measurement_per_frame() {
    let (_root, urls, store) = fixture(4);
    let probe = Probe::new(50, false);
    let analyzer = probe.analyzer(&store, 2);

    let (first, second) = thread::scope(|scope| {
        let a = scope.spawn(|| analyze(&analyzer, &urls));
        let b = scope.spawn(|| analyze(&analyzer, &urls));
        (a.join().unwrap().unwrap(), b.join().unwrap().unwrap())
    });

    assert_eq!(first.len(), 4);
    assert_eq!(second, first);
    assert!(urls.iter().all(|url| probe.calls(url) == Some(1)));
}

#[test]
fn no_more_than_max_concurrent_run_at_once() {
    let (_root, urls, store) = fixture(6);
    let probe = Probe::new(20, true);
    let analyzer = probe.analyzer(&store, 2);

    // Two callers with different halves, so the cap has to hold across callers.
    thread::scope(|scope| {
        let a = scope.spawn(|| analyze(&analyzer, &urls[0..4]));
        let b = scope.spawn(|| analyze(&analyzer, &urls[2..6]));
        a.join().unwrap().unwrap();
        b.join().unwrap().unwrap();
    });

    assert_eq!(probe.peak(), 2);
    assert!(urls.iter().all(|url| probe.calls(url) == Some(1)));
}

#[test]
fn a_failing_read_is_stored_as_failed() {
    let (_root, urls, store) = fixture(2);
    let failing = urls[0].clone();
    let calls: Arc<Mutex<HashMap<PathBuf, usize>>> = Arc::default();
    let log = Arc::clone(&calls);
    let broken = failing.clone();
    let analyzer = FrameAnalyzer::with_measure(store.clone(), 2, move |url, _| {
        *log.lock().unwrap().entry(url.to_path_buf()).or_default() += 1;
        if url == broken {
            Err("boom".to_string())
        } else {
            Ok(sample())
        }
    });

    let outcomes = analyze(&analyzer, &urls).unwrap();
    let again = analyze(&analyzer, &urls).unwrap();

    assert_eq!(
        outcomes[&failing],
        FrameAnalysisOutcome::Failed("boom".into())
    );
    assert_eq!(outcomes[&urls[1]], measured());
    assert_eq!(
        store.outcome(&failing, None),
        Some(FrameAnalysisOutcome::Failed("boom".into()))
    );
    assert_eq!(again, outcomes);
    assert_eq!(calls.lock().unwrap()[&failing], 1);
    assert!(!analyzer.is_measuring());
}

#[test]
fn cancelling_one_caller_does_not_stop_the_other() {
    let (_root, urls, store) = fixture(4);
    let gate = Gate::new();
    let analyzer = gate.analyzer(&store, 2);
    let cancel_a = CancellationFlag::new();

    thread::scope(|scope| {
        let a = scope.spawn(|| analyzer.analyze(&urls, None, &cancel_a, &mut |_, _| {}));
        let b = scope.spawn(|| analyze(&analyzer, &urls));
        gate.wait_for_start();
        cancel_a.cancel();
        // The cancelled caller stops waiting although its measurements are still blocked.
        assert!(matches!(a.join().unwrap(), Err(StackingError::Cancelled)));

        gate.release(urls.len());
        let outcomes = b.join().unwrap().unwrap();

        assert_eq!(outcomes.len(), 4);
        assert!(outcomes.values().all(|outcome| *outcome == measured()));
    });
    assert!(urls.iter().all(|url| gate.count(url) == Some(1)));
    assert!(
        urls.iter()
            .all(|url| store.outcome(url, None) == Some(measured()))
    );
    eventually(|| !analyzer.is_measuring());
}

#[test]
fn a_cancelled_caller_leaves_nothing_queued_behind() {
    let (_root, urls, store) = fixture(5);
    let gate = Gate::new();
    let analyzer = gate.analyzer(&store, 1);
    let cancel = CancellationFlag::new();

    thread::scope(|scope| {
        let a = scope.spawn(|| analyzer.analyze(&urls, None, &cancel, &mut |_, _| {}));
        gate.wait_for_start();
        cancel.cancel();
        assert!(a.join().unwrap().is_err());
    });
    gate.release(urls.len());

    // The running measurement finishes and stays stored; the ones still waiting for a slot are dropped.
    eventually(|| !analyzer.is_measuring());
    assert_eq!(gate.total(), 1);
    assert_eq!(
        urls.iter()
            .filter(|url| store.outcome(url, None).is_some())
            .count(),
        1
    );

    // Another caller measures the rest and reuses the stored one.
    let outcomes = analyze(&analyzer, &urls).unwrap();
    assert_eq!(outcomes.len(), 5);
    assert!(urls.iter().all(|url| gate.count(url) == Some(1)));
}

#[test]
fn a_cancelled_waiter_gives_back_its_slot() {
    let (_root, urls, store) = fixture(3);
    let gate = Gate::new();
    let analyzer = gate.analyzer(&store, 1);
    let cancel = CancellationFlag::new();

    thread::scope(|scope| {
        let first = scope.spawn(|| analyze(&analyzer, &urls[0..1]));
        gate.wait_for_start();
        // Queued behind the running measurement; cancelled only once it really waits for a slot.
        let queued = scope.spawn(|| analyzer.analyze(&urls[1..2], None, &cancel, &mut |_, _| {}));
        eventually(|| analyzer.queued_count() == 1);
        cancel.cancel();
        assert!(matches!(
            queued.join().unwrap(),
            Err(StackingError::Cancelled)
        ));
        assert_eq!(analyzer.queued_count(), 0);

        gate.release(3);
        first.join().unwrap().unwrap();
    });
    eventually(|| !analyzer.is_measuring());

    // The dropped light was never measured, and a later caller still gets the slot.
    assert_eq!(gate.count(&urls[1]), None);
    let outcomes = analyze(&analyzer, &urls[2..3]).unwrap();
    assert_eq!(outcomes[&urls[2]], measured());
}

#[test]
fn a_file_changed_while_it_is_measured_is_measured_again_next_time() {
    let (_root, urls, store) = fixture(1);
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let analyzer = FrameAnalyzer::with_measure(store.clone(), 2, move |url, _| {
        // The capture software is still writing the file, or it is replaced, while it is measured.
        let count = counter.fetch_add(1, Ordering::SeqCst) + 1;
        fs::write(url, vec![0u8; 4 + count]).unwrap();
        Ok(sample())
    });

    let first = analyze(&analyzer, &urls).unwrap();

    assert_eq!(first[&urls[0]], measured());
    assert_eq!(store.outcome(&urls[0], None), None);
    analyze(&analyzer, &urls).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn a_frame_listed_twice_is_measured_once() {
    let (_root, urls, store) = fixture(2);
    let probe = Probe::new(0, false);
    let analyzer = probe.analyzer(&store, 2);
    let mut reported = 0;

    let listed = [
        urls[0].clone(),
        urls[1].clone(),
        urls[0].clone(),
        urls[0].clone(),
    ];
    let outcomes = analyzer
        .analyze(&listed, None, &CancellationFlag::new(), &mut |_, _| {
            reported += 1
        })
        .unwrap();

    assert_eq!(outcomes.len(), 2);
    assert_eq!(probe.calls(&urls[0]), Some(1));
    assert_eq!(reported, 2);
}

#[test]
fn the_outcome_is_stored_before_on_each_fires() {
    let (_root, urls, store) = fixture(3);
    let probe = Probe::new(0, false);
    let analyzer = probe.analyzer(&store, 2);
    let mut stored = Vec::new();

    analyzer
        .analyze(
            &urls,
            None,
            &CancellationFlag::new(),
            &mut |url, outcome| {
                stored.push(store.outcome(url, None).as_ref() == Some(outcome));
            },
        )
        .unwrap();

    assert_eq!(stored, vec![true, true, true]);
}

#[test]
fn a_store_that_cannot_write_still_delivers_the_results() {
    let (root, urls, _) = fixture(2);
    // The folder would have to be created below a regular file, which cannot be.
    let blocker = root.join("blocker");
    fs::write(&blocker, [0u8; 1]).unwrap();
    let store = FrameAnalysisStore::new(blocker.join("analysis"));
    let probe = Probe::new(0, false);
    let analyzer = probe.analyzer(&store, 2);

    let outcomes = analyze(&analyzer, &urls).unwrap();

    assert_eq!(outcomes.len(), 2);
    assert!(outcomes.values().all(|outcome| *outcome == measured()));
    assert!(urls.iter().all(|url| store.outcome(url, None).is_none()));
    assert!(!analyzer.is_measuring());
}

#[test]
fn on_each_reports_every_frame() {
    let (_root, urls, store) = fixture(3);
    store.save(&measured(), &urls[0], None).unwrap();
    let probe = Probe::new(0, false);
    let analyzer = probe.analyzer(&store, 2);
    let mut reported: HashMap<PathBuf, Vec<FrameAnalysisOutcome>> = HashMap::new();

    let outcomes = analyzer
        .analyze(
            &urls,
            None,
            &CancellationFlag::new(),
            &mut |url, outcome| {
                reported
                    .entry(url.to_path_buf())
                    .or_default()
                    .push(outcome.clone());
            },
        )
        .unwrap();

    assert_eq!(reported.len(), 3);
    assert!(reported.values().all(|list| list.len() == 1));
    let flat: BTreeMap<PathBuf, FrameAnalysisOutcome> = reported
        .into_iter()
        .map(|(url, mut list)| (url, list.remove(0)))
        .collect();
    assert_eq!(flat, outcomes);
    assert_eq!(probe.calls(&urls[0]), None);
    assert_eq!(probe.calls(&urls[1]), Some(1));
}
