//! Swift: `GaussianBlur` (separable Gaussian blur of one plane) and `ImageBuffer.gaussianBlurred(sigma:)`.

// `!(sigma > 0.0)` is not `sigma <= 0.0` for NaN: a NaN sigma means no blur, as in Swift's `guard sigma > 0`.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use rayon::prelude::*;

/// Rows one parallel task blurs.
const ROWS_PER_TASK: usize = 4;

/// Separable Gaussian blur of one plane.
///
/// The kernel has `2 * ceil(3 sigma) + 1` taps, `w(k) ~ exp(-k^2 / 2 sigma^2)`, normalized to sum 1; cutting it at 3 sigma
/// drops about 0.3 % of the Gaussian's weight, which the normalization puts back. A horizontal pass is followed by a
/// vertical one, which equals the 2D blur with the product kernel.
///
/// The border is mirrored without repeating the edge pixel (... 2 1 0 1 2 ..., the same convention as the starlet
/// transform); any overshoot, however large, is folded back, so planes smaller than the kernel work too.
///
/// NaN marks a pixel without data. Such pixels do not take part: every output pixel is the weighted mean of the
/// neighbours that have data, the weights renormalized, so a hole neither darkens its surroundings nor spreads. A NaN
/// pixel stays NaN.
pub struct GaussianBlur;

impl GaussianBlur {
    /// The normalized, symmetric kernel for `sigma`, `2 * ceil(3 sigma) + 1` taps, the center in the middle. A `sigma` of
    /// zero or less (or NaN) gives the identity kernel `[1]`.
    pub fn kernel(sigma: f64) -> Vec<f32> {
        if !(sigma > 0.0) {
            return vec![1.0];
        }
        let radius = (3.0 * sigma).ceil() as i64;
        let mut weights = Vec::with_capacity(2 * radius as usize + 1);
        let mut sum = 0.0_f64;
        for offset in -radius..=radius {
            let weight = (-((offset * offset) as f64) / (2.0 * sigma * sigma)).exp();
            weights.push(weight);
            sum += weight;
        }
        weights.into_iter().map(|w| (w / sum) as f32).collect()
    }

    /// `plane` (`width` x `height`, row by row) blurred with a Gaussian of standard deviation `sigma` pixels. A `sigma` of
    /// zero or less returns the plane unchanged. An error if the plane does not match its dimensions.
    pub fn blurred(
        plane: &[f32],
        width: usize,
        height: usize,
        sigma: f64,
    ) -> Result<Vec<f32>, ImageError> {
        check_plane(plane, width, height)?;
        Ok(Self::blurred_unchecked(plane, width, height, sigma))
    }

    /// [`GaussianBlur::blurred`] for a plane that is known to match its dimensions.
    pub(crate) fn blurred_unchecked(
        plane: &[f32],
        width: usize,
        height: usize,
        sigma: f64,
    ) -> Vec<f32> {
        if !(sigma > 0.0) {
            return plane.to_vec();
        }
        let kernel = Self::kernel(sigma);
        let radius = kernel.len() / 2;
        if has_gaps(plane) {
            blurred_with_gaps(plane, width, height, &kernel, radius)
        } else {
            blurred_complete(plane, width, height, &kernel, radius)
        }
    }

    /// Index `i` mirrored into `0..count`: ... 2 1 0 1 2 ... count-2 count-1 count-2 ...
    #[inline]
    pub(crate) fn mirrored(i: i64, count: usize) -> usize {
        if count <= 1 {
            return 0;
        }
        let period = 2 * (count as i64 - 1);
        let folded = i.rem_euclid(period);
        (if folded < count as i64 {
            folded
        } else {
            period - folded
        }) as usize
    }
}

/// An error unless `plane` holds `width * height` values of an image with at least one pixel.
pub(crate) fn check_plane(plane: &[f32], width: usize, height: usize) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::EmptyImage { width, height });
    }
    let expected = width.checked_mul(height).ok_or(ImageError::TooLarge {
        width,
        height,
        channel_count: 1,
    })?;
    if plane.len() != expected {
        return Err(ImageError::SizeMismatch {
            expected,
            actual: plane.len(),
        });
    }
    Ok(())
}

/// Whether `plane` has a NaN pixel. Looked at on all cores: a serial scan of a 24 MP plane takes as long as a good part of
/// the blur itself.
fn has_gaps(plane: &[f32]) -> bool {
    crate::threads::install(|| {
        plane
            .par_chunks(1 << 16)
            .any(|chunk| chunk.iter().any(|value| value.is_nan()))
    })
}

