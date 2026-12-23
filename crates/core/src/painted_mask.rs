//! Swift: `PaintedMask` (and `MaskRegion`), the mask a person paints by hand.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;

/// A rectangle of whole pixels, top-left origin like [`ImageBuffer`]. Coordinates may lie outside a mask (a brush at its
/// border); [`PaintedMask::clip`] brings it inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskRegion {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

impl MaskRegion {
    pub fn new(x: i64, y: i64, width: i64, height: i64) -> MaskRegion {
        MaskRegion {
            x,
            y,
            width,
            height,
        }
    }

    pub fn max_x(&self) -> i64 {
        self.x + self.width
    }

    pub fn max_y(&self) -> i64 {
        self.y + self.height
    }

    pub fn area(&self) -> i64 {
        self.width * self.height
    }

    /// The smallest rectangle that holds both.
    pub fn union(&self, other: &MaskRegion) -> MaskRegion {
        let min_x = self.x.min(other.x);
        let min_y = self.y.min(other.y);
        MaskRegion {
            x: min_x,
            y: min_y,
            width: self.max_x().max(other.max_x()) - min_x,
            height: self.max_y().max(other.max_y()) - min_y,
        }
    }
}

/// Source of the revisions: unique within the program, so equal revisions mean one change history.
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

fn new_revision() -> u64 {
    NEXT_REVISION.fetch_add(1, Ordering::Relaxed)
}

/// The mask a person paints by hand: one value per pixel of the image, 0...1, row by row, top row first. The step it is
/// chosen for changes the image where the value is high (`StepMaskKind::Painted`) or where it is low
/// (`StepMaskKind::OutsidePainted`).
///
/// It is the layer of one open image, not of a step: strokes change it, geometry steps carry it along, an edit project
/// stores it. A step that ran through it keeps the state it had at that moment (the values are shared until the next
/// stroke changes them, so keeping a state costs nothing), which is what makes a project replay the same result.
///
/// Equality compares the values; the [`revision`](PaintedMask::revision) is a quick answer to "did this change?" that is
/// new after every change and is kept by copies, so equal revisions are equal without looking at the pixels.
#[derive(Debug, Clone)]
pub struct PaintedMask {
    width: usize,
    height: usize,
    /// `width * height` values in 0...1.
    values: Arc<Vec<f32>>,
    revision: u64,
}

impl PartialEq for PaintedMask {
    fn eq(&self, other: &PaintedMask) -> bool {
        self.width == other.width
            && self.height == other.height
            && (self.revision == other.revision || self.values == other.values)
    }
}

/// `value` brought into 0...1 (NaN becomes 0), so a damaged file cannot hand the mask math nonsense.
fn unit(value: f32) -> f32 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}

impl PaintedMask {
    /// A mask of one value everywhere: 0 is nothing painted. An error for an empty image.
    pub fn new(width: usize, height: usize, value: f32) -> Result<PaintedMask, ImageError> {
        if width == 0 || height == 0 {
            return Err(ImageError::EmptyImage { width, height });
        }
        let count = width.checked_mul(height).ok_or(ImageError::TooLarge {
            width,
            height,
            channel_count: 1,
        })?;
        Ok(PaintedMask {
            width,
            height,
            values: Arc::new(vec![unit(value); count]),
            revision: new_revision(),
        })
    }

