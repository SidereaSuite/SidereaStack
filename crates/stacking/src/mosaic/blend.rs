//! Swift: `Mosaic/MosaicBlend.swift`. Blending the tiles of a mosaic into one image (SIDEREA-156). Every tile pixel carries a weight
//!
//! ```text
//! coverage x feather / noise^2
//! ```
//!
//! `coverage` is the share of the tile's frames that have data there (the dithered rim has few), `feather` falls smoothly to 0
//! towards the edge of the tile's data so that a seam fades instead of showing a line, and `1 / noise^2` is the inverse-variance
//! weight, best for averaging: the deeper tile dominates where tiles overlap. The mosaic is the weighted mean of the tiles' values,
//! each brought to the common level by its [`BackgroundModel`].

use std::ops::Range;

use stack_core::{DistanceTransform, ImageBuffer, ImageError};

use super::background::BackgroundModel;
use super::grid::PixelRect;

/// The feather reaches this share of the shorter side of the tile (360 px for 6000 x 4000).
const FEATHER_SHARE: f32 = 0.06;
/// Noise below this (a flat tile, a measurement gone wrong) counts as this much, so that `1 / noise^2` stays finite: the pixel
/// values are Float32 around 0...1 and cannot be told apart below a few 1e-8 anyway.
const MINIMUM_NOISE: f64 = 1e-6;

pub struct MosaicBlend;

impl MosaicBlend {
    /// The width of the feather of a tile of this size, in pixels.
    pub fn feather_width(tile_width: usize, tile_height: usize) -> f32 {
        FEATHER_SHARE * tile_width.min(tile_height) as f32
    }

    /// The weights of one tile, one per pixel, 0 where the tile has no data (a `coverage` of 0 or NaN).
    ///
    /// The distance of a pixel to the nearest pixel without data (or the edge of the image) decides the feather:
    /// `smoothstep(distance / feather)`, 1 from `feather` pixels inwards. A feather wider than the overlap of two tiles still
    /// blends without a step, because the weights are normalized where the tiles meet.
    ///
    /// An error for an empty tile or a `coverage` that is not `width * height` long.
    pub fn weights(
        coverage: &[f32],
        width: usize,
        height: usize,
        feather: f32,
        noise: f64,
    ) -> Result<Vec<f32>, ImageError> {
        let valid: Vec<bool> = coverage.iter().map(|&value| value > 0.0).collect();
        let reach = feather.max(1.0);
        let distance = DistanceTransform::edge_distance(&valid, width, height, reach)?;
        let noise = noise.max(MINIMUM_NOISE);
        let inverse_variance = (1.0 / (noise * noise)) as f32;
        let mut weights = vec![0.0_f32; coverage.len()];
        for (index, weight) in weights.iter_mut().enumerate() {
            if valid[index] {
                let t = distance[index] / reach;
                *weight = coverage[index].min(1.0) * (t * t * (3.0 - 2.0 * t)) * inverse_variance;
            }
        }
        Ok(weights)
    }

