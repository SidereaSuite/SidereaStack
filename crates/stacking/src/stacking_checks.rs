//! The checks that tell the user, from the headers alone, what is wrong with the collected frames before a run (Swift:
//! `StackingChecks.swift`). `StackingWarning` is published first; the checks themselves follow in this file.

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::{BayerPattern, ImageMetadata};

use crate::calibration_matrix::built_master_slots;
use crate::calibration_sets::{FrameSet, FrameSets};
use crate::frame_listing::FrameListing;
use crate::frame_project::FrameProject;
use crate::master_library::MasterKind;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};

/// Something about the collected frames the user should know before starting. Computed from headers alone.
#[derive(Debug, Clone, PartialEq)]
pub struct StackingWarning {
    pub severity: WarningSeverity,
    pub message: String,
    /// The frames the warning is about, so the file list can mark them. Empty when it concerns the whole project.
    pub frames: Vec<PathBuf>,
    /// The kind of master the warning is about, for the checks that concern the calibration of the lights (a dark that does not
    /// fit, lights without a flat, a flat of the wrong Bayer pattern); `None` for the others. The calibration matrix shows these
    /// next to its cells (`CalibrationMatrix.Check`).
    pub calibration: Option<MasterKind>,
    /// For a `calibration` warning about frames that serve several groups of lights: the lights it is about. They are not
    /// `frames`, which mark rows of the frame table; the matrix uses them to tell the cells of one dark apart.
    pub lights: Vec<PathBuf>,
}

/// Swift: `StackingWarning.Severity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningSeverity {
    /// The result will probably suffer.
    Warning,
    /// Worth knowing, nothing is wrong.
    Info,
}

impl WarningSeverity {
    /// The name the reference view and the UI state use ("warning", "info").
    pub fn raw_value(self) -> &'static str {
        match self {
            WarningSeverity::Warning => "warning",
            WarningSeverity::Info => "info",
        }
    }
}

impl StackingWarning {
    /// A warning that concerns the whole project (Swift: `init(severity:message:)` with the defaults).
    pub fn new(severity: WarningSeverity, message: impl Into<String>) -> StackingWarning {
        StackingWarning {
            severity,
            message: message.into(),
            frames: Vec::new(),
            calibration: None,
            lights: Vec::new(),
        }
    }

    /// Names the frames the warning is about.
    pub fn with_frames(mut self, frames: Vec<PathBuf>) -> StackingWarning {
        self.frames = frames;
        self
    }

    /// Names the kind of master the warning is about.
    pub fn with_calibration(mut self, calibration: MasterKind) -> StackingWarning {
        self.calibration = Some(calibration);
        self
    }

    /// Names the lights a calibration warning is about.
    pub fn with_lights(mut self, lights: Vec<PathBuf>) -> StackingWarning {
        self.lights = lights;
        self
    }

    /// The messages of the `Warning` checks by the frame they name, several joined by a line break, so a frame list can mark its
    /// rows. `Info` lines and checks about the whole project name no frame and are left out.
    pub fn messages_by_frame(warnings: &[StackingWarning]) -> BTreeMap<PathBuf, String> {
        let mut result: BTreeMap<PathBuf, Vec<&str>> = BTreeMap::new();
        for warning in warnings
            .iter()
            .filter(|warning| warning.severity == WarningSeverity::Warning)
        {
            for frame in &warning.frames {
                result
                    .entry(frame.clone())
                    .or_default()
                    .push(&warning.message);
            }
        }
        result
            .into_iter()
            .map(|(frame, messages)| (frame, messages.join("\n")))
            .collect()
    }
}

// MARK: - Tolerances and helpers (published early: the calibration sets read them)

impl StackingSession {
    /// Largest temperature difference between darks and lights that is not worth a warning, in °C.
    pub const TEMPERATURE_TOLERANCE: f64 = 2.0;
    /// Largest difference between a dark's and the lights' exposure time that is not worth a warning, relative to the lights.
    pub const EXPOSURE_TOLERANCE: f64 = 0.01;

    /// Room for floating-point rounding when a difference is compared with a tolerance: header values such as 121.2 and 120
    /// differ by 1.2000000000000028, which must still count as exactly 1 %.
    const COMPARISON_SLACK: f64 = 1e-9;

    /// Whether two exposure times differ by more than `EXPOSURE_TOLERANCE` of the lights' time. Masters are matched with the same
    /// limit (see `MasterMatcher`). A difference exactly on the limit is within it. (Swift: `exceedsExposureTolerance`.)
    pub fn exceeds_exposure_tolerance(exposure: f64, light_exposure: f64) -> bool {
        (exposure - light_exposure).abs()
            > Self::EXPOSURE_TOLERANCE * light_exposure + Self::COMPARISON_SLACK
    }

    /// Whether two sensor temperatures are more than `TEMPERATURE_TOLERANCE` °C apart. Exactly on the limit is within it.
    pub fn exceeds_temperature_tolerance(temperature: f64, light_temperature: f64) -> bool {
        (temperature - light_temperature).abs()
            > Self::TEMPERATURE_TOLERANCE + Self::COMPARISON_SLACK
    }

