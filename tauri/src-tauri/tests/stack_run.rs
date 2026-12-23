//! The run of the Stack step without a window (SIDEREA-259): from a project folder through the runner to the result file, and a run that
//! is cancelled. Small synthetic star fields in temp folders; nothing of the user's.

mod stack_support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use stack_app_lib::stack::activity::{Activity, Job};
use stack_app_lib::stack::host::ProjectHost;
use stack_app_lib::stack::run::{NoOpener, RunPhase, StackRunner, StartRequest};
use stack_io::ImageReader;
use stack_stacking::ProjectFolder;
use stack_stacking::project_results::ProjectResults;
use stack_stacking::project_stack_run::Configuration;
use stack_support::{Events, RecordingOpener, TempDir, files_below, host};

fn request(opener: Arc<dyn stack_app_lib::stack::run::ResultOpener>) -> StartRequest {
    StartRequest {
        typed_names: Default::default(),
        configuration: Configuration::default(),
        opener,
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < Duration::from_secs(120),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_micros(200));
    }
}

#[test]
fn a_run_stacks_the_project_saves_the_result_and_opens_it() {
    let root = TempDir::new();
    let (host, folder) = host(root.path(), 4, 2);
    let events = Events::default();
    let activity = Activity::new();
    let runner = StackRunner::new(host.clone(), activity.clone(), events.emit());
    let opener = RecordingOpener::default();

    runner
        .start(request(Arc::new(opener.clone())))
        .expect("a run starts");
    assert!(
        activity.is_stack_running(),
        "the gate is taken before start returns"
    );
    runner.wait();

    let state = runner.state();
    assert_eq!(state.phase, RunPhase::Done, "{:?}", state.message);
    assert_eq!(state.frame_count, 6, "four lights and two darks");
    assert!(state.overall > 0.9, "{}", state.overall);
    assert_eq!(activity.current(), None, "the gate is free again");
    assert!(state.log_file.is_some());

    // One result, saved below the project's results folder, and opened as a window under the name the Swift app gives it.
    assert_eq!(state.results.len(), 1);
    let result = &state.results[0];
    let saved = std::path::PathBuf::from(&result.path);
    assert!(saved.starts_with(folder.results_url()), "{saved:?}");
    assert!(saved.exists());
    assert_eq!(result.title, "Stack \u{B7} 4 frames");
    assert!(result.has_report);
    let opened = opener.0.lock().unwrap().clone();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].0, saved);
    assert_eq!(opened[0].1, result.title);
    assert_eq!(opened[0].2, (stack_support::WIDTH, stack_support::HEIGHT));

    // The log fills in increments and the windows are handed over once.
    let details = runner.details(0);
    assert!(
        details
            .log
            .iter()
            .any(|line| line.text.starts_with("Started with 6 frame")),
        "{:?}",
        details.log
    );
    assert!(
        details
            .log
            .iter()
            .any(|line| line.text.starts_with("Done in "))
    );
    assert_eq!(details.opened.len(), 1);
    let again = runner.details(details.log.len());
    assert!(again.log.is_empty() && again.opened.is_empty());
    assert!(!details.alignments.is_empty(), "the alignment is listed");

    // The window heard of the start, the end and every phase on the way.
    let phases = events.phases();
    assert_eq!(phases.first().map(String::as_str), Some("running"));
    assert_eq!(
        phases.last().map(String::as_str),
        Some("done"),
        "{phases:?}"
    );
    let last = events.all().pop().unwrap();
    assert_eq!(last["results"].as_array().map(Vec::len), Some(1));

    // The project folder's results list has the file.
    assert_eq!(ProjectResults::new(folder.results_url()).files().len(), 1);
}

#[test]
fn a_cancelled_run_leaves_no_result_in_the_project() {
    let root = TempDir::new();
    let (host, folder) = host(root.path(), 40, 2);
    let events = Events::default();
    let runner = StackRunner::new(host.clone(), Activity::new(), events.emit());
    runner
        .start(request(Arc::new(NoOpener)))
        .expect("a run starts");
    // Cancel as soon as the pipeline reports its first progress.
    wait_until("the first progress", || {
        let state = runner.state();
        state.overall > 0.0 || !state.phase.is_active()
    });
    runner.cancel();
    runner.wait();

    let state = runner.state();
    assert_eq!(
        state.phase,
        RunPhase::Cancelled,
        "the run was too quick to cancel: {:?}",
        state
    );
    assert!(state.results.is_empty());
    assert!(state.message.is_none(), "a cancel is no failure");
    let results = files_below(&folder.results_url());
    assert!(
        results.is_empty(),
        "a cancelled run leaves no result: {results:?}"
    );
    // What a cancelled run leaves in the masters folder is whole masters (written when a master is built), never a partial file.
    for file in files_below(&folder.masters_url()) {
        let path = folder.masters_url().join(&file);
        if file.ends_with(".fits") {
            assert!(
                stack_io::FitsReader.read(&path).is_ok(),
                "a partial master: {file}"
            );
        }
    }
    let details = runner.details(0);
    assert!(
        details.log.iter().any(|line| line.text == "Cancelled"),
        "{:?}",
        details.log
    );
    assert!(details.opened.is_empty());
    assert_eq!(
        events.phases().last().map(String::as_str),
        Some("cancelled")
    );
}

#[test]
fn a_second_run_is_refused_while_one_runs_and_after_it_the_gate_is_free() {
    let root = TempDir::new();
    let (host, _) = host(root.path(), 6, 0);
    let activity = Activity::new();
    let runner = StackRunner::new(host.clone(), activity.clone(), Events::default().emit());
    runner
        .start(request(Arc::new(NoOpener)))
        .expect("a run starts");
    let refused = runner.start(request(Arc::new(NoOpener))).unwrap_err();
    assert_eq!(refused, "A stack is running. Cancel it first.");
    runner.cancel();
    runner.wait();
    // An analysis holds the gate: Start says why it cannot.
    let analysis = activity.begin(Job::Analysis).unwrap();
    assert_eq!(
        runner.start(request(Arc::new(NoOpener))).unwrap_err(),
        "Not while a stack or the stack queue is running."
    );
    drop(analysis);
    assert!(runner.start(request(Arc::new(NoOpener))).is_ok());
    runner.cancel();
    runner.wait();
}

#[test]
fn frames_that_are_still_being_added_stop_the_start() {
    let root = TempDir::new();
    let (host, _) = host(root.path(), 3, 0);
    host.set_importing(true);
    let runner = StackRunner::new(host.clone(), Activity::new(), Events::default().emit());
    let refused = runner.start(request(Arc::new(NoOpener))).unwrap_err();
    assert!(
        refused.starts_with("Frames are still being added."),
        "{refused}"
    );
    assert!(host.folder().is_some());
    let _: Option<ProjectFolder> = None;
}

#[test]
fn a_project_without_frames_fails_with_the_reason_of_the_start_button() {
    let root = TempDir::new();
    let (host, _) = host(root.path(), 0, 0);
    let runner = StackRunner::new(host.clone(), Activity::new(), Events::default().emit());
    runner
        .start(request(Arc::new(NoOpener)))
        .expect("the failure comes from the run");
    runner.wait();
    let state = runner.state();
    assert_eq!(state.phase, RunPhase::Failed);
    assert!(
        state
            .message
            .as_deref()
            .is_some_and(|text| text.starts_with("There is nothing to stack.")),
        "{:?}",
        state.message
    );
}
