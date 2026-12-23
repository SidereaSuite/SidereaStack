//! Swift: `ToneCurve`, `ToneCurveSet` (the value of a curve parameter) and the curve helpers of `ImageBuffer`: the
//! validated points, the monotone interpolation, the S-curve presets, the point editing and the file format.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{ImageBuffer, ImageError};

/// One control point: input and output, both 0...1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub x: f64,
    pub y: f64,
}

/// What is wrong with the points of a tone curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneCurveProblem {
    /// A curve has 2 to 16 points.
    PointCount,
    /// An input or output outside 0...1 (or NaN).
    OutOfRange,
    /// The inputs must increase strictly.
    NotAscending,
}

impl fmt::Display for ToneCurveProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToneCurveProblem::PointCount => write!(
                f,
                "a tone curve has {} to {} points",
                ToneCurve::POINT_COUNT.start(),
                ToneCurve::POINT_COUNT.end()
            ),
            ToneCurveProblem::OutOfRange => write!(f, "tone curve points lie within 0...1"),
            ToneCurveProblem::NotAscending => {
                write!(f, "the inputs of a tone curve increase strictly")
            }
        }
    }
}

impl std::error::Error for ToneCurveProblem {}

/// A free-form tone curve: 2 to 16 control points (input to output, both 0...1) with strictly ascending inputs, joined
/// by a monotone piecewise cubic interpolation that never overshoots (F. N. Fritsch & R. E. Carlson, "Monotone
/// Piecewise Cubic Interpolation", SIAM J. Numer. Anal. 17 (2), 238-246, 1980): between two points the curve stays
/// between their output values, so it adds no brightness reversal and no value outside 0...1.
///
/// The first and last point start at input 0 and 1 but may move (black and white point): below the first point the
/// curve stays at its output, above the last point at its output. It is stored as `{"points": [{"x": 0, "y": 0}, …]}`, as the Swift app writes it, and a file with points that do not make a
/// curve is refused when read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ToneCurveFile")]
pub struct ToneCurve {
    points: Vec<CurvePoint>,
    /// Tangent at every point, derived from `points` once.
    #[serde(skip)]
    tangents: Vec<f64>,
}

#[derive(Deserialize)]
struct ToneCurveFile {
    points: Vec<CurvePoint>,
}

impl TryFrom<ToneCurveFile> for ToneCurve {
    type Error = ToneCurveProblem;

    fn try_from(file: ToneCurveFile) -> Result<ToneCurve, ToneCurveProblem> {
        ToneCurve::new(file.points)
    }
}

impl ToneCurve {
    pub const POINT_COUNT: std::ops::RangeInclusive<usize> = 2..=16;
    /// Where a start curve turns by default, before the app measures the image.
    pub const DEFAULT_PIVOT: f64 = 0.25;
    /// The pivot stays inside this range so the points of an S-curve stay strictly ascending.
    pub const PIVOT_RANGE: std::ops::RangeInclusive<f64> = 0.02..=0.9;
    /// The share of the way to the corner the shadow and highlight point of the light preset move.
    pub const LIGHT_STRENGTH: f64 = 0.15;

    /// An error when `points` is not a valid curve.
    pub fn new(points: Vec<CurvePoint>) -> Result<ToneCurve, ToneCurveProblem> {
        if !Self::POINT_COUNT.contains(&points.len()) {
            return Err(ToneCurveProblem::PointCount);
        }
        let in_unit_range = |value: f64| (0.0..=1.0).contains(&value);
        if points
            .iter()
            .any(|point| !in_unit_range(point.x) || !in_unit_range(point.y))
        {
            return Err(ToneCurveProblem::OutOfRange);
        }
        if points.windows(2).any(|pair| pair[1].x <= pair[0].x) {
            return Err(ToneCurveProblem::NotAscending);
        }
        let tangents = Self::tangents_of(&points);
        Ok(ToneCurve { points, tangents })
    }

    pub fn points(&self) -> &[CurvePoint] {
        &self.points
    }

