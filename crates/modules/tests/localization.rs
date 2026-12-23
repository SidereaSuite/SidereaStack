//! Port of `LocalizationTests.everyModuleNameParameterLabelAndOptionLabelIsInTheModulesCatalog` (SIDEREA-252), and what the rewrite
//! adds: the window gets the names and labels in the language of the interface, while ids, values and histories stay the same.
//! The language is one setting of the process, so the tests that change it run one after the other.

mod support;

use std::sync::Mutex;

use serde_json::Value;
use stack_core::l10n::{Language, set_language};
use stack_core::{ModuleError, ParameterKind, ProcessingModule};
use stack_modules::l10n::{catalog, translate};
use stack_modules::{CropModule, builtin_modules, builtin_registry};
use support::values_of;

static LANGUAGE: Mutex<()> = Mutex::new(());

fn in_german<T>(body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::German);
    let result = body();
    set_language(Language::English);
    result
}

fn in_english<T>(body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    body()
}

#[test]
fn every_module_name_parameter_label_and_option_label_has_a_german_catalog_entry() {
    catalog()
        .read()
        .expect("the catalogs of the modules are valid JSON");
    let mut missing = Vec::new();
    let mut known = |text: &str, what: String| {
        if !catalog().contains(Language::English, text)
            || !catalog().contains(Language::German, text)
        {
            missing.push(what);
        }
    };
    for module in builtin_modules() {
        known(module.name(), format!("name '{}'", module.name()));
        for parameter in module.parameters() {
            known(
                &parameter.label,
                format!("label '{}' of {}", parameter.label, module.id()),
            );
            if let ParameterKind::Choice { options } = &parameter.kind {
                for option in options {
                    known(
                        &option.label,
                        format!("option '{}' of {}", option.label, module.id()),
                    );
                }
            }
        }
    }
    assert!(missing.is_empty(), "No catalog entry for: {missing:#?}");
}

#[test]
fn the_window_gets_names_and_labels_in_the_language_of_the_interface() {
    let registry = builtin_registry().unwrap();
    let english =
        in_english(|| serde_json::to_value(registry.infos_translated(&translate)).unwrap());
    let german = in_german(|| serde_json::to_value(registry.infos_translated(&translate)).unwrap());
    let stretch = |json: &Value| {
        json.as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == "builtin.histogram-stretch")
            .unwrap()
            .clone()
    };
    assert_eq!(stretch(&english)["name"], "Histogram Stretch");
    let crop = |json: &Value| {
        json.as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == "builtin.crop")
            .unwrap()
            .clone()
    };
    assert_eq!(crop(&english)["name"], "Crop");
    assert_eq!(crop(&german)["name"], "Zuschneiden");
    assert_eq!(stretch(&english)["parameters"][1]["label"], "Shadows");
    assert_eq!(stretch(&german)["parameters"][1]["label"], "Tiefen");
    assert_eq!(
        stretch(&german)["parameters"][0]["kind"]["options"][1]["label"],
        "Getrennt"
    );
}

#[test]
fn ids_defaults_and_option_ids_do_not_depend_on_the_language() {
    let registry = builtin_registry().unwrap();
    let english =
        in_english(|| serde_json::to_value(registry.infos_translated(&translate)).unwrap());
    let german = in_german(|| serde_json::to_value(registry.infos_translated(&translate)).unwrap());
    assert_eq!(without_texts(english), without_texts(german));
}

/// The JSON of the infos without the texts the language changes: every `name` and `label`.
fn without_texts(mut json: Value) -> Value {
    match &mut json {
        Value::Object(object) => {
            object.remove("name");
            object.remove("label");
            object
                .values_mut()
                .for_each(|value| *value = without_texts(value.take()));
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|value| *value = without_texts(value.take())),
        _ => {}
    }
    json
}

#[test]
fn a_module_keeps_its_english_name_for_histories_and_files() {
    in_german(|| {
        assert_eq!(CropModule::new().name(), "Crop");
        assert_eq!(translate(CropModule::new().name()), "Zuschneiden");
    });
}

#[test]
fn an_error_reason_is_told_in_the_language_of_the_interface() {
    let module = CropModule::new();
    let values = values_of(&module, &[("top", -1.0)], &[]);
    let image = support::row_image(&[[0.1, 0.2, 0.3]]);
    let reason = |result: Result<_, ModuleError>| match result {
        Err(ModuleError::InvalidParameter { reason, .. }) => reason,
        other => panic!("expected an InvalidParameter error, got {other:?}"),
    };
    assert_eq!(
        in_english(|| reason(module.apply(&image, &values))),
        "A margin cannot be negative."
    );
    assert_eq!(
        in_german(|| reason(module.apply(&image, &values))),
        "Ein Rand darf nicht negativ sein."
    );
}
