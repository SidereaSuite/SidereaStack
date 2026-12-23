//! History, undo and live preview orchestration of Siderea Stack, without UI types (Swift: SidereaSession). Depends on
//! stack-core and stack-io.
//!
//! A [`Session`] holds the open image and everything derived from it: the history of applied modules with undo, redo and
//! jumping to an entry, the live preview and a JSON snapshot of all that for the UI ([`SessionSnapshot`]). Modules run on
//! threads of their own, never on the caller's.
//!
//! Step masks (SIDEREA-165, 244): [`Session::apply_masked`] runs a step through a [`stack_core::StepMask`], the history and the
//! edit project steps record the mask that really ran, and the live preview shows the masked result. The mask painted on the
//! open image (SIDEREA-167, `mask_painting.rs`) has strokes, fill, clear and an undo of its own; a geometry step carries it
//! along and undo and redo take it back with the image.
//!
//! The image windows (SIDEREA-248): [`CanvasLayout`] (frames, stacking order, window states, placement, tile and cascade),
//! [`CanvasDesktops`], dropping files ([`drop_items`]), the session file ([`CanvasSessionFile`], with a write callback per window
//! because the edit project packages are SIDEREA-250) and the restore order ([`restore_order`]). Comparing two images: the divider
//! ([`ComparisonSplit`], [`ComparisonLayout`], [`ZoomComparisonLayout`]) and the compare groups with the blink sequence
//! ([`CompareGroups`], [`BlinkSequence`]). All of it is plain data and arithmetic, so the UI only draws it.
//!
//! The files around the editing (SIDEREA-250): the edit project package of the Swift app ([`EditProjectFile`], with its painted masks
//! and the FITS copy of an image without a file), the rules of a project's workspace file ([`ProjectWorkspacePolicy`],
//! [`ProjectWorkspaceSource`]), the hand-over of an image to GraXpert ([`ExternalToolHandoff`]) and the highlights of the "What's new"
//! page ([`whats_new`]).
//!
//! Left out on purpose (their own tickets): the zoom preview and the channel tiles, parking older steps on disk. A region preview
//! ignores the step mask.

mod apply_blocker;
mod cancel;
mod canvas_desktops;
mod canvas_drop;
mod canvas_layout;
mod canvas_session_file;
mod compare_group;
mod comparison_split;
mod edit_project;
mod external_tool_handoff;
mod history;
pub mod l10n;
mod mask_painting;
mod project_workspace;
mod region_preview;
mod replay;
mod session;
mod session_restore_order;
mod snapshot;
pub mod whats_new;

pub use apply_blocker::ApplyBlocker;
pub use cancel::CancelToken;
pub use canvas_desktops::{CanvasDesktops, WindowDisposal};
pub use canvas_drop::{DropItem, EDIT_PROJECT_EXTENSION, SESSION_EXTENSION, drop_items};
pub use canvas_layout::{CanvasLayout, CanvasRect, CanvasWindow, WindowState};
pub use canvas_session_file::{
    CanvasSessionContents, CanvasSessionFile, CanvasSessionFileError, CanvasSessionPlacement,
    CanvasSessionWindow, ViewState,
};
pub use compare_group::{BlinkSequence, CompareGroup, CompareGroups, LinkedView};
pub use comparison_split::{ComparisonLayout, ComparisonSplit, ZoomComparisonLayout};
pub use edit_project::{EditProject, EditProjectFile, EditProjectFileError, EditSource};
pub use external_tool_handoff::{ExternalToolHandoff, FileSettleDetector, HandoffError};
pub use history::HistoryEntry;
pub use project_workspace::{
    ProjectWorkspaceAction, ProjectWorkspacePolicy, ProjectWorkspaceSource, SessionKind,
    is_plain_relative_path,
};
pub use region_preview::{PreviewRegion, RegionPreviewError, preview_region};
pub use replay::{AppliedStep, EXTERNAL_STEP_PREFIX, ImageLookup, ReplayFailure};
pub use session::{ApplyJob, ApplyOutcome, PreviewRequest, Session, SessionError, SessionOptions};
pub use session_restore_order::{
    ImageCandidate, ImageMatch, SessionRestoreNode, match_reference, restore_order,
};
pub use snapshot::{
    HistoryEntryInfo, PaintInfo, PreviewInfo, PreviewStatus, RunningInfo, RunningKind,
    SessionSnapshot,
};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks `mutex`; a thread that panicked while holding it does not make the session unusable.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
