//! Port of `HistogramTests`, `HistogramColumnsTests` (StretchTests.swift), `HistogramRangeColumnsTests` and the fine
//! histogram tests of `StretchMeasurementsTests`.

mod common;

use common::{image, mono_row};
use stack_core::{Histogram, ImageError};

fn counts(values: &[f32], channels: usize) -> Vec<Vec<u64>> {
    image(values.len() / channels, 1, channels, values)
        .histogram()
        .counts
}

#[test]
fn places_values_in_their_bins() {
    // 0 -> first bin, 0.5 -> bin 512, 1.0 -> last bin (not one past it), two values in one bin add up.
    let counts = &counts(&[0.0, 0.5, 0.5, 1.0], 1)[0];
    assert_eq!(counts.len(), Histogram::BIN_COUNT);
    assert_eq!(counts[0], 1);
    assert_eq!(counts[512], 2);
    assert_eq!(counts[Histogram::BIN_COUNT - 1], 1);
    assert_eq!(counts.iter().sum::<u64>(), 4);
}

#[test]
fn clamps_out_of_range_values() {
    let counts = &counts(&[-0.5, 1.5, 0.25], 1)[0];
    assert_eq!(counts[0], 1);
    assert_eq!(counts[Histogram::BIN_COUNT - 1], 1);
    assert_eq!(counts[256], 1);
    assert_eq!(counts.iter().sum::<u64>(), 3);
}

#[test]
fn bins_each_channel_separately() {
    let counts = counts(&[0.0, 0.0, 1.0, 1.0, 0.5, 0.5], 3);
    assert_eq!(counts.len(), 3);
    assert_eq!(counts[0][0], 2);
    assert_eq!(counts[1][Histogram::BIN_COUNT - 1], 2);
    assert_eq!(counts[2][512], 2);
}

#[test]
fn skips_nan() {
    let counts = &counts(&[f32::NAN, 0.5], 1)[0];
    assert_eq!(counts[512], 1);
    assert_eq!(counts.iter().sum::<u64>(), 1);
}

#[test]
fn an_all_nan_image_has_the_full_bin_count_and_no_counts() {
    let counts = &counts(&[f32::NAN; 3], 1)[0];
    assert_eq!(counts.len(), Histogram::BIN_COUNT);
    assert!(counts.iter().all(|count| *count == 0));
}

#[test]
fn the_largest_value_below_one_stays_in_the_last_bin() {
    let counts = &counts(&[1.0_f32.next_down()], 1)[0];
    assert_eq!(counts[Histogram::BIN_COUNT - 1], 1);
    assert_eq!(counts.iter().sum::<u64>(), 1);
}

#[test]
fn bins_at_fine_resolution() {
    let counts = &mono_row(&[1.0, 0.5, f32::NAN])
        .histogram_with_bins(Histogram::FINE_BIN_COUNT)
        .unwrap()
        .counts[0];
    assert_eq!(counts.len(), 65_536);
    assert_eq!(counts[65_535], 1);
    assert_eq!(counts[32_768], 1);
    assert_eq!(counts.iter().sum::<u64>(), 2);
}

#[test]
fn the_fine_histogram_clamps_values_outside_the_range_into_the_edge_bins() {
    let counts = &mono_row(&[-0.5, 0.0, 1.5, 1.0, 0.25])
        .histogram_with_bins(Histogram::FINE_BIN_COUNT)
        .unwrap()
        .counts[0];
    assert_eq!(counts[0], 2);
    assert_eq!(counts[65_535], 2);
    assert_eq!(counts[16_384], 1);
    assert_eq!(counts.iter().sum::<u64>(), 5);
}

#[test]
fn a_histogram_needs_at_least_one_bin() {
    assert_eq!(
        mono_row(&[0.5]).histogram_with_bins(0),
        Err(ImageError::ZeroParameter("bin_count"))
    );
}

