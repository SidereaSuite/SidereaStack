//! Swift: `NightChart.swift` (SIDEREA-254). The points of the Analyze step's night chart (SIDEREA-111): one point per measured light
//! over the time it was taken, the chosen metric on the y axis. The x axis is compressed: the nights follow each other with a small
//! gap, however many days lie between them (and between the nights of one session), so a night never shrinks to a dot. The app only
//! draws it. Texts are English (SIDEREA-252).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use unicode_segmentation::UnicodeSegmentation;

use crate::frame_assessment::{AnalysisGroupKey, AnalysisMetric};
use crate::frame_project::FrameProject;
use crate::frame_table::FrameTableRow;
use crate::sessions::CaptureScope;
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::time::Moment;

/// One light of the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct NightChartPoint {
    pub url: PathBuf,
    /// Seconds on the compressed axis.
    pub x: f64,
    /// When the frame was taken.
    pub time: Moment,
    /// The metric as measured; the signal as the share of its group's median (1 = the median).
    pub value: f64,
    /// The comparison group's title ("DB · 300 s"), one colour per series.
    pub series: String,
    /// Marked by the analysis and not kept by the user.
    pub is_marked: bool,
    pub is_kept: bool,
    /// Left out of the stack, by its own flag or because its session is.
    pub is_excluded: bool,
    /// The frame the stack aligns onto (chosen or automatic).
    pub is_reference: bool,
}

/// A session's stretch of the x axis.
#[derive(Debug, Clone, PartialEq)]
pub struct NightChartSegment {
    pub title: String,
    pub start: f64,
    pub end: f64,
    /// When the session's first plotted frame was taken (x = `start`).
    pub start_time: Moment,
}

/// A time on the axis (SIDEREA-123): the clock reading the table shows, with its calendar day.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeLabel {
    /// "21:14"; "02:40 CEST" in the hour that repeats when the clocks go back; "21:14 †" for the camera clock of a RAW frame.
    pub time: String,
    /// "5 Oct 2026"; `None` on the last label of a stretch that ends on the calendar day it began (the first one always has it).
    pub date: Option<String>,
    /// What VoiceOver says: the day and the time, and for a RAW frame that the time is the camera's clock.
    pub spoken: String,
}

/// An unbroken stretch of the x axis: the frames of one session between two compressed gaps (a new session or a pause of more than
/// `NightChart::NIGHT_BREAK`). Inside it x is the real time; the next stretch starts one gap further on.
#[derive(Debug, Clone, PartialEq)]
pub struct NightChartRun {
    pub start: f64,
    pub end: f64,
    pub first: TimeLabel,
    /// The time of its last frame; `None` when that is the first frame's own time (a lone frame, or frames within the same minute).
    pub last: Option<TimeLabel>,
    /// Another stretch follows after a compressed gap.
    pub gap_after: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelAlignment {
    /// The label begins at its x (the first of the axis, which sits at the plot's left edge).
    Leading,
    Center,
    /// The label ends at its x (the last of the axis, at the plot's right edge).
    Trailing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisLabel {
    pub x: f64,
    pub label: TimeLabel,
    pub alignment: LabelAlignment,
}

/// One VoiceOver step of the limit line's handle (the adjustable action's increment or decrement).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitStep {
    Increase,
    Decrease,
}

/// The chart as VoiceOver's audio graph needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioGraphEntry {
    pub category: String,
    pub value: f64,
    pub is_marked: bool,
    pub is_excluded: bool,
    pub is_reference: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioGraphSeries {
    pub name: String,
    pub entries: Vec<AudioGraphEntry>,
}

/// The frames in the order they were taken, and the points per comparison group. The compressed x axis means nothing spoken, so each
/// frame is a category named by its file.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioGraph {
    /// One per frame, in the order of `NightChart::points`; a file name that occurs twice is numbered ("light.fits (2)").
    pub categories: Vec<String>,
    pub series: Vec<AudioGraphSeries>,
    pub lowest: f64,
    pub highest: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NightChart {
    /// Session by session (in the order of the sessions), inside a session by capture time, whatever order the rows come in.
    pub points: Vec<NightChartPoint>,
    /// One per session that has a point, in the order of the sessions.
    pub segments: Vec<NightChartSegment>,
    /// The stretches of the axis in order: where the time labels go, and between two of them a gap the axis compresses.
    pub runs: Vec<NightChartRun>,
    /// Measured lights that have no capture time and so are not in `points`.
    pub undated: usize,
    /// Measured dated or undated lights that have no value for the metric (a clouded frame without stars has no FWHM, roundness or
    /// signal), so they are not in `points`. Lights without a measurement are in neither count.
    pub unvalued: usize,
}

type Candidate<'a> = (&'a FrameTableRow, f64, Moment);

