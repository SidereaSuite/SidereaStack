//! Swift: `FrameReview.swift` (SIDEREA-254). The non-UI side of reviewing frames in the Analyze step: reading a frame, preparing it
//! for display and stepping through the frames. Measuring them is `FrameAnalysis`; `FrameMetrics` lives next to it.

use std::collections::BTreeSet;
use std::path::Path;

use stack_core::{ImageBuffer, ImageError};
use stack_io::{ImageFileError, ImageFormatRegistry};

pub struct FrameReview;

impl FrameReview {
    /// The longest side of a review preview; big enough to judge stars, small enough to flip through quickly.
    pub const PREVIEW_SIZE: usize = 2048;

    /// Reads a frame like the stacking steps do (RAW as undeveloped sensor data): pass `ImageFormatRegistry::raw_sensor()`.
    pub fn read(path: &Path, formats: &ImageFormatRegistry) -> Result<ImageBuffer, ImageFileError> {
        let Some(reader) = formats.reader_for(path) else {
            return Err(ImageFileError::unsupported(
                path.extension()
                    .map(|extension| extension.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ));
        };
        reader.read(path)
    }

    /// The quick half of reviewing a frame: shrinks the frame to `max_dimension` (a Bayer mosaic stays a mosaic while it shrinks),
    /// then debayers a mosaic. This is what the eye needs.
    pub fn make_preview(
        image: &ImageBuffer,
        max_dimension: usize,
    ) -> Result<ImageBuffer, ImageError> {
        let preview = image.downsampled(max_dimension)?;
        if preview.channel_count() == 1
            && let Some(pattern) = preview.metadata.bayer_pattern
        {
            return preview.debayered(pattern);
        }
        Ok(preview)
    }

    /// The frame after (`delta` 1) or before (-1) `index`, wrapping around and passing over the indices in `skipping`. Stays at
    /// `index` when every other frame is skipped.
    pub fn step(index: usize, delta: i64, count: usize, skipping: &BTreeSet<usize>) -> usize {
        if count == 0 {
            return index;
        }
        let count_signed = count as i64;
        let mut candidate = index as i64;
        for _ in 0..count {
            candidate = (candidate + delta).rem_euclid(count_signed);
            if !skipping.contains(&(candidate as usize)) {
                return candidate as usize;
            }
        }
        index
    }
}
