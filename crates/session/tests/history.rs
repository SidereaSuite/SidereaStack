//! Port of `HistoryTests` (SidereaSessionTests.swift) and the Apply rules of `SidereaSession`: undo, redo, jumping to an
//! entry, a new step clearing redo, a stale Apply being dropped. The parked-on-disk tests of the Swift suite have no
//! counterpart: the Rust history keeps its images in memory.

mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use stack_core::ParameterValues;
use stack_session::{ApplyBlocker, ApplyOutcome, SessionError};
use support::*;

fn apply_add(session: &stack_session::Session, amount: f64) {
    let job = session.apply("test.add", add(amount)).unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);
}

fn current_tenths(session: &stack_session::Session) -> i32 {
    tenths(&session.current_image().unwrap())
}

#[test]
fn undo_walks_back_through_the_steps() {
    let session = session(&Gate::new());
    for _ in 0..3 {
        apply_add(&session, 0.1);
    }

    assert_eq!(session.history().len(), 3);
    let mut seen = Vec::new();
    for _ in 0..3 {
        seen.push(current_tenths(&session));
        session.undo().unwrap();
    }

    assert_eq!(seen, [3, 2, 1]);
    assert_eq!(snapshot(&session).active, 0);
    assert_eq!(current_tenths(&session), 0);
    assert!(!session.can_undo());
}

#[test]
fn redo_puts_back_the_undone_steps_one_by_one() {
    let session = session(&Gate::new());
    for _ in 0..3 {
        apply_add(&session, 0.1);
    }
    assert!(!session.can_redo());
    session.undo().unwrap();
    session.undo().unwrap();
    assert!(session.can_redo());

    let mut seen = Vec::new();
    for _ in 0..2 {
        session.redo().unwrap();
        seen.push(current_tenths(&session));
    }

    assert_eq!(seen, [2, 3]);
    assert_eq!(snapshot(&session).active, 3);
    assert!(!session.can_redo());
    // Nothing left to redo: the call changes nothing.
    let revision = snapshot(&session).revision;
    session.redo().unwrap();
    assert_eq!(snapshot(&session).revision, revision);
    // And the redone steps can be undone again.
    session.undo().unwrap();
    assert_eq!(current_tenths(&session), 2);
}

#[test]
fn undo_and_redo_follow_with_the_analysis_of_each_step() {
    let session = session(&Gate::new());
    for _ in 0..2 {
        apply_add(&session, 0.25);
    }
    let median =
        |session: &stack_session::Session| session.current_analysis().unwrap().statistics[0].median;
    assert_eq!(median(&session), 0.5);

    session.undo().unwrap();
    assert_eq!(median(&session), 0.25);
    session.undo().unwrap();
    assert_eq!(median(&session), 0.0);
    session.redo().unwrap();
    assert_eq!(median(&session), 0.25);
    session.redo().unwrap();
    assert_eq!(median(&session), 0.5);
}

#[test]
fn a_new_step_clears_what_could_be_redone() {
    let session = session(&Gate::new());
    for _ in 0..2 {
        apply_add(&session, 0.1);
    }
    session.undo().unwrap();
    assert!(session.can_redo());

    apply_add(&session, 0.5);

    assert!(!session.can_redo());
    session.redo().unwrap();
    assert_eq!(session.history().len(), 2);
    assert_eq!(current_tenths(&session), 6);
}

#[test]
fn opening_another_image_forgets_history_and_what_could_be_redone() {
    let session = session(&Gate::new());
    for _ in 0..2 {
        apply_add(&session, 0.1);
    }
    session.undo().unwrap();
    assert!(session.can_redo());
    let token = session.current_token();

    session.start(image(4, 4, 0.5));

    assert!(!session.can_redo());
    assert!(session.history().is_empty());
    assert_ne!(session.current_token(), token);
    assert_eq!(current_tenths(&session), 5);
    session.close();
    assert!(!session.can_redo());
    assert!(session.current_image().is_none());
    assert_eq!(session.apply_blocker(), Some(ApplyBlocker::NoImage));
}

#[test]
fn a_failing_module_leaves_the_history_untouched() {
    let session = session(&Gate::new());
    let job = session.apply("test.fail", ParameterValues::new()).unwrap();

    assert!(matches!(job.wait(), ApplyOutcome::Failed(_)));

    assert!(session.history().is_empty());
    assert_eq!(snapshot(&session).last_error.as_deref(), Some("nope"));
    // The failure does not block the next Apply, which clears the message.
    apply_add(&session, 0.1);
    assert_eq!(snapshot(&session).last_error, None);
}

#[test]
fn undo_without_a_step_and_redo_without_an_undo_change_nothing() {
    let session = session(&Gate::new());
    let revision = snapshot(&session).revision;
    session.undo().unwrap();
    session.redo().unwrap();
    assert_eq!(snapshot(&session).revision, revision);
}

#[test]
fn jumping_moves_to_any_entry_and_keeps_the_rest_redoable() {
    let session = session(&Gate::new());
    for _ in 0..4 {
        apply_add(&session, 0.1);
    }

    session.jump_to(1).unwrap();
    assert_eq!(current_tenths(&session), 1);
    assert_eq!(snapshot(&session).active, 1);
    assert!(session.can_redo());

    session.jump_to(3).unwrap();
    assert_eq!(current_tenths(&session), 3);
    session.jump_to(0).unwrap();
    assert_eq!(current_tenths(&session), 0);
    assert_eq!(session.history().len(), 4);

    // A step applied from there replaces the entries behind it.
    session.jump_to(2).unwrap();
    apply_add(&session, 0.5);
    assert_eq!(session.history().len(), 3);
    assert_eq!(current_tenths(&session), 7);
    assert!(!session.can_redo());
}

