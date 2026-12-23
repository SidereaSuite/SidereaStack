//! Swift: `NSLocalizedString(..., bundle: .module)` of `SidereaStacking` (SIDEREA-252). The texts of the stacking run for the user:
//! what the screen shows is looked up in the language of the interface, a line of the run log is always English (`tr_log`).
//! What a project, a cache key or a manifest holds never goes through here.

use std::fmt::Display;

use stack_core::l10n::{Catalog, TextLanguage};

use crate::log_text::LogText;
use crate::step::StepName;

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

/// The text of `key` with its numbered placeholders filled, in the language of the interface.
pub(crate) fn trf(key: &str, arguments: &[&dyn Display]) -> String {
    CATALOG.format(key, arguments)
}

/// The English text of `key`, whatever the language of the interface is: what the log and the step ids are made of.
pub(crate) fn tr_en(key: &str) -> String {
    CATALOG.text_in(TextLanguage::English, key)
}

/// A line for the screen and the log: the text of `key` in the language of the interface and in English.
pub(crate) fn tr_log(key: &str, arguments: &[&dyn Display]) -> LogText {
    LogText::from(CATALOG.dual(key, arguments))
}

/// A line that names a step first (`{1}`): the step's title on the screen, its log name in the log; `rest` follows as `{2}`, `{3}`…
/// and is the same in both.
pub(crate) fn tr_log_step(key: &str, step: &StepName, rest: &[&dyn Display]) -> LogText {
    let mut screen: Vec<&dyn Display> = vec![&step.title];
    screen.extend_from_slice(rest);
    let mut log: Vec<&dyn Display> = vec![&step.log];
    log.extend_from_slice(rest);
    LogText::dual(
        CATALOG.format(key, &screen),
        CATALOG.format_in(TextLanguage::English, key, &log),
    )
}
