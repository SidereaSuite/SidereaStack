//! Swift: `DisplayStretch`.

use crate::midtones::midtones_transfer;
use crate::statistics::ChannelStatistics;

/// Scales a MAD to the standard deviation of a normal distribution.
const MAD_NORMALIZATION: f32 = 1.4826;

/// The shadows clipping of the automatic stretch: the black point sits this many standard deviations from the median.
pub const DEFAULT_SHADOWS_CLIPPING: f32 = -3.0;
/// The brightness the median lands on after the automatic stretch.
pub const DEFAULT_TARGET_BACKGROUND: f32 = 0.25;

/// One channel of a stretch: clip at `shadows` and `highlights`, rescale to 0...1 and bend with the midtones transfer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchChannel {
    pub shadows: f32,
    pub midtones: f32,
    pub highlights: f32,
}

impl StretchChannel {
    /// Maps a linear value to its displayed value, clamped to 0...1.
    pub fn apply(&self, value: f32) -> f32 {
        midtones_transfer(
            self.midtones,
            (value - self.shadows) / (self.highlights - self.shadows),
        )
    }
}

/// A display-only stretch: per channel, clip at `shadows` and `highlights`, rescale to 0...1 and bend with the
/// midtones transfer curve. It never touches pixel data; it is applied while rendering the preview.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayStretch {
    /// One entry per image channel.
    pub channels: Vec<StretchChannel>,
}

impl DisplayStretch {
    /// [`DisplayStretch::auto_with`] with the default shadows clipping (-3) and target background (0.25).
    pub fn auto(statistics: &[ChannelStatistics], linked: bool) -> DisplayStretch {
        DisplayStretch::auto_with(
            statistics,
            linked,
            DEFAULT_SHADOWS_CLIPPING,
            DEFAULT_TARGET_BACKGROUND,
        )
    }

    /// Automatic stretch from robust statistics. The black point sits `shadows_clipping` standard deviations from the
    /// median (a negative value is below it), where sigma is estimated from the MAD (`ChannelStatistics`). The
    /// midtones are chosen so the median lands on `target_background`. With `linked`, the median and MAD are averaged
    /// over all channels first so every channel gets the same curve: this keeps the color balance instead of
    /// neutralizing each background.
    pub fn auto_with(
        statistics: &[ChannelStatistics],
        linked: bool,
        shadows_clipping: f32,
        target_background: f32,
    ) -> DisplayStretch {
        if statistics.is_empty() {
            return DisplayStretch {
                channels: Vec::new(),
            };
        }
        let effective: Vec<ChannelStatistics> = if linked {
            let count = statistics.len() as f32;
            let shared = ChannelStatistics {
                median: statistics.iter().fold(0.0, |sum, s| sum + s.median) / count,
                mad: statistics.iter().fold(0.0, |sum, s| sum + s.mad) / count,
            };
            vec![shared; statistics.len()]
        } else {
            statistics.to_vec()
        };
        DisplayStretch {
            channels: effective
                .iter()
                .map(|s| channel_for(s, shadows_clipping, target_background))
                .collect(),
        }
    }
}

fn channel_for(
    statistics: &ChannelStatistics,
    shadows_clipping: f32,
    target_background: f32,
) -> StretchChannel {
    // Keep the shadows strictly below the highlights (1) so the rescale never divides by zero.
    let shadows = (statistics.median + shadows_clipping * MAD_NORMALIZATION * statistics.mad)
        .clamp(0.0, 0.999);
    // The median after rescaling. The curve is self-inverse in its parameter: swapping the parameter and the result
    // keeps the relation (see `midtones_transfer`): m = transfer(target, x) solves transfer(m, x) = target, i.e. the
    // median lands on target.
    let normalized_median = (statistics.median - shadows) / (1.0 - shadows);
    // A median at or below the shadows (flat image) has nothing to bend; fall back to the identity curve.
    let midtones = if normalized_median > 0.0 {
        midtones_transfer(target_background, normalized_median)
    } else {
        0.5
    };
    StretchChannel {
        shadows,
        midtones,
        highlights: 1.0,
    }
}
