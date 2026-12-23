//! Swift: `ChannelStatistics` (and the selection it uses).

use crate::image_buffer::ImageBuffer;
use crate::parallel;

/// Robust location and spread of one channel: the median and the median absolute deviation (MAD).
/// Unlike mean and standard deviation they are not pulled around by stars and hot pixels, which is why astro tools
/// derive stretches and background levels from them. The MAD is the robust scale estimator popularized by
/// F. R. Hampel ("The influence curve and its role in robust estimation", JASA 69, 1974); scaled by 1.4826 it equals
/// sigma for normally distributed data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelStatistics {
    pub median: f32,
    /// Median of |value - median|. Multiply by 1.4826 to compare with a normal distribution's sigma.
    pub mad: f32,
}

/// Below this many values a plain selection is faster than two parallel passes.
const PARALLEL_SELECTION_THRESHOLD: usize = 1 << 18;

impl ImageBuffer {
    /// Exact median and MAD of every channel, by selection on a copy of the channel (O(n) on average): still a full
    /// pass over the image, so compute it once per image, off the main thread, and keep the result.
    /// NaN pixels (the area an aligned frame does not cover) are ignored, as in `histogram()`. A channel without any
    /// non-NaN value yields median 0 and MAD 0, which keeps `DisplayStretch::auto` finite.
    pub fn channel_statistics(&self) -> Vec<ChannelStatistics> {
        // The channels are independent, so they run side by side.
        parallel::map_ranges(self.channel_count(), |channels| {
            channels
                .map(|channel| statistics_of(&self.pixels()[self.channel_range(channel)]))
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect()
    }
}

fn statistics_of(channel: &[f32]) -> ChannelStatistics {
    if channel.len() >= PARALLEL_SELECTION_THRESHOLD
        && let Some(statistics) = statistics_without_copy(channel)
    {
        return statistics;
    }
    let mut values: Vec<f32> = channel.iter().copied().filter(|v| !v.is_nan()).collect();
    let Some(center) = median(&mut values) else {
        return ChannelStatistics {
            median: 0.0,
            mad: 0.0,
        };
    };
    for value in &mut values {
        *value = (*value - center).abs();
    }
    ChannelStatistics {
        median: center,
        mad: median(&mut values).unwrap_or(0.0),
    }
}

/// Median of `values`; the mean of the two middle values for an even count. `None` for no values. May reorder
/// `values`. NaN must be removed first: it has no place in an order (here it sorts after every number).
pub fn median(values: &mut [f32]) -> Option<f32> {
    let count = values.len();
    if count == 0 {
        return None;
    }
    let middle = count / 2;
    if count >= PARALLEL_SELECTION_THRESHOLD && !values.iter().any(|v| v.is_nan()) {
        return median_of(values, &Some);
    }
    let (below, upper, _) = values.select_nth_unstable_by(middle, f32::total_cmp);
    let upper = *upper;
    if count % 2 == 1 {
        return Some(upper);
    }
    // After selection everything left of `middle` is <= the selected value, so the lower middle is their maximum.
    let lower = below.iter().copied().max_by(f32::total_cmp)?;
    Some((lower + upper) / 2.0)
}

/// Order-preserving integer key of a non-NaN float: a bigger float has a bigger key (-0 sorts just below +0).
fn order_key(value: f32) -> u32 {
    let bits = value.to_bits();
    if bits & 0x8000_0000 != 0 {
        !bits
    } else {
        bits | 0x8000_0000
    }
}

/// Median and MAD of a large channel without copying it: the passes of [`median_of`] read the channel itself and skip NaN on
/// the way, so a frame in memory costs no second and third copy. `None` when the usual path has to take over (an infinite
/// median, whose deviations could be NaN).
fn statistics_without_copy(channel: &[f32]) -> Option<ChannelStatistics> {
    let Some(center) = median_of(channel, &|value: f32| (!value.is_nan()).then_some(value)) else {
        return Some(ChannelStatistics {
            median: 0.0,
            mad: 0.0,
        });
    };
    if !center.is_finite() {
        return None;
    }
    let deviation = |value: f32| (!value.is_nan()).then(|| (value - center).abs());
    Some(ChannelStatistics {
        median: center,
        mad: median_of(channel, &deviation).unwrap_or(0.0),
    })
}

/// The median (exact, the mean of the two middle values for an even count) of what `map` makes of the values of `source`,
/// where `None` leaves a value out; `None` for no values at all. The mapped values must not be NaN. Two parallel passes find
/// the bin of the 16 top bits of the order key that holds the middle rank (a histogram), a third gathers only the values of
/// that bin and selects exactly in them: memory-bound, spread across the cores, and nothing as large as `source` is built.
fn median_of(source: &[f32], map: &(impl Fn(f32) -> Option<f32> + Sync)) -> Option<f32> {
    const BIN_COUNT: usize = 1 << 16;
    let bin_of = |value: f32| (order_key(value) >> 16) as usize;

    let histogram = parallel::map_ranges(source.len(), |range| {
        let mut local = vec![0_usize; BIN_COUNT];
        for &value in &source[range] {
            if let Some(mapped) = map(value) {
                local[bin_of(mapped)] += 1;
            }
        }
        local
    })
    .into_iter()
    .fold(vec![0_usize; BIN_COUNT], |mut total, local| {
        for (sum, count) in total.iter_mut().zip(local) {
            *sum += count;
        }
        total
    });
    let count: usize = histogram.iter().sum();
    if count == 0 {
        return None;
    }

    // The value of rank `k` (0-based): the bin that holds it, then an exact selection inside the gathered bin.
    let kth_smallest = |k: usize| {
        let (mut below, mut target) = (0, 0);
        for (bin, &in_bin) in histogram.iter().enumerate() {
            if below + in_bin > k {
                target = bin;
                break;
            }
            below += in_bin;
        }
        let mut gathered: Vec<f32> = parallel::map_ranges(source.len(), |range| {
            source[range]
                .iter()
                .filter_map(|&value| map(value))
                .filter(|&value| bin_of(value) == target)
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        // Cannot be empty for `k < count`; the guard only keeps a wrong call from panicking.
        if gathered.is_empty() {
            return 0.0;
        }
        let rank = (k - below).min(gathered.len() - 1);
        *gathered.select_nth_unstable_by(rank, f32::total_cmp).1
    };
    let middle = count / 2;
    let upper = kth_smallest(middle);
    if count % 2 == 1 {
        return Some(upper);
    }
    Some((kth_smallest(middle - 1) + upper) / 2.0)
}
