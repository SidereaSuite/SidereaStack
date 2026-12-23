//! Swift: `StackingPipeline.Plan` and the helpers around it. What a run of a session would do, decided from the headers alone:
//! `StackingPipeline::steps` and `run` share it, so the list shown beforehand matches what happens.
//!
//! Not ported (own tickets): the mosaic split into tiles (SIDEREA-156) and the stack variants (SIDEREA-159), so a plan has one unit
//! per filter and no variant tags.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::calibration_sets::{FrameSet, FrameSets, LightSet, MasterSlot};
use crate::l10n::tr_log;
use crate::log_text::LogText;
use crate::master_frame_step::{MasterFrameKind, MasterFrameStep};
use crate::master_library::MasterKind;
use crate::master_matching::PremadeMasters;
use crate::mosaic::settings::MosaicSettings;
use crate::plan_variant::VariantState;
use crate::session_calibration::SessionMap;
use crate::stack_basis::{BasisCalibration, BasisGroup, StackBasis};
use crate::stack_variant::StackVariantRun;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::stacking_settings::{StackingSettings, TrailRemoval};
use crate::step::{DisplayOnly, StackingStep};
use crate::time::Zone;
use crate::{
    alignment::AlignmentStep, calibration_step::CalibrationStep, debayer_step::DebayerStep,
    integration_step::IntegrationStep, trail_removal_step::TrailRemovalStep,
};

/// Whether a group's frames have to be built into a master. A single file that already is a master (`MASTER = T`) is used as it is.
pub fn needs_master(frames: &[SessionFrame]) -> bool {
    !frames.is_empty()
        && !(frames.len() == 1 && MasterFrameStep::is_master(&frames[0].info.metadata))
}

/// Where the master for some lights comes from: a finished file, or the set of calibration frames at this index.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Premade(PathBuf),
    Set(usize),
}

/// The lights of one filter and exposure time in one session, which are calibrated together with one bias, dark and flat.
#[derive(Debug, Clone)]
pub struct LightGroup {
    /// Index into [`Plan::light_sets`]; also the index of the group's unit (a plain stack has one unit per light set).
    pub set_index: usize,
    pub filter: Option<String>,
    pub exposure_label: Option<String>,
    /// The `CaptureSession::id`; `None` while the project counts as one session.
    pub session: Option<String>,
    pub frames: Vec<SessionFrame>,
    pub bias: Option<Source>,
    pub dark: Option<Source>,
    pub flat: Option<Source>,
    /// The slots the masters are chosen for, which tell a finished master which group it serves.
    pub bias_slot: MasterSlot,
    pub dark_slot: MasterSlot,
    pub flat_slot: MasterSlot,
    /// The exposure time of the group (the median of its lights), which finds the dark of a stack variant.
    pub exposure: Option<f64>,
    /// The mosaic tile these lights are of (SIDEREA-255); `None` for a plain stack. The masters are the same for all tiles.
    pub tile: Option<String>,
}

impl LightGroup {
    pub fn source(&self, kind: MasterKind) -> Option<&Source> {
        match kind {
            MasterKind::Bias => self.bias.as_ref(),
            MasterKind::Dark => self.dark.as_ref(),
            MasterKind::Flat => self.flat.as_ref(),
        }
    }

    pub fn slot(&self, kind: MasterKind) -> &MasterSlot {
        match kind {
            MasterKind::Bias => &self.bias_slot,
            MasterKind::Dark => &self.dark_slot,
            MasterKind::Flat => &self.flat_slot,
        }
    }
}

