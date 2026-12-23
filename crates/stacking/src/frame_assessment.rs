//! Swift: `FrameAssessment.swift` and `FrameProject.assessments(metrics:)` / `isAnalyzed(outcomes:)` (SIDEREA-254). How one light compares
//! with the others of its group (same filter and exposure time over all sessions): the numbers, the reasons it is marked and a score.
//! The texts are English only (SIDEREA-252): the number is written like Swift's `en_GB` locale.

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use crate::frame_analysis::{FrameAnalysisOutcome, FrameMetrics};
use crate::frame_analysis_store::FrameAnalysisStore;
use crate::frame_project::FrameProject;
use crate::frame_table::{
    FrameTableAssessment, FrameTableInputs, FrameTableMetrics, TableMark, TableMetric,
};
use crate::stacking_checks::StackingWarning;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};

/// The five numbers an analysed light is judged by (Swift: `AnalysisMetric`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnalysisMetric {
    Stars,
    Fwhm,
    Roundness,
    Signal,
    Background,
}

impl AnalysisMetric {
    pub const ALL: [AnalysisMetric; 5] = [
        AnalysisMetric::Stars,
        AnalysisMetric::Fwhm,
        AnalysisMetric::Roundness,
        AnalysisMetric::Signal,
        AnalysisMetric::Background,
    ];

    /// Which side of the scale is the good one: more stars and more signal are better, narrower and rounder stars (a smaller
    /// elongation) and a darker sky are better. The limit line of the night chart reads this to know which frames lie beyond it.
    pub fn higher_is_better(self) -> bool {
        matches!(self, AnalysisMetric::Stars | AnalysisMetric::Signal)
    }

    /// "Stars", "FWHM", "Roundness", "Signal", "Background": the name of the chart's metric and of a table column.
    pub fn title(self) -> String {
        match self {
            AnalysisMetric::Stars => tr("Stars"),
            AnalysisMetric::Fwhm => tr("FWHM"),
            AnalysisMetric::Roundness => tr("Roundness"),
            AnalysisMetric::Signal => tr("Signal"),
            AnalysisMetric::Background => tr("Background"),
        }
    }
}

impl From<AnalysisMetric> for TableMetric {
    fn from(metric: AnalysisMetric) -> TableMetric {
        match metric {
            AnalysisMetric::Stars => TableMetric::Stars,
            AnalysisMetric::Fwhm => TableMetric::Fwhm,
            AnalysisMetric::Roundness => TableMetric::Roundness,
            AnalysisMetric::Signal => TableMetric::Signal,
            AnalysisMetric::Background => TableMetric::Background,
        }
    }
}

/// Why a light stands out against the others of its group, with the measured amount. Several can apply to one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnalysisReason {
    /// Fewer stars than half the median; `fraction` is the share of the median's count (0 = no star at all).
    FewStars { fraction: f64 },
    /// Stars wider than 1.5 x the median; `ratio` is the FWHM divided by the median FWHM.
    WideStars { ratio: f64 },
    /// Stars rounder than the limit allows: the median elongation (long / short axis) of the bright stars.
    Elongated { roundness: f64 },
    /// Less than half the median signal; `fraction` is the share of the median's signal.
    WeakSignal { fraction: f64 },
    /// A sky brighter than 1.5 x the median; `ratio` is the background divided by the median background.
    BrightSky { ratio: f64 },
}

impl AnalysisReason {
    pub fn metric(&self) -> AnalysisMetric {
        match self {
            AnalysisReason::FewStars { .. } => AnalysisMetric::Stars,
            AnalysisReason::WideStars { .. } => AnalysisMetric::Fwhm,
            AnalysisReason::Elongated { .. } => AnalysisMetric::Roundness,
            AnalysisReason::WeakSignal { .. } => AnalysisMetric::Signal,
            AnalysisReason::BrightSky { .. } => AnalysisMetric::Background,
        }
    }

    /// How far beyond its threshold the value is, 1 = exactly at it; the reasons of a frame are sorted by it, worst first. A frame
    /// without any star (fraction 0) is infinitely beyond.
    pub fn severity(&self) -> f64 {
        match *self {
            AnalysisReason::FewStars { fraction } => {
                if fraction > 0.0 {
                    FrameAssessment::STARS_FACTOR / fraction
                } else {
                    f64::INFINITY
                }
            }
            AnalysisReason::WideStars { ratio } => ratio / FrameAssessment::FWHM_FACTOR,
            AnalysisReason::Elongated { roundness } => roundness / FrameAssessment::ROUNDNESS_LIMIT,
            AnalysisReason::WeakSignal { fraction } => {
                if fraction > 0.0 {
                    FrameAssessment::SIGNAL_FACTOR / fraction
                } else {
                    f64::INFINITY
                }
            }
            AnalysisReason::BrightSky { ratio } => ratio / FrameAssessment::BACKGROUND_FACTOR,
        }
    }

