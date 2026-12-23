//! Port of the extremes and clipping tests of `StretchMeasurementsTests`.

mod common;

use common::{image, mono_row};
use stack_core::{ChannelExtremes, ClippingCount};

#[test]
fn extremes_ignore_nan() {
    let extremes = mono_row(&[f32::NAN, 0.2, 0.7]).channel_extremes();
    assert_eq!(
        extremes,
        vec![ChannelExtremes {
            minimum: 0.2,
            maximum: 0.7
        }]
    );
}

#[test]
fn an_all_nan_channel_has_zero_extremes_and_no_extent() {
    let extremes = mono_row(&[f32::NAN, f32::NAN]).channel_extremes();
    assert_eq!(
        extremes,
        vec![ChannelExtremes {
            minimum: 0.0,
            maximum: 0.0
        }]
    );
    assert!(!extremes[0].has_extent());
}

#[test]
fn extremes_are_kept_per_channel() {
    // Planar: channel 0 is [0.1, 0.2], channel 1 [0.3, 0.9], channel 2 [-0.2, 1.5].
    let extremes = image(2, 1, 3, &[0.1, 0.2, 0.3, 0.9, -0.2, 1.5]).channel_extremes();
    assert_eq!(
        extremes,
        vec![
            ChannelExtremes {
                minimum: 0.1,
                maximum: 0.2
            },
            ChannelExtremes {
                minimum: 0.3,
                maximum: 0.9
            },
            ChannelExtremes {
                minimum: -0.2,
                maximum: 1.5
            },
        ]
    );
}

#[test]
fn clipping_counts_strictly_outside() {
    let count = mono_row(&[0.1, 0.2, 0.2, 0.9, 1.0]).clipping_count(0, 0.2, Some(0.9));
    assert_eq!(
        count,
        ClippingCount {
            below: 1,
            above: 1,
            total: 5
        }
    );
}

#[test]
fn clipping_without_a_high_level_counts_no_highlights() {
    let count = mono_row(&[0.1, 0.5, 1.0, f32::NAN]).clipping_count(0, 0.3, None);
    assert_eq!(
        count,
        ClippingCount {
            below: 1,
            above: 0,
            total: 3
        }
    );
}

#[test]
fn clipping_reads_the_requested_channel() {
    let image = image(2, 1, 3, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
    assert_eq!(
        image.clipping_count(2, 0.55, None),
        ClippingCount {
            below: 1,
            above: 0,
            total: 2
        }
    );
}

#[test]
fn levels_taken_from_the_extremes_clip_nothing() {
    let image = mono_row(&[0.3, 0.1, f32::NAN, 0.8]);
    let extremes = image.channel_extremes()[0];
    let count = image.clipping_count(0, extremes.minimum, Some(extremes.maximum));
    assert_eq!(
        count,
        ClippingCount {
            below: 0,
            above: 0,
            total: 3
        }
    );
}

#[test]
fn the_counts_of_every_channel_follow_the_levels_in_order() {
    let image = image(2, 1, 3, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
    let counts = image.clipping_counts(&[(0.15, None), (0.35, Some(0.35)), (0.0, Some(0.55))]);
    assert_eq!(
        counts,
        vec![
            ClippingCount {
                below: 1,
                above: 0,
                total: 2
            },
            ClippingCount {
                below: 1,
                above: 1,
                total: 2
            },
            ClippingCount {
                below: 0,
                above: 1,
                total: 2
            },
        ]
    );
    // One pair of levels too few: nothing is measured instead of guessing which channel is missing.
    assert!(image.clipping_counts(&[(0.0, None)]).is_empty());
}
