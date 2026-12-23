//! Which masters of the project or the library fit the lights of a project (Swift: `MasterMatching.swift`): the reference the lights
//! give, the match of one master with its reasons, the suggestion per slot, the premade masters a run uses and the project's decision
//! about each slot. Pure functions of headers.

use crate::l10n::{tr, trf};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::ImageMetadata;

use crate::calibration_sets::MasterSlot;
use crate::frame_listing::FrameListing;
use crate::frame_project::FrameProject;
use crate::master_library::{
    MasterEntry, MasterKind, MasterLibrary, MasterLibraryError, camera_in,
};
use crate::project_masters::ProjectMasters;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::time::{CaptureTime, TextStyle, Zone};

// MARK: - Reference

/// What the lights of a project say, the values masters are compared with. Header data only (Swift: `MasterMatchReference`).
///
/// `StackingSession::master_reference` takes: the most common gain and exposure time of the lights, the mean sensor temperature, the
/// size of the first light (what the pipeline measures every frame against), the camera and the filter.
#[derive(Debug, Clone, PartialEq)]
pub struct MasterMatchReference {
    pub camera: Option<String>,
    pub gain: Option<f64>,
    /// The lights' most common ISO; compared in place of the gain when the lights name no gain.
    pub iso: Option<f64>,
    pub exposure_time: Option<f64>,
    /// Sensor temperature in °C.
    pub temperature: Option<f64>,
    pub width: usize,
    pub height: usize,
    pub channel_count: usize,
    pub filter: Option<String>,
    /// The nights of the lights this master would calibrate, sorted (`yyyy-MM-dd`); empty when no light names a date, which leaves the
    /// validity of a master out of the match (SIDEREA-217).
    pub nights: Vec<String>,
    /// The zone a master's own capture night is read in (`StackingSession::time_zone`).
    pub time_zone: Zone,
    /// How the reasons of a match write their dates (Swift: the locale; the Rust core writes English only).
    pub style: TextStyle,
}

impl MasterMatchReference {
    /// A reference of this size that names nothing else: set the fields the lights name (Swift: the memberwise initializer).
    pub fn new(width: usize, height: usize, channel_count: usize) -> MasterMatchReference {
        MasterMatchReference {
            camera: None,
            gain: None,
            iso: None,
            exposure_time: None,
            temperature: None,
            width,
            height,
            channel_count,
            filter: None,
            nights: Vec::new(),
            time_zone: Zone::utc(),
            style: TextStyle::Gb,
        }
    }
}

// MARK: - Results

/// What was compared between a master and the lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MatchCriterion {
    Camera,
    Gain,
    Iso,
    Temperature,
    ExposureTime,
    Size,
    Filter,
    Bias,
    /// The nights the master is valid for against the nights of the lights (SIDEREA-217).
    Validity,
}

impl MatchCriterion {
    /// The Swift case name ("exposureTime"), which the reference cases and logs use.
    pub fn raw_name(self) -> &'static str {
        match self {
            MatchCriterion::Camera => "camera",
            MatchCriterion::Gain => "gain",
            MatchCriterion::Iso => "iso",
            MatchCriterion::Temperature => "temperature",
            MatchCriterion::ExposureTime => "exposureTime",
            MatchCriterion::Size => "size",
            MatchCriterion::Filter => "filter",
            MatchCriterion::Bias => "bias",
            MatchCriterion::Validity => "validity",
        }
    }

    fn label(self) -> String {
        match self {
            MatchCriterion::Camera => tr("Camera"),
            MatchCriterion::Gain => tr("Gain"),
            MatchCriterion::Iso => tr("ISO"),
            MatchCriterion::Temperature => tr("Temperature"),
            MatchCriterion::ExposureTime => tr("Exposure time"),
            MatchCriterion::Size => tr("Size"),
            MatchCriterion::Filter => tr("Filter"),
            MatchCriterion::Bias => tr("Bias"),
            MatchCriterion::Validity => tr("Validity"),
        }
    }
}

/// How one criterion came out (Swift: `MasterMatchReason.MatchOutcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MatchOutcome {
    Fits,
    /// A dark with the bias removed and another exposure time: it fits because the pipeline scales it.
    Scaled,
    /// The master or the lights do not name the value, so nothing was compared.
    NotCompared,
    Differs,
}

impl MatchOutcome {
    /// The Swift case name ("notCompared").
    pub fn raw_name(self) -> &'static str {
        match self {
            MatchOutcome::Fits => "fits",
            MatchOutcome::Scaled => "scaled",
            MatchOutcome::NotCompared => "notCompared",
            MatchOutcome::Differs => "differs",
        }
    }
}

