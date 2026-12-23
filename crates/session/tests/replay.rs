//! Port of `ReplayTests` (EditProjectTests.swift): replaying saved steps from the source image.

mod support;

use std::time::Duration;

use stack_core::{ParameterValue, ParameterValues, ProcessingModule, StepMask};
use stack_session::{AppliedStep, ReplayFailure, Session};
use support::*;

fn modules(gate: &std::sync::Arc<Gate>) -> Vec<Box<dyn ProcessingModule>> {
    vec![
        Box::new(AddModule::new()),
        Box::new(RefusingModule),
        Box::new(MixedModule::new()),
        Box::new(GatedModule { gate: gate.clone() }),
    ]
}

fn replay_session() -> Session {
    let session = session_with(modules(&Gate::new()), Duration::ZERO);
    session.start(image(1, 1, 0.0));
    session
}

fn step(id: &str, amount: f64) -> AppliedStep {
    AppliedStep {
        module_id: id.to_string(),
        module_name: id.to_string(),
        parameters: add(amount),
        mask: StepMask::none(),
        group: None,
    }
}

fn mixed(values: &[(&str, ParameterValue)]) -> AppliedStep {
    let mut parameters = ParameterValues::new();
    for (id, value) in values {
        parameters.set(*id, value.clone());
    }
    AppliedStep {
        module_id: "test.mixed".to_string(),
        module_name: "test.mixed".to_string(),
        parameters,
        mask: StepMask::none(),
        group: None,
    }
}

fn first_pixel(session: &Session) -> f32 {
    brightness(&session.current_image().unwrap())
}

#[test]
fn replaying_the_saved_steps_rebuilds_the_same_result() {
    let session = replay_session();
    let steps = [step("test.add", 0.2), step("test.add", 0.3)];

    assert_eq!(session.replay(&steps), Ok(()));

    // The names come from the modules, not from the saved steps.
    let applied = session.applied_steps();
    let ids: Vec<&str> = applied.iter().map(|step| step.module_id.as_str()).collect();
    assert_eq!(ids, ["test.add", "test.add"]);
    assert_eq!(
        applied
            .iter()
            .map(|step| step.module_name.as_str())
            .collect::<Vec<_>>(),
        ["Add", "Add"]
    );
    assert_eq!(applied[0].parameters, steps[0].parameters);
    assert_eq!(applied[1].parameters, steps[1].parameters);
    assert_eq!((first_pixel(&session) * 10.0).round(), 5.0);
    // And a replay of what the session stored gives the same image again.
    let again = replay_session();
    assert_eq!(again.replay(&applied), Ok(()));
    assert_eq!(first_pixel(&again), first_pixel(&session));
}

#[test]
fn an_unknown_module_stops_the_replay_and_keeps_the_earlier_steps() {
    let session = replay_session();

    let failure = session
        .replay(&[
            step("test.add", 0.1),
            step("test.gone", 0.1),
            step("test.add", 0.1),
        ])
        .unwrap_err();

    assert_eq!(
        failure,
        ReplayFailure::UnknownModule {
            position: 2,
            id: "test.gone".into(),
            name: "test.gone".into()
        }
    );
    assert_eq!(session.history().len(), 1);
    assert!(
        failure
            .to_string()
            .contains("Step 2 (test.gone) was not restored")
    );
}

#[test]
fn a_module_that_refuses_its_values_stops_the_replay_with_its_reason() {
    let session = replay_session();

    let failure = session
        .replay(&[step("test.add", 0.1), step("test.refuse", 0.1)])
        .unwrap_err();

    assert_eq!(
        failure,
        ReplayFailure::StepFailed {
            position: 2,
            name: "test.refuse".into(),
            reason: "Highlights must be above shadows.".into()
        }
    );
    assert_eq!(session.history().len(), 1);
    // A failed replay frees the session again.
    assert_eq!(session.apply_blocker(), None);
}

#[test]
fn a_parameter_missing_from_the_project_takes_its_default() {
    let session = replay_session();

    let result = session.replay(&[mixed(&[("amount", ParameterValue::Number(0.3))])]);

    assert_eq!(result, Ok(()));
    let parameters = &session.applied_steps()[0].parameters;
    assert_eq!(
        parameters.get("mode"),
        Some(&ParameterValue::Choice("a".into()))
    );
    assert_eq!(parameters.get("flag"), Some(&ParameterValue::Toggle(false)));
    assert_eq!((first_pixel(&session) * 10.0).round(), 3.0);
}

#[test]
fn a_project_without_any_values_replays_with_the_defaults() {
    let session = replay_session();

    assert_eq!(session.replay(&[mixed(&[])]), Ok(()));

    assert_eq!((first_pixel(&session) * 10.0).round(), 1.0);
}

#[test]
fn a_value_of_the_wrong_type_stops_the_replay_and_names_the_parameter() {
    let session = replay_session();

    let failure = session
        .replay(&[
            step("test.add", 0.1),
            mixed(&[("amount", ParameterValue::Choice("high".into()))]),
        ])
        .unwrap_err();

    let ReplayFailure::StepFailed {
        position, reason, ..
    } = failure
    else {
        panic!("expected a failed step, got {failure:?}");
    };
    assert_eq!(position, 2);
    assert!(reason.contains("Amount"), "{reason}");
    assert_eq!(session.history().len(), 1);
}

