//! Port of `SigmaClippingTests` (IntegrationTests.swift, SIDEREA-247): the clipping math on single pixel stacks.

use stack_stacking::sigma_clipping::{ClipResult, LANES, SigmaClipping, SortingNetwork};

/// Eleven values around 10 (mean of the cluster is about 10).
const CLUSTER: [f32; 11] = [
    10.0, 10.1, 9.9, 10.0, 10.05, 9.95, 10.0, 10.1, 9.9, 10.0, 10.05,
];

fn mean(values: &[f32]) -> f32 {
    values.iter().fold(0.0, |sum, value| sum + value) / values.len() as f32
}

fn with(values: &[f32], extra: &[f32]) -> Vec<f32> {
    values.iter().chain(extra).copied().collect()
}

fn close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{actual} differs from {expected} by more than {tolerance}"
    );
}

#[test]
fn rejects_an_outlier_and_ignores_nan() {
    let clean = [1.0, 1.1, 0.9, 1.0, 1.05, 0.95, 1.0];
    let mut values = with(&clean, &[10.0]);

    let (clipped_mean, rejected) = SigmaClipping::default().clipped_mean(&mut values);
    assert_eq!(rejected, 1);
    close(clipped_mean, mean(&clean), 1e-6);

    let mut with_gaps = with(&[f32::NAN], &clean);
    with_gaps.extend([f32::NAN, 10.0]);
    let result = SigmaClipping::default().clipped_mean(&mut with_gaps);
    assert_eq!(result.1, 1);
    close(result.0, clipped_mean, 1e-6);

    let mut empty = [f32::NAN, f32::NAN];
    assert_eq!(SigmaClipping::default().clipped_mean(&mut empty), (0.0, 0));
}

#[test]
fn clip_reports_the_range_of_the_kept_values_so_both_sides_can_be_told() {
    // The kept range is cut from the sorted values: below its lower bound was rejected low, above its upper bound high.
    let mut low = with(&CLUSTER, &[5.0]);
    let low_result = SigmaClipping {
        low_sigma: 2.0,
        high_sigma: 100.0,
        ..SigmaClipping::default()
    }
    .clip(&mut low);
    assert_eq!(low_result.rejected, 1);
    assert_eq!(low_result.kept, Some(9.9..=10.1));
    assert!(5.0 < *low_result.kept.expect("a kept range").start());

    let mut high = with(&CLUSTER, &[12.0]);
    let high_result = SigmaClipping {
        low_sigma: 100.0,
        high_sigma: 3.0,
        ..SigmaClipping::default()
    }
    .clip(&mut high);
    assert_eq!(high_result.rejected, 1);
    assert_eq!(high_result.kept, Some(9.9..=10.1));
    assert!(12.0 > *high_result.kept.expect("a kept range").end());
    close(high_result.mean, mean(&CLUSTER), 1e-5);
}

#[test]
fn clip_keeps_the_whole_range_when_nothing_is_rejected_and_none_without_values() {
    let mut clean = CLUSTER.to_vec();
    let untouched = SigmaClipping::default().clip(&mut clean);
    assert_eq!(untouched.rejected, 0);
    assert_eq!(untouched.kept, Some(9.9..=10.1)); // min..=max of all values

    let mut only_gaps = [f32::NAN, f32::NAN, f32::NAN];
    assert_eq!(
        SigmaClipping::default().clip(&mut only_gaps),
        ClipResult {
            mean: 0.0,
            rejected: 0,
            kept: None
        }
    );
}

#[test]
fn clips_a_low_outlier_only_within_low_sigma() {
    // (low sigma, expected rejected): the outlier 5 sits about 3.3 sigma below the median: 2 clips it, 4 does not.
    for (low_sigma, expected_rejected) in [(2.0, 1), (4.0, 0)] {
        let all = with(&CLUSTER, &[5.0]);
        let mut values = all.clone();
        let result = SigmaClipping {
            low_sigma,
            high_sigma: 100.0,
            ..SigmaClipping::default()
        }
        .clipped_mean(&mut values);

        assert_eq!(result.1, expected_rejected, "low sigma {low_sigma}");
        let expected = if expected_rejected == 1 {
            mean(&CLUSTER)
        } else {
            mean(&all)
        };
        close(result.0, expected, 1e-5);
    }
}