/// Fills `row` (`width + 2 * radius` entries) with `source` and a mirrored margin of `radius` on either side.
#[inline]
fn fill_padded(row: &mut [f32], source: &[f32], radius: usize) {
    let width = source.len();
    for x in 0..radius {
        row[x] = source[GaussianBlur::mirrored(x as i64 - radius as i64, width)];
        row[radius + width + x] = source[GaussianBlur::mirrored((width + x) as i64, width)];
    }
    row[radius..radius + width].copy_from_slice(source);
}

/// Outputs one register block computes at once: a block's sums stay in vector registers across all taps, so the loop is limited
/// by the loads of the neighbours and not by the loads and stores of the sums.
const BLOCK: usize = 16;

/// The `BLOCK` values of `data` from `start`, as an array reference, so that the loop over them has a known length and compiles to
/// vector instructions without checks.
#[inline(always)]
fn block_at(data: &[f32], start: usize) -> &[f32; BLOCK] {
    data[start..start + BLOCK]
        .try_into()
        .expect("a slice of BLOCK values")
}

/// `output[x] = sum_k w(k) * padded[x + radius + k]`, using the symmetry of the kernel. `BLOCK` outputs at a time (the sums
/// stay in registers over all taps), the rest of the row one by one; each output adds its taps in the same order either way.
#[inline]
fn convolve(padded: &[f32], output: &mut [f32], weights: &[f32], radius: usize) {
    let center_weight = weights[radius];
    let (blocks, rest) = output.as_chunks_mut::<BLOCK>();
    for (index, block) in blocks.iter_mut().enumerate() {
        let x = index * BLOCK;
        let middle = block_at(padded, x + radius);
        let mut sums = [0.0_f32; BLOCK];
        for (sum, &value) in sums.iter_mut().zip(middle) {
            *sum = center_weight * value;
        }
        for (k, &weight) in weights[radius + 1..].iter().enumerate() {
            let k = k + 1;
            let left = block_at(padded, x + radius - k);
            let right = block_at(padded, x + radius + k);
            for ((sum, &l), &r) in sums.iter_mut().zip(left).zip(right) {
                *sum += weight * (l + r);
            }
        }
        *block = sums;
    }
    let x = blocks.len() * BLOCK;
    for (offset, out) in rest.iter_mut().enumerate() {
        let center = x + offset + radius;
        let mut sum = center_weight * padded[center];
        for k in 1..=radius {
            sum += weights[radius + k] * (padded[center - k] + padded[center + k]);
        }
        *out = sum;
    }
}

/// Vertical pass for one output row: `out = sum_k w(k) * rows(mirrored y + k)`, `BLOCK` columns at a time so that their sums
/// stay in registers while the rows above and below stream by. `neighbours` is scratch for the row pairs.
#[inline]
fn accumulate_rows<'a>(
    input: &'a [f32],
    out: &mut [f32],
    y: usize,
    height: usize,
    weights: &[f32],
    radius: usize,
    neighbours: &mut Vec<(&'a [f32], &'a [f32])>,
) {
    let width = out.len();
    let center_weight = weights[radius];
    let own = &input[y * width..(y + 1) * width];
    neighbours.clear();
    for k in 1..=radius {
        let above_row = GaussianBlur::mirrored(y as i64 - k as i64, height);
        let below_row = GaussianBlur::mirrored((y + k) as i64, height);
        neighbours.push((
            &input[above_row * width..(above_row + 1) * width],
            &input[below_row * width..(below_row + 1) * width],
        ));
    }
    let (blocks, rest) = out.as_chunks_mut::<BLOCK>();
    for (index, block) in blocks.iter_mut().enumerate() {
        let x = index * BLOCK;
        let mut sums = [0.0_f32; BLOCK];
        for (sum, &value) in sums.iter_mut().zip(block_at(own, x)) {
            *sum = center_weight * value;
        }
        for (&weight, &(above, below)) in weights[radius + 1..].iter().zip(neighbours.iter()) {
            let (a, b) = (block_at(above, x), block_at(below, x));
            for ((sum, &a), &b) in sums.iter_mut().zip(a).zip(b) {
                *sum += weight * (a + b);
            }
        }
        *block = sums;
    }
    let first_rest = blocks.len() * BLOCK;
    for (offset, value) in rest.iter_mut().enumerate() {
        let x = first_rest + offset;
        let mut sum = center_weight * own[x];
        for (&weight, &(above, below)) in weights[radius + 1..].iter().zip(neighbours.iter()) {
            sum += weight * (above[x] + below[x]);
        }
        *value = sum;
    }
}

