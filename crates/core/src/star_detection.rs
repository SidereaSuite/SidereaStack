//! Swift: `StarDetection` (`Star`, `StarDetector`, `BackgroundGrid`).
// `!(a > b)` is not `a <= b` for NaN: pixels without data (NaN) must fail every test the way they do in Swift.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::borrow::Cow;

use crate::image_buffer::ImageBuffer;
use crate::parallel;
use crate::statistics::median;

/// One detected star. Coordinates are in buffer pixels with pixel (i, j)'s center at (i, j) and y pointing down, so a
/// star centered exactly on the top-left pixel reports (0, 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Star {
    pub x: f64,
    pub y: f64,
    /// Background-subtracted sum over the star's pixels (the wings below the detection threshold are not included).
    pub flux: f32,
    /// Background-subtracted value of the brightest pixel.
    pub peak: f32,
    /// Full width at half maximum in pixels, from the intensity-weighted second moments (see [`StarDetector`]).
    pub fwhm: f32,
    /// Ratio of the long to the short axis of the second-moment ellipse, `sqrt(major / minor)`; 1 = round.
    pub elongation: f32,
    /// Peak above the local background in units of the local noise sigma, the same sigma the detection threshold uses.
    /// Elongation is strongly noise-biased for faint stars, so grade roundness only from stars with a high SNR.
    pub snr: f32,
    /// Direction of the long axis of the second-moment ellipse in radians, `0 ..< pi`, measured from the +x axis towards
    /// +y (image rows run down, so this is clockwise on screen). A round star has no meaningful direction.
    pub angle: f32,
    /// True for a large, saturated star found with [`StarDetector::include_large_stars`]: its `fwhm` is the width that
    /// gives the mask disc of `StarMask` (`FWHM_MULTIPLE * fwhm`) the area of the star's group, and its `elongation` (1),
    /// `snr` (0) and `angle` (0) mean nothing.
    pub is_large: bool,
}

/// Finds the stars of one frame: sub-pixel position, brightness and FWHM. A pure function of the image, the basis for
/// alignment (matching star patterns between frames), grading frames by sharpness and color calibration.
///
/// Pipeline:
/// 1. **Luminance**: a mono image as it is, RGB as the mean of its channels. NaN (the empty border of an aligned frame)
///    is ignored everywhere.
/// 2. **Background and noise** per `tile_size` tile as median and 1.4826 * MAD, interpolated bilinearly between the tile
///    centers so a smooth gradient is followed instead of stepping at tile borders. The threshold of a pixel is
///    background + `detection_sigma` * noise.
/// 3. **Candidates**: 8-connected groups of pixels above the threshold.
/// 4. **Rejection** of groups that are not isolated, round, unsaturated stars: fewer than `min_pixels` pixels (hot pixel
///    or noise spike); more than `max_pixels` pixels (nebulosity or a defocused blob); touching the image border or a NaN
///    pixel (cut off, the centroid would be biased); saturated (three or more pixels within 1 % of the group's
///    background-subtracted maximum); merged or elongated (the ratio of the principal axes of the second-moment ellipse
///    exceeds `max_elongation`).
/// 5. **Measurement**: centroid, FWHM and elongation from the background-subtracted, intensity-weighted pixels of the
///    group.
///
/// The result is sorted by flux, brightest first, and cut to `max_stars` (`usize::MAX` keeps every star).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarDetector {
    /// Threshold above the local background in units of the local noise sigma.
    pub detection_sigma: f32,
    /// At most this many stars are returned (the brightest).
    pub max_stars: usize,
    /// Edge length of the tiles of the background grid, in pixels. Should be a good deal larger than a star.
    pub tile_size: usize,
    pub min_pixels: usize,
    pub max_pixels: usize,
    /// Largest accepted ratio of the long to the short axis of a star.
    pub max_elongation: f32,
    /// Also accept the large, bright stars the checks above reject: saturated ones, which have a flat top and a halo that
    /// fills hundreds of pixels, whatever their shape. Off by default, because the measurements alignment and frame
    /// grading build on (centroid, FWHM) are not meaningful for such a star. A saturated group is reported with
    /// `Star::fwhm` set so that the disc of `StarMask` (`FWHM_MULTIPLE * fwhm`) has the area of the group, which is what a
    /// mask needs. A group that is not saturated stays subject to `max_pixels` and `max_elongation`, so nebulosity is not
    /// taken for a star. Groups touching the border or a pixel without data are still skipped.
    pub include_large_stars: bool,
    /// Largest group, in pixels, a saturated star may fill when `include_large_stars` is on.
    pub max_large_pixels: usize,
}

