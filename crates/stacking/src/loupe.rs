//! Swift: `Loupe.swift` (SIDEREA-254). The loupe of the Analyze step: which pixels of a full-resolution frame a click magnifies and
//! how that crop is made. The app keeps the clicked position as a fraction of the image (so it survives a frame of another size), asks
//! `region` for the pixels and `crop` for the image to enlarge; drawing and the final image are its business.

use stack_core::{ImageBuffer, ImageError};

use crate::calibration_math::CalibrationMath;
use crate::frame_analysis::FrameAnalysis;

/// A rectangle of pixels in a frame, in pixels of the frame (top-left corner and size).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoupeRegion {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// How the loupe shows its crop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoupeMode {
    /// For judging stars: hot pixels corrected, brightness only, a stretch made for the crop.
    Stars,
    /// As the preview: colour, with the preview's stretch.
    Preview,
}

pub struct Loupe;

impl Loupe {
    /// The magnifications the loupe offers: one frame pixel is this many points.
    pub const ZOOM_LEVELS: [usize; 3] = [2, 4, 8];
    pub const DEFAULT_ZOOM: usize = 4;

    /// Colour samples around the region that `crop` debayers along with it, so the edge of a mosaic's crop is not interpolated from
    /// fewer neighbours than in the full frame. Even, so the padded crop keeps the cell grid.
    const DEBAYER_MARGIN: usize = 2;

    /// Colour samples around the region that `stars_crop` corrects and debayers along with it: a hot pixel's correction looks at its
    /// neighbours' neighbours (3 samples out), and the debayer at the corrected ones (one more). Even, like `DEBAYER_MARGIN`.
    const STARS_MARGIN: usize = 4;

    /// The pixels a loupe of `panel_size` points shows at `zoom`, centred on the relative position (`center_x`, `center_y`, 0...1
    /// across the frame; values outside count as the edge). The region is `panel_size / zoom` pixels square (rounded down to even),
    /// lies fully inside the frame (at an edge or corner it moves inwards instead of shrinking) and starts on even coordinates, so a
    /// Bayer mosaic cropped there keeps its pattern. A frame shorter than that along an axis is shown whole along it, so the region
    /// is not square then; an odd frame length leaves its last row or column out of reach, because the region's size and origin stay
    /// even. For `panel_size` a multiple of 16 the region is exactly `panel_size / zoom`, so one frame pixel is `zoom` points.
    pub fn region(
        frame_width: usize,
        frame_height: usize,
        center_x: f64,
        center_y: f64,
        zoom: usize,
        panel_size: usize,
    ) -> LoupeRegion {
        let side = ((panel_size / zoom.max(1)) & !1).max(2);
        let (x, width) = Self::axis(frame_width, center_x, side);
        let (y, height) = Self::axis(frame_height, center_y, side);
        LoupeRegion {
            x,
            y,
            width,
            height,
        }
    }

    /// The relative position (0...1 across and down the frame) of a loupe moved by whole steps: `columns` to the right and `rows`
    /// down (negative: left, up). One step is a quarter of the region the loupe shows now (`region`), at least 2 pixels. The move
    /// starts from where the region is, not from the position it was set to, so a loupe pressed against an edge starts moving at once.
    /// The result stays inside the frame.
    #[allow(clippy::too_many_arguments)]
    pub fn moved(
        center_x: f64,
        center_y: f64,
        columns: i64,
        rows: i64,
        frame_width: usize,
        frame_height: usize,
        zoom: usize,
        panel_size: usize,
    ) -> (f64, f64) {
        if frame_width == 0 || frame_height == 0 {
            return (center_x, center_y);
        }
        let shown = Self::region(
            frame_width,
            frame_height,
            center_x,
            center_y,
            zoom,
            panel_size,
        );
        let x = shown.x as f64
            + shown.width as f64 / 2.0
            + (columns * (shown.width as i64 / 4).max(2)) as f64;
        let y = shown.y as f64
            + shown.height as f64 / 2.0
            + (rows * (shown.height as i64 / 4).max(2)) as f64;
        (
            (x / frame_width as f64).clamp(0.0, 1.0),
            (y / frame_height as f64).clamp(0.0, 1.0),
        )
    }

    /// Origin and size along one axis. Integers throughout, so an odd length or a click at the edge cannot leave the frame.
    fn axis(length: usize, center: f64, side: usize) -> (usize, usize) {
        let limit = if length >= 2 { length & !1 } else { length };
        let size = side.min(limit);
        let wanted = (center.clamp(0.0, 1.0) * length as f64 - size as f64 / 2.0).round() as i64;
        let origin = wanted.clamp(0, (length - size) as i64) as usize;
        (origin & !1, size)
    }

