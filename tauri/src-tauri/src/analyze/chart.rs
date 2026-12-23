//! The night chart of the Analyze step as the window draws it (SIDEREA-259): one point per measured light over the time it was taken,
//! the chosen metric on the y axis. What the points are, where the compressed time axis breaks, which labels fit and what the limit line
//! does is `stack_stacking::NightChart`; this adds the y scale (the window draws SVG, there is no chart library) and the spoken texts.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use stack_core::l10n::{Language, language};
use stack_stacking::FrameTableRow;
use stack_stacking::text_order::localized_standard_compare;
use stack_stacking::{AnalysisMetric, LabelAlignment, LimitStep, NightChart, TimeLabel};

use crate::l10n::{tr, trf};

/// Width of a character of the time labels (`Theme.Fonts.value` is monospaced at 10.5 pt in the Swift app).
pub const TIME_CHARACTER_WIDTH: f64 = 6.5;

pub fn metric_of(name: &str) -> Option<AnalysisMetric> {
    Some(match name {
        "stars" => AnalysisMetric::Stars,
        "fwhm" => AnalysisMetric::Fwhm,
        "roundness" => AnalysisMetric::Roundness,
        "signal" => AnalysisMetric::Signal,
        "background" => AnalysisMetric::Background,
        _ => return None,
    })
}

/// A value as the chart speaks and labels it: the signal as a percentage, the rest with up to three decimals (Swift: `formatted()`).
pub fn value_text(metric: AnalysisMetric, value: f64) -> String {
    if metric == AnalysisMetric::Signal {
        return trf("%lld %%", &[&((value * 100.0).round() as i64)]);
    }
    let mut text = format!("{value:.3}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "-0" {
        text = "0".to_string();
    }
    if language() == Language::German {
        text = text.replace('.', ",");
    }
    text
}

