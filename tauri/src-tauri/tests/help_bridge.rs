//! The link between the help window and the app (SIDEREA-276): the small script the pages of the help carry, what it reports about the
//! window's history, what the Help menu sends back, and the state the menu is made from. No window is opened here.

use stack_app_lib::help::bridge::{
    HelpAction, HelpWindowDto, HelpWindowState, PageHistory, STATE_PATH, parse_history, with_bridge,
};

#[test]
fn a_report_of_the_page_says_whether_there_is_a_page_before_and_after() {
    assert_eq!(
        parse_history(Some("back=1&forward=0")),
        Some(PageHistory {
            can_go_back: true,
            can_go_forward: false
        })
    );
    assert_eq!(
        parse_history(Some("forward=1&back=0&t=12")),
        Some(PageHistory {
            can_go_back: false,
            can_go_forward: true
        })
    );
}

#[test]
fn a_report_that_does_not_say_both_is_not_taken() {
    assert_eq!(parse_history(None), None);
    assert_eq!(parse_history(Some("")), None);
    assert_eq!(parse_history(Some("back=1")), None);
    assert_eq!(parse_history(Some("back=yes&forward=no")), None);
}

#[test]
fn the_script_goes_in_right_after_the_head_and_reports_to_the_state_address() {
    let page = b"<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body></body></html>";
    let bridged = String::from_utf8(with_bridge(page)).unwrap();
    assert!(bridged.contains("<head><script>"), "{bridged}");
    assert!(bridged.contains("</script><meta charset"), "{bridged}");
    assert!(bridged.contains(STATE_PATH));
    assert_eq!(bridged.matches("<script>").count(), 1);
}

#[test]
fn a_page_without_a_head_is_left_alone() {
    assert_eq!(with_bridge(b"plain"), b"plain");
}

#[test]
fn each_menu_item_runs_its_own_script_in_the_page() {
    assert_eq!(HelpAction::Back.script(), "history.back()");
    assert_eq!(HelpAction::Forward.script(), "history.forward()");
    assert!(HelpAction::Find.script().contains("__helpFind"));
}

#[test]
fn the_state_follows_the_window_from_opening_to_closing() {
    let state = HelpWindowState::default();
    assert_eq!(state.snapshot(), HelpWindowDto::default());

    let opened = state.opened();
    assert!(opened.open && !opened.focused && !opened.can_go_back);

    let focused = state.focus(true);
    assert!(focused.open && focused.focused);

    let loaded = state.page_loaded(PageHistory {
        can_go_back: true,
        can_go_forward: false,
    });
    assert!(loaded.can_go_back && !loaded.can_go_forward && loaded.focused);

    let blurred = state.focus(false);
    assert!(!blurred.focused && blurred.can_go_back);

    let closed = state.closed();
    assert_eq!(closed, HelpWindowDto::default());
    assert_eq!(state.snapshot(), HelpWindowDto::default());
}

#[test]
fn a_report_that_arrives_after_the_window_closed_does_not_open_it_again() {
    let state = HelpWindowState::default();
    let late = state.page_loaded(PageHistory {
        can_go_back: true,
        can_go_forward: true,
    });
    assert_eq!(late, HelpWindowDto::default());
    assert_eq!(state.focus(true), HelpWindowDto::default());
}
