//! SIDEREA-252: the language of the app's Rust side. The settings name it, "System" follows the language the window reports, and the
//! core (module names, messages) and the texts of this crate answer in it. A test binary of its own: the language is process-wide.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};
use stack_app_lib::app_state::AppState;
use stack_app_lib::workspace::Workspace;
use stack_core::l10n::{Language, language, set_language};

static LANGUAGE: Mutex<()> = Mutex::new(());

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-language-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// The language is process-wide, so the tests take turns and leave English behind.
fn alone<T>(body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    let result = body();
    set_language(Language::English);
    result
}

fn module_name(modules: &Value, id: &str) -> String {
    modules
        .as_array()
        .and_then(|list| list.iter().find(|module| module["id"] == id))
        .and_then(|module| module["name"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[test]
fn the_setting_picks_the_language_of_the_core() {
    alone(|| {
        let state = AppState::new(&folder("setting"), &[]);
        let modules = |state: &AppState| {
            state.apply_language();
            Workspace::new().unwrap().modules().unwrap()
        };
        // "System" is English until the window reports the language of the system.
        assert_eq!(state.language(), Language::English);
        assert_eq!(module_name(&modules(&state), "builtin.crop"), "Crop");

        state.set_settings(&json!({"language": "de"})).unwrap();
        assert_eq!(language(), Language::German);
        assert_eq!(module_name(&modules(&state), "builtin.crop"), "Zuschneiden");
        let german = Workspace::new().unwrap().modules().unwrap();
        // The ids, which histories and files hold, never change.
        assert!(
            german
                .as_array()
                .unwrap()
                .iter()
                .any(|module| module["id"] == "builtin.crop")
        );

        state.set_settings(&json!({"language": "en"})).unwrap();
        assert_eq!(language(), Language::English);
        assert_eq!(module_name(&modules(&state), "builtin.crop"), "Crop");
    });
}

#[test]
fn system_follows_the_language_the_window_reports_and_a_chosen_language_does_not() {
    alone(|| {
        let state = AppState::new(&folder("system"), &[]);
        state.set_settings(&json!({"language": "system"})).unwrap();
        assert_eq!(state.set_system_language("de"), Language::German);
        assert_eq!(language(), Language::German);
        assert_eq!(state.set_system_language("en"), Language::English);
        assert_eq!(language(), Language::English);
        // A language the app has no translation for is English.
        assert_eq!(state.set_system_language("fr"), Language::English);

        state.set_settings(&json!({"language": "de"})).unwrap();
        assert_eq!(state.set_system_language("en"), Language::German);
        assert_eq!(language(), Language::German);
    });
}

#[test]
fn a_message_of_the_app_comes_in_the_language_and_the_settings_file_does_not_change_with_it() {
    alone(|| {
        let config = folder("message");
        let state = AppState::new(&config, &[]);
        state.set_settings(&json!({"language": "de"})).unwrap();
        let german = state.new_project(&config.join("P"), "  ").unwrap_err().0;
        assert_eq!(german, "Das Projekt braucht einen Namen.");
        let german_file = fs::read_to_string(config.join("settings.json")).unwrap();

        state.set_settings(&json!({"language": "en"})).unwrap();
        let english = state.new_project(&config.join("P"), "  ").unwrap_err().0;
        assert_eq!(english, "The project needs a name.");
        let english_file = fs::read_to_string(config.join("settings.json")).unwrap();
        // Only the language itself differs: every other setting is stored the same.
        let strip = |text: &str| {
            let mut value: Value = serde_json::from_str(text).unwrap();
            value.as_object_mut().unwrap().remove("language");
            value
        };
        assert_eq!(strip(&german_file), strip(&english_file));
    });
}
