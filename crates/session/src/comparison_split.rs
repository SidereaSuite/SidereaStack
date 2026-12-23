//! The divider of a before/after comparison and the geometry it is drawn by (Swift: `ComparisonSplit.swift`, SIDEREA-113, 212).

use serde::Serialize;

use crate::region_preview::PreviewRegion;

/// Where the divider of a before/after comparison stands, relative to the image width (0 = left edge, 1 = right edge). A split that
/// is made or dragged stays inside `MINIMUM_FRACTION..=MAXIMUM_FRACTION` (10 %...90 %), so the divider never reaches an image edge,
/// where it could no longer be grabbed; NaN and infinity fall back to the middle. The one exception is
/// [`ComparisonSplit::keeping_visible`] (SIDEREA-212): zoomed into an edge of the picture, it moves the divider to the window's edge,
/// which may lie anywhere in 0...1, beyond those limits. A drag then starts from where the divider stands and does not pull it back
/// ([`ComparisonSplit::moved`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ComparisonSplit {
    fraction: f64,
}

impl Default for ComparisonSplit {
    fn default() -> ComparisonSplit {
        ComparisonSplit::new(0.5)
    }
}

impl ComparisonSplit {
    /// One arrow key press.
    pub const KEY_STEP: f64 = 0.01;
    /// One screen reader increment or decrement.
    pub const ADJUST_STEP: f64 = 0.05;
    /// The leftmost and the rightmost place of the divider: 10 % of the image width stays on the far side of it.
    pub const MINIMUM_FRACTION: f64 = 0.1;
    pub const MAXIMUM_FRACTION: f64 = 0.9;

    pub fn new(fraction: f64) -> ComparisonSplit {
        ComparisonSplit::clamping(fraction, Self::MINIMUM_FRACTION, Self::MAXIMUM_FRACTION)
    }

    /// A divider exactly where [`ComparisonSplit::keeping_visible`] carried it, which may lie beyond the limits: for a front end that
    /// keeps the fraction as a plain number and hands it back. Stays inside 0...1; NaN and infinity fall back to the middle.
    pub fn kept(fraction: f64) -> ComparisonSplit {
        ComparisonSplit::clamping(fraction, 0.0, 1.0)
    }

    fn clamping(fraction: f64, lower: f64, upper: f64) -> ComparisonSplit {
        ComparisonSplit {
            fraction: if fraction.is_finite() {
                fraction.max(lower).min(upper)
            } else {
                0.5
            },
        }
    }

    pub fn fraction(&self) -> f64 {
        self.fraction
    }

    /// Whole percent for a screen reader.
    pub fn percent(&self) -> i64 {
        (self.fraction * 100.0).round() as i64
    }

    /// The divider `delta` further to the right (negative: to the left), stopped at the limits. A NaN delta leaves it where it is, an
    /// infinite one sends it to that limit.
    ///
    /// A divider that `keeping_visible` carried beyond the limits (the view is zoomed into an edge of the picture) is not pulled back
    /// to them: it may move on from where it stands, and no further out than that.
    pub fn moved(&self, delta: f64) -> ComparisonSplit {
        if delta.is_nan() {
            return *self;
        }
        let lower = Self::MINIMUM_FRACTION.min(self.fraction);
        let upper = Self::MAXIMUM_FRACTION.max(self.fraction);
        if delta.is_infinite() {
            return ComparisonSplit::clamping(
                if delta > 0.0 { upper } else { lower },
                lower,
                upper,
            );
        }
        ComparisonSplit::clamping(self.fraction + delta, lower, upper)
    }

