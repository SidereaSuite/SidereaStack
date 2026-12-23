//! The state of a session as the UI reads it: history, active entry, running job and preview, without a pixel. The images
//! themselves are fetched by the accessors of [`crate::Session`]; `revision` and `preview.revision` tell when to fetch again.

use serde::Serialize;
use stack_core::{ParameterValues, StepMask};

use crate::apply_blocker::ApplyBlocker;
use crate::region_preview::PreviewRegion;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntryInfo {
    pub id: u64,
    pub module_id: String,
    pub module_name: String,
    pub parameters: ParameterValues,
    pub note: Option<String>,
    /// The mask the step ran through (`kind` none for a step without one).
    pub mask: StepMask,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunningKind {
    Apply,
    Replay,
}

/// The job that blocks the next Apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningInfo {
    pub kind: RunningKind,
    pub module_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewStatus {
    /// No live preview.
    Idle,
    /// Waiting for the debounce or computing; the last good picture (if any) stays.
    Running,
    /// The newest request delivered its picture.
    Ready,
    /// The module refused the values; the text is in `error`, the last good picture stays.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInfo {
    pub module_id: Option<String>,
    pub status: PreviewStatus,
    pub error: Option<String>,
    /// A pixel length had to be raised to its minimum for the shrunk copy, so the preview shows more of the effect than the
    /// full-size result will.
    pub is_approximate: bool,
    /// Where the full-resolution region picture lies; `None` for a preview of the whole (shrunk) image.
    pub region: Option<PreviewRegion>,
    /// Whether there is a processed picture to fetch.
    pub has_picture: bool,
    /// Counts the delivered pictures: fetch the picture again when it changes.
    pub revision: u64,
}

/// The painted mask of the open image and its undo, without a pixel (fetch the mask with
/// [`crate::Session::current_painted_mask`] when `revision` changes).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaintInfo {
    pub has_mask: bool,
    /// Identifies the painted mask with the stroke in progress; changes with every stroke point, fill, clear, undo and redo.
    pub revision: Option<u64>,
    pub is_stroking: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// What undo and redo would take back: `paint`, `erase`, `fill` or `clear`.
    pub undo_kind: Option<&'static str>,
    pub redo_kind: Option<&'static str>,
    /// The mask was changed since it was opened or restored (a stroke, fill, clear, undo or redo of those, a geometry step).
    pub edited: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    /// Counts the changes of the session; a newer snapshot has a larger one, so a late listener call can be ignored.
    pub revision: u64,
    pub has_image: bool,
    /// Identifies the current image; changes with apply, undo, redo and a new image.
    pub image_token: Option<u64>,
    pub width: Option<usize>,
    pub height: Option<usize>,
    pub history: Vec<HistoryEntryInfo>,
    /// How many history entries are applied: 0 is the original, `history.len()` the newest. Entries behind it can be redone.
    pub active: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub apply_blocker: Option<ApplyBlocker>,
    pub running: Option<RunningInfo>,
    /// Why the last Apply failed; cleared by the next one.
    pub last_error: Option<String>,
    /// The before/after toggle: the preview shows the image as it is instead of the processed one.
    pub shows_before: bool,
    pub preview: PreviewInfo,
    pub paint: PaintInfo,
}
