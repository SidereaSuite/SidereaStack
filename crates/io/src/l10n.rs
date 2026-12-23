//! Swift: `NSLocalizedString(..., bundle: .module)` of `SidereaIO` and `SidereaIOLibRaw` (SIDEREA-252). The texts of this crate for the user
//! are looked up here, in the catalog of `locales/` (the LibRaw texts too: this crate reads the RAW files). A detail of a file error is a
//! [`DualText`], so the screen shows it in the language of the interface and the run log in English.

use std::fmt::Display;

use stack_core::l10n::{Catalog, DualText, Language, TextLanguage};

static CATALOG: Catalog = Catalog::new(
    include_str!("../locales/en.json"),
    include_str!("../locales/de.json"),
);

/// The catalog of this crate.
pub fn catalog() -> &'static Catalog {
    &CATALOG
}

/// The text of `key` in the language of the interface.
pub(crate) fn tr(key: &str) -> String {
    CATALOG.text(key)
}

/// The text of `key` with its numbered placeholders filled, in the language of the interface.
pub(crate) fn trf(key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format(key, arguments)
}

/// [`trf`] in one language of a [`DualText`].
pub(crate) fn trf_in(language: TextLanguage, key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format_in(language, key, arguments)
}

/// The text of `key` in both languages.
pub(crate) fn tr_dual(key: &str, arguments: &[&dyn Display]) -> DualText {
    CATALOG.dual(key, arguments)
}

/// The text of `key` in `language`, which is not the one of the interface: an export overlay is written in the language the user
/// chose for it.
pub(crate) fn tr_for(key: &str, language: Language) -> String {
    CATALOG.format_for(language, key, &[])
}

/// [`tr_for`] with the numbered placeholders filled.
pub(crate) fn trf_for(key: &str, language: Language, arguments: &[&dyn Display]) -> String {
    CATALOG.format_for(language, key, arguments)
}
