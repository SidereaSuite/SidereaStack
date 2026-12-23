//! Swift: `MaskPainting.swift`. Painting the mask of the open image (SIDEREA-167): the strokes, fill, clear and their undo, all
//! in the session so a front end only supplies points. The raster work is `PaintStroke`; this is the state around it.
//!
//! **Undo.** The painted mask has an undo of its own ([`PaintHistory`]): one stroke, fill or clear is one entry. It is
//! separate from the image's history because a stroke is not a processing step and must not push the image's steps out of the
//! history strip; the front end decides which one a command reaches (while it is in paint mode, the strokes; otherwise the
//! image history). A geometry step ends it: the mask changes size, so its earlier edits no longer fit.

use stack_core::{
    MaskRegion, PaintBrush, PaintEdit, PaintEditKind, PaintHistory, PaintMode, PaintStroke,
    PaintedMask,
};

use crate::session::Session;
use crate::snapshot::PaintInfo;

/// The painted mask of the open image with its undo and the stroke in progress.
#[derive(Debug, Default)]
pub(crate) struct PaintedState {
    mask: Option<PaintedMask>,
    history: PaintHistory,
    /// The stroke in progress; it holds the mask until it ends, so a stroke never copies the mask more than once.
    stroke: Option<PaintStroke>,
    /// True when the mask was changed since it was opened or restored.
    edited: bool,
}

impl PaintedState {
    /// The layer to attach to a painted step, the stroke in progress included.
    pub(crate) fn layer(&self) -> Option<PaintedMask> {
        self.stroke
            .as_ref()
            .map(|stroke| stroke.mask().clone())
            .or_else(|| self.mask.clone())
    }

    /// The mask without the stroke in progress: what a geometry step carries along.
    pub(crate) fn committed(&self) -> Option<PaintedMask> {
        self.mask.clone()
    }

    /// The painted mask for painting: created blank when there is none, resampled when it no longer has the image's size.
    fn prepare(&mut self, (width, height): (usize, usize)) -> PaintedMask {
        let blank = || PaintedMask::new(width, height, 0.0).expect("an open image has pixels");
        let prepared = match self.mask.take() {
            None => blank(),
            Some(existing) if existing.width() == width && existing.height() == height => existing,
            Some(existing) => {
                self.history.remove_all();
                existing
                    .resampled(width, height)
                    .unwrap_or_else(|_| blank())
            }
        };
        self.mask = Some(prepared.clone());
        prepared
    }

    fn end_stroke(&mut self) -> bool {
        let Some(finished) = self.stroke.take() else {
            return false;
        };
        let Some(rect) = finished.dirty() else {
            return true;
        };
        let Some(edit) = PaintEdit::new(
            PaintEditKind::Stroke(finished.brush().mode()),
            &rect,
            finished.before(),
            finished.mask(),
        ) else {
            return true;
        };
        self.mask = Some(finished.mask().clone());
        self.history.record(edit);
        self.edited = true;
        true
    }

    fn replace(&mut self, size: (usize, usize), value: f32, kind: PaintEditKind) {
        self.end_stroke();
        let before = self.prepare(size);
        let after = before.filled(value);
        let whole = MaskRegion::new(0, 0, before.width() as i64, before.height() as i64);
        let Some(edit) = PaintEdit::new(kind, &whole, &before, &after) else {
            return;
        };
        self.mask = Some(after);
        self.history.record(edit);
        self.edited = true;
    }

    /// A geometry step changed the image's size (or undo and redo took it back): the mask is replaced by the carried one,
    /// `None` for none, and its undo ends.
    pub(crate) fn carry(&mut self, mask: Option<PaintedMask>) {
        self.stroke = None;
        self.mask = mask;
        self.history.remove_all();
        self.edited = true;
    }

    /// Safety net after undo and redo: a mask that is not the size of the image is dropped, never stretched over it. It
    /// happens when the history before a geometry step is unknown (a reopened edit project restores the mask after the replay).
    pub(crate) fn discard_mismatched(&mut self, size: Option<(usize, usize)>) {
        let (Some(mask), Some((width, height))) = (&self.mask, size) else {
            return;
        };
        if mask.width() != width || mask.height() != height {
            self.carry(None);
        }
    }

    pub(crate) fn is_edited(&self) -> bool {
        self.edited
    }

    pub(crate) fn mark_saved(&mut self) {
        self.edited = false;
    }

    /// A new or closed image has no mask.
    pub(crate) fn reset(&mut self) {
        *self = PaintedState::default();
    }

    pub(crate) fn info(&self) -> PaintInfo {
        PaintInfo {
            has_mask: self.mask.is_some(),
            revision: self.layer().map(|layer| layer.revision()),
            is_stroking: self.stroke.is_some(),
            can_undo: self.history.can_undo() && self.mask.is_some(),
            can_redo: self.history.can_redo() && self.mask.is_some(),
            undo_kind: self.history.undo_kind().map(kind_name),
            redo_kind: self.history.redo_kind().map(kind_name),
            edited: self.edited,
        }
    }
}

