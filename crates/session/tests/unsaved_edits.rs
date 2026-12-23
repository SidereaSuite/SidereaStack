//! `hasUnsavedEdits` and `markSaved` of `SidereaSession`: applied steps that no export, edit project or session holds, and a painted mask
//! changed since it was saved. Undo back to the saved state counts as saved, as it does in the Swift app.

mod support;

use stack_core::{PaintBrush, PaintMode};
use stack_session::{ApplyOutcome, Session};
use support::*;

fn apply_add(session: &Session, amount: f64) {
    let job = session.apply("test.add", add(amount)).unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);
}

fn paint(session: &Session) {
    session.begin_stroke(PaintBrush::new(PaintMode::Paint, 2.0, 0.5, 1.0), 1.0, 1.0);
    session.end_stroke();
}

#[test]
fn a_fresh_image_has_nothing_unsaved() {
    let session = session(&Gate::new());
    assert!(!session.has_unsaved_edits());
}

#[test]
fn an_applied_step_is_unsaved_until_it_is_marked_saved() {
    let session = session(&Gate::new());
    apply_add(&session, 0.1);
    assert!(session.has_unsaved_edits());
    session.mark_saved();
    assert!(!session.has_unsaved_edits());
    apply_add(&session, 0.1);
    assert!(
        session.has_unsaved_edits(),
        "a step after the save is unsaved again"
    );
}

#[test]
fn undoing_back_to_the_saved_state_is_saved_again_and_going_past_it_is_not() {
    let session = session(&Gate::new());
    apply_add(&session, 0.1);
    apply_add(&session, 0.1);
    session.mark_saved();
    session.undo().unwrap();
    assert!(
        session.has_unsaved_edits(),
        "one step back is a state nobody saved"
    );
    session.redo().unwrap();
    assert!(
        !session.has_unsaved_edits(),
        "redo to the saved state is saved"
    );
}

#[test]
fn undoing_every_step_leaves_nothing_unsaved_as_swift_counts_it() {
    let session = session(&Gate::new());
    apply_add(&session, 0.1);
    session.undo().unwrap();
    assert!(!session.has_unsaved_edits(), "no applied step is left");
}

#[test]
fn a_painted_mask_counts_until_it_is_saved() {
    let session = session(&Gate::new());
    paint(&session);
    assert!(session.has_unsaved_edits());
    session.mark_saved();
    assert!(!session.has_unsaved_edits());
    assert!(session.undo_paint());
    assert!(
        session.has_unsaved_edits(),
        "undoing a stroke changes the mask again"
    );
}

#[test]
fn a_restored_mask_and_a_new_image_start_clean() {
    let session = session(&Gate::new());
    paint(&session);
    session.restore_painted_mask(session.painted_mask());
    assert!(!session.has_unsaved_edits());
    apply_add(&session, 0.1);
    session.start(image(4, 4, 0.0));
    assert!(
        !session.has_unsaved_edits(),
        "a new original has an empty history"
    );
    apply_add(&session, 0.1);
    assert!(
        session.has_unsaved_edits(),
        "a save of the old image does not carry over"
    );
}

#[test]
fn marking_saved_is_no_change_of_the_session() {
    let session = session(&Gate::new());
    apply_add(&session, 0.1);
    let before = snapshot(&session).revision;
    session.mark_saved();
    assert_eq!(snapshot(&session).revision, before);
}
