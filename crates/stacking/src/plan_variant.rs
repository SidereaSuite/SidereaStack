//! Swift: the stack-variant half of `StackingPipeline.Plan` (SIDEREA-159, SIDEREA-225). The plan of a variant is the project's plan
//! with the calibration the variant chose for each light group; only the units whose calibration (or whose lights) differ from the
//! project's run again (`Plan::active_unit_indexes`), the rest is the project's own steps, which the variant shares.
//!
//! A unit is one run of the per-light steps. Without the mosaic (SIDEREA-255) a unit is a light set, so a unit's index is its set's
//! index (`LightGroup::set_index`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::calibration_sets::{FrameSet, MasterSlot};
use crate::master_library::MasterKind;
use crate::pipeline_plan::{LightGroup, Plan, Source};
use crate::stack_variant::{StackVariantRun, VariantChoice, VariantSlot};
use crate::stacking_session::StackingSession;
use crate::step::{StackingStep, StepVariant};

/// A light group by what the lights are, whatever they are calibrated with (Swift: `GroupKey`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GroupKey {
    pub session: Option<String>,
    pub filter: Option<String>,
    pub exposure_label: Option<String>,
}

/// What makes a plan the plan of a stack variant (Swift: the properties of `Plan` under "Stack variant").
#[derive(Debug, Clone)]
pub struct VariantState {
    /// Its tag and title go into the ids and names of the steps the variant runs on its own.
    pub step_variant: StepVariant,
    /// The variant's cells that found nothing to apply (a master that is gone, a set of frames that does not exist): the project's
    /// calibration stands there.
    pub unmet_choices: Vec<VariantSlot>,
    /// Whether the project's plan has several filters / exposure times: the variant's lights are named as the project's are.
    pub project_has_filters: bool,
    pub project_has_exposures: bool,
    /// The groups whose calibration differs from the project's, and so the ones whose calibrate step is the variant's own.
    pub variant_groups: BTreeSet<GroupKey>,
    /// The units (indexes into the light sets) a variant runs: those with a group that differs. `None` until the plan has compared
    /// itself with the project's.
    pub active_units: Option<BTreeSet<usize>>,
    /// The project's master steps by id with the frames they are built from: a variant's master step of the same id and other
    /// frames gets a folder of its own, one with the same frames is the project's step.
    pub project_masters: BTreeMap<String, Vec<PathBuf>>,
    /// The finished master files the project's own plan uses, which a variant's run does not announce again.
    pub project_premades: BTreeSet<PathBuf>,
}

impl LightGroup {
    /// What tells a group apart from the others of the same lights: the key a stack variant's group is compared with the project's by.
    pub fn key(&self) -> GroupKey {
        GroupKey {
            session: self.session.clone(),
            filter: self.filter.clone(),
            exposure_label: self.exposure_label.clone(),
        }
    }

    fn set_source(&mut self, kind: MasterKind, source: Option<Source>, slot: Option<MasterSlot>) {
        match kind {
            MasterKind::Bias => {
                self.bias = source;
                self.bias_slot = slot.unwrap_or_else(|| self.bias_slot.clone());
            }
            MasterKind::Dark => {
                self.dark = source;
                self.dark_slot = slot.unwrap_or_else(|| self.dark_slot.clone());
            }
            MasterKind::Flat => {
                self.flat = source;
                self.flat_slot = slot.unwrap_or_else(|| self.flat_slot.clone());
            }
        }
    }
}

impl Plan {
    /// The plan of a stack variant: the project's groups with the variant's calibration, and `baseline` (the project's own plan) tells
    /// which groups differ; only the units with such a group run.
    pub fn for_variant(
        session: &StackingSession,
        settings: &crate::stacking_settings::StackingSettings,
        run: &StackVariantRun,
        baseline: &Plan,
    ) -> Plan {
        Plan::build(session, settings, Some((run, baseline)))
    }

    /// The tag and title of the variant this plan is for; `None` in the project's own plan.
    pub fn step_variant(&self) -> Option<&StepVariant> {
        self.variant.as_ref().map(|state| &state.step_variant)
    }

    /// The cells of the variant that found nothing to apply.
    pub fn unmet_choices(&self) -> &[VariantSlot] {
        self.variant
            .as_ref()
            .map_or(&[], |state| state.unmet_choices.as_slice())
    }

    /// The units this plan runs, `None` for the project's plan, which runs all.
    pub fn active_units(&self) -> Option<&BTreeSet<usize>> {
        self.variant
            .as_ref()
            .and_then(|state| state.active_units.as_ref())
    }

