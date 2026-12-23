//! The "Compute threads" setting reaches `stack_core::threads` (SIDEREA-256). The limit is global to the process, so this binary
//! holds one test only.

use std::path::PathBuf;

use serde_json::json;
use stack_app_lib::app_state::AppState;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "siderea-compute-threads-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn a_change_of_one_setting_keeps_the_others_and_the_thread_limit_follows() {
    let config = folder("patch");
    let state = AppState::new(&config, &[config.join("missing.plist")]);
    let cores = stack_core::threads::available();
    state
        .set_settings(&json!({"computeThreads": 1, "textSizePercent": 130}))
        .unwrap();
    assert_eq!(state.settings().compute_threads, Some(1));
    // The window sends only what changed.
    state.set_settings(&json!({"appearance": "light"})).unwrap();
    assert_eq!(state.settings().text_size_percent, 130);
    assert_eq!(state.settings().compute_threads, Some(1));
    assert_eq!(stack_core::threads::limit(), 1);
    state
        .set_settings(&json!({"computeThreads": null}))
        .unwrap();
    assert_eq!(state.settings().compute_threads, None);
    assert_eq!(stack_core::threads::limit(), cores);
}