#[test]
fn jumping_beyond_the_history_is_refused() {
    let session = session(&Gate::new());
    apply_add(&session, 0.1);
    assert_eq!(
        session.jump_to(2),
        Err(SessionError::OutOfRange {
            position: 2,
            entries: 1
        })
    );
    assert_eq!(snapshot(&session).active, 1);
}

#[test]
fn the_applied_steps_are_the_entries_up_to_the_active_one() {
    let session = session(&Gate::new());
    apply_add(&session, 0.2);
    apply_add(&session, 0.3);
    session.undo().unwrap();

    let steps = session.applied_steps();

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].module_id, "test.add");
    assert_eq!(steps[0].module_name, "Add");
    assert_eq!(steps[0].parameters, add(0.2));
}

#[test]
fn a_module_that_does_not_exist_or_an_image_that_is_not_open_is_refused() {
    let gate = Gate::new();
    let session = session(&gate);
    assert!(matches!(
        session.apply("test.nope", ParameterValues::new()),
        Err(SessionError::UnknownModule(id)) if id == "test.nope"
    ));
    session.close();
    assert!(matches!(
        session.apply("test.add", add(0.1)),
        Err(SessionError::Blocked(ApplyBlocker::NoImage))
    ));
}

#[test]
fn a_running_job_blocks_a_second_apply_and_undo() {
    let gate = Gate::new();
    let session = session(&gate);
    apply_add(&session, 0.1);

    let job = session.apply("test.gated", ParameterValues::new()).unwrap();
    gate.wait_until_entered();

    assert_eq!(session.apply_blocker(), Some(ApplyBlocker::Busy));
    assert!(matches!(
        session.apply("test.add", add(0.1)),
        Err(SessionError::Blocked(ApplyBlocker::Busy))
    ));
    assert_eq!(
        session.undo(),
        Err(SessionError::Blocked(ApplyBlocker::Busy))
    );
    assert!(!session.can_undo());
    let running = snapshot(&session).running.unwrap();
    assert_eq!(running.module_id, "test.gated");

    gate.open();
    assert_eq!(job.wait(), ApplyOutcome::Applied);
    assert_eq!(session.apply_blocker(), None);
    assert_eq!(session.history().len(), 2);
    assert_eq!(snapshot(&session).running, None);
}

#[test]
fn a_cancelled_job_frees_apply_at_once_and_its_result_is_dropped() {
    let gate = Gate::new();
    let session = session(&gate);
    let job = session.apply("test.gated", ParameterValues::new()).unwrap();
    gate.wait_until_entered();

    job.cancel();

    assert_eq!(job.wait(), ApplyOutcome::Cancelled);
    assert_eq!(session.apply_blocker(), None);
    apply_add(&session, 0.1);
    // The module finishes on its thread; its result is not added.
    gate.open();
    settle();
    assert_eq!(session.history().len(), 1);
    assert_eq!(session.history()[0].module_id, "test.add");
    assert_eq!(job.outcome(), Some(ApplyOutcome::Cancelled));
}

#[test]
fn opening_another_image_while_apply_runs_drops_its_result() {
    let gate = Gate::new();
    let session = session(&gate);
    let job = session.apply("test.gated", ParameterValues::new()).unwrap();
    gate.wait_until_entered();

    session.start(image(4, 4, 0.5));
    gate.open();

    assert_eq!(job.wait(), ApplyOutcome::Cancelled);
    assert!(session.history().is_empty());
    assert_eq!(current_tenths(&session), 5);
    assert_eq!(session.apply_blocker(), None);
}

#[test]
fn a_module_runs_off_the_calling_thread() {
    let module = AddModule::new();
    let threads = module.threads.clone();
    let session = session_with(vec![Box::new(module)], Duration::ZERO);

    let job = session.apply("test.add", add(0.1)).unwrap();
    job.wait();

    let threads = threads.lock().unwrap();
    assert_eq!(threads.len(), 1);
    assert_ne!(threads[0], std::thread::current().id());
}

#[test]
fn the_listener_hears_of_every_change_with_a_growing_revision() {
    let session = session(&Gate::new());
    let seen = Arc::new(Mutex::new(Vec::new()));
    {
        let seen = seen.clone();
        session.set_listener(move |snapshot| {
            seen.lock().unwrap().push((
                snapshot.revision,
                snapshot.active,
                snapshot.running.is_some(),
            ));
        });
    }

    apply_add(&session, 0.1);
    session.undo().unwrap();

    let seen = seen.lock().unwrap();
    // Apply starts (running), Apply ends (active 1), undo (active 0).
    let states: Vec<(usize, bool)> = seen
        .iter()
        .map(|(_, active, running)| (*active, *running))
        .collect();
    assert_eq!(states, [(0, true), (1, false), (0, false)]);
    assert!(seen.windows(2).all(|pair| pair[0].0 < pair[1].0));
}

#[test]
fn the_image_is_shared_not_copied_by_undo_and_redo() {
    let session = session(&Gate::new());
    apply_add(&session, 0.1);
    let image = session.current_image().unwrap();
    session.undo().unwrap();
    session.redo().unwrap();
    assert!(Arc::ptr_eq(&image, &session.current_image().unwrap()));
}
