//! Comparing the results of the stack variants (Swift: `CompareGroup.swift`, SIDEREA-159). The windows that show them are a compare
//! group: they share zoom, the visible part and the display stretch, and one window can blink through the images of the group. Pure
//! logic over window ids, so every front end follows the same rules and the views only draw what these return.

use std::collections::HashMap;

use stack_core::DisplayStretch;
use uuid::Uuid;

use crate::canvas_session_file::ViewState;

/// What the windows of a compare group share: how the image is zoomed and which part is visible, and the display stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedView {
    pub view: ViewState,
    /// The stretch of the shown image; `None` shows it with its own automatic stretch.
    pub stretch: Option<DisplayStretch>,
}

impl LinkedView {
    pub fn new(view: ViewState) -> LinkedView {
        LinkedView {
            view,
            stretch: None,
        }
    }
}

/// Image windows that are compared with each other. While linked, changing the view of one window gives the others the same zoom,
/// the same relative middle (so images of one size show the same pixels) and the same display stretch. A window is in one group at
/// most ([`CompareGroups`]).
#[derive(Debug, Clone, PartialEq)]
pub struct CompareGroup {
    windows: Vec<Uuid>,
    is_linked: bool,
    shared: Option<LinkedView>,
}

impl CompareGroup {
    /// A group of these windows; `None` for fewer than two different ones. A window named twice counts once.
    pub fn new(windows: &[Uuid]) -> Option<CompareGroup> {
        let mut unique: Vec<Uuid> = Vec::new();
        for id in windows {
            if !unique.contains(id) {
                unique.push(*id);
            }
        }
        (unique.len() >= 2).then_some(CompareGroup {
            windows: unique,
            is_linked: true,
            shared: None,
        })
    }

    /// The windows in the order of the comparison (the project's result first), at least two.
    pub fn windows(&self) -> &[Uuid] {
        &self.windows
    }

    /// Whether the windows follow each other; off after the user unlinked them.
    pub fn is_linked(&self) -> bool {
        self.is_linked
    }

    /// The view the group last agreed on; `None` until a window sets one.
    pub fn shared(&self) -> Option<&LinkedView> {
        self.shared.as_ref()
    }

    pub fn contains(&self, id: Uuid) -> bool {
        self.windows.contains(&id)
    }

    /// One window changed its view (zoom, scroll, stretch). Returns the views the other windows take now, by window; empty while the
    /// group is not linked, for a window that is not in it, and for windows that already show it (`current`).
    pub fn set(
        &mut self,
        view: &LinkedView,
        from: Uuid,
        current: &HashMap<Uuid, LinkedView>,
    ) -> HashMap<Uuid, LinkedView> {
        if !self.contains(from) || !self.is_linked {
            return HashMap::new();
        }
        self.shared = Some(view.clone());
        self.windows
            .iter()
            .filter(|id| **id != from && current.get(id) != Some(view))
            .map(|id| (*id, view.clone()))
            .collect()
    }

    /// Stops the windows following each other.
    pub fn unlink(&mut self) {
        self.is_linked = false;
    }

    /// Links them again, all taking the view of `id` (the window the user clicked the button in). Returns what the others take.
    pub fn link(
        &mut self,
        taking_view_of: Uuid,
        view: &LinkedView,
        current: &HashMap<Uuid, LinkedView>,
    ) -> HashMap<Uuid, LinkedView> {
        if !self.contains(taking_view_of) {
            return HashMap::new();
        }
        self.is_linked = true;
        self.set(view, taking_view_of, current)
    }

    /// Takes a window out of the group (it was closed, or moved on to another image). `None` when fewer than two windows are left: the
    /// group is over.
    pub fn removing(&self, id: Uuid) -> Option<CompareGroup> {
        let mut rest = self.clone();
        rest.windows.retain(|window| *window != id);
        (rest.windows.len() >= 2).then_some(rest)
    }
}

/// The compare groups of a desktop's windows: forming one takes its windows out of any group they were in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompareGroups {
    groups: Vec<CompareGroup>,
}