    /// The mean sensor temperature of the frames that name one; `None` when none does. The dark check and the temperature tile of
    /// Manage Sessions (SIDEREA-109) compare the same numbers.
    pub fn mean_sensor_temperature(frames: &[SessionFrame]) -> Option<f64> {
        let values: Vec<f64> = frames
            .iter()
            .filter_map(|frame| frame.info.metadata.sensor_temperature)
            .collect();
        (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
    }

    /// Same pixel size and channel count.
    pub fn matches(frame: &SessionFrame, reference: &SessionFrame) -> bool {
        frame.info.width == reference.info.width
            && frame.info.height == reference.info.height
            && frame.info.channel_count == reference.info.channel_count
    }

    /// Size and channels, e.g. "4×4, RGB": a frame can match in size and still differ in channels.
    pub fn size_label(frame: &SessionFrame) -> String {
        Self::size_label_of(
            frame.info.width,
            frame.info.height,
            frame.info.channel_count,
        )
    }

    pub fn size_label_of(width: usize, height: usize, channel_count: usize) -> String {
        let channels = if channel_count == 1 { "Mono" } else { "RGB" };
        format!("{width}×{height}, {channels}")
    }

    /// The value that occurs most often; the smallest of equally common ones. (Swift: `mostCommon`.)
    pub fn most_common(values: &[f64]) -> Option<f64> {
        let mut counts: Vec<(f64, usize)> = Vec::new();
        for value in values {
            match counts.iter_mut().find(|(known, _)| known == value) {
                Some((_, count)) => *count += 1,
                None => counts.push((*value, 1)),
            }
        }
        counts
            .into_iter()
            .reduce(|best, candidate| {
                // More frequent wins; on a tie the smaller value.
                if candidate.1 > best.1 || (candidate.1 == best.1 && candidate.0 < best.0) {
                    candidate
                } else {
                    best
                }
            })
            .map(|(value, _)| value)
    }

    /// Up to one decimal, no trailing zero ("120", "0.5"): the digits of a number on the screen. A key, not a text for the screen.
    pub fn format(value: f64) -> String {
        // A header can hold anything that parses as a number; NaN, infinity and values beyond Int have no text here.
        if !value.is_finite() || value.abs() >= 1e15 {
            return "—".to_string();
        }
        let rounded = (value * 10.0).round() / 10.0;
        if rounded == rounded.round() {
            format!("{}", rounded as i64)
        } else {
            format!("{rounded}")
        }
    }
}

impl StackingSession {
    /// Whether a run only builds masters (`StackingPipeline.buildMasters`): no lights, but bias, darks or flats.
    pub fn builds_masters_only(&self) -> bool {
        self[FrameGroup::Lights].is_empty() && self.masters_reference_group().is_some()
    }

    /// Without lights, the group the other calibration frames are compared with: the bias, because it is subtracted from darks and
    /// flats, else the flats, else the darks.
    pub fn masters_reference_group(&self) -> Option<FrameGroup> {
        [FrameGroup::Bias, FrameGroup::Flats, FrameGroup::Darks]
            .into_iter()
            .find(|group| !self[*group].is_empty())
    }

    /// Without lights, the frame every calibration frame has to match in size: the first of `masters_reference_group`.
    pub fn masters_reference(&self) -> Option<&SessionFrame> {
        self.masters_reference_group()
            .and_then(|group| self[group].first())
    }
}

// MARK: - The checks

/// What the gain check compares frames by: the camera's gain setting, or the ISO of a camera that names no gain. A gain and an ISO
/// are different kinds of number, so frames are only compared by the basis of the reference, and a frame with a gain is never
/// judged by its ISO (Swift: `GainBasis`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GainBasis {
    Gain,
    Iso,
}

impl GainBasis {
    /// The value `metadata` has on this basis; `None` if it names none.
    fn value(self, metadata: &ImageMetadata) -> Option<f64> {
        match self {
            GainBasis::Gain => metadata.gain,
            GainBasis::Iso => {
                if metadata.gain.is_none() {
                    metadata.iso
                } else {
                    None
                }
            }
        }
    }

    /// The basis and the most common value of `frames`: their gain, else their ISO; `None` if they name neither.
    fn reference(frames: &[SessionFrame]) -> Option<(GainBasis, f64)> {
        [GainBasis::Gain, GainBasis::Iso]
            .into_iter()
            .find_map(|basis| {
                let values: Vec<f64> = frames
                    .iter()
                    .filter_map(|frame| basis.value(&frame.info.metadata))
                    .collect();
                StackingSession::most_common(&values).map(|value| (basis, value))
            })
    }

    /// The warning about frames of a group that differ from the lights.
    fn message(self, group: &str, count: usize, value: f64, light_value: f64) -> String {
        let kind = match self {
            GainBasis::Gain => "gain",
            GainBasis::Iso => "ISO",
        };
        format!(
            "{group} ({count}) were taken at {kind} {}, the lights at {kind} {}",
            StackingSession::gain_text(value),
            StackingSession::gain_text(light_value)
        )
    }

    /// The warning about frames of a group that differ from the reference group, in a run without lights.
    fn message_against(
        self,
        group: &str,
        count: usize,
        value: f64,
        reference: &str,
        reference_value: f64,
    ) -> String {
        let kind = match self {
            GainBasis::Gain => "gain",
            GainBasis::Iso => "ISO",
        };
        format!(
            "{group} ({count}) were taken at {kind} {}, the {reference} at {kind} {}",
            StackingSession::gain_text(value),
            StackingSession::gain_text(reference_value)
        )
    }
}

/// The distinct values, ascending.
fn sorted_distinct(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup();
    values
}

fn urls(frames: &[SessionFrame]) -> Vec<PathBuf> {
    frames.iter().map(|frame| frame.url.clone()).collect()
}

/// Whether a dark has the bias removed (`BIASSUB`), so it can be scaled to another exposure time (Swift:
/// `MasterFrameStep.isBiasSubtracted`).
fn is_bias_subtracted(metadata: &ImageMetadata) -> bool {
    metadata
        .header_cards
        .get("BIASSUB")
        .is_some_and(|value| value == "T")
}

impl StackingSession {
    /// The checks without a Bayer pattern chosen in the settings (Swift: `warnings`).
    pub fn warnings(&self) -> Vec<StackingWarning> {
        self.warnings_with(None, true)
    }