    /// The reason in plain words: "only 11 % of the stars".
    pub fn text(&self) -> String {
        match *self {
            AnalysisReason::FewStars { fraction } => trf(
                "only %lld %% of the stars",
                &[&Self::percent(
                    fraction,
                    FrameAssessment::STARS_FACTOR,
                    true,
                )],
            ),
            AnalysisReason::WideStars { ratio } => trf(
                "FWHM %lld %% above the median",
                &[&Self::percent(
                    ratio - 1.0,
                    FrameAssessment::FWHM_FACTOR - 1.0,
                    false,
                )],
            ),
            AnalysisReason::Elongated { roundness } => trf(
                "Stars elongated (%@)",
                &[&format!(
                    "{:.2}",
                    Self::hundredths(roundness, FrameAssessment::ROUNDNESS_LIMIT)
                )],
            ),
            AnalysisReason::WeakSignal { fraction } => trf(
                "Signal %lld %% below the median",
                &[&Self::percent(
                    1.0 - fraction,
                    1.0 - FrameAssessment::SIGNAL_FACTOR,
                    false,
                )],
            ),
            AnalysisReason::BrightSky { ratio } => trf(
                "Background %lld %% above the median",
                &[&Self::percent(
                    ratio - 1.0,
                    FrameAssessment::BACKGROUND_FACTOR - 1.0,
                    false,
                )],
            ),
        }
    }

    /// The reason as the frame table reads it.
    pub fn mark(&self) -> TableMark {
        TableMark::new(self.metric().into(), self.text())
    }

    /// A share as a whole percent; a value that is not finite (or absurdly large) reads as 0 instead of trapping. A frame is marked
    /// strictly beyond its limit (`limit`, a share; the limit is a lower bound when `below`), so the text never states the limit
    /// itself: 1.504 times the median FWHM is "51 %" above it, not "50 %", where the limit is 50 %.
    fn percent(share: f64, limit: f64, below: bool) -> i64 {
        if !share.is_finite() {
            return 0;
        }
        let rounded = (share * 100.0).clamp(-1e9, 1e9).round() as i64;
        let limit_percent = (limit * 100.0).round() as i64;
        if below {
            rounded.min(limit_percent - 1)
        } else {
            rounded.max(limit_percent + 1)
        }
    }

    /// The elongation to two decimals, at least one hundredth past the limit for the same reason as `percent`: 1.304 reads "1.31",
    /// not "1.30", where the limit is 1.3.
    fn hundredths(value: f64, limit: f64) -> f64 {
        let rounded = (value * 100.0).round() / 100.0;
        if value > limit {
            rounded.max((limit * 100.0).round() / 100.0 + 0.01)
        } else {
            rounded
        }
    }
}

/// The lights that are compared with each other: the same filter (trimmed, ignoring case) and the same exposure time, over all
/// capture sessions (Swift: `AnalysisGroupKey`).
#[derive(Debug, Clone)]
pub struct AnalysisGroupKey {
    /// The filter, trimmed and lowercased; `None` for lights without one.
    pub filter: Option<String>,
    /// `StackingSession::exposure_label` of the exposure time; `None` for lights without one.
    pub exposure: Option<String>,
    /// The filter as the first light of the group spells it, for the title only; it is no part of the identity.
    filter_name: Option<String>,
}

impl PartialEq for AnalysisGroupKey {
    fn eq(&self, other: &Self) -> bool {
        self.filter == other.filter && self.exposure == other.exposure
    }
}

impl Eq for AnalysisGroupKey {}

impl Hash for AnalysisGroupKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.filter.hash(state);
        self.exposure.hash(state);
    }
}

impl AnalysisGroupKey {
    pub fn new(
        filter: Option<String>,
        exposure: Option<String>,
        filter_name: Option<String>,
    ) -> AnalysisGroupKey {
        AnalysisGroupKey {
            filter,
            exposure,
            filter_name,
        }
    }

    /// "DB · 300 s", or the filter alone for lights without an exposure time.
    pub fn title(&self) -> String {
        let name = self
            .filter_name
            .as_deref()
            .unwrap_or(StackingSession::NO_FILTER_NAME);
        match &self.exposure {
            Some(exposure) => trf(
                "%1$@ · %2$@ s",
                &[&name, &StackingSession::exposure_number_of_label(exposure)],
            ),
            None => name.to_string(),
        }
    }
}