impl CompareGroups {
    pub fn new() -> CompareGroups {
        CompareGroups::default()
    }

    pub fn groups(&self) -> &[CompareGroup] {
        &self.groups
    }

    pub fn group_containing(&self, id: Uuid) -> Option<&CompareGroup> {
        self.groups.iter().find(|group| group.contains(id))
    }

    /// Makes a group of these windows, in this order; a window that was in another group leaves it, and a group left with one window
    /// is dissolved. Returns the new group; `None` (and nothing changed) for fewer than two different windows.
    pub fn form(&mut self, windows: &[Uuid]) -> Option<CompareGroup> {
        let group = CompareGroup::new(windows)?;
        for id in group.windows() {
            self.remove(*id);
        }
        self.groups.push(group.clone());
        Some(group)
    }

    /// A window was closed or left the comparison.
    pub fn remove(&mut self, id: Uuid) {
        self.groups = self
            .groups
            .iter()
            .filter_map(|group| {
                if group.contains(id) {
                    group.removing(id)
                } else {
                    Some(group.clone())
                }
            })
            .collect();
    }

    /// One window changed its view: what the others of its group take, empty when it is in none.
    pub fn set(
        &mut self,
        view: &LinkedView,
        from: Uuid,
        current: &HashMap<Uuid, LinkedView>,
    ) -> HashMap<Uuid, LinkedView> {
        match self.groups.iter_mut().find(|group| group.contains(from)) {
            Some(group) => group.set(view, from, current),
            None => HashMap::new(),
        }
    }

    /// Stops the windows of the group of `id` following each other.
    pub fn unlink(&mut self, id: Uuid) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.contains(id)) {
            group.unlink();
        }
    }

    /// Links the windows of the group of `id` again, all taking the view of `id`. Returns what the others take.
    pub fn link(
        &mut self,
        id: Uuid,
        view: &LinkedView,
        current: &HashMap<Uuid, LinkedView>,
    ) -> HashMap<Uuid, LinkedView> {
        match self.groups.iter_mut().find(|group| group.contains(id)) {
            Some(group) => group.link(id, view, current),
            None => HashMap::new(),
        }
    }

    // MARK: What a front end asks

    /// The windows of the results of one run that are compared with each other: the results of one filter, in the order given (the
    /// project's first), for every filter that has at least two. A filter with one result (no variant changed it) is compared with
    /// nothing.
    pub fn comparisons(results: &[(Option<String>, Uuid)]) -> Vec<Vec<Uuid>> {
        let mut by_filter: Vec<(&Option<String>, Vec<Uuid>)> = Vec::new();
        for (filter, window) in results {
            match by_filter.iter_mut().find(|(known, _)| *known == filter) {
                Some((_, windows)) => windows.push(*window),
                None => by_filter.push((filter, vec![*window])),
            }
        }
        by_filter
            .into_iter()
            .map(|(_, windows)| windows)
            .filter(|windows| windows.len() >= 2)
            .collect()
    }

    /// Makes a group of these windows with `lead`, the view of the first one, as what they share from the start: its zoom and the
    /// display stretch of its image, which every window of the group shows instead of its own. `None` (nothing changed) for fewer
    /// than two different windows.
    pub fn form_with_lead(&mut self, windows: &[Uuid], lead: &LinkedView) -> Option<CompareGroup> {
        let group = self.form(windows)?;
        let first = *group.windows().first()?;
        self.set(lead, first, &HashMap::new());
        self.group_containing(first).cloned()
    }

    /// The display stretch the window shows because of its group: the stretch the group agreed on while it is linked; `None` for a
    /// window that is in no group, in an unlinked one (it shows its own) or in one that agreed on none.
    pub fn shared_stretch(&self, id: Uuid) -> Option<DisplayStretch> {
        let group = self.group_containing(id)?;
        if !group.is_linked() {
            return None;
        }
        group.shared()?.stretch.clone()
    }

    /// Whether the window moves the others when its view changes: it is the window the user works in (`active`) and its group is
    /// linked. A window the user is not working in never moves the others, like Sync Views.
    pub fn leads(&self, id: Uuid, active: Option<Uuid>) -> bool {
        Some(id) == active
            && self
                .group_containing(id)
                .is_some_and(CompareGroup::is_linked)
    }

    /// How many windows are compared with `id` (itself included); 0 for a window in no group.
    pub fn window_count(&self, id: Uuid) -> usize {
        self.group_containing(id)
            .map_or(0, |group| group.windows().len())
    }
}