impl Default for StarDetector {
    fn default() -> StarDetector {
        StarDetector {
            detection_sigma: 5.0,
            max_stars: 200,
            tile_size: 64,
            min_pixels: 3,
            max_pixels: 2500,
            max_elongation: 1.6,
            include_large_stars: false,
            max_large_pixels: 120_000,
        }
    }
}

impl StarDetector {
    /// The brightest stars of `image`, brightest first. Nothing for a `tile_size` below 8 or a `detection_sigma` that is
    /// not positive (Swift refuses those when the detector is made).
    pub fn detect(&self, image: &ImageBuffer) -> Vec<Star> {
        if self.max_stars == 0 || self.tile_size < 8 || !(self.detection_sigma > 0.0) {
            return Vec::new();
        }
        let (width, height) = (image.width(), image.height());
        let luminance = luminance_of(image);
        let Some(grid) = BackgroundGrid::new(
            &luminance,
            width,
            height,
            self.tile_size,
            self.detection_sigma,
        ) else {
            return Vec::new();
        };

        let mut stars: Vec<Star> = Vec::new();
        // One bit per pixel: a byte each would be 24 MB for a 24 MP frame, on top of the frame itself.
        let mut visited = vec![0_u64; (width * height).div_ceil(64)];
        let is_visited =
            |visited: &[u64], index: usize| visited[index / 64] >> (index % 64) & 1 == 1;
        let mut stack: Vec<usize> = Vec::new();
        let mut blob: Vec<usize> = Vec::new();

        for y in 0..height {
            let row = grid.row(y);
            for x in 0..width {
                let index = y * width + x;
                // Written so that NaN is not above the threshold.
                if is_visited(&visited, index) || !(luminance[index] > grid.threshold(x, row)) {
                    continue;
                }

                // Flood fill one candidate group (8-connected, explicit stack).
                blob.clear();
                stack.clear();
                visited[index / 64] |= 1 << (index % 64);
                stack.push(index);
                let mut cut_off = false;
                while let Some(current) = stack.pop() {
                    blob.push(current);
                    let (cx, cy) = ((current % width) as i64, (current / width) as i64);
                    for ny in (cy - 1)..=(cy + 1) {
                        for nx in (cx - 1)..=(cx + 1) {
                            if nx == cx && ny == cy {
                                continue;
                            }
                            if nx < 0 || ny < 0 || nx >= width as i64 || ny >= height as i64 {
                                cut_off = true;
                                continue;
                            }
                            let neighbor = ny as usize * width + nx as usize;
                            let value = luminance[neighbor];
                            if value.is_nan() {
                                cut_off = true;
                                continue;
                            }
                            if is_visited(&visited, neighbor) {
                                continue;
                            }
                            if value > grid.threshold(nx as usize, grid.row(ny as usize)) {
                                visited[neighbor / 64] |= 1 << (neighbor % 64);
                                stack.push(neighbor);
                            }
                        }
                    }
                }
                if cut_off || blob.len() < self.min_pixels {
                    continue;
                }
                let is_oversized = blob.len() > self.max_pixels;
                if is_oversized
                    && !(self.include_large_stars && blob.len() <= self.max_large_pixels)
                {
                    continue;
                }
                if let Some(star) = self.measure(&blob, &luminance, width, &grid, is_oversized) {
                    stars.push(star);
                }
            }
        }

        // Stable, like Swift's sort for equal fluxes in practice; NaN fluxes cannot occur (no NaN pixel is in a group).
        stars.sort_by(|a, b| b.flux.total_cmp(&a.flux));
        stars.truncate(self.max_stars);
        stars
    }