/// What a run of a session would do (Swift: `StackingPipeline.Plan`).
#[derive(Debug, Clone)]
pub struct Plan {
    /// The frames that fit the size of the first light (or without lights of the first calibration frame).
    pub sets: FrameSets,
    /// The light sets in the order the run goes through them: the one with most frames first, because its sharpest frame becomes
    /// the reference of all.
    pub light_sets: Vec<LightSet>,
    pub groups: Vec<LightGroup>,
    /// Indexes into `sets.bias_sets`, `sets.darks` and `sets.flats` of the sets the run uses, built from their frames or used as
    /// they are. A set no light needs is left out of a stack; a run without lights uses all of them.
    pub bias_indexes: Vec<usize>,
    pub dark_indexes: Vec<usize>,
    pub flat_indexes: Vec<usize>,
    /// Frames left out because their size differs from the first light, or without lights from the first calibration frame.
    pub skipped: Vec<(PathBuf, LogText)>,
    pub debayers: bool,
    /// Masters used as they are. A slot that has one is neither built nor converted, checked or reported.
    pub premade: PremadeMasters,
    /// The sessions the frames are told apart by; empty while the project counts as one session.
    pub session_map: SessionMap,
    /// The project's zone, which tells where a camera RAW frame's wall clock falls among the FITS frames of a set.
    pub time_zone: Zone,
    /// Set in the plan of a stack variant (`Plan::for_variant`); `None` in the project's own.
    pub variant: Option<VariantState>,
    /// The mosaic this run builds, with the tiles its lights are split by (SIDEREA-255); `None` for a plain stack.
    pub mosaic: Option<MosaicSettings>,
}

impl Plan {
    pub fn new(session: &StackingSession, settings: &StackingSettings) -> Plan {
        Self::build(session, settings, None)
    }

