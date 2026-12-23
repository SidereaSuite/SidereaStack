//! Swift: `Resampling` (`SimilarityTransform`, `Interpolation`, `ImageBuffer.resampled`, `WarpGrid`, `ImageBuffer.warped`).

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::parallel;
use crate::threads;
use crate::wcs::{Matrix, PixelPoint};
use rayon::prelude::*;

/// A similarity transform of the plane (uniform scale, rotation, translation), which is what two exposures of the same
/// sky differ by. Maps `p` to `scale * R(rotation) * p + (tx, ty)`.
///
/// In alignment it maps **reference** pixel coordinates to **frame** pixel coordinates, because resampling walks over the
/// output (reference) pixels and needs the source position of each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimilarityTransform {
    pub scale: f64,
    /// Radians, in image coordinates (y down), i.e. x' = s*(cos*x - sin*y) + tx, y' = s*(sin*x + cos*y) + ty.
    pub rotation: f64,
    pub tx: f64,
    pub ty: f64,
}

impl SimilarityTransform {
    pub const IDENTITY: SimilarityTransform = SimilarityTransform {
        scale: 1.0,
        rotation: 0.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let a = self.scale * self.rotation.cos();
        let b = self.scale * self.rotation.sin();
        (a * x - b * y + self.tx, b * x + a * y + self.ty)
    }

    /// The least-squares similarity transform taking `source[i]` to `target[i]`. Closed form: with the points as complex numbers
    /// centered on their centroids, `scale * e^(i*theta) = sum(q * conj(p)) / sum(|p|^2)`, the 2-D case of Umeyama's method
    /// without reflection. `None` for fewer than two pairs, if the lists differ in length or if all source points coincide.
    pub fn fit(source: &[(f64, f64)], target: &[(f64, f64)]) -> Option<SimilarityTransform> {
        if source.len() != target.len() || source.len() < 2 {
            return None;
        }
        let count = source.len() as f64;
        let (mut sx, mut sy, mut tx, mut ty) = (0.0, 0.0, 0.0, 0.0);
        for (from, to) in source.iter().zip(target) {
            sx += from.0;
            sy += from.1;
            tx += to.0;
            ty += to.1;
        }
        sx /= count;
        sy /= count;
        tx /= count;
        ty /= count;
        let (mut real, mut imaginary, mut norm) = (0.0, 0.0, 0.0);
        for (from, to) in source.iter().zip(target) {
            let (px, py) = (from.0 - sx, from.1 - sy);
            let (qx, qy) = (to.0 - tx, to.1 - ty);
            // Re and Im of q * conj(p).
            real += qx * px + qy * py;
            imaginary += qy * px - qx * py;
            norm += px * px + py * py;
        }
        if norm <= 1e-12 {
            return None;
        }
        let a = real / norm;
        let b = imaginary / norm;
        let scale = (a * a + b * b).sqrt();
        if scale <= 0.0 {
            return None;
        }
        Some(SimilarityTransform {
            scale,
            rotation: b.atan2(a),
            tx: tx - (a * sx - b * sy),
            ty: ty - (b * sx + a * sy),
        })
    }
}

