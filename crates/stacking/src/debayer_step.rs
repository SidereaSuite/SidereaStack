//! Swift: `DebayerStep`. Turns calibrated Bayer frames into RGB frames. The pattern is the user's override or, without one, the
//! frame's own header (`ImageMetadata::bayer_pattern`, already relative to the buffer's top-left pixel). A frame with neither is
//! skipped.

use std::path::PathBuf;

use stack_core::BayerPattern;

use crate::error::StackingError;
use crate::l10n::{tr, tr_en};
use crate::step::{StackingContext, StackingStep, StepLabel, StepTile, StepVariant};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DebayerStep {
    /// Tells this run apart from the debayering of other lights (the filter); `None` when all lights run together.
    pub set: Option<String>,
    /// The stack variant whose lights these are (SIDEREA-159); `None` for the project's own.
    pub variant: Option<StepVariant>,
    /// The mosaic tile whose lights these are (SIDEREA-255); `None` for a plain stack.
    pub tile: Option<StepTile>,
    /// Takes precedence over the header of every frame.
    pub pattern_override: Option<BayerPattern>,
}

impl StackingStep for DebayerStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        StepLabel::id_tiled(
            "debayer",
            self.set.as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        StepLabel::name_tiled(
            &tr("Debayer"),
            self.set.as_deref().map(StepLabel::display_set).as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.title.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name_tiled(
            &tr_en("Debayer"),
            self.set.as_deref(),
            None,
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        context.process_frames(frames, self, |_, frame| {
            let pattern = self
                .pattern_override
                .or(frame.metadata.bayer_pattern)
                .ok_or(StackingError::NoBayerPattern)?;
            Ok(frame.debayered(pattern)?)
        })
    }
}
