use stack_app_lib::quit_gate::QuitGate;

#[test]
fn a_request_to_quit_is_held_back_until_the_window_has_decided() {
    let gate = QuitGate::default();
    assert!(gate.holds_back(), "the window asks first");
    gate.allow();
    assert!(!gate.holds_back(), "after the answer the app may end");
}

mod frames_support;

use frames_support::{Events, Spec, TempDir, add_and_wait, project, write_frame};
use stack_app_lib::quit_gate::save_frames_on_unasked_exit;

#[test]
fn quitting_without_the_question_saves_the_frame_changes_and_after_the_question_saves_nothing() {
    let root = TempDir::new();
    let frames_folder = root.join("frames");
    std::fs::create_dir_all(&frames_folder).unwrap();
    write_frame(&frames_folder, "light_001.fits", &Spec::light());

    // Quit in the Dock: the window never asked, so the import is written.
    let (_folder, state) = project(&root, "Dock");
    add_and_wait(&state, vec![frames_folder.clone()], &Events::default());
    assert!(state.snapshot().dirty);
    assert!(save_frames_on_unasked_exit(&QuitGate::default(), &state));
    assert!(!state.snapshot().dirty, "the frame changes are saved");

    // Cmd+Q, and the person chose Don't Save: the window opened the gate, nothing is written.
    let (_other, discarded) = project(&root, "Discarded");
    add_and_wait(&discarded, vec![frames_folder], &Events::default());
    let gate = QuitGate::default();
    gate.allow();
    assert!(!save_frames_on_unasked_exit(&gate, &discarded));
    assert!(
        discarded.snapshot().dirty,
        "what the person discarded stays unsaved"
    );
}