    /// The plan of a run. With `variant` it is the plan of that stack variant (`Plan::for_variant`).
    pub(crate) fn build(
        session: &StackingSession,
        settings: &StackingSettings,
        variant: Option<(&StackVariantRun, &Plan)>,
    ) -> Plan {
        // A variant that chooses its sessions stacks the frames of those (SIDEREA-225), the project's session otherwise.
        let session = variant
            .and_then(|(run, _)| run.session.as_ref())
            .unwrap_or(session);
        let mut plan = Plan {
            sets: FrameSets::plain(&[], &[], &[], &[]),
            light_sets: Vec::new(),
            groups: Vec::new(),
            bias_indexes: Vec::new(),
            dark_indexes: Vec::new(),
            flat_indexes: Vec::new(),
            skipped: Vec::new(),
            debayers: false,
            premade: PremadeMasters::default(),
            session_map: session.session_map.clone(),
            time_zone: session.time_zone.clone(),
            variant: variant.map(|(run, baseline)| VariantState::new(run, baseline)),
            mosaic: None,
        };
        let all_lights = session.frames_of(FrameGroup::Lights);
        // Without lights there is nothing a project or library master would calibrate: every kind is built from the frames.
        plan.premade = if all_lights.is_empty() {
            PremadeMasters::default()
        } else {
            settings.premade_masters.clone()
        };
        let Some(first) = all_lights.first().or_else(|| session.masters_reference()) else {
            return plan;
        };
        let without_lights = all_lights.is_empty();
        let reason = |frame: &SessionFrame| -> LogText {
            let (found, expected) = (
                StackingSession::size_label(frame),
                StackingSession::size_label(first),
            );
            if without_lights {
                tr_log(
                    "Size or channels differ from the first calibration frame (%@, expected %@)",
                    &[&found, &expected],
                )
            } else {
                tr_log(
                    "Size or channels differ from the first light (%@, expected %@)",
                    &[&found, &expected],
                )
            }
        };
        let split = |frames: &[SessionFrame]| -> (Vec<SessionFrame>, Vec<(PathBuf, LogText)>) {
            let mut usable = Vec::new();
            let mut skipped = Vec::new();
            for frame in frames {
                if StackingSession::matches(frame, first) {
                    usable.push(frame.clone());
                } else {
                    skipped.push((frame.url.clone(), reason(frame)));
                }
            }
            (usable, skipped)
        };
        let lights = split(all_lights);
        let bias = split(session.frames_of(FrameGroup::Bias));
        let darks = split(session.frames_of(FrameGroup::Darks));
        let flats = split(session.frames_of(FrameGroup::Flats));
        plan.sets = FrameSets::new(&lights.0, &darks.0, &flats.0, &bias.0, &session.session_map);

        // The biggest set first; sets of equal size keep their order.
        let mut ordered: Vec<LightSet> = plan.sets.lights.clone();
        ordered.sort_by_key(|set| std::cmp::Reverse(set.frames().len()));
        plan.light_sets = ordered;

        // A finished master without label stands in for every set of its kind that has none, but not where lights without a filter
        // (or exposure time) have an unlabeled slot of their own: it is theirs alone then.
        let own_unlabeled_flat = plan.light_sets.iter().any(|set| set.filter.is_none());
        let own_unlabeled_dark = plan
            .light_sets
            .iter()
            .any(|set| set.groups.iter().any(|group| group.label.is_none()));
        for (index, set) in plan.light_sets.iter().enumerate() {
            for group in &set.groups {
                // A light takes the masters of its own session, else those of All Sessions. A flat it finds nowhere is a slot of
                // its own session, where a finished flat can still be chosen.
                let session_key = group.session();
                let found = plan.sets.calibration(
                    set.filter.as_deref(),
                    group.exposure,
                    group.label.as_deref(),
                    session_key.as_deref(),
                );
                let premade_source = |slot: &MasterSlot, unlabeled_serves_kind: bool| {
                    plan.premade
                        .file_for(slot, unlabeled_serves_kind)
                        .cloned()
                        .map(Source::Premade)
                };
                let bias_source =
                    premade_source(&found.bias_slot, true).or(found.bias.map(Source::Set));
                let dark_source = premade_source(&found.dark_slot, !own_unlabeled_dark)
                    .or(found.dark.map(|choice| Source::Set(choice.index)));
                let flat_source = premade_source(&found.flat_slot, !own_unlabeled_flat)
                    .or(found.flat.map(Source::Set));
                plan.groups.push(LightGroup {
                    set_index: index,
                    filter: set.filter.clone(),
                    exposure_label: group.label.clone(),
                    session: session_key,
                    frames: group.frames.clone(),
                    bias: bias_source,
                    dark: dark_source,
                    flat: flat_source,
                    bias_slot: found.bias_slot,
                    dark_slot: found.dark_slot,
                    flat_slot: found.flat_slot,
                    exposure: group.exposure,
                    tile: None,
                });
            }
        }
        if let Some((run, _)) = variant {
            plan.apply_variant(run);
        }
        plan.choose_masters();

        // A slot with a finished master takes no frames: the ones of the wrong size are not worth a line either.
        let covered = |pick: fn(&LightGroup) -> &Option<Source>| {
            !plan.groups.is_empty()
                && plan
                    .groups
                    .iter()
                    .all(|group| matches!(pick(group), Some(Source::Premade(_))))
        };
        let (bias_covered, dark_covered, flat_covered) = (
            covered(|group| &group.bias),
            covered(|group| &group.dark),
            covered(|group| &group.flat),
        );
        let mut skipped = lights.1;
        if !bias_covered {
            skipped.extend(bias.1);
        }
        if !dark_covered {
            skipped.extend(darks.1);
        }
        if !flat_covered {
            skipped.extend(flats.1);
        }
        plan.skipped = skipped;
        plan.debayers = !all_lights.is_empty()
            && first.info.channel_count == 1
            && settings
                .bayer_override
                .or(first.info.metadata.bayer_pattern)
                .is_some();
        // The masters above are chosen for all lights; only now does each tile get its own groups (SIDEREA-255).
        plan.mosaic = settings.mosaic.clone();
        plan.split_into_tiles();
        if let Some((_, baseline)) = variant {
            plan.mark_deviations(baseline, settings.saves_disk_space);
        }
        plan
    }

