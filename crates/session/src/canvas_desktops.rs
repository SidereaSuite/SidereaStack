//! Several desktops, each one a [`CanvasLayout`] (Swift: `CanvasDesktops.swift`).

use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;
use uuid::Uuid;

use crate::canvas_layout::{CanvasLayout, CanvasRect, CanvasWindow};

/// What happens to the windows of a desktop that is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowDisposal {
    /// The windows go to the desktop at this index (counted before the removal).
    Move(usize),
    /// The windows are closed: [`CanvasDesktops::remove`] returns their ids, the caller closes the documents.
    Discard,
}

/// Several desktops (workspaces), each one a [`CanvasLayout`], with one of them shown at a time. There is always at least one
/// desktop. Pure logic like the layout; the UI draws [`CanvasDesktops::active`] and routes its layout changes through
/// [`CanvasDesktops::update_active`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasDesktops {
    desktops: Vec<CanvasLayout>,
    active_index: usize,
    /// The name of each desktop, empty for one without a name; parallel to `desktops`.
    names: Vec<String>,
}

impl Default for CanvasDesktops {
    fn default() -> CanvasDesktops {
        CanvasDesktops {
            desktops: vec![CanvasLayout::new()],
            active_index: 0,
            names: vec![String::new()],
        }
    }
}

