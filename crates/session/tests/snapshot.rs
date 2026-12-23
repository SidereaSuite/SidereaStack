//! The state of a session as the JSON the UI reads: history, active entry, running job and live preview.

mod support;

use serde_json::{Value, json};
use stack_core::ParameterValues;
use stack_session::PreviewRequest;
use support::*;

fn state(session: &stack_session::Session) -> Value {
    serde_json::from_str(&session.state_json().unwrap()).unwrap()
}

#[test]
fn the_history_and_the_active_entry_are_in_the_json() {
    let session = session(&Gate::new());
    session.apply("test.add", add(0.2)).unwrap().wait();
    session.apply("test.add", add(0.3)).unwrap().wait();
    session.undo().unwrap();

    let state = state(&session);

    assert_eq!(state["hasImage"], json!(true));
    assert_eq!(state["active"], json!(1));
    assert_eq!(state["canUndo"], json!(true));
    assert_eq!(state["canRedo"], json!(true));
    assert_eq!(state["width"], json!(4));
    let history = state["history"].as_array().unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0]["moduleId"], json!("test.add"));
    assert_eq!(history[0]["moduleName"], json!("Add"));
    assert_eq!(history[0]["parameters"], json!({"amount": {"number": 0.2}}));
    assert_eq!(history[0]["note"], Value::Null);
    assert_eq!(history[1]["parameters"], json!({"amount": {"number": 0.3}}));
    assert_ne!(history[0]["id"], history[1]["id"]);
    assert_eq!(state["applyBlocker"], Value::Null);
    assert_eq!(state["running"], Value::Null);
}

#[test]
fn a_running_job_and_its_blocker_are_in_the_json() {
    let gate = Gate::new();
    let session = session(&gate);
    let job = session.apply("test.gated", ParameterValues::new()).unwrap();
    gate.wait_until_entered();

    let state = state(&session);

    assert_eq!(state["applyBlocker"], json!("busy"));
    assert_eq!(
        state["running"],
        json!({"kind": "apply", "moduleId": "test.gated"})
    );
    assert_eq!(state["canUndo"], json!(false));
    gate.open();
    job.wait();
}

#[test]
fn the_live_preview_and_the_comparison_toggle_are_in_the_json() {
    let session = session(&Gate::new());
    assert_eq!(state(&session)["preview"]["status"], json!("idle"));

    session
        .start_live_preview(PreviewRequest::new("test.add", add(0.25), 64))
        .unwrap();
    assert_eq!(state(&session)["preview"]["status"], json!("running"));
    wait_until(|| snapshot(&session).preview.has_picture);
    session.set_shows_before(true);

    let state = state(&session);
    assert_eq!(
        state["preview"],
        json!({
            "moduleId": "test.add",
            "status": "ready",
            "error": null,
            "isApproximate": false,
            "region": null,
            "hasPicture": true,
            "revision": 1
        })
    );
    assert_eq!(state["showsBefore"], json!(true));
}

#[test]
fn a_session_without_an_image_has_an_empty_state() {
    let session = stack_session::Session::new(registry(vec![Box::new(AddModule::new())]));

    let state = state(&session);

    assert_eq!(state["hasImage"], json!(false));
    assert_eq!(state["imageToken"], Value::Null);
    assert_eq!(state["history"], json!([]));
    assert_eq!(state["applyBlocker"], json!("noImage"));
}
