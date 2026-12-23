//! Swift: `CalibrationMath.swift`. Pixel math shared by master-frame building and light calibration: subtracting masters,
//! normalizing to the median, dividing by the flat and correcting hot and cold pixels. Pure functions on one image, no file
//! access. Rust cannot add methods to `ImageBuffer` from another crate, so they are the extension trait [`CalibrationMath`].

use stack_core::{ImageBuffer, ImageError, median};

/// Flat values at or below this are not divided by: the flat is normalized to 1, so a value this small is a dead edge or a dust
/// shadow whose division would blow noise up instead of correcting vignetting (Swift: `ImageBuffer.minimumFlatValue`).
pub const MINIMUM_FLAT_VALUE: f32 = 0.05;

/// The calibration operations on an image (Swift: `extension ImageBuffer` in `CalibrationMath.swift`). Where Swift stops the
/// program on mismatching images, these return `ImageError::LayoutMismatch`.
pub trait CalibrationMath {
    /// `self - master`, pixel by pixel; the metadata of `self` is kept.
    fn subtracting(&self, master: &ImageBuffer) -> Result<ImageBuffer, ImageError>;

    /// `self - factor * master`, pixel by pixel; the metadata of `self` is kept. `factor` scales a dark to a different exposure
    /// time. Both images must have the same size and channel count.
    fn subtracting_scaled(
        &self,
        master: &ImageBuffer,
        factor: f32,
    ) -> Result<ImageBuffer, ImageError>;

    /// Divides the image by its median so the level becomes 1. An image with a `bayer_pattern` is normalized per CFA position:
    /// each of the four pixel grids (x mod 2, y mod 2) by its own median, because a single median would leave the color channels
    /// at different levels and tint the master flat. Without a pattern the whole channel shares one median. NaN is ignored when
    /// taking medians; a median that is zero or negative leaves that part of the image unchanged.
    fn normalized_to_median(&self) -> ImageBuffer;

    /// `self / flat` wherever the flat is above [`MINIMUM_FLAT_VALUE`]; other pixels (and NaN flat values) stay as they are. Both
    /// images must have the same size and channel count.
    fn dividing_by_flat(&self, flat: &ImageBuffer) -> Result<ImageBuffer, ImageError>;

    /// Replaces hot and cold pixels by the median of their same-color neighbours (at most 8).
    ///
    /// A pixel is an outlier when it differs from that local median by more than `sigma` times the noise of its sub-grid
    /// (1.4826 * MAD of all pixels of the same CFA position, so each color is judged by its own level), and when its direct
    /// neighbours do not share the excess. A star's core also towers over the same-color pixels two steps away on undersampled OSC
    /// data, but it lifts its direct neighbours too; a hot pixel stands alone. Each neighbour's excess is measured against its own
    /// same-color median, so the CFA levels don't matter. Without a `bayer_pattern` the same-color neighbours are the direct ones.
    /// NaN is left alone and ignored.
    fn correcting_outliers(&self, sigma: f32) -> ImageBuffer;
}

fn same_layout(first: &ImageBuffer, second: &ImageBuffer) -> Result<(), ImageError> {
    if first.width() == second.width()
        && first.height() == second.height()
        && first.channel_count() == second.channel_count()
    {
        Ok(())
    } else {
        Err(ImageError::LayoutMismatch)
    }
}

/// Median of values that are neither empty nor NaN.
fn median_of(values: &mut [f32]) -> f32 {
    median(values).unwrap_or(0.0)
}

impl CalibrationMath for ImageBuffer {
    fn subtracting(&self, master: &ImageBuffer) -> Result<ImageBuffer, ImageError> {
        self.subtracting_scaled(master, 1.0)
    }

    fn subtracting_scaled(
        &self,
        master: &ImageBuffer,
        factor: f32,
    ) -> Result<ImageBuffer, ImageError> {
        same_layout(self, master)?;
        let mut result = self.clone();
        for (pixel, master) in result.pixels_mut().iter_mut().zip(master.pixels()) {
            *pixel -= factor * master;
        }
        Ok(result)
    }

    fn normalized_to_median(&self) -> ImageBuffer {
        let step = if self.metadata.bayer_pattern.is_none() {
            1
        } else {
            2
        };
        let (width, height) = (self.width(), self.height());
        let mut result = self.clone();
        for channel in 0..self.channel_count() {
            let offset = self.channel_range(channel).start;
            for cell_y in 0..step.min(height) {
                for cell_x in 0..step.min(width) {
                    let mut values =
                        Vec::with_capacity(self.pixels_per_channel() / (step * step) + 1);
                    for y in (cell_y..height).step_by(step) {
                        for x in (cell_x..width).step_by(step) {
                            let value = self.pixels()[offset + y * width + x];
                            if !value.is_nan() {
                                values.push(value);
                            }
                        }
                    }
                    if values.is_empty() {
                        continue;
                    }
                    let median = median_of(&mut values);
                    if median <= 0.0 {
                        continue;
                    }
                    for y in (cell_y..height).step_by(step) {
                        for x in (cell_x..width).step_by(step) {
                            result.pixels_mut()[offset + y * width + x] /= median;
                        }
                    }
                }
            }
        }
        result
    }

