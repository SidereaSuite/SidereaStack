//! Swift: `HistoryEntry`.

use std::sync::Arc;

use stack_core::{ImageAnalysis, ImageBuffer, PaintedMask, ParameterValues, StepMask};
use uuid::Uuid;

/// One applied module: what ran with which values, and the image it produced.
///
/// The image is shared (`Arc`), so undo and redo move no pixels. Swift parks all but the newest result on disk to save
/// memory (`ImageSpool`); that is left out here (the memory of a long history is a follow-up).
#[derive(Debug, Clone)]
pub struct HistoryEntry {
    /// Unique within the session; the entry that produced the current image is also the token of that image.
    pub id: u64,
    pub module_id: String,
    pub module_name: String,
    /// The values the module ran with, without the pixels of image parameters.
    pub parameters: ParameterValues,
    /// The image this step produced.
    pub result: Arc<ImageBuffer>,
    /// Statistics and histogram of `result`, computed once when the step ran.
    pub analysis: Arc<ImageAnalysis>,
    /// What the module said about how it ran (`ProcessingModule::apply_noting`); `None` for most steps.
    pub note: Option<String>,
    /// The mask the step ran through, `StepMask::none()` for a step without one. Only a mask that really shaped the result is
    /// recorded: a module that takes none, or a result of another size, leaves none here. A painted kind holds the layer as
    /// it was when the step ran.
    pub mask: StepMask,
    /// The paste this step belongs to (SIDEREA-223); undo, redo and jumping treat the entries of one group as one step.
    pub group: Option<Uuid>,
    /// Set by a geometry step: the painted mask before it and the one it carried along.
    pub(crate) painted_mask_change: Option<PaintedMaskChange>,
}

/// What a geometry step did to the painted mask of the image, so undo and redo can put the mask back with the image. `None`
/// is "no mask": a step on an image without one records that, so undoing it never leaves a mask that was painted afterwards
/// at the size of the changed image.
#[derive(Debug, Clone)]
pub(crate) struct PaintedMaskChange {
    pub(crate) before: Option<PaintedMask>,
    pub(crate) after: Option<PaintedMask>,
}

impl HistoryEntry {
    pub fn width(&self) -> usize {
        self.result.width()
    }

    pub fn height(&self) -> usize {
        self.result.height()
    }
}