    /// Whether the calibration frames fit the lights, from the headers alone, in the order the checks should be shown.
    /// `bayer_override` is the pattern the user chose in the settings. `keeps_built_masters` says whether the run saves or adds the
    /// masters it builds; without lights a run that does neither keeps nothing, which is worth a warning (Swift:
    /// `warnings(bayerOverride:keepsBuiltMasters:)`).
    pub fn warnings_with(
        &self,
        bayer_override: Option<BayerPattern>,
        keeps_built_masters: bool,
    ) -> Vec<StackingWarning> {
        let lights = &self[FrameGroup::Lights];
        // Unsorted frames take no part in a stack; say so, whatever else is wrong.
        let unsorted = &self[FrameGroup::Unsorted];
        let unsorted_note: Vec<StackingWarning> = if unsorted.is_empty() {
            Vec::new()
        } else {
            vec![
                StackingWarning::new(
                    WarningSeverity::Info,
                    trf(
                        "Unsorted (%lld) are not stacked. Move them to a group first.",
                        &[&unsorted.len()],
                    ),
                )
                .with_frames(urls(unsorted)),
            ]
        };
        let Some(first_light) = lights.first() else {
            let (Some(group), Some(reference)) =
                (self.masters_reference_group(), self.masters_reference())
            else {
                let mut result = vec![StackingWarning::new(
                    WarningSeverity::Warning,
                    tr("There are no light frames to stack"),
                )];
                result.extend(unsorted_note);
                return result;
            };
            let mut result = self.masters_only_warnings(group, reference, keeps_built_masters);
            result.extend(unsorted_note);
            return result;
        };
        let mono_without_pattern: Vec<SessionFrame> = lights
            .iter()
            .filter(|frame| {
                frame.info.channel_count == 1 && frame.info.metadata.bayer_pattern.is_none()
            })
            .cloned()
            .collect();
        let missing_pattern: Vec<StackingWarning> = if bayer_override.is_none()
            && !mono_without_pattern.is_empty()
        {
            vec![
                    StackingWarning::new(
                        WarningSeverity::Info,
                        trf("Lights (%lld) name no Bayer pattern and none is chosen, so the result stays mono", &[&mono_without_pattern.len()]),
                    )
                    .with_frames(urls(&mono_without_pattern)),
                ]
        } else {
            Vec::new()
        };

        // The sets the run works on: frames of another size than the first light are skipped and play no part.
        let fitting = |group: FrameGroup| -> Vec<SessionFrame> {
            self[group]
                .iter()
                .filter(|frame| Self::matches(frame, first_light))
                .cloned()
                .collect()
        };
        let sets = FrameSets::new(
            lights,
            &fitting(FrameGroup::Darks),
            &fitting(FrameGroup::Flats),
            &fitting(FrameGroup::Bias),
            &self.session_map,
        );

        let mut result = self.dark_exposure_warnings(&sets);
        result.extend(self.dark_temperature_warnings(&sets));
        result.extend(self.flat_warnings(&sets));
        result.extend(self.unused_session_warnings(&sets));
        result.extend(self.gain_warnings(lights));
        result.extend(self.size_warnings(first_light));
        result.extend(self.bayer_pattern_warnings(lights));
        result.extend(missing_pattern);
        result.extend(unsorted_note);
        result
    }