    /// The straight line from (0, 0) to (1, 1): changes nothing.
    pub fn identity() -> ToneCurve {
        ToneCurve::new(vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint { x: 1.0, y: 1.0 },
        ])
        .expect("the identity line is a valid curve")
    }

    /// Whether the curve is the identity line, so applying it can be skipped.
    pub fn is_identity(&self) -> bool {
        self.points.iter().all(|point| point.x == point.y)
    }

    /// A gentle S-curve through (0, 0), a shadow point below the diagonal, the fixed `pivot` on the diagonal, a
    /// highlight point above it and (1, 1). `strength` (0..<1) is the share of its height the shadow point drops and the
    /// share of the remaining way to white the highlight point rises.
    pub fn s_curve(pivot: f64, strength: f64) -> ToneCurve {
        let pivot = pivot.clamp(*Self::PIVOT_RANGE.start(), *Self::PIVOT_RANGE.end());
        let strength = strength.clamp(0.0, 0.95);
        let shadow_x = pivot / 2.0;
        let highlight_x = (1.0 + pivot) / 2.0;
        ToneCurve::new(vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint {
                x: shadow_x,
                y: shadow_x * (1.0 - strength),
            },
            CurvePoint { x: pivot, y: pivot },
            CurvePoint {
                x: highlight_x,
                y: highlight_x + strength * (1.0 - highlight_x),
            },
            CurvePoint { x: 1.0, y: 1.0 },
        ])
        .expect("the points of an S-curve ascend strictly and lie within 0...1")
    }

    /// The output for `input`. The input is clamped to 0...1 first; NaN stays NaN.
    pub fn value_at(&self, input: f32) -> f32 {
        if input.is_nan() {
            return input;
        }
        // Swift: `min(max(input, 0), 1)`.
        let x = f64::from(input.clamp(0.0, 1.0));
        let (first, last) = (self.points[0], self.points[self.points.len() - 1]);
        if x <= first.x {
            return first.y as f32;
        }
        if x >= last.x {
            return last.y as f32;
        }
        // Binary search for the segment [k, k + 1] that holds x.
        let (mut low, mut high) = (0, self.points.len() - 1);
        while high - low > 1 {
            let middle = (low + high) / 2;
            if self.points[middle].x <= x {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (p0, p1) = (self.points[low], self.points[high]);
        let h = p1.x - p0.x;
        let t = (x - p0.x) / h;
        let t2 = t * t;
        let t3 = t2 * t;
        // Cubic Hermite basis.
        let value = (2.0 * t3 - 3.0 * t2 + 1.0) * p0.y
            + (t3 - 2.0 * t2 + t) * h * self.tangents[low]
            + (-2.0 * t3 + 3.0 * t2) * p1.y
            + (t3 - t2) * h * self.tangents[high];
        // Rounding must not carry the value past the two outputs.
        value.clamp(p0.y.min(p1.y), p0.y.max(p1.y)) as f32
    }

    /// Tangents after Fritsch & Carlson: the mean of the two neighbouring slopes (zero where they differ in sign), then
    /// limited so that alpha^2 + beta^2 <= 9 in every segment, which keeps the cubic monotone.
    fn tangents_of(points: &[CurvePoint]) -> Vec<f64> {
        let count = points.len();
        let slopes: Vec<f64> = points
            .windows(2)
            .map(|pair| (pair[1].y - pair[0].y) / (pair[1].x - pair[0].x))
            .collect();
        let mut tangents = vec![0.0; count];
        tangents[0] = slopes[0];
        tangents[count - 1] = slopes[count - 2];
        for index in 1..count - 1 {
            let (before, after) = (slopes[index - 1], slopes[index]);
            tangents[index] = if before * after > 0.0 {
                (before + after) / 2.0
            } else {
                0.0
            };
        }
        for (index, &slope) in slopes.iter().enumerate() {
            if slope == 0.0 {
                tangents[index] = 0.0;
                tangents[index + 1] = 0.0;
                continue;
            }
            let alpha = tangents[index] / slope;
            let beta = tangents[index + 1] / slope;
            let length = (alpha * alpha + beta * beta).sqrt();
            if length > 3.0 {
                tangents[index] = 3.0 * alpha / length * slope;
                tangents[index + 1] = 3.0 * beta / length * slope;
            }
        }
        tangents
    }
}

/// Strength of the three S-curve presets, as the share of the way to the corner that the shadow and highlight point
/// move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveStrength {
    Light,
    Medium,
    Strong,
}

