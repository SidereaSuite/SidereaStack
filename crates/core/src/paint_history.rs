//! Swift: `PaintHistory` and `PaintEdit`, undo and redo of a painted mask.

use crate::paint_brush::PaintMode;
use crate::painted_mask::{MaskRegion, PaintedMask};

/// What an edit of the painted mask was, for the text of the undo menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintEditKind {
    Stroke(PaintMode),
    Fill,
    Clear,
}

/// One undoable change of a painted mask: the pixels it touched, before and after.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintEdit {
    kind: PaintEditKind,
    rect: MaskRegion,
    before: Vec<f32>,
    after: Vec<f32>,
}

impl PaintEdit {
    /// The edit that turned `before` into `after` inside `rect`; `None` when `rect` holds no change (or lies outside the
    /// mask, or the masks differ in size).
    pub fn new(
        kind: PaintEditKind,
        rect: &MaskRegion,
        before: &PaintedMask,
        after: &PaintedMask,
    ) -> Option<PaintEdit> {
        let clipped = before.clip(rect);
        if clipped.area() <= 0
            || before.width() != after.width()
            || before.height() != after.height()
        {
            return None;
        }
        let before_values = before.region(&clipped);
        let after_values = after.region(&clipped);
        if before_values == after_values {
            return None;
        }
        Some(PaintEdit {
            kind,
            rect: clipped,
            before: before_values,
            after: after_values,
        })
    }

    pub fn kind(&self) -> PaintEditKind {
        self.kind
    }

    pub fn rect(&self) -> MaskRegion {
        self.rect
    }

    pub fn byte_count(&self) -> usize {
        (self.before.len() + self.after.len()) * std::mem::size_of::<f32>()
    }
}

/// Undo and redo for the edits of one painted mask, separate from the image's history (a stroke is not a step). It keeps
/// only the pixels each edit touched, and drops the oldest edits once they hold more than `byte_budget`; the newest is
/// always kept. A new edit ends the branch the undone edits belonged to, like a new step in the image history.
#[derive(Debug, Clone, PartialEq)]
pub struct PaintHistory {
    done: Vec<PaintEdit>,
    undone: Vec<PaintEdit>,
    byte_budget: usize,
}

impl PaintHistory {
    pub const DEFAULT_BYTE_BUDGET: usize = 512 * 1024 * 1024;

    pub fn new() -> PaintHistory {
        PaintHistory::with_byte_budget(Self::DEFAULT_BYTE_BUDGET)
    }

    pub fn with_byte_budget(byte_budget: usize) -> PaintHistory {
        PaintHistory {
            done: Vec::new(),
            undone: Vec::new(),
            byte_budget,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// What `undo` would take back.
    pub fn undo_kind(&self) -> Option<PaintEditKind> {
        self.done.last().map(PaintEdit::kind)
    }

    pub fn redo_kind(&self) -> Option<PaintEditKind> {
        self.undone.last().map(PaintEdit::kind)
    }

    pub fn record(&mut self, edit: PaintEdit) {
        self.done.push(edit);
        self.undone.clear();
        let mut total: usize = self.done.iter().map(PaintEdit::byte_count).sum();
        while self.done.len() > 1 && total > self.byte_budget {
            total -= self.done.remove(0).byte_count();
        }
    }

    /// Takes the newest edit back from `mask`. False when there is none, or when it does not fit the mask (which then is
    /// left alone).
    pub fn undo(&mut self, mask: &mut PaintedMask) -> bool {
        let Some(edit) = self.done.last() else {
            return false;
        };
        if !mask.set_region(&edit.rect, &edit.before) {
            return false;
        }
        if let Some(edit) = self.done.pop() {
            self.undone.push(edit);
        }
        true
    }

    pub fn redo(&mut self, mask: &mut PaintedMask) -> bool {
        let Some(edit) = self.undone.last() else {
            return false;
        };
        if !mask.set_region(&edit.rect, &edit.after) {
            return false;
        }
        if let Some(edit) = self.undone.pop() {
            self.done.push(edit);
        }
        true
    }

    /// Forgets every edit, e.g. when the mask changed size under a geometry step.
    pub fn remove_all(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}

impl Default for PaintHistory {
    fn default() -> PaintHistory {
        PaintHistory::new()
    }
}
