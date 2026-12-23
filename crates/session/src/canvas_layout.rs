//! The image windows of one desktop (Swift: `CanvasLayout.swift`): frames, stacking order, states and the active window. Pure
//! logic, so the UI only draws what these return.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Serde for window ids as Swift writes a `UUID`: upper case with hyphens. Reading takes either case.
pub(crate) mod uuid_upper {
    use serde::{Deserialize, Deserializer, Serializer};
    use uuid::Uuid;

    pub fn serialize<S: Serializer>(id: &Uuid, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&id.hyphenated().to_string().to_uppercase())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Uuid, D::Error> {
        Uuid::deserialize(deserializer)
    }
}

/// [`uuid_upper`] for an optional id.
pub(crate) mod uuid_upper_option {
    use serde::{Deserialize, Deserializer, Serializer};
    use uuid::Uuid;

    pub fn serialize<S: Serializer>(id: &Option<Uuid>, serializer: S) -> Result<S::Ok, S::Error> {
        match id {
            Some(id) => serializer.serialize_str(&id.hyphenated().to_string().to_uppercase()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Uuid>, D::Error> {
        Option::<Uuid>::deserialize(deserializer)
    }
}

/// A rectangle in canvas points, origin top-left, y growing downwards: a window's frame or the usable canvas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CanvasRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CanvasRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> CanvasRect {
        CanvasRect {
            x,
            y,
            width,
            height,
        }
    }
}

/// How an image window is drawn: at its frame, as its title bar alone (rolled up) or over the whole canvas (maximized).
/// Rolled up and maximized switch straight into each other; the same button a second time goes back to normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowState {
    Normal,
    RolledUp,
    Maximized,
}

/// One image window on the canvas. `frame` is its normal frame, title bar included; rolled up and maximized only change what
/// [`CanvasLayout::display_frame`] draws, so the window comes back to `frame` afterwards. A minimized window keeps its frame and
/// state and sits in the minimized bar instead.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasWindow {
    #[serde(with = "uuid_upper")]
    pub id: Uuid,
    pub frame: CanvasRect,
    pub state: WindowState,
    pub is_minimized: bool,
}

impl CanvasWindow {
    /// A normal, visible window.
    pub fn new(id: Uuid, frame: CanvasRect) -> CanvasWindow {
        CanvasWindow {
            id,
            frame,
            state: WindowState::Normal,
            is_minimized: false,
        }
    }
}

/// How much of a window has to stay on the canvas horizontally when it is dragged out.
const GRAB_MARGIN: f64 = 40.0;
const START_OFFSET: f64 = 24.0;
const CASCADE_OFFSET: f64 = 28.0;
const STEPS_BEFORE_WRAP: usize = 8;

/// The image windows of one desktop: their frames, stacking order, states and which one is active. Invariants: `windows` runs back
/// to front; `active_id` is never a minimized window and is `None` when no window is visible.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasLayout {
    windows: Vec<CanvasWindow>,
    #[serde(with = "uuid_upper_option")]
    active_id: Option<Uuid>,
}

impl CanvasLayout {
    /// Height of a window's title bar, part of its frame.
    pub const TITLE_BAR_HEIGHT: f64 = 32.0;
    /// The smallest frame a window gets, title bar included.
    pub const MINIMUM_WIDTH: f64 = 200.0;
    pub const MINIMUM_HEIGHT: f64 = 120.0;

    pub fn new() -> CanvasLayout {
        CanvasLayout::default()
    }

    /// Every window of the desktop, minimized ones included, back to front.
    pub fn windows(&self) -> &[CanvasWindow] {
        &self.windows
    }

    /// The window the tools work on; the topmost visible one takes over when it is closed or minimized.
    pub fn active_id(&self) -> Option<Uuid> {
        self.active_id
    }

    pub fn window(&self, id: Uuid) -> Option<&CanvasWindow> {
        self.windows.iter().find(|window| window.id == id)
    }

    /// Windows that are on the canvas, back to front.
    pub fn visible_windows(&self) -> Vec<CanvasWindow> {
        self.windows
            .iter()
            .filter(|window| !window.is_minimized)
            .copied()
            .collect()
    }

