//! Swift: `Trail.swift` and `TrailDetection.swift` (`Trail`, `TrailDetector`, `WorkingScale`, `ImageBuffer.maskingTrails`).
//!
//! Finds satellite and aircraft trails in one frame: straight, long, thin streaks. The line search is the Hough transformation
//! (Duda & Hart, "Use of the Hough transformation to detect lines and curves in pictures", *Communications of the ACM* 15, 1972).
//! The pipeline and its numbers are those of the Swift core (`.claude/architecture/stacking-run.md`, "Trail removal"); the float
//! operations run in the same order, so the trails equal Swift's.
// `!(a > b)` is not `a <= b` for NaN: pixels without data (NaN) must fail every test the way they do in Swift.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use stack_core::{BackgroundGrid, ImageBuffer, StarDetector};

/// A stretch of a trail's line that is lit, from one end to the other (Swift: `Trail.Segment`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrailSegment {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl TrailSegment {
    pub fn length(&self) -> f64 {
        (self.x1 - self.x0).hypot(self.y1 - self.y0)
    }
}

/// A straight, long, thin streak in one frame (a satellite or an aircraft) as [`TrailDetector`] finds it: the line, the stretches
/// of it that are really lit, and how wide it is.
///
/// The line is in Hough's normal form: the points with `x*cos(theta) + y*sin(theta) = rho`, in buffer pixels with the center of
/// pixel (i, j) at (i, j) and y pointing down, `theta` in `0..pi` (`rho` may be negative). The direction along the line is
/// `(-sin(theta), cos(theta))`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trail {
    pub theta: f64,
    pub rho: f64,
    /// The lit stretches in the order they are found, never shorter than the detector's minimum length.
    pub segments: Vec<TrailSegment>,
    /// Full width at half maximum across the line, in pixels.
    pub width: f64,
}

impl Trail {
    /// The angle of the line itself against the x axis, in degrees, `0..180` (y pointing down, so 45 runs from the top left to
    /// the bottom right).
    pub fn direction(&self) -> f64 {
        let mut degrees = (self.theta + std::f64::consts::FRAC_PI_2) * 180.0 / std::f64::consts::PI;
        if degrees >= 180.0 {
            degrees -= 180.0;
        }
        degrees
    }

    /// The summed length of the lit stretches.
    pub fn length(&self) -> f64 {
        self.segments
            .iter()
            .fold(0.0, |sum, segment| sum + segment.length())
    }

    /// Distance of a point from the (infinite) line.
    pub fn distance(&self, x: f64, y: f64) -> f64 {
        (x * self.theta.cos() + y * self.theta.sin() - self.rho).abs()
    }

    /// Whether `other` is the same line seen again, e.g. in the next frame of an aligned stack: every end of this trail's segments
    /// is within `tolerance` pixels of the other line, and at least half of this trail's length lies along a lit stretch of the
    /// other.
    pub fn coincides(&self, other: &Trail, tolerance: f64) -> bool {
        let (c, s) = (other.theta.cos(), other.theta.sin());
        // Position along the other line's direction.
        let along = |x: f64, y: f64| -s * x + c * y;
        let mut overlap = 0.0;
        for segment in &self.segments {
            if other.distance(segment.x0, segment.y0) > tolerance
                || other.distance(segment.x1, segment.y1) > tolerance
            {
                return false;
            }
            let (a, b) = (along(segment.x0, segment.y0), along(segment.x1, segment.y1));
            let (low, high) = (a.min(b), a.max(b));
            for lit in &other.segments {
                let (p, q) = (along(lit.x0, lit.y0), along(lit.x1, lit.y1));
                overlap += (high.min(p.max(q)) - low.max(p.min(q))).max(0.0);
            }
        }
        let length = self.length();
        length > 0.0 && overlap >= 0.5 * length
    }

    /// Half of the strip [`masking_trails`] blanks: the measured width plus a margin, 1.5 x width + 2 pixels across.
    pub fn mask_half_width(&self) -> f64 {
        (1.5 * self.width + 2.0) / 2.0
    }
}

/// `image` with the pixels of the trails set to NaN, in every channel: a strip of [`Trail::mask_half_width`] on each side of the
/// line, along the lit segments only, rounded off at their ends by the same amount. NaN is what the integration ignores, so the
/// frame simply contributes nothing there. Pixels that are NaN already stay so (Swift: `ImageBuffer.maskingTrails`).
pub fn masking_trails(image: &ImageBuffer, trails: &[Trail]) -> ImageBuffer {
    masked_by_trails(image, trails).0
}