/// One thing that was compared between a master and the lights (Swift: `MasterMatchReason`).
#[derive(Debug, Clone, PartialEq)]
pub struct MasterMatchReason {
    pub criterion: MatchCriterion,
    pub outcome: MatchOutcome,
    /// Ready to show (English).
    pub message: String,
}

/// How well one master fits the lights (Swift: `MasterMatch`).
#[derive(Debug, Clone, PartialEq)]
pub struct MasterMatch {
    pub entry: MasterEntry,
    /// 0 for a perfect fit, larger is further away; only meant for ranking.
    pub distance: f64,
    pub reasons: Vec<MasterMatchReason>,
}

impl MasterMatch {
    pub fn id(&self) -> &str {
        &self.entry.id
    }

    pub fn fits(&self) -> bool {
        self.failures().is_empty()
    }

    /// The criteria that rule the master out.
    pub fn failures(&self) -> Vec<&MasterMatchReason> {
        self.reasons
            .iter()
            .filter(|reason| reason.outcome == MatchOutcome::Differs)
            .collect()
    }
}

/// What the project decided about the masters of one slot (Swift: `MasterChoice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterChoice {
    /// The id of a master in the library or, with the `project:` prefix, in the project.
    Accepted(String),
    /// No master for this slot.
    Declined,
}

/// The masters of one slot — a bias, the dark of an exposure time, the flat of a filter — compared with the lights that need it
/// (Swift: `MasterSuggestion`).
#[derive(Debug, Clone, PartialEq)]
pub struct MasterSuggestion {
    pub slot: MasterSlot,
    /// Masters that fit, best first.
    pub matches: Vec<MasterMatch>,
    /// Masters of this kind that do not fit, nearest first; their `failures` say why.
    pub rejected: Vec<MasterMatch>,
    /// What the project decided; `None` if it has not (or the accepted master left the project or the library).
    pub choice: Option<MasterChoice>,
    /// The accepted master as it fits the lights now, so a changed project can warn.
    pub assigned: Option<MasterMatch>,
}

impl MasterSuggestion {
    pub fn kind(&self) -> MasterKind {
        self.slot.kind
    }

    /// The best fitting master, offered while the project has not decided.
    pub fn proposal(&self) -> Option<&MasterMatch> {
        if self.choice.is_none() {
            self.matches.first()
        } else {
            None
        }
    }
}

// MARK: - Matching

/// Decides which masters of the project or the library fit the lights of a project (Swift: `enum MasterMatcher`). Pure functions of
/// headers: the tolerances for temperature and exposure time are the ones of the fit warnings
/// (`StackingSession::TEMPERATURE_TOLERANCE`, `EXPOSURE_TOLERANCE`), and a master is only a fit if the pipeline would use it
/// correctly.
///
/// - A **dark** has to match in gain, sensor temperature and exposure time. A dark with the bias removed (`BIASSUB`) may differ in
///   exposure time, because the calibration scales it — but that step subtracts the bias separately, so such a dark always needs a
///   bias (`has_bias`). Any other dark is subtracted as it is and cannot be scaled.
/// - A **flat** has to match in filter, gain and size; temperature and exposure time do not matter.
/// - A **bias** has to match in gain and size.
/// - Size means width, height and channel count. The camera (`INSTRUME`) is compared for all three kinds.
///
/// A value that the master or the lights do not name is not compared (like the fit warnings do for the gain): the master still fits,
/// with the reason `NotCompared`, and ranks behind masters whose values are known.
pub struct MasterMatcher;

struct Judgement {
    reasons: Vec<MasterMatchReason>,
    distance: f64,
}

impl Judgement {
    /// `deviation`: 0 is perfect, 1 is the edge of what fits (or an unknown value), more is further away.
    fn add(
        &mut self,
        criterion: MatchCriterion,
        outcome: MatchOutcome,
        deviation: f64,
        message: String,
    ) {
        self.reasons.push(MasterMatchReason {
            criterion,
            outcome,
            message,
        });
        self.distance += deviation;
    }

    fn not_compared(&mut self, criterion: MatchCriterion) {
        self.add(
            criterion,
            MatchOutcome::NotCompared,
            1.0,
            trf(
                "%@ was not compared: the master or the lights do not name it",
                &[&criterion.label()],
            ),
        );
    }
}

/// Swift's `trimmingCharacters(in: .whitespaces)`.
fn trim_blanks(text: &str) -> &str {
    text.trim_matches(|character: char| {
        character.is_whitespace()
            && !matches!(
                character,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            )
    })
}