    /// The groups this plan runs: all, or those of the units a variant runs.
    pub fn active_groups(&self) -> Vec<&LightGroup> {
        match self.active_units() {
            None => self.groups.iter().collect(),
            Some(units) => self
                .groups
                .iter()
                .filter(|group| units.contains(&self.unit_index_of(group)))
                .collect(),
        }
    }

    /// The units this plan runs, as indexes into the light sets.
    pub fn active_unit_indexes(&self) -> Vec<usize> {
        match self.active_units() {
            None => (0..self.light_sets.len()).collect(),
            Some(units) => (0..self.light_sets.len())
                .filter(|index| units.contains(index))
                .collect(),
        }
    }

    /// The unit the lights of a group are stacked in (a variant never has tiles, so this is the group's light set).
    pub fn unit_index_of(&self, group: &LightGroup) -> usize {
        self.unit_position(group)
    }

    /// The variant's plan has a stack of its own: some unit differs from the project's.
    pub fn variant_runs_anything(&self) -> bool {
        self.active_units().is_some_and(|units| !units.is_empty())
    }

    /// The built masters of the plan by step id, with the frames each is built from.
    pub fn built_master_frames(&self) -> BTreeMap<String, Vec<PathBuf>> {
        let urls = |set: &FrameSet| set.frames.iter().map(|frame| frame.url.clone()).collect();
        let mut result = BTreeMap::new();
        for index in self.built_bias_indexes() {
            result.insert(
                self.bias_step(index).id(),
                urls(&self.sets.bias_sets[index]),
            );
        }
        for index in self.built_dark_indexes() {
            result.insert(
                self.dark_step(index, None).id(),
                urls(&self.sets.darks[index]),
            );
        }
        for index in self.built_flat_indexes() {
            result.insert(
                self.flat_step(index, None).id(),
                urls(&self.sets.flats[index]),
            );
        }
        result
    }

    /// The set of calibration frames a `VariantChoice::Frames` names for a group: the one of this kind and label that is assigned to
    /// exactly that session (`None`: to All Sessions), else one of a set of sessions the session is in.
    pub fn variant_set(
        &self,
        kind: MasterKind,
        session: Option<&str>,
        label: Option<&str>,
        group: &LightGroup,
    ) -> Option<usize> {
        let find = |list: &[FrameSet], fits: &dyn Fn(&FrameSet) -> bool| -> Option<usize> {
            let exact = list
                .iter()
                .position(|set| fits(set) && set.session().as_deref() == session);
            if exact.is_some() || session.is_none() {
                return exact;
            }
            list.iter().position(|set| {
                fits(set) && set.sessions.iter().any(|id| Some(id.as_str()) == session)
            })
        };
        match kind {
            MasterKind::Bias => find(&self.sets.bias_sets, &|_| true),
            MasterKind::Flat => {
                let wanted = label.or(group.filter.as_deref());
                find(&self.sets.flats, &|set| {
                    StackingSession::same_filter(set.label.as_deref(), wanted)
                })
            }
            MasterKind::Dark => match label {
                Some(label) => find(&self.sets.darks, &|set| set.label.as_deref() == Some(label)),
                None => self.sets.dark_set_only_in(group.exposure, session),
            },
        }
    }

    /// Gives each group the calibration the variant chose for it, where it chose any. A cell that finds nothing (the master is gone,
    /// the session has no such frames) is noted in `unmet_choices` and leaves the project's calibration standing.
    pub(crate) fn apply_variant(&mut self, run: &StackVariantRun) {
        let mut unmet: Vec<VariantSlot> = Vec::new();
        for index in 0..self.groups.len() {
            for kind in [MasterKind::Bias, MasterKind::Dark, MasterKind::Flat] {
                let group = self.groups[index].clone();
                let label = match kind {
                    MasterKind::Bias => None,
                    MasterKind::Dark => group.exposure_label.as_deref(),
                    MasterKind::Flat => group.filter.as_deref(),
                };
                // The cell of the group's session beats the one of all sessions.
                let cell = [
                    VariantSlot::new(kind, label, group.session.as_deref()),
                    VariantSlot::new(kind, label, None),
                ]
                .into_iter()
                .find(|slot| run.variant.choices().contains_key(slot));
                let Some(cell) = cell else { continue };
                let choice = run.variant.choice(&cell);
                let mut note_unmet = |cell: &VariantSlot| {
                    if !unmet.contains(cell) {
                        unmet.push(cell.clone());
                    }
                };
                match choice {
                    VariantChoice::Project => {}
                    VariantChoice::None => self.groups[index].set_source(kind, None, None),
                    VariantChoice::Master(_) => match run.masters.get(&cell) {
                        Some(url) => self.groups[index].set_source(
                            kind,
                            Some(Source::Premade(url.clone())),
                            None,
                        ),
                        None => note_unmet(&cell),
                    },
                    VariantChoice::Frames {
                        session,
                        label: set_label,
                    } => match self.variant_set(
                        kind,
                        session.as_deref(),
                        set_label.as_deref(),
                        &group,
                    ) {
                        Some(found) => {
                            let set = match kind {
                                MasterKind::Bias => &self.sets.bias_sets[found],
                                MasterKind::Dark => &self.sets.darks[found],
                                MasterKind::Flat => &self.sets.flats[found],
                            };
                            let slot_label = if kind == MasterKind::Dark {
                                set.label.as_deref()
                            } else {
                                group.filter.as_deref()
                            };
                            let slot = MasterSlot::new(kind, slot_label, set.session().as_deref());
                            self.groups[index].set_source(
                                kind,
                                Some(Source::Set(found)),
                                Some(slot),
                            );
                        }
                        None => note_unmet(&cell),
                    },
                }
            }
        }
        if let Some(state) = self.variant.as_mut() {
            state.unmet_choices = unmet;
        }
    }