/// [`masking_trails`] and how many pixel positions it blanked, the ones that were NaN before not counted
/// (Swift: `ImageBuffer.maskedByTrails`).
pub fn masked_by_trails(image: &ImageBuffer, trails: &[Trail]) -> (ImageBuffer, usize) {
    if trails.is_empty() {
        return (image.clone(), 0);
    }
    let mut result = image.clone();
    let (width, height) = (image.width(), image.height());
    let count = image.pixels_per_channel();
    let channel_count = image.channel_count();
    let mut blanked = 0;
    let pixels = result.pixels_mut();
    for trail in trails {
        let (c, s) = (trail.theta.cos(), trail.theta.sin());
        let half = trail.mask_half_width();
        for segment in &trail.segments {
            // Position along the direction (-s, c) of the segment's ends, padded by the strip's half width.
            let a = -s * segment.x0 + c * segment.y0;
            let b = -s * segment.x1 + c * segment.y1;
            let (low, high) = (a.min(b) - half, a.max(b) + half);
            // The rows the padded strip can touch: its four corners.
            let mut top = f64::INFINITY;
            let mut bottom = f64::NEG_INFINITY;
            for along in [low, high] {
                for across in [-half, half] {
                    let y = trail.rho * s + along * c + across * s;
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
            }
            if !top.is_finite() || !bottom.is_finite() {
                continue;
            }
            let first_row = (0.0_f64).max((height as f64).min(top.floor())) as i64;
            let last_row = (-1.0_f64).max(((height - 1) as f64).min(bottom.ceil())) as i64;
            if first_row > last_row {
                continue;
            }
            for y in first_row..=last_row {
                // Across the strip: |c*x + s*y - rho| <= half; along it: low <= -s*x + c*y <= high; both linear in x.
                let (mut left, mut right) = (f64::NEG_INFINITY, f64::INFINITY);
                let yy = y as f64;
                if c.abs() > 1e-9 {
                    let a = (trail.rho - s * yy - half) / c;
                    let b = (trail.rho - s * yy + half) / c;
                    left = left.max(a.min(b));
                    right = right.min(a.max(b));
                } else if (s * yy - trail.rho).abs() > half {
                    continue;
                }
                if s.abs() > 1e-9 {
                    let a = (c * yy - high) / s;
                    let b = (c * yy - low) / s;
                    left = left.max(a.min(b));
                    right = right.min(a.max(b));
                } else if c * yy < low || c * yy > high {
                    continue;
                }
                if !(left <= right) {
                    continue;
                }
                let first = (0.0_f64).max((width as f64).min(left.ceil())) as i64;
                let last = (-1.0_f64).max(((width - 1) as f64).min(right.floor())) as i64;
                if first > last {
                    continue;
                }
                for x in first..=last {
                    let index = y as usize * width + x as usize;
                    if !pixels[index].is_nan() {
                        blanked += 1;
                    }
                    for channel in 0..channel_count {
                        pixels[channel * count + index] = f32::NAN;
                    }
                }
            }
        }
    }
    (result, blanked)
}

/// Finds satellite and aircraft trails in one frame (Swift: `TrailDetector`). A pure function of the image.
///
/// 1. **Luminance** at a reduced working size: a mono image as it is, RGB as the mean of its channels, shrunk by the smallest
///    whole factor that brings the longer side to `max_working_dimension` (every pixel the mean of a box, NaN ignored).
/// 2. **Background** per 32-pixel tile as median and 1.4826 * MAD, interpolated between the tiles like in `StarDetector`; a
///    pixel above background + `detection_sigma` * sigma is lit.
/// 3. **Stars** found by `StarDetector` are blanked out with a margin of 1.5 x FWHM + 2 pixels.
/// 4. **Accumulator** over rho in whole pixels and theta in steps of pi / (pi * diagonal / 2). Local maxima with enough votes are
///    the candidates.
/// 5. **Check along the line**: sampled every pixel, gaps of up to `max_gap` samples bridged, samples on star margins or NaN
///    neither count nor break the run; a run is a trail segment only if it is long enough, at least half of it is known and
///    `min_fill` of the known samples are lit.
/// 6. **Refinement in the full frame**: the cross profile averaged over the lit segments gives the line to a fraction of a pixel
///    and the width as its full width at half maximum; a candidate with no ridge, or wider than 1/`min_aspect` of its length, is
///    dropped.
///
/// A line that is in every frame of a stack at the same place looks like a trail in each frame; telling that apart needs the
/// other frames (`TrailRemovalStep`).
#[derive(Debug, Clone, PartialEq)]
pub struct TrailDetector {
    /// Threshold above the local background in units of the local noise sigma.
    pub detection_sigma: f32,
    /// The least length of a lit segment as a share of the image diagonal.
    pub min_length_fraction: f64,
    /// ...but never shorter than this many pixels of the working copy.
    pub min_length_pixels: f64,
    /// The share of the known samples of a segment that has to be lit.
    pub min_fill: f64,
    /// Unlit samples in a row that still belong to the same segment; a sample is one pixel of the working copy.
    pub max_gap: usize,
    /// A streak whose length is less than this many times its width is not a trail.
    pub min_aspect: f64,
    /// The longer side of the copy the line is searched in; a bigger frame is shrunk by a whole factor.
    pub max_working_dimension: usize,
    pub max_trails: usize,
}

impl Default for TrailDetector {
    fn default() -> TrailDetector {
        TrailDetector {
            detection_sigma: 3.0,
            min_length_fraction: 0.1,
            min_length_pixels: 32.0,
            min_fill: 0.6,
            max_gap: 3,
            min_aspect: 15.0,
            max_working_dimension: 1024,
            max_trails: 8,
        }
    }
}

impl TrailDetector {
    /// The trails of `image`, the longest first. NaN is ignored, so the empty border of an aligned frame disturbs nothing. Nothing
    /// for a `detection_sigma` that is not positive or a `max_working_dimension` under 64 (Swift refuses those when the detector
    /// is made).
    pub fn detect(&self, image: &ImageBuffer) -> Vec<Trail> {
        if self.max_trails == 0
            || image.width().min(image.height()) < 32
            || !(self.detection_sigma > 0.0)
            || self.max_working_dimension < 64
        {
            return Vec::new();
        }
        let factor = image
            .width()
            .max(image.height())
            .div_ceil(self.max_working_dimension)
            .max(1);
        let Some(scene) = TrailScene::new(image, factor, self.detection_sigma) else {
            return Vec::new();
        };
        let found = scene.lines(
            self.min_length_fraction,
            self.min_length_pixels,
            self.min_fill,
            self.max_gap,
            self.max_trails,
        );
        let measurement = TrailMeasurement { image, factor };
        let mut trails: Vec<Trail> = found
            .iter()
            .filter_map(|line| measurement.trail(line, self.min_aspect))
            .collect();
        trails.sort_by(|a, b| b.length().total_cmp(&a.length()));
        // Candidates a bin or two apart end up on the same ridge once they are measured in the full frame: the longest stays.
        let mut kept: Vec<Trail> = Vec::new();
        for trail in trails {
            if !kept
                .iter()
                .any(|other| trail.coincides(other, 3.0_f64.max(other.width)))
            {
                kept.push(trail);
            }
        }
        kept
    }
}

// MARK: - Geometry

/// A line in Hough's normal form with its direction cached: the points `rho*n + s*d`, `n = (cos t, sin t)`, `d = (-sin t, cos t)`.
#[derive(Debug, Clone, Copy)]
struct Line {
    theta: f64,
    rho: f64,
    c: f64,
    s: f64,
}

impl Line {
    fn new(theta: f64, rho: f64) -> Line {
        Line {
            theta,
            rho,
            c: theta.cos(),
            s: theta.sin(),
        }
    }

    fn point(&self, along: f64) -> (f64, f64) {
        (
            self.rho * self.c - along * self.s,
            self.rho * self.s + along * self.c,
        )
    }

    fn along(&self, x: f64, y: f64) -> f64 {
        -self.s * x + self.c * y
    }

    fn distance(&self, x: f64, y: f64) -> f64 {
        (self.c * x + self.s * y - self.rho).abs()
    }
}

/// A line found at the working scale with the stretches along it that are lit (positions `s`, `(low, high)`).
struct FoundLine {
    line: Line,
    runs: Vec<(f64, f64)>,
}

// MARK: - Working scale

/// Where the working copy sits in the full frame. A pixel of the copy is the mean of a box of `factor` x `factor` pixels, so
/// working pixel (x, y) covers the full-frame pixels from factor*x to factor*x + factor - 1 and its center is at
/// factor*x + (factor - 1)/2.
pub struct WorkingScale;

impl WorkingScale {
    /// A point of the working copy in full-frame coordinates (centers of pixels at integer coordinates in both).
    pub fn full_frame_point(x: f64, y: f64, factor: usize) -> (f64, f64) {
        let (scale, shift) = (factor as f64, (factor - 1) as f64 / 2.0);
        (scale * x + shift, scale * y + shift)
    }

    /// The line `x*cos(theta) + y*sin(theta) = rho` of the working copy in the full frame: same direction,
    /// `rho' = factor*rho + shift*(cos(theta) + sin(theta))`.
    pub fn full_frame_line(theta: f64, rho: f64, factor: usize) -> (f64, f64) {
        let (scale, shift) = (factor as f64, (factor - 1) as f64 / 2.0);
        (theta, scale * rho + shift * (theta.cos() + theta.sin()))
    }
}

const EMPTY: u8 = 0;
const LIT: u8 = 1;
/// NaN, or the margin of a star.
const UNKNOWN: u8 = 2;
/// The most pixels that vote; a frame with more lit pixels (nebulosity) votes with its brightest.
const MAX_VOTERS: usize = 60_000;
/// How many accumulator maxima are looked at.
const MAX_CANDIDATES: usize = 64;
/// The share of a run's samples that has to be known (lit or empty): a run that is mostly the margins of stars and NaN is a chain
/// of stars, and what little lies between says nothing about a line.
const MIN_KNOWN_SHARE: f64 = 0.5;

/// The frame as the line search sees it: every pixel lit, unlit or unknown, and the lit ones as voters.
struct TrailScene {
    width: usize,
    height: usize,
    states: Vec<u8>,
    voter_x: Vec<f32>,
    voter_y: Vec<f32>,
}

impl TrailScene {
    /// `None` when no tile has usable pixels.
    fn new(image: &ImageBuffer, factor: usize, detection_sigma: f32) -> Option<TrailScene> {
        let (luminance, width, height) = Self::luminance(image, factor);
        let grid = BackgroundGrid::new(&luminance, width, height, 32, detection_sigma)?;
        let mut states = vec![EMPTY; width * height];
        let mut lit: Vec<(usize, f32)> = Vec::new();
        for y in 0..height {
            let row = grid.row(y);
            for x in 0..width {
                let index = y * width + x;
                let value = luminance[index];
                if value.is_nan() {
                    states[index] = UNKNOWN;
                } else {
                    let excess = value - grid.threshold(x, row);
                    if excess > 0.0 {
                        states[index] = LIT;
                        lit.push((index, excess));
                    }
                }
            }
        }

        // Next to an empty border the background is only a guess (a tile without data takes the average of the others, and the
        // tiles around it are interpolated towards it): what stands out there is the border's edge, not a trail.
        let tiles_x = grid.tiles_x();
        for tile_y in 0..grid.tiles_y() {
            for tile_x in 0..tiles_x {
                if !grid.is_borrowed(tile_y * tiles_x + tile_x) {
                    continue;
                }
                for y in (tile_y.saturating_sub(1) * 32)..((tile_y + 2) * 32).min(height) {
                    for x in (tile_x.saturating_sub(1) * 32)..((tile_x + 2) * 32).min(width) {
                        states[y * width + x] = UNKNOWN;
                    }
                }
            }
        }

        // Stars, with a margin, are neither lit nor empty: they are somebody else's.
        let working = ImageBuffer::new(width, height, 1, luminance).ok()?;
        let detector = StarDetector {
            detection_sigma: 5.0,
            max_stars: 10_000,
            tile_size: 32,
            ..StarDetector::default()
        };
        for star in detector.detect(&working) {
            let radius = 1.5 * f64::from(star.fwhm) + 2.0;
            let first_y = ((star.y - radius).floor() as i64).max(0);
            let last_y = ((star.y + radius).ceil() as i64).min(height as i64 - 1);
            let first_x = ((star.x - radius).floor() as i64).max(0);
            let last_x = ((star.x + radius).ceil() as i64).min(width as i64 - 1);
            if first_y > last_y || first_x > last_x {
                continue;
            }
            for y in first_y..=last_y {
                for x in first_x..=last_x {
                    let (dx, dy) = (x as f64 - star.x, y as f64 - star.y);
                    if dx * dx + dy * dy <= radius * radius {
                        states[y as usize * width + x as usize] = UNKNOWN;
                    }
                }
            }
        }

        let mut voters: Vec<(usize, f32)> = lit
            .into_iter()
            .filter(|(index, _)| states[*index] == LIT)
            .collect();
        if voters.len() > MAX_VOTERS {
            voters.sort_by(|a, b| b.1.total_cmp(&a.1));
            voters.truncate(MAX_VOTERS);
        }
        let (center_x, center_y) = ((width - 1) as f32 / 2.0, (height - 1) as f32 / 2.0);
        let voter_x = voters
            .iter()
            .map(|(index, _)| (index % width) as f32 - center_x)
            .collect();
        let voter_y = voters
            .iter()
            .map(|(index, _)| (index / width) as f32 - center_y)
            .collect();
        Some(TrailScene {
            width,
            height,
            states,
            voter_x,
            voter_y,
        })
    }

    /// The mean of the channels, shrunk by `factor` (each pixel the mean of the valid ones of its box; NaN where fewer than half
    /// are valid, or where a channel is NaN).
    fn luminance(image: &ImageBuffer, factor: usize) -> (Vec<f32>, usize, usize) {
        let (width, height, channels) = (image.width(), image.height(), image.channel_count());
        if factor == 1 && channels == 1 {
            return (image.pixels().to_vec(), width, height);
        }
        let (out_width, out_height) = (width.div_ceil(factor), height.div_ceil(factor));
        let mut result = vec![f32::NAN; out_width * out_height];
        let plane = width * height;
        let scale = 1.0 / channels as f32;
        let source = image.pixels();
        for block_y in 0..out_height {
            let rows = (block_y * factor)..((block_y + 1) * factor).min(height);
            for block_x in 0..out_width {
                let columns = (block_x * factor)..((block_x + 1) * factor).min(width);
                let mut sum = 0.0_f32;
                let mut valid = 0_usize;
                for y in rows.clone() {
                    for index in (y * width + columns.start)..(y * width + columns.end) {
                        let mut value = source[index];
                        if channels == 3 {
                            value =
                                (value + source[index + plane] + source[index + 2 * plane]) * scale;
                        }
                        if !value.is_nan() {
                            sum += value;
                            valid += 1;
                        }
                    }
                }
                if 2 * valid >= rows.len() * columns.len() {
                    result[block_y * out_width + block_x] = sum / valid as f32;
                }
            }
        }
        (result, out_width, out_height)
    }

    // MARK: Hough transformation

    /// The lines with a lit segment of at least the minimum length, the one with most votes first.
    fn lines(
        &self,
        min_length_fraction: f64,
        min_length_pixels: f64,
        min_fill: f64,
        max_gap: usize,
        max_trails: usize,
    ) -> Vec<FoundLine> {
        let diagonal = (self.width as f64).hypot(self.height as f64);
        let min_length = (min_length_fraction * diagonal).max(min_length_pixels);
        let min_votes = 6.max((0.35 * min_length) as usize);
        if !(min_length < diagonal) || self.voter_x.len() < min_votes {
            return Vec::new();
        }

        let theta_count = 180.max((std::f64::consts::PI * diagonal / 2.0).ceil() as usize);
        let half_rho = (diagonal / 2.0).ceil() as usize + 2;
        let rho_count = 2 * half_rho + 1;
        let theta_step = std::f64::consts::PI / theta_count as f64;
        let mut accumulator = vec![0_u16; theta_count * rho_count];
        let cosines: Vec<f32> = (0..theta_count)
            .map(|index| (index as f64 * theta_step).cos() as f32)
            .collect();
        let sines: Vec<f32> = (0..theta_count)
            .map(|index| (index as f64 * theta_step).sin() as f32)
            .collect();
        let offset = half_rho as f32 + 0.5;
        for voter in 0..self.voter_x.len() {
            let (x, y) = (self.voter_x[voter], self.voter_y[voter]);
            for theta in 0..theta_count {
                let bin = (x * cosines[theta] + y * sines[theta] + offset) as usize;
                let votes = &mut accumulator[theta * rho_count + bin];
                *votes = votes.wrapping_add(1);
            }
        }

        // Local maxima (within +-2 bins each way; of equal ones the first in raster order wins), most votes first.
        let mut peaks: Vec<(usize, usize, usize)> = Vec::new();
        for theta in 0..theta_count {
            for rho in 0..rho_count {
                let value = accumulator[theta * rho_count + rho];
                if usize::from(value) < min_votes {
                    continue;
                }
                let mut is_peak = true;
                'scan: for delta_theta in -2_i64..=2 {
                    let other_theta = theta as i64 + delta_theta;
                    if other_theta < 0 || other_theta >= theta_count as i64 {
                        continue;
                    }
                    for delta_rho in -2_i64..=2 {
                        let other_rho = rho as i64 + delta_rho;
                        if other_rho < 0
                            || other_rho >= rho_count as i64
                            || (delta_theta == 0 && delta_rho == 0)
                        {
                            continue;
                        }
                        let other =
                            accumulator[other_theta as usize * rho_count + other_rho as usize];
                        if other > value
                            || (other == value
                                && (delta_theta < 0 || (delta_theta == 0 && delta_rho < 0)))
                        {
                            is_peak = false;
                            break 'scan;
                        }
                    }
                }
                if is_peak {
                    peaks.push((usize::from(value), theta, rho));
                }
            }
        }
        // Most votes first, then the smaller theta, then the smaller rho.
        peaks.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        let (center_x, center_y) = (
            (self.width - 1) as f64 / 2.0,
            (self.height - 1) as f64 / 2.0,
        );
        let mut found: Vec<FoundLine> = Vec::new();
        for &(_, peak_theta, peak_rho) in peaks.iter().take(MAX_CANDIDATES) {
            if found.len() >= max_trails {
                break;
            }
            let theta = peak_theta as f64 * theta_step;
            let rho = (peak_rho as f64 - half_rho as f64)
                + center_x * theta.cos()
                + center_y * theta.sin();
            let candidate = Line::new(theta, rho);
            // Most maxima are neighbours of one that is already a trail: the line enters and leaves the frame at the same place.
            if let Some((low, high)) = self.extent(&candidate)
                && found.iter().any(|other| {
                    [low, (low + high) / 2.0, high].iter().all(|&along| {
                        let (x, y) = candidate.point(along);
                        other.line.distance(x, y) <= 5.0
                    })
                })
            {
                continue;
            }
            let line = self.best_line(&candidate, theta_step);
            let runs = self.lit_runs(&line, min_length, min_fill, max_gap);
            if runs.is_empty() {
                continue;
            }
            // The same streak seen from the next accumulator bin, or a ghost of it, lies on a line already found.
            let known = found.iter().any(|other| {
                runs.iter().all(|&(low, high)| {
                    [low, (low + high) / 2.0, high].iter().all(|&along| {
                        let (x, y) = line.point(along);
                        other.line.distance(x, y) <= 5.0
                    })
                })
            });
            if !known {
                found.push(FoundLine { line, runs });
            }
        }
        found
    }

    /// The line close to `line` with the most lit samples: the accumulator's bins are a pixel wide, a trail is better placed to a
    /// quarter of one.
    fn best_line(&self, line: &Line, theta_step: f64) -> Line {
        let mut best = *line;
        let mut best_count = self.lit_samples(line);
        for scale in [1.0_f64, 0.5, 0.25] {
            let center = best;
            for i in -2_i32..=2 {
                for j in -2_i32..=2 {
                    if i == 0 && j == 0 {
                        continue;
                    }
                    let candidate = Line::new(
                        center.theta + f64::from(i) * 0.5 * theta_step * scale,
                        center.rho + f64::from(j) * 0.5 * scale,
                    );
                    let count = self.lit_samples(&candidate);
                    if count > best_count {
                        best = candidate;
                        best_count = count;
                    }
                }
            }
        }
        best
    }

    // MARK: Along a line

    /// The positions `s` at which the line enters and leaves the frame; `None` if it misses it.
    fn extent(&self, line: &Line) -> Option<(f64, f64)> {
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        let (max_x, max_y) = ((self.width - 1) as f64, (self.height - 1) as f64);
        // x(s) = rho*cos t - s*sin t and y(s) = rho*sin t + s*cos t have to stay inside the frame.
        if line.s.abs() > 1e-12 {
            let (a, b) = (
                (line.rho * line.c - max_x) / line.s,
                (line.rho * line.c) / line.s,
            );
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        } else if !((0.0..=max_x).contains(&(line.rho * line.c))) {
            return None;
        }
        if line.c.abs() > 1e-12 {
            let (a, b) = (
                -line.rho * line.s / line.c,
                (max_y - line.rho * line.s) / line.c,
            );
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        } else if !((0.0..=max_y).contains(&(line.rho * line.s))) {
            return None;
        }
        (low <= high && low.is_finite() && high.is_finite()).then_some((low, high))
    }

    /// The state of a sample every pixel along the line inside the frame: lit if any of the three pixels across is lit, else
    /// unknown if one of them is, else empty. The first element is the position `s` of the first sample.
    fn samples(&self, line: &Line) -> (f64, Vec<u8>) {
        let Some((low, high)) = self.extent(line) else {
            return (0.0, Vec::new());
        };
        let count = (high - low).floor() as usize + 1;
        let mut result = vec![EMPTY; count];
        for (index, sample) in result.iter_mut().enumerate() {
            let (x, y) = line.point(low + index as f64);
            let mut saw_unknown = false;
            let mut is_lit = false;
            for across in -1_i32..=1 {
                let pixel_x = (x + f64::from(across) * line.c).round() as i64;
                let pixel_y = (y + f64::from(across) * line.s).round() as i64;
                if pixel_x < 0
                    || pixel_y < 0
                    || pixel_x >= self.width as i64
                    || pixel_y >= self.height as i64
                {
                    saw_unknown = true;
                    continue;
                }
                match self.states[pixel_y as usize * self.width + pixel_x as usize] {
                    LIT => is_lit = true,
                    UNKNOWN => saw_unknown = true,
                    _ => {}
                }
            }
            *sample = if is_lit {
                LIT
            } else if saw_unknown {
                UNKNOWN
            } else {
                EMPTY
            };
        }
        (low, result)
    }

    fn lit_samples(&self, line: &Line) -> usize {
        self.samples(line)
            .1
            .iter()
            .filter(|&&state| state == LIT)
            .count()
    }

    /// The segments of the line: runs of samples that start and end lit, with no more than `max_gap` empty ones in a row inside,
    /// at least `min_length` long and `min_fill` lit.
    fn lit_runs(
        &self,
        line: &Line,
        min_length: f64,
        min_fill: f64,
        max_gap: usize,
    ) -> Vec<(f64, f64)> {
        let (start, states) = self.samples(line);
        let mut runs: Vec<(f64, f64)> = Vec::new();
        let mut first: Option<usize> = None;
        let mut last = 0_usize;
        let (mut lit, mut gap) = (0_usize, 0_usize);
        let close = |first: &mut Option<usize>,
                     last: usize,
                     lit: &mut usize,
                     gap: &mut usize,
                     runs: &mut Vec<(f64, f64)>| {
            if let Some(begin) = *first {
                let span = (last - begin + 1) as f64;
                // Stars and NaN are somebody else's: they are in the run but neither lit nor empty, so not in the share either.
                let known = states[begin..=last]
                    .iter()
                    .filter(|&&state| state != UNKNOWN)
                    .count() as f64;
                if span >= min_length
                    && known >= MIN_KNOWN_SHARE * span
                    && *lit as f64 >= min_fill * known
                {
                    runs.push((start + begin as f64, start + last as f64));
                }
            }
            *first = None;
            *lit = 0;
            *gap = 0;
        };
        for (index, &state) in states.iter().enumerate() {
            match state {
                LIT => {
                    if first.is_none() {
                        first = Some(index);
                    }
                    last = index;
                    lit += 1;
                    gap = 0;
                }
                UNKNOWN => {}
                _ => {
                    if first.is_some() {
                        gap += 1;
                        if gap > max_gap {
                            close(&mut first, last, &mut lit, &mut gap, &mut runs);
                        }
                    }
                }
            }
        }
        close(&mut first, last, &mut lit, &mut gap, &mut runs);
        runs
    }
}

