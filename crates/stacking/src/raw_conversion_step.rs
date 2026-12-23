//! Swift: `RawConversionStep`. Reads camera RAW frames as undeveloped sensor data (through the context's formats) and writes them as
//! FITS. Integration reads rows of FITS files and the master frame steps integrate the original files directly, so the rest of the
//! chain only ever sees FITS. Runs first, only when the session holds RAW files.

use std::path::PathBuf;

use crate::error::StackingError;
use crate::l10n::{tr, tr_en};
use crate::step::{StackingContext, StackingStep, StepLabel, StepVariant};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawConversionStep {
    /// The stack variant whose own frames this converts (SIDEREA-159): the ones only that variant reads, so converting the project's
    /// frames never depends on which variants are switched on. `None` for the project's conversion.
    pub variant: Option<StepVariant>,
}

impl StackingStep for RawConversionStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        StepLabel::id(
            "raw",
            None,
            None,
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        StepLabel::name(
            &tr("Read RAW Files"),
            None,
            None,
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name(
            &tr_en("Read RAW Files"),
            None,
            None,
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        context.process_frames(frames, self, |_, image| Ok(image))
    }
}