impl MasterMatcher {
    /// How well one master fits the lights (Swift: `match(_:to:hasBias:)`).
    pub fn match_entry(
        entry: &MasterEntry,
        reference: &MasterMatchReference,
        has_bias: bool,
    ) -> MasterMatch {
        let mut judged = Judgement {
            reasons: Vec::new(),
            distance: 0.0,
        };

        // Camera: only judged when the lights name one — most captures do, but it is not worth a note when they do not.
        if let Some(lights) = &reference.camera {
            if let Some(camera) = &entry.camera {
                if lights.to_lowercase() == camera.to_lowercase() {
                    judged.add(
                        MatchCriterion::Camera,
                        MatchOutcome::Fits,
                        0.0,
                        trf("Same camera: %@", &[&camera]),
                    );
                } else {
                    judged.add(
                        MatchCriterion::Camera,
                        MatchOutcome::Differs,
                        1.0,
                        trf("Taken with %1$@, the lights with %2$@", &[&camera, &lights]),
                    );
                }
            } else {
                judged.not_compared(MatchCriterion::Camera);
            }
        }

        // Gain: compared exactly, like the fit warnings. A camera with no gain but an ISO (a DSLR) is compared by its ISO, when
        // neither side names a gain; a gain is never compared with an ISO.
        if let (Some(lights), Some(gain)) = (reference.gain, entry.gain) {
            if gain == lights {
                judged.add(
                    MatchCriterion::Gain,
                    MatchOutcome::Fits,
                    0.0,
                    trf(
                        "Gain %@, like the lights",
                        &[&StackingSession::gain_text(gain)],
                    ),
                );
            } else {
                judged.add(
                    MatchCriterion::Gain,
                    MatchOutcome::Differs,
                    1.0,
                    trf(
                        "Gain %1$@, the lights were taken at gain %2$@",
                        &[
                            &StackingSession::gain_text(gain),
                            &StackingSession::gain_text(lights),
                        ],
                    ),
                );
            }
        } else if reference.gain.is_none()
            && entry.gain.is_none()
            && let (Some(lights), Some(iso)) = (reference.iso, entry.iso)
        {
            if iso == lights {
                judged.add(
                    MatchCriterion::Iso,
                    MatchOutcome::Fits,
                    0.0,
                    trf(
                        "ISO %@, like the lights",
                        &[&StackingSession::gain_text(iso)],
                    ),
                );
            } else {
                judged.add(
                    MatchCriterion::Iso,
                    MatchOutcome::Differs,
                    1.0,
                    trf(
                        "ISO %1$@, the lights were taken at ISO %2$@",
                        &[
                            &StackingSession::gain_text(iso),
                            &StackingSession::gain_text(lights),
                        ],
                    ),
                );
            }
        } else {
            judged.not_compared(MatchCriterion::Gain);
        }

        if entry.kind == MasterKind::Dark {
            if let (Some(lights), Some(temperature)) = (reference.temperature, entry.temperature) {
                let tolerance = StackingSession::TEMPERATURE_TOLERANCE;
                let numbers = (
                    FrameListing::temperature_number(temperature),
                    FrameListing::temperature_number(lights),
                    FrameListing::temperature_number(tolerance),
                );
                let deviation = (temperature - lights).abs() / tolerance;
                if StackingSession::exceeds_temperature_tolerance(temperature, lights) {
                    judged.add(
                        MatchCriterion::Temperature,
                        MatchOutcome::Differs,
                        deviation,
                        trf(
                            "%1$@ °C, the lights %2$@ °C (more than %3$@ °C apart)",
                            &[&numbers.0, &numbers.1, &numbers.2],
                        ),
                    );
                } else {
                    judged.add(
                        MatchCriterion::Temperature,
                        MatchOutcome::Fits,
                        deviation,
                        trf(
                            "%1$@ °C, the lights %2$@ °C (within %3$@ °C)",
                            &[&numbers.0, &numbers.1, &numbers.2],
                        ),
                    );
                }
            } else {
                judged.not_compared(MatchCriterion::Temperature);
            }

            if let (Some(lights), Some(exposure)) = (reference.exposure_time, entry.exposure_time) {
                let numbers = (
                    StackingSession::exposure_number(exposure),
                    StackingSession::exposure_number(lights),
                );
                let relative = if lights > 0.0 {
                    (exposure - lights).abs() / lights
                } else {
                    (exposure - lights).abs()
                };
                if !StackingSession::exceeds_exposure_tolerance(exposure, lights) {
                    judged.add(
                        MatchCriterion::ExposureTime,
                        MatchOutcome::Fits,
                        relative / StackingSession::EXPOSURE_TOLERANCE,
                        trf("%1$@ s, the lights %2$@ s", &[&numbers.0, &numbers.1]),
                    );
                } else if entry.is_bias_subtracted {
                    // Always behind a dark that needs no scaling: 1 is the edge of the tolerance.
                    judged.add(
                        MatchCriterion::ExposureTime,
                        MatchOutcome::Scaled,
                        1.0 + relative,
                        trf("%1$@ s, the lights %2$@ s. The dark has its bias removed and is scaled.", &[&numbers.0, &numbers.1]),
                    );
                } else {
                    judged.add(
                        MatchCriterion::ExposureTime,
                        MatchOutcome::Differs,
                        1.0 + relative,
                        trf("%1$@ s, the lights %2$@ s. A dark that still holds the bias cannot be scaled.", &[&numbers.0, &numbers.1]),
                    );
                }
            } else {
                judged.not_compared(MatchCriterion::ExposureTime);
            }
        }

        if entry.kind == MasterKind::Flat {
            if let (Some(lights), Some(filter)) = (&reference.filter, &entry.filter) {
                if trim_blanks(filter).to_lowercase() == trim_blanks(lights).to_lowercase() {
                    judged.add(
                        MatchCriterion::Filter,
                        MatchOutcome::Fits,
                        0.0,
                        trf("Filter %@, like the lights", &[&filter]),
                    );
                } else {
                    judged.add(
                        MatchCriterion::Filter,
                        MatchOutcome::Differs,
                        1.0,
                        trf("Filter %1$@, the lights %2$@", &[&filter, &lights]),
                    );
                }
            } else {
                judged.not_compared(MatchCriterion::Filter);
            }
        }

        let size = StackingSession::size_label_of(entry.width, entry.height, entry.channel_count);
        let light_size = StackingSession::size_label_of(
            reference.width,
            reference.height,
            reference.channel_count,
        );
        if (entry.width, entry.height, entry.channel_count)
            == (reference.width, reference.height, reference.channel_count)
        {
            judged.add(
                MatchCriterion::Size,
                MatchOutcome::Fits,
                0.0,
                trf("%@, like the lights", &[&size]),
            );
        } else {
            judged.add(
                MatchCriterion::Size,
                MatchOutcome::Differs,
                1.0,
                trf("%1$@, the lights are %2$@", &[&size, &light_size]),
            );
        }

        // The calibration subtracts the bias of such a dark separately, so without one the lights keep their bias.
        if entry.kind == MasterKind::Dark && entry.is_bias_subtracted {
            if has_bias {
                judged.add(
                    MatchCriterion::Bias,
                    MatchOutcome::Fits,
                    0.0,
                    tr("The dark has its bias removed; the bias is subtracted separately"),
                );
            } else {
                judged.add(
                    MatchCriterion::Bias,
                    MatchOutcome::Differs,
                    1.0,
                    tr("The dark has its bias removed and needs bias frames in the project or an assigned master bias"),
                );
            }
        }

        // Validity: only judged for a master with a limit and lights that name a night. A night outside it rules the master out, so a
        // suggestion never offers it, and the reason says which nights it misses.
        let validity = entry.effective_validity(&reference.time_zone);
        if !validity.is_unlimited() && !reference.nights.is_empty() {
            let outside: Vec<&String> = reference
                .nights
                .iter()
                .filter(|night| !validity.contains_night(night))
                .collect();
            if outside.is_empty() {
                judged.add(
                    MatchCriterion::Validity,
                    MatchOutcome::Fits,
                    0.0,
                    validity.summary(reference.style),
                );
            } else {
                let shown = outside
                    .iter()
                    .take(3)
                    .map(|night| {
                        CaptureTime::display_date_of_night_styled(night, reference.style)
                            .unwrap_or_else(|| (*night).clone())
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = if outside.len() > 3 { ", …" } else { "" };
                judged.add(
                    MatchCriterion::Validity,
                    MatchOutcome::Differs,
                    1.0,
                    format!(
                        "{}, the lights are from the night of {shown}{more}",
                        validity.summary(reference.style)
                    ),
                );
            }
        }

        MasterMatch {
            entry: entry.clone(),
            distance: judged.distance,
            reasons: judged.reasons,
        }
    }

    /// The masters of one slot's kind sorted into those that fit (best first: nearest to the lights, then newest) and those that do
    /// not (fewest failing criteria first, then the same order). `reference` is what the lights of the slot say
    /// (`StackingSession::master_reference_for`). `choice` is what the project decided; an accepted master that is no longer among
    /// `masters` counts as no decision.
    pub fn suggestion(
        slot: &MasterSlot,
        masters: &[MasterEntry],
        reference: &MasterMatchReference,
        has_bias: bool,
        choice: Option<&MasterChoice>,
    ) -> MasterSuggestion {
        let candidates: Vec<MasterMatch> = masters
            .iter()
            .filter(|entry| entry.kind == slot.kind)
            .map(|entry| Self::match_entry(entry, reference, has_bias))
            .collect();
        // (distance, newer first, id): the Swift tuple comparison `(l.distance, r.createdAt, l.id) < (r.distance, l.createdAt, r.id)`.
        let ranking = |left: &MasterMatch, right: &MasterMatch| -> Ordering {
            left.distance
                .partial_cmp(&right.distance)
                .unwrap_or(Ordering::Equal)
                .then_with(|| right.entry.created_at.cmp(&left.entry.created_at))
                .then_with(|| left.entry.id.as_bytes().cmp(right.entry.id.as_bytes()))
        };
        let mut assigned = None;
        let mut resolved = choice.cloned();
        if let Some(MasterChoice::Accepted(id)) = choice {
            assigned = candidates
                .iter()
                .find(|found| found.entry.id == *id)
                .cloned();
            if assigned.is_none() {
                resolved = None;
            }
        }
        let mut matches: Vec<MasterMatch> = candidates
            .iter()
            .filter(|found| found.fits())
            .cloned()
            .collect();
        matches.sort_by(&ranking);
        let mut rejected: Vec<MasterMatch> = candidates
            .iter()
            .filter(|found| !found.fits())
            .cloned()
            .collect();
        rejected.sort_by(|left, right| {
            left.failures()
                .len()
                .cmp(&right.failures().len())
                .then_with(|| ranking(left, right))
        });
        MasterSuggestion {
            slot: slot.clone(),
            matches,
            rejected,
            choice: resolved,
            assigned,
        }
    }
}

// MARK: - Reference from a session

/// The value that occurs most often; the smallest of equally common ones (Swift: `mostCommon` for text).
fn most_common_text(values: Vec<String>) -> Option<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_insert(0) += 1;
    }
    // BTreeMap iterates in ascending order, so the first of the highest count is the smallest.
    counts
        .into_iter()
        .fold(None::<(String, usize)>, |best, candidate| match best {
            Some(best) if best.1 >= candidate.1 => Some(best),
            _ => Some(candidate),
        })
        .map(|(value, _)| value)
}