#[test]
fn asymmetric_thresholds_only_reject_on_the_tight_side() {
    // (low sigma, high sigma, the one rejected value): 8 and 12 are equally far from the median of 10 (about 2.4 sigma).
    for (low_sigma, high_sigma, rejected_value) in [(4.0, 2.0, 12.0_f32), (2.0, 4.0, 8.0)] {
        let kept = with(&CLUSTER, &[if rejected_value == 12.0 { 8.0 } else { 12.0 }]);
        let mut values = with(&CLUSTER, &[8.0, 12.0]);
        let result = SigmaClipping {
            low_sigma,
            high_sigma,
            ..SigmaClipping::default()
        }
        .clipped_mean(&mut values);

        assert_eq!(result.1, 1, "sigmas {low_sigma}/{high_sigma}");
        close(result.0, mean(&kept), 1e-5);
    }
}

#[test]
fn a_masked_outlier_falls_out_in_a_second_round() {
    // The 1000 inflates sigma so much that 12 is invisible in the first round; once 1000 is gone, 12 is far out.
    let cluster: Vec<f32> = (0..18)
        .map(|index| 10.0 + 0.05 * ((index % 3) as f32 - 1.0))
        .collect();
    let mut values = with(&cluster, &[12.0, 1000.0]);
    let two_rounds = SigmaClipping::default().clipped_mean(&mut values);
    assert_eq!(two_rounds.1, 2);
    close(two_rounds.0, mean(&cluster), 1e-5);

    let mut limited = with(&cluster, &[12.0, 1000.0]);
    let one_round = SigmaClipping {
        max_iterations: 1,
        ..SigmaClipping::default()
    }
    .clipped_mean(&mut limited);
    assert_eq!(one_round.1, 1);
    close(one_round.0, mean(&with(&cluster, &[12.0])), 1e-4);
}

#[test]
fn too_few_values_are_averaged_plainly() {
    for input in [vec![3.0_f32], vec![3.0, 7.0]] {
        let mut values = input.clone();
        // Thresholds this tight would clip almost anything, but never below the minimum of values.
        let result = SigmaClipping {
            low_sigma: 0.1,
            high_sigma: 0.1,
            ..SigmaClipping::default()
        }
        .clipped_mean(&mut values);

        assert_eq!(result.1, 0);
        assert_eq!(result.0, mean(&input));
    }
}

#[test]
fn identical_values_yield_that_value() {
    let mut values = [0.25_f32; 4];
    let result = SigmaClipping::default().clipped_mean(&mut values);

    assert_eq!(result.0, 0.25);
    assert_eq!(result.1, 0);
}

#[test]
fn the_values_come_back_reordered_with_the_gaps_behind_the_data() {
    // The integration relies on this: the clipper sorts in place and the caller looks the values up again by frame.
    let mut values = [3.0, f32::NAN, 1.0, 2.0, f32::NAN];
    SigmaClipping::default().clip(&mut values);

    assert_eq!(values[..3], [1.0, 2.0, 3.0]);
    assert!(values[3].is_nan() && values[4].is_nan());
}

