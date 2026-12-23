//! Port of `ChannelStatisticsTests` (StretchTests.swift) and the median part of `ParallelSelectionTests`.

mod common;

use common::{image, mono_row};
use stack_core::{ChannelStatistics, ImageAnalysis, median};

fn stats(median: f32, mad: f32) -> ChannelStatistics {
    ChannelStatistics { median, mad }
}

#[test]
fn computes_median_and_mad_per_channel() {
    // Channel 0: median 3, |deviations| 2 1 0 1 97 -> MAD 1. Channel 1 is constant -> MAD 0.
    let mut pixels = vec![1.0, 2.0, 3.0, 4.0, 100.0];
    pixels.extend([10.0; 5]);
    pixels.extend([5.0, 4.0, 3.0, 2.0, 1.0]);
    let statistics = image(5, 1, 3, &pixels).channel_statistics();
    assert_eq!(
        statistics,
        [stats(3.0, 1.0), stats(10.0, 0.0), stats(3.0, 1.0)]
    );
}

#[test]
fn even_count_median_averages_the_two_middle_values() {
    // Sorted: 1 2 6 8 9 40 -> median (6 + 8) / 2 = 7. |deviations| 6 5 1 1 2 33 -> sorted 1 1 2 5 6 33 -> MAD 3.5.
    let statistics = mono_row(&[9.0, 1.0, 40.0, 6.0, 2.0, 8.0]).channel_statistics();
    assert_eq!(statistics, [stats(7.0, 3.5)]);
}

#[test]
fn ignores_nan_pixels() {
    // Aligned frames carry NaN where they have no data. Finite values 1 2 3 4 100 -> median 3, MAD 1.
    let n = f32::NAN;
    let statistics = mono_row(&[n, 1.0, 2.0, n, 3.0, 4.0, n, 100.0]).channel_statistics();
    assert_eq!(statistics, [stats(3.0, 1.0)]);
}

#[test]
fn channel_without_finite_values_has_zero_statistics() {
    let n = f32::NAN;
    let statistics = image(2, 1, 3, &[n, n, 0.2, 0.4, 0.1, 0.1]).channel_statistics();
    assert_eq!(statistics[0], stats(0.0, 0.0));
    assert!((statistics[1].median - 0.3).abs() < 1e-6);
}

#[test]
fn single_pixel_has_median_and_zero_mad() {
    assert_eq!(mono_row(&[0.42]).channel_statistics(), [stats(0.42, 0.0)]);
}

fn reference_median(numbers: &[f32]) -> f32 {
    let mut sorted = numbers.to_vec();
    sorted.sort_by(f32::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    } else {
        sorted[middle]
    }
}

#[test]
fn matches_sorted_reference_on_large_pseudo_random_channel() {
    // 10 001 values from an LCG, quantized to 200 levels so there are many duplicates.
    let mut state: u32 = 12345;
    let values: Vec<f32> = (0..10_001)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) % 200) as f32 / 200.0
        })
        .collect();
    let center = reference_median(&values);
    let deviations: Vec<f32> = values.iter().map(|v| (v - center).abs()).collect();
    let mad = reference_median(&deviations);
    assert_eq!(mono_row(&values).channel_statistics(), [stats(center, mad)]);

    // Even count: drop one value.
    let even = &values[..values.len() - 1];
    let even_center = reference_median(even);
    let even_deviations: Vec<f32> = even.iter().map(|v| (v - even_center).abs()).collect();
    let even_mad = reference_median(&even_deviations);
    assert_eq!(
        mono_row(even).channel_statistics(),
        [stats(even_center, even_mad)]
    );
}

/// The large-input path (histogram selection) must give the exact order statistic, also with negatives, both
/// zeros, many duplicates, an even count and a smooth row-by-row surface.
#[test]
fn large_median_matches_sorting() {
    for count in [300_001_usize, 300_000] {
        let mut state: u64 = 0x2545_F491_4F6C_DD1D;
        let mut values: Vec<f32> = (0..count)
            .map(|index| match index % 4 {
                0 => {
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    ((state >> 40) as f32 / (1u64 << 23) as f32) - 1.0
                }
                1 => (index % 997) as f32 / 997.0, // smooth, many duplicates
                2 => 0.25,                         // a large run of equal values
                _ => {
                    if index % 8 == 3 {
                        -0.0
                    } else {
                        0.0
                    }
                }
            })
            .collect();
        let reference = reference_median(&values);
        assert_eq!(median(&mut values), Some(reference), "count {count}");
    }
}

#[test]
fn smooth_surface_median_is_exact() {
    // A fitted background model: values grow smoothly along rows and columns.
    let (width, height) = (700, 500);
    let mut values: Vec<f32> = (0..width * height)
        .map(|index| (index % width) as f32 * 0.001 + (index / width) as f32 * 0.002)
        .collect();
    let reference = reference_median(&values);
    assert_eq!(median(&mut values), Some(reference));
}

#[test]
fn the_median_of_nothing_is_nothing() {
    assert_eq!(median(&mut []), None);
}

#[test]
fn the_analysis_has_one_statistic_per_histogram_channel() {
    let source = image(2, 1, 3, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
    let analysis = ImageAnalysis::of(&source);
    assert_eq!(analysis.statistics.len(), 3);
    assert_eq!(analysis.statistics.len(), analysis.histogram.counts.len());
    assert_eq!(analysis.histogram, source.histogram());
    assert_eq!(analysis.statistics, source.channel_statistics());
}

/// A channel above the size where the passes read the channel itself (no copy) must give what sorting a copy gives: NaN
/// gaps, negative values, both zeros, many duplicates, an even and an odd count of values, and an infinite value.
#[test]
fn a_large_channel_with_gaps_has_the_statistics_of_its_sorted_values() {
    let (width, height) = (700, 500);
    for gaps in [0, 1, 2] {
        let mut state: u64 = 0x2545_F491_4F6C_DD1D;
        let pixels: Vec<f32> = (0..width * height)
            .map(|index| match index % 5 {
                0 => {
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    ((state >> 40) as f32 / (1u64 << 23) as f32) - 1.0
                }
                1 => (index % 997) as f32 / 997.0,
                2 => 0.25,
                3 if index % 10 == 3 => -0.0,
                3 if index % 7 == 0 => f32::INFINITY,
                3 => 0.0,
                _ if index < gaps * 1000 => f32::NAN,
                _ => 0.5,
            })
            .collect();
        let values: Vec<f32> = pixels.iter().copied().filter(|v| !v.is_nan()).collect();
        let center = reference_median(&values);
        let deviations: Vec<f32> = values.iter().map(|v| (v - center).abs()).collect();
        let reference = stats(center, reference_median(&deviations));
        let statistics = image(width, height, 1, &pixels).channel_statistics();
        assert_eq!(statistics, [reference], "{gaps} gap blocks");
    }
}

#[test]
fn a_large_channel_of_nothing_but_gaps_has_zero_statistics() {
    let pixels = vec![f32::NAN; 600 * 500];
    assert_eq!(
        image(600, 500, 1, &pixels).channel_statistics(),
        [stats(0.0, 0.0)]
    );
}