    /// The sets the run uses, built from their frames or used as they are: those the groups take; a run without lights uses all.
    pub(crate) fn choose_masters(&mut self) {
        fn indexes(
            groups: &[&LightGroup],
            pick: impl Fn(&LightGroup) -> &Option<Source>,
            count: usize,
        ) -> Vec<usize> {
            if groups.is_empty() {
                return (0..count).collect();
            }
            groups
                .iter()
                .filter_map(|group| match pick(group) {
                    Some(Source::Set(index)) => Some(*index),
                    _ => None,
                })
                .collect::<BTreeSet<usize>>()
                .into_iter()
                .collect()
        }
        let groups = self.active_groups();
        let (bias, dark, flat) = (
            indexes(&groups, |group| &group.bias, self.sets.bias_sets.len()),
            indexes(&groups, |group| &group.dark, self.sets.darks.len()),
            indexes(&groups, |group| &group.flat, self.sets.flats.len()),
        );
        let has_groups = !groups.is_empty();
        self.bias_indexes = bias;
        self.dark_indexes = dark;
        self.flat_indexes = flat;
        // A dark or flat that is built is corrected with the bias of its own session, else the one of All Sessions: also when no
        // light takes that bias itself, because every night has one of its own.
        if has_groups {
            let mut needed: BTreeSet<usize> = self.bias_indexes.iter().copied().collect();
            let built = self
                .built_dark_indexes()
                .into_iter()
                .map(|index| &self.sets.darks[index])
                .chain(
                    self.built_flat_indexes()
                        .into_iter()
                        .map(|index| &self.sets.flats[index]),
                );
            for set in built {
                let Some(index) = self.sets.bias_set_for_sessions(&set.sessions) else {
                    continue;
                };
                let slot = MasterSlot::new(
                    MasterKind::Bias,
                    None,
                    self.sets.bias_sets[index].session().as_deref(),
                );
                if self.premade.files.contains_key(&slot) {
                    continue;
                }
                needed.insert(index);
            }
            self.bias_indexes = needed.into_iter().collect();
        }
    }

    pub fn built_bias_indexes(&self) -> Vec<usize> {
        self.bias_indexes
            .iter()
            .copied()
            .filter(|&index| needs_master(&self.sets.bias_sets[index].frames))
            .collect()
    }

    pub fn built_dark_indexes(&self) -> Vec<usize> {
        self.dark_indexes
            .iter()
            .copied()
            .filter(|&index| needs_master(&self.sets.darks[index].frames))
            .collect()
    }

    pub fn built_flat_indexes(&self) -> Vec<usize> {
        self.flat_indexes
            .iter()
            .copied()
            .filter(|&index| needs_master(&self.sets.flats[index].frames))
            .collect()
    }

    pub fn builds_any_master(&self) -> bool {
        !self.built_bias_indexes().is_empty()
            || !self.built_dark_indexes().is_empty()
            || !self.built_flat_indexes().is_empty()
    }

    /// Everything the run reads, to see whether camera RAW has to be converted first. A frame assigned to two sessions is in the
    /// sets of both, and counts once.
    pub fn used_frames(&self) -> Vec<SessionFrame> {
        let mut seen = BTreeSet::new();
        let mut frames: Vec<&SessionFrame> = self
            .active_groups()
            .into_iter()
            .flat_map(|group| &group.frames)
            .collect();
        frames.extend(
            self.bias_indexes
                .iter()
                .flat_map(|&index| &self.sets.bias_sets[index].frames),
        );
        frames.extend(
            self.dark_indexes
                .iter()
                .flat_map(|&index| &self.sets.darks[index].frames),
        );
        frames.extend(
            self.flat_indexes
                .iter()
                .flat_map(|&index| &self.sets.flats[index].frames),
        );
        frames
            .into_iter()
            .filter(|frame| seen.insert(frame.url.clone()))
            .cloned()
            .collect()
    }

    pub fn converts_raw(&self) -> bool {
        self.used_frames()
            .iter()
            .any(|frame| !StackingSession::is_fits(&frame.url))
    }