    /// A mask from `values` (row by row), brought into 0...1 (NaN becomes 0). An error for an empty image or a number of
    /// values that is not `width * height`.
    pub fn from_values(
        width: usize,
        height: usize,
        values: Vec<f32>,
    ) -> Result<PaintedMask, ImageError> {
        if width == 0 || height == 0 {
            return Err(ImageError::EmptyImage { width, height });
        }
        let expected = width.checked_mul(height).ok_or(ImageError::TooLarge {
            width,
            height,
            channel_count: 1,
        })?;
        if values.len() != expected {
            return Err(ImageError::SizeMismatch {
                expected,
                actual: values.len(),
            });
        }
        Ok(PaintedMask {
            width,
            height,
            values: Arc::new(values.into_iter().map(unit).collect()),
            revision: new_revision(),
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// `width * height` values in 0...1.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// New after every change and kept by copies: equal revisions mean equal masks.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// True when no pixel is painted.
    pub fn is_blank(&self) -> bool {
        self.values.iter().all(|&value| value == 0.0)
    }

    /// The same mask with every value set to `value` (0 clears it, 1 fills it).
    pub fn filled(&self, value: f32) -> PaintedMask {
        PaintedMask {
            width: self.width,
            height: self.height,
            values: Arc::new(vec![unit(value); self.values.len()]),
            revision: new_revision(),
        }
    }

    /// The values for changing; the caller calls [`PaintedMask::touch`] when it is done (a stroke touches once per point).
    pub(crate) fn values_mut(&mut self) -> &mut [f32] {
        Arc::make_mut(&mut self.values).as_mut_slice()
    }

    /// Marks the mask as changed: it gets a new revision.
    pub(crate) fn touch(&mut self) {
        self.revision = new_revision();
    }

    /// The values inside `rect` (clipped to the mask), row by row.
    pub(crate) fn region(&self, rect: &MaskRegion) -> Vec<f32> {
        let clipped = self.clip(rect);
        let mut result = Vec::with_capacity(clipped.area() as usize);
        for row in clipped.y..clipped.max_y() {
            let start = row as usize * self.width + clipped.x as usize;
            result.extend_from_slice(&self.values[start..start + clipped.width as usize]);
        }
        result
    }

    /// Writes `region` (as [`PaintedMask::region`] returns it) back into `rect`. False, and nothing written, when `rect`
    /// does not lie inside the mask or `region` does not have its size.
    pub(crate) fn set_region(&mut self, rect: &MaskRegion, region: &[f32]) -> bool {
        if self.clip(rect) != *rect || region.len() as i64 != rect.area() {
            return false;
        }
        let width = self.width;
        let values = Arc::make_mut(&mut self.values);
        for row in 0..rect.height as usize {
            let start = (rect.y as usize + row) * width + rect.x as usize;
            let source = row * rect.width as usize;
            values[start..start + rect.width as usize]
                .copy_from_slice(&region[source..source + rect.width as usize]);
        }
        self.touch();
        true
    }

    /// `rect` cut to the mask; empty (zero width or height) when they do not meet.
    pub(crate) fn clip(&self, rect: &MaskRegion) -> MaskRegion {
        let min_x = rect.x.max(0);
        let min_y = rect.y.max(0);
        let max_x = rect.max_x().min(self.width as i64);
        let max_y = rect.max_y().min(self.height as i64);
        MaskRegion {
            x: min_x,
            y: min_y,
            width: (max_x - min_x).max(0),
            height: (max_y - min_y).max(0),
        }
    }

    /// The mask for an image of another size: where the image is smaller along an axis each new pixel averages the pixels
    /// it covers, where it is larger the values are interpolated linearly (pixel centres aligned), and a mask of the size
    /// already is returned as it is. This is what a step meets when the mask no longer fits the image, and what the live
    /// preview uses for its shrunk copy. An error for an empty size.
    pub fn resampled(
        &self,
        new_width: usize,
        new_height: usize,
    ) -> Result<PaintedMask, ImageError> {
        if new_width == 0 || new_height == 0 {
            return Err(ImageError::EmptyImage {
                width: new_width,
                height: new_height,
            });
        }
        if new_width == self.width && new_height == self.height {
            return Ok(self.clone());
        }
        let horizontal = resampled_rows(&self.values, self.width, self.height, new_width);
        // The vertical pass works on the transposed picture, which turns it into the same row operation.
        let transposed = transposed(&horizontal, new_width, self.height);
        let vertical = resampled_rows(&transposed, self.height, new_width, new_height);
        let result = self::transposed(&vertical, new_height, new_width);
        PaintedMask::from_values(new_width, new_height, result)
    }

    /// The mask as a one-channel image, so a geometry module can move it like the picture (`carrying`).
    pub fn as_image(&self) -> ImageBuffer {
        ImageBuffer::new(self.width, self.height, 1, self.values.to_vec())
            .expect("a mask has a size and the values of one channel")
    }

    /// The mask from the first channel of `image`; values outside 0...1 (a sharpening filter's overshoot) are clamped.
    pub fn from_image(image: &ImageBuffer) -> PaintedMask {
        let values = image.pixels()[image.channel_range(0)].to_vec();
        PaintedMask::from_values(image.width(), image.height(), values)
            .expect("an image has a size and the values of its first channel")
    }
}

fn resampled_rows(values: &[f32], width: usize, height: usize, new_width: usize) -> Vec<f32> {
    let mut result = vec![0.0_f32; new_width * height];
    let ratio = width as f64 / new_width as f64;
    for row in 0..height {
        let source = row * width;
        for x in 0..new_width {
            result[row * new_width + x] = if new_width < width {
                let start = (((x as f64 * ratio).floor()) as usize).min(width - 1);
                let end = (((x + 1) as f64 * ratio).ceil() as usize)
                    .max(start + 1)
                    .min(width);
                let mut sum = 0.0_f32;
                for index in start..end {
                    sum += values[source + index];
                }
                sum / (end - start) as f32
            } else {
                let position = ((x as f64 + 0.5) * ratio - 0.5).clamp(0.0, (width - 1) as f64);
                let left = position.floor() as usize;
                let right = (left + 1).min(width - 1);
                let fraction = (position - left as f64) as f32;
                values[source + left] * (1.0 - fraction) + values[source + right] * fraction
            };
        }
    }
    result
}

fn transposed(values: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut result = vec![0.0_f32; values.len()];
    for y in 0..height {
        for x in 0..width {
            result[x * height + y] = values[y * width + x];
        }
    }
    result
}