    /// Windows that sit in the minimized bar, in the order they were opened.
    pub fn minimized_windows(&self) -> Vec<CanvasWindow> {
        self.windows
            .iter()
            .filter(|window| window.is_minimized)
            .copied()
            .collect()
    }

    fn topmost_visible(&self) -> Option<Uuid> {
        self.windows
            .iter()
            .rev()
            .find(|window| !window.is_minimized)
            .map(|window| window.id)
    }

    /// Puts a new window in front and makes it active, unless it comes in minimized (e.g. from a saved session).
    pub fn add(&mut self, window: CanvasWindow) {
        self.windows.push(window);
        if !window.is_minimized {
            self.active_id = Some(window.id);
        }
    }

    /// Brings a window to the front (the end of `windows`) and makes it active; a minimized window is restored first. An unknown id
    /// changes nothing.
    pub fn activate(&mut self, id: Uuid) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        let mut window = self.windows.remove(index);
        window.is_minimized = false;
        self.windows.push(window);
        self.active_id = Some(id);
    }

    /// Puts the listed windows into `ids` order inside the slots they occupy now, back to front; windows that are not listed (and
    /// ids that are not in the layout) stay where they are. Does not change the active window.
    pub fn reorder(&mut self, ids: &[Uuid]) {
        // Each window once, in the order given.
        let mut seen: Vec<Uuid> = Vec::new();
        for id in ids {
            if self.windows.iter().any(|window| window.id == *id) && !seen.contains(id) {
                seen.push(*id);
            }
        }
        let slots: Vec<usize> = (0..self.windows.len())
            .filter(|index| seen.contains(&self.windows[*index].id))
            .collect();
        let by_id: Vec<CanvasWindow> = seen
            .iter()
            .filter_map(|id| self.window(*id).copied())
            .collect();
        for (slot, window) in slots.into_iter().zip(by_id) {
            self.windows[slot] = window;
        }
    }

    /// Takes a window out of the minimized bar: the same as [`CanvasLayout::activate`].
    pub fn restore(&mut self, id: Uuid) {
        self.activate(id);
    }

    /// Removes a window; if it was active, the topmost visible one becomes active (none without a visible window).
    pub fn close(&mut self, id: Uuid) {
        self.windows.retain(|window| window.id != id);
        if self.active_id == Some(id) {
            self.active_id = self.topmost_visible();
        }
    }

    /// Moves a window into the minimized bar, keeping its frame and state; the active window falls back as in `close`.
    pub fn minimize(&mut self, id: Uuid) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        self.windows[index].is_minimized = true;
        if self.active_id == Some(id) {
            self.active_id = self.topmost_visible();
        }
    }

    /// Takes a window out of the layout and returns it, as `close` would: the active window falls back to the topmost visible one.
    /// Nothing else changes; an unknown id returns `None`.
    pub fn take(&mut self, id: Uuid) -> Option<CanvasWindow> {
        let index = self.windows.iter().position(|window| window.id == id)?;
        let window = self.windows.remove(index);
        if self.active_id == Some(id) {
            self.active_id = self.topmost_visible();
        }
        Some(window)
    }

    /// Adds a window that comes from another layout: it keeps its size, state and minimized flag, lands one cascade step further than
    /// the windows already here, inside the canvas, and becomes active like in `add`.
    pub fn place(&mut self, window: CanvasWindow, canvas: CanvasRect) {
        let mut placed = window;
        let step = (self.windows.len() % STEPS_BEFORE_WRAP) as f64 * CASCADE_OFFSET;
        placed.frame.x = canvas.x + START_OFFSET + step;
        placed.frame.y = canvas.y + START_OFFSET + step;
        placed.frame = inside(placed.frame, canvas);
        self.add(placed);
    }

    /// Moves a window, keeping part of its title bar on the canvas so it can always be grabbed again.
    pub fn move_to(&mut self, id: Uuid, x: f64, y: f64, canvas: CanvasRect) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        let width = self.windows[index].frame.width;
        let min_x = canvas.x + GRAB_MARGIN - width;
        let max_x = min_x.max(canvas.x + canvas.width - GRAB_MARGIN);
        let min_y = canvas.y;
        let max_y = min_y.max(canvas.y + canvas.height - Self::TITLE_BAR_HEIGHT);
        self.windows[index].frame.x = x.max(min_x).min(max_x);
        self.windows[index].frame.y = y.max(min_y).min(max_y);
    }

    /// Moves a window by an offset (a keyboard step), with the limits of [`CanvasLayout::move_to`].
    pub fn nudge(&mut self, id: Uuid, dx: f64, dy: f64, canvas: CanvasRect) {
        let Some(window) = self.window(id) else {
            return;
        };
        let (x, y) = (window.frame.x + dx, window.frame.y + dy);
        self.move_to(id, x, y, canvas);
    }

    /// Changes a window's size by an offset (a keyboard step): never below the minimum, never larger than the canvas, and moved back
    /// onto the canvas when the new size would reach over its edge. The top-left corner stays otherwise.
    pub fn resize_by(&mut self, id: Uuid, dw: f64, dh: f64, canvas: CanvasRect) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        let mut frame = self.windows[index].frame;
        frame.width += dw;
        frame.height += dh;
        self.windows[index].frame = inside(frame, canvas);
    }

    /// Brings the visible window furthest back to the front and makes it active, so repeating it visits every visible window.
    /// Minimized windows are skipped; with fewer than two visible windows nothing changes.
    pub fn activate_next(&mut self) {
        let visible = self.visible_windows();
        if visible.len() > 1 {
            self.activate(visible[0].id);
        }
    }

    /// The reverse of `activate_next`: sends the frontmost visible window to the back, so the one behind it is active.
    pub fn activate_previous(&mut self) {
        let visible = self.visible_windows();
        let (Some(back), Some(front)) = (visible.first(), visible.last()) else {
            return;
        };
        if visible.len() < 2 {
            return;
        }
        let Some(back_index) = self.windows.iter().position(|window| window.id == back.id) else {
            return;
        };
        let Some(front_index) = self.windows.iter().position(|window| window.id == front.id) else {
            return;
        };
        // The front window goes right before the one that was furthest back; minimized windows keep their places.
        let window = self.windows.remove(front_index);
        self.windows.insert(back_index, window);
        self.active_id = self.topmost_visible();
    }

    /// Sets a window's size, each side on its own clamped to the minimum; the position stays. The canvas is not involved:
    /// [`CanvasLayout::keep_inside`] pulls a window back when the canvas shrinks.
    pub fn resize_to(&mut self, id: Uuid, width: f64, height: f64) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        self.windows[index].frame.width = width.max(Self::MINIMUM_WIDTH);
        self.windows[index].frame.height = height.max(Self::MINIMUM_HEIGHT);
    }

    /// Rolls a window up, or back to normal when it is rolled up; a maximized window is rolled up directly.
    pub fn toggle_roll_up(&mut self, id: Uuid) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.state = if window.state == WindowState::RolledUp {
                WindowState::Normal
            } else {
                WindowState::RolledUp
            };
        }
    }

    /// Maximizes a window, or back to normal when it is maximized; a rolled-up window is maximized directly.
    pub fn toggle_maximize(&mut self, id: Uuid) {
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.state = if window.state == WindowState::Maximized {
                WindowState::Normal
            } else {
                WindowState::Maximized
            };
        }
    }

    /// The frame to draw: the whole canvas when maximized, the title bar alone when rolled up.
    pub fn display_frame(window: &CanvasWindow, canvas: CanvasRect) -> CanvasRect {
        match window.state {
            WindowState::Normal => window.frame,
            WindowState::Maximized => canvas,
            WindowState::RolledUp => CanvasRect::new(
                window.frame.x,
                window.frame.y,
                window.frame.width,
                Self::TITLE_BAR_HEIGHT,
            ),
        }
    }

    /// Where a new window for an image of this size goes: as big as the image (never enlarged) but at most two thirds of the canvas,
    /// offset a little from the windows before it, and inside the canvas. On a canvas smaller than the minimum window size the
    /// minimum wins and the frame sticks out.
    pub fn placement(
        image_width: i64,
        image_height: i64,
        existing_windows: usize,
        canvas: CanvasRect,
    ) -> CanvasRect {
        let image_width = image_width.max(1) as f64;
        let image_height = image_height.max(1) as f64;
        let max_width = canvas.width * 2.0 / 3.0;
        let max_content_height = canvas.height * 2.0 / 3.0 - Self::TITLE_BAR_HEIGHT;
        let scale = 1.0_f64
            .min(max_width / image_width)
            .min(max_content_height / image_height);
        let frame_width = (image_width * scale).max(Self::MINIMUM_WIDTH);
        let frame_height =
            (image_height * scale + Self::TITLE_BAR_HEIGHT).max(Self::MINIMUM_HEIGHT);
        let step = (existing_windows % STEPS_BEFORE_WRAP) as f64 * CASCADE_OFFSET;
        let frame = CanvasRect::new(
            canvas.x + START_OFFSET + step,
            canvas.y + START_OFFSET + step,
            frame_width,
            frame_height,
        );
        inside(frame, canvas)
    }

    /// Lays the visible windows out in a grid of equal cells (⌈√n⌉ columns) and resets them to the normal state. A cell never gets
    /// smaller than the minimum window size: with many windows on a small canvas the windows overlap (and are pulled back onto the
    /// canvas) instead of shrinking below it; on a canvas smaller than the minimum window size the minimum wins and the frames stick
    /// out. Minimized windows stay as they are.
    pub fn tile(&mut self, canvas: CanvasRect) {
        let count = self.windows.iter().filter(|w| !w.is_minimized).count();
        if count == 0 {
            return;
        }
        let columns = (count as f64).sqrt().ceil() as usize;
        let rows = count.div_ceil(columns);
        let cell_width = canvas.width / columns as f64;
        let cell_height = canvas.height / rows as f64;
        for (position, window) in self
            .windows
            .iter_mut()
            .filter(|w| !w.is_minimized)
            .enumerate()
        {
            let column = position % columns;
            let row = position / columns;
            let cell = CanvasRect::new(
                canvas.x + column as f64 * cell_width,
                canvas.y + row as f64 * cell_height,
                cell_width,
                cell_height,
            );
            window.frame = inside(cell, canvas);
            window.state = WindowState::Normal;
        }
    }

    /// Staggers the visible windows in their current stacking order, each offset from the one behind it, inside the canvas. On a
    /// canvas smaller than the minimum window size the minimum wins and the frames stick out.
    pub fn cascade(&mut self, canvas: CanvasRect) {
        for (position, window) in self
            .windows
            .iter_mut()
            .filter(|w| !w.is_minimized)
            .enumerate()
        {
            let step = (position % STEPS_BEFORE_WRAP) as f64 * CASCADE_OFFSET;
            let frame = CanvasRect::new(
                canvas.x + START_OFFSET + step,
                canvas.y + START_OFFSET + step,
                canvas.width * 2.0 / 3.0,
                canvas.height * 2.0 / 3.0,
            );
            window.frame = inside(frame, canvas);
            window.state = WindowState::Normal;
        }
    }

    /// Pulls every window back onto the canvas after it got smaller: windows shrink to fit (never below the minimum size) and move
    /// so their top-left corner is on the canvas. Minimized windows are pulled in too (state and minimized flag stay as they are),
    /// so they come back inside when restored.
    pub fn keep_inside(&mut self, canvas: CanvasRect) {
        for window in &mut self.windows {
            window.frame = inside(window.frame, canvas);
        }
    }
}

fn inside(frame: CanvasRect, canvas: CanvasRect) -> CanvasRect {
    let width = frame
        .width
        .min(canvas.width)
        .max(CanvasLayout::MINIMUM_WIDTH);
    let height = frame
        .height
        .min(canvas.height)
        .max(CanvasLayout::MINIMUM_HEIGHT);
    let x = canvas.x.max(frame.x.min(canvas.x + canvas.width - width));
    let y = canvas.y.max(frame.y.min(canvas.y + canvas.height - height));
    CanvasRect::new(x, y, width, height)
}