fn kind_name(kind: PaintEditKind) -> &'static str {
    match kind {
        PaintEditKind::Stroke(PaintMode::Paint) => "paint",
        PaintEditKind::Stroke(PaintMode::Erase) => "erase",
        PaintEditKind::Fill => "fill",
        PaintEditKind::Clear => "clear",
    }
}

impl Session {
    /// The painted mask for painting: created blank when there is none, resampled when it no longer has the image's size.
    /// `None` without an image.
    pub fn prepare_painted_mask(&self) -> Option<PaintedMask> {
        self.inner.change(|state| {
            let size = state.current_size();
            let prepared = size.map(|size| state.painted.prepare(size));
            let changed = prepared.is_some();
            (prepared, changed)
        })
    }

    /// The painted mask as it was when the last stroke, fill, clear, undo or redo ended; `None` until something was painted.
    pub fn painted_mask(&self) -> Option<PaintedMask> {
        crate::lock(&self.inner.state).painted.committed()
    }

    /// The mask as it looks now, with the stroke in progress.
    pub fn current_painted_mask(&self) -> Option<PaintedMask> {
        crate::lock(&self.inner.state).painted.layer()
    }

    /// True between [`Session::begin_stroke`] and [`Session::end_stroke`].
    pub fn is_stroking(&self) -> bool {
        crate::lock(&self.inner.state).painted.stroke.is_some()
    }

    /// Starts a stroke at the image position (`x`, `y`) in pixels (see [`PaintStroke`]); a stroke still open is ended first.
    pub fn begin_stroke(&self, brush: PaintBrush, x: f64, y: f64) {
        self.inner.change(|state| {
            state.painted.end_stroke();
            let Some(size) = state.current_size() else {
                return ((), true);
            };
            let mask = state.painted.prepare(size);
            let mut stroke = PaintStroke::new(brush, &mask);
            stroke.add(x, y);
            state.painted.stroke = Some(stroke);
            ((), true)
        });
    }

    /// Continues the stroke with a line to (`x`, `y`).
    pub fn extend_stroke(&self, x: f64, y: f64) {
        self.inner
            .change(|state| match state.painted.stroke.as_mut() {
                Some(stroke) => {
                    stroke.add(x, y);
                    ((), true)
                }
                None => ((), false),
            });
    }

    /// Ends the stroke: the mask becomes the stroke's result and the stroke one undo entry. A stroke that changed nothing
    /// leaves no entry.
    pub fn end_stroke(&self) {
        self.inner.change(|state| ((), state.painted.end_stroke()));
    }

    /// Paints the whole mask; one undo entry, none when nothing changes.
    pub fn fill_painted_mask(&self) {
        self.replace_painted_mask(1.0, PaintEditKind::Fill);
    }

    /// Empties the mask; one undo entry, none when nothing changes.
    pub fn clear_painted_mask(&self) {
        self.replace_painted_mask(0.0, PaintEditKind::Clear);
    }

    fn replace_painted_mask(&self, value: f32, kind: PaintEditKind) {
        self.inner.change(|state| {
            let Some(size) = state.current_size() else {
                return ((), state.painted.end_stroke());
            };
            state.painted.replace(size, value, kind);
            ((), true)
        });
    }

    pub fn can_undo_paint(&self) -> bool {
        self.snapshot().paint.can_undo
    }

    pub fn can_redo_paint(&self) -> bool {
        self.snapshot().paint.can_redo
    }

    /// What [`Session::undo_paint`] would take back, for the menu text.
    pub fn undo_paint_kind(&self) -> Option<PaintEditKind> {
        crate::lock(&self.inner.state).painted.history.undo_kind()
    }

    pub fn redo_paint_kind(&self) -> Option<PaintEditKind> {
        crate::lock(&self.inner.state).painted.history.redo_kind()
    }

    /// Takes the newest stroke, fill or clear back. False when there is nothing to take back.
    pub fn undo_paint(&self) -> bool {
        self.inner.change(|state| {
            let ended = state.painted.end_stroke();
            let painted = &mut state.painted;
            let done = match painted.mask.as_mut() {
                Some(mask) => painted.history.undo(mask),
                None => false,
            };
            if done {
                painted.edited = true;
            }
            (done, done || ended)
        })
    }

    /// Puts back the stroke, fill or clear the last [`Session::undo_paint`] took back. False when there is nothing to redo.
    pub fn redo_paint(&self) -> bool {
        self.inner.change(|state| {
            let ended = state.painted.end_stroke();
            let painted = &mut state.painted;
            let done = match painted.mask.as_mut() {
                Some(mask) => painted.history.redo(mask),
                None => false,
            };
            if done {
                painted.edited = true;
            }
            (done, done || ended)
        })
    }

    /// Puts the mask a project stored back (`None` for none), as the opened state: no undo, nothing unsaved.
    pub fn restore_painted_mask(&self, mask: Option<PaintedMask>) {
        self.inner.change(|state| {
            state.painted.stroke = None;
            state.painted.mask = mask;
            state.painted.history.remove_all();
            state.painted.edited = false;
            ((), true)
        });
    }
}
