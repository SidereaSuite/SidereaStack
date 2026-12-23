//! Port of Swift's `StackQueueRunnerTests` (SIDEREA-254): the order, the isolation of failures and the cancelling of the queue, with
//! fake runs. Not ported: "an entry runs with user-initiated priority" (the standard library has no thread priorities).

mod common;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use stack_stacking::CancellationFlag;
use stack_stacking::stack_queue::{EntryStatus, StackQueue, StackQueueEntry};
use stack_stacking::stack_queue_runner::{
    Callbacks, Outcome, Progress, Run, RunError, StackQueueRunner,
};
use stack_stacking::stack_variant::Uuid;

fn folder(name: &str) -> PathBuf {
    PathBuf::from(format!("/queue-tests/{name}"))
}

/// Holds a fake run until the test lets it go.
#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn wait(&self) {
        let (open, changed) = &*self.0;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
    }

    fn open(&self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
}

/// Generous: the test process runs other suites beside these, and a starved thread must not look like a failure.
fn wait_until(condition: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(60);
    while Instant::now() < end {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// A run that waits for the entry's cancellation for up to a minute and then reports it.
fn wait_for_cancel(cancellation: &CancellationFlag) -> Result<(), RunError> {
    let end = Instant::now() + Duration::from_secs(60);
    while Instant::now() < end {
        if cancellation.is_cancelled() {
            return Err(RunError::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

fn run(
    body: impl Fn(&StackQueueEntry, &CancellationFlag, Progress) -> Result<Outcome, RunError>
    + Send
    + Sync
    + 'static,
) -> Run {
    Arc::new(body)
}

fn runner(names: &[&str], callbacks: Callbacks, run: Run) -> StackQueueRunner {
    let runner = StackQueueRunner::new(
        StackQueue::default(),
        Duration::from_millis(5),
        callbacks,
        run,
    );
    for name in names {
        runner.add(&folder(name), None, None);
    }
    runner
}

fn statuses(runner: &StackQueueRunner) -> Vec<EntryStatus> {
    runner
        .queue()
        .entries()
        .iter()
        .map(|entry| entry.status.clone())
        .collect()
}

fn finished(paths: &[&str]) -> EntryStatus {
    EntryStatus::Finished {
        result_paths: paths.iter().map(|path| path.to_string()).collect(),
    }
}

fn running_name(runner: &StackQueueRunner) -> Option<String> {
    runner.queue().running().map(|entry| entry.name.clone())
}

#[test]
fn works_through_the_entries_one_at_a_time_in_the_order_they_were_added() {
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let overlap = Arc::new(AtomicBool::new(false));
    let active = Arc::new(AtomicUsize::new(0));
    let (log_in, overlap_in, active_in) = (log.clone(), overlap.clone(), active.clone());
    let runner = runner(
        &["a", "b", "c"],
        Callbacks::default(),
        run(move |entry, _, _| {
            if active_in.fetch_add(1, Ordering::SeqCst) > 0 {
                overlap_in.store(true, Ordering::SeqCst);
            }
            log_in.lock().unwrap().push(entry.name.clone());
            std::thread::sleep(Duration::from_millis(10));
            active_in.fetch_sub(1, Ordering::SeqCst);
            Ok(Outcome {
                result_paths: vec![format!("{}/results/{}.fits", entry.folder_path, entry.name)],
                ..Outcome::default()
            })
        }),
    );

    runner.start();
    runner.wait_until_idle();

    assert_eq!(*log.lock().unwrap(), ["a", "b", "c"]);
    assert!(!overlap.load(Ordering::SeqCst));
    let queue = runner.queue();
    for entry in queue.entries() {
        assert_eq!(
            entry.status,
            finished(&[&format!(
                "{}/results/{}.fits",
                entry.folder_path, entry.name
            )])
        );
        assert!(entry.started_at.is_some() && entry.finished_at.is_some());
    }
}

#[test]
fn a_failing_entry_does_not_stop_the_ones_behind_it() {
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let log_in = log.clone();
    let runner = runner(
        &["a", "b", "c"],
        Callbacks::default(),
        run(move |entry, _, _| {
            log_in.lock().unwrap().push(entry.name.clone());
            if entry.name == "b" {
                return Err(RunError::Failed("boom".into()));
            }
            Ok(Outcome::default())
        }),
    );

    runner.start();
    runner.wait_until_idle();

    assert_eq!(*log.lock().unwrap(), ["a", "b", "c"]);
    assert_eq!(
        statuses(&runner),
        [
            finished(&[]),
            EntryStatus::Failed {
                message: "boom".into()
            },
            finished(&[])
        ]
    );
}

#[test]
fn a_run_that_panics_ends_failed_and_the_queue_goes_on() {
    let runner = runner(
        &["a", "b"],
        Callbacks::default(),
        run(|entry, _, _| {
            assert_ne!(entry.name, "a", "the fake run falls over");
            Ok(Outcome::default())
        }),
    );

    runner.start();
    runner.wait_until_idle();

    let statuses = statuses(&runner);
    assert!(matches!(statuses[0], EntryStatus::Failed { .. }));
    assert_eq!(statuses[1], finished(&[]));
}

#[test]
fn cancelling_the_current_entry_cancels_only_that_one_and_the_queue_goes_on() {
    let runner = runner(
        &["a", "b"],
        Callbacks::default(),
        run(|entry, cancellation, _| {
            if entry.name == "a" {
                wait_for_cancel(cancellation)?;
            }
            Ok(Outcome {
                result_paths: vec!["done".into()],
                ..Outcome::default()
            })
        }),
    );

    runner.start();
    assert!(wait_until(|| running_name(&runner).as_deref() == Some("a")));
    runner.cancel_current();
    runner.wait_until_idle();

    assert_eq!(
        statuses(&runner),
        [EntryStatus::Cancelled, finished(&["done"])]
    );
}

#[test]
fn a_run_that_ends_in_another_error_after_the_cancel_still_counts_as_cancelled() {
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(|_, cancellation, _| {
            // A step that wraps the cancellation in its own error.
            wait_for_cancel(cancellation).map_err(|_| RunError::Failed("boom".into()))?;
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| runner.queue().running().is_some()));
    runner.cancel_current();
    runner.wait_until_idle();

    assert_eq!(statuses(&runner), [EntryStatus::Cancelled]);
}

#[test]
fn stopping_after_the_current_entry_leaves_the_rest_waiting_until_start_is_called_again() {
    let gate = Gate::default();
    let gate_in = gate.clone();
    let runner = runner(
        &["a", "b", "c"],
        Callbacks::default(),
        run(move |entry, _, _| {
            if entry.name == "a" {
                gate_in.wait();
            }
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| running_name(&runner).as_deref() == Some("a")));
    runner.stop(true);
    gate.open();
    runner.wait_until_idle();

    assert_eq!(
        statuses(&runner),
        [finished(&[]), EntryStatus::Waiting, EntryStatus::Waiting]
    );
    assert!(!runner.is_working());

    runner.start();
    runner.wait_until_idle();
    assert!(
        statuses(&runner)
            .iter()
            .all(|status| *status == finished(&[]))
    );
}

#[test]
fn cancelling_everything_cancels_the_running_entry_and_starts_no_more() {
    let runner = runner(
        &["a", "b"],
        Callbacks::default(),
        run(|_, cancellation, _| {
            wait_for_cancel(cancellation)?;
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| runner.queue().running().is_some()));
    runner.stop(false);
    runner.wait_until_idle();

    assert_eq!(
        statuses(&runner),
        [EntryStatus::Cancelled, EntryStatus::Waiting]
    );
}

#[test]
fn the_queue_waits_while_something_else_is_stacking() {
    let blocked = Arc::new(AtomicBool::new(true));
    let started = Arc::new(AtomicUsize::new(0));
    let (blocked_in, started_in) = (blocked.clone(), started.clone());
    let runner = runner(
        &["a"],
        Callbacks {
            is_blocked: Box::new(move || blocked_in.load(Ordering::SeqCst)),
            ..Callbacks::default()
        },
        run(move |_, _, _| {
            started_in.fetch_add(1, Ordering::SeqCst);
            Ok(Outcome::default())
        }),
    );

    runner.start();
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(started.load(Ordering::SeqCst), 0);
    assert_eq!(statuses(&runner), [EntryStatus::Waiting]);
    assert!(runner.is_working());

    blocked.store(false, Ordering::SeqCst);
    runner.wait_until_idle();
    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert_eq!(statuses(&runner), [finished(&[])]);
}

#[test]
fn an_entry_added_while_the_queue_runs_is_picked_up_and_one_removed_before_its_turn_is_not() {
    let gate = Gate::default();
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let (gate_in, log_in) = (gate.clone(), log.clone());
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(move |entry, _, _| {
            log_in.lock().unwrap().push(entry.name.clone());
            if entry.name == "a" {
                gate_in.wait();
            }
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| running_name(&runner).as_deref() == Some("a")));
    let removed = runner.add(&folder("b"), None, None).unwrap();
    runner.add(&folder("c"), None, None);
    assert!(runner.add(&folder("c"), None, None).is_none());
    assert!(runner.remove(&removed));
    gate.open();
    runner.wait_until_idle();

    assert_eq!(*log.lock().unwrap(), ["a", "c"]);
}

#[test]
fn progress_of_the_running_entry_reaches_the_queue() {
    let gate = Gate::default();
    let gate_in = gate.clone();
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(move |_, _, progress| {
            progress(0.25, Some("Align".into()));
            progress(0.5, Some("Integrate".into()));
            gate_in.wait();
            Ok(Outcome::default())
        }),
    );

    runner.start();
    let reached = wait_until(|| {
        runner.queue().running().map(|entry| entry.status.clone())
            == Some(EntryStatus::Running {
                fraction: 0.5,
                step_name: Some("Integrate".into()),
            })
    });
    assert!(reached);
    gate.open();
    runner.wait_until_idle();
}

#[test]
fn the_bar_never_goes_back() {
    let gate = Gate::default();
    let gate_in = gate.clone();
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(move |_, _, progress| {
            progress(0.5, Some("Integrate".into()));
            progress(0.2, Some("Align".into()));
            gate_in.wait();
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| runner.queue().running().is_some_and(
        |entry| matches!(
            &entry.status,
            EntryStatus::Running { fraction, .. } if *fraction >= 0.5
        )
    )));
    assert_eq!(
        runner.queue().running().unwrap().status,
        EntryStatus::Running {
            fraction: 0.5,
            step_name: Some("Integrate".into())
        }
    );
    gate.open();
    runner.wait_until_idle();
}

#[test]
fn the_finished_callback_gets_the_outcome_of_each_successful_entry() {
    let seen = Arc::new(Mutex::new(Vec::<(String, Option<f64>)>::new()));
    let seen_in = seen.clone();
    let runner = runner(
        &["a", "b"],
        Callbacks {
            on_entry_finished: Box::new(move |entry, outcome| {
                seen_in
                    .lock()
                    .unwrap()
                    .push((entry.name.clone(), outcome.duration_seconds));
            }),
            ..Callbacks::default()
        },
        run(|entry, _, _| {
            if entry.name == "b" {
                return Err(RunError::Failed("boom".into()));
            }
            Ok(Outcome {
                duration_seconds: Some(12.0),
                light_count: Some(4),
                ..Outcome::default()
            })
        }),
    );

    runner.start();
    runner.wait_until_idle();

    assert_eq!(*seen.lock().unwrap(), [("a".to_string(), Some(12.0))]);
}

#[test]
fn removing_an_entry_the_runner_is_working_on_is_refused() {
    let gate = Gate::default();
    let gate_in = gate.clone();
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(move |_, _, _| {
            gate_in.wait();
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| runner.queue().running().is_some()));
    let id = runner.queue().entries()[0].id.clone();
    assert!(!runner.remove(&id));
    gate.open();
    runner.wait_until_idle();
    assert!(runner.remove(&id));
}

#[test]
fn cancelling_an_entry_by_id_cancels_only_that_entry() {
    let gate = Gate::default();
    let gate_in = gate.clone();
    let runner = runner(
        &["a", "b"],
        Callbacks::default(),
        run(move |entry, cancellation, _| {
            if entry.name == "a" {
                gate_in.wait();
                cancellation.check().map_err(|_| RunError::Cancelled)?; // a cancelled entry ends here
            }
            Ok(Outcome {
                result_paths: vec!["done".into()],
                ..Outcome::default()
            })
        }),
    );

    runner.start();
    assert!(wait_until(|| running_name(&runner).as_deref() == Some("a")));
    let waiting_id = runner.queue().entries()[1].id.clone();
    runner.cancel(&waiting_id); // a row that is not the running one: nothing happens
    runner.cancel(&Uuid::generate());
    gate.open();
    runner.wait_until_idle();
    assert_eq!(
        statuses(&runner),
        [finished(&["done"]), finished(&["done"])]
    );
}

#[test]
fn cancelling_the_running_entry_by_its_id_cancels_it() {
    let runner = runner(
        &["a", "b"],
        Callbacks::default(),
        run(|entry, cancellation, _| {
            if entry.name == "a" {
                wait_for_cancel(cancellation)?;
            }
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| running_name(&runner).as_deref() == Some("a")));
    let id = runner.queue().entries()[0].id.clone();
    runner.cancel(&id);
    runner.wait_until_idle();
    assert_eq!(statuses(&runner), [EntryStatus::Cancelled, finished(&[])]);
}

#[test]
fn the_runner_reports_when_it_starts_and_stops_working_even_when_started_again() {
    let changes = Arc::new(Mutex::new(Vec::<bool>::new()));
    let changes_in = changes.clone();
    let runner = runner(
        &["a"],
        Callbacks {
            on_working_change: Box::new(move |value| changes_in.lock().unwrap().push(value)),
            ..Callbacks::default()
        },
        run(|_, _, _| Ok(Outcome::default())),
    );

    runner.start();
    runner.wait_until_idle();
    assert_eq!(*changes.lock().unwrap(), [true, false]);
    assert!(!runner.is_working());

    runner.add(&folder("b"), None, None);
    runner.start();
    runner.start(); // already working or already through: never a second "true" for one pass
    runner.wait_until_idle();
    assert_eq!(*changes.lock().unwrap(), [true, false, true, false]);
    assert_eq!(statuses(&runner), [finished(&[]), finished(&[])]);
}

#[test]
fn a_stop_before_the_first_entry_still_reports_idle() {
    let changes = Arc::new(Mutex::new(Vec::<bool>::new()));
    let changes_in = changes.clone();
    let runner = runner(
        &["a"],
        Callbacks {
            on_working_change: Box::new(move |value| changes_in.lock().unwrap().push(value)),
            ..Callbacks::default()
        },
        run(|_, _, _| Ok(Outcome::default())),
    );

    runner.stop(true);
    runner.start(); // lifts the stop
    runner.wait_until_idle();
    assert_eq!(*changes.lock().unwrap(), [true, false]);
}

#[test]
fn the_warnings_of_a_run_come_to_the_finished_entry() {
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(|_, _, _| {
            Ok(Outcome {
                result_paths: vec!["r.fits".into()],
                warnings: vec!["report not saved".into()],
                ..Outcome::default()
            })
        }),
    );

    runner.start();
    runner.wait_until_idle();

    assert_eq!(runner.queue().entries()[0].warnings, ["report not saved"]);
}

#[test]
fn a_check_that_fails_an_entry_must_not_touch_one_that_already_runs() {
    let gate = Gate::default();
    let gate_in = gate.clone();
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(move |_, _, _| {
            gate_in.wait();
            Ok(Outcome::default())
        }),
    );

    runner.start();
    assert!(wait_until(|| runner.queue().running().is_some()));
    let id = runner.queue().entries()[0].id.clone();
    runner.fail(&id, "too late");
    assert!(runner.queue().running().is_some());
    gate.open();
    runner.wait_until_idle();
    assert_eq!(statuses(&runner), [finished(&[])]);
}

#[test]
fn a_waiting_entry_can_be_failed_by_a_check_before_its_turn() {
    let runner = runner(
        &["a"],
        Callbacks::default(),
        run(|_, _, _| Ok(Outcome::default())),
    );
    let id = runner.queue().entries()[0].id.clone();
    runner.fail(&id, "Not solved");
    assert_eq!(
        statuses(&runner),
        [EntryStatus::Failed {
            message: "Not solved".into()
        }]
    );
}

#[test]
fn clearing_finished_entries_only_reports_a_change_when_something_was_cleared() {
    let changes = Arc::new(AtomicUsize::new(0));
    let changes_in = changes.clone();
    let runner = StackQueueRunner::new(
        StackQueue::default(),
        Duration::from_millis(5),
        Callbacks {
            on_change: Box::new(move |_| {
                changes_in.fetch_add(1, Ordering::SeqCst);
            }),
            ..Callbacks::default()
        },
        run(|_, _, _| Ok(Outcome::default())),
    );
    runner.add(&folder("a"), None, None);
    runner.clear_finished(); // the waiting entry stays: nothing changed
    assert_eq!(changes.load(Ordering::SeqCst), 1); // the add

    runner.start();
    runner.wait_until_idle();
    let before = changes.load(Ordering::SeqCst);
    runner.clear_finished();
    assert_eq!(changes.load(Ordering::SeqCst), before + 1);
    assert!(runner.queue().entries().is_empty());
}

#[test]
fn the_project_run_fails_an_entry_whose_folder_is_no_project_with_the_user_message() {
    use stack_stacking::NoBookmarks;
    use stack_stacking::project_stack_run::Configuration;
    use stack_stacking::stack_queue_runner::project_run;

    let root = common::TempDir::new();
    let runner = StackQueueRunner::new(
        StackQueue::default(),
        Duration::from_millis(5),
        Callbacks::default(),
        project_run(Configuration::default(), Arc::new(NoBookmarks)),
    );
    runner.add(root.path(), None, None);

    runner.start();
    runner.wait_until_idle();

    let statuses = statuses(&runner);
    assert!(
        matches!(&statuses[0], EntryStatus::Failed { message } if !message.is_empty()),
        "{statuses:?}"
    );
}
