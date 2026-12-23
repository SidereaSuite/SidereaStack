//! Swift: `DistanceTransform`, the distance of every valid pixel to the nearest invalid one.

use crate::error::ImageError;

/// Distance of the pixels of a mask to its edge.
pub struct DistanceTransform;

impl DistanceTransform {
    /// Chamfer 3-4 distance (two passes, O(n)) of every valid pixel to the nearest invalid one or the image border, in
    /// pixels, capped at `cap`. Invalid pixels get 0.
    ///
    /// The border counts as invalid pixels just outside the image, so a valid pixel in the first row has distance 1. The
    /// 3-4 weights (3 for a step along a row or column, 4 for a diagonal one) are within about 8 % of the Euclidean
    /// distance, which is plenty for a feather weight.
    ///
    /// An error for an empty image or a `valid` plane that does not have `width * height` entries (Swift stops there).
    pub fn edge_distance(
        valid: &[bool],
        width: usize,
        height: usize,
        cap: f32,
    ) -> Result<Vec<f32>, ImageError> {
        if width == 0 || height == 0 {
            return Err(ImageError::EmptyImage { width, height });
        }
        if valid.len() != width * height {
            return Err(ImageError::SizeMismatch {
                expected: width * height,
                actual: valid.len(),
            });
        }
        // Work in chamfer units (a third of a pixel per orthogonal step); outside the image the distance is 0.
        let mut distance: Vec<f32> = valid
            .iter()
            .map(|&ok| if ok { f32::INFINITY } else { 0.0 })
            .collect();

        let at = |distance: &[f32], x: i64, y: i64| -> f32 {
            if x < 0 || y < 0 || x >= width as i64 || y >= height as i64 {
                0.0
            } else {
                distance[y as usize * width + x as usize]
            }
        };

        // Forward pass: neighbours to the left and above.
        for y in 0..height as i64 {
            for x in 0..width as i64 {
                let index = y as usize * width + x as usize;
                if !valid[index] {
                    continue;
                }
                let best = (at(&distance, x - 1, y) + 3.0)
                    .min(at(&distance, x, y - 1) + 3.0)
                    .min(at(&distance, x - 1, y - 1) + 4.0)
                    .min(at(&distance, x + 1, y - 1) + 4.0);
                distance[index] = distance[index].min(best);
            }
        }
        // Backward pass: neighbours to the right and below.
        for y in (0..height as i64).rev() {
            for x in (0..width as i64).rev() {
                let index = y as usize * width + x as usize;
                if !valid[index] {
                    continue;
                }
                let best = (at(&distance, x + 1, y) + 3.0)
                    .min(at(&distance, x, y + 1) + 3.0)
                    .min(at(&distance, x + 1, y + 1) + 4.0)
                    .min(at(&distance, x - 1, y + 1) + 4.0);
                distance[index] = distance[index].min(best);
            }
        }
        Ok(distance.into_iter().map(|d| (d / 3.0).min(cap)).collect())
    }
}