    // MARK: Names of the runs of a step

    pub fn multiple_filters(&self) -> bool {
        self.light_sets.len() > 1
            || self
                .variant
                .as_ref()
                .is_some_and(|state| state.project_has_filters)
    }

    /// Whether the lights of the groups differ in their exposure time.
    pub fn has_several_exposures(&self) -> bool {
        self.groups
            .iter()
            .map(|group| &group.exposure_label)
            .collect::<BTreeSet<_>>()
            .len()
            > 1
    }

    /// Whether the run removes trails from the lights of this filter: decided from the number of lights in the headers, so the
    /// list of steps shown beforehand and the run agree.
    pub fn removes_trails(&self, set_index: usize, settings: &StackingSettings) -> bool {
        settings.trail_removal == TrailRemoval::Automatic
            && TrailRemovalStep::runs_automatically(self.light_sets[set_index].frames().len())
    }

    /// The lights of a unit, as the plan hands them to the steps.
    pub fn lights_of(&self, set_index: usize) -> Vec<SessionFrame> {
        self.light_sets[set_index].frames()
    }

    /// What tells the steps for one set of lights apart, `None` while there is only one filter.
    pub fn set_label(&self, set_index: usize) -> Option<String> {
        self.multiple_filters().then(|| {
            self.light_sets[set_index]
                .filter
                .clone()
                .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
        })
    }