/// The ISO of a frame that names no gain (Swift: `GainBasis.iso.value(of:)`).
fn iso_of(metadata: &ImageMetadata) -> Option<f64> {
    if metadata.gain.is_none() {
        metadata.iso
    } else {
        None
    }
}

impl StackingSession {
    /// The reference for matching masters, from the lights; `None` without lights. The filter is the lights' most common one, or if
    /// the lights name none, the flats' most common — so flats of the filter that was used are found even when the capture program did
    /// not write `FILTER` into the lights.
    pub fn master_reference(&self) -> Option<MasterMatchReference> {
        self.master_reference_of(
            self[FrameGroup::Lights].to_vec(),
            self[FrameGroup::Flats].to_vec(),
        )
    }

    fn master_reference_of(
        &self,
        lights: Vec<SessionFrame>,
        flats: Vec<SessionFrame>,
    ) -> Option<MasterMatchReference> {
        let first = lights.first()?;
        let metadata = |frame: &SessionFrame| -> ImageMetadata { frame.info.metadata.clone() };
        let temperatures: Vec<f64> = lights
            .iter()
            .filter_map(|frame| frame.info.metadata.sensor_temperature)
            .collect();
        let numbers = |pick: fn(&ImageMetadata) -> Option<f64>| -> Option<f64> {
            StackingSession::most_common(
                &lights
                    .iter()
                    .filter_map(|frame| pick(&frame.info.metadata))
                    .collect::<Vec<_>>(),
            )
        };
        let _ = metadata;
        Some(MasterMatchReference {
            camera: most_common_text(
                lights
                    .iter()
                    .filter_map(|frame| camera_in(&frame.info.metadata))
                    .collect(),
            ),
            gain: numbers(|metadata| metadata.gain),
            iso: numbers(iso_of),
            exposure_time: numbers(|metadata| metadata.exposure_time),
            temperature: (!temperatures.is_empty())
                .then(|| temperatures.iter().sum::<f64>() / temperatures.len() as f64),
            width: first.info.width,
            height: first.info.height,
            channel_count: first.info.channel_count,
            filter: most_common_text(
                lights
                    .iter()
                    .filter_map(|frame| frame.info.metadata.filter.clone())
                    .collect(),
            )
            .or_else(|| {
                most_common_text(
                    flats
                        .iter()
                        .filter_map(|frame| frame.info.metadata.filter.clone())
                        .collect(),
                )
            }),
            nights: self.nights_of(&lights),
            time_zone: self.time_zone.clone(),
            style: TextStyle::current(),
        })
    }