// MARK: - Full frame

/// The ridge of a cross profile: where it is, how wide, how high.
struct Ridge {
    /// Offset of the ridge's center from the line, in pixels along the normal.
    center: f64,
    fwhm: f64,
    peak: f64,
}

/// A line end: the point it stands for in the full frame.
#[derive(Clone, Copy)]
struct End {
    from: (f64, f64),
    to: (f64, f64),
}

/// Places a line found at the working scale in the full frame and measures it there.
struct TrailMeasurement<'a> {
    image: &'a ImageBuffer,
    factor: usize,
}

impl TrailMeasurement<'_> {
    /// Half the width of the window across the line the profile is taken in, in pixels.
    fn reach(&self) -> usize {
        12 + 4 * self.factor
    }

    fn trail(&self, found: &FoundLine, min_aspect: f64) -> Option<Trail> {
        let scale = self.factor as f64;
        let reach = self.reach();
        let (mapped_theta, mapped_rho) =
            WorkingScale::full_frame_line(found.line.theta, found.line.rho, self.factor);
        let mut line = Line::new(mapped_theta, mapped_rho);
        let mut ends: Vec<End> = found
            .runs
            .iter()
            .map(|&(low, high)| {
                let (a, b) = (found.line.point(low), found.line.point(high));
                End {
                    from: WorkingScale::full_frame_point(a.0, a.1, self.factor),
                    to: WorkingScale::full_frame_point(b.0, b.1, self.factor),
                }
            })
            .collect();
        let mut measured: Option<Ridge> = None;
        // A second pass measures the line after the first has moved it.
        for pass in 0..2 {
            let intervals: Vec<(f64, f64)> = ends
                .iter()
                .map(|end| {
                    let (a, b) = (
                        line.along(end.from.0, end.from.1),
                        line.along(end.to.0, end.to.1),
                    );
                    (a.min(b) - scale / 2.0, a.max(b) + scale / 2.0)
                })
                .collect();
            let positions = Self::positions(&intervals);
            let ridge_found = (positions.len() >= 8)
                .then(|| self.profiles(&line, &positions))
                .flatten()
                .and_then(|profile| {
                    let ridge = profile.ridge()?;
                    (ridge.peak > 5.0 * profile.noise).then_some((profile, ridge))
                });
            let Some((profile, ridge)) = ridge_found else {
                if pass == 0 {
                    return None;
                }
                break;
            };
            // The corrected line, first order: rho' = rho + c - m*s and theta' = theta - m.
            let (offset, slope, along) = profile.correction(&ridge, &positions);
            measured = Some(ridge);
            if !(offset.abs() < reach as f64 / 2.0) {
                return None;
            }
            line = Line::new(line.theta - slope, line.rho + offset - slope * along);
            // The points the ends stand for stay where they are; only their positions along the new line change.
            for end in &mut ends {
                end.from = Self::project(end.from, &line);
                end.to = Self::project(end.to, &line);
            }
        }
        let ridge = measured?;
        if !(ridge.fwhm < (2 * reach - 8) as f64) {
            return None;
        }
        let width = ridge.fwhm.max(1.0);

        let mut segments: Vec<TrailSegment> = ends
            .iter()
            .map(|end| {
                let (a, b) = (
                    line.along(end.from.0, end.from.1),
                    line.along(end.to.0, end.to.1),
                );
                let (low, high) = (a.min(b) - scale / 2.0, a.max(b) + scale / 2.0);
                let (p, q) = (line.point(low), line.point(high));
                TrailSegment {
                    x0: p.0,
                    y0: p.1,
                    x1: q.0,
                    y1: q.1,
                }
            })
            .collect();
        segments.sort_by(|a, b| {
            a.x0.partial_cmp(&b.x0)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.y0.partial_cmp(&b.y0).unwrap_or(Ordering::Equal))
        });
        let longest = segments
            .iter()
            .map(TrailSegment::length)
            .fold(f64::NEG_INFINITY, f64::max);
        if !(longest >= min_aspect * width) {
            return None;
        }

        let (mut theta, mut rho) = (line.theta, line.rho);
        if theta < 0.0 {
            (theta, rho) = (theta + std::f64::consts::PI, -rho);
        }
        if theta >= std::f64::consts::PI {
            (theta, rho) = (theta - std::f64::consts::PI, -rho);
        }
        Some(Trail {
            theta,
            rho,
            segments,
            width,
        })
    }

    /// The foot of the perpendicular from `point` on `line`.
    fn project(point: (f64, f64), line: &Line) -> (f64, f64) {
        line.point(line.along(point.0, point.1))
    }

    /// Sample positions one pixel apart (farther apart for a very long trail, so there are at most about 4000).
    fn positions(intervals: &[(f64, f64)]) -> Vec<f64> {
        let total = intervals
            .iter()
            .fold(0.0, |sum, (low, high)| sum + (high - low));
        let step = 1.0_f64.max(total / 4000.0);
        let mut result = Vec::new();
        for &(low, high) in intervals {
            let mut position = low;
            while position <= high {
                result.push(position);
                position += step;
            }
        }
        result
    }

    /// The luminance across `line` at every position: a row of `2*reach + 1` values for each, NaN where the frame has no data.
    fn profiles(&self, line: &Line, positions: &[f64]) -> Option<Profiles> {
        let (width, height, channels) = (
            self.image.width(),
            self.image.height(),
            self.image.channel_count(),
        );
        let reach = self.reach();
        let plane = width * height;
        let columns = 2 * reach + 1;
        let pixels = self.image.pixels();
        let luminance = |index: usize| -> f32 {
            if channels == 1 {
                pixels[index]
            } else {
                (pixels[index] + pixels[index + plane] + pixels[index + 2 * plane]) / 3.0
            }
        };
        let mut rows = vec![f32::NAN; positions.len() * columns];
        for (row, &position) in positions.iter().enumerate() {
            let center = line.point(position);
            for column in 0..columns {
                let across = column as f64 - reach as f64;
                let (x, y) = (center.0 + across * line.c, center.1 + across * line.s);
                if !(x >= 0.0 && y >= 0.0 && x <= (width - 1) as f64 && y <= (height - 1) as f64) {
                    continue;
                }
                let (x0, y0) = ((x as usize).min(width - 2), (y as usize).min(height - 2));
                let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
                let corner = y0 * width + x0;
                let value = luminance(corner) * (1.0 - fx) * (1.0 - fy)
                    + luminance(corner + 1) * fx * (1.0 - fy)
                    + luminance(corner + width) * (1.0 - fx) * fy
                    + luminance(corner + width + 1) * fx * fy;
                rows[row * columns + column] = value;
            }
        }
        Profiles::new(rows, columns, reach)
    }
}