/// The clipping on a plainly sorted copy: the definition `clip` has to keep, whatever it does to be fast.
fn naive_clip(clipping: &SigmaClipping, values: &[f32]) -> (f32, usize, Option<(f32, f32)>) {
    let mut sorted: Vec<f32> = values.iter().copied().filter(|v| !v.is_nan()).collect();
    sorted.sort_by(f32::total_cmp);
    if sorted.is_empty() {
        return (0.0, 0, None);
    }
    let (mut low, mut high) = (0, sorted.len());
    for _ in 0..clipping.max_iterations {
        let count = high - low;
        if count < 3 {
            break;
        }
        let middle = low + count / 2;
        let center = if count % 2 == 0 {
            (sorted[middle - 1] + sorted[middle]) / 2.0
        } else {
            sorted[middle]
        };
        let mean = sorted[low..high].iter().map(|v| f64::from(*v)).sum::<f64>() / count as f64;
        let squares: f64 = sorted[low..high]
            .iter()
            .map(|v| (f64::from(*v) - mean).powi(2))
            .sum();
        let sigma = (squares / count as f64).sqrt() as f32;
        if sigma.is_nan() || sigma <= 0.0 {
            break;
        }
        let (low_cut, high_cut) = (
            center - clipping.low_sigma * sigma,
            center + clipping.high_sigma * sigma,
        );
        let new_low = sorted[low..high]
            .iter()
            .take_while(|v| **v < low_cut)
            .count()
            + low;
        let new_high = sorted[new_low..high]
            .iter()
            .rposition(|v| *v <= high_cut)
            .map_or(new_low, |position| new_low + position + 1);
        if new_high < new_low + 2 || (new_low == low && new_high == high) {
            break;
        }
        (low, high) = (new_low, new_high);
    }
    let mean = sorted[low..high].iter().map(|v| f64::from(*v)).sum::<f64>() / (high - low) as f64;
    (
        mean as f32,
        sorted.len() - (high - low),
        Some((sorted[low], sorted[high - 1])),
    )
}

#[test]
fn clip_gives_what_clipping_a_sorted_copy_gives_for_every_stack_size() {
    // Sizes on both sides of every sorting network the fast path has, with NaN gaps, outliers and repeated values.
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1_u64 << 53) as f64
    };
    for count in (1..=70).chain([100, 129, 300]) {
        for round in 0..20 {
            let values: Vec<f32> = (0..count)
                .map(|_| {
                    let draw = next();
                    match (draw * 20.0) as u32 {
                        0 => f32::NAN,
                        1 => 100.0 * next() as f32,
                        2 => 0.5,
                        _ => 0.5 + 0.02 * (next() as f32 - 0.5),
                    }
                })
                .collect();
            let clipping = SigmaClipping::default();
            let expected = naive_clip(&clipping, &values);
            let mut scratch = values.clone();
            let actual = clipping.clip(&mut scratch);
            assert_eq!(
                (
                    actual.mean,
                    actual.rejected,
                    actual.kept.map(|range| (*range.start(), *range.end()))
                ),
                expected,
                "{count} values, round {round}: {values:?}"
            );
        }
    }
}

#[test]
fn the_sorting_network_sorts_every_lane_for_every_row_count() {
    let mut state: u64 = 0xD1B5_4A32_D192_ED03;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1_u64 << 53) as f64
    };
    for count in (1..=70).chain([100, 129, 300]) {
        let mut rows: Vec<[f32; LANES]> = (0..count)
            .map(|_| {
                std::array::from_fn(|_| match (next() * 10.0) as u32 {
                    0 => f32::INFINITY,
                    1 => f32::NEG_INFINITY,
                    2 => 0.25,
                    _ => next() as f32,
                })
            })
            .collect();
        let expected: Vec<Vec<f32>> = (0..LANES)
            .map(|lane| {
                let mut column: Vec<f32> = rows.iter().map(|row| row[lane]).collect();
                column.sort_by(f32::total_cmp);
                column
            })
            .collect();
        SortingNetwork::new(count).sort_lanes(&mut rows);
        for (lane, column) in expected.iter().enumerate() {
            let sorted: Vec<f32> = rows.iter().map(|row| row[lane]).collect();
            assert_eq!(&sorted, column, "{count} rows, lane {lane}");
        }
    }
}

#[test]
fn clip_sorted_agrees_with_clip_on_the_same_values() {
    let clipping = SigmaClipping::default();
    let mut values = with(&CLUSTER, &[12.0, 3.0]);
    let mut sorted = values.clone();
    sorted.sort_by(f32::total_cmp);
    assert_eq!(clipping.clip_sorted(&sorted), clipping.clip(&mut values));
    assert_eq!(clipping.clip_sorted(&[]).kept, None);
}