    /// The nights the frames were taken in, sorted and without repeats; frames without a readable DATE-OBS add none. Read like the
    /// nights of the project's frames: in the project's zone, camera RAW in UTC.
    fn nights_of(&self, frames: &[SessionFrame]) -> Vec<String> {
        let mut nights: BTreeSet<String> = BTreeSet::new();
        for frame in frames {
            let Some(moment) = frame
                .info
                .metadata
                .date_obs
                .as_deref()
                .and_then(CaptureTime::parse)
            else {
                continue;
            };
            let zone = if StackingSession::uses_camera_clock(&frame.url) {
                Zone::utc()
            } else {
                self.time_zone.clone()
            };
            nights.insert(CaptureTime::night_of(moment, &zone));
        }
        nights.into_iter().collect()
    }

    /// What the lights that need this master say: `master_reference`, with the exposure time of the slot's dark or the filter of its
    /// flat in place of the most common one. A slot without label keeps the most common value. The master of a session is compared
    /// with the lights and flats of that session.
    pub fn master_reference_for(&self, slot: &MasterSlot) -> Option<MasterMatchReference> {
        let mut lights = self.frames_in(FrameGroup::Lights, slot.session.as_deref());
        let mut flats = self.frames_in(FrameGroup::Flats, slot.session.as_deref());
        if lights.is_empty() {
            lights = self[FrameGroup::Lights].to_vec();
        }
        if flats.is_empty() {
            flats = self[FrameGroup::Flats].to_vec();
        }
        let mut reference = self.master_reference_of(lights.clone(), flats)?;
        let Some(label) = &slot.label else {
            return Some(reference);
        };
        match slot.kind {
            MasterKind::Bias => {}
            MasterKind::Dark => {
                // The label has three significant digits (1/80 s is "0.0125", 1/79 s "0.0127"), so the time comes from the lights it
                // names: those within the tolerance of the label's time, the rule that builds the sets.
                let group: Vec<SessionFrame> = lights
                    .into_iter()
                    .filter(|light| {
                        match (light.info.metadata.exposure_time, label.parse::<f64>().ok()) {
                            (Some(time), Some(labelled)) => {
                                !StackingSession::exceeds_exposure_tolerance(labelled, time)
                            }
                            _ => {
                                StackingSession::exposure_label(light.info.metadata.exposure_time)
                                    .as_deref()
                                    == Some(label.as_str())
                            }
                        }
                    })
                    .collect();
                let times: Vec<f64> = group
                    .iter()
                    .filter_map(|light| light.info.metadata.exposure_time)
                    .collect();
                reference.exposure_time = StackingSession::most_common(&times)
                    .or_else(|| label.parse::<f64>().ok())
                    .or(reference.exposure_time);
                // The temperature of the lights this dark calibrates, like the fit check of the project's own darks (not all lights).
                if let Some(mean) = StackingSession::mean_sensor_temperature(&group) {
                    reference.temperature = Some(mean);
                }
            }
            MasterKind::Flat => reference.filter = Some(label.clone()),
        }
        Some(reference)
    }
}

