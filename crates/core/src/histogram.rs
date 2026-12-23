//! Swift: `Histogram`.

use std::ops::RangeInclusive;

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::parallel;

/// Per-channel brightness distribution over the nominal range 0...1, in equal-width bins.
/// A value `v` lands in bin `floor(v * bin_count)`, so 1.0 belongs to the last bin. Values outside 0...1 are clamped
/// into the first or last bin, so their pixels stay visible as a spike at the edge instead of vanishing. NaN is not
/// meaningful pixel data and is not counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    /// `counts[channel][bin]`.
    pub counts: Vec<Vec<u64>>,
}

impl Histogram {
    pub const BIN_COUNT: usize = 1024;
    /// Resolution of the fine histogram the Stretch window uses to zoom into the shadows.
    pub const FINE_BIN_COUNT: usize = 65_536;

    pub fn new(counts: Vec<Vec<u64>>) -> Histogram {
        Histogram { counts }
    }

    /// Sums the bins of every channel into `column_count` columns (the plot's width in points) and applies the y-axis
    /// scale: `ln_1p` of the sum for a logarithmic axis, the plain sum for a linear one.
    pub fn columns(&self, column_count: usize, log: bool) -> Vec<Vec<f64>> {
        self.counts
            .iter()
            .map(|bins| {
                (0..column_count)
                    .map(|column| {
                        let start = column * bins.len() / column_count;
                        let end = ((column + 1) * bins.len() / column_count).max(start + 1);
                        let sum = bins[start..end.min(bins.len())].iter().sum::<u64>() as f64;
                        if log { sum.ln_1p() } else { sum }
                    })
                    .collect()
            })
            .collect()
    }

    /// Like [`Histogram::columns`], for the part `range` (a fraction of 0...1) of the bins of `channels` only. A
    /// column is the exact share of the bins under it, so an edge bin that is cut by the range counts in proportion;
    /// the plot, the markers and the curve drawn over it then share one x axis.
    pub fn columns_in_range(
        &self,
        column_count: usize,
        log: bool,
        range: RangeInclusive<f64>,
        channels: &[usize],
    ) -> Vec<Vec<f64>> {
        if column_count == 0 {
            return Vec::new();
        }
        let span = range.end() - range.start();
        channels
            .iter()
            .filter_map(|&channel| self.counts.get(channel))
            .map(|bins| {
                if bins.is_empty() {
                    return vec![0.0; column_count];
                }
                // `prefix[i]` is the count of the first i bins; the count below a fractional bin position adds the
                // part of the bin it cuts.
                let mut prefix = vec![0.0_f64; bins.len() + 1];
                for (index, &count) in bins.iter().enumerate() {
                    prefix[index + 1] = prefix[index] + count as f64;
                }
                let bin_count = bins.len() as f64;
                let cumulative = |fraction: f64| {
                    let position = fraction.clamp(0.0, 1.0) * bin_count;
                    let whole = (position as usize).min(bins.len() - 1);
                    prefix[whole] + (position - whole as f64) * bins[whole] as f64
                };
                (0..column_count)
                    .map(|column| {
                        let from = range.start() + span * column as f64 / column_count as f64;
                        let to = range.start() + span * (column + 1) as f64 / column_count as f64;
                        let sum = (cumulative(to) - cumulative(from)).max(0.0);
                        if log { sum.ln_1p() } else { sum }
                    })
                    .collect()
            })
            .collect()
    }
}

impl ImageBuffer {
    /// Bins every channel into a [`Histogram`] of [`Histogram::BIN_COUNT`] bins. Like `channel_statistics()`, compute
    /// it once per image, off the main thread, and keep the result.
    pub fn histogram(&self) -> Histogram {
        self.bins_per_channel(Histogram::BIN_COUNT)
    }

    /// Same as `histogram()` with `bin_count` equal-width bins per channel ([`Histogram::FINE_BIN_COUNT`] for zooming).
    pub fn histogram_with_bins(&self, bin_count: usize) -> Result<Histogram, ImageError> {
        if bin_count == 0 {
            return Err(ImageError::ZeroParameter("bin_count"));
        }
        Ok(self.bins_per_channel(bin_count))
    }

    /// `bin_count` must be positive.
    fn bins_per_channel(&self, bin_count: usize) -> Histogram {
        // The channels are independent, so they run side by side.
        let counts = parallel::map_ranges(self.channel_count(), |channels| {
            channels
                .map(|channel| bins_of(&self.pixels()[self.channel_range(channel)], bin_count))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        Histogram { counts }
    }
}

fn bins_of(channel: &[f32], bin_count: usize) -> Vec<u64> {
    let last_bin = bin_count - 1;
    let scale = bin_count as f32;
    let mut bins = vec![0_u64; bin_count];
    for &value in channel.iter().filter(|value| !value.is_nan()) {
        bins[((value.clamp(0.0, 1.0) * scale) as usize).min(last_bin)] += 1;
    }
    bins
}
