//! Swift: `StarletTransform`, the undecimated "a trous" wavelet transform with the B3-spline scaling function.

use crate::error::ImageError;
use rayon::prelude::*;

use crate::gaussian_blur::{GaussianBlur, check_plane};
use crate::image_buffer::ImageBuffer;

/// Rows one parallel task smooths.
const ROWS_PER_TASK: usize = 8;
/// Values one parallel task of a plane-wide sum handles.
const VALUES_PER_TASK: usize = 1 << 16;

/// The undecimated "a trous" wavelet transform with the B3-spline scaling function, also called the starlet transform.
///
/// A plane `c0` is smoothed again and again with the separable kernel `[1, 4, 6, 4, 1] / 16`, whose taps are spread `2^j`
/// pixels apart at step j ("with holes", a trous), so each step sees structures twice as large as the last:
///
/// ```text
/// c(j+1) = H(j) * c(j)        w(j+1) = c(j) - c(j+1)        c0 = c(J) + w1 + ... + w(J)
/// ```
///
/// `details` holds the layers w1 ... wJ (fine to coarse), `residual` the smooth remainder c(J). Nothing is decimated, so
/// every layer has the size of the plane, and the sum of all layers plus the residual gives the plane back exactly (up to
/// float rounding). Layers are zero-mean and localize structure at one scale, which makes them well suited to separating
/// noise (strong in the fine layers, weak in the coarse ones) from signal.
///
/// The image border is mirrored without repeating the edge pixel (... 2 1 0 1 2 ...); any overshoot, however large, is
/// folded back, so images smaller than the kernel work too.
///
/// J.-L. Starck, J. Fadili, F. Murtagh, "The undecimated wavelet decomposition and its reconstruction", IEEE Transactions
/// on Image Processing 16(2), 297-309, 2007; J.-L. Starck, F. Murtagh, "Astronomical Image and Data Analysis", Springer,
/// 2nd ed. 2006.
#[derive(Debug, Clone, PartialEq)]
pub struct StarletTransform {
    width: usize,
    height: usize,
    /// Layers w1 ... wJ, finest first, each `width` x `height`.
    pub details: Vec<Vec<f32>>,
    /// The smoothest plane c(J).
    pub residual: Vec<f32>,
}

impl StarletTransform {
    /// The standard deviation of each detail layer (w1 ... w6) for white Gaussian noise of sigma = 1 in the plane. Layer j of
    /// noise with deviation sigma therefore has deviation `sigma * NOISE_RATIOS[j - 1]`. They are the root of the summed
    /// squares of each layer's filter (the layer's response to a single unit pixel), which the tests recompute.
    pub const NOISE_RATIOS: [f32; 6] = [0.8908, 0.2007, 0.0855, 0.0412, 0.0204, 0.0102];