/// How one light compares with the others of its group: the numbers, the reasons it is marked and a score.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameAssessment {
    pub group: AnalysisGroupKey,
    pub metrics: FrameMetrics,
    /// The frame's signal divided by the group's median signal; `None` without a signal or with a median of 0.
    pub signal_ratio: Option<f64>,
    /// Why the frame is marked, the worst first; empty = not marked (also for every frame of a group with fewer than three
    /// measured).
    pub reasons: Vec<AnalysisReason>,
    /// How good the frame is, higher is better, 0 for a frame without stars: more stars and signal raise it, wider and less round
    /// stars and a brighter sky lower it. Only meant to compare the frames of one group.
    pub score: f64,
}

impl FrameAssessment {
    pub(crate) const STARS_FACTOR: f64 = 0.5;
    pub(crate) const FWHM_FACTOR: f64 = 1.5;
    pub(crate) const ROUNDNESS_LIMIT: f64 = 1.3;
    /// A frame is only elongated against its group when it is also this much above the group's median roundness.
    const ROUNDNESS_MEDIAN_FACTOR: f64 = 1.2;
    /// The FWHM ratio below which a frame gains nothing in the score: a small FWHM under haze comes from noise blobs.
    const FWHM_RATIO_FLOOR: f64 = 0.75;
    pub(crate) const SIGNAL_FACTOR: f64 = 0.5;
    pub(crate) const BACKGROUND_FACTOR: f64 = 1.5;
    const MINIMUM_MEASURED: usize = 3;
    const RATIO_CAP: f64 = 2.0;

    pub fn key_of(frame: &SessionFrame) -> AnalysisGroupKey {
        let filter = StackingSession::filter_label(frame.info.metadata.filter.as_deref());
        AnalysisGroupKey::new(
            filter.as_ref().map(|name| name.to_lowercase()),
            StackingSession::exposure_label(frame.info.metadata.exposure_time),
            filter,
        )
    }

    /// Compares every measured light with the median of its group (filter x exposure, over all sessions) and scores it. All measured
    /// lights of the group count for the median, excluded and kept ones too. Lights without metrics get no entry.
    pub fn assess(
        lights: &[SessionFrame],
        metrics: &BTreeMap<PathBuf, FrameMetrics>,
    ) -> BTreeMap<PathBuf, FrameAssessment> {
        let mut groups: HashMap<AnalysisGroupKey, Vec<&SessionFrame>> = HashMap::new();
        for frame in lights {
            groups.entry(Self::key_of(frame)).or_default().push(frame);
        }
        let mut result = BTreeMap::new();
        for members in groups.into_values() {
            let measured: Vec<(&SessionFrame, FrameMetrics)> = members
                .into_iter()
                .filter_map(|frame| Some((frame, Self::finite(metrics.get(&frame.url)?))))
                .collect();
            let Some(first) = measured.first() else {
                continue;
            };
            let key = Self::key_of(first.0);
            let medians = Medians::new(measured.iter().map(|(_, entry)| entry));
            for (frame, entry) in &measured {
                let reasons = if measured.len() >= Self::MINIMUM_MEASURED {
                    Self::reasons_of(entry, &medians)
                } else {
                    Vec::new()
                };
                result.insert(
                    frame.url.clone(),
                    FrameAssessment {
                        group: key.clone(),
                        metrics: *entry,
                        signal_ratio: medians
                            .signal
                            .and_then(|median| entry.signal.map(|signal| signal / median)),
                        reasons,
                        score: Self::score_of(entry, &medians),
                    },
                );
            }
        }
        result
    }

    /// The best light among `candidates` to align the others onto: one that is not marked or that the user keeps, with the highest
    /// score; ties go to the earlier candidate. Only when every assessed candidate is marked the best of them is taken. `None` when
    /// no candidate has an assessment.
    pub fn reference(
        candidates: &[PathBuf],
        assessments: &BTreeMap<PathBuf, FrameAssessment>,
        kept: &BTreeSet<PathBuf>,
    ) -> Option<PathBuf> {
        // (url, preferred, score)
        let mut best: Option<(&PathBuf, bool, f64)> = None;
        for url in candidates {
            let Some(assessment) = assessments.get(url) else {
                continue;
            };
            let preferred = assessment.reasons.is_empty() || kept.contains(url);
            let Some(current) = best else {
                best = Some((url, preferred, assessment.score));
                continue;
            };
            let better = if preferred != current.1 {
                preferred
            } else {
                assessment.score > current.2
            };
            if better {
                best = Some((url, preferred, assessment.score));
            }
        }
        best.map(|(url, _, _)| url.clone())
    }