    /// Centroid, flux, FWHM, elongation and SNR of one candidate group, or `None` if it is saturated or elongated.
    /// Elongation is the ratio of the principal axes of the second-moment ellipse (covariance included, so a tilted star
    /// reads like an upright one); SNR is the background-subtracted peak over the local noise sigma, which is recovered
    /// from the grid's threshold (background + `detection_sigma` * sigma) at the peak pixel.
    fn measure(
        &self,
        blob: &[usize],
        luminance: &[f32],
        width: usize,
        grid: &BackgroundGrid,
        is_oversized: bool,
    ) -> Option<Star> {
        // First pass: the background-subtracted peak, for the saturation test and the FWHM correction.
        let mut peak = 0.0_f32;
        let (mut peak_x, mut peak_y) = (0, 0);
        for &index in blob {
            let (x, y) = (index % width, index / width);
            let excess = luminance[index] - grid.background(x, grid.row(y));
            if excess > peak {
                peak = excess;
                peak_x = x;
                peak_y = y;
            }
        }
        if !(peak > 0.0) {
            return None;
        }
        let flat_limit = 0.99 * peak;
        let mut near_peak = 0;

        // Second pass: weighted moments, relative to the first pixel to keep the sums well conditioned.
        let origin_x = (blob[0] % width) as f64;
        let origin_y = (blob[0] / width) as f64;
        let (mut sum_w, mut sum_x, mut sum_y) = (0.0_f64, 0.0_f64, 0.0_f64);
        let (mut sum_xx, mut sum_yy, mut sum_xy) = (0.0_f64, 0.0_f64, 0.0_f64);
        for &index in blob {
            let (x, y) = (index % width, index / width);
            let excess = luminance[index] - grid.background(x, grid.row(y));
            if excess >= flat_limit {
                near_peak += 1;
            }
            let w = f64::from(excess);
            let dx = x as f64 - origin_x;
            let dy = y as f64 - origin_y;
            sum_w += w;
            sum_x += w * dx;
            sum_y += w * dy;
            sum_xx += w * dx * dx;
            sum_yy += w * dy * dy;
            sum_xy += w * dx * dy;
        }
        if !(sum_w > 0.0) {
            return None;
        }
        if near_peak >= 3 {
            if !self.include_large_stars {
                return None;
            }
            // Saturated: the group reaches down to the threshold, halo included. A disc of the same area covers it.
            let radius = (blob.len() as f64 / std::f64::consts::PI).sqrt();
            return Some(Star {
                x: origin_x + sum_x / sum_w,
                y: origin_y + sum_y / sum_w,
                flux: sum_w as f32,
                peak,
                fwhm: (radius / crate::star_mask::StarMask::FWHM_MULTIPLE) as f32,
                elongation: 1.0,
                snr: 0.0,
                angle: 0.0,
                is_large: true,
            });
        }
        if is_oversized {
            return None;
        }

        let mean_x = sum_x / sum_w;
        let mean_y = sum_y / sum_w;
        let var_x = sum_xx / sum_w - mean_x * mean_x;
        let var_y = sum_yy / sum_w - mean_y * mean_y;
        let cov_xy = sum_xy / sum_w - mean_x * mean_y;

        // Principal axes of the second-moment ellipse: lambda = (a + c)/2 +- sqrt(((a - c)/2)^2 + b^2).
        let mid = (var_x + var_y) / 2.0;
        let spread = (((var_x - var_y) / 2.0) * ((var_x - var_y) / 2.0) + cov_xy * cov_xy).sqrt();
        let major = mid + spread;
        let minor = mid - spread;
        if !(minor > 1e-9) {
            return None;
        }
        let elongation = (major / minor).sqrt();
        if !(elongation <= f64::from(self.max_elongation)) {
            return None;
        }
        // Direction of the long axis: tan 2theta = 2 cov / (varX - varY), theta from +x towards +y (rows run down),
        // folded into 0 ..< pi.
        let mut angle = 0.5 * (2.0 * cov_xy).atan2(var_x - var_y);
        if angle < 0.0 {
            angle += std::f64::consts::PI;
        }

        // FWHM = 2 sqrt(2 ln 2) sigma, with sigma^2 the mean of the two axis variances. Only pixels above the threshold take
        // part, so the wings are cut off and the raw moment underestimates sigma, badly for faint stars. For a Gaussian cut
        // at the fraction 1/ratio of its peak (ratio = peak / threshold excess) the intensity-weighted variance is
        // sigma^2 (1 - ln(ratio)/(ratio - 1)); dividing by that factor undoes the cut. It is exact for a noise-free
        // Gaussian and an approximation for real PSFs; the factor is floored so a star barely above the threshold does not
        // blow up.
        let peak_row = grid.row(peak_y);
        let threshold_excess = grid.threshold(peak_x, peak_row) - grid.background(peak_x, peak_row);
        let mut variance = mid;
        if threshold_excess > 0.0 {
            let ratio = f64::from(peak / threshold_excess);
            if ratio > 1.0 {
                variance /= (1.0 - ratio.ln() / (ratio - 1.0)).max(0.2);
            }
        }
        let fwhm = 2.0 * (2.0 * 2.0_f64.ln()).sqrt() * variance.sqrt();
        let snr = if threshold_excess > 0.0 {
            peak * self.detection_sigma / threshold_excess
        } else {
            0.0
        };

        Some(Star {
            x: origin_x + mean_x,
            y: origin_y + mean_y,
            flux: sum_w as f32,
            peak,
            fwhm: fwhm as f32,
            elongation: elongation as f32,
            snr,
            angle: angle as f32,
            is_large: false,
        })
    }
}