    /// The pixels of `region` as an image to enlarge. A Bayer mosaic is debayered (with `DEBAYER_MARGIN` samples around the region
    /// that are cut off again), so the result has the colours of the full-frame debayer; anything else is cropped as it is.
    pub fn crop(image: &ImageBuffer, region: LoupeRegion) -> Result<ImageBuffer, ImageError> {
        if image.channel_count() != 1 || image.metadata.bayer_pattern.is_none() {
            return image.cropped(region.x, region.y, region.width, region.height);
        }
        let (left, top, padded) = Self::padded(image, region, Self::DEBAYER_MARGIN)?;
        // The crop knows its own pattern: an odd corner has swapped the cell.
        let Some(pattern) = padded.metadata.bayer_pattern else {
            return Ok(padded);
        };
        padded.debayered(pattern)?.cropped(
            region.x - left,
            region.y - top,
            region.width,
            region.height,
        )
    }

    /// The region with `margin` samples on every side that exist in the frame, and where that padded crop starts.
    fn padded(
        image: &ImageBuffer,
        region: LoupeRegion,
        margin: usize,
    ) -> Result<(usize, usize, ImageBuffer), ImageError> {
        let left = region.x.saturating_sub(margin);
        let top = region.y.saturating_sub(margin);
        let right = image.width().min(region.x + region.width + margin);
        let bottom = image.height().min(region.y + region.height + margin);
        Ok((
            left,
            top,
            image.cropped(left, top, right - left, bottom - top)?,
        ))
    }

    /// The region as brightness only, for judging stars: a Bayer mosaic gets its hot pixels corrected exactly like the analysis does
    /// before it detects stars (`correcting_outliers`, `FrameAnalysis::HOT_PIXEL_SIGMA`; the noise threshold comes from this crop,
    /// not from the whole frame) and is then debayered; the result is one channel, the mean of the colours, the star detector's
    /// luminance. Anything that is not a mosaic is only averaged. No stretch is applied (see `star_contrast`).
    pub fn stars_crop(image: &ImageBuffer, region: LoupeRegion) -> Result<ImageBuffer, ImageError> {
        let colour = if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            let (left, top, padded) = Self::padded(image, region, Self::STARS_MARGIN)?;
            let Some(pattern) = padded.metadata.bayer_pattern else {
                return Ok(padded);
            };
            padded
                .correcting_outliers(FrameAnalysis::HOT_PIXEL_SIGMA)
                .debayered(pattern)?
                .cropped(region.x - left, region.y - top, region.width, region.height)?
        } else {
            image.cropped(region.x, region.y, region.width, region.height)?
        };
        if colour.channel_count() != 3 {
            return Ok(colour);
        }
        let count = colour.pixels_per_channel();
        let source = colour.pixels();
        let pixels = (0..count)
            .map(|index| (source[index] + source[count + index] + source[2 * count + index]) / 3.0)
            .collect();
        Ok(
            ImageBuffer::new(colour.width(), colour.height(), 1, pixels)?
                .with_metadata(colour.metadata.clone()),
        )
    }

    /// Stretches a one-channel crop so that stars and their shape stand out: the black point is the crop's median plus one robust
    /// sigma (1.4826 * MAD), so a noisy sky stays dark; the white point is the crop's brightest value, so the brightest star's core
    /// reaches white; between them the stretch is linear, then lifted by `gamma` (on screen) so the wings show. Values are clamped to
    /// 0...1. The result is meant for the app's images, which are tagged linear: it holds the sRGB-decoded value of the gamma-lifted
    /// brightness, so that the screen shows `t^gamma`. A crop whose brightest value is not above the black point (flat, empty) is
    /// mid-grey. NaN counts as black. An error for an image that is not one channel (the star view works on brightness only).
    pub fn star_contrast(image: &ImageBuffer, gamma: f32) -> Result<ImageBuffer, ImageError> {
        if image.channel_count() != 1 {
            return Err(ImageError::UnsupportedChannelCount(image.channel_count()));
        }
        let mut result = image.clone();
        let statistics = image.channel_statistics()[0];
        let black = statistics.median + 1.4826 * statistics.mad;
        let white = image
            .pixels()
            .iter()
            .copied()
            .filter(|value| !value.is_nan())
            .fold(None, |best: Option<f32>, value| {
                Some(best.map_or(value, |best| best.max(value)))
            })
            .unwrap_or(0.0);
        if white <= black || white.is_nan() || black.is_nan() {
            result.pixels_mut().fill(0.5);
            return Ok(result);
        }
        for (target, &value) in result.pixels_mut().iter_mut().zip(image.pixels()) {
            let t = if value.is_nan() {
                0.0
            } else {
                ((value - black) / (white - black)).clamp(0.0, 1.0)
            };
            *target = Self::srgb_decoded(t.powf(gamma));
        }
        Ok(result)
    }

    /// The default `gamma` of `star_contrast`.
    pub const DEFAULT_GAMMA: f32 = 0.5;

    /// The linear value whose sRGB encoding is `encoded` (0...1).
    fn srgb_decoded(encoded: f32) -> f32 {
        if encoded <= 0.04045 {
            encoded / 12.92
        } else {
            ((encoded + 0.055) / 1.055).powf(2.4)
        }
    }
}
