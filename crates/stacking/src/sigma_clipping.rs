//! Swift: `SigmaClipping`. Iterative sigma clipping around the median, followed by a plain mean of what is left.

use std::ops::RangeInclusive;

/// The thresholds of the clipping. The median (not the mean) is the center because a single satellite trail would drag the mean
/// toward itself and hide from its own threshold. The thresholds are asymmetric by default: bright outliers (satellites, planes,
/// cosmic rays) are far more common than dark ones, so the upper side is clipped harder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SigmaClipping {
    /// Values below `median - low_sigma * sigma` are rejected.
    pub low_sigma: f32,
    /// Values above `median + high_sigma * sigma` are rejected.
    pub high_sigma: f32,
    /// Upper bound for the clip-and-recompute rounds, in case sigma keeps shrinking.
    pub max_iterations: usize,
}

impl Default for SigmaClipping {
    fn default() -> SigmaClipping {
        SigmaClipping {
            low_sigma: 4.0,
            high_sigma: 3.0,
            max_iterations: 10,
        }
    }
}

/// What [`SigmaClipping::clip`] found: the mean and how many values were rejected, plus the range of the values that were kept
/// (`None` without any valid value). A value below `kept.start()` was rejected on the low side, one above `kept.end()` on the
/// high side: the window is cut from the sorted values, so everything outside it was strictly beyond a threshold. (Swift:
/// `SigmaClipping.Result`.)
#[derive(Debug, Clone, PartialEq)]
pub struct ClipResult {
    pub mean: f32,
    pub rejected: usize,
    pub kept: Option<RangeInclusive<f32>>,
}

impl SigmaClipping {
    /// Mean of the values that survive clipping, and how many non-NaN values were clipped. NaN means "no data" (empty alignment
    /// border) and is ignored; a pixel that is NaN in every frame yields mean 0 and 0 rejected (convention, not an error:
    /// `IntegrationStep` writes it as `empty_value` into the image and 0 into the rejection map).
    ///
    /// Works in place on `values` (it reorders them, NaNs end up behind the data) so a caller can reuse one scratch buffer for
    /// every pixel. Because the values get sorted once, each round only moves two window edges: no allocation and no repeated
    /// selection in the hot loop. Sigma is the population standard deviation of the remaining values. Clipping stops below three
    /// values and never drops below two.
    pub fn clipped_mean(&self, values: &mut [f32]) -> (f32, usize) {
        let result = self.clip(values);
        (result.mean, result.rejected)
    }

    /// [`clipped_mean`](SigmaClipping::clipped_mean) that also tells which values survived, so a caller can attribute the
    /// rejections to their frames without the clipper having to keep track of where each value came from.
    pub fn clip(&self, values: &mut [f32]) -> ClipResult {
        // Valid values to the front, then sorted: from here on the clipping is two window edges over a sorted slice.
        let mut valid = 0;
        for index in 0..values.len() {
            if !values[index].is_nan() {
                values.swap(valid, index);
                valid += 1;
            }
        }
        values[..valid].sort_unstable_by(f32::total_cmp);
        self.clip_sorted(&values[..valid])
    }

    /// [`clip`](SigmaClipping::clip) for values that are already sorted ascending and free of NaN (the integration sorts a
    /// whole row of pixels at once with a [`SortingNetwork`]).
    pub fn clip_sorted(&self, sorted: &[f32]) -> ClipResult {
        let valid = sorted.len();
        if valid == 0 {
            return ClipResult {
                mean: 0.0,
                rejected: 0,
                kept: None,
            };
        }
        let mut low = 0;
        let mut high = valid;
        for _ in 0..self.max_iterations {
            let count = high - low;
            if count < 3 {
                break;
            }
            let middle = low + count / 2;
            let center = if count.is_multiple_of(2) {
                (sorted[middle - 1] + sorted[middle]) / 2.0
            } else {
                sorted[middle]
            };
            let mut sum = 0.0_f64;
            for &value in &sorted[low..high] {
                sum += f64::from(value);
            }
            let mean = sum / count as f64;
            let mut squares = 0.0_f64;
            for &value in &sorted[low..high] {
                let deviation = f64::from(value) - mean;
                squares += deviation * deviation;
            }
            let sigma = (squares / count as f64).sqrt() as f32;
            // A NaN sigma (infinite data) stops like a zero one.
            if sigma.is_nan() || sigma <= 0.0 {
                break;
            }

            let low_cut = center - self.low_sigma * sigma;
            let high_cut = center + self.high_sigma * sigma;
            let mut new_low = low;
            let mut new_high = high;
            while new_low < high && sorted[new_low] < low_cut {
                new_low += 1;
            }
            while new_high > new_low && sorted[new_high - 1] > high_cut {
                new_high -= 1;
            }
            if new_high < new_low + 2 || (new_low == low && new_high == high) {
                break;
            }
            low = new_low;
            high = new_high;
        }

        let mut sum = 0.0_f64;
        for &value in &sorted[low..high] {
            sum += f64::from(value);
        }
        ClipResult {
            mean: (sum / (high - low) as f64) as f32,
            rejected: valid - (high - low),
            kept: Some(sorted[low]..=sorted[high - 1]),
        }
    }
}

/// How many pixels a [`SortingNetwork`] sorts side by side.
pub const LANES: usize = 8;

/// Batcher's odd-even merge sort as a fixed list of compare-exchange steps, run on [`LANES`] columns at once: `rows[i][lane]`
/// is the value of frame `i` at the `lane`-th pixel, and every step orders two rows in all lanes with min/max instructions.
/// A comparison sort on one pixel's few dozen values mispredicts a branch on about every other comparison, which made it
/// most of the integration's time; the network has no branch that depends on the data. Only the order of equal values
/// (-0 and +0) can differ from `sort_unstable_by(f32::total_cmp)`, which no sum or comparison in the clipping can tell apart.
pub struct SortingNetwork {
    count: usize,
    steps: Vec<(u16, u16)>,
}

impl SortingNetwork {
    /// The network for `count` rows.
    pub fn new(count: usize) -> SortingNetwork {
        let mut steps = Vec::new();
        let mut sorted = 1;
        while sorted < count {
            let mut distance = sorted;
            while distance >= 1 {
                let mut start = distance % sorted;
                while start + distance < count {
                    for offset in 0..distance.min(count - start - distance) {
                        let (low, high) = (offset + start, offset + start + distance);
                        if low / (2 * sorted) == high / (2 * sorted) {
                            steps.push((low as u16, high as u16));
                        }
                    }
                    start += 2 * distance;
                }
                distance /= 2;
            }
            sorted *= 2;
        }
        SortingNetwork { count, steps }
    }

    /// Sorts every lane of `rows` ascending, from the first row to the last. No value may be NaN (a gap goes in as +infinity).
    /// `rows` must have the `count` rows the network was made for.
    pub fn sort_lanes(&self, rows: &mut [[f32; LANES]]) {
        assert_eq!(
            rows.len(),
            self.count,
            "a network sorts the row count it was made for"
        );
        for &(low, high) in &self.steps {
            let (head, tail) = rows.split_at_mut(usize::from(high));
            let (low, high) = (&mut head[usize::from(low)], &mut tail[0]);
            let (a, b) = (*low, *high);
            for lane in 0..LANES {
                // Compare-select instead of `min`/`max`: no NaN is here, and this is one instruction each way.
                let swap = b[lane] < a[lane];
                low[lane] = if swap { b[lane] } else { a[lane] };
                high[lane] = if swap { a[lane] } else { b[lane] };
            }
        }
    }
}