    /// Dark exposure: the lights of every exposure time are calibrated with the dark of the same time. A dark with another time is
    /// used when there is no better one: with the bias removed (`BIASSUB`) it is scaled to the light exposure, so it only gets a
    /// note; any other dark can be scaled only when the bias it is built with exists — that of its own session, else the one of All
    /// Sessions. Darks that no light needs are not used and only get a note.
    fn dark_exposure_warnings(&self, sets: &FrameSets) -> Vec<StackingWarning> {
        if sets.darks.is_empty() {
            return Vec::new();
        }
        let session_map = &self.session_map;
        let warning = |severity: WarningSeverity,
                       frames: &[SessionFrame],
                       exposure: f64,
                       light_exposure: f64,
                       consequence: &str,
                       session: Option<&str>,
                       lights: &[SessionFrame]|
         -> StackingWarning {
            // With several sessions the lights are those of one of them, which the message names.
            let message = if let Some(title) = session.and_then(|key| session_map.title_of_key(key))
            {
                trf(
                    "Darks (%1$lld) were exposed %2$@ s, the lights of %3$@ %4$@ s. %5$@",
                    &[
                        &frames.len(),
                        &Self::exposure_number(exposure),
                        &title,
                        &Self::exposure_number(light_exposure),
                        &consequence,
                    ],
                )
            } else {
                trf(
                    "Darks (%lld) were exposed %@ s, the lights %@ s. %@",
                    &[
                        &frames.len(),
                        &Self::exposure_number(exposure),
                        &Self::exposure_number(light_exposure),
                        &consequence,
                    ],
                )
            };
            StackingWarning::new(severity, message)
                .with_frames(urls(frames))
                .with_calibration(MasterKind::Dark)
                .with_lights(urls(lights))
        };

        // The exposure times of the lights in each session, each once, shortest first.
        let mut seen: Vec<(Option<String>, Option<String>)> = Vec::new();
        let mut light_groups: Vec<&FrameSet> = Vec::new();
        for group in sets.lights.iter().flat_map(|light| light.groups.iter()) {
            let key = (group.label.clone(), group.session());
            if !seen.contains(&key) {
                seen.push(key);
                light_groups.push(group);
            }
        }
        light_groups.sort_by(|left, right| {
            left.exposure
                .unwrap_or(f64::INFINITY)
                .total_cmp(&right.exposure.unwrap_or(f64::INFINITY))
        });

        let mut result: Vec<StackingWarning> = Vec::new();
        let mut used: Vec<usize> = Vec::new();
        for group in &light_groups {
            let session = group.session();
            let Some(choice) = sets.dark_set_in_session(group.exposure, session.as_deref()) else {
                continue;
            };
            used.push(choice.index);
            let (false, Some(light_exposure), Some(exposure)) = (
                choice.matches,
                group.exposure,
                sets.darks[choice.index].exposure,
            ) else {
                continue;
            };
            let at_exposure = &sets.darks[choice.index].frames;
            let has_bias = sets
                .bias_set_for_sessions(&sets.darks[choice.index].sessions)
                .is_some();
            let scalable: Vec<SessionFrame> = at_exposure
                .iter()
                .filter(|frame| is_bias_subtracted(&frame.info.metadata))
                .cloned()
                .collect();
            let raw: Vec<SessionFrame> = at_exposure
                .iter()
                .filter(|frame| !is_bias_subtracted(&frame.info.metadata))
                .cloned()
                .collect();
            if !scalable.is_empty() {
                result.push(warning(
                    WarningSeverity::Info,
                    &scalable,
                    exposure,
                    light_exposure,
                    &tr(
                        "The master dark has the bias removed and is scaled to the light exposure.",
                    ),
                    session.as_deref(),
                    &group.frames,
                ));
            }
            if !raw.is_empty() {
                result.push(warning(
                    WarningSeverity::Warning,
                    &raw,
                    exposure,
                    light_exposure,
                    &if has_bias {
                        tr("The master dark is scaled to the light exposure.")
                    } else {
                        tr("Without bias frames it cannot be scaled, so it is subtracted as it is.")
                    },
                    session.as_deref(),
                    &group.frames,
                ));
            }
        }

        // A set within the tolerance of some light exposure is only the second best there; one far from all is not needed.
        let light_exposures: Vec<f64> = light_groups
            .iter()
            .filter_map(|group| group.exposure)
            .collect();
        let light_sessions = Self::sessions_with_lights(sets);
        for (index, set) in sets.darks.iter().enumerate() {
            if used.contains(&index)
                || !(set.sessions.is_empty()
                    || set.sessions.iter().any(|id| light_sessions.contains(id)))
            {
                continue;
            }
            let Some(exposure) = set.exposure else {
                continue;
            };
            if light_exposures
                .iter()
                .any(|light| !Self::exceeds_exposure_tolerance(exposure, *light))
            {
                continue;
            }
            let message = if let Some(title) =
                set.session().and_then(|key| session_map.title_of_key(&key))
            {
                trf(
                    "Darks (%1$lld) of %3$@ were exposed %2$@ s, no light frame has this exposure. They are not used.",
                    &[&set.frames.len(), &Self::exposure_number(exposure), &title],
                )
            } else {
                trf(
                    "Darks (%lld) were exposed %@ s, no light frame has this exposure. They are not used.",
                    &[&set.frames.len(), &Self::exposure_number(exposure)],
                )
            };
            result.push(
                StackingWarning::new(WarningSeverity::Info, message)
                    .with_frames(urls(&set.frames))
                    .with_calibration(MasterKind::Dark),
            );
        }
        result
    }

    /// Temperature: the sensor's dark current depends on it. Every set of darks is compared with the lights it calibrates, those of
    /// each session on their own: a dark between two cold and warm nights fits neither, whatever the mean of both says.
    fn dark_temperature_warnings(&self, sets: &FrameSets) -> Vec<StackingWarning> {
        struct Calibrated {
            session: Option<String>,
            lights: Vec<SessionFrame>,
        }
        let session_map = &self.session_map;
        let mut calibrated: BTreeMap<usize, Vec<Calibrated>> = BTreeMap::new();
        for group in sets.lights.iter().flat_map(|light| light.groups.iter()) {
            let session = group.session();
            let Some(choice) = sets.dark_set_in_session(group.exposure, session.as_deref()) else {
                continue;
            };
            let entry = calibrated.entry(choice.index).or_default();
            if let Some(position) = entry.iter().position(|known| known.session == session) {
                entry[position].lights.extend(group.frames.iter().cloned());
            } else {
                entry.push(Calibrated {
                    session,
                    lights: group.frames.clone(),
                });
            }
        }
        // Where a session stands in the project's order; All Sessions first.
        let rank = |session: &Option<String>| -> i64 {
            session
                .as_ref()
                .and_then(|id| session_map.order.iter().position(|known| known == id))
                .map_or(-1, |position| position as i64)
        };

        let mut result = Vec::new();
        for (index, set) in sets.darks.iter().enumerate() {
            let darks: Vec<SessionFrame> = set
                .frames
                .iter()
                .filter(|frame| frame.info.metadata.sensor_temperature.is_some())
                .cloned()
                .collect();
            let Some(dark_mean) = Self::mean_sensor_temperature(&darks) else {
                continue;
            };
            let mut entries: Vec<&Calibrated> = calibrated
                .get(&index)
                .map(|entries| entries.iter().collect())
                .unwrap_or_default();
            entries.sort_by_key(|entry| rank(&entry.session));
            for lights in entries {
                let Some(light_mean) = Self::mean_sensor_temperature(&lights.lights) else {
                    continue;
                };
                if !Self::exceeds_temperature_tolerance(dark_mean, light_mean) {
                    continue;
                }
                let message = if let Some(title) = lights
                    .session
                    .as_ref()
                    .and_then(|key| session_map.title_of_key(key))
                {
                    trf(
                        "Darks were taken at %1$@ °C, the lights of %3$@ at %2$@ °C",
                        &[
                            &FrameListing::temperature_number(dark_mean),
                            &FrameListing::temperature_number(light_mean),
                            &title,
                        ],
                    )
                } else {
                    trf(
                        "Darks were taken at %@ °C, the lights at %@ °C",
                        &[
                            &FrameListing::temperature_number(dark_mean),
                            &FrameListing::temperature_number(light_mean),
                        ],
                    )
                };
                result.push(
                    StackingWarning::new(WarningSeverity::Warning, message)
                        .with_frames(urls(&darks))
                        .with_calibration(MasterKind::Dark)
                        .with_lights(urls(&lights.lights)),
                );
            }
        }
        result
    }

