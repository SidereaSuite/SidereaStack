//! Swift: `ChannelShift` (`measure`, `shifted`, `Offset`) and `ImageBuffer.channelImage`.

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::resampling::{Interpolation, SimilarityTransform};
use crate::star_detection::{Star, StarDetector};

/// A star farther than this from its partner in the reference channel is no match, in pixels.
pub const MAX_MATCH_DISTANCE: f64 = 10.0;
/// Matches that must agree before an offset is trusted.
pub const MINIMUM_MATCHES: usize = 8;
/// A match whose distance differs from the median by more than this is an outlier (a wrong partner), in pixels.
const INLIER_TOLERANCE: f64 = 1.5;

/// How far the stars of a channel lie from the same stars of the reference channel, in pixels: positive `x` means to the
/// right, positive `y` downwards. The reference channel itself has no offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelOffset {
    pub x: f64,
    pub y: f64,
}

impl ChannelOffset {
    pub const ZERO: ChannelOffset = ChannelOffset { x: 0.0, y: 0.0 };
}

/// Lines up the red, green and blue channels of a color image by moving whole channels by a fraction of a pixel: the
/// colored fringes at stars and edges that atmospheric dispersion or a lens leaves when the channels are not on top of each
/// other. A shift is a translation only; scale and rotation of a channel are not corrected.
///
/// [`ChannelShift::measure`] finds the stars of every channel and takes the distance of the matching stars from the
/// reference channel's, so no catalog and no other frame is needed. [`ChannelShift::shifted`] moves the channels with
/// Lanczos resampling.
pub struct ChannelShift;

impl ChannelShift {
    /// The offset of every channel of `image` from `reference`, or `None` if some channel has fewer than
    /// [`MINIMUM_MATCHES`] stars in common with it (the picture is too empty, too noisy or the channels are too far apart).
    /// Swift's default detector is `StarDetector(maxStars: 300)`.
    pub fn measure(
        image: &ImageBuffer,
        reference: usize,
        detector: &StarDetector,
    ) -> Option<Vec<ChannelOffset>> {
        if image.channel_count() <= 1 || reference >= image.channel_count() {
            return None;
        }
        let mut stars: Vec<Vec<Star>> = Vec::new();
        for channel in 0..image.channel_count() {
            stars.push(detector.detect(&image.channel_image(channel)?));
        }
        let mut offsets = Vec::new();
        for channel in 0..image.channel_count() {
            if channel == reference {
                offsets.push(ChannelOffset::ZERO);
                continue;
            }
            offsets.push(offset_of(&stars[channel], &stars[reference])?);
        }
        Some(offsets)
    }

    /// The detector `measure` uses when the caller has no special wishes.
    pub fn default_detector() -> StarDetector {
        StarDetector {
            max_stars: 300,
            ..StarDetector::default()
        }
    }

    /// `image` with channel `i` moved by `shifts[i]` pixels (positive `x` moves its content to the right, positive `y`
    /// downwards). A zero shift keeps the channel bit for bit; positions beyond the edge take the edge pixel, so no border
    /// turns to NaN. An error if there is not one shift per channel.
    pub fn shifted(
        image: &ImageBuffer,
        shifts: &[ChannelOffset],
    ) -> Result<ImageBuffer, ImageError> {
        if shifts.len() != image.channel_count() {
            return Err(ImageError::ShiftCount {
                expected: image.channel_count(),
                actual: shifts.len(),
            });
        }
        let mut result = image.clone();
        for (channel, shift) in shifts.iter().enumerate() {
            if *shift == ChannelOffset::ZERO {
                continue;
            }
            let transform = SimilarityTransform {
                tx: -shift.x,
                ty: -shift.y,
                ..SimilarityTransform::IDENTITY
            };
            let moved = image
                .channel_image(channel)
                .ok_or(ImageError::NeedsColorImage)?
                .resampled(transform, Interpolation::Lanczos3, None, true)?;
            result.pixels_mut()[image.channel_range(channel)].copy_from_slice(moved.pixels());
        }
        Ok(result)
    }
}

fn offset_of(stars: &[Star], reference: &[Star]) -> Option<ChannelOffset> {
    let mut differences: Vec<(f64, f64)> = Vec::new();
    for star in stars {
        let mut best: Option<&Star> = None;
        let mut best_distance = MAX_MATCH_DISTANCE;
        for candidate in reference {
            let distance = (candidate.x - star.x).hypot(candidate.y - star.y);
            if distance < best_distance {
                best = Some(candidate);
                best_distance = distance;
            }
        }
        if let Some(best) = best {
            differences.push((star.x - best.x, star.y - best.y));
        }
    }
    if differences.len() < MINIMUM_MATCHES {
        return None;
    }
    let median_x = upper_median(differences.iter().map(|d| d.0).collect());
    let median_y = upper_median(differences.iter().map(|d| d.1).collect());
    let inliers: Vec<(f64, f64)> = differences
        .into_iter()
        .filter(|d| (d.0 - median_x).hypot(d.1 - median_y) <= INLIER_TOLERANCE)
        .collect();
    if inliers.len() < MINIMUM_MATCHES {
        return None;
    }
    let count = inliers.len() as f64;
    Some(ChannelOffset {
        x: inliers.iter().fold(0.0, |sum, d| sum + d.0) / count,
        y: inliers.iter().fold(0.0, |sum, d| sum + d.1) / count,
    })
}

/// The element at index `count / 2` of the sorted values (the upper one for an even count), as Swift's `ChannelShift`
/// takes it.
fn upper_median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

impl ImageBuffer {
    /// One channel as a mono image of its own (like Swift, without metadata), `None` for a channel the image does not
    /// have.
    pub fn channel_image(&self, channel: usize) -> Option<ImageBuffer> {
        ImageBuffer::new(
            self.width(),
            self.height(),
            1,
            self.channel(channel)?.to_vec(),
        )
        .ok()
    }
}
