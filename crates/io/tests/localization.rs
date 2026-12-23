//! SIDEREA-252: the texts of the file errors and the overlay in two languages. An error shows in the language of the interface and
//! keeps its English text for a log; what a file or an overlay holds follows its own rules.

mod common;

use std::sync::Mutex;

use common::*;
use stack_core::l10n::{Language, TextLanguage, set_language};
use stack_io::export::overlay::{
    OverlayLanguage, OverlayPlaceholder, OverlayPresetError, OverlayPresets,
};
use stack_io::l10n::catalog;
use stack_io::{FitsReader, ImageFileError};

static LANGUAGE: Mutex<()> = Mutex::new(());

fn in_language<T>(language: Language, body: impl FnOnce() -> T) -> T {
    let _guard = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(language);
    let result = body();
    set_language(Language::English);
    result
}

fn truncated_fits() -> Vec<u8> {
    let header = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", "-32"),
        ("NAXIS", "2"),
        ("NAXIS1", "1000"),
        ("NAXIS2", "1000"),
    ]);
    make_fits(&header, &[0; 16])
}

#[test]
fn the_catalog_of_the_crate_reads() {
    catalog()
        .read()
        .expect("locales/en.json and de.json are flat objects of texts");
}

#[test]
fn a_file_error_is_told_in_the_language_of_the_interface_and_keeps_its_english_text() {
    let bytes = truncated_fits();
    // Shown text depends on the global language, which the other tests switch in parallel: read it under the lock only.
    let (error, shown) = in_language(Language::English, || {
        let error = FitsReader.decode(&bytes).unwrap_err();
        let shown = error.to_string();
        (error, shown)
    });
    assert_eq!(
        shown,
        "The file could not be read: Data section is truncated. Check that the file is complete and not damaged; if it came from a card or drive, copy it again."
    );
    let (german, english) = in_language(Language::German, || {
        let error = FitsReader.decode(&bytes).unwrap_err();
        (error.to_string(), error.english_description())
    });
    assert_eq!(
        german,
        "Die Datei konnte nicht gelesen werden: Der Datenbereich ist abgeschnitten. Prüfe, ob die Datei vollständig und unbeschädigt ist; stammt sie von einer Karte oder einem Laufwerk, kopiere sie erneut."
    );
    assert_eq!(
        english, shown,
        "the log text is English whatever the language is"
    );
    assert_eq!(error.description(TextLanguage::English), english);
}

#[test]
fn an_error_made_in_german_equals_the_same_error_made_in_english() {
    let bytes = truncated_fits();
    let english = in_language(Language::English, || FitsReader.decode(&bytes).unwrap_err());
    let german = in_language(Language::German, || FitsReader.decode(&bytes).unwrap_err());
    assert_eq!(english, german, "errors compare by their English side");
}

#[test]
fn a_detail_with_a_value_is_filled_in_both_languages() {
    let header = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", "12"),
        ("NAXIS", "2"),
        ("NAXIS1", "2"),
        ("NAXIS2", "2"),
    ]);
    let bytes = make_fits(&header, &[0; 16]);
    let (german, english) = in_language(Language::German, || {
        let error = FitsReader.decode(&bytes).unwrap_err();
        (error.to_string(), error.english_description())
    });
    assert!(
        german.starts_with("Nicht unterstütztes Dateiformat: FITS mit BITPIX=12."),
        "{german}"
    );
    assert!(
        english.starts_with("Unsupported file format: FITS with BITPIX=12."),
        "{english}"
    );
}

#[test]
fn an_error_that_names_a_file_takes_the_file_as_it_is() {
    let error = ImageFileError::OutOfSpace("a.fits".to_string());
    assert!(in_language(Language::German, || error.to_string()).contains("a.fits"));
    assert!(
        in_language(Language::English, || error.to_string())
            .starts_with("No space left on the device while writing a.fits.")
    );
}

#[test]
fn the_overlay_texts_follow_the_language_of_the_overlay_not_the_interface() {
    // The interface is German, the overlay English: the picture says "220 minutes".
    in_language(Language::German, || {
        assert_eq!(
            OverlayPlaceholder::total_time(Some(13_200.0), OverlayLanguage::English),
            "220 minutes"
        );
        assert_eq!(
            OverlayPlaceholder::total_time(Some(13_200.0), OverlayLanguage::German),
            "220 Minuten"
        );
        assert_eq!(
            OverlayPlaceholder::total_time(Some(60.0), OverlayLanguage::German),
            "1 Minute"
        );
    });
    let starter = |language| OverlayPresets::starter(language).name;
    assert_eq!(starter(OverlayLanguage::English), "Starter");
}

#[test]
fn an_overlay_error_follows_the_language_of_the_interface() {
    let error = OverlayPresetError::NameTaken;
    assert_eq!(
        in_language(Language::English, || error.to_string()),
        "A preset with this name already exists."
    );
    assert_eq!(
        in_language(Language::German, || error.to_string()),
        "Ein Preset mit diesem Namen gibt es schon."
    );
}