    /// The divider moved to the nearest place inside the viewport (SIDEREA-212): zoomed into the picture, the place that is 40 % of the
    /// way along the image may lie far outside the window, and the divider could no longer be reached. Where it stands then follows the
    /// window's edge, `inset` points inside it, and may lie beyond the limits (0...1 at most). Unchanged when it is in view, and when
    /// less than `2 × inset` of the picture is in view. Geometry as in [`ComparisonLayout`].
    pub fn keeping_visible(
        &self,
        viewport_width: f64,
        image_width: f64,
        magnification: f64,
        center_x: f64,
        inset: f64,
    ) -> ComparisonSplit {
        let numbers = [viewport_width, image_width, magnification, center_x, inset];
        if !numbers.iter().all(|value| value.is_finite())
            || viewport_width <= 0.0
            || image_width <= 0.0
            || magnification <= 0.0
            || inset < 0.0
        {
            return *self;
        }
        let scaled_width = image_width * magnification;
        let image_left = viewport_width / 2.0 - center_x * scaled_width;
        let lowest = image_left.max(0.0) + inset;
        let highest = (image_left + scaled_width).min(viewport_width) - inset;
        if lowest > highest {
            return *self;
        }
        let line_x = image_left + self.fraction * scaled_width;
        if !(line_x < lowest || line_x > highest) {
            return *self;
        }
        ComparisonSplit::clamping(
            (line_x.max(lowest).min(highest) - image_left) / scaled_width,
            0.0,
            1.0,
        )
    }

    /// The divider after the pointer moved by `distance` points on screen, from where it stood when the drag began.
    /// `scaled_image_width` is the image's width on screen (image pixels × magnification); 0 leaves it where it is.
    pub fn dragged(&self, distance: f64, scaled_image_width: f64) -> ComparisonSplit {
        if scaled_image_width.is_nan()
            || scaled_image_width <= 0.0
            || !scaled_image_width.is_finite()
        {
            return *self;
        }
        self.moved(distance / scaled_image_width)
    }
}

/// Whether every number can describe a view: finite, and the sizes and the magnification positive.
fn usable(
    viewport_width: f64,
    viewport_height: f64,
    image_width: f64,
    image_height: f64,
    magnification: f64,
    center_x: f64,
    center_y: f64,
) -> bool {
    [
        viewport_width,
        viewport_height,
        image_width,
        image_height,
        magnification,
        center_x,
        center_y,
    ]
    .iter()
    .all(|value| value.is_finite())
        && viewport_width > 0.0
        && viewport_height > 0.0
        && image_width > 0.0
        && image_height > 0.0
        && magnification > 0.0
}

/// Where the divider and the two badges of a before/after comparison stand in the viewport, in points from its left edge: the geometry
/// every front end draws the same way. The middle of the viewport shows the image at `center_x` (relative, 0...1), as the zoom state
/// keeps it; the badges of a side get the part of that side that is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonLayout {
    /// The image's width on screen (image pixels × magnification).
    pub scaled_image_width: f64,
    /// The divider's x position; it may lie outside the viewport when the image is scrolled.
    pub line_x: f64,
    /// Whether the divider is inside the viewport and so is drawn.
    pub is_line_visible: bool,
    /// The visible part of the image left of the divider, where the "Current" badge goes.
    pub current_left: f64,
    pub current_width: f64,
    /// The visible part of the image right of the divider, where the "Preview" badge goes.
    pub preview_left: f64,
    pub preview_width: f64,
    /// The visible part of the image from top to bottom: the line runs along it and the badges sit at its top.
    pub visible_top: f64,
    pub visible_height: f64,
}