impl Default for SimilarityTransform {
    fn default() -> SimilarityTransform {
        SimilarityTransform::IDENTITY
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolation {
    /// 2x2 taps: fast, smooths slightly.
    Bilinear,
    /// 6x6 taps with the Lanczos window a = 3: sharper, can ring a little around very bright stars.
    Lanczos3,
}

impl Interpolation {
    fn taps(self) -> usize {
        match self {
            Interpolation::Bilinear => 2,
            Interpolation::Lanczos3 => 6,
        }
    }

    /// Offset of the first tap from floor(position).
    fn first_tap(self) -> i64 {
        match self {
            Interpolation::Bilinear => 0,
            Interpolation::Lanczos3 => -2,
        }
    }

    /// Weights of the taps around a position `fraction` (0 ..< 1) past its floor pixel; they sum to 1.
    fn fill_weights(self, weights: &mut [f32], fraction: f32) {
        match self {
            Interpolation::Bilinear => {
                weights[0] = 1.0 - fraction;
                weights[1] = fraction;
            }
            Interpolation::Lanczos3 => {
                if fraction == 0.0 {
                    // sin(k*pi) is not exactly 0 in floating point, so the on-grid case is spelled out.
                    for (tap, weight) in weights.iter_mut().enumerate() {
                        *weight = if tap == 2 { 1.0 } else { 0.0 };
                    }
                    return;
                }
                let raw = lanczos_taps(fraction);
                let sum: f32 = raw.iter().sum();
                for (weight, raw) in weights.iter_mut().zip(raw) {
                    *weight = raw / sum;
                }
            }
        }
    }
}

/// The six Lanczos taps (a = 3) around `fraction` in (0, 1) past the floor pixel, not yet normalized: `lanczos(fraction - j)` for
/// j = -2 ... 3. One `sin` and one `sin_cos` instead of twelve `sin`: with `d = fraction - j`,
/// `sin(pi d) = (-1)^j sin(pi fraction)` and `sin(pi d / 3) = sin(pi fraction / 3 - j pi / 3)`, which the angle subtraction
/// formula gives from the sine and cosine of `pi fraction / 3`.
fn lanczos_taps(fraction: f32) -> [f32; 6] {
    let angle = std::f32::consts::PI * fraction;
    let sin_angle = angle.sin();
    let (sin_third, cos_third) = (angle / 3.0).sin_cos();
    let mut taps = [0.0_f32; 6];
    for (tap, weight) in taps.iter_mut().enumerate() {
        let j = tap as i32 - 2;
        let distance = fraction - j as f32;
        let (sin_j, cos_j) = THIRDS[(j + 3) as usize];
        let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
        let numerator = sign * sin_angle * (sin_third * cos_j - cos_third * sin_j);
        let px = std::f32::consts::PI * distance;
        *weight = (numerator / px) / (px / 3.0);
    }
    taps
}

/// `(sin(j pi / 3), cos(j pi / 3))` for j = -3 ... 3.
const THIRDS: [(f32, f32); 7] = [
    (0.0, -1.0),
    (-0.866_025_4, -0.5),
    (-0.866_025_4, 0.5),
    (0.0, 1.0),
    (0.866_025_4, 0.5),
    (0.866_025_4, -0.5),
    (0.0, -1.0),
];

impl ImageBuffer {
    /// The image seen through `transform`: output pixel (x, y) takes the value at `transform.apply(x, y)` of `self`. With a
    /// reference-to-frame transform the result is the frame in the reference's geometry. The channels and metadata stay
    /// the same, and so does the size unless `output_size` asks for another one. Pixels whose source position is outside
    /// the image, and pixels whose interpolation footprint contains NaN, become NaN, so later steps can tell where there
    /// is no data. With `clamping_positions` a position outside the image is moved onto the nearest edge instead, which
    /// is what scaling needs. Taps with weight 0 are ignored, so an exact integer shift copies pixels unchanged.
    ///
    /// An error if the output size is 0.
    pub fn resampled(
        &self,
        transform: SimilarityTransform,
        interpolation: Interpolation,
        output_size: Option<(usize, usize)>,
        clamping_positions: bool,
    ) -> Result<ImageBuffer, ImageError> {
        let (output_width, output_height) = output_size.unwrap_or((self.width(), self.height()));
        // Every pixel is written below (NaN where there is no source), so the buffer starts as lazily mapped zeros.
        let mut result =
            ImageBuffer::filled(output_width, output_height, self.channel_count(), 0.0)?
                .with_metadata(self.metadata.clone());
        // Output pixel p' shows source position M*p' + t, with M the transform's rotation and scale.
        if let Some(wcs) = &self.metadata.wcs {
            let cosine = transform.scale * transform.rotation.cos();
            let sine = transform.scale * transform.rotation.sin();
            result.metadata.wcs = wcs.remapped(
                Matrix {
                    m11: cosine,
                    m12: -sine,
                    m21: sine,
                    m22: cosine,
                },
                PixelPoint {
                    x: transform.tx,
                    y: transform.ty,
                },
            );
        }
        if result.metadata.wcs.is_none() {
            result.metadata.remove_world_coordinates();
        }

        let taps = interpolation.taps();
        let first_tap = interpolation.first_tap();
        let (width, height) = (self.width(), self.height());
        let plane = self.pixels_per_channel();
        let max_x = (width - 1) as f64;
        let max_y = (height - 1) as f64;
        // The matrix of `transform.apply`, evaluated once instead of cos/sin per output pixel.
        let a = transform.scale * transform.rotation.cos();
        let b = transform.scale * transform.rotation.sin();
        let source = self.pixels();

        // Output rows are independent: the rows of every channel are handed out as slices, a few rows per task, and each task
        // writes its rows in place.
        let target_plane = output_width * output_height;
        let mut channel_rows: Vec<_> = result
            .pixels_mut()
            .chunks_mut(target_plane)
            .map(|channel| channel.chunks_mut(output_width))
            .collect();
        let mut rows_to_fill: Vec<Vec<&mut [f32]>> = (0..output_height)
            .map(|_| channel_rows.iter_mut().filter_map(Iterator::next).collect())
            .collect();
        threads::install(|| {
            let rows_per_task = output_height
                .div_ceil(rayon::current_num_threads() * 4)
                .max(1);
            rows_to_fill
                .par_chunks_mut(rows_per_task)
                .enumerate()
                .for_each(|(task, rows_of_task)| {
                    let mut column_weights = vec![0.0_f32; taps];
                    let mut row_weights = vec![0.0_f32; taps];
                    let mut columns = vec![0_usize; taps];
                    let mut rows = vec![0_usize; taps];
                    for (row_in_task, channels) in rows_of_task.iter_mut().enumerate() {
                        let y = task * rows_per_task + row_in_task;
                        for x in 0..output_width {
                            let mut position_x = a * x as f64 - b * y as f64 + transform.tx;
                            let mut position_y = b * x as f64 + a * y as f64 + transform.ty;
                            if clamping_positions {
                                position_x = position_x.max(0.0).min(max_x);
                                position_y = position_y.max(0.0).min(max_y);
                            }
                            // Written so that NaN is outside.
                            if !(position_x >= 0.0
                                && position_y >= 0.0
                                && position_x <= max_x
                                && position_y <= max_y)
                            {
                                for channel in channels.iter_mut() {
                                    channel[x] = f32::NAN;
                                }
                                continue;
                            }
                            let x0 = position_x.floor() as i64;
                            let y0 = position_y.floor() as i64;
                            interpolation
                                .fill_weights(&mut column_weights, (position_x - x0 as f64) as f32);
                            interpolation
                                .fill_weights(&mut row_weights, (position_y - y0 as f64) as f32);
                            // Away from the border, with no weight that is 0, the six by six taps are plain slices.
                            if interpolation == Interpolation::Lanczos3
                                && x0 >= 2
                                && x0 + 3 < width as i64
                                && y0 >= 2
                                && y0 + 3 < height as i64
                                && column_weights.iter().all(|&weight| weight != 0.0)
                                && row_weights.iter().all(|&weight| weight != 0.0)
                            {
                                let first_column = x0 as usize - 2;
                                let first_row = y0 as usize - 2;
                                for (channel, out) in channels.iter_mut().enumerate() {
                                    out[x] = lanczos_interior(
                                        &source[channel * plane..(channel + 1) * plane],
                                        width,
                                        first_row,
                                        first_column,
                                        &column_weights,
                                        &row_weights,
                                    );
                                }
                                continue;
                            }
                            for tap in 0..taps {
                                // Taps beyond the edge reuse the edge pixel.
                                columns[tap] = (x0 + first_tap + tap as i64)
                                    .clamp(0, width as i64 - 1)
                                    as usize;
                                rows[tap] = (y0 + first_tap + tap as i64)
                                    .clamp(0, height as i64 - 1)
                                    as usize
                                    * width;
                            }
                            for (channel, out) in channels.iter_mut().enumerate() {
                                let base = channel * plane;
                                let mut sum = 0.0_f32;
                                for row in 0..taps {
                                    if row_weights[row] == 0.0 {
                                        continue;
                                    }
                                    let mut row_sum = 0.0_f32;
                                    for column in 0..taps {
                                        if column_weights[column] == 0.0 {
                                            continue;
                                        }
                                        row_sum += source[base + rows[row] + columns[column]]
                                            * column_weights[column];
                                    }
                                    sum += row_sum * row_weights[row];
                                }
                                out[x] = sum;
                            }
                        }
                    }
                });
        });
        Ok(result)
    }
}

/// The Lanczos sum over the 6 x 6 taps whose top left corner is (`first_row`, `first_column`) in a plane `width` wide: the
/// same additions in the same order as the general loop, minus the tests for taps with weight 0 and for the border.
#[inline(always)]
fn lanczos_interior(
    plane: &[f32],
    width: usize,
    first_row: usize,
    first_column: usize,
    column_weights: &[f32],
    row_weights: &[f32],
) -> f32 {
    let column_weights: &[f32; 6] = column_weights.try_into().expect("six column weights");
    let row_weights: &[f32; 6] = row_weights.try_into().expect("six row weights");
    let mut sum = 0.0_f32;
    for (row, &row_weight) in row_weights.iter().enumerate() {
        let start = (first_row + row) * width + first_column;
        let taps: &[f32; 6] = plane[start..start + 6].try_into().expect("six taps");
        let mut row_sum = 0.0_f32;
        for (&value, &weight) in taps.iter().zip(column_weights) {
            row_sum += value * weight;
        }
        sum += row_sum * row_weight;
    }
    sum
}

// MARK: - Warping

/// Source positions sampled on a coarse grid of the output; positions between nodes are bilinear.
///
/// `ImageBuffer::warped` needs the source position of every output pixel. For a map that costs a projection plus a distortion
/// solve per pixel (sky to pixel with SIP), evaluating it on a 16-pixel grid and interpolating is far cheaper, and the error stays
/// far below a hundredth of a pixel for a smooth map.
#[derive(Debug, Clone, PartialEq)]
pub struct WarpGrid {
    pub spacing: usize,
    /// Nodes per row and per column, including the far edge: node `i` sits at output coordinate `i * spacing`, and the last node
    /// is at or beyond the last pixel.
    pub columns: usize,
    pub rows: usize,
    /// Row-major source positions of the nodes; NaN where `map` had no source (for example beyond 90 degrees of a projection).
    pub source_x: Vec<f64>,
    pub source_y: Vec<f64>,
}

impl WarpGrid {
    /// The spacing of the nodes the mosaic uses.
    pub const DEFAULT_SPACING: usize = 16;

    /// Samples `map` (output pixel coordinates to source pixel coordinates, `None` for no source) at every node for an output of
    /// `width` x `height` pixels. An error for an output without pixels or a spacing of 0.
    pub fn new(
        width: usize,
        height: usize,
        spacing: usize,
        map: impl Fn(f64, f64) -> Option<(f64, f64)>,
    ) -> Result<WarpGrid, ImageError> {
        if width == 0 || height == 0 || spacing == 0 {
            return Err(ImageError::EmptyImage { width, height });
        }
        let columns = ((width - 1).div_ceil(spacing) + 1).max(2);
        let rows = ((height - 1).div_ceil(spacing) + 1).max(2);
        let mut source_x = vec![f64::NAN; columns * rows];
        let mut source_y = source_x.clone();
        for row in 0..rows {
            for column in 0..columns {
                if let Some((x, y)) = map((column * spacing) as f64, (row * spacing) as f64) {
                    source_x[row * columns + column] = x;
                    source_y[row * columns + column] = y;
                }
            }
        }
        Ok(WarpGrid {
            spacing,
            columns,
            rows,
            source_x,
            source_y,
        })
    }

    /// The source position of the output position (x, y): bilinear between the four surrounding nodes. `None` if one of them has no
    /// source or (x, y) is outside the grid.
    pub fn position(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let cell = self.spacing as f64;
        // Written so that NaN is outside.
        if !(x >= 0.0
            && y >= 0.0
            && x <= ((self.columns - 1) * self.spacing) as f64
            && y <= ((self.rows - 1) * self.spacing) as f64)
        {
            return None;
        }
        // The far edge belongs to the last cell, with a fraction of 1.
        let column = ((x / cell) as usize).min(self.columns - 2);
        let row = ((y / cell) as usize).min(self.rows - 2);
        let fx = x / cell - column as f64;
        let fy = y / cell - row as f64;
        let top_left = row * self.columns + column;
        let bottom_left = top_left + self.columns;
        let blend = |values: &[f64]| -> Option<f64> {
            let (a, b, c, d) = (
                values[top_left],
                values[top_left + 1],
                values[bottom_left],
                values[bottom_left + 1],
            );
            if a.is_nan() || b.is_nan() || c.is_nan() || d.is_nan() {
                return None;
            }
            let top = a + fx * (b - a);
            let bottom = c + fx * (d - c);
            Some(top + fy * (bottom - top))
        };
        Some((blend(&self.source_x)?, blend(&self.source_y)?))
    }
}

impl ImageBuffer {
    /// Output pixel (x, y) takes `self` at `grid.position(x, y)`, resampled like [`resampled`](ImageBuffer::resampled): NaN where
    /// there is no source position, where it is outside the image, and where a tap with a non-zero weight is NaN. The result is
    /// `output_width` x `output_height`; the channels and metadata stay, except for the world coordinates, which belong to the grid
    /// of the caller and are removed.
    ///
    /// With `clamps_ringing` a Lanczos value is limited to the range of the four source pixels nearest to the position, which
    /// removes the ringing around bright stars (bilinear never leaves that range).
    ///
    /// An error if the output size is 0.
    pub fn warped(
        &self,
        grid: &WarpGrid,
        output_width: usize,
        output_height: usize,
        interpolation: Interpolation,
        clamps_ringing: bool,
    ) -> Result<ImageBuffer, ImageError> {
        let mut result =
            ImageBuffer::filled(output_width, output_height, self.channel_count(), f32::NAN)?
                .with_metadata(self.metadata.clone());
        result.metadata.remove_world_coordinates();
        let taps = interpolation.taps();
        let first_tap = interpolation.first_tap();
        let clamps = clamps_ringing && interpolation == Interpolation::Lanczos3;
        let (width, height) = (self.width(), self.height());
        let plane = self.pixels_per_channel();
        let channel_count = self.channel_count();
        let max_x = (width - 1) as f64;
        let max_y = (height - 1) as f64;
        let source = self.pixels();

        let chunks = parallel::map_ranges(output_height, |rows_of_chunk| {
            let mut column_weights = vec![0.0_f32; taps];
            let mut row_weights = vec![0.0_f32; taps];
            let mut columns = vec![0_usize; taps];
            let mut rows = vec![0_usize; taps];
            let mut block = vec![f32::NAN; rows_of_chunk.len() * output_width * channel_count];
            let block_plane = rows_of_chunk.len() * output_width;
            for (row_in_chunk, y) in rows_of_chunk.clone().enumerate() {
                for x in 0..output_width {
                    let Some((mut position_x, mut position_y)) = grid.position(x as f64, y as f64)
                    else {
                        continue;
                    };
                    // Interpolating between nodes leaves rounding noise of about 1e-15; a position that is a whole pixel (an
                    // identity map) must stay one, or the copy would not be exact.
                    let (nearest_x, nearest_y) = (position_x.round(), position_y.round());
                    if (position_x - nearest_x).abs() < 1e-9 {
                        position_x = nearest_x;
                    }
                    if (position_y - nearest_y).abs() < 1e-9 {
                        position_y = nearest_y;
                    }
                    if !(position_x >= 0.0
                        && position_y >= 0.0
                        && position_x <= max_x
                        && position_y <= max_y)
                    {
                        continue;
                    }
                    let x0 = position_x.floor() as i64;
                    let y0 = position_y.floor() as i64;
                    interpolation
                        .fill_weights(&mut column_weights, (position_x - x0 as f64) as f32);
                    interpolation.fill_weights(&mut row_weights, (position_y - y0 as f64) as f32);
                    for tap in 0..taps {
                        // Taps beyond the edge reuse the edge pixel.
                        columns[tap] =
                            (x0 + first_tap + tap as i64).clamp(0, width as i64 - 1) as usize;
                        rows[tap] = (y0 + first_tap + tap as i64).clamp(0, height as i64 - 1)
                            as usize
                            * width;
                    }
                    // The four source pixels nearest to the position, for the ringing clamp.
                    let near_columns = (
                        x0.clamp(0, width as i64 - 1) as usize,
                        (x0 + 1).clamp(0, width as i64 - 1) as usize,
                    );
                    let near_rows = (
                        y0.clamp(0, height as i64 - 1) as usize * width,
                        (y0 + 1).clamp(0, height as i64 - 1) as usize * width,
                    );
                    for channel in 0..channel_count {
                        let base = channel * plane;
                        let mut sum = 0.0_f32;
                        for row in 0..taps {
                            if row_weights[row] == 0.0 {
                                continue;
                            }
                            let mut row_sum = 0.0_f32;
                            for column in 0..taps {
                                if column_weights[column] == 0.0 {
                                    continue;
                                }
                                row_sum += source[base + rows[row] + columns[column]]
                                    * column_weights[column];
                            }
                            sum += row_sum * row_weights[row];
                        }
                        if clamps && !sum.is_nan() {
                            let mut low = f32::INFINITY;
                            let mut high = f32::NEG_INFINITY;
                            for value in [
                                source[base + near_rows.0 + near_columns.0],
                                source[base + near_rows.0 + near_columns.1],
                                source[base + near_rows.1 + near_columns.0],
                                source[base + near_rows.1 + near_columns.1],
                            ] {
                                if !value.is_nan() {
                                    low = low.min(value);
                                    high = high.max(value);
                                }
                            }
                            if low <= high {
                                sum = sum.max(low).min(high);
                            }
                        }
                        block[channel * block_plane + row_in_chunk * output_width + x] = sum;
                    }
                }
            }
            block
        });

        // Put the chunks' rows into their places in the planar output.
        let target_plane = output_width * output_height;
        let mut first_row = 0;
        let output = result.pixels_mut();
        for block in &chunks {
            let rows_in_block = block.len() / (output_width * channel_count);
            let block_plane = rows_in_block * output_width;
            for channel in 0..channel_count {
                let start = channel * target_plane + first_row * output_width;
                output[start..start + block_plane]
                    .copy_from_slice(&block[channel * block_plane..(channel + 1) * block_plane]);
            }
            first_row += rows_in_block;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Lanczos kernel (a = 3) at distance `x`, as the straightforward formula has it.
    fn lanczos(x: f32) -> f32 {
        if x.abs() >= 3.0 {
            return 0.0;
        }
        let px = std::f32::consts::PI * x;
        (px.sin() / px) * ((px / 3.0).sin() / (px / 3.0))
    }

    /// The weights as the straightforward formula gives them: twelve `sin` in f32, normalized.
    fn straightforward(fraction: f32) -> [f32; 6] {
        let mut weights = [0.0_f32; 6];
        let mut sum = 0.0_f32;
        for (tap, weight) in weights.iter_mut().enumerate() {
            *weight = lanczos(fraction - (tap as f32 - 2.0));
            sum += *weight;
        }
        weights.map(|weight| weight / sum)
    }

    /// The same in f64, to see how far the f32 versions are from the exact values.
    fn exact(fraction: f32) -> [f64; 6] {
        let fraction = f64::from(fraction);
        let sinc = |x: f64| {
            let px = std::f64::consts::PI * x;
            px.sin() / px
        };
        let raw: Vec<f64> = (0..6)
            .map(|tap| {
                let d = fraction - (tap as f64 - 2.0);
                sinc(d) * sinc(d / 3.0)
            })
            .collect();
        let sum: f64 = raw.iter().sum();
        std::array::from_fn(|tap| raw[tap] / sum)
    }

    #[test]
    fn lanczos_weights_follow_the_straightforward_formula_over_the_whole_unit_interval() {
        let mut fractions: Vec<f32> = (1..2000).map(|step| step as f32 / 2000.0).collect();
        // The ends are where angle formulas lose digits: fractions a hair above 0 and below 1.
        fractions.extend([
            1e-6,
            1e-4,
            1e-3,
            0.999,
            0.9999,
            0.999_999,
            1.0 - f32::EPSILON,
        ]);
        for fraction in fractions {
            let mut weights = [0.0_f32; 6];
            Interpolation::Lanczos3.fill_weights(&mut weights, fraction);
            let simple = straightforward(fraction);
            let truth = exact(fraction);
            for tap in 0..6 {
                // The new weights are as close to the exact ones as the straightforward ones are, give or take rounding.
                let error = (f64::from(weights[tap]) - truth[tap]).abs();
                let simple_error = (f64::from(simple[tap]) - truth[tap]).abs();

                assert!(
                    error <= simple_error.max(1e-7) * 2.0,
                    "fraction {fraction} tap {tap}: {} against exact {} (straightforward {})",
                    weights[tap],
                    truth[tap],
                    simple[tap]
                );
            }
            assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }
}
