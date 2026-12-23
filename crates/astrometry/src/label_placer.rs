//! Swift: `OverlayRect`, `LabelMetrics`, `LabelRequest`, `LabelPosition`, `PlacedLabel` and `LabelPlacer`
//! (`Overlay/OverlayGeometry.swift`). Puts labels next to their markers without letting them overlap each other, leave the
//! bounds or cover another marker's centre.
//!
//! The rule: labels are handled by descending priority (ties by id, so the result is deterministic). Each tries, in this
//! order, to sit to the right of its marker, to the left, above and below, vertically centred or horizontally centred on
//! the anchor; the first place that is inside the bounds, free of the labels already placed (with `spacing` between) and
//! clear of the core (the centre, at most `CORE_SIZE` half size) of every other marker wins. If none is free, the label of
//! a marker bigger than its core (an extended object, drawn as an outline) falls back to sitting inside that outline (moved
//! into the bounds); the label of a small marker is dropped, so is every label after the first `maximum_labels`.

/// A rectangle in the plane of the overlay (image pixels or view points, whichever the caller works in; y runs down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl OverlayRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> OverlayRect {
        OverlayRect {
            x,
            y,
            width,
            height,
        }
    }

    pub fn min_x(&self) -> f64 {
        self.x
    }
    pub fn min_y(&self) -> f64 {
        self.y
    }
    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }
    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }

    /// Whether the two rectangles share area (rectangles that only touch do not).
    pub fn intersects(&self, other: &OverlayRect) -> bool {
        self.min_x() < other.max_x()
            && other.min_x() < self.max_x()
            && self.min_y() < other.max_y()
            && other.min_y() < self.max_y()
    }

    /// Whether `other` lies completely inside this rectangle (touching the border is inside).
    pub fn contains(&self, other: &OverlayRect) -> bool {
        other.min_x() >= self.min_x()
            && other.max_x() <= self.max_x()
            && other.min_y() >= self.min_y()
            && other.max_y() <= self.max_y()
    }

    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.min_x() && x <= self.max_x() && y >= self.min_y() && y <= self.max_y()
    }

    /// The rectangle grown by `amount` on every side (shrunk for a negative amount).
    pub fn expanded(&self, amount: f64) -> OverlayRect {
        OverlayRect::new(
            self.x - amount,
            self.y - amount,
            self.width + 2.0 * amount,
            self.height + 2.0 * amount,
        )
    }
}

/// What the view needs to know about the text of a label to make room for it: the width is estimated from the number of
/// characters, so the placement needs no font and stays portable and deterministic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelMetrics {
    /// The average width of one character in points at the size the label is drawn.
    pub character_width: f64,
    /// The height of a line, plus the padding above and below the text.
    pub height: f64,
    /// Padding left and right of the text.
    pub horizontal_padding: f64,
}

impl LabelMetrics {
    pub fn new(character_width: f64, height: f64, horizontal_padding: f64) -> LabelMetrics {
        LabelMetrics {
            character_width,
            height,
            horizontal_padding,
        }
    }

    /// The label's width for `text` (characters, not bytes: a Greek letter counts once, and so does a letter with a
    /// combining mark, as Swift's grapheme count has it).
    pub fn width_of(&self, text: &str) -> f64 {
        let characters = text
            .chars()
            .filter(|c| !('\u{300}'..='\u{36F}').contains(c))
            .count();
        characters as f64 * self.character_width + 2.0 * self.horizontal_padding
    }
}

/// One label to place: the marker it belongs to (its position and half size in the plane the labels are placed in), the
/// size of the text and how important the label is.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelRequest {
    pub id: String,
    pub anchor_x: f64,
    pub anchor_y: f64,
    /// Half the size of the marker's bounding box. A label goes next to the box, not into an ellipse of a big nebula.
    pub marker_half_width: f64,
    pub marker_half_height: f64,
    pub width: f64,
    pub height: f64,
    /// Higher wins a contested place; the lowest priorities are dropped first.
    pub priority: f64,
}