    /// Adds the rows of one tile that fall into the band `rows` of the canvas to the running weighted mean.
    ///
    /// - `band` and `weights` hold the tile's box rows `max(rows.start, box.y) .. min(rows.end, box.y + box.height)` (as many rows,
    ///   as wide as the box), `weights` with one value per pixel ([`weights`](Self::weights)).
    /// - `sum` is the canvas, as wide as the mosaic; it holds the mean of the tiles added so far and 0 where none has data.
    ///   `weight_sum` is the total weight of the band only (canvas width x `rows.len()`), starting at 0.
    /// - The tile's value is `scale * value + plane(x, y)` of `model`; a pixel with weight 0 or a NaN value adds nothing.
    ///
    /// The mean is kept as a running mean, `mean += (value - mean) * w / (sum of w)`, so a pixel only one tile has data for gets
    /// that tile's value exactly (a division of a weighted sum could round it), and no sum of large weights builds up.
    ///
    /// Panics when the sizes do not fit each other (band, weights, box, canvas, model): the caller cuts all of them from the same box
    /// and rows, so that is a bug, never a property of the data.
    pub fn accumulate(
        band: &ImageBuffer,
        weights: &[f32],
        model: &BackgroundModel,
        box_: PixelRect,
        rows: Range<usize>,
        sum: &mut ImageBuffer,
        weight_sum: &mut [f32],
    ) {
        let first = (rows.start as i64).max(box_.y);
        let last = (rows.end as i64).min(box_.y + box_.height);
        if first >= last {
            return;
        }
        assert!(
            band.width() as i64 == box_.width && band.height() as i64 == last - first,
            "The band does not hold the rows of the box inside the band"
        );
        assert_eq!(
            weights.len(),
            band.width() * band.height(),
            "One weight per pixel"
        );
        assert!(
            band.channel_count() == sum.channel_count()
                && model.planes.len() == sum.channel_count(),
            "The channel counts differ"
        );
        assert!(
            box_.x >= 0 && box_.x + box_.width <= sum.width() as i64 && last <= sum.height() as i64,
            "The box leaves the canvas"
        );
        assert_eq!(
            weight_sum.len(),
            sum.width() * rows.len(),
            "One total weight per pixel of the band"
        );

        let channels = band.channel_count();
        let canvas_width = sum.width();
        let canvas_plane = sum.pixels_per_channel();
        let band_plane = band.pixels_per_channel();
        let box_width = box_.width as usize;
        let box_x = box_.x as usize;
        let scale = model.scale as f32;
        // The part of each channel's plane that depends on the column.
        let columns: Vec<f32> = (0..box_width)
            .map(|x| model.u(box_.x + x as i64) as f32)
            .collect();
        let slope_u: Vec<f32> = model.planes.iter().map(|p| p.slope_u as f32).collect();
        let source = band.pixels();

        // One job per canvas row: the row of every channel plane and the row of the band's total weights. The slices are disjoint, so
        // the rows can go to several threads.
        struct RowJob<'a> {
            tile_row: usize,
            canvas_row: i64,
            channels: Vec<&'a mut [f32]>,
            total: &'a mut [f32],
        }
        let (first_row, row_count) = (first as usize, (last - first) as usize);
        let mut per_channel: Vec<std::vec::IntoIter<&mut [f32]>> = sum
            .pixels_mut()
            .chunks_mut(canvas_plane)
            .map(|plane| {
                plane
                    .chunks_mut(canvas_width)
                    .skip(first_row)
                    .take(row_count)
                    .collect::<Vec<_>>()
                    .into_iter()
            })
            .collect();
        let band_first = first_row - rows.start;
        let mut totals = weight_sum
            .chunks_mut(canvas_width)
            .skip(band_first)
            .take(row_count);
        let mut jobs: Vec<RowJob> = Vec::with_capacity(row_count);
        for tile_row in 0..row_count {
            let (Some(total), Some(rows_of_channels)) = (
                totals.next(),
                per_channel
                    .iter_mut()
                    .map(Iterator::next)
                    .collect::<Option<Vec<_>>>(),
            ) else {
                break;
            };
            jobs.push(RowJob {
                tile_row,
                canvas_row: first + tile_row as i64,
                channels: rows_of_channels,
                total,
            });
        }

        let process = |job: &mut RowJob| {
            let v = model.v(job.canvas_row);
            let row_offsets: Vec<f32> = model
                .planes
                .iter()
                .map(|plane| (plane.offset + plane.slope_v * v) as f32)
                .collect();
            for (x, &column) in columns.iter().enumerate().take(box_width) {
                let index = job.tile_row * box_width + x;
                let w = weights[index];
                if w <= 0.0 || w.is_nan() {
                    continue;
                }
                if (0..channels).any(|channel| source[channel * band_plane + index].is_nan()) {
                    continue;
                }
                let before = job.total[box_x + x];
                let after = before + w;
                for channel in 0..channels {
                    let value = scale * source[channel * band_plane + index]
                        + row_offsets[channel]
                        + slope_u[channel] * column;
                    let target = &mut job.channels[channel][box_x + x];
                    *target = if before == 0.0 {
                        value
                    } else {
                        *target + (value - *target) * (w / after)
                    };
                }
                job.total[box_x + x] = after;
            }
        };

        let threads = stack_core::threads::limit();
        // Small bands are not worth a thread.
        if threads <= 1 || jobs.len() * box_width < 1 << 16 {
            for job in &mut jobs {
                process(job);
            }
        } else {
            let chunk = jobs.len().div_ceil(threads).max(1);
            std::thread::scope(|scope| {
                for part in jobs.chunks_mut(chunk) {
                    let process = &process;
                    scope.spawn(move || {
                        for job in part {
                            process(job);
                        }
                    });
                }
            });
        }
    }
}