    /// The sessions that have lights.
    fn sessions_with_lights(sets: &FrameSets) -> BTreeSet<String> {
        sets.lights
            .iter()
            .flat_map(|light| light.groups.iter())
            .filter_map(FrameSet::session)
            .collect()
    }
}

impl StackingSession {
    /// Flats: the lights of a filter are divided by the flat of that filter assigned to their session (else the one of All
    /// Sessions); the filter is never mixed. Lights of a filter without flat are calibrated without one, and flats of a filter that
    /// no light has are not used. A project without any flat says nothing, as flats are optional. Flats of one filter from several
    /// nights that end up in one master get a note, so merging them is a decision and not a surprise.
    fn flat_warnings(&self, sets: &FrameSets) -> Vec<StackingWarning> {
        if sets.flats.is_empty() {
            return Vec::new();
        }
        let session_map = &self.session_map;
        let mut result: Vec<StackingWarning> = Vec::new();
        let mut used: BTreeSet<usize> = BTreeSet::new();
        for light in &sets.lights {
            // The lights of a filter are told apart by session, because each session has the flat it has.
            let mut sessions: Vec<Option<String>> = Vec::new();
            for group in &light.groups {
                let session = group.session();
                if !sessions.contains(&session) {
                    sessions.push(session);
                }
            }
            let filter = light
                .filter
                .clone()
                .unwrap_or_else(|| Self::NO_FILTER_NAME.to_string());
            for session in sessions {
                let frames: Vec<SessionFrame> = light
                    .groups
                    .iter()
                    .filter(|group| group.session() == session)
                    .flat_map(|group| group.frames.iter().cloned())
                    .collect();
                if let Some(index) =
                    sets.flat_set_in_session(light.filter.as_deref(), session.as_deref())
                {
                    used.insert(index);
                } else if sets.runs_without_flat(light.filter.as_deref(), session.as_deref()) {
                    // The user chose to run without a flat: nothing to warn about. Lights of a stack that counts as one session have
                    // no session to name.
                    let message = if let Some(title) =
                        session.as_ref().and_then(|id| session_map.titles.get(id))
                    {
                        trf(
                            "Lights (%1$lld) of %3$@ with filter %2$@ run without a flat, as chosen.",
                            &[&frames.len(), &filter, &title],
                        )
                    } else {
                        trf(
                            "Lights (%1$lld) with filter %2$@ run without a flat, as chosen.",
                            &[&frames.len(), &filter],
                        )
                    };
                    result.push(
                        StackingWarning::new(WarningSeverity::Info, message)
                            .with_frames(urls(&frames))
                            .with_calibration(MasterKind::Flat),
                    );
                } else if let Some(title) =
                    session.as_ref().and_then(|id| session_map.titles.get(id))
                {
                    result.push(
                        StackingWarning::new(
                            WarningSeverity::Warning,
                            trf("Lights (%1$lld) of %3$@ with filter %2$@ have no flats. They are calibrated without a flat.", &[&frames.len(), &filter, &title]),
                        )
                        .with_frames(urls(&frames))
                        .with_calibration(MasterKind::Flat),
                    );
                } else {
                    result.push(
                        StackingWarning::new(
                            WarningSeverity::Warning,
                            trf("Lights (%1$lld) with filter %2$@ have no flats. They are calibrated without a flat.", &[&frames.len(), &filter]),
                        )
                        .with_frames(urls(&frames))
                        .with_calibration(MasterKind::Flat),
                    );
                }
            }
        }
        for index in &used {
            let flat = &sets.flats[*index];
            let nights: BTreeSet<&String> = flat
                .frames
                .iter()
                .filter_map(|frame| self.capture_nights.get(&frame.url))
                .collect();
            if nights.len() <= 1 {
                continue;
            }
            let name = flat
                .label
                .clone()
                .unwrap_or_else(|| Self::NO_FILTER_NAME.to_string());
            let message = if session_map.order.len() < 2 {
                // With the lights in one session, assigning the flats to sessions cannot keep the nights apart: no advice to do so.
                trf(
                    "Flats (%1$lld) for filter %2$@ were taken on %3$lld nights and are merged into one master.",
                    &[&flat.frames.len(), &name, &nights.len()],
                )
            } else if let Some(title) = flat
                .session()
                .and_then(|key| session_map.title_of_key(&key))
            {
                trf(
                    "Flats (%1$lld) of %4$@ for filter %2$@ were taken on %3$lld nights and are merged into one master. Assign them to sessions if they should not be.",
                    &[&flat.frames.len(), &name, &nights.len(), &title],
                )
            } else {
                trf(
                    "Flats (%1$lld) for filter %2$@ were taken on %3$lld nights and are merged into one master. Assign them to sessions if they should not be.",
                    &[&flat.frames.len(), &name, &nights.len()],
                )
            };
            result.push(
                StackingWarning::new(WarningSeverity::Info, message)
                    .with_frames(urls(&flat.frames))
                    .with_calibration(MasterKind::Flat),
            );
        }
        let light_sessions = Self::sessions_with_lights(sets);
        for (index, flat) in sets.flats.iter().enumerate() {
            if used.contains(&index) {
                continue;
            }
            let name = flat
                .label
                .clone()
                .unwrap_or_else(|| Self::NO_FILTER_NAME.to_string());
            // The sessions this set is for that have lights (every session, for the flats of All Sessions), and whether those lights
            // of the filter were let run without a flat.
            let served: BTreeSet<String> = if flat.sessions.is_empty() {
                light_sessions.clone()
            } else {
                light_sessions
                    .iter()
                    .filter(|id| flat.sessions.contains(id))
                    .cloned()
                    .collect()
            };
            // The lights of a stack that counts as one session have no session; the flats of All Sessions are for them.
            let is_served = |session: Option<&str>| -> bool {
                if flat.sessions.is_empty() {
                    session.is_none_or(|id| served.contains(id))
                } else {
                    session.is_some_and(|id| served.contains(id))
                }
            };
            let chose_none = sets.lights.iter().any(|light| {
                Self::same_filter(light.filter.as_deref(), flat.label.as_deref())
                    && light.groups.iter().any(|group| {
                        let session = group.session();
                        is_served(session.as_deref())
                            && sets.runs_without_flat(light.filter.as_deref(), session.as_deref())
                    })
            });
            let message: String;
            if !flat.sessions.is_empty() && served.is_empty() {
                // Flats assigned to sessions without lights get one note for all their calibration frames (`unused_session_warnings`).
                continue;
            } else if chose_none {
                message = trf(
                    "Flats (%1$lld) for filter %2$@ are not used: the lights run without a flat, as chosen.",
                    &[&flat.frames.len(), &name],
                );
            } else if let Some(session) = flat.session() {
                message = trf(
                    "Flats (%1$lld) of %3$@ are for filter %2$@, which no light frame of that session has. They are not used.",
                    &[
                        &flat.frames.len(),
                        &name,
                        &session_map.title_of_key(&session).unwrap_or(session),
                    ],
                );
            } else if !session_map.is_empty()
                && sets
                    .lights
                    .iter()
                    .any(|light| Self::same_filter(light.filter.as_deref(), flat.label.as_deref()))
            {
                message = trf(
                    "Flats (%1$lld) for filter %2$@ are not used: every session with lights of this filter has flats of its own.",
                    &[&flat.frames.len(), &name],
                );
            } else {
                message = trf(
                    "Flats (%1$lld) are for filter %2$@, which no light frame has. They are not used.",
                    &[&flat.frames.len(), &name],
                );
            }
            result.push(
                StackingWarning::new(WarningSeverity::Info, message)
                    .with_frames(urls(&flat.frames))
                    .with_calibration(MasterKind::Flat),
            );
        }
        result
    }