/// A mono image as it is; RGB as the per-pixel mean of its channels, NaN if any channel is NaN.
fn luminance_of(image: &ImageBuffer) -> Cow<'_, [f32]> {
    if image.channel_count() != 3 {
        // Borrowed: a copy of a mono frame would be a second one in memory for the whole search.
        return Cow::Borrowed(image.pixels());
    }
    let count = image.pixels_per_channel();
    let mut result = vec![0.0_f32; count];
    let scale = 1.0 / image.channel_count() as f32;
    for channel in 0..image.channel_count() {
        let offset = channel * count;
        for (index, value) in result.iter_mut().enumerate() {
            *value += image.pixels()[offset + index];
        }
    }
    for value in &mut result {
        *value *= scale;
    }
    Cow::Owned(result)
}

/// Per-tile background and detection threshold, interpolated bilinearly between tile centers.
pub struct BackgroundGrid {
    tiles_x: usize,
    tiles_y: usize,
    /// Tiles without usable pixels, which took the average of the others (Swift: `isBorrowed`).
    is_borrowed: Vec<bool>,
    backgrounds: Vec<f32>,
    thresholds: Vec<f32>,
    columns: Axis,
    rows: Axis,
}

/// Interpolation setup of one image row (or column): the lower tile, and the fraction towards the next one.
struct Axis {
    low: Vec<usize>,
    fraction: Vec<f32>,
}

impl Axis {
    fn new(length: usize, tile_size: usize, tiles: usize) -> Axis {
        let mut low = vec![0; length];
        let mut fraction = vec![0.0_f32; length];
        // Tile t covers [t*tileSize, min((t+1)*tileSize, length)); its center in pixel-index coordinates:
        let centers: Vec<f32> = (0..tiles)
            .map(|tile| {
                let start = tile * tile_size;
                (start + (start + tile_size).min(length) - 1) as f32 / 2.0
            })
            .collect();
        for position in 0..length {
            let p = position as f32;
            let mut tile = (position / tile_size).min(tiles - 1) as i64;
            if p < centers[tile as usize] {
                tile -= 1;
            }
            if tile < 0 || tile >= tiles as i64 - 1 {
                // Outside the first/last center: constant extension.
                low[position] = tile.clamp(0, tiles as i64 - 1) as usize;
                fraction[position] = 0.0;
            } else {
                let tile = tile as usize;
                low[position] = tile;
                fraction[position] = (p - centers[tile]) / (centers[tile + 1] - centers[tile]);
            }
        }
        Axis { low, fraction }
    }
}

/// The interpolation setup of one image row.
#[derive(Clone, Copy)]
pub struct GridRow {
    low_row: usize,
    row_fraction: f32,
}