    /// Decomposes `plane` (`width` x `height`, row by row) into `layers` detail layers and a residual. An error if the plane
    /// does not match its dimensions or `layers` is 0.
    pub fn new(
        plane: &[f32],
        width: usize,
        height: usize,
        layers: usize,
    ) -> Result<StarletTransform, ImageError> {
        check_plane(plane, width, height)?;
        if layers == 0 {
            return Err(ImageError::ZeroParameter("layers"));
        }
        let count = plane.len();
        let mut details = Vec::with_capacity(layers);
        // The smoothed plane of the last layer (`None` for the first, which reads `plane` itself), the buffer the layer before
        // left free, and the buffer of the horizontal pass: three planes for any number of layers.
        let mut current: Option<Vec<f32>> = None;
        let mut spare: Option<Vec<f32>> = None;
        let mut scratch = vec![0.0_f32; count];
        for layer in 0..layers {
            let mut next = spare.take().unwrap_or_else(|| vec![0.0_f32; count]);
            let mut detail = vec![0.0_f32; count];
            let source: &[f32] = current.as_deref().unwrap_or(plane);
            smooth_into(
                source,
                &mut next,
                Some(&mut detail),
                &mut scratch,
                width,
                height,
                1 << layer,
                true,
            );
            details.push(detail);
            spare = current.replace(next);
        }
        let residual = current.unwrap_or_default();
        Ok(StarletTransform {
            width,
            height,
            details,
            residual,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// The plane the layers and the residual add up to. After changing `details` (denoising, sharpening) this is the
    /// processed plane.
    pub fn reconstructed(&self) -> Vec<f32> {
        let mut result = self.residual.clone();
        crate::threads::install(|| {
            for detail in &self.details {
                result
                    .par_chunks_mut(VALUES_PER_TASK)
                    .zip(detail.par_chunks(VALUES_PER_TASK))
                    .for_each(|(sums, layer)| {
                        for (sum, &value) in sums.iter_mut().zip(layer) {
                            *sum += value;
                        }
                    });
            }
        });
        result
    }
}

impl ImageBuffer {
    /// The starlet transform of one channel; an error for a channel the image does not have or `layers` of 0.
    pub fn starlet_transform(
        &self,
        channel: usize,
        layers: usize,
    ) -> Result<StarletTransform, ImageError> {
        let plane = self
            .channel(channel)
            .ok_or(ImageError::UnsupportedChannelCount(channel))?;
        StarletTransform::new(plane, self.width(), self.height(), layers)
    }
}

/// `H * plane` with the taps `step` pixels apart: one smoothing step of the transform, for callers that need the cascade of
/// smoothed planes itself (star removal) and not the differences between them.
/// Runs on the calling thread only: a caller that already works on many small planes side by side gains nothing from splitting each
/// one, and a worker that waited for its own split rows would take up another group's work meanwhile.
pub(crate) fn smoothed(plane: &[f32], width: usize, height: usize, step: usize) -> Vec<f32> {
    let mut target = vec![0.0_f32; plane.len()];
    let mut scratch = vec![0.0_f32; plane.len()];
    smooth_into(
        plane,
        &mut target,
        None,
        &mut scratch,
        width,
        height,
        step,
        false,
    );
    target
}

/// `target = H * source` with the taps `step` pixels apart: a horizontal pass into `scratch`, then a vertical one. With
/// `detail`, the vertical pass also writes `source - target`, the layer of the transform, while it has the values at hand.
/// All the planes have the size of `source`. Both passes write straight into their output, a few rows per task, on all cores
/// when `parallel` is set and on the calling thread when not.
#[allow(clippy::too_many_arguments)]
fn smooth_into(
    source: &[f32],
    target: &mut [f32],
    detail: Option<&mut [f32]>,
    scratch: &mut [f32],
    width: usize,
    height: usize,
    step: usize,
    parallel: bool,
) {
    let padding = 2 * step;
    let block_len = width * ROWS_PER_TASK;
    let horizontal_rows = |task: usize, block: &mut [f32]| {
        // The row with a mirrored margin of 2 * step on either side, so the loop below needs no checks.
        let mut padded = vec![0.0_f32; width + 2 * padding];
        for (row_in_block, out) in block.chunks_mut(width).enumerate() {
            let y = task * ROWS_PER_TASK + row_in_block;
            let row = &source[y * width..(y + 1) * width];
            for x in 0..padding {
                padded[x] = row[GaussianBlur::mirrored(x as i64 - padding as i64, width)];
                padded[padding + width + x] =
                    row[GaussianBlur::mirrored((width + x) as i64, width)];
            }
            padded[padding..padding + width].copy_from_slice(row);
            // Tap k sits at x + (k - 2) * step, which is padded index x + k * step.
            let tap = |k: usize| &padded[k * step..k * step + width];
            let (p0, p1, p2, p3, p4) = (tap(0), tap(1), tap(2), tap(3), tap(4));
            for (x, value) in out.iter_mut().enumerate() {
                let sum: f32 = p0[x] + 4.0 * p1[x] + 6.0 * p2[x] + 4.0 * p3[x] + p4[x];
                *value = sum * (1.0 / 16.0);
            }
        }
    };
    if parallel {
        crate::threads::install(|| {
            scratch
                .par_chunks_mut(block_len)
                .enumerate()
                .for_each(|(task, block)| horizontal_rows(task, block));
        });
    } else {
        for (task, block) in scratch.chunks_mut(block_len).enumerate() {
            horizontal_rows(task, block);
        }
    }

    let horizontal: &[f32] = scratch;
    let row_at = |y: usize, offset: i64| {
        let index = GaussianBlur::mirrored(y as i64 + offset, height);
        &horizontal[index * width..(index + 1) * width]
    };
    let vertical_rows = |task: usize, block: &mut [f32], mut layer: Option<&mut [f32]>| {
        for (row_in_block, out) in block.chunks_mut(width).enumerate() {
            let y = task * ROWS_PER_TASK + row_in_block;
            let (r0, r1, r2, r3, r4) = (
                row_at(y, -2 * step as i64),
                row_at(y, -(step as i64)),
                row_at(y, 0),
                row_at(y, step as i64),
                row_at(y, 2 * step as i64),
            );
            for (x, value) in out.iter_mut().enumerate() {
                let sum: f32 = r0[x] + 4.0 * r1[x] + 6.0 * r2[x] + 4.0 * r3[x] + r4[x];
                *value = sum * (1.0 / 16.0);
            }
            if let Some(layer) = layer.as_deref_mut() {
                let fine = &source[y * width..(y + 1) * width];
                let layer_row = &mut layer[row_in_block * width..(row_in_block + 1) * width];
                for ((difference, &f), &c) in layer_row.iter_mut().zip(fine).zip(out.iter()) {
                    *difference = f - c;
                }
            }
        }
    };
    match (parallel, detail) {
        (true, Some(detail)) => crate::threads::install(|| {
            target
                .par_chunks_mut(block_len)
                .zip(detail.par_chunks_mut(block_len))
                .enumerate()
                .for_each(|(task, (block, layer))| vertical_rows(task, block, Some(layer)));
        }),
        (true, None) => crate::threads::install(|| {
            target
                .par_chunks_mut(block_len)
                .enumerate()
                .for_each(|(task, block)| vertical_rows(task, block, None));
        }),
        (false, Some(detail)) => {
            for (task, (block, layer)) in target
                .chunks_mut(block_len)
                .zip(detail.chunks_mut(block_len))
                .enumerate()
            {
                vertical_rows(task, block, Some(layer));
            }
        }
        (false, None) => {
            for (task, block) in target.chunks_mut(block_len).enumerate() {
                vertical_rows(task, block, None);
            }
        }
    }
}