    /// Calibration frames assigned only to sessions that have no lights: they calibrate nothing, so the project is told once per
    /// kind and set of sessions. A set that serves some session with lights is used and gets no note.
    fn unused_session_warnings(&self, sets: &FrameSets) -> Vec<StackingWarning> {
        let session_map = &self.session_map;
        if session_map.is_empty() {
            return Vec::new();
        }
        let light_sessions = Self::sessions_with_lights(sets);
        // A flat of a night with no lights is still used where the lights of another night take it as the nearest (SIDEREA-222).
        let mut taken_flats: BTreeSet<usize> = BTreeSet::new();
        for light in &sets.lights {
            for group in &light.groups {
                if let Some(index) =
                    sets.flat_set_in_session(light.filter.as_deref(), group.session().as_deref())
                {
                    taken_flats.insert(index);
                }
            }
        }
        let mut result = Vec::new();
        for (group, listed) in [
            (FrameGroup::Darks, &sets.darks),
            (FrameGroup::Flats, &sets.flats),
            (FrameGroup::Bias, &sets.bias_sets),
        ] {
            let mut frames: BTreeMap<String, Vec<SessionFrame>> = BTreeMap::new();
            let mut keys: Vec<String> = Vec::new();
            for (position, set) in listed.iter().enumerate() {
                if set.sessions.is_empty()
                    || !set.sessions.iter().all(|id| !light_sessions.contains(id))
                    || (group == FrameGroup::Flats && taken_flats.contains(&position))
                {
                    continue;
                }
                let Some(key) = set.session() else {
                    continue;
                };
                if !frames.contains_key(&key) {
                    keys.push(key.clone());
                }
                frames
                    .entry(key)
                    .or_default()
                    .extend(set.frames.iter().cloned());
            }
            for key in keys {
                let unused = frames.get(&key).cloned().unwrap_or_default();
                let mut warning = StackingWarning::new(
                    WarningSeverity::Info,
                    trf("%1$@ (%2$lld) belong to %3$@, which has no light frames. They are not used.", &[&group.title(), &unused.len(), &session_map.title_of_key(&key).unwrap_or(key)]),
                )
                .with_frames(urls(&unused));
                warning.calibration = group.calibration_kind();
                result.push(warning);
            }
        }
        result
    }

    /// Gain: the sensor's offset and noise change with it, so darks, flats and bias have to share the lights' gain. Compared
    /// exactly; a frame that names no gain is not judged. A camera with no gain but an ISO (a DSLR) is compared by its ISO instead;
    /// a gain is never compared with an ISO.
    fn gain_warnings(&self, lights: &[SessionFrame]) -> Vec<StackingWarning> {
        let Some((basis, light_value)) = GainBasis::reference(lights) else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for group in [FrameGroup::Darks, FrameGroup::Flats, FrameGroup::Bias] {
            let deviating: Vec<&SessionFrame> = self[group]
                .iter()
                .filter(|frame| {
                    basis
                        .value(&frame.info.metadata)
                        .is_some_and(|value| value != light_value)
                })
                .collect();
            let values = sorted_distinct(
                deviating
                    .iter()
                    .filter_map(|frame| basis.value(&frame.info.metadata))
                    .collect(),
            );
            for value in values {
                let frames: Vec<SessionFrame> = deviating
                    .iter()
                    .filter(|frame| basis.value(&frame.info.metadata) == Some(value))
                    .map(|frame| (*frame).clone())
                    .collect();
                let mut warning = StackingWarning::new(
                    WarningSeverity::Warning,
                    basis.message(&group.title(), frames.len(), value, light_value),
                )
                .with_frames(urls(&frames));
                warning.calibration = group.calibration_kind();
                result.push(warning);
            }
        }
        result
    }

