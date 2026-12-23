//! The Stack step's state without a window (SIDEREA-259): the settings column and its limits, the checks that stop Start, results and
//! their deletion, variants, and the questions before quitting or switching projects.

mod stack_support;

use std::sync::Arc;

use stack_app_lib::stack::activity::Activity;
use stack_app_lib::stack::overview::SettingsEdit;
use stack_app_lib::stack::run::{Emit, NoOpener};
use stack_app_lib::stack::state::{Options, StackState};
use stack_app_lib::stack::variants::VariantEdit;
use stack_stacking::project_stack_run::Configuration;
use stack_support::{Events, TempDir, host};

fn state(root: &std::path::Path, lights: usize, darks: usize) -> (StackState, Options) {
    let (host, _) = host(root, lights, darks);
    let options = Options {
        configuration: Configuration::default(),
    };
    let emit: Emit = Events::default().emit();
    (
        StackState::new(
            host,
            Activity::new(),
            root.join("queue.json"),
            &options,
            emit,
        ),
        options,
    )
}

#[test]
fn the_sigma_fields_stay_within_the_range_of_the_stepper() {
    let root = TempDir::new();
    let (state, options) = state(root.path(), 4, 0);
    state
        .edit(&SettingsEdit::LowSigma { value: 50.0 }, &options)
        .unwrap();
    state
        .edit(&SettingsEdit::HighSigma { value: 0.0 }, &options)
        .unwrap();
    let settings = state.overview(&options).unwrap().settings;
    assert_eq!((settings.low_sigma, settings.high_sigma), (10.0, 0.5));
}

#[test]
fn a_toggle_is_kept_in_the_project() {
    let root = TempDir::new();
    let (state, options) = state(root.path(), 4, 0);
    assert!(state.overview(&options).unwrap().settings.normalizes);
    state
        .edit(&SettingsEdit::Normalizes { value: false }, &options)
        .unwrap();
    state
        .edit(&SettingsEdit::Mosaic { value: true }, &options)
        .unwrap();
    let overview = state.overview(&options).unwrap();
    assert!(!overview.settings.normalizes && overview.settings.mosaic);
    assert!(state.mosaic(&options).unwrap().is_some());
    state
        .edit(&SettingsEdit::Mosaic { value: false }, &options)
        .unwrap();
    assert!(state.mosaic(&options).unwrap().is_none());
}

#[test]
fn a_project_without_lights_has_a_reason_that_stops_start() {
    let root = TempDir::new();
    let (state, options) = state(root.path(), 0, 0);
    let overview = state.overview(&options).unwrap();
    assert!(
        overview
            .blocker
            .as_ref()
            .is_some_and(|blocker| blocker.message.starts_with("There is nothing to stack")),
        "{:?}",
        overview.blocker
    );
    let other = TempDir::new();
    let (full, options) = self::state(other.path(), 4, 0);
    assert!(full.overview(&options).unwrap().blocker.is_none());
}

#[test]
fn settings_cannot_change_while_a_run_uses_the_project() {
    let root = TempDir::new();
    let (state, options) = state(root.path(), 60, 0);
    let names = std::collections::BTreeMap::new();
    state.start(names, &options, Arc::new(NoOpener)).unwrap();
    let refused = state.edit(&SettingsEdit::Normalizes { value: false }, &options);
    assert_eq!(
        refused,
        Err("Not while a stack or the stack queue is running.".to_string())
    );
    assert!(state.switch_refusal().is_some());
    assert!(
        state
            .quit_lines()
            .iter()
            .any(|line| line == "A stack is still running. Quitting cancels it.")
    );
    state.stop_for_quit();
    assert!(state.quit_lines().is_empty() && state.switch_refusal().is_none());
}

#[test]
fn a_finished_stack_is_listed_and_deleting_removes_only_that_result() {
    let root = TempDir::new();
    let (state, options) = state(root.path(), 4, 0);
    state
        .start(Default::default(), &options, Arc::new(NoOpener))
        .unwrap();
    state.runner().wait();
    let results = state.results();
    assert_eq!(results.len(), 1, "{results:?}");
    assert!(results[0].variant.is_none() && !results[0].has_comparison);
    let path = std::path::PathBuf::from(&results[0].path);
    assert!(path.starts_with(root.path()));
    // A file outside the project's results folder is never touched.
    let outside = root.path().join("keep.fits");
    std::fs::write(&outside, b"x").unwrap();
    state.delete_result(&outside).unwrap();
    assert!(outside.exists(), "a file outside results is left alone");
    state.delete_result(&path).unwrap();
    assert!(state.results().is_empty() && !path.exists());
}

#[test]
fn variants_are_added_renamed_switched_and_deleted() {
    let root = TempDir::new();
    let (state, options) = state(root.path(), 4, 0);
    state.edit_variants(&VariantEdit::Add, &options).unwrap();
    let dialog = state.variants(&options).unwrap();
    assert_eq!(dialog.variants.len(), 1);
    let id = dialog.variants[0].id.clone();
    assert!(
        dialog.variants[0].name.starts_with("Variant"),
        "{}",
        dialog.variants[0].name
    );
    assert!(!dialog.variants[0].stacks);
    state
        .edit_variants(
            &VariantEdit::Rename {
                id: id.clone(),
                name: "  Sky  ".into(),
            },
            &options,
        )
        .unwrap();
    state
        .edit_variants(
            &VariantEdit::Stacks {
                id: id.clone(),
                value: true,
            },
            &options,
        )
        .unwrap();
    let variant = &state.variants(&options).unwrap().variants[0];
    assert_eq!((variant.name.as_str(), variant.stacks), ("Sky", true));
    assert!(
        variant
            .notes
            .iter()
            .any(|note| note.contains("changes nothing")),
        "{:?}",
        variant.notes
    );
    assert_eq!(state.overview(&options).unwrap().variants, 1);
    state
        .edit_variants(&VariantEdit::Delete { id }, &options)
        .unwrap();
    assert!(state.variants(&options).unwrap().variants.is_empty());
}