impl CurveStrength {
    pub fn value(self) -> f64 {
        match self {
            CurveStrength::Light => 0.15,
            CurveStrength::Medium => 0.3,
            CurveStrength::Strong => 0.5,
        }
    }
}

/// What an editor needs to change a curve point by point. Pure functions on values, so every front end hits, inserts,
/// moves and deletes the same way; a view only draws and forwards pointer and keys.
impl ToneCurve {
    /// Two neighbouring inputs stay at least this far apart, so a point cannot be dragged onto or past its neighbour.
    pub const MINIMUM_POINT_GAP: f64 = 0.001;

    /// The point nearest to (`x`, `y`) within `radius` (both in curve units, 0...1), or `None` if none is that close. The
    /// distance is measured in the plane of the plot, so `radius` is the same on both axes.
    pub fn point_index_near(&self, x: f64, y: f64, radius: f64) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (index, point) in self.points.iter().enumerate() {
            let distance = ((point.x - x).powi(2) + (point.y - y).powi(2)).sqrt();
            if distance <= radius && distance < best.map_or(f64::INFINITY, |(_, nearest)| nearest) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, _)| index)
    }

    /// Whether the curve itself passes within `tolerance` (curve units) of (`x`, `y`) vertically.
    pub fn is_near_curve(&self, x: f64, y: f64, tolerance: f64) -> bool {
        (f64::from(self.value_at(x as f32)) - y).abs() <= tolerance
    }

    /// The curve with a new point at input `x` on the curve (its output is what the curve gives there), and the index of
    /// that point. `None` when the curve already has 16 points or `x` lies closer than `MINIMUM_POINT_GAP` to a point.
    pub fn inserting_point_at_input(&self, x: f64) -> Option<(ToneCurve, usize)> {
        if self.points.len() >= *Self::POINT_COUNT.end() {
            return None;
        }
        let x = x.clamp(0.0, 1.0);
        if self
            .points
            .iter()
            .any(|point| (point.x - x).abs() < Self::MINIMUM_POINT_GAP)
        {
            return None;
        }
        let y = f64::from(self.value_at(x as f32)).clamp(0.0, 1.0);
        let mut inserted = self.points.clone();
        let index = inserted
            .iter()
            .position(|point| point.x > x)
            .unwrap_or(inserted.len());
        inserted.insert(index, CurvePoint { x, y });
        ToneCurve::new(inserted).ok().map(|curve| (curve, index))
    }

    /// The curve without point `index`; `None` when only two points are left or the index does not exist.
    pub fn removing_point(&self, index: usize) -> Option<ToneCurve> {
        if index >= self.points.len() || self.points.len() <= *Self::POINT_COUNT.start() {
            return None;
        }
        let mut rest = self.points.clone();
        rest.remove(index);
        ToneCurve::new(rest).ok()
    }

    /// The curve with point `index` moved to (`x`, `y`). Both are clamped to 0...1, and the input is held between the
    /// neighbours (`MINIMUM_POINT_GAP` from each), so the inputs stay strictly ascending. `None` for a missing index.
    pub fn moving_point(&self, index: usize, x: f64, y: f64) -> Option<ToneCurve> {
        if index >= self.points.len() {
            return None;
        }
        let lower = if index > 0 {
            self.points[index - 1].x + Self::MINIMUM_POINT_GAP
        } else {
            0.0
        };
        let upper = if index < self.points.len() - 1 {
            self.points[index + 1].x - Self::MINIMUM_POINT_GAP
        } else {
            1.0
        };
        let mut moved = self.points.clone();
        moved[index] = CurvePoint {
            x: x.clamp(lower, upper.max(lower)),
            y: y.clamp(0.0, 1.0),
        };
        ToneCurve::new(moved).ok()
    }

    /// The curve with point `index` nudged by (`dx`, `dy`), for the arrow keys; same limits as `moving_point`.
    pub fn stepping_point(&self, index: usize, dx: f64, dy: f64) -> Option<ToneCurve> {
        let point = self.points.get(index)?;
        self.moving_point(index, point.x + dx, point.y + dy)
    }
}