// MARK: - Premade masters

/// Finished masters the pipeline uses instead of building them from the project's frames (Swift: `PremadeMasters`, see
/// `StackingSettings.premadeMasters`). Files in the project's `masters` folder or the master library, FITS with `MASTER = T`. A master
/// belongs to a slot: the dark of one exposure time, the flat of one filter, in one session or in all. One without a session serves
/// every session of its set that has no master of its own; one without a label — as `of_kinds` makes them — serves every set of its
/// kind that has none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PremadeMasters {
    pub files: BTreeMap<MasterSlot, PathBuf>,
}

impl PremadeMasters {
    pub fn new(files: BTreeMap<MasterSlot, PathBuf>) -> PremadeMasters {
        PremadeMasters { files }
    }

    /// One file per kind, serving every set of its kind (Swift: `init(bias:dark:flat:)`).
    pub fn of_kinds(
        bias: Option<PathBuf>,
        dark: Option<PathBuf>,
        flat: Option<PathBuf>,
    ) -> PremadeMasters {
        let mut files = BTreeMap::new();
        for (kind, file) in [
            (MasterKind::Bias, bias),
            (MasterKind::Dark, dark),
            (MasterKind::Flat, flat),
        ] {
            if let Some(file) = file {
                files.insert(MasterSlot::new(kind, None, None), file);
            }
        }
        PremadeMasters { files }
    }

