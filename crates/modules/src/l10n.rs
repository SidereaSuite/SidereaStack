//! Swift: `NSLocalizedString(..., bundle: .module)` of `SidereaModules` (SIDEREA-252). The texts of the modules for the user: error
//! reasons and notes are looked up here when they are made; module names, parameter labels and option labels stay English in the
//! descriptors and are translated where the window gets them (`ModuleRegistry::infos_translated` with [`translate`]), so histories
//! and files never hold a translation.

use std::fmt::Display;

use stack_core::l10n::{Catalog, DualText};

static CATALOG: Catalog = Catalog::new(
    include_str!("../locales/en.json"),
    include_str!("../locales/de.json"),
);

/// The catalog of this crate (for the check of the names and labels of the modules).
pub fn catalog() -> &'static Catalog {
    &CATALOG
}

/// What a name, a label or an option label (English, the key of its translation) is called in the language of the interface.
pub fn translate(text: &str) -> String {
    CATALOG.text(text)
}

/// The text of `key` in the language of the interface.
pub(crate) fn tr(key: &str) -> String {
    CATALOG.text(key)
}

/// The text of `key` with its numbered placeholders filled.
pub(crate) fn trf(key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format(key, arguments)
}

#[allow(dead_code)]
pub(crate) fn tr_dual(key: &str, arguments: &[&dyn Display]) -> DualText {
    CATALOG.dual(key, arguments)
}