#[test]
fn a_choice_that_is_not_an_option_stops_the_replay_and_names_the_parameter() {
    let session = replay_session();

    let failure = session
        .replay(&[
            step("test.add", 0.1),
            mixed(&[("mode", ParameterValue::Choice("zzz".into()))]),
        ])
        .unwrap_err();

    let ReplayFailure::StepFailed {
        position, reason, ..
    } = failure
    else {
        panic!("expected a failed step, got {failure:?}");
    };
    assert_eq!(position, 2);
    assert!(
        reason.contains("zzz") && reason.contains("Mode"),
        "{reason}"
    );
    assert_eq!(session.history().len(), 1);
}

#[test]
fn a_number_outside_the_range_is_passed_on_as_saved() {
    let session = replay_session();

    assert_eq!(
        session.replay(&[mixed(&[("amount", ParameterValue::Number(5.0))])]),
        Ok(())
    );

    assert_eq!(first_pixel(&session), 5.0);
}

#[test]
fn a_toggle_saved_as_a_number_stops_the_replay_and_names_the_parameter() {
    let session = replay_session();

    let failure = session
        .replay(&[
            step("test.add", 0.1),
            mixed(&[("flag", ParameterValue::Number(1.0))]),
        ])
        .unwrap_err();

    let ReplayFailure::StepFailed { reason, .. } = failure else {
        panic!("expected a failed step, got {failure:?}");
    };
    assert!(reason.contains("Flag"), "{reason}");
}

#[test]
fn a_failed_step_is_described_with_its_position_name_and_reason() {
    let failure = ReplayFailure::StepFailed {
        position: 3,
        name: "Histogram Stretch".into(),
        reason: "Highlights must be above shadows.".into(),
    };
    assert_eq!(
        failure.to_string(),
        "Step 3 (Histogram Stretch) failed: Highlights must be above shadows. The steps before it were applied."
    );
}

#[test]
fn a_value_for_a_parameter_that_no_longer_exists_is_dropped() {
    let session = replay_session();

    let result = session.replay(&[mixed(&[
        ("amount", ParameterValue::Number(0.2)),
        ("gone", ParameterValue::Number(1.0)),
    ])]);

    assert_eq!(result, Ok(()));
    assert!(session.applied_steps()[0].parameters.get("gone").is_none());
}

#[test]
fn a_replay_appends_to_what_is_already_applied_and_clears_redo() {
    let session = replay_session();
    session.apply("test.add", add(0.1)).unwrap().wait();
    session.undo().unwrap();
    assert!(session.can_redo());

    assert_eq!(session.replay(&[step("test.add", 0.2)]), Ok(()));

    assert!(!session.can_redo());
    assert_eq!((first_pixel(&session) * 10.0).round(), 2.0);
}

#[test]
fn a_replay_is_refused_while_another_job_runs() {
    let gate = Gate::new();
    let session = session_with(modules(&gate), Duration::ZERO);
    let job = session.apply("test.gated", ParameterValues::new()).unwrap();
    gate.wait_until_entered();

    let failure = session.replay(&[step("test.add", 0.1)]).unwrap_err();

    assert_eq!(
        failure,
        ReplayFailure::Blocked(stack_session::ApplyBlocker::Busy)
    );
    gate.open();
    job.wait();
}

#[test]
fn opening_another_image_during_a_replay_cancels_it_at_the_running_step() {
    let gate = Gate::new();
    let session = session_with(modules(&gate), Duration::ZERO);
    let replaying = session.clone();
    let thread = std::thread::spawn(move || {
        replaying.replay(&[
            step("test.add", 0.1),
            step("test.gated", 0.0),
            step("test.add", 0.1),
        ])
    });
    gate.wait_until_entered();

    session.start(image(4, 4, 0.5));
    gate.open();

    let failure = thread.join().unwrap().unwrap_err();
    assert!(
        matches!(failure, ReplayFailure::Cancelled { position: 2, .. }),
        "{failure:?}"
    );
    // The new image is untouched by the old replay.
    assert!(session.history().is_empty());
    assert_eq!(session.apply_blocker(), None);
}

#[test]
fn saved_steps_read_from_the_json_of_an_edit_project() {
    let json = r#"[{"moduleId":"test.mixed","moduleName":"Mixed","parameters":{"amount":{"number":0.4},"mode":{"choice":"b"}}}]"#;
    let steps: Vec<AppliedStep> = serde_json::from_str(json).unwrap();
    let session = replay_session();

    assert_eq!(session.replay(&steps), Ok(()));

    assert_eq!(
        steps[0].parameters.get("mode"),
        Some(&ParameterValue::Choice("b".into()))
    );
    assert_eq!((first_pixel(&session) * 10.0).round(), 4.0);
    // And they are written the same way.
    let written = serde_json::to_string(&session.applied_steps()).unwrap();
    assert!(written.contains(r#""moduleId":"test.mixed""#));
}