/// The curves of one curve parameter, assigned to the channels they act on: `master` for the luminance and for all
/// channels alike (and for a mono image), `red`, `green` and `blue` for the single channels. `pivot` is the input level
/// the S-curve presets turn around.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToneCurveSet {
    pub master: ToneCurve,
    pub red: ToneCurve,
    pub green: ToneCurve,
    pub blue: ToneCurve,
    pub pivot: f64,
}

impl ToneCurveSet {
    /// Every curve a gentle S-curve around `pivot`.
    pub fn s_curves(pivot: f64, strength: f64) -> ToneCurveSet {
        let curve = ToneCurve::s_curve(pivot, strength);
        ToneCurveSet {
            master: curve.clone(),
            red: curve.clone(),
            green: curve.clone(),
            blue: curve,
            pivot,
        }
    }

    /// What a curve parameter starts as: a light S-curve around the default pivot.
    pub fn start() -> ToneCurveSet {
        ToneCurveSet::s_curves(ToneCurve::DEFAULT_PIVOT, ToneCurve::LIGHT_STRENGTH)
    }

    /// A preset of fixed strength around the current pivot, replacing every curve.
    pub fn applying_preset(&self, strength: CurveStrength) -> ToneCurveSet {
        ToneCurveSet::s_curves(self.pivot, strength.value())
    }

    /// The same curves with the pivot placed where the image's background ends (`ImageBuffer::auto_curve_pivot`); the
    /// curves themselves are rebuilt as a light S-curve around it.
    pub fn with_pivot(&self, pivot: f64) -> ToneCurveSet {
        ToneCurveSet::s_curves(pivot, CurveStrength::Light.value())
    }

    /// The curve of `channel`.
    pub fn curve(&self, channel: CurveChannel) -> &ToneCurve {
        match channel {
            CurveChannel::Master => &self.master,
            CurveChannel::Red => &self.red,
            CurveChannel::Green => &self.green,
            CurveChannel::Blue => &self.blue,
        }
    }

    /// The set with the curve of `channel` set back to the straight line.
    pub fn resetting(&self, channel: CurveChannel) -> ToneCurveSet {
        let mut result = self.clone();
        let identity = ToneCurve::identity();
        match channel {
            CurveChannel::Master => result.master = identity,
            CurveChannel::Red => result.red = identity,
            CurveChannel::Green => result.green = identity,
            CurveChannel::Blue => result.blue = identity,
        }
        result
    }
}

/// Which curve of a [`ToneCurveSet`] an editor works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveChannel {
    Master,
    Red,
    Green,
    Blue,
}

impl ImageBuffer {
    /// Robust scale factor of a MAD, as in the background estimation of the other modules.
    const MAD_TO_SIGMA: f32 = 1.4826;
    /// How many robust sigmas above the background median the automatic pivot lies.
    const AUTO_PIVOT_SIGMAS: f32 = 3.0;

