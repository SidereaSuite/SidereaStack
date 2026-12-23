//! SIDEREA-252: the messages of the session crate in two languages; what a session or an edit project file holds does not change
//! with the language.

use std::sync::Mutex;

use stack_core::l10n::{Language, set_language};
use stack_session::l10n::catalog;
use stack_session::{
    ApplyBlocker, CanvasDesktops, EditProjectFileError, HandoffError, ReplayFailure,
};

static LANGUAGE: Mutex<()> = Mutex::new(());

fn in_language<T>(language: Language, body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(language);
    let result = body();
    set_language(Language::English);
    result
}

#[test]
fn the_catalog_of_the_crate_reads() {
    catalog()
        .read()
        .expect("locales/en.json and de.json are flat objects of texts");
}

#[test]
fn a_blocker_is_told_in_the_language_of_the_interface() {
    assert_eq!(
        in_language(Language::English, || ApplyBlocker::NoImage.to_string()),
        "Open an image first: a module works on the image in front."
    );
    assert_eq!(
        in_language(Language::German, || ApplyBlocker::NoImage.to_string()),
        "Öffne zuerst ein Bild: Ein Modul bearbeitet das vordere Bild."
    );
}

#[test]
fn a_replay_failure_puts_its_values_where_the_german_sentence_wants_them() {
    let failure = ReplayFailure::UnknownModule {
        position: 2,
        id: "test.gone".into(),
        name: "Gone".into(),
    };
    assert_eq!(
        in_language(Language::English, || failure.to_string()),
        "Step 2 (Gone) was not restored: this version of Siderea Stack has no module “test.gone”. The steps before it were applied."
    );
    let german = in_language(Language::German, || failure.to_string());
    assert!(german.starts_with("Schritt 2 (Gone) "), "{german}");
    assert!(german.contains("„test.gone“"), "{german}");
    let cancelled = ReplayFailure::Cancelled {
        position: 3,
        name: "Crop".into(),
    };
    assert!(
        in_language(Language::German, || cancelled.to_string()).starts_with("Schritt 3 (Crop) ")
    );
}

#[test]
fn file_errors_and_handoff_errors_are_translated_with_their_values() {
    let error = EditProjectFileError::UnsupportedVersion(9);
    assert!(in_language(Language::English, || error.to_string()).contains("(file format 9)"));
    assert!(in_language(Language::German, || error.to_string()).contains("9"));
    assert_ne!(
        in_language(Language::English, || error.to_string()),
        in_language(Language::German, || error.to_string())
    );
    let handoff = HandoffError::Unreadable {
        file: "r.fits".into(),
        reason: "damaged".into(),
    };
    assert!(in_language(Language::German, || handoff.to_string()).contains("r.fits"));
    assert!(in_language(Language::German, || handoff.to_string()).contains("damaged"));
}

#[test]
fn the_title_of_a_desktop_and_the_saved_names_do_not_depend_on_the_language() {
    let desktops = CanvasDesktops::default();
    let english = in_language(Language::English, || desktops.title(0));
    let german = in_language(Language::German, || desktops.title(0));
    assert_eq!(
        english, german,
        "the title is `Desktop n` until it is localized in the window"
    );
}
