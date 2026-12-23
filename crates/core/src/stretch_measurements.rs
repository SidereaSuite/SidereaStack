//! Swift: `StretchMeasurements` (`ChannelExtremes`, `ClippingCount` and the scans on `ImageBuffer`).

use crate::image_buffer::ImageBuffer;
use crate::parallel;

/// Smallest and largest non-NaN value of one channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelExtremes {
    pub minimum: f32,
    pub maximum: f32,
}

impl ChannelExtremes {
    /// Whether the channel has more than one value. An all-NaN channel (reported as 0 / 0) and a constant one have no extent, so
    /// there is nothing for Autozero to set.
    pub fn has_extent(&self) -> bool {
        self.minimum < self.maximum
    }
}

/// How many pixel values of one channel lie outside a shadows/highlights pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClippingCount {
    /// Values strictly below the low level.
    pub below: u64,
    /// Values strictly above the high level (0 without one).
    pub above: u64,
    /// All non-NaN values of the channel.
    pub total: u64,
}

impl ImageBuffer {
    /// Minimum and maximum of every channel, NaN ignored (an all-NaN channel gives 0 / 0).
    pub fn channel_extremes(&self) -> Vec<ChannelExtremes> {
        // The channels are independent, so they run side by side.
        parallel::map_ranges(self.channel_count(), |channels| {
            channels
                .map(|channel| extremes_of(&self.pixels()[self.channel_range(channel)]))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect()
    }

    /// Counts the values of `channel` below `low` and above `high` (strict comparisons, so levels taken from
    /// [`ImageBuffer::channel_extremes`] clip nothing). NaN is skipped and not part of `total`. A channel the image does not
    /// have counts nothing.
    pub fn clipping_count(&self, channel: usize, low: f32, high: Option<f32>) -> ClippingCount {
        if channel >= self.channel_count() {
            return ClippingCount {
                below: 0,
                above: 0,
                total: 0,
            };
        }
        let upper = high.unwrap_or(f32::INFINITY);
        let (mut below, mut above, mut total) = (0, 0, 0);
        for &value in self.pixels()[self.channel_range(channel)]
            .iter()
            .filter(|value| !value.is_nan())
        {
            total += 1;
            below += u64::from(value < low);
            above += u64::from(value > upper);
        }
        ClippingCount {
            below,
            above,
            total,
        }
    }

    /// The clipping counts of every channel for `levels` (one `(low, high)` pair per channel); empty if the number of levels is not the
    /// number of channels. The channels run side by side.
    pub fn clipping_counts(&self, levels: &[(f32, Option<f32>)]) -> Vec<ClippingCount> {
        if levels.len() != self.channel_count() {
            return Vec::new();
        }
        parallel::map_ranges(self.channel_count(), |channels| {
            channels
                .map(|channel| {
                    let (low, high) = levels[channel];
                    self.clipping_count(channel, low, high)
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect()
    }
}

fn extremes_of(channel: &[f32]) -> ChannelExtremes {
    let (mut minimum, mut maximum) = (f32::INFINITY, f32::NEG_INFINITY);
    for &value in channel.iter().filter(|value| !value.is_nan()) {
        minimum = minimum.min(value);
        maximum = maximum.max(value);
    }
    if minimum <= maximum {
        ChannelExtremes { minimum, maximum }
    } else {
        ChannelExtremes {
            minimum: 0.0,
            maximum: 0.0,
        }
    }
}