impl ComparisonLayout {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        viewport_width: f64,
        viewport_height: f64,
        image_width: f64,
        image_height: f64,
        magnification: f64,
        center_x: f64,
        center_y: f64,
        split: ComparisonSplit,
    ) -> ComparisonLayout {
        // A size that is not finite or not positive (a view before its first layout, say) shows nothing.
        if !usable(
            viewport_width,
            viewport_height,
            image_width,
            image_height,
            magnification,
            center_x,
            center_y,
        ) {
            return ComparisonLayout {
                scaled_image_width: 0.0,
                line_x: 0.0,
                is_line_visible: false,
                current_left: 0.0,
                current_width: 0.0,
                preview_left: 0.0,
                preview_width: 0.0,
                visible_top: 0.0,
                visible_height: 0.0,
            };
        }
        let scaled_image_width = image_width * magnification;
        let image_left = viewport_width / 2.0 - center_x * scaled_image_width;
        let line_x = image_left + split.fraction * scaled_image_width;
        let visible_left = image_left.max(0.0);
        let visible_right = (image_left + scaled_image_width).min(viewport_width);
        let preview_left = line_x.max(visible_left);
        let scaled_image_height = image_height * magnification;
        let image_top = viewport_height / 2.0 - center_y * scaled_image_height;
        let visible_top = image_top.max(0.0);
        let visible_height =
            ((image_top + scaled_image_height).min(viewport_height) - visible_top).max(0.0);
        ComparisonLayout {
            scaled_image_width,
            line_x,
            is_line_visible: line_x >= 0.0 && line_x <= viewport_width && visible_height > 0.0,
            current_left: visible_left,
            current_width: (line_x.min(visible_right) - visible_left).max(0.0),
            preview_left,
            preview_width: (visible_right - preview_left).max(0.0),
            visible_top,
            visible_height,
        }
    }
}

/// Where the sharp zoom picture of a before/after comparison (SIDEREA-212) and its two halves stand in the viewport: the geometry
/// every front end draws it by, next to [`ComparisonLayout`], which places the divider and badges of the same comparison. The picture
/// is `region` of the image at full resolution, as the zoom state shows it (`center_x`, `center_y` relative, 0...1): the viewport's
/// middle shows the image at that center. Positions are in points from the viewport's top left corner, `split_in_region` in image
/// pixels from the region's left edge.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomComparisonLayout {
    /// Where the region's top left corner is, and how big the region is on screen (image pixels × magnification).
    pub origin_x: f64,
    pub origin_y: f64,
    pub width: f64,
    pub height: f64,
    /// The "before" picture is shown in the viewport's first `left_width` points, the "after" picture in the remaining `right_width`:
    /// both pictures are drawn in a frame of the viewport's size at the same origin and cut at the divider (0...viewport width).
    pub left_width: f64,
    pub right_width: f64,
    /// The same cut in the region's own pixels (0...region width), for a front end that draws the pictures in image coordinates.
    pub split_in_region: f64,
}

impl ZoomComparisonLayout {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        viewport_width: f64,
        viewport_height: f64,
        image_width: f64,
        image_height: f64,
        magnification: f64,
        center_x: f64,
        center_y: f64,
        region: PreviewRegion,
        split: ComparisonSplit,
    ) -> ZoomComparisonLayout {
        // A size that is not finite or not positive (a view before its first layout, say) shows nothing.
        if !usable(
            viewport_width,
            viewport_height,
            image_width,
            image_height,
            magnification,
            center_x,
            center_y,
        ) {
            return ZoomComparisonLayout {
                origin_x: 0.0,
                origin_y: 0.0,
                width: 0.0,
                height: 0.0,
                left_width: 0.0,
                right_width: 0.0,
                split_in_region: 0.0,
            };
        }
        let (region_x, region_y) = (region.x() as f64, region.y() as f64);
        let (region_width, region_height) = (region.width() as f64, region.height() as f64);
        let line_x =
            (split.fraction - center_x) * image_width * magnification + viewport_width / 2.0;
        let left_width = line_x.max(0.0).min(viewport_width);
        ZoomComparisonLayout {
            origin_x: (region_x - center_x * image_width) * magnification + viewport_width / 2.0,
            origin_y: (region_y - center_y * image_height) * magnification + viewport_height / 2.0,
            width: region_width * magnification,
            height: region_height * magnification,
            left_width,
            right_width: viewport_width - left_width,
            split_in_region: (split.fraction * image_width - region_x)
                .max(0.0)
                .min(region_width),
        }
    }
}