    // MARK: Medians, reasons and score

    /// The metrics with every value that is not finite taken out (`None`, the background 0), so no NaN reaches a median or the score.
    fn finite(entry: &FrameMetrics) -> FrameMetrics {
        FrameMetrics {
            stars: entry.stars,
            fwhm: entry.fwhm.filter(|value| value.is_finite()),
            background: if entry.background.is_finite() {
                entry.background
            } else {
                0.0
            },
            roundness: entry.roundness.filter(|value| value.is_finite()),
            signal: entry.signal.filter(|value| value.is_finite()),
        }
    }

    fn reasons_of(entry: &FrameMetrics, medians: &Medians) -> Vec<AnalysisReason> {
        let mut found = Vec::new();
        if let Some(median) = medians.stars {
            let fraction = entry.stars as f64 / median;
            if fraction < Self::STARS_FACTOR {
                found.push(AnalysisReason::FewStars { fraction });
            }
        }
        if let (Some(median), Some(fwhm)) = (medians.fwhm, entry.fwhm) {
            let ratio = fwhm / median;
            if ratio > Self::FWHM_FACTOR {
                found.push(AnalysisReason::WideStars { ratio });
            }
        }
        if let Some(roundness) = entry.roundness
            && roundness > Self::ROUNDNESS_LIMIT
        {
            // Against the group too, where it has enough values to have a median: a group that is oval as a whole (optics, tilt)
            // marks nobody.
            let mut against_group = true;
            if let Some(median) = medians.roundness
                && medians.roundness_count >= Self::MINIMUM_MEASURED
            {
                against_group = roundness / median > Self::ROUNDNESS_MEDIAN_FACTOR;
            }
            if against_group {
                found.push(AnalysisReason::Elongated { roundness });
            }
        }
        if let (Some(median), Some(signal)) = (medians.signal, entry.signal) {
            let fraction = signal / median;
            if fraction < Self::SIGNAL_FACTOR {
                found.push(AnalysisReason::WeakSignal { fraction });
            }
        }
        if let Some(median) = medians.background {
            let ratio = entry.background / median;
            if ratio > Self::BACKGROUND_FACTOR {
                found.push(AnalysisReason::BrightSky { ratio });
            }
        }
        // Worst first; equal severities keep the metric order in which they were found (the sort is stable).
        found.sort_by(|left, right| right.severity().total_cmp(&left.severity()));
        found
    }

    /// score = min(stars/medStars, 2) * min(signal/medSignal, 2) / ( max(fwhm/medFWHM, 0.75)^2 * roundness * max(background/medBackground, 1) )
    ///
    /// A term without a median or a value counts as 1; a frame without a roundness takes the group's median roundness (1 if the group
    /// has none). 0 for a frame without stars.
    fn score_of(entry: &FrameMetrics, medians: &Medians) -> f64 {
        let Some(fwhm) = entry.fwhm.filter(|fwhm| *fwhm > 0.0) else {
            return 0.0;
        };
        if entry.stars == 0 {
            return 0.0;
        }
        let stars = medians.stars.map_or(1.0, |median| {
            (entry.stars as f64 / median).min(Self::RATIO_CAP)
        });
        let signal = medians
            .signal
            .and_then(|median| {
                entry
                    .signal
                    .map(|signal| (signal / median).min(Self::RATIO_CAP))
            })
            .unwrap_or(1.0);
        let width = medians
            .fwhm
            .map_or(1.0, |median| (fwhm / median).max(Self::FWHM_RATIO_FLOOR));
        let roundness = entry
            .roundness
            .or(medians.roundness)
            .filter(|value| *value > 0.0)
            .unwrap_or(1.0);
        let sky = medians
            .background
            .map_or(1.0, |median| (entry.background / median).max(1.0));
        stars * signal / (width * width * roundness * sky)
    }
}

/// The medians of a group; `None` where nothing was measured or the median is not above 0 (nothing to compare with).
struct Medians {
    stars: Option<f64>,
    fwhm: Option<f64>,
    /// The median roundness of the frames that have one, however few; the score gives a frame without one this value.
    roundness: Option<f64>,
    /// How many frames have a roundness: marking against the median needs `MINIMUM_MEASURED` of them.
    roundness_count: usize,
    signal: Option<f64>,
    background: Option<f64>,
}