    /// The input level an S-curve should turn around: just above the background, the median of the luminance (the
    /// channel itself for a mono image) plus a few robust sigmas (1.4826 * MAD), kept inside `ToneCurve::PIVOT_RANGE`. An
    /// image without a usable value gives the default pivot.
    pub fn auto_curve_pivot(&self) -> f64 {
        let luminance: Vec<f32> = if self.channel_count() == 3 {
            let weights = Self::LUMINANCE_WEIGHTS;
            let count = self.pixels_per_channel();
            let pixels = self.pixels();
            (0..count)
                .map(|index| {
                    weights.0 * pixels[index]
                        + weights.1 * pixels[count + index]
                        + weights.2 * pixels[2 * count + index]
                })
                .collect()
        } else {
            self.pixels().to_vec()
        };
        if luminance.iter().all(|value| value.is_nan()) {
            return ToneCurve::DEFAULT_PIVOT;
        }
        let Ok(plane) = ImageBuffer::new(luminance.len(), 1, 1, luminance) else {
            return ToneCurve::DEFAULT_PIVOT;
        };
        let statistics = plane.channel_statistics()[0];
        if !statistics.median.is_finite() || !statistics.mad.is_finite() {
            return ToneCurve::DEFAULT_PIVOT;
        }
        let pivot = f64::from(
            statistics.median + Self::AUTO_PIVOT_SIGMAS * Self::MAD_TO_SIGMA * statistics.mad,
        );
        pivot.clamp(
            *ToneCurve::PIVOT_RANGE.start(),
            *ToneCurve::PIVOT_RANGE.end(),
        )
    }

    /// The image with `curve` applied to every sample (NaN stays NaN). The identity curve returns the image as is.
    pub fn applying_curve(&self, curve: &ToneCurve) -> ImageBuffer {
        let mut result = self.clone();
        if curve.is_identity() {
            return result;
        }
        for value in result.pixels_mut() {
            *value = curve.value_at(*value);
        }
        result
    }

    /// The color image with one curve per channel (red, green, blue); a mono image takes the first. An error unless
    /// there is one curve per channel.
    pub fn applying_curves(&self, curves: &[ToneCurve]) -> Result<ImageBuffer, ImageError> {
        if curves.len() != self.channel_count() {
            return Err(ImageError::CurveCount {
                expected: self.channel_count(),
                actual: curves.len(),
            });
        }
        let mut result = self.clone();
        for (channel, curve) in curves.iter().enumerate() {
            if curve.is_identity() {
                continue;
            }
            let range = self.channel_range(channel);
            for (value, original) in result.pixels_mut()[range.clone()]
                .iter_mut()
                .zip(&self.pixels()[range])
            {
                *value = curve.value_at(*original);
            }
        }
        Ok(result)
    }

    /// The color image with `curve` applied to its Rec. 709 luminance: `L' = f(L)`, all three channels scaled by
    /// `L' / L`, so the ratios between them (the color) stay. Where `L` is at or below `MINIMUM_COLOR_LUMINANCE` there is
    /// no color to keep and the pixel becomes the gray `f(L)`. A pixel with NaN in any channel stays as it is; an
    /// identity curve returns the image as is. Values are not clamped. An error for an image that is not RGB.
    pub fn applying_curve_to_luminance(
        &self,
        curve: &ToneCurve,
    ) -> Result<ImageBuffer, ImageError> {
        if self.channel_count() != 3 {
            return Err(ImageError::NeedsColorImage);
        }
        let mut result = self.clone();
        if curve.is_identity() {
            return Ok(result);
        }
        let weights = Self::LUMINANCE_WEIGHTS;
        let count = self.pixels_per_channel();
        let source = self.pixels();
        let pixels = result.pixels_mut();
        for index in 0..count {
            let (r, g, b) = (
                source[index],
                source[count + index],
                source[2 * count + index],
            );
            let own = weights.0 * r + weights.1 * g + weights.2 * b;
            if own.is_nan() {
                continue;
            }
            let target = curve.value_at(own);
            if own > Self::MINIMUM_COLOR_LUMINANCE {
                let factor = target / own;
                pixels[index] = r * factor;
                pixels[count + index] = g * factor;
                pixels[2 * count + index] = b * factor;
            } else {
                pixels[index] = target;
                pixels[count + index] = target;
                pixels[2 * count + index] = target;
            }
        }
        Ok(result)
    }
}