impl NightChart {
    /// The gap between two nights is a tenth of the time frames were taken in (breaks between nights not counted), but not less than
    /// this many seconds; a session whose frames all share one time is this wide, so no segment has an empty x range.
    pub const MINIMUM_GAP: f64 = 600.0;
    pub const GAP_SHARE: f64 = 0.1;
    /// Frames of one session further apart than this (12 h) are on different nights; the axis shows the gap between them.
    pub const NIGHT_BREAK: f64 = 12.0 * 3600.0;
    /// A drag within this many points of the worse edge of the plot means "no line": nothing lies beyond the edge.
    pub const LIMIT_EDGE_TOLERANCE: f64 = 1.0;
    /// Room around a label that no other label may enter, in points.
    const LABEL_PADDING: f64 = 8.0;

    /// The frames still in the stack whose value lies strictly beyond `limit` on the worse side: below it when `higher_is_better`,
    /// above it otherwise. A frame exactly on the limit stays.
    pub fn urls_beyond(&self, limit: f64, higher_is_better: bool) -> HashSet<PathBuf> {
        self.points
            .iter()
            .filter(|point| {
                !point.is_excluded
                    && if higher_is_better {
                        point.value < limit
                    } else {
                        point.value > limit
                    }
            })
            .map(|point| point.url.clone())
            .collect()
    }

    /// The limit after one VoiceOver step: 1/20 of the range of the plotted values up or down from `current` (the worse end of the
    /// range while there is no line, so the first step in the better direction sets one). A step past the worse end removes the line
    /// (`None`); a step past the better end stops at it. A Stars limit is rounded to a whole number. Without a range to step in (no
    /// points, or all values equal) `current` stays.
    pub fn stepped_limit(
        &self,
        current: Option<f64>,
        metric: AnalysisMetric,
        step: LimitStep,
    ) -> Option<f64> {
        let values = self.points.iter().map(|point| point.value);
        let low = values.clone().fold(f64::INFINITY, f64::min);
        let high = values.fold(f64::NEG_INFINITY, f64::max);
        if self.points.is_empty() || high <= low {
            return current;
        }
        let higher = metric.higher_is_better();
        // A Stars step is at least one star: a smaller one would round back to where it started and the handle could not move.
        let size = if metric == AnalysisMetric::Stars {
            ((high - low) / 20.0).max(1.0)
        } else {
            (high - low) / 20.0
        };
        let signed = if step == LimitStep::Increase {
            size
        } else {
            -size
        };
        let stepped = current.unwrap_or(if higher { low } else { high }) + signed;
        // A Stars limit is a whole number (as in `dragged_limit`). It is rounded before the check against the worse end, so a step
        // that rounds onto that end removes the line instead of leaving one that excludes nothing.
        let next = if metric == AnalysisMetric::Stars {
            stepped.round()
        } else {
            stepped
        };
        if if higher { next <= low } else { next >= high } {
            return None;
        }
        // The ends of the range are whole star counts already, so clamping keeps a Stars limit whole.
        Some(next.clamp(low, high))
    }

    /// The limit a drag of the handle sets. `value` is the plot value under the pointer (`None` when the plot cannot say) and
    /// `distance_from_worse_edge` the pointer's distance from the plot's worse edge in points: within `LIMIT_EDGE_TOLERANCE` of it the
    /// line goes away. A Stars limit is a whole number, the other metrics keep the value as it is.
    pub fn dragged_limit(
        value: Option<f64>,
        distance_from_worse_edge: f64,
        metric: AnalysisMetric,
    ) -> Option<f64> {
        if distance_from_worse_edge <= Self::LIMIT_EDGE_TOLERANCE {
            return None;
        }
        let value = value?;
        Some(if metric == AnalysisMetric::Stars {
            value.round()
        } else {
            value
        })
    }