    /// Size and channels: everything must match the first light.
    fn size_warnings(&self, first_light: &SessionFrame) -> Vec<StackingWarning> {
        let mut result = Vec::new();
        for group in FrameGroup::STACKABLE {
            let mismatched: Vec<&SessionFrame> = self[group]
                .iter()
                .filter(|frame| !Self::matches(frame, first_light))
                .collect();
            let sizes: BTreeSet<String> = mismatched
                .iter()
                .map(|frame| Self::size_label(frame))
                .collect();
            for size in sizes {
                let frames: Vec<SessionFrame> = mismatched
                    .iter()
                    .filter(|frame| Self::size_label(frame) == size)
                    .map(|frame| (*frame).clone())
                    .collect();
                let mut warning = StackingWarning::new(
                    WarningSeverity::Warning,
                    trf(
                        "%1$@ (%2$lld) are %3$@, the first light is %4$@. They will be skipped.",
                        &[
                            &group.title(),
                            &frames.len(),
                            &size,
                            &Self::size_label(first_light),
                        ],
                    ),
                )
                .with_frames(urls(&frames));
                warning.calibration = group.calibration_kind();
                result.push(warning);
            }
        }
        result
    }

    /// Bayer pattern: a flat divides the lights pixel by pixel, so its colour cells have to sit where the lights' do. The bias is
    /// subtracted the same way. Darks carry no colour, and a frame (or the lights) without a pattern is not judged.
    fn bayer_pattern_warnings(&self, lights: &[SessionFrame]) -> Vec<StackingWarning> {
        let Some(light_pattern) = lights
            .iter()
            .find_map(|frame| frame.info.metadata.bayer_pattern)
        else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for group in [FrameGroup::Flats, FrameGroup::Bias] {
            let deviating: Vec<&SessionFrame> = self[group]
                .iter()
                .filter(|frame| {
                    frame
                        .info
                        .metadata
                        .bayer_pattern
                        .is_some_and(|pattern| pattern != light_pattern)
                })
                .collect();
            let patterns: BTreeSet<&'static str> = deviating
                .iter()
                .filter_map(|frame| frame.info.metadata.bayer_pattern)
                .map(BayerPattern::as_str)
                .collect();
            for pattern in patterns {
                let frames: Vec<SessionFrame> = deviating
                    .iter()
                    .filter(|frame| {
                        frame.info.metadata.bayer_pattern.map(BayerPattern::as_str) == Some(pattern)
                    })
                    .map(|frame| (*frame).clone())
                    .collect();
                let mut warning = StackingWarning::new(
                    WarningSeverity::Warning,
                    trf("%1$@ (%2$lld) have the Bayer pattern %3$@, the lights %4$@. Their colors will not match.", &[&group.title(), &frames.len(), &pattern.to_uppercase(), &light_pattern.as_str().to_uppercase()]),
                )
                .with_frames(urls(&frames));
                warning.calibration = group.calibration_kind();
                result.push(warning);
            }
        }
        result
    }

    // MARK: Without lights