/// Cross profiles of a line, one row per position along it.
struct Profiles {
    rows: Vec<f32>,
    columns: usize,
    reach: usize,
    /// The sky across the line, a straight line through the outer columns of the mean profile (a gradient crosses the window).
    sky_offset: f64,
    sky_slope: f64,
    /// The scatter of the mean profile around that line away from the ridge, which tells a ridge from the noise.
    noise: f64,
}

impl Profiles {
    fn new(rows: Vec<f32>, columns: usize, reach: usize) -> Option<Profiles> {
        let mut profiles = Profiles {
            rows,
            columns,
            reach,
            sky_offset: 0.0,
            sky_slope: 0.0,
            noise: 0.0,
        };
        let mean = profiles.mean_profile(0..(profiles.rows.len() / columns))?;
        let min_distance = (0.6 * reach as f64).ceil() as i64;
        let outer: Vec<usize> = (0..mean.len())
            .filter(|&index| {
                (index as i64 - reach as i64).abs() >= min_distance && !mean[index].is_nan()
            })
            .collect();
        if outer.len() < 6 {
            return None;
        }
        // Least squares through the outer columns: value = offset + slope * (column - reach).
        let n = outer.len() as f64;
        let offset_of = |index: usize| index as f64 - reach as f64;
        let sum_x = outer.iter().fold(0.0, |sum, &index| sum + offset_of(index));
        let sum_y = outer.iter().fold(0.0, |sum, &index| sum + mean[index]);
        let sum_xx = outer.iter().fold(0.0, |sum, &index| {
            let d = index as i64 - reach as i64;
            sum + (d * d) as f64
        });
        let sum_xy = outer
            .iter()
            .fold(0.0, |sum, &index| sum + offset_of(index) * mean[index]);
        let spread = n * sum_xx - sum_x * sum_x;
        profiles.sky_slope = if spread > 1e-9 {
            (n * sum_xy - sum_x * sum_y) / spread
        } else {
            0.0
        };
        profiles.sky_offset = (sum_y - profiles.sky_slope * sum_x) / n;
        let residuals: Vec<f64> = outer
            .iter()
            .map(|&index| (mean[index] - profiles.sky(index)).abs())
            .collect();
        profiles.noise = (1.4826 * Self::median(&residuals)).max(1e-9);
        Some(profiles)
    }

