//! Swift: `ApplyBlocker`.

use std::fmt;

use crate::l10n::tr;

use serde::Serialize;

/// Why a module's Apply button is disabled (SIDEREA-131). `None` from [`ApplyBlocker::reason`] means Apply works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ApplyBlocker {
    /// No image is open to apply the module to.
    NoImage,
    /// Another operation (apply, replay) is still running.
    Busy,
}

impl ApplyBlocker {
    pub fn reason(has_image: bool, is_processing: bool) -> Option<ApplyBlocker> {
        if !has_image {
            return Some(ApplyBlocker::NoImage);
        }
        is_processing.then_some(ApplyBlocker::Busy)
    }

    /// The sentence for the user (the English text is the key of its translation).
    pub fn message(self) -> String {
        match self {
            ApplyBlocker::NoImage => {
                tr("Open an image first: a module works on the image in front.")
            }
            ApplyBlocker::Busy => tr("Wait until the running operation has finished."),
        }
    }
}

impl fmt::Display for ApplyBlocker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for ApplyBlocker {}