    /// The lights of `rows` that have a measurement and a value for `metric`. Flats, darks, bias and missing frames never show;
    /// lights without a capture time are left out and counted in `undated`.
    pub fn make(rows: &[FrameTableRow], metric: AnalysisMetric) -> NightChart {
        let mut candidates: Vec<(&FrameTableRow, f64)> = Vec::new();
        let mut unvalued = 0;
        for row in rows
            .iter()
            .filter(|row| row.group == FrameGroup::Lights && !row.is_missing)
        {
            match Self::value_of(row, metric).filter(|value| value.is_finite()) {
                Some(value) => candidates.push((row, value)),
                None => {
                    if row.metrics.is_some() {
                        unvalued += 1;
                    }
                }
            }
        }
        let dated: Vec<Candidate> = candidates
            .iter()
            .filter_map(|(row, value)| row.moment.map(|moment| (*row, *value, moment)))
            .collect();
        let undated = candidates.len() - dated.len();

        let mut by_scope: HashMap<&CaptureScope, Vec<Candidate>> = HashMap::new();
        for candidate in dated {
            by_scope
                .entry(&candidate.0.scope)
                .or_default()
                .push(candidate);
        }
        let mut sessions: Vec<Vec<Candidate>> = by_scope
            .into_values()
            .map(|mut members| {
                // Capture time order, whatever order the rows came in; equal times keep the rows' order (the sort is stable).
                members.sort_by_key(|member| member.2);
                members
            })
            .collect();
        sessions.sort_by(|lhs, rhs| {
            let (lhs, rhs) = (lhs[0].0, rhs[0].0);
            lhs.session_order
                .cmp(&rhs.session_order)
                .then_with(|| lhs.scope.key().cmp(&rhs.scope.key()))
        });
        // Real time between consecutive frames, with a break of more than `NIGHT_BREAK` (another night inside one session) left out.
        let intervals: Vec<Vec<f64>> = sessions
            .iter()
            .map(|members| {
                members
                    .windows(2)
                    .map(|pair| (pair[1].2 - pair[0].2) as f64)
                    .collect()
            })
            .collect();
        let active: f64 = intervals
            .iter()
            .map(|steps| {
                steps
                    .iter()
                    .filter(|step| **step <= Self::NIGHT_BREAK)
                    .sum::<f64>()
            })
            .sum();
        let gap = Self::MINIMUM_GAP.max(Self::GAP_SHARE * active);

        let mut points = Vec::new();
        let mut segments = Vec::new();
        let mut runs: Vec<NightChartRun> = Vec::new();
        let mut start = 0.0;
        for (members, steps) in sessions.iter().zip(&intervals) {
            let mut x = start;
            // The unbroken stretch being walked: where it began on the axis and which member it began with.
            let (mut run_first, mut run_start) = (0usize, start);
            let rows_of_session: Vec<&FrameTableRow> =
                members.iter().map(|member| member.0).collect();
            for (index, member) in members.iter().enumerate() {
                let (row, value, time) = *member;
                if index > 0 {
                    if steps[index - 1] <= Self::NIGHT_BREAK {
                        x += steps[index - 1];
                    } else {
                        runs.push(Self::run_of(
                            &rows_of_session,
                            run_first,
                            index - 1,
                            run_start,
                            x,
                        ));
                        x += gap;
                        run_first = index;
                        run_start = x;
                    }
                }
                points.push(NightChartPoint {
                    url: row.url.clone(),
                    x,
                    time,
                    value,
                    series: row
                        .analysis_group
                        .clone()
                        .unwrap_or_else(|| Self::title_of(row)),
                    is_marked: row.is_marked(),
                    is_kept: row.is_kept,
                    is_excluded: row.is_excluded_from_stack(),
                    is_reference: row.reference_role.is_some(),
                });
            }
            runs.push(Self::run_of(
                &rows_of_session,
                run_first,
                members.len() - 1,
                run_start,
                x,
            ));
            let end = if x > start {
                x
            } else {
                start + Self::MINIMUM_GAP
            };
            segments.push(NightChartSegment {
                title: members[0].0.session_title.clone(),
                start,
                end,
                start_time: members[0].2,
            });
            start = end + gap;
        }
        // A gap follows every stretch but the last.
        let count = runs.len();
        for (index, run) in runs.iter_mut().enumerate() {
            run.gap_after = index + 1 < count;
        }
        NightChart {
            points,
            segments,
            runs,
            undated,
            unvalued,
        }
    }

