//! Swift: `LogText`. A line of the stacking run: the text in the language of the interface for the screen, and the same in English
//! for the run log, which is always English like WBPP's. `tr_log` in `l10n.rs` makes one from a catalog key; a text that is no
//! catalog string (a file name, an English constant) is the same in both.

use std::fmt;

use stack_core::l10n::DualText;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogText(DualText);

impl LogText {
    /// A text that does not depend on the language.
    pub fn new(text: impl Into<String>) -> LogText {
        LogText(DualText::plain(text))
    }

    /// The same text in the two languages.
    pub fn dual(localized: impl Into<String>, english: impl Into<String>) -> LogText {
        LogText(DualText::new(localized, english))
    }

    /// What an error says: an error of this workspace says it in English too, a system error has only one text.
    pub fn from_error(error: &impl ErrorText) -> LogText {
        LogText::dual(error.localized_text(), error.english_text())
    }

    /// The text for the screen, in the language of the interface.
    pub fn localized(&self) -> &str {
        &self.0.localized
    }

    /// The text for the log.
    pub fn english(&self) -> &str {
        &self.0.english
    }
}

/// An error that can tell its message in the language of the interface and in English (Swift: `EnglishDescribedError`).
pub trait ErrorText {
    fn localized_text(&self) -> String;
    fn english_text(&self) -> String;
}

impl ErrorText for crate::error::StackingError {
    fn localized_text(&self) -> String {
        self.to_string()
    }

    fn english_text(&self) -> String {
        self.english_description()
    }
}

impl ErrorText for stack_io::ImageFileError {
    fn localized_text(&self) -> String {
        self.to_string()
    }

    fn english_text(&self) -> String {
        self.english_description()
    }
}

impl From<DualText> for LogText {
    fn from(text: DualText) -> LogText {
        LogText(text)
    }
}

impl From<&str> for LogText {
    fn from(text: &str) -> LogText {
        LogText::new(text)
    }
}

impl From<String> for LogText {
    fn from(text: String) -> LogText {
        LogText::new(text)
    }
}

/// The screen shows the language of the interface.
impl fmt::Display for LogText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.localized)
    }
}
