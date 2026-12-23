//! The few texts of this crate that reach the user (Swift: the spectral curve of `SidereaModules` read a CSV file and told what was
//! wrong with it). The catalog is `crates/core/locales`; everything else of the core is a programming error and stays English.

use std::fmt::Display;

use crate::l10n::Catalog;

static CATALOG: Catalog = Catalog::new(
    include_str!("../locales/en.json"),
    include_str!("../locales/de.json"),
);

/// The catalog of this crate (for the check of the catalogs).
pub fn catalog() -> &'static Catalog {
    &CATALOG
}

/// The text of `key` with its numbered placeholders filled, in the language of the interface.
pub(crate) fn trf(key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format(key, arguments)
}