    /// Compares the groups with the project's: those with other calibration (other frames, another master, none) are the variant's
    /// own. With `owns_active_units` (Save Disk Space, where the debayer deletes the calibrated frames it has read) every group of a
    /// unit the variant runs is calibrated again under the variant's tag: the project's calibrated frames of the groups that did not
    /// change are gone by then.
    pub(crate) fn mark_deviations(&mut self, baseline: &Plan, owns_active_units: bool) {
        let project_masters = baseline.built_master_frames();
        let project_premades: BTreeSet<PathBuf> = baseline
            .groups
            .iter()
            .flat_map(|group| [&group.bias, &group.dark, &group.flat])
            .filter_map(|source| match source {
                Some(Source::Premade(file)) => Some(file.clone()),
                _ => None,
            })
            .collect();
        let project: BTreeMap<GroupKey, _> = baseline
            .groups
            .iter()
            .map(|group| (group.key(), baseline.calibration_of(group)))
            .collect();
        let mut variant_groups: BTreeSet<GroupKey> = BTreeSet::new();
        let mut units: BTreeSet<usize> = BTreeSet::new();
        for group in &self.groups {
            if project.get(&group.key()) != Some(&self.calibration_of(group)) {
                variant_groups.insert(group.key());
                units.insert(self.unit_index_of(group));
            }
        }
        // A filter that has other light groups than the project's (a session left out or put in, SIDEREA-225) is a stack of its own
        // whatever its calibration is: it is aligned, trail-cleaned and integrated for the variant. The groups it shares with the
        // project stay the project's calibration steps.
        for (index, set) in self.light_sets.iter().enumerate() {
            let mine: BTreeSet<GroupKey> = self
                .groups
                .iter()
                .filter(|group| self.unit_index_of(group) == index)
                .map(LightGroup::key)
                .collect();
            let theirs: BTreeSet<GroupKey> = baseline
                .groups
                .iter()
                .filter(|group| {
                    StackingSession::same_filter(
                        baseline.light_sets[group.set_index].filter.as_deref(),
                        set.filter.as_deref(),
                    )
                })
                .map(LightGroup::key)
                .collect();
            if mine != theirs {
                units.insert(index);
            }
        }
        if owns_active_units {
            for group in &self.groups {
                if units.contains(&self.unit_index_of(group)) {
                    variant_groups.insert(group.key());
                }
            }
        }
        if let Some(state) = self.variant.as_mut() {
            state.project_masters = project_masters;
            state.project_premades = project_premades;
            state.variant_groups = variant_groups;
            state.active_units = Some(units);
        }
        self.choose_masters();
    }
}

impl VariantState {
    pub(crate) fn new(run: &StackVariantRun, baseline: &Plan) -> VariantState {
        VariantState {
            step_variant: StepVariant {
                tag: run.variant.tag(),
                title: run.variant.name.clone(),
            },
            unmet_choices: Vec::new(),
            // A variant is told in the words of the project: a filter that is one of several in the project is named so in the variant's
            // steps and results too, even where the variant has lights of it alone.
            project_has_filters: baseline.multiple_filters(),
            project_has_exposures: baseline.has_several_exposures(),
            variant_groups: BTreeSet::new(),
            active_units: None,
            project_masters: BTreeMap::new(),
            project_premades: BTreeSet::new(),
        }
    }
}
