//! Why a stacking step could not produce a result at all (as opposed to skipping single frames). Swift: `StackingError`.
//! A message is looked up in the language of the interface (`Display`) or in English (`english_description`, for the log).

use std::fmt;

use stack_core::ImageError;
use stack_core::l10n::TextLanguage;
use stack_io::ImageFileError;

use crate::l10n::catalog;

#[derive(Debug, Clone, PartialEq)]
pub enum StackingError {
    /// Every frame was unreadable or incompatible with the first one.
    NoFrames,
    /// A frame does not match the size or channel count of the master frame that is applied to it.
    CalibrationFrameMismatch,
    /// A frame to debayer carries no Bayer pattern and none was chosen.
    NoBayerPattern,
    /// Too few stars of the frame could be matched with the reference's stars (`matched` is the best count found).
    AlignmentFailed { matched: usize },
    /// A frame to align differs in size or channel count from the reference frame.
    FrameSizeMismatch {
        width: usize,
        height: usize,
        channel_count: usize,
    },
    /// A step has to run again but the files it reads were deleted to save disk space. The run catches it once, deletes
    /// the saved steps and starts over; the user only sees it if that fails again.
    IntermediatesRemoved,
    /// The run was cancelled (Swift: `CancellationError`).
    Cancelled,
    /// The reference frame of a mosaic tile has no plate solution, so its place on the sky is unknown (SIDEREA-255). The text is
    /// the tile's title.
    MosaicTileNotSolved(String),
    /// A mosaic tile lies too far from the others to share one flat image.
    MosaicTooFarApart(String),
    /// The mosaic canvas is larger than a mosaic may be.
    MosaicTooLarge { width: i64, height: i64 },
    /// Stack variants were asked for in a mosaic run.
    VariantsInMosaic,
    /// A file could not be read or written.
    File(ImageFileError),
    /// An image operation refused its arguments.
    Image(ImageError),
    /// Anything else that went wrong in a step (a record that cannot be written, a thread that panicked).
    Other(String),
}

impl StackingError {
    /// The English text, the same the log writes.
    pub fn english_description(&self) -> String {
        self.description(TextLanguage::English)
    }

    pub fn is_cancelled(&self) -> bool {
        matches!(self, StackingError::Cancelled)
    }

    /// An error that ends the run instead of costing one frame: a cancellation, a full disk, intermediates that are gone.
    pub fn is_fatal_for_run(&self) -> bool {
        matches!(
            self,
            StackingError::Cancelled
                | StackingError::IntermediatesRemoved
                | StackingError::File(ImageFileError::OutOfSpace(_))
        )
    }
}

impl StackingError {
    /// The message in the language of the interface (`Localized`) or in English, for the run log.
    pub fn description(&self, language: TextLanguage) -> String {
        let tr = |key: &str, arguments: &[&dyn fmt::Display]| {
            catalog().format_in(language, key, arguments)
        };
        match self {
            StackingError::NoFrames => tr(
                "No usable frames to stack. Add frames, or put excluded frames back, in the Frames step.",
                &[],
            ),
            StackingError::CalibrationFrameMismatch => tr(
                "Size or channel count differs from the master frame. Use a master made with the same camera and settings, or decline it in the Masters block.",
                &[],
            ),
            StackingError::NoBayerPattern => tr(
                "The file header names no Bayer pattern and none was chosen. Choose the Bayer pattern in the settings of the Stack step.",
                &[],
            ),
            StackingError::AlignmentFailed { matched } => tr(
                "Not enough matching stars to align the frame (%lld found). Exclude this frame, or choose a reference frame with more stars.",
                &[matched],
            ),
            StackingError::FrameSizeMismatch {
                width,
                height,
                channel_count,
            } => tr(
                "Size or channel count differs from the reference frame (expected %lld\u{d7}%lld, %lld channels). Exclude frames of another size in the Frames step.",
                &[width, height, channel_count],
            ),
            StackingError::IntermediatesRemoved => tr(
                "A saved step result was deleted to save disk space and is needed again. Run the stack again.",
                &[],
            ),
            StackingError::Cancelled => "The run was cancelled.".to_string(),
            StackingError::MosaicTileNotSolved(tile) => tr(
                "%@: the reference frame has no plate solution, so its place on the sky is unknown. Analyze the frames and solve the reference frame first.",
                &[tile],
            ),
            StackingError::MosaicTooFarApart(tile) => tr(
                "%@ is too far from the other tiles to share one flat mosaic image.",
                &[tile],
            ),
            StackingError::MosaicTooLarge { width, height } => tr(
                "The mosaic would be %1$lld \u{d7} %2$lld px, more than a mosaic may have. Use fewer tiles or filters.",
                &[width, height],
            ),
            StackingError::VariantsInMosaic => tr(
                "Stack variants work on plain stacks, not on a mosaic. Switch the variants off or the mosaic mode.",
                &[],
            ),
            StackingError::File(error) => error.description(language),
            StackingError::Image(error) => error.to_string(),
            StackingError::Other(message) => message.clone(),
        }
    }
}

impl fmt::Display for StackingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description(TextLanguage::Localized))
    }
}

impl std::error::Error for StackingError {}

impl From<ImageFileError> for StackingError {
    fn from(error: ImageFileError) -> StackingError {
        StackingError::File(error)
    }
}

impl From<ImageError> for StackingError {
    fn from(error: ImageError) -> StackingError {
        StackingError::Image(error)
    }
}
