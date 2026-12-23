//! Paste Steps and the history (SIDEREA-223): the steps of one paste share a group, and undo, redo, jumping and the edit
//! project treat that group as one step.

mod support;

use std::fs;
use std::time::Duration;

use serde_json::Value;
use stack_core::StepMask;
use stack_session::{AppliedStep, EditProject, EditProjectFile, EditSource, Session};
use support::{Gate, add, image, session_with, standard_modules, tenths};
use uuid::Uuid;

fn step(amount: f64, group: Option<Uuid>) -> AppliedStep {
    AppliedStep {
        module_id: "test.add".to_owned(),
        module_name: "Add".to_owned(),
        parameters: add(amount),
        mask: StepMask::none(),
        group,
    }
}

/// One ordinary +0.1 step, then a paste of two +0.1 steps: three entries, brightness 0.3, the last two grouped.
fn pasted(gate: &std::sync::Arc<Gate>) -> (Session, Uuid) {
    let session = support::session(gate);
    session.apply("test.add", add(0.1)).unwrap().wait();
    let group = Uuid::new_v4();
    session
        .replay(&[step(0.1, Some(group)), step(0.1, Some(group))])
        .unwrap();
    assert_eq!(session.snapshot().active, 3);
    (session, group)
}

fn active(session: &Session) -> usize {
    session.snapshot().active
}

#[test]
fn one_undo_takes_back_the_whole_pasted_group() {
    let (session, _) = pasted(&Gate::new());

    session.undo().unwrap();

    assert_eq!(active(&session), 1);
    assert_eq!(tenths(&session.current_image().unwrap()), 1);
}

#[test]
fn one_redo_puts_back_the_whole_pasted_group() {
    let (session, _) = pasted(&Gate::new());
    // Before the group: the position just before the first pasted step.
    session.jump_to(1).unwrap();

    session.redo().unwrap();

    assert_eq!(active(&session), 3);
    assert_eq!(tenths(&session.current_image().unwrap()), 3);
}

#[test]
fn a_jump_into_a_group_goes_to_its_edge_in_the_direction_of_the_jump() {
    let (session, _) = pasted(&Gate::new());

    // Backwards from the end: position 2 is inside the group (entries 2 and 3), so it ends before the group.
    session.jump_to(2).unwrap();
    assert_eq!(active(&session), 1);

    // Forwards from before the group: position 2 is inside, so it ends after the group.
    session.jump_to(2).unwrap();
    assert_eq!(active(&session), 3);

    // Positions on the edges of the group are reached as asked.
    session.jump_to(1).unwrap();
    assert_eq!(active(&session), 1);
    session.jump_to(3).unwrap();
    assert_eq!(active(&session), 3);
}

#[test]
fn a_pasted_group_survives_saving_and_opening_an_edit_project() {
    let gate = Gate::new();
    let (live, group) = pasted(&gate);
    let package = std::env::temp_dir()
        .join(format!("siderea-paste-group-{}", std::process::id()))
        .join("a.sidereaedit");
    let _ = fs::remove_dir_all(&package);
    let project = EditProject {
        source: EditSource::Embedded,
        steps: live.applied_steps(),
        painted_mask: None,
    };
    EditProjectFile::write(&project, Some(&image(4, 4, 0.0)), &package).unwrap();

    // The file names the group on the two pasted steps only, in the form the Swift app writes.
    let json: Value =
        serde_json::from_slice(&fs::read(package.join("project.json")).unwrap()).unwrap();
    assert_eq!(json["steps"][0].get("group"), None);
    assert_eq!(json["steps"][1]["group"], group.to_string());
    assert_eq!(json["steps"][2]["group"], group.to_string());

    let read = EditProjectFile::read(&package).unwrap();
    assert_eq!(read.steps[0].group, None);
    assert_eq!(read.steps[1].group, Some(group));
    assert_eq!(read.steps[2].group, Some(group));

    let reopened = session_with(standard_modules(&gate), Duration::from_millis(10));
    reopened.start(image(4, 4, 0.0));
    reopened.replay(&read.steps).unwrap();
    assert_eq!(active(&reopened), 3);
    reopened.undo().unwrap();
    assert_eq!(active(&reopened), 1);
    assert_eq!(tenths(&reopened.current_image().unwrap()), 1);
}
