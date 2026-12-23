//! `l10n.rs`: the language setting, the catalog lookup with its fallbacks, the placeholders and the dual texts.

use std::sync::Mutex;

use stack_core::l10n::{
    self, Catalog, DualText, Language, TextLanguage, decimal, decimal_in, fill, set_language,
};

/// The language is one setting of the process, so the tests that change it run one after the other.
static LANGUAGE: Mutex<()> = Mutex::new(());

static CATALOG: Catalog = Catalog::new(
    r#"{ "%lld frames": { "plural": 1, "one": "{1} frame", "other": "{1} frames" }, "Stop": "Stop", "Frame {n}": "Frame {n}", "%@ of %lld": "{1} of {2}", "only.english": "in English only",
         "Braces": "{{Object}} stays", "files.menu.session": "Session" }"#,
    r#"{ "%lld frames": { "plural": 1, "one": "{1} Frame", "other": "{1} Frames" }, "Stop": "Stopp", "%@ of %lld": "{2}. von {1}", "Braces": "{{Objekt}} bleibt", "files.menu.session": "Sitzung" }"#,
);

fn german<T>(body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::German);
    let result = body();
    set_language(Language::English);
    result
}

fn english<T>(body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Language::English);
    body()
}

#[test]
fn the_language_is_english_until_set() {
    english(|| assert_eq!(l10n::language(), Language::English));
    german(|| assert_eq!(l10n::language(), Language::German));
}

#[test]
fn a_key_is_looked_up_in_the_language_of_the_interface() {
    english(|| {
        assert_eq!(CATALOG.text("Stop"), "Stop");
        assert_eq!(CATALOG.text("files.menu.session"), "Session");
    });
    german(|| {
        assert_eq!(CATALOG.text("Stop"), "Stopp");
        assert_eq!(CATALOG.text("files.menu.session"), "Sitzung");
    });
}

#[test]
fn a_missing_german_text_shows_english_and_a_missing_key_shows_the_key() {
    german(|| {
        assert_eq!(CATALOG.text("only.english"), "in English only");
        assert_eq!(CATALOG.text("not in the catalog"), "not in the catalog");
    });
}

#[test]
fn the_english_text_is_available_whatever_the_language() {
    german(|| {
        assert_eq!(CATALOG.text_in(TextLanguage::English, "Stop"), "Stop");
        assert_eq!(CATALOG.text_in(TextLanguage::Localized, "Stop"), "Stopp");
    });
}

#[test]
fn placeholders_are_filled_by_position_so_a_translation_may_reorder_them() {
    english(|| assert_eq!(CATALOG.format("%@ of %lld", &[&"Frame", &3]), "Frame of 3"));
    german(|| {
        assert_eq!(
            CATALOG.format("%@ of %lld", &[&"Frame", &3]),
            "3. von Frame"
        )
    });
}

#[test]
fn fill_keeps_a_placeholder_without_argument_and_unescapes_braces() {
    assert_eq!(fill("{1} and {3}", &[&"a", &"b"]), "a and {3}");
    assert_eq!(fill("{{x}} {1}", &[&7]), "{x} 7");
    assert_eq!(fill("no placeholder", &[]), "no placeholder");
    assert_eq!(
        fill("open { brace and {name}", &[&1]),
        "open { brace and {name}"
    );
    assert_eq!(fill("{1}{1}", &[&"ab"]), "abab");
    assert_eq!(fill("{0}", &[&"a"]), "{0}");
}

#[test]
fn a_plural_entry_takes_its_form_from_the_counted_argument() {
    english(|| {
        assert_eq!(CATALOG.format("%lld frames", &[&1]), "1 frame");
        assert_eq!(CATALOG.format("%lld frames", &[&0]), "0 frames");
        assert_eq!(CATALOG.format("%lld frames", &[&5]), "5 frames");
    });
    german(|| {
        assert_eq!(CATALOG.format("%lld frames", &[&1]), "1 Frame");
        assert_eq!(CATALOG.format("%lld frames", &[&2]), "2 Frames");
    });
}

#[test]
fn escaped_braces_of_a_catalog_text_come_out_as_braces() {
    english(|| assert_eq!(CATALOG.text("Braces"), "{Object} stays"));
    german(|| assert_eq!(CATALOG.text("Braces"), "{Objekt} bleibt"));
}

#[test]
fn a_dual_text_holds_both_languages() {
    german(|| {
        let text = CATALOG.dual("%@ of %lld", &[&"Frame", &3]);
        assert_eq!(text.localized, "3. von Frame");
        assert_eq!(text.english, "Frame of 3");
        assert_eq!(text.to_string(), "3. von Frame");
        assert_eq!(text.text(TextLanguage::English), "Frame of 3");
    });
}

#[test]
fn dual_texts_are_equal_when_their_english_side_is() {
    let german_made = DualText::new("Stopp", "Stop");
    assert_eq!(german_made, DualText::plain("Stop"));
    assert_eq!(german_made, "Stop");
    assert_ne!(german_made, DualText::plain("Go"));
}

#[test]
fn the_system_language_is_the_first_preferred_one_the_app_has() {
    assert_eq!(
        Language::from_preferences(&["de-DE", "en"]),
        Language::German
    );
    assert_eq!(
        Language::from_preferences(&["fr-FR", "de"]),
        Language::German
    );
    assert_eq!(
        Language::from_preferences(&["en_US", "de"]),
        Language::English
    );
    assert_eq!(
        Language::from_preferences(&["fr", "es-419"]),
        Language::English
    );
    assert_eq!(Language::from_preferences::<&str>(&[]), Language::English);
    assert_eq!(Language::from_code("de"), Some(Language::German));
    assert_eq!(Language::from_code("fr"), None);
}

#[test]
fn numbers_take_the_decimal_mark_of_the_language() {
    assert_eq!(decimal_in(Language::English, 1.5, 2), "1.50");
    assert_eq!(decimal_in(Language::German, 1.5, 2), "1,50");
    assert_eq!(decimal_in(Language::German, -2.0, 0), "-2");
    german(|| assert_eq!(decimal(0.25, 1), "0,2"));
    english(|| assert_eq!(decimal(0.25, 1), "0.2"));
}

#[test]
fn a_catalog_that_is_not_a_flat_object_of_texts_is_reported_and_shows_the_keys() {
    static BROKEN: Catalog = Catalog::new(r#"{ "Stop": { "one": "a" } }"#, r#"{}"#);
    let error = BROKEN
        .read()
        .expect_err("an object as a value is not a text");
    assert_eq!(error.language, Language::English);
    english(|| assert_eq!(BROKEN.text("Stop"), "Stop"));
}