impl BackgroundGrid {
    /// `None` if no tile holds enough valid pixels (an all-NaN frame).
    pub fn new(
        luminance: &[f32],
        width: usize,
        height: usize,
        tile_size: usize,
        sigma: f32,
    ) -> Option<BackgroundGrid> {
        let tiles_x = width.div_ceil(tile_size);
        let tiles_y = height.div_ceil(tile_size);

        // Tile rows are independent, so they are measured side by side; the sums below are added in tile order afterwards,
        // which keeps the result identical to a serial pass.
        let measured = parallel::map_ranges(tiles_y, |tile_rows| {
            let mut out: Vec<(f32, f32)> = Vec::with_capacity(tile_rows.len() * tiles_x);
            let mut scratch: Vec<f32> = Vec::with_capacity(tile_size * tile_size);
            for tile_y in tile_rows {
                for tile_x in 0..tiles_x {
                    scratch.clear();
                    for y in (tile_y * tile_size)..((tile_y + 1) * tile_size).min(height) {
                        for x in (tile_x * tile_size)..((tile_x + 1) * tile_size).min(width) {
                            let value = luminance[y * width + x];
                            if !value.is_nan() {
                                scratch.push(value);
                            }
                        }
                    }
                    if scratch.len() < 16 {
                        out.push((f32::NAN, f32::NAN));
                        continue;
                    }
                    let center = median(&mut scratch).unwrap_or(0.0);
                    for value in &mut scratch {
                        *value = (*value - center).abs();
                    }
                    // A floor keeps a noiseless (or quantized-flat) tile from turning its threshold into the background itself.
                    let noise = (1.4826 * median(&mut scratch).unwrap_or(0.0)).max(1e-6);
                    out.push((center, noise));
                }
            }
            out
        });
        let (mut background, mut noise): (Vec<f32>, Vec<f32>) =
            measured.into_iter().flatten().unzip();

        let (mut background_sum, mut noise_sum) = (0.0_f64, 0.0_f64);
        let mut valid = 0_usize;
        for (tile, value) in background.iter().enumerate() {
            if !value.is_nan() {
                background_sum += f64::from(*value);
                noise_sum += f64::from(noise[tile]);
                valid += 1;
            }
        }
        if valid == 0 {
            return None;
        }
        let is_borrowed: Vec<bool> = background.iter().map(|value| value.is_nan()).collect();
        // Tiles without usable pixels (inside an empty border) borrow the average of the others.
        for tile in 0..background.len() {
            if background[tile].is_nan() {
                background[tile] = (background_sum / valid as f64) as f32;
                noise[tile] = (noise_sum / valid as f64) as f32;
            }
        }
        let thresholds = background
            .iter()
            .zip(&noise)
            .map(|(b, n)| b + sigma * n)
            .collect();
        Some(BackgroundGrid {
            tiles_x,
            tiles_y,
            is_borrowed,
            backgrounds: background,
            thresholds,
            columns: Axis::new(width, tile_size, tiles_x),
            rows: Axis::new(height, tile_size, tiles_y),
        })
    }

    /// Number of tile columns.
    pub fn tiles_x(&self) -> usize {
        self.tiles_x
    }

    /// Number of tile rows.
    pub fn tiles_y(&self) -> usize {
        self.tiles_y
    }

    /// Whether the tile (row-major, `tile_y * tiles_x() + tile_x`) had no usable pixels and borrowed the average of the others.
    pub fn is_borrowed(&self, tile: usize) -> bool {
        self.is_borrowed[tile]
    }

    pub fn row(&self, y: usize) -> GridRow {
        GridRow {
            low_row: self.rows.low[y],
            row_fraction: self.rows.fraction[y],
        }
    }

    pub fn background(&self, x: usize, row: GridRow) -> f32 {
        self.interpolate(&self.backgrounds, x, row)
    }

    pub fn threshold(&self, x: usize, row: GridRow) -> f32 {
        self.interpolate(&self.thresholds, x, row)
    }

    fn interpolate(&self, table: &[f32], x: usize, row: GridRow) -> f32 {
        let column = self.columns.low[x];
        let t = self.columns.fraction[x];
        let next_column = (column + 1).min(self.tiles_x - 1);
        let next_row = (row.low_row + 1).min(self.tiles_y - 1);
        let top = table[row.low_row * self.tiles_x + column] * (1.0 - t)
            + table[row.low_row * self.tiles_x + next_column] * t;
        let bottom = table[next_row * self.tiles_x + column] * (1.0 - t)
            + table[next_row * self.tiles_x + next_column] * t;
        top * (1.0 - row.row_fraction) + bottom * row.row_fraction
    }
}
