//! Port of `DisplayStretchTests` (StretchTests.swift) and the midtones curve it relies on.

use stack_core::{ChannelStatistics, DisplayStretch, StretchChannel, midtones_transfer};

fn statistics() -> [ChannelStatistics; 2] {
    [
        ChannelStatistics {
            median: 0.02,
            mad: 0.004,
        },
        ChannelStatistics {
            median: 0.05,
            mad: 0.010,
        },
    ]
}

fn single(median: f32, mad: f32) -> StretchChannel {
    DisplayStretch::auto(&[ChannelStatistics { median, mad }], false).channels[0]
}

#[test]
fn midtones_transfer_maps_zero_half_and_one() {
    for midtones in [0.1, 0.25, 0.5, 0.8] {
        assert_eq!(midtones_transfer(midtones, 0.0), 0.0);
        assert_eq!(midtones_transfer(midtones, 1.0), 1.0);
        assert!((midtones_transfer(midtones, midtones) - 0.5).abs() < 1e-6);
    }
    // 0.5 is the straight line; inputs outside 0...1 are clipped.
    assert!((midtones_transfer(0.5, 0.3) - 0.3).abs() < 1e-6);
    assert_eq!(midtones_transfer(0.3, -1.0), 0.0);
    assert_eq!(midtones_transfer(0.3, 2.0), 1.0);
}

#[test]
fn midtones_transfer_swaps_parameter_and_argument_to_invert() {
    // apply(m, x) = y exactly when apply(y, x) = m.
    let y = midtones_transfer(0.2, 0.6);
    assert!((midtones_transfer(y, 0.6) - 0.2).abs() < 1e-6);
}

#[test]
fn unlinked_stretch_puts_each_channel_median_at_target_background() {
    let statistics = statistics();
    let stretch = DisplayStretch::auto(&statistics, false);
    for (channel, stats) in stretch.channels.iter().zip(&statistics) {
        assert!((channel.apply(stats.median) - 0.25).abs() < 1e-4);
    }
}

#[test]
fn linked_stretch_shares_one_curve_across_channels() {
    let stretch = DisplayStretch::auto(&statistics(), true);
    assert_eq!(stretch.channels[0], stretch.channels[1]);
    // The curve is built from the averaged median, so that median lands on the target.
    assert!((stretch.channels[0].apply(0.035) - 0.25).abs() < 1e-4);
}

#[test]
fn flat_image_stays_finite() {
    let channel = single(0.3, 0.0);
    for value in [0.0, 0.3, 0.31, 1.0] {
        let shown = channel.apply(value);
        assert!(shown.is_finite() && (0.0..=1.0).contains(&shown), "{value}");
    }
}

#[test]
fn black_point_sits_three_scaled_mads_below_the_median() {
    // median 0.1, MAD 0.01 -> sigma 0.014826 -> black point 0.1 - 3 * 0.014826 = 0.055522.
    let channel = single(0.1, 0.01);
    assert!((channel.shadows - (0.1 - 3.0 * 1.4826 * 0.01)).abs() < 1e-6);
    assert_eq!(channel.apply(channel.shadows), 0.0);
    assert_eq!(channel.highlights, 1.0);
}

#[test]
fn black_point_is_clamped_to_zero_for_medians_near_zero() {
    // median 0.01, MAD 0.01 -> 0.01 - 0.044478 would be negative.
    let channel = single(0.01, 0.01);
    assert_eq!(channel.shadows, 0.0);
    assert!((channel.apply(0.01) - 0.25).abs() < 1e-4);
}

#[test]
fn black_point_stays_below_the_highlights_for_medians_near_one() {
    // Without the upper clamp the black point would reach 1 and the rescale would divide by zero.
    for median in [0.9995, 1.0] {
        let channel = single(median, 0.0);
        assert!(channel.shadows <= 0.999);
        assert!(channel.apply(median).is_finite());
        assert!(channel.apply(1.0).is_finite());
    }
}

#[test]
fn empty_statistics_give_no_channels() {
    assert!(DisplayStretch::auto(&[], false).channels.is_empty());
    assert!(DisplayStretch::auto(&[], true).channels.is_empty());
}

#[test]
fn the_parameters_of_the_automatic_stretch_can_be_chosen() {
    let stats = [ChannelStatistics {
        median: 0.1,
        mad: 0.01,
    }];
    let stretch = DisplayStretch::auto_with(&stats, false, -2.0, 0.4);
    let channel = stretch.channels[0];
    assert!((channel.shadows - (0.1 - 2.0 * 1.4826 * 0.01)).abs() < 1e-6);
    assert!((channel.apply(0.1) - 0.4).abs() < 1e-4);
}