    /// The master for this slot: its own, else the one of its set that serves every session, else the one of its kind without label.
    /// That last stand-in is for the sets that have none of their own; where lights without a filter (or without an exposure time)
    /// have an unlabeled slot themselves, a master without label is theirs alone — pass `unlabeled_serves_kind: false` there, so it
    /// does not calibrate the lights of a filter as well.
    pub fn file_for(&self, slot: &MasterSlot, unlabeled_serves_kind: bool) -> Option<&PathBuf> {
        self.files
            .get(slot)
            .or_else(|| self.files.get(&slot.without_session()))
            .or_else(|| {
                if unlabeled_serves_kind {
                    self.files.get(&MasterSlot::new(slot.kind, None, None))
                } else {
                    None
                }
            })
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

// MARK: - The project's decision

impl FrameProject {
    /// The masters the lights need, in the order the windows list them: the bias, a dark for every exposure time of the lights, a
    /// flat for every filter of the lights, each per session where the sessions have masters of their own
    /// (`StackingSession::master_slots`). Without lights (a masters-only run) the three kinds, unlabeled. Only frames that are stacked
    /// count (`stacked_session`).
    pub fn master_slots(&self) -> Vec<MasterSlot> {
        self.stacked_session().master_slots()
    }

    /// The slots of `master_slots` the project has chosen a master for, which a run does not build from the frames (a decision from
    /// before masters were told apart per set counts as `master_choice` says). The file behind a choice is only looked up when a run
    /// starts (`premade_masters`), so a master that has since left the library still counts here.
    pub fn accepted_master_slots(&self) -> BTreeSet<MasterSlot> {
        self.master_slots()
            .into_iter()
            .filter(|slot| matches!(self.master_choice(slot), Some(MasterChoice::Accepted(_))))
            .collect()
    }

    /// What the project decided about the master of this slot. A decision made before masters were told apart per filter and exposure
    /// time (a slot without label) counts for the one set of its kind, as long as the lights need no more than one; one made before
    /// sessions (a slot without session) counts for every session of its set.
    pub fn master_choice(&self, slot: &MasterSlot) -> Option<MasterChoice> {
        if let Some(choice) = self.master_choices.get(slot) {
            return Some(choice.clone());
        }
        let slots = self.master_slots();
        let set_wide = slot.without_session();
        if slot.session.is_some()
            && !slots.contains(&set_wide)
            && let Some(choice) = self.master_choices.get(&set_wide)
        {
            return Some(choice.clone());
        }
        let kind_wide = MasterSlot::new(slot.kind, None, None);
        if set_wide == kind_wide {
            return None;
        }
        let legacy = self.master_choices.get(&kind_wide)?;
        let sets: BTreeSet<MasterSlot> = slots
            .iter()
            .filter(|other| other.kind == slot.kind)
            .map(MasterSlot::without_session)
            .collect();
        (sets == BTreeSet::from([set_wide])).then(|| legacy.clone())
    }

    /// For every slot of `master_slots`: which project or library masters fit the lights that need it, and what the project decided.
    /// Empty without lights. A bias counts for a dark with the bias removed when the project has bias frames or has *accepted* a
    /// master bias — a merely proposed one does not, so the dark waits for that decision. Only frames that are stacked count
    /// (`stacked_session`), so excluded lights and bias frames change neither.
    pub fn master_suggestions(&self, masters: &[MasterEntry]) -> Vec<MasterSuggestion> {
        let session = self.stacked_session();
        if session[FrameGroup::Lights].is_empty() {
            return Vec::new();
        }
        let mut has_bias = !session[FrameGroup::Bias].is_empty();
        if let Some(MasterChoice::Accepted(id)) =
            self.master_choice(&MasterSlot::new(MasterKind::Bias, None, None))
            && masters
                .iter()
                .any(|entry| entry.id == id && entry.kind == MasterKind::Bias)
        {
            has_bias = true;
        }
        session
            .master_slots()
            .into_iter()
            .filter_map(|slot| {
                let reference = session.master_reference_for(&slot)?;
                let choice = self.master_choice(&slot);
                Some(MasterMatcher::suggestion(
                    &slot,
                    masters,
                    &reference,
                    has_bias,
                    choice.as_ref(),
                ))
            })
            .collect()
    }

    /// Assigns the master to the slot, replacing an earlier choice for it.
    pub fn accept(&mut self, master: &MasterEntry, slot: &MasterSlot) {
        self.set_choice(Some(MasterChoice::Accepted(master.id.clone())), slot);
    }

    /// Remembers that the project wants no master for this slot from the project or the library (it builds from its own frames).
    pub fn decline_master(&mut self, slot: &MasterSlot) {
        self.set_choice(Some(MasterChoice::Declined), slot);
    }

    /// Back to undecided: the best fitting master is proposed again.
    pub fn reset_master_choice(&mut self, slot: &MasterSlot) {
        self.set_choice(None, slot);
    }

    /// Makes every slot that uses `old` use `new` instead, e.g. because the master moved from the project into the library
    /// (SIDEREA-224).
    pub fn replace_master_choices(&mut self, old: &MasterEntry, new: &MasterEntry) {
        let accepted = MasterChoice::Accepted(old.id.clone());
        let slots: Vec<MasterSlot> = self
            .master_choices
            .iter()
            .filter(|(slot, choice)| slot.kind == old.kind && **choice == accepted)
            .map(|(slot, _)| slot.clone())
            .collect();
        for slot in slots {
            self.master_choices
                .insert(slot, MasterChoice::Accepted(new.id.clone()));
        }
    }

    /// Takes the master out of every slot that uses it, e.g. because it is deleted (Swift: `resetMasterChoices(using:)`).
    pub fn reset_master_choices_using(&mut self, master: &MasterEntry) {
        let accepted = MasterChoice::Accepted(master.id.clone());
        self.master_choices
            .retain(|slot, choice| !(slot.kind == master.kind && *choice == accepted));
    }

    pub(crate) fn set_choice(&mut self, choice: Option<MasterChoice>, slot: &MasterSlot) {
        // A decision of the old kind-wide or set-wide sort is replaced by the ones per slot: the slots it served keep it, so changing
        // one slot never changes another.
        let slots = self.master_slots();
        for other in &slots {
            if other.kind == slot.kind && other != slot && !self.master_choices.contains_key(other)
            {
                match self.master_choice(other) {
                    Some(inherited) => {
                        self.master_choices.insert(other.clone(), inherited);
                    }
                    None => {
                        self.master_choices.remove(other);
                    }
                }
            }
        }
        for legacy in [
            slot.without_session(),
            MasterSlot::new(slot.kind, None, None),
        ] {
            if legacy != *slot && !slots.contains(&legacy) {
                self.master_choices.remove(&legacy);
            }
        }
        match choice {
            Some(choice) => {
                self.master_choices.insert(slot.clone(), choice);
            }
            None => {
                self.master_choices.remove(slot);
            }
        }
    }

    /// The files of the accepted masters, for `StackingSettings.premadeMasters`: a master of the project's `masters` folder (an id
    /// with the `project:` prefix) or of the library. A slot that is declined, undecided or whose master is gone has none.
    pub fn premade_masters(
        &self,
        library: &MasterLibrary,
        project_masters: Option<&ProjectMasters>,
    ) -> Result<PremadeMasters, MasterLibraryError> {
        let masters = MasterFiles::new(library, project_masters)?;
        let mut files = BTreeMap::new();
        for slot in self.master_slots() {
            if let Some(MasterChoice::Accepted(id)) = self.master_choice(&slot)
                && let Some(url) = masters.url(slot.kind, &id)
            {
                files.insert(slot, url);
            }
        }
        Ok(PremadeMasters { files })
    }
}

/// Where the masters of the project's folder and of the library are, looked up by the id a choice carries (`project:` prefix for the
/// project's own). Read once, so looking up many ids reads the folders once (Swift: `MasterFiles`).
pub struct MasterFiles<'a> {
    library: &'a MasterLibrary,
    project_masters: Option<&'a ProjectMasters>,
    library_masters: Vec<MasterEntry>,
    project_entries: Vec<MasterEntry>,
}

impl<'a> MasterFiles<'a> {
    pub fn new(
        library: &'a MasterLibrary,
        project_masters: Option<&'a ProjectMasters>,
    ) -> Result<MasterFiles<'a>, MasterLibraryError> {
        Ok(MasterFiles {
            library,
            project_masters,
            library_masters: library.masters()?,
            project_entries: project_masters
                .map(ProjectMasters::masters)
                .unwrap_or_default(),
        })
    }

    /// The file of the master with this id and kind; `None` when it is in neither place any more.
    pub fn url(&self, kind: MasterKind, id: &str) -> Option<PathBuf> {
        if let Some(master) = self
            .project_entries
            .iter()
            .find(|entry| entry.id == id && entry.kind == kind)
        {
            return self.project_masters.map(|folder| folder.url_for(master));
        }
        let master = self
            .library_masters
            .iter()
            .find(|entry| entry.id == id && entry.kind == kind)?;
        Some(self.library.url_for(master))
    }
}
