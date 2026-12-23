//! Swift: `StackVariantAdoption.swift` (SIDEREA-159, SIDEREA-225). "Use This Variant": the variant's calibration becomes the project's
//! assignment, with the very changes the user would make by hand in the Sessions and Calibration window (`FrameProject::choose`,
//! `set_runs_without_flat`, `accept`): value in, value out, so the project's Undo takes it back. The sessions a variant stacks become
//! the project's too, with the edits of "Remove from Stack" and "Back into Stack" (`set_session_excluded`), first, so the calibration
//! is then adopted for the lights the project stacks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::calibration_sets::{FrameSet, MasterSlot};
use crate::frame_project::FrameProject;
use crate::master_library::MasterKind;
use crate::master_matching::{MasterChoice, PremadeMasters};
use crate::pipeline_plan::{LightGroup, Plan, Source};
use crate::plan_variant::GroupKey;
use crate::sessions::CaptureScope;
use crate::stack_basis::BasisCalibration;
use crate::stack_variant::{StackVariant, StackVariantRun, VariantChoice, VariantSlot};
use crate::stacking_session::FrameGroup;
use crate::stacking_settings::StackingSettings;

/// What adopting a variant made of the project (Swift: `FrameProject.VariantAdoption`).
#[derive(Debug, Clone, PartialEq)]
pub struct VariantAdoption {
    /// The project with the variant's calibration as its assignment, and every variant's `stacks` switched off.
    pub project: FrameProject,
    /// The cells of the variant the project cannot express: a dark or bias the lights run without (the project has no such setting: a
    /// dark or bias that exists is used), frames of a project that counts as one session (there is no session to assign them to), and
    /// every cell whose edit would have changed the calibration of lights the variant does not touch (a dark of another exposure time
    /// loses against a dark of All Sessions that fits the lights, frames of All Sessions cannot be taken away from the other
    /// sessions). They stay as they were; the variant keeps its own choice there.
    pub unadopted: Vec<VariantSlot>,
    /// Calibration frames that were excluded from the stack because the session gave them up and every way of freeing them would have
    /// handed them to another session (they would have become frames of All Sessions). Include them again in the Frames step.
    pub excluded: Vec<PathBuf>,
    /// The sessions whose place in the stack could not be adopted (SIDEREA-225): the project then does not stack the variant's lights,
    /// so the sessions stay as they were (empty when all could be).
    pub unadopted_sessions: Vec<String>,
}

/// What each light group is calibrated with, by where the frames or the master come from (not by the slot's name).
type Calibrations = BTreeMap<GroupKey, [Vec<String>; 3]>;