/// The title of the y axis.
pub fn axis_title(metric: AnalysisMetric) -> String {
    match metric {
        AnalysisMetric::Fwhm => tr("FWHM (px)"),
        AnalysisMetric::Signal => tr("Signal (% of median)"),
        other => other.title(),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PointDto {
    pub url: String,
    pub name: String,
    pub x: f64,
    pub value: f64,
    pub value_text: String,
    /// The index in `series`: colour and shape.
    pub series: usize,
    pub marked: bool,
    pub kept: bool,
    pub excluded: bool,
    pub reference: bool,
    /// What a screen reader says after the name: the value and the marks.
    pub spoken: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SegmentDto {
    pub title: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LabelDto {
    pub x: f64,
    pub time: String,
    pub date: Option<String>,
    pub spoken: String,
    /// "leading", "center" or "trailing": where on the label the position sits.
    pub alignment: &'static str,
}

impl LabelDto {
    fn new(x: f64, label: &TimeLabel, alignment: LabelAlignment) -> LabelDto {
        LabelDto {
            x,
            time: label.time.clone(),
            date: label.date.clone(),
            spoken: label.spoken.clone(),
            alignment: match alignment {
                LabelAlignment::Leading => "leading",
                LabelAlignment::Center => "center",
                LabelAlignment::Trailing => "trailing",
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChartDto {
    pub metric: &'static str,
    pub title: String,
    pub higher_is_better: bool,
    pub axis_length: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub ticks: Vec<ChartTick>,
    pub points: Vec<PointDto>,
    pub segments: Vec<SegmentDto>,
    /// The stretches of the axis where time was cut out.
    pub gaps: Vec<(f64, f64)>,
    pub labels: Vec<LabelDto>,
    /// The comparison groups' titles in a stable order, which fixes their colours and shapes.
    pub series: Vec<String>,
    pub undated: usize,
    pub unvalued: usize,
    pub unvalued_text: Option<String>,
    pub undated_text: Option<String>,
    pub shows_camera_clock: bool,
    /// What a screen reader says about the chart as a whole.
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChartTick {
    pub value: f64,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChartRequest {
    pub metric: String,
    /// The width of the plot in points, which the time labels are fitted into.
    pub plot_width: f64,
}

/// The comparison groups' titles in a fixed order (sorted, over every light of the project), so a group keeps its colour when a metric
/// has no value, a review narrows the table or measurements arrive.
pub fn series_of(all: &[FrameTableRow]) -> Vec<String> {
    let titles: BTreeSet<String> = all
        .iter()
        .filter_map(|row| row.analysis_group.clone())
        .collect();
    let mut series: Vec<String> = titles.into_iter().collect();
    series.sort_by(|lhs, rhs| localized_standard_compare(lhs, rhs));
    series
}

/// 4 to 6 round values from `low` to `high`.
fn nice_ticks(low: f64, high: f64) -> Vec<f64> {
    let range = high - low;
    if range <= 0.0 || !range.is_finite() {
        return vec![low];
    }
    let rough = range / 5.0;
    let magnitude = 10f64.powf(rough.log10().floor());
    let normalized = rough / magnitude;
    let step = magnitude
        * if normalized <= 1.0 {
            1.0
        } else if normalized <= 2.0 {
            2.0
        } else if normalized <= 5.0 {
            5.0
        } else {
            10.0
        };
    let mut ticks = Vec::new();
    let mut value = (low / step).ceil() * step;
    while value <= high + step * 1e-9 {
        // Round away the float noise of repeated additions.
        ticks.push((value / step).round() * step);
        value += step;
    }
    ticks
}

fn spoken_value(
    metric: AnalysisMetric,
    point: &stack_stacking::night_chart::NightChartPoint,
) -> String {
    let mut parts = vec![value_text(metric, point.value)];
    if point.is_marked {
        parts.push(tr("Marked"));
    }
    if point.is_excluded {
        parts.push(tr("Excluded"));
    }
    if point.is_reference {
        parts.push(tr("Reference"));
    }
    parts.join(", ")
}

fn summary_of(chart: &NightChart) -> String {
    let marked = chart.points.iter().filter(|point| point.is_marked).count();
    let mut parts = vec![trf(
        "%lld lights, %lld marked",
        &[&chart.points.len(), &marked],
    )];
    if let (Some(first), Some(last)) = (chart.first_time_spoken(), chart.last_time_spoken()) {
        parts.push(trf("From %@ to %@", &[&first, &last]));
    }
    match chart.gap_count() {
        0 => {}
        1 => parts.push(tr("One break in the time axis")),
        count => parts.push(trf("%lld breaks in the time axis", &[&count])),
    }
    parts.join(". ")
}

/// The chart of `rows` (the table's rows) for a metric; `all` are all lights of the project, which fix the series.
pub fn make(
    rows: &[FrameTableRow],
    all: &[FrameTableRow],
    metric: AnalysisMetric,
    name: &'static str,
    plot_width: f64,
) -> ChartDto {
    let chart = NightChart::make(rows, metric);
    let mut series = series_of(all);
    for point in &chart.points {
        if !series.contains(&point.series) {
            series.push(point.series.clone());
        }
    }
    let values = chart.points.iter().map(|point| point.value);
    let (mut low, mut high) = values
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
            (low.min(value), high.max(value))
        });
    if chart.points.is_empty() {
        (low, high) = (0.0, 1.0);
    }
    if matches!(metric, AnalysisMetric::Stars | AnalysisMetric::Signal) {
        low = low.min(0.0);
    }
    if high <= low {
        high = low + 1.0;
    }
    let padding = (high - low) * 0.05;
    let (y_min, y_max) = (if low == 0.0 { 0.0 } else { low - padding }, high + padding);
    let ticks = nice_ticks(y_min, y_max)
        .into_iter()
        .map(|value| ChartTick {
            value,
            text: value_text(metric, value),
        })
        .collect();
    let labels = chart
        .axis_labels(plot_width, TIME_CHARACTER_WIDTH)
        .iter()
        .map(|label| LabelDto::new(label.x, &label.label, label.alignment))
        .collect();
    let unvalued_text = (chart.unvalued > 0).then(|| {
        trf(
            "%lld frames have no value for %@",
            &[&chart.unvalued, &metric.title()],
        )
    });
    let undated_text =
        (chart.undated > 0).then(|| trf("%lld frames without a capture time", &[&chart.undated]));
    ChartDto {
        metric: name,
        title: axis_title(metric),
        higher_is_better: metric.higher_is_better(),
        axis_length: chart.axis_length().max(1.0),
        y_min,
        y_max,
        ticks,
        points: chart
            .points
            .iter()
            .map(|point| PointDto {
                url: point.url.to_string_lossy().into_owned(),
                name: point
                    .url
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
                x: point.x,
                value: point.value,
                value_text: value_text(metric, point.value),
                series: series
                    .iter()
                    .position(|title| *title == point.series)
                    .unwrap_or(0),
                marked: point.is_marked,
                kept: point.is_kept,
                excluded: point.is_excluded,
                reference: point.is_reference,
                spoken: spoken_value(metric, point),
            })
            .collect(),
        segments: chart
            .segments
            .iter()
            .map(|segment| SegmentDto {
                title: segment.title.clone(),
                start: segment.start,
                end: segment.end,
            })
            .collect(),
        gaps: chart.gaps(),
        labels,
        series,
        undated: chart.undated,
        unvalued: chart.unvalued,
        unvalued_text,
        undated_text,
        shows_camera_clock: chart.shows_camera_clock(),
        summary: summary_of(&chart),
    }
}

/// The frames still in the stack that lie beyond the limit line on the worse side of the metric.
pub fn beyond(rows: &[FrameTableRow], metric: AnalysisMetric, limit: f64) -> BTreeSet<PathBuf> {
    NightChart::make(rows, metric)
        .urls_beyond(limit, metric.higher_is_better())
        .into_iter()
        .collect()
}

/// The limit after one step of the handle's keys.
pub fn stepped(
    rows: &[FrameTableRow],
    metric: AnalysisMetric,
    current: Option<f64>,
    increase: bool,
) -> Option<f64> {
    NightChart::make(rows, metric).stepped_limit(
        current,
        metric,
        if increase {
            LimitStep::Increase
        } else {
            LimitStep::Decrease
        },
    )
}

/// The limit a drag of the handle sets.
pub fn dragged(
    metric: AnalysisMetric,
    value: Option<f64>,
    distance_from_worse_edge: f64,
) -> Option<f64> {
    NightChart::dragged_limit(value, distance_from_worse_edge, metric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_numbers() {
        assert_eq!(
            nice_ticks(0.0, 100.0),
            vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
        );
        let ticks = nice_ticks(2.1, 3.9);
        assert!(ticks.first().is_some_and(|first| *first >= 2.1));
        assert!(
            ticks
                .iter()
                .all(|tick| (tick * 10.0).fract().abs() < 1e-9 || (tick * 10.0).fract() > 0.999999)
        );
    }

    #[test]
    fn a_value_is_spoken_without_trailing_zeros() {
        assert_eq!(value_text(AnalysisMetric::Fwhm, 2.5), "2.5");
        assert_eq!(value_text(AnalysisMetric::Stars, 120.0), "120");
        assert_eq!(value_text(AnalysisMetric::Background, 0.12345), "0.123");
    }
}