#[test]
fn sums_neighbouring_bins_into_columns() {
    let histogram = Histogram::new(vec![vec![1, 2, 3, 4, 5, 6, 7, 8]]);
    assert_eq!(
        histogram.columns(4, false),
        vec![vec![3.0, 7.0, 11.0, 15.0]]
    );
}

#[test]
fn log_scale_is_log1p_of_the_column_sum() {
    let histogram = Histogram::new(vec![vec![1, 2, 3, 4, 5, 6, 7, 8]]);
    let columns = &histogram.columns(4, true)[0];
    for (actual, sum) in columns.iter().zip([3.0_f64, 7.0, 11.0, 15.0]) {
        assert!((actual - sum.ln_1p()).abs() < 1e-12);
    }
}

#[test]
fn more_columns_than_bins_repeat_the_bin() {
    let histogram = Histogram::new(vec![vec![5, 9]]);
    assert_eq!(histogram.columns(4, false), vec![vec![5.0, 5.0, 9.0, 9.0]]);
}

#[test]
fn keeps_every_channel_and_every_count() {
    let mut red = vec![0_u64; Histogram::BIN_COUNT];
    let mut green = red.clone();
    red[0] = 3;
    red[Histogram::BIN_COUNT - 1] = 4;
    green[500] = 7;
    let columns = Histogram::new(vec![red, green]).columns(100, false);
    assert_eq!(columns.len(), 2);
    assert!(columns.iter().all(|column| column.len() == 100));
    assert_eq!(columns[0].iter().sum::<f64>(), 7.0);
    assert_eq!(columns[1].iter().sum::<f64>(), 7.0);
    assert_eq!(columns[0][0], 3.0);
    assert_eq!(columns[0][99], 4.0);
}

fn ranged() -> Histogram {
    Histogram::new(vec![vec![1, 2, 3, 4], vec![10, 20, 30, 40]])
}

#[test]
fn the_full_range_sums_the_bins_under_each_column() {
    let columns = ranged().columns_in_range(2, false, 0.0..=1.0, &[0]);
    assert_eq!(columns, vec![vec![3.0, 7.0]]);
}

#[test]
fn a_range_on_bin_edges_picks_whole_bins() {
    let columns = ranged().columns_in_range(2, false, 0.25..=0.75, &[0]);
    assert_eq!(columns, vec![vec![2.0, 3.0]]);
}

#[test]
fn a_range_that_cuts_a_bin_counts_it_in_proportion() {
    // From 0.5 to 2.5 in bin units: half of bins 0 and 1, then half of bins 1 and 2.
    let columns = ranged().columns_in_range(2, false, 0.125..=0.625, &[0]);
    assert_eq!((columns.len(), columns[0].len()), (1, 2));
    assert!((columns[0][0] - 1.5).abs() < 1e-9);
    assert!((columns[0][1] - 2.5).abs() < 1e-9);
}

#[test]
fn zoomed_into_one_bin_every_column_gets_its_share() {
    let columns = ranged().columns_in_range(4, false, 0.25..=0.5, &[0]);
    assert!(columns[0].iter().all(|value| (value - 0.5).abs() < 1e-9));
}

#[test]
fn only_the_asked_channels_are_returned_in_order() {
    let columns = ranged().columns_in_range(1, false, 0.0..=1.0, &[1, 0, 7]);
    assert_eq!(columns, vec![vec![100.0], vec![10.0]]);
}

#[test]
fn the_log_scale_takes_log1p_of_the_sums() {
    let columns = ranged().columns_in_range(2, true, 0.0..=1.0, &[0]);
    assert!((columns[0][0] - 3.0_f64.ln_1p()).abs() < 1e-12);
}

#[test]
fn no_columns_give_no_result() {
    assert!(
        ranged()
            .columns_in_range(0, false, 0.0..=1.0, &[0])
            .is_empty()
    );
    assert_eq!(ranged().columns(0, false), vec![Vec::<f64>::new(); 2]);
}