impl FrameProject {
    /// The project with this variant's choices as its assignment, and all variants switched off (the results of the run are compared,
    /// one is kept, nothing is stacked again by accident).
    ///
    /// Each cell becomes the edits the user would make by hand in the Sessions and Calibration window, and is kept only if the
    /// project's real plan then calibrates every light group exactly as the variant's plan does: the cell's own groups as the variant
    /// says, all other groups as the project did before. What cannot be had that way is left out and listed in `unadopted`.
    ///
    /// - A finished master (`Master`) is accepted for the slot the lights take now.
    /// - `None` for a flat lets the lights of that session and filter run without one.
    /// - `Frames` takes the lights' session out of the frames they use now and puts it on the frames of the named set. Frames the
    ///   session leaves that were its alone would become All Sessions' frames and be taken by every session without frames of its own;
    ///   where that changes another session they are excluded instead (`excluded`).
    /// - For `Master`, `None` and `Frames` the finished master the slot has accepted is declined: a finished master beats frames in a
    ///   run.
    ///
    /// A variant of this project that no longer exists changes nothing but the switches.
    ///
    /// The sessions the variant chooses (`StackVariant::light_sessions`) are adopted first: each session with lights that it does not
    /// choose is removed from the stack and each it chooses is put back, one edit like the session menu's. They are kept only if the
    /// project then stacks the very lights the variant does (`unadopted_sessions` otherwise); the cells are adopted for the project as
    /// that leaves it.
    pub fn adopting(&self, variant: &StackVariant) -> VariantAdoption {
        // The sessions come first: the project's lights are the variant's before any cell is looked at.
        let mut base = self.clone();
        let mut unadopted_sessions: Vec<String> = Vec::new();
        if let Some(wanted) = variant.light_sessions() {
            let rows = self.variant_session_rows();
            for row in &rows {
                base.set_session_excluded(&row.id, !wanted.contains(&row.id));
            }
            let lights = |plan: &Plan| -> BTreeSet<PathBuf> {
                plan.groups
                    .iter()
                    .flat_map(|group| group.frames.iter().map(|frame| frame.url.clone()))
                    .collect()
            };
            let expected = lights(&Plan::new(
                &self.stacked_session_with_light_sessions(wanted),
                &StackingSettings::default(),
            ));
            if lights(&Plan::new(
                &base.stacked_session(),
                &StackingSettings::default(),
            )) != expected
            {
                unadopted_sessions = rows
                    .iter()
                    .filter(|row| {
                        base.is_session_excluded(&row.id) != self.is_session_excluded(&row.id)
                    })
                    .map(|row| row.id.clone())
                    .collect();
                base = self.clone();
            }
        }
        // A cell of the one session that is left is a cell of no session once the project tells no sessions apart any more.
        let (variant, originals) = if variant.light_sessions().is_none() {
            (variant.clone(), BTreeMap::new())
        } else {
            self.translated(variant, &base)
        };
        let mut project = base.clone();
        let mut unadopted: Vec<VariantSlot> = Vec::new();
        let mut excluded: Vec<PathBuf> = Vec::new();
        let mut accepted =
            StackVariant::from_parts(variant.id.clone(), variant.name.clone(), false, [], None);
        // Frames are looked up in the plan without finished masters (a master would hide the set the lights would take); the groups
        // and their slots come from the plan with them, which is what a run sees.
        let frames_plan = Plan::new(&base.stacked_session(), &StackingSettings::default());
        let baseline = Plan::new(&base.stacked_session(), &base.stacked_settings());

        // `choices()` is a map in the order of the slots.
        for (cell, choice) in variant.choices() {
            let groups: Vec<&LightGroup> = baseline
                .groups
                .iter()
                .filter(|group| {
                    Self::variant_cell(group, cell.kind, &variant).as_ref() == Some(cell)
                })
                .collect();
            let mut trial = accepted.clone();
            trial.set_choice(choice.clone(), cell.clone());
            let expected = Self::calibrations_of(&Self::variant_plan(&base, &trial));
            // `Frames` first leaves the frames the session has, which another session may then pick up: the second try excludes them.
            let attempts: &[bool] = if matches!(choice, VariantChoice::Frames { .. }) {
                &[false, true]
            } else {
                &[false]
            };
            let mut done = false;
            for &excludes_freed in attempts {
                let Some((edited, freed)) = Self::edit(
                    &project,
                    cell,
                    choice,
                    &groups,
                    &frames_plan,
                    excludes_freed,
                ) else {
                    continue;
                };
                let result = Plan::new(&edited.stacked_session(), &edited.stacked_settings());
                if Self::calibrations_of(&result) != expected {
                    continue;
                }
                project = edited;
                excluded.extend(freed);
                accepted = trial;
                done = true;
                break;
            }
            if !done && !groups.is_empty() {
                unadopted.push(originals.get(cell).cloned().unwrap_or_else(|| cell.clone()));
            }
        }
        project.variants = self
            .variants
            .iter()
            .map(|variant| {
                let mut copy = variant.clone();
                copy.stacks = false;
                copy
            })
            .collect();
        VariantAdoption {
            project,
            unadopted,
            excluded,
            unadopted_sessions,
        }
    }