    /// The filter and, if the lights differ in it, the exposure time of a group: "CL, 180 s". `None` if all lights are alike.
    pub fn calibration_label(&self, group: &LightGroup) -> Option<String> {
        let mut parts = Vec::new();
        if self.multiple_filters() {
            parts.push(
                group
                    .filter
                    .clone()
                    .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string()),
            );
        }
        if self.has_several_exposures()
            || self
                .variant
                .as_ref()
                .is_some_and(|state| state.project_has_exposures)
        {
            parts.push(group.exposure_label.as_deref().map_or_else(
                || StackingSession::NO_EXPOSURE_NAME.to_string(),
                StackingSession::exposure_text_of_label,
            ));
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The calibration of a group, without the masters.
    pub fn calibration_step(&self, group: &LightGroup) -> CalibrationStep {
        let session = self.step_session(group);
        CalibrationStep {
            set: self.calibration_label(group),
            session_title: DisplayOnly(
                session
                    .as_deref()
                    .and_then(|key| self.session_map.title_of_key(key)),
            ),
            log_session: DisplayOnly(
                session
                    .as_deref()
                    .and_then(|key| self.session_map.label_of_key(key)),
            ),
            session,
            tile: group.tile.as_deref().map(|tile| self.step_tile(tile)),
            // A group the variant calibrates like the project does is the project's step, which the variant shares.
            variant: self.variant.as_ref().and_then(|state| {
                state
                    .variant_groups
                    .contains(&group.key())
                    .then(|| state.step_variant.clone())
            }),
            ..CalibrationStep::default()
        }
    }

    pub fn debayer_step(&self, set_index: usize) -> DebayerStep {
        DebayerStep {
            set: self.set_label(set_index),
            variant: self.step_variant().cloned(),
            ..DebayerStep::default()
        }
    }

    pub fn alignment_step(&self, set_index: usize) -> AlignmentStep {
        AlignmentStep {
            set: self.set_label(set_index),
            variant: self.step_variant().cloned(),
            ..AlignmentStep::default()
        }
    }

    pub fn trail_removal_step(&self, set_index: usize) -> TrailRemovalStep {
        TrailRemovalStep {
            set: self.set_label(set_index),
            variant: self.step_variant().cloned(),
            ..TrailRemovalStep::default()
        }
    }

    /// The integration of one filter's lights.
    pub fn integration_step(
        &self,
        set_index: usize,
        settings: &StackingSettings,
    ) -> IntegrationStep {
        IntegrationStep {
            clipping: settings.clipping,
            normalizes: settings.normalizes,
            makes_rejection_map: settings.makes_rejection_map,
            set: self.set_label(set_index),
            variant: self.step_variant().cloned(),
            ..IntegrationStep::default()
        }
    }

    /// The step that builds the master of a set. A set of one session or of several is always told by what it is made for and by
    /// its session(s); a set of All Sessions only where the run builds several of its kind.
    pub fn master_step(
        &self,
        kind: MasterFrameKind,
        set: &FrameSet,
        count: usize,
        label: Option<String>,
    ) -> MasterFrameStep {
        let told = set.session().is_some() || count > 1;
        let session = set.session();
        let mut step = MasterFrameStep::new(kind);
        step.set = if told { label } else { None };
        step.session_title = DisplayOnly(
            session
                .as_deref()
                .and_then(|key| self.session_map.title_of_key(key)),
        );
        step.log_session = DisplayOnly(
            session
                .as_deref()
                .and_then(|key| self.session_map.label_of_key(key)),
        );
        step.session = session;
        step.uses_camera_clock =
            StackingSession::earliest_frame_uses_camera_clock(&set.frames, &self.time_zone);
        step.earliest_date_obs = StackingSession::earliest_date_obs(&set.frames, &self.time_zone);
        // A master the project's own run does not build from exactly these frames (it builds another set under this name, or none: it
        // uses a finished master there) goes to a folder of its own, so a variant never writes where the project's masters are. The
        // same frames are the same master, built once.
        if let Some(state) = &self.variant {
            let frames: Vec<PathBuf> = set.frames.iter().map(|frame| frame.url.clone()).collect();
            if state.project_masters.get(&step.id()) != Some(&frames) {
                step.variant = Some(state.step_variant.clone());
            }
        }
        step
    }

    pub fn bias_step(&self, index: usize) -> MasterFrameStep {
        self.master_step(MasterFrameKind::Bias, &self.sets.bias_sets[index], 1, None)
    }

    /// "180 s" for the dark of an exposure time, `None` while the run uses one dark only.
    pub fn dark_step(&self, index: usize, bias: Option<PathBuf>) -> MasterFrameStep {
        let set = &self.sets.darks[index];
        let label = set.label.as_deref().map_or_else(
            || StackingSession::NO_EXPOSURE_NAME.to_string(),
            StackingSession::exposure_text_of_label,
        );
        self.master_step(
            MasterFrameKind::Dark { bias },
            set,
            self.dark_indexes.len(),
            Some(label),
        )
    }

    /// The filter of a flat, `None` while the run uses one flat only.
    pub fn flat_step(&self, index: usize, bias: Option<PathBuf>) -> MasterFrameStep {
        let set = &self.sets.flats[index];
        let label = set
            .label
            .clone()
            .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
        self.master_step(
            MasterFrameKind::Flat { bias },
            set,
            self.flat_indexes.len(),
            Some(label),
        )
    }

    /// What the screen calls the session of a slot ("20 Apr 2026").
    pub fn title_of(&self, slot: &MasterSlot) -> Option<String> {
        slot.session
            .as_deref()
            .and_then(|key| self.session_map.title_of_key(key))
    }

    /// The step a finished master stands in for, for the log: its name says which master is used as it is.
    pub fn used_step(
        &self,
        kind: MasterFrameKind,
        slot: &MasterSlot,
        count: usize,
    ) -> MasterFrameStep {
        let told = count > 1 || slot.session.is_some();
        let mut step = MasterFrameStep::new(kind);
        step.set = if told { slot.detail() } else { None };
        step.session = slot.session.clone();
        step.session_title = DisplayOnly(self.title_of(slot));
        step.log_session = DisplayOnly(
            slot.session
                .as_deref()
                .and_then(|key| self.session_map.label_of_key(key)),
        );
        step
    }

    /// What goes into the stack of the light set at `index`: its light groups and the calibration each one gets (SIDEREA-112).
    pub fn basis_of_set(&self, index: usize) -> StackBasis {
        let set = &self.light_sets[index];
        StackBasis {
            filter: set.filter.clone(),
            is_only_filter: !self.multiple_filters(),
            groups: self
                .groups
                .iter()
                .filter(|group| group.set_index == index)
                .map(|group| self.calibration_of(group))
                .collect(),
        }
    }

    /// The lights of a group and what they are calibrated with: where each of bias, dark and flat comes from.
    pub fn calibration_of(&self, group: &LightGroup) -> BasisGroup {
        let calibration =
            |source: &Option<Source>, slot: &MasterSlot, sets: &[FrameSet]| match source {
                None => BasisCalibration::None,
                Some(Source::Premade(file)) => {
                    BasisCalibration::Premade(slot.clone(), file.clone())
                }
                Some(Source::Set(position)) => BasisCalibration::Frames(
                    slot.clone(),
                    sets[*position]
                        .frames
                        .iter()
                        .map(|frame| frame.url.clone())
                        .collect(),
                ),
            };
        // The bias a master built from `set` is corrected with, found like the run's `bias_file`.
        let bias_of = |set: Option<&FrameSet>| -> BasisCalibration {
            let Some(set) = set.filter(|set| needs_master(&set.frames)) else {
                return BasisCalibration::None;
            };
            if let Some(position) = self.sets.bias_set_for_sessions(&set.sessions) {
                let slot = MasterSlot::new(
                    MasterKind::Bias,
                    None,
                    self.sets.bias_sets[position].session().as_deref(),
                );
                if let Some(file) = self.premade.files.get(&slot) {
                    return BasisCalibration::Premade(slot, file.clone());
                }
                return BasisCalibration::Frames(
                    slot,
                    self.sets.bias_sets[position]
                        .frames
                        .iter()
                        .map(|frame| frame.url.clone())
                        .collect(),
                );
            }
            let slot = MasterSlot::new(MasterKind::Bias, None, None);
            self.premade
                .files
                .get(&slot)
                .map_or(BasisCalibration::None, |file| {
                    BasisCalibration::Premade(slot.clone(), file.clone())
                })
        };
        let set_of = |source: &Option<Source>, sets: &'_ [FrameSet]| -> Option<usize> {
            match source {
                Some(Source::Set(position)) => Some(*position).filter(|&p| p < sets.len()),
                _ => None,
            }
        };
        BasisGroup {
            session: group.session.clone(),
            filter: group.filter.clone(),
            exposure_label: group.exposure_label.clone(),
            lights: group.frames.iter().map(|frame| frame.url.clone()).collect(),
            bias: calibration(&group.bias, &group.bias_slot, &self.sets.bias_sets),
            dark: calibration(&group.dark, &group.dark_slot, &self.sets.darks),
            flat: calibration(&group.flat, &group.flat_slot, &self.sets.flats),
            flat_bias: bias_of(set_of(&group.flat, &self.sets.flats).map(|i| &self.sets.flats[i])),
            dark_bias: bias_of(set_of(&group.dark, &self.sets.darks).map(|i| &self.sets.darks[i])),
        }
    }

    /// The finished masters of a kind the lights use, once each, with the slot they serve.
    pub fn premade_uses(&self, kind: MasterKind) -> Vec<(MasterSlot, PathBuf)> {
        let mut seen = BTreeSet::new();
        let mut uses = Vec::new();
        for group in &self.groups {
            if let Some(Source::Premade(file)) = group.source(kind)
                && seen.insert(file.clone())
            {
                uses.push((group.slot(kind).clone(), file.clone()));
            }
        }
        uses
    }

    /// Whether the lights of a group are calibrated: there is a master to apply, or hot and cold pixels to correct.
    pub fn calibrates(&self, group: &LightGroup, settings: &StackingSettings) -> bool {
        group.bias.is_some()
            || group.dark.is_some()
            || group.flat.is_some()
            || settings.corrects_cosmetics
    }
}
