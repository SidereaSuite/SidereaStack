//! Swift: `NSLocalizedString(..., bundle: .module)` of `SidereaSession` (SIDEREA-252). The messages of the failures and blockers
//! are looked up here when they are shown; what a session, a history or an edit project file holds stays language-neutral.

use std::fmt::Display;

use stack_core::l10n::Catalog;

static CATALOG: Catalog = Catalog::new(
    include_str!("../locales/en.json"),
    include_str!("../locales/de.json"),
);

/// The catalog of this crate (for the check of the catalogs).
pub fn catalog() -> &'static Catalog {
    &CATALOG
}

/// The text of `key` in the language of the interface.
pub(crate) fn tr(key: &str) -> String {
    CATALOG.text(key)
}

/// The text of `key` with its numbered placeholders filled.
pub(crate) fn trf(key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format(key, arguments)
}