    /// The stretch of `rows[first..=last]` (one session's frames in capture order, no break of more than `NIGHT_BREAK` between them),
    /// `gap_after` still false: `make` knows only at the end which stretch is the last.
    fn run_of(
        rows: &[&FrameTableRow],
        first: usize,
        last: usize,
        start_x: f64,
        end_x: f64,
    ) -> NightChartRun {
        let (head, tail) = (rows[first], rows[last]);
        let first_label = Self::label_of(head, head.capture_date.clone());
        // The end of a stretch names its day only when that is not the day it began on.
        let last_label = Self::label_of(
            tail,
            if tail.capture_date == head.capture_date {
                None
            } else {
                tail.capture_date.clone()
            },
        );
        let same_time =
            tail.capture_time == head.capture_time && tail.capture_date == head.capture_date;
        NightChartRun {
            start: start_x,
            end: end_x,
            first: first_label,
            last: if first == last || same_time {
                None
            } else {
                Some(last_label)
            },
            gap_after: false,
        }
    }

    /// The table's own reading of the frame's time (`capture_time`, `capture_time_label`): local, the camera clock marked.
    fn label_of(row: &FrameTableRow, date: Option<String>) -> TimeLabel {
        let spoken = [row.capture_date.clone(), row.capture_time_label()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
        TimeLabel {
            time: row.capture_time.clone().unwrap_or_default(),
            date,
            spoken,
        }
    }

    /// The group title of a frame the analysis did not assess (no measurement): built from its own filter and exposure.
    fn title_of(row: &FrameTableRow) -> String {
        AnalysisGroupKey::new(
            row.filter.as_ref().map(|filter| filter.to_lowercase()),
            StackingSession::exposure_label(row.exposure),
            row.filter.clone(),
        )
        .title()
    }

    fn value_of(row: &FrameTableRow, metric: AnalysisMetric) -> Option<f64> {
        let metrics = row.metrics?;
        match metric {
            AnalysisMetric::Stars => Some(metrics.stars as f64),
            AnalysisMetric::Fwhm => metrics.fwhm,
            AnalysisMetric::Roundness => metrics.roundness,
            AnalysisMetric::Signal => row.signal_ratio,
            AnalysisMetric::Background => Some(metrics.background),
        }
    }

    /// The length of the x axis in its own unit (seconds on the compressed axis); 0 without points.
    pub fn axis_length(&self) -> f64 {
        self.segments.last().map_or(0.0, |segment| segment.end)
    }

    /// The compressed gaps between the stretches, on the x axis: where the chart draws a break.
    pub fn gaps(&self) -> Vec<(f64, f64)> {
        self.runs
            .windows(2)
            .map(|pair| (pair[0].end, pair[1].start))
            .collect()
    }

    pub fn gap_count(&self) -> usize {
        self.runs.len().saturating_sub(1)
    }

    /// For VoiceOver: the day and time of the first frame.
    pub fn first_time_spoken(&self) -> Option<&str> {
        self.runs.first().map(|run| run.first.spoken.as_str())
    }

    /// For VoiceOver: the day and time of the last frame.
    pub fn last_time_spoken(&self) -> Option<&str> {
        self.runs
            .last()
            .map(|run| run.last.as_ref().unwrap_or(&run.first).spoken.as_str())
    }

    /// Whether a time on the axis is a camera clock (it carries the camera clock mark), which the chart then explains.
    pub fn shows_camera_clock(&self) -> bool {
        self.runs.iter().any(|run| {
            std::iter::once(&run.first)
                .chain(run.last.as_ref())
                .any(|label| label.time.ends_with(FrameProject::CAMERA_CLOCK_MARK))
        })
    }

    /// The labels of the time axis that fit in `plot_width` points, by x. Every stretch could give a label at its start (time and
    /// day) and one at its end (time, and the day when it differs); a label is `character_width` per character of the longer of its
    /// two lines plus `LABEL_PADDING` wide. Labels are taken in this order of importance, each one only if it overlaps none taken
    /// before: the start of the first stretch and the end of the last one, then the start of every other stretch, then the end of
    /// every other stretch. So a night keeps its start, and a gap between nights keeps its far side, before an end is written next to
    /// a start.
    pub fn axis_labels(&self, plot_width: f64, character_width: f64) -> Vec<AxisLabel> {
        let axis_length = self.axis_length();
        let Some(last_run) = self.runs.last() else {
            return Vec::new();
        };
        if axis_length <= 0.0 || plot_width <= 0.0 {
            return Vec::new();
        }
        // Candidates with their rank (lower is taken first) and alignment.
        let mut candidates: Vec<(u8, AxisLabel)> = Vec::new();
        for (index, run) in self.runs.iter().enumerate() {
            let is_first = index == 0;
            let is_last_run = run.start == last_run.start;
            candidates.push((
                if is_first { 0 } else { 1 },
                AxisLabel {
                    x: run.start,
                    label: run.first.clone(),
                    alignment: if is_first {
                        LabelAlignment::Leading
                    } else {
                        LabelAlignment::Center
                    },
                },
            ));
            if let Some(last) = &run.last {
                candidates.push((
                    if is_last_run { 0 } else { 2 },
                    AxisLabel {
                        x: run.end,
                        label: last.clone(),
                        alignment: if is_last_run {
                            LabelAlignment::Trailing
                        } else {
                            LabelAlignment::Center
                        },
                    },
                ));
            }
        }
        let interval = |label: &AxisLabel| -> (f64, f64) {
            let characters = label.label.time.graphemes(true).count().max(
                label
                    .label
                    .date
                    .as_deref()
                    .map_or(0, |date| date.graphemes(true).count()),
            );
            let width = characters as f64 * character_width + Self::LABEL_PADDING;
            let position = label.x / axis_length * plot_width;
            match label.alignment {
                LabelAlignment::Leading => (position, position + width),
                LabelAlignment::Center => (position - width / 2.0, position + width / 2.0),
                LabelAlignment::Trailing => (position - width, position),
            }
        };
        candidates.sort_by(|lhs, rhs| lhs.0.cmp(&rhs.0).then(lhs.1.x.total_cmp(&rhs.1.x)));
        let mut taken: Vec<(AxisLabel, (f64, f64))> = Vec::new();
        for (_, candidate) in candidates {
            let wanted = interval(&candidate);
            // Touching is not overlapping: the padding is already inside the width.
            if taken
                .iter()
                .any(|(_, other)| other.0 < wanted.1 && wanted.0 < other.1)
            {
                continue;
            }
            taken.push((candidate, wanted));
        }
        let mut labels: Vec<AxisLabel> = taken.into_iter().map(|(label, _)| label).collect();
        labels.sort_by(|lhs, rhs| lhs.x.total_cmp(&rhs.x));
        labels
    }

    /// `series_order` is the order of the legend; a group it does not know follows in the order its first point appears. `None`
    /// without points.
    pub fn audio_graph(&self, series_order: &[String]) -> Option<AudioGraph> {
        if self.points.is_empty() {
            return None;
        }
        let mut seen_names: HashMap<String, usize> = HashMap::new();
        let categories: Vec<String> = self
            .points
            .iter()
            .map(|point| {
                let name = point
                    .url
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let count = seen_names.entry(name.clone()).or_insert(0);
                *count += 1;
                if *count == 1 {
                    name
                } else {
                    format!("{name} ({count})")
                }
            })
            .collect();
        let mut seen = HashSet::new();
        let names: Vec<&String> = series_order
            .iter()
            .chain(self.points.iter().map(|point| &point.series))
            .filter(|name| seen.insert(name.as_str()))
            .collect();
        let series = names
            .into_iter()
            .filter_map(|name| {
                let entries: Vec<AudioGraphEntry> = self
                    .points
                    .iter()
                    .zip(&categories)
                    .filter(|(point, _)| &point.series == name)
                    .map(|(point, category)| AudioGraphEntry {
                        category: category.clone(),
                        value: point.value,
                        is_marked: point.is_marked,
                        is_excluded: point.is_excluded,
                        is_reference: point.is_reference,
                    })
                    .collect();
                (!entries.is_empty()).then(|| AudioGraphSeries {
                    name: name.clone(),
                    entries,
                })
            })
            .collect();
        let lowest = self
            .points
            .iter()
            .map(|point| point.value)
            .fold(f64::INFINITY, f64::min);
        let highest = self
            .points
            .iter()
            .map(|point| point.value)
            .fold(f64::NEG_INFINITY, f64::max);
        Some(AudioGraph {
            categories,
            series,
            lowest,
            highest,
        })
    }
}