    /// A run without lights builds masters only. The calibration frames are checked against each other instead of the lights: gain,
    /// size and Bayer pattern against `reference_group`.
    fn masters_only_warnings(
        &self,
        reference_group: FrameGroup,
        reference: &SessionFrame,
        keeps_built_masters: bool,
    ) -> Vec<StackingWarning> {
        // Only finished master files (MASTER = T, one per set: a flat per filter, a dark per exposure time) are used as they are, so
        // there is no run to announce. The same plan as the run decides it (`StackingPipeline.builtMasterSlots`, SIDEREA-247).
        if built_master_slots(self, &BTreeSet::new()).is_empty() {
            return vec![StackingWarning::new(
                WarningSeverity::Info,
                tr(
                    "No lights in the project and only finished master files: there is nothing to build.",
                ),
            )];
        }
        let mut result = vec![StackingWarning::new(
            WarningSeverity::Info,
            tr("No lights in the project: this run only builds master frames."),
        )];
        if !keeps_built_masters {
            result.push(StackingWarning::new(
                WarningSeverity::Warning,
                tr("The masters are neither saved nor added to the library, so the run keeps nothing."),
            ));
        }
        let others: Vec<FrameGroup> = [FrameGroup::Darks, FrameGroup::Flats, FrameGroup::Bias]
            .into_iter()
            .filter(|group| *group != reference_group)
            .collect();

        if let Some((basis, reference_value)) = GainBasis::reference(&self[reference_group]) {
            for group in &others {
                let deviating: Vec<&SessionFrame> = self[*group]
                    .iter()
                    .filter(|frame| {
                        basis
                            .value(&frame.info.metadata)
                            .is_some_and(|value| value != reference_value)
                    })
                    .collect();
                let values = sorted_distinct(
                    deviating
                        .iter()
                        .filter_map(|frame| basis.value(&frame.info.metadata))
                        .collect(),
                );
                for other in values {
                    let frames: Vec<SessionFrame> = deviating
                        .iter()
                        .filter(|frame| basis.value(&frame.info.metadata) == Some(other))
                        .map(|frame| (*frame).clone())
                        .collect();
                    result.push(
                        StackingWarning::new(
                            WarningSeverity::Warning,
                            basis.message_against(
                                &group.title(),
                                frames.len(),
                                other,
                                &reference_group.title(),
                                reference_value,
                            ),
                        )
                        .with_frames(urls(&frames)),
                    );
                }
            }
        }

        for group in FrameGroup::STACKABLE {
            let mismatched: Vec<&SessionFrame> = self[group]
                .iter()
                .filter(|frame| !Self::matches(frame, reference))
                .collect();
            let sizes: BTreeSet<String> = mismatched
                .iter()
                .map(|frame| Self::size_label(frame))
                .collect();
            for size in sizes {
                let frames: Vec<SessionFrame> = mismatched
                    .iter()
                    .filter(|frame| Self::size_label(frame) == size)
                    .map(|frame| (*frame).clone())
                    .collect();
                result.push(
                    StackingWarning::new(
                        WarningSeverity::Warning,
                        trf("%1$@ (%2$lld) are %3$@, the first frame of the %4$@ is %5$@. They will be skipped.", &[&group.title(), &frames.len(), &size, &reference_group.title(), &Self::size_label(reference)]),
                    )
                    .with_frames(urls(&frames)),
                );
            }
        }

        // Only flats and bias carry colour cells that have to line up; darks are not judged.
        let pattern = self[reference_group]
            .iter()
            .find_map(|frame| frame.info.metadata.bayer_pattern);
        if let Some(pattern) = pattern
            && reference_group != FrameGroup::Darks
        {
            for group in others.iter().filter(|group| **group != FrameGroup::Darks) {
                let deviating: Vec<&SessionFrame> = self[*group]
                    .iter()
                    .filter(|frame| {
                        frame
                            .info
                            .metadata
                            .bayer_pattern
                            .is_some_and(|other| other != pattern)
                    })
                    .collect();
                let patterns: BTreeSet<&'static str> = deviating
                    .iter()
                    .filter_map(|frame| frame.info.metadata.bayer_pattern)
                    .map(BayerPattern::as_str)
                    .collect();
                for other in patterns {
                    let frames: Vec<SessionFrame> = deviating
                        .iter()
                        .filter(|frame| {
                            frame.info.metadata.bayer_pattern.map(BayerPattern::as_str)
                                == Some(other)
                        })
                        .map(|frame| (*frame).clone())
                        .collect();
                    result.push(
                        StackingWarning::new(
                            WarningSeverity::Warning,
                            trf("%1$@ (%2$lld) have the Bayer pattern %3$@, the %4$@ %5$@. Their colors will not match.", &[&group.title(), &frames.len(), &other.to_uppercase(), &reference_group.title(), &pattern.as_str().to_uppercase()]),
                        )
                        .with_frames(urls(&frames)),
                    );
                }
            }
        }
        result
    }
}

impl FrameProject {
    /// Whether the calibration frames fit the lights and the frames fit each other, from the headers alone (see
    /// `StackingSession::warnings_with`). Each warning names the frames it is about. Excluded frames are not checked: they are not
    /// stacked (Swift: `warnings(bayerOverride: nil, keepsBuiltMasters: true)`).
    pub fn warnings(&self) -> Vec<StackingWarning> {
        self.stacked_session().warnings()
    }

    /// `warnings` with the Bayer pattern chosen in the settings and whether the run keeps the masters it builds (Swift:
    /// `warnings(bayerOverride:keepsBuiltMasters:)`).
    pub fn warnings_with(
        &self,
        bayer_override: Option<BayerPattern>,
        keeps_built_masters: bool,
    ) -> Vec<StackingWarning> {
        self.stacked_session()
            .warnings_with(bayer_override, keeps_built_masters)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_bias_subtracted_flag_from_the_header_cards() {
        // Swift: readsTheBiasSubtractedFlagFromTheHeaderCards
        let with = |value: &str| ImageMetadata {
            header_cards: [("BIASSUB".to_string(), value.to_string())].into(),
            ..ImageMetadata::default()
        };
        assert!(is_bias_subtracted(&with("T")));
        assert!(!is_bias_subtracted(&with("F")));
        assert!(!is_bias_subtracted(&ImageMetadata::default()));
    }

    #[test]
    fn numbers_are_written_with_up_to_one_decimal() {
        assert_eq!(StackingSession::format(120.0), "120");
        assert_eq!(StackingSession::format(0.5), "0.5");
        assert_eq!(StackingSession::format(-10.04), "-10");
        assert_eq!(StackingSession::format(-7.25), "-7.3");
        assert_eq!(StackingSession::format(f64::NAN), "—");
        assert_eq!(StackingSession::format(1e16), "—");
    }

    #[test]
    fn the_most_common_value_wins_and_the_smallest_on_a_tie() {
        assert_eq!(StackingSession::most_common(&[]), None);
        assert_eq!(
            StackingSession::most_common(&[100.0, 200.0, 200.0]),
            Some(200.0)
        );
        assert_eq!(StackingSession::most_common(&[200.0, 100.0]), Some(100.0));
    }

    #[test]
    fn tolerances_are_inclusive_on_the_limit() {
        assert!(!StackingSession::exceeds_exposure_tolerance(121.2, 120.0));
        assert!(StackingSession::exceeds_exposure_tolerance(121.3, 120.0));
        assert!(!StackingSession::exceeds_temperature_tolerance(
            -15.6, -17.6
        ));
        assert!(StackingSession::exceeds_temperature_tolerance(-15.5, -17.6));
    }

    #[test]
    fn size_labels_name_the_channels() {
        assert_eq!(StackingSession::size_label_of(4, 4, 1), "4×4, Mono");
        assert_eq!(StackingSession::size_label_of(6, 4, 3), "6×4, RGB");
    }
}