/// The order and timing of the blink: one window shows the images of the compare group one after the other, so the differences jump
/// out. Pure state; the view owns the timer and calls [`BlinkSequence::advance`] on every tick.
#[derive(Debug, Clone, PartialEq)]
pub struct BlinkSequence {
    order: Vec<Uuid>,
    index: usize,
    interval: f64,
    is_running: bool,
}

impl BlinkSequence {
    pub const MINIMUM_INTERVAL: f64 = 0.5;
    pub const MAXIMUM_INTERVAL: f64 = 2.0;
    pub const DEFAULT_INTERVAL: f64 = 1.0;

    /// `None` for fewer than two images: there is nothing to blink between. `start` is the image shown first (the first when it is not
    /// in `order`).
    pub fn new(
        order: &[Uuid],
        start: Option<Uuid>,
        interval: f64,
        is_running: bool,
    ) -> Option<BlinkSequence> {
        let mut distinct = order.to_vec();
        distinct.sort_unstable();
        distinct.dedup();
        if distinct.len() < 2 || distinct.len() != order.len() {
            return None;
        }
        Some(BlinkSequence {
            order: order.to_vec(),
            index: start
                .and_then(|id| order.iter().position(|item| *item == id))
                .unwrap_or(0),
            interval: Self::clamped(interval),
            is_running,
        })
    }

    /// The images (window ids of the group) in the order they are shown.
    pub fn order(&self) -> &[Uuid] {
        &self.order
    }

    /// Seconds each image stays, within `MINIMUM_INTERVAL..=MAXIMUM_INTERVAL`.
    pub fn interval(&self) -> f64 {
        self.interval
    }

    pub fn is_running(&self) -> bool {
        self.is_running
    }

    /// `seconds` within the limits; not a number gives the default.
    pub fn clamped(seconds: f64) -> f64 {
        if seconds.is_nan() {
            Self::DEFAULT_INTERVAL
        } else {
            seconds.clamp(Self::MINIMUM_INTERVAL, Self::MAXIMUM_INTERVAL)
        }
    }

    /// The image that is shown.
    pub fn current(&self) -> Uuid {
        self.order[self.index]
    }

    /// The next image, going round. Returns what is shown now.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Uuid {
        self.index = (self.index + 1) % self.order.len();
        self.current()
    }

    /// The image before, going round.
    pub fn previous(&mut self) -> Uuid {
        self.index = (self.index + self.order.len() - 1) % self.order.len();
        self.current()
    }

    /// A tick of the timer: shows the next image while running and stays on this one after it was stopped. Returns what is shown.
    pub fn advance(&mut self) -> Uuid {
        if self.is_running {
            self.next()
        } else {
            self.current()
        }
    }

    pub fn set_interval(&mut self, seconds: f64) {
        self.interval = Self::clamped(seconds);
    }

    /// Space: stops the blink on the image shown, or starts it again.
    pub fn toggle_running(&mut self) {
        self.is_running = !self.is_running;
    }

    /// An image left the group. `None` when fewer than two are left; the one shown stays shown if it is still there.
    pub fn removing(&self, id: Uuid) -> Option<BlinkSequence> {
        let Some(position) = self.order.iter().position(|item| *item == id) else {
            return Some(self.clone());
        };
        let mut rest = self.clone();
        rest.order.remove(position);
        if rest.order.len() < 2 {
            return None;
        }
        // The one shown stays shown; when it is the one that goes, the next in the round takes its place.
        rest.index = if position < self.index {
            self.index - 1
        } else {
            self.index % rest.order.len()
        };
        Some(rest)
    }
}