impl Medians {
    fn new<'a>(entries: impl Iterator<Item = &'a FrameMetrics> + Clone) -> Medians {
        fn median(mut values: Vec<f64>) -> Option<f64> {
            if values.is_empty() {
                return None;
            }
            values.sort_by(f64::total_cmp);
            let middle = values.len() / 2;
            let value = if values.len().is_multiple_of(2) {
                (values[middle - 1] + values[middle]) / 2.0
            } else {
                values[middle]
            };
            (value > 0.0).then_some(value)
        }
        Medians {
            stars: median(entries.clone().map(|entry| entry.stars as f64).collect()),
            fwhm: median(entries.clone().filter_map(|entry| entry.fwhm).collect()),
            roundness: median(
                entries
                    .clone()
                    .filter_map(|entry| entry.roundness)
                    .collect(),
            ),
            roundness_count: entries
                .clone()
                .filter(|entry| entry.roundness.is_some())
                .count(),
            signal: median(entries.clone().filter_map(|entry| entry.signal).collect()),
            background: median(entries.map(|entry| entry.background).collect()),
        }
    }
}

// MARK: - The frame project and the frame table

impl FrameProject {
    /// How the lights compare with the others of their filter and exposure time, from their measurements; lights without one have no
    /// entry. Excluded and kept lights are assessed as well, and their measurements count for the medians.
    pub fn assessments(
        &self,
        metrics: &BTreeMap<PathBuf, FrameMetrics>,
    ) -> BTreeMap<PathBuf, FrameAssessment> {
        FrameAssessment::assess(&self.session[FrameGroup::Lights], metrics)
    }

    /// Whether the analysis is complete: the project has lights and every light of the stack (`stacked_session`, so not the excluded
    /// ones) has an outcome, a measurement or a failure.
    pub fn is_analyzed(&self, outcomes: &BTreeSet<PathBuf>) -> bool {
        !self.session[FrameGroup::Lights].is_empty()
            && self.stacked_session()[FrameGroup::Lights]
                .iter()
                .all(|frame| outcomes.contains(&frame.url))
    }
}

impl From<&FrameMetrics> for FrameTableMetrics {
    fn from(metrics: &FrameMetrics) -> FrameTableMetrics {
        FrameTableMetrics {
            stars: metrics.stars,
            fwhm: metrics.fwhm,
            background: metrics.background,
            roundness: metrics.roundness,
        }
    }
}

impl From<&FrameAssessment> for FrameTableAssessment {
    fn from(assessment: &FrameAssessment) -> FrameTableAssessment {
        FrameTableAssessment {
            reasons: assessment
                .reasons
                .iter()
                .map(AnalysisReason::mark)
                .collect(),
            signal_ratio: assessment.signal_ratio,
            score: Some(assessment.score),
            group: Some(assessment.group.title()),
        }
    }
}

impl FrameTableInputs {
    /// The measurements the Analyze step stored for the project's lights, as the frame tables, the Manage Sessions tiles and the frame
    /// report read them (Swift: `FrameTableInputs.stored(project:folder:warnings:)`). Without a store only the fit-check messages are
    /// there. The assessments and the reference follow from the measurements (what `FrameTable` computes itself in Swift).
    pub fn stored(
        project: &FrameProject,
        store: Option<&FrameAnalysisStore>,
        warnings: &[StackingWarning],
    ) -> FrameTableInputs {
        let mut inputs = FrameTableInputs::with_warnings(warnings);
        let Some(store) = store else {
            return inputs;
        };
        let lights: Vec<PathBuf> = project.session[FrameGroup::Lights]
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        let outcomes = store.outcomes(&lights, project.stack_settings.bayer_override);
        let mut metrics = BTreeMap::new();
        for (url, outcome) in outcomes {
            match outcome {
                FrameAnalysisOutcome::Measured(measurement) => {
                    metrics.insert(url, measurement.metrics);
                }
                FrameAnalysisOutcome::Failed(reason) => {
                    inputs.failures.insert(url, reason);
                }
            }
        }
        inputs.with_analysis(project, &metrics)
    }

    /// These inputs with the measurements `metrics` (of the project's lights), the assessments that follow from them over the whole
    /// group, and the frame the stack aligns onto.
    pub fn with_analysis(
        mut self,
        project: &FrameProject,
        metrics: &BTreeMap<PathBuf, FrameMetrics>,
    ) -> FrameTableInputs {
        let assessments = project.assessments(metrics);
        let reference = project.stack_reference(&assessments);
        self.metrics = metrics
            .iter()
            .map(|(url, entry)| (url.clone(), FrameTableMetrics::from(entry)))
            .collect();
        self.assessments = assessments
            .iter()
            .map(|(url, assessment)| (url.clone(), FrameTableAssessment::from(assessment)))
            .collect();
        let role = reference.role();
        self.reference = reference.url.zip(role);
        self
    }
}