    fn dividing_by_flat(&self, flat: &ImageBuffer) -> Result<ImageBuffer, ImageError> {
        same_layout(self, flat)?;
        let mut result = self.clone();
        for (pixel, flat) in result.pixels_mut().iter_mut().zip(flat.pixels()) {
            if *flat > MINIMUM_FLAT_VALUE {
                *pixel /= flat;
            }
        }
        Ok(result)
    }

    fn correcting_outliers(&self, sigma: f32) -> ImageBuffer {
        let step = if self.metadata.bayer_pattern.is_none() {
            1
        } else {
            2
        };
        let (width, height) = (self.width(), self.height());
        let per_channel = self.pixels_per_channel();
        let mut result = self.clone();
        let mut scratch = [0.0_f32; 8];
        for channel in 0..self.channel_count() {
            let offset = self.channel_range(channel).start;
            let source = &self.pixels()[offset..offset + per_channel];
            // Pass 1: every pixel's excess over the median of its same-color neighbours (NaN where unknown).
            let mut local = vec![f32::NAN; per_channel];
            let mut excess = vec![f32::NAN; per_channel];
            for y in 0..height {
                for x in 0..width {
                    let value = source[y * width + x];
                    if value.is_nan() {
                        continue;
                    }
                    let count = gather_sorted(&mut scratch, x, y, step, width, height, |nx, ny| {
                        source[ny * width + nx]
                    });
                    if count < 3 {
                        continue;
                    }
                    let median = middle_of(&scratch, count);
                    local[y * width + x] = median;
                    excess[y * width + x] = value - median;
                }
            }

            // Pass 2: per CFA position the noise threshold, then the outliers that stand alone.
            for cell_y in 0..step.min(height) {
                for cell_x in 0..step.min(width) {
                    let mut values = Vec::new();
                    for y in (cell_y..height).step_by(step) {
                        for x in (cell_x..width).step_by(step) {
                            let value = source[y * width + x];
                            if !value.is_nan() {
                                values.push(value);
                            }
                        }
                    }
                    if values.len() <= 1 {
                        continue;
                    }
                    let center = median_of(&mut values);
                    for value in &mut values {
                        *value = (*value - center).abs();
                    }
                    let threshold = sigma * 1.4826 * median_of(&mut values);
                    // No measurable noise (quantized or clipped data): every small step would count as an outlier.
                    if threshold.is_nan() || threshold <= 0.0 {
                        continue;
                    }

                    for y in (cell_y..height).step_by(step) {
                        for x in (cell_x..width).step_by(step) {
                            let own = excess[y * width + x];
                            if own.is_nan() || own.abs() <= threshold {
                                continue;
                            }
                            let count =
                                gather_sorted(&mut scratch, x, y, 1, width, height, |nx, ny| {
                                    excess[ny * width + nx]
                                });
                            // Neighbours lifted by at least a quarter of this pixel's excess, in the same direction: a star (or
                            // other real structure), not a defect.
                            let direction = if own > 0.0 { 1.0 } else { -1.0 };
                            if count > 0 && middle_of(&scratch, count) * direction > own.abs() / 4.0
                            {
                                continue;
                            }
                            result.pixels_mut()[offset + y * width + x] = local[y * width + x];
                        }
                    }
                }
            }
        }
        result
    }
}

/// Collects the non-NaN values of the up to 8 pixels at `distance` around (x, y), sorted ascending into `scratch` (insertion sort,
/// no allocation). Returns how many there are.
fn gather_sorted(
    scratch: &mut [f32; 8],
    x: usize,
    y: usize,
    distance: usize,
    width: usize,
    height: usize,
    value: impl Fn(usize, usize) -> f32,
) -> usize {
    let mut count = 0;
    for dy in -1_isize..=1 {
        for dx in -1_isize..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = x as isize + dx * distance as isize;
            let ny = y as isize + dy * distance as isize;
            if nx < 0 || nx >= width as isize || ny < 0 || ny >= height as isize {
                continue;
            }
            let neighbour = value(nx as usize, ny as usize);
            if neighbour.is_nan() {
                continue;
            }
            let mut position = count;
            while position > 0 && scratch[position - 1] > neighbour {
                scratch[position] = scratch[position - 1];
                position -= 1;
            }
            scratch[position] = neighbour;
            count += 1;
        }
    }
    count
}

/// The median of the first `count` values of an ascending list.
fn middle_of(sorted: &[f32; 8], count: usize) -> f32 {
    if count.is_multiple_of(2) {
        (sorted[count / 2 - 1] + sorted[count / 2]) / 2.0
    } else {
        sorted[count / 2]
    }
}