/// Where a label sits relative to its marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelPosition {
    Right,
    Left,
    Above,
    Below,
    /// Over the marker, for an object so big that no place next to it is free; moved into the bounds if needed.
    Inside,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedLabel {
    pub id: String,
    pub rect: OverlayRect,
    pub position: LabelPosition,
}

/// Largest half size of a marker's centre that other labels keep clear of.
pub const CORE_SIZE: f64 = 8.0;

/// Places `requests` inside `bounds` (see the module's description). Swift defaults: `gap` 3, `spacing` 1,
/// `maximum_labels` 60.
pub fn place(
    requests: &[LabelRequest],
    bounds: OverlayRect,
    gap: f64,
    spacing: f64,
    maximum_labels: usize,
) -> Vec<PlacedLabel> {
    let mut ordered: Vec<&LabelRequest> = requests.iter().collect();
    ordered.sort_by(|a, b| {
        b.priority
            .partial_cmp(&a.priority)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    let cores: Vec<(&str, OverlayRect)> = requests
        .iter()
        .map(|request| {
            let half = CORE_SIZE.min(request.marker_half_width.max(request.marker_half_height));
            (
                request.id.as_str(),
                OverlayRect::new(
                    request.anchor_x - half,
                    request.anchor_y - half,
                    2.0 * half,
                    2.0 * half,
                ),
            )
        })
        .collect();
    let mut placed: Vec<PlacedLabel> = Vec::new();
    for request in ordered {
        if placed.len() >= maximum_labels {
            break;
        }
        if request.width > bounds.width || request.height > bounds.height {
            continue;
        }
        let clear_of_labels = |rect: &OverlayRect, placed: &[PlacedLabel]| {
            !placed.iter().any(|label| {
                label
                    .rect
                    .expanded(spacing / 2.0)
                    .intersects(&rect.expanded(spacing / 2.0))
            })
        };
        let candidates = candidates(request, gap);
        let free = candidates.iter().find(|(_, rect)| {
            bounds.contains(rect)
                && clear_of_labels(rect, &placed)
                && !cores
                    .iter()
                    .any(|(id, core)| *id != request.id && core.intersects(rect))
        });
        if let Some((position, rect)) = free {
            placed.push(PlacedLabel {
                id: request.id.clone(),
                rect: *rect,
                position: *position,
            });
        } else if request.marker_half_width.max(request.marker_half_height) > CORE_SIZE {
            // Inside its own outline, pushed into the bounds, if that spot is free of labels.
            let mut rect = candidates[candidates.len() - 1].1;
            rect.x = rect.x.max(bounds.min_x()).min(bounds.max_x() - rect.width);
            rect.y = rect.y.max(bounds.min_y()).min(bounds.max_y() - rect.height);
            if clear_of_labels(&rect, &placed) {
                placed.push(PlacedLabel {
                    id: request.id.clone(),
                    rect,
                    position: LabelPosition::Inside,
                });
            }
        }
    }
    placed
}

/// [`place`] with the Swift defaults.
pub fn place_default(requests: &[LabelRequest], bounds: OverlayRect) -> Vec<PlacedLabel> {
    place(requests, bounds, 3.0, 1.0, 60)
}

/// The places to try, in order of preference; the last one is `Inside`.
fn candidates(request: &LabelRequest, gap: f64) -> [(LabelPosition, OverlayRect); 5] {
    let (ax, ay) = (request.anchor_x, request.anchor_y);
    let (w, h) = (request.width, request.height);
    [
        (
            LabelPosition::Right,
            OverlayRect::new(ax + request.marker_half_width + gap, ay - h / 2.0, w, h),
        ),
        (
            LabelPosition::Left,
            OverlayRect::new(ax - request.marker_half_width - gap - w, ay - h / 2.0, w, h),
        ),
        (
            LabelPosition::Above,
            OverlayRect::new(
                ax - w / 2.0,
                ay - request.marker_half_height - gap - h,
                w,
                h,
            ),
        ),
        (
            LabelPosition::Below,
            OverlayRect::new(ax - w / 2.0, ay + request.marker_half_height + gap, w, h),
        ),
        (
            LabelPosition::Inside,
            OverlayRect::new(ax - w / 2.0, ay - h / 2.0, w, h),
        ),
    ]
}
