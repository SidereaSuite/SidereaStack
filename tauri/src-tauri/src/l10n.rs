//! The texts of the app's Rust side for the user (SIDEREA-252): error messages, window titles, what a command answers in words. The
//! catalog is the one of the window (`../src/locales/{en,de}.json`, the String Catalog of the Swift app plus the texts of the rewrite), so
//! a text is written once. A key is the English text; `tr("...")` looks it up in the language of the app, `trf` fills its placeholders:
//!
//! ```ignore
//! tr("Open an image first: a module works on the image in front.")
//! trf("%@ copy", &[&name])      // the catalog text "{1} copy"
//! ```
//!
//! The check of the catalogs (`crates/core/tests/localization.rs`) finds every literal key of these calls in the catalog.

use std::fmt::Display;

use stack_core::l10n::{Catalog, DualText};

static CATALOG: Catalog = Catalog::new(
    include_str!("../../src/locales/en.json"),
    include_str!("../../src/locales/de.json"),
);

/// The catalog itself, for the tests.
pub fn catalog() -> &'static Catalog {
    &CATALOG
}

/// The text of `key` in the language of the app.
pub fn tr(key: &str) -> String {
    CATALOG.text(key)
}

/// The text of `key` with its numbered placeholders filled with `arguments`.
pub fn trf(key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format(key, arguments)
}

/// A key that goes to the window as it is and is translated there, so the text follows a change of the language without a new answer from
/// Rust. The check of the catalogs finds it like a `tr` call.
pub const fn tr_key(key: &'static str) -> &'static str {
    key
}

/// The text of `key` in both languages, for a message that a log or a file also holds.
pub fn tr_dual(key: &str, arguments: &[&dyn Display]) -> DualText {
    CATALOG.dual(key, arguments)
}
