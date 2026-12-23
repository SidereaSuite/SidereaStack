//! Swift: `ImageFileError`. Why a file could not be read or written. The details are [`DualText`]s: the error is made where the failure
//! happens and described later, on the screen in the language of the interface and in the run log in English.

use std::fmt;
use std::io;
use std::path::Path;

use stack_core::ImageError;
use stack_core::l10n::{DualText, TextLanguage};

use crate::l10n::trf_in;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageFileError {
    /// A format or a variant of one that is not read (`FITS with BITPIX=12`, an unknown extension).
    UnsupportedFormat(DualText),
    /// A file of a format Siderea opens that uses something it does not read (a compressed XISF, say). `remedy` is what the
    /// user can do about it: the generic advice of `UnsupportedFormat` ("open a FITS file") would send the user in a circle.
    UnsupportedFeature { detail: DualText, remedy: DualText },
    /// The file is not what it says it is: truncated, a header without END, a size that does not fit the data.
    CorruptFile(DualText),
    /// The file could not be opened or read; `reason` is what the system said.
    ReadFailed { file: String, reason: String },
    /// The file could not be written; `reason` is what the system said, `None` when there was no error to ask.
    WriteFailed {
        file: String,
        reason: Option<String>,
    },
    /// The disk has no room left for the file (named by its file name). Not a problem of this file: whatever else is
    /// written to the same disk fails the same way.
    OutOfSpace(String),
    /// The image arguments of an operation were refused (a factor of 0, say).
    Image(ImageError),
}

impl ImageFileError {
    /// A detail that is a catalog text is made with `tr_dual`; one that is none (a file name, an extension) is a plain `&str` or `String`.
    pub fn corrupt(detail: impl Into<DualText>) -> ImageFileError {
        ImageFileError::CorruptFile(detail.into())
    }

    pub fn unsupported(detail: impl Into<DualText>) -> ImageFileError {
        ImageFileError::UnsupportedFormat(detail.into())
    }

    pub fn unsupported_feature(
        detail: impl Into<DualText>,
        remedy: impl Into<DualText>,
    ) -> ImageFileError {
        ImageFileError::UnsupportedFeature {
            detail: detail.into(),
            remedy: remedy.into(),
        }
    }

    /// The error for a file that could not be read because `error` happened.
    pub fn reading(path: &Path, error: &io::Error) -> ImageFileError {
        ImageFileError::ReadFailed {
            file: file_name(path),
            reason: error.to_string(),
        }
    }

    /// The error for a file that could not be written because `error` happened: a full disk is told apart from every
    /// other failure, and the others carry the reason the system gave.
    pub fn writing(path: &Path, error: &io::Error) -> ImageFileError {
        if matches!(
            error.kind(),
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
        ) {
            ImageFileError::OutOfSpace(file_name(path))
        } else {
            ImageFileError::WriteFailed {
                file: file_name(path),
                reason: Some(error.to_string()),
            }
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl From<ImageError> for ImageFileError {
    fn from(error: ImageError) -> ImageFileError {
        ImageFileError::Image(error)
    }
}

impl ImageFileError {
    /// What the error says in `language`: the language of the interface for the screen, English for a log (Swift: `description(in:)`).
    pub fn description(&self, language: TextLanguage) -> String {
        match self {
            ImageFileError::UnsupportedFormat(detail) => trf_in(
                language,
                "Unsupported file format: %@. Open a FITS, XISF, TIFF, PNG, JPEG or camera RAW file, or convert this one to FITS or TIFF.",
                &[&detail.text(language)],
            ),
            ImageFileError::UnsupportedFeature { detail, remedy } => trf_in(
                language,
                "This file cannot be opened: %@. %@",
                &[&detail.text(language), &remedy.text(language)],
            ),
            ImageFileError::CorruptFile(detail) => trf_in(
                language,
                "The file could not be read: %@. Check that the file is complete and not damaged; if it came from a card or drive, copy it again.",
                &[&detail.text(language)],
            ),
            ImageFileError::ReadFailed { file, reason } => trf_in(
                language,
                "The file %@ could not be opened: %@.",
                &[file, reason],
            ),
            ImageFileError::WriteFailed { file, reason: None } => trf_in(
                language,
                "The file could not be written: %@. Check that the folder exists and you may write to it, or choose another folder.",
                &[file],
            ),
            ImageFileError::WriteFailed {
                file,
                reason: Some(reason),
            } => trf_in(
                language,
                "The file could not be written: %@ (%@). Check that the folder exists and you may write to it, or choose another folder.",
                &[file, reason],
            ),
            ImageFileError::OutOfSpace(file) => trf_in(
                language,
                "No space left on the device while writing %@. Free up space or move the project folder to another drive.",
                &[file],
            ),
            ImageFileError::Image(error) => error.to_string(),
        }
    }

    /// The English text, which a run log holds whatever the language of the interface is (Swift: `englishDescription`).
    pub fn english_description(&self) -> String {
        self.description(TextLanguage::English)
    }
}

impl fmt::Display for ImageFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description(TextLanguage::Localized))
    }
}

impl std::error::Error for ImageFileError {}