    /// The variant's cells as they are cells of `adopted`, the project with the variant's sessions: where `adopted` tells no sessions
    /// apart (one is left) while this project did, the cells of that session are cells of no session, and those of the others are
    /// gone. The second value says which cell of the variant each translated one is.
    fn translated(
        &self,
        variant: &StackVariant,
        adopted: &FrameProject,
    ) -> (StackVariant, BTreeMap<VariantSlot, VariantSlot>) {
        if !adopted.stacked_session().session_map.is_empty()
            || self.stacked_session().session_map.is_empty()
        {
            return (variant.clone(), BTreeMap::new());
        }
        let scopes = adopted.capture_scope_map();
        let sole: BTreeSet<String> = adopted
            .stacked_session()
            .frames_of(FrameGroup::Lights)
            .iter()
            .filter_map(|frame| {
                scopes
                    .get(&frame.url)
                    .and_then(CaptureScope::single_session)
                    .map(str::to_string)
            })
            .collect();
        let mut result =
            StackVariant::from_parts(variant.id.clone(), variant.name.clone(), false, [], None);
        let mut originals: BTreeMap<VariantSlot, VariantSlot> = BTreeMap::new();
        // The cells of no session first: one of the session beats them, as in a plan.
        for (slot, choice) in variant.choices() {
            if slot.session.is_none() {
                result.set_choice(choice.clone(), slot.clone());
                originals.insert(slot.clone(), slot.clone());
            }
        }
        for (slot, choice) in variant.choices() {
            let Some(session) = &slot.session else {
                continue;
            };
            if sole.len() != 1 || !sole.contains(session) {
                continue;
            }
            let translated = VariantSlot::new(slot.kind, slot.label.as_deref(), None);
            result.set_choice(choice.clone(), translated.clone());
            originals.insert(translated, slot.clone());
        }
        (result, originals)
    }

    /// The cell of the variant that decides a group's calibration of this kind: the cell of the group's session beats the one of all
    /// sessions.
    fn variant_cell(
        group: &LightGroup,
        kind: MasterKind,
        variant: &StackVariant,
    ) -> Option<VariantSlot> {
        let label = match kind {
            MasterKind::Bias => None,
            MasterKind::Dark => group.exposure_label.as_deref(),
            MasterKind::Flat => group.filter.as_deref(),
        };
        [
            VariantSlot::new(kind, label, group.session.as_deref()),
            VariantSlot::new(kind, label, None),
        ]
        .into_iter()
        .find(|slot| variant.choices().contains_key(slot))
    }

    /// The project's finished masters as the plan sees them: every accepted master is there, under a stand-in file named by its id.
    /// Two plans (the variant's and the adopted project's) compare equal where they use the same masters.
    fn stacked_settings(&self) -> StackingSettings {
        let mut files: BTreeMap<MasterSlot, PathBuf> = BTreeMap::new();
        for slot in self.master_slots() {
            if let Some(MasterChoice::Accepted(id)) = self.master_choice(&slot) {
                files.insert(slot, Self::stand_in_for_master(&id));
            }
        }
        StackingSettings {
            premade_masters: PremadeMasters::new(files),
            ..StackingSettings::default()
        }
    }

    fn stand_in_for_master(id: &str) -> PathBuf {
        PathBuf::from(format!("/stand-in-masters/{id}"))
    }

    /// The plan of `variant` over `project`, with its finished masters standing in.
    fn variant_plan(project: &FrameProject, variant: &StackVariant) -> Plan {
        let settings = project.stacked_settings();
        let masters: BTreeMap<VariantSlot, PathBuf> = variant
            .choices()
            .iter()
            .filter_map(|(slot, choice)| match choice {
                VariantChoice::Master(id) => Some((slot.clone(), Self::stand_in_for_master(id))),
                _ => None,
            })
            .collect();
        let session = project.stacked_session();
        let run = StackVariantRun {
            variant: variant.clone(),
            masters,
            session: None,
        };
        Plan::for_variant(&session, &settings, &run, &Plan::new(&session, &settings))
    }

    /// What each light group is calibrated with, by where the frames or the master come from (not by the slot's name). The bias a built
    /// flat or dark is corrected with is left out: a set that is shared by two sessions after the adoption is corrected with the bias
    /// the project's rule picks for the pair (`FrameSets::bias_set_for_sessions`), which may differ from the one the variant's plan
    /// took, and no edit of the assignment can change that.
    fn calibrations_of(plan: &Plan) -> Calibrations {
        fn signature(calibration: &BasisCalibration) -> Vec<String> {
            match calibration {
                BasisCalibration::None => Vec::new(),
                BasisCalibration::Frames(_, urls) => urls
                    .iter()
                    .map(|url| url.to_string_lossy().into_owned())
                    .collect(),
                BasisCalibration::Premade(_, url) => {
                    vec!["master".to_string(), url.to_string_lossy().into_owned()]
                }
            }
        }
        let mut result = Calibrations::new();
        for group in &plan.groups {
            let found = plan.calibration_of(group);
            result.entry(group.key()).or_insert([
                signature(&found.bias),
                signature(&found.dark),
                signature(&found.flat),
            ]);
        }
        result
    }

