use stack_app_lib::quit_gate::QuitGate;

#[test]
fn a_request_to_quit_is_held_back_until_the_window_has_decided() {
    let gate = QuitGate::default();
    assert!(gate.holds_back(), "the window asks first");
    gate.allow();
    assert!(!gate.holds_back(), "after the answer the app may end");
}