/// Whether a character ends a line (Foundation's `CharacterSet.newlines`).
fn is_newline(c: char) -> bool {
    matches!(c, '\u{A}'..='\u{D}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// Whether a character is a space or a tab (Foundation's `CharacterSet.whitespaces`).
fn is_blank(c: char) -> bool {
    c == '\t' || (c.is_whitespace() && !is_newline(c))
}

impl CanvasDesktops {
    /// The most desktops there can be (shortcuts ⌃⌥1–⌃⌥9).
    pub const MAXIMUM_COUNT: usize = 9;
    /// The longest name a desktop can have, in characters.
    pub const MAXIMUM_NAME_LENGTH: usize = 40;

    pub fn new() -> CanvasDesktops {
        CanvasDesktops::default()
    }

    /// Every desktop, in order.
    pub fn desktops(&self) -> &[CanvasLayout] {
        &self.desktops
    }

    pub fn active_index(&self) -> usize {
        self.active_index
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The desktop that is shown.
    pub fn active(&self) -> &CanvasLayout {
        &self.desktops[self.active_index]
    }

    pub fn can_add(&self) -> bool {
        self.desktops.len() < Self::MAXIMUM_COUNT
    }

    pub fn can_remove(&self) -> bool {
        self.desktops.len() > 1
    }

    /// The name to show for a desktop: its own, or "Desktop 2" for one without a name.
    pub fn title(&self, index: usize) -> String {
        match self.names.get(index) {
            Some(name) if !name.is_empty() => name.clone(),
            _ => format!("Desktop {}", index + 1),
        }
    }

    /// The name for menus and dialogs, where the number matters too: "2 · Stacking", or the title of a desktop without a name
    /// ("Desktop 2").
    pub fn label(&self, index: usize) -> String {
        match self.names.get(index) {
            Some(name) if !name.is_empty() => format!("{} · {}", index + 1, name),
            _ => self.title(index),
        }
    }

    /// How wide each desktop name may be drawn when the names of all desktops together have to fit in `budget`: an equal share for
    /// every desktop that has a name, but never more than `maximum` (what a single name gets). Without any name it is `maximum`.
    pub fn name_width(&self, budget: f64, maximum: f64) -> f64 {
        let named = self.names.iter().filter(|name| !name.is_empty()).count();
        if named == 0 {
            return maximum;
        }
        maximum.min(budget / named as f64)
    }

    /// Names a desktop. Line breaks become spaces, spaces at the ends are dropped and the name is cut to
    /// [`CanvasDesktops::MAXIMUM_NAME_LENGTH`] characters; a blank name removes the name. An index out of range is ignored.
    pub fn rename(&mut self, index: usize, name: &str) {
        if index >= self.names.len() {
            return;
        }
        let joined = name
            .split(is_newline)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let trimmed = joined.trim_matches(is_blank);
        let cut: String = trimmed
            .graphemes(true)
            .take(Self::MAXIMUM_NAME_LENGTH)
            .collect();
        self.names[index] = cut.trim_matches(is_blank).to_owned();
    }

    /// Changes the layout of the active desktop.
    pub fn update_active(&mut self, change: impl FnOnce(&mut CanvasLayout)) {
        change(&mut self.desktops[self.active_index]);
    }

    /// Changes the layout of one desktop; an index out of range is ignored.
    pub fn update(&mut self, index: usize, change: impl FnOnce(&mut CanvasLayout)) {
        if let Some(layout) = self.desktops.get_mut(index) {
            change(layout);
        }
    }

    /// Puts the listed windows into `ids` order (back to front) on whichever desktop each one is, see [`CanvasLayout::reorder`].
    pub fn reorder(&mut self, ids: &[Uuid]) {
        for layout in &mut self.desktops {
            layout.reorder(ids);
        }
    }

    /// Appends an empty desktop, and shows it unless `activating` is false. Returns its index, or `None` at the maximum.
    pub fn add(&mut self, activating: bool) -> Option<usize> {
        if !self.can_add() {
            return None;
        }
        self.desktops.push(CanvasLayout::new());
        self.names.push(String::new());
        if activating {
            self.active_index = self.desktops.len() - 1;
        }
        Some(self.desktops.len() - 1)
    }

    /// Shows another desktop; an index out of range is ignored.
    pub fn select(&mut self, index: usize) {
        if index < self.desktops.len() {
            self.active_index = index;
        }
    }

    /// The desktop holding a window.
    pub fn desktop_index(&self, id: Uuid) -> Option<usize> {
        self.desktops
            .iter()
            .position(|layout| layout.windows().iter().any(|window| window.id == id))
    }

    /// Every window of every desktop with the index of its desktop.
    pub fn all_windows(&self) -> Vec<(usize, CanvasWindow)> {
        self.desktops
            .iter()
            .enumerate()
            .flat_map(|(index, layout)| layout.windows().iter().map(move |window| (index, *window)))
            .collect()
    }

    /// Removes a desktop; the ones behind it move up, so numbers follow position. The last desktop cannot be removed. An empty
    /// desktop is simply removed. With [`WindowDisposal::Move`] the windows go to the target desktop (an index before the removal) as
    /// [`CanvasDesktops::move_window`] places them, and nothing happens if the target is the desktop itself or does not exist.
    /// Returns the ids of the windows the caller has to close, which is only the case for [`WindowDisposal::Discard`].
    ///
    /// The shown desktop stays the same one; if it is the removed one, the target of a move is shown, otherwise the left neighbour (or
    /// the first desktop).
    pub fn remove(
        &mut self,
        index: usize,
        disposal: WindowDisposal,
        canvas: CanvasRect,
    ) -> Vec<Uuid> {
        if !self.can_remove() || index >= self.desktops.len() {
            return Vec::new();
        }
        let removed: Vec<CanvasWindow> = self.desktops[index].windows().to_vec();
        let mut closed = Vec::new();
        let mut target = None;
        if !removed.is_empty() {
            match disposal {
                WindowDisposal::Discard => {
                    closed = removed.iter().map(|window| window.id).collect()
                }
                WindowDisposal::Move(destination) => {
                    if destination >= self.desktops.len() || destination == index {
                        return Vec::new();
                    }
                    for window in removed {
                        self.desktops[destination].place(window, canvas);
                    }
                    target = Some(if destination > index {
                        destination - 1
                    } else {
                        destination
                    });
                }
            }
        }
        self.desktops.remove(index);
        self.names.remove(index);
        if self.active_index == index {
            self.active_index = target.unwrap_or_else(|| index.saturating_sub(1));
        } else if self.active_index > index {
            self.active_index -= 1;
        }
        closed
    }

    /// Where the windows of a desktop that is about to be removed go unless the user picks another place: its left neighbour, or the
    /// second desktop when the first one is removed. `None` when there is no other desktop or the index is out of range.
    pub fn default_removal_target(&self, index: usize) -> Option<usize> {
        if !self.can_remove() || index >= self.desktops.len() {
            return None;
        }
        Some(if index == 0 { 1 } else { index - 1 })
    }

    /// Moves a window to another desktop: it keeps size, state and minimized flag, lands one cascade step after the windows already
    /// there, inside the canvas, and is active on that desktop. The shown desktop does not change. An unknown window, an index out
    /// of range or the desktop the window is on is ignored.
    pub fn move_window(&mut self, id: Uuid, index: usize, canvas: CanvasRect) {
        if index >= self.desktops.len() {
            return;
        }
        let Some(source) = self.desktop_index(id) else {
            return;
        };
        if source == index {
            return;
        }
        if let Some(window) = self.desktops[source].take(id) {
            self.desktops[index].place(window, canvas);
        }
    }

    /// Moves a window to a new desktop at the end, without switching to it. Returns false (and does nothing) for an unknown window
    /// or when there are already [`CanvasDesktops::MAXIMUM_COUNT`] desktops.
    pub fn move_window_to_new_desktop(&mut self, id: Uuid, canvas: CanvasRect) -> bool {
        if !self.can_add() || self.desktop_index(id).is_none() {
            return false;
        }
        let Some(index) = self.add(false) else {
            return false;
        };
        self.move_window(id, index, canvas);
        true
    }
}