    /// The edits for one cell: the project with them made, and the frames excluded; `None` where the project cannot express the
    /// choice.
    fn edit(
        base: &FrameProject,
        cell: &VariantSlot,
        choice: &VariantChoice,
        groups: &[&LightGroup],
        frames_plan: &Plan,
        excludes_freed: bool,
    ) -> Option<(FrameProject, Vec<PathBuf>)> {
        let mut project = base.clone();
        let mut excluded: Vec<PathBuf> = Vec::new();
        fn decline_master(project: &mut FrameProject, slot: &MasterSlot) {
            if let Some(MasterChoice::Accepted(_)) = project.master_choice(slot) {
                project.decline_master(slot);
            }
        }
        let frame_set = |index: usize, kind: MasterKind| -> &FrameSet {
            match kind {
                MasterKind::Bias => &frames_plan.sets.bias_sets[index],
                MasterKind::Dark => &frames_plan.sets.darks[index],
                MasterKind::Flat => &frames_plan.sets.flats[index],
            }
        };
        let frames_of = |index: usize, kind: MasterKind| -> BTreeSet<PathBuf> {
            frame_set(index, kind)
                .frames
                .iter()
                .map(|frame| frame.url.clone())
                .collect()
        };
        for group in groups {
            let slot = group.slot(cell.kind);
            match choice {
                VariantChoice::Project => {}
                VariantChoice::Master(id) => {
                    project.set_choice(Some(MasterChoice::Accepted(id.clone())), slot);
                }
                VariantChoice::None => {
                    // The session of the lights also where the project tells no sessions apart (one is left): the choice counts there
                    // too.
                    let lights = group.frames.first().and_then(|frame| {
                        project
                            .scope_of_url(&frame.url)
                            .and_then(|scope| scope.single_session().map(str::to_string))
                    });
                    let session = group.session.clone().or(lights);
                    let (true, Some(session)) = (cell.kind == MasterKind::Flat, session) else {
                        return None;
                    };
                    project.set_runs_without_flat(true, group.filter.as_deref(), &session);
                    decline_master(&mut project, slot);
                }
                VariantChoice::Frames {
                    session: from,
                    label: set_label,
                } => {
                    let lights = group.session.as_deref()?;
                    let own = frames_plan
                        .groups
                        .iter()
                        .find(|candidate| candidate.key() == group.key())?;
                    let target = frames_plan.variant_set(
                        cell.kind,
                        from.as_deref(),
                        set_label.as_deref(),
                        own,
                    )?;
                    decline_master(&mut project, slot);
                    let mut current: BTreeSet<PathBuf> = BTreeSet::new();
                    if let Some(Source::Set(index)) = own.source(cell.kind) {
                        current = frames_of(*index, cell.kind);
                    }
                    let wanted = frames_of(target, cell.kind);
                    if current == wanted {
                        continue;
                    }
                    let in_session = |project: &FrameProject, url: &Path| {
                        project
                            .scope_of_url(url)
                            .is_some_and(|scope| scope.contains(lights))
                    };
                    let carrying: BTreeSet<PathBuf> = current
                        .iter()
                        .filter(|url| in_session(&project, url))
                        .cloned()
                        .collect();
                    if excludes_freed {
                        let alone: BTreeSet<PathBuf> = carrying
                            .iter()
                            .filter(|url| {
                                project.scope_of_url(url) == Some(CaptureScope::session(lights))
                            })
                            .cloned()
                            .collect();
                        project.set_excluded(&alone, true);
                        excluded.extend(alone.iter().cloned());
                        if !carrying.is_empty() && carrying != alone {
                            let rest: BTreeSet<PathBuf> =
                                carrying.difference(&alone).cloned().collect();
                            project.choose(lights, &rest);
                        }
                    } else if !carrying.is_empty() {
                        project.choose(lights, &carrying);
                    }
                    // The frames of All Sessions stay where they are: the session simply stops having frames of its own and takes them.
                    let is_shared = frame_set(target, cell.kind).session().is_none();
                    if !is_shared && !wanted.iter().all(|url| in_session(&project, url)) {
                        project.choose(lights, &wanted);
                    }
                }
            }
        }
        Some((project, excluded))
    }
}