/// Horizontal then vertical pass for a plane without gaps. Rows are independent in both passes, so each pass splits them
/// across the cores.
fn blurred_complete(
    plane: &[f32],
    width: usize,
    height: usize,
    kernel: &[f32],
    radius: usize,
) -> Vec<f32> {
    let mut result = vec![0.0_f32; plane.len()];
    let mut scratch = vec![0.0_f32; plane.len()];
    blurred_complete_into(
        plane,
        &mut result,
        &mut scratch,
        width,
        height,
        kernel,
        radius,
    );
    result
}

/// [`blurred_complete`] into `result`, with `scratch` for the horizontal pass (all three of the plane's size), so an
/// iteration that blurs many times allocates once. Both passes write straight into their output, a few rows per task.
pub(crate) fn blurred_complete_into(
    plane: &[f32],
    result: &mut [f32],
    scratch: &mut [f32],
    width: usize,
    height: usize,
    kernel: &[f32],
    radius: usize,
) {
    // On the pool of the thread limit (`threads`).
    crate::threads::install(|| {
        scratch
            .par_chunks_mut(width * ROWS_PER_TASK)
            .enumerate()
            .for_each(|(task, block)| {
                let mut padded = vec![0.0_f32; width + 2 * radius];
                for (row_in_block, output) in block.chunks_mut(width).enumerate() {
                    let y = task * ROWS_PER_TASK + row_in_block;
                    fill_padded(&mut padded, &plane[y * width..(y + 1) * width], radius);
                    convolve(&padded, output, kernel, radius);
                }
            });
        let horizontal: &[f32] = scratch;
        result
            .par_chunks_mut(width * ROWS_PER_TASK)
            .enumerate()
            .for_each(|(task, block)| {
                let mut neighbours = Vec::with_capacity(radius);
                for (row_in_block, output) in block.chunks_mut(width).enumerate() {
                    let y = task * ROWS_PER_TASK + row_in_block;
                    accumulate_rows(
                        horizontal,
                        output,
                        y,
                        height,
                        kernel,
                        radius,
                        &mut neighbours,
                    );
                }
            });
    });
}

/// The same blur for a plane with NaN pixels: the weighted sums of the values (NaN counted as 0) and of the weights (0
/// for NaN) are blurred side by side, and divided at the end.
fn blurred_with_gaps(
    plane: &[f32],
    width: usize,
    height: usize,
    kernel: &[f32],
    radius: usize,
) -> Vec<f32> {
    let values: Vec<f32> = plane
        .iter()
        .map(|&value| if value.is_nan() { 0.0 } else { value })
        .collect();
    let present: Vec<f32> = plane
        .iter()
        .map(|&value| if value.is_nan() { 0.0 } else { 1.0 })
        .collect();
    let sums = blurred_complete(&values, width, height, kernel, radius);
    let totals = blurred_complete(&present, width, height, kernel, radius);
    // A pixel with data has its own weight in the total, so it is never zero there.
    plane
        .iter()
        .zip(sums.iter().zip(&totals))
        .map(|(&original, (&sum, &total))| {
            if original.is_nan() {
                f32::NAN
            } else {
                sum / total
            }
        })
        .collect()
}

impl ImageBuffer {
    /// Every channel blurred with a Gaussian of standard deviation `sigma` pixels (see [`GaussianBlur`]). Size, channel
    /// layout and metadata are kept.
    pub fn gaussian_blurred(&self, sigma: f64) -> ImageBuffer {
        if !(sigma > 0.0) {
            return self.clone();
        }
        let kernel = GaussianBlur::kernel(sigma);
        let radius = kernel.len() / 2;
        let (width, height) = (self.width(), self.height());
        // Zeroed memory is mapped lazily, so the pages are first touched by the threads that write them, not by a copy of the
        // whole image first.
        let Ok(zeroed) = ImageBuffer::filled(width, height, self.channel_count(), 0.0) else {
            return self.clone();
        };
        let mut result = zeroed.with_metadata(self.metadata.clone());
        // One buffer of the horizontal pass for all the channels that have no gaps.
        let mut scratch = Vec::new();
        for channel in 0..self.channel_count() {
            let range = self.channel_range(channel);
            let plane = &self.pixels()[range.clone()];
            let target = &mut result.pixels_mut()[range];
            if has_gaps(plane) {
                target.copy_from_slice(&blurred_with_gaps(plane, width, height, &kernel, radius));
            } else {
                scratch.resize(plane.len(), 0.0);
                blurred_complete_into(plane, target, &mut scratch, width, height, &kernel, radius);
            }
        }
        result
    }
}