    fn sky(&self, column: usize) -> f64 {
        self.sky_offset + self.sky_slope * (column as f64 - self.reach as f64)
    }

    /// The mean over the rows in `range`, per column; NaN where fewer than a third of the rows have a value.
    fn mean_profile(&self, range: std::ops::Range<usize>) -> Option<Vec<f64>> {
        let columns = self.columns;
        let mut sum = vec![0.0_f64; columns];
        let mut count = vec![0_usize; columns];
        for row in range.clone() {
            for column in 0..columns {
                let value = self.rows[row * columns + column];
                if !value.is_nan() {
                    sum[column] += f64::from(value);
                    count[column] += 1;
                }
            }
        }
        if range.is_empty() {
            return None;
        }
        let least = 3.max(range.len() / 3);
        Some(
            (0..columns)
                .map(|column| {
                    if count[column] >= least {
                        sum[column] / count[column] as f64
                    } else {
                        f64::NAN
                    }
                })
                .collect(),
        )
    }

    /// The mean profile over all rows without the sky (missing values as 0).
    fn excess(&self) -> Vec<f64> {
        self.mean_profile(0..(self.rows.len() / self.columns))
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(column, value)| {
                if value.is_nan() {
                    0.0
                } else {
                    value - self.sky(column)
                }
            })
            .collect()
    }

    /// The tallest bump of the profile and its full width at half maximum, read off the unsmoothed profile; `None` if there is
    /// none or it reaches the edge of the window.
    fn ridge(&self) -> Option<Ridge> {
        let profile = self.excess();
        let columns = self.columns;
        if profile.len() != columns {
            return None;
        }
        let mut peak: Option<usize> = None;
        let mut best = f64::NEG_INFINITY;
        for index in 2..(columns - 2) {
            let smoothed = (profile[index - 1] + 2.0 * profile[index] + profile[index + 1]) / 4.0;
            if smoothed > best {
                best = smoothed;
                peak = Some(index);
            }
        }
        let peak = peak?;
        let height = profile[peak - 1].max(profile[peak]).max(profile[peak + 1]);
        if !(height > 0.0) {
            return None;
        }
        let half = height / 2.0;
        let mut left = peak;
        while left > 0 && profile[left] >= half {
            left -= 1;
        }
        let mut right = peak;
        while right < columns - 1 && profile[right] >= half {
            right += 1;
        }
        if !(profile[left] < half && profile[right] < half) {
            return None;
        }
        let left_edge = left as f64 + (half - profile[left]) / (profile[left + 1] - profile[left]);
        let right_edge =
            right as f64 - (half - profile[right]) / (profile[right - 1] - profile[right]);
        Some(Ridge {
            center: (left_edge + right_edge) / 2.0 - self.reach as f64,
            fwhm: right_edge - left_edge,
            peak: height,
        })
    }

    /// How the ridge's center drifts along the line: its centroid in four consecutive parts of the rows, fitted by a line against
    /// the position along the line. Returns `(offset, slope, along)`: the center at position `along`, the drift per pixel; without
    /// enough parts to fit, the slope is 0.
    fn correction(&self, ridge: &Ridge, positions: &[f64]) -> (f64, f64, f64) {
        let count = self.rows.len() / self.columns;
        let window = 2.5_f64.max(1.2 * ridge.fwhm);
        let mut points: Vec<(f64, f64)> = Vec::new();
        for part in 0..4 {
            let range = (part * count / 4)..((part + 1) * count / 4);
            if range.len() < 4 {
                continue;
            }
            let Some(mean) = self.mean_profile(range.clone()) else {
                continue;
            };
            let (mut weights, mut moment) = (0.0, 0.0);
            for (column, &value) in mean.iter().enumerate() {
                if value.is_nan() {
                    continue;
                }
                let across = column as f64 - self.reach as f64;
                if !((across - ridge.center).abs() <= window) {
                    continue;
                }
                let weight = (value - self.sky(column)).max(0.0);
                weights += weight;
                moment += weight * across;
            }
            if !(weights > 0.0) {
                continue;
            }
            let along_sum = range.clone().fold(0.0, |sum, row| sum + positions[row]);
            points.push((along_sum / range.len() as f64, moment / weights));
        }
        let along = positions.iter().fold(0.0, |sum, value| sum + value) / positions.len() as f64;
        if points.len() < 3 {
            return (ridge.center, 0.0, along);
        }
        let n = points.len() as f64;
        let mean_along = points.iter().fold(0.0, |sum, p| sum + p.0) / n;
        let mean_center = points.iter().fold(0.0, |sum, p| sum + p.1) / n;
        let spread = points
            .iter()
            .fold(0.0, |sum, p| sum + (p.0 - mean_along) * (p.0 - mean_along));
        if !(spread > 1e-9) {
            return (ridge.center, 0.0, along);
        }
        let slope = points
            .iter()
            .fold(0.0, |sum, p| sum + (p.0 - mean_along) * (p.1 - mean_center))
            / spread;
        (mean_center, slope, mean_along)
    }

    fn median(values: &[f64]) -> f64 {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        if sorted.len().is_multiple_of(2) {
            (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
        } else {
            sorted[sorted.len() / 2]
        }
    }
}
