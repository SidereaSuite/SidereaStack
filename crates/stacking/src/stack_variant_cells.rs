//! Swift: `StackVariantCells.swift` (SIDEREA-159): what the dialog "Stack Variants..." shows, decided in the library so every front
//! end offers the same cells, choices and words: the cells of the calibration matrix a variant can change, what it can take in
//! each, and what a variant does (the effects of a run, the count of its changes). The views only draw it.

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};

use crate::calibration_matrix::{CalibrationMatrix, Cell, CellId, Column, Origin};
use crate::calibration_sets::FrameSet;
use crate::frame_project::FrameProject;
use crate::master_library::{MasterKind, MasterLibraryError};
use crate::master_matching::MasterSuggestion;
use crate::pipeline_variants::VariantEffect;
use crate::project_masters::ProjectMasters;
use crate::sessions::CaptureScope;
use crate::stack_variant::{StackVariant, Uuid, VariantChoice, VariantSlot};
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::stacking_settings::StackingSettings;

impl VariantChoice {
    /// A text that stands for the choice where a view needs an id (a menu tag): the same choice always has the same one.
    pub fn stable_id(&self) -> String {
        match self {
            VariantChoice::Project => "project".to_string(),
            VariantChoice::Frames { session, label } => format!(
                "frames|{}|{}",
                session.as_deref().unwrap_or(""),
                label.as_deref().unwrap_or("")
            ),
            VariantChoice::Master(id) => format!("master|{id}"),
            VariantChoice::None => "none".to_string(),
        }
    }
}

/// One thing a stack variant can do with a cell of the calibration matrix: the choice it stores and the words for the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantOption {
    pub choice: VariantChoice,
    pub title: String,
    /// "28 frames" for a set of frames; empty for the others.
    pub detail: String,
}

impl VariantOption {
    pub fn id(&self) -> String {
        self.choice.stable_id()
    }
}

/// A cell of the calibration matrix as the variants dialog shows it: the session of the lights, the calibration they need, what the
/// project uses now, and everything a variant can take instead. Built from the matrix, the project's frame sets and the masters
/// that fit.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantCellRow {
    pub id: CellId,
    pub slot: VariantSlot,
    pub session_title: String,
    pub column_title: String,
    /// What the project uses now ("28 frames"), as the matrix says it.
    pub project_text: String,
    /// Frames of the project that fit the cell, one entry per set of sessions they are assigned to.
    pub frames: Vec<VariantOption>,
    /// Finished masters of the project and the library that fit the cell.
    pub masters: Vec<VariantOption>,
    /// "Without flat", "Without dark", "Without bias".
    pub none: VariantOption,
}

impl VariantCellRow {
    /// Everything a variant can take, in the order of the menu.
    pub fn options(&self) -> Vec<&VariantOption> {
        self.frames
            .iter()
            .chain(&self.masters)
            .chain(std::iter::once(&self.none))
            .collect()
    }

    /// The words for a choice of this cell, also for one that is no longer on offer (a master that left the library).
    pub fn title_of(&self, choice: &VariantChoice) -> String {
        match choice {
            VariantChoice::Project => tr("As in Project"),
            VariantChoice::None => self.none.title.clone(),
            VariantChoice::Frames { .. } | VariantChoice::Master(_) => self
                .options()
                .into_iter()
                .find(|option| &option.choice == choice)
                .map_or_else(|| tr("Unavailable"), |option| option.title.clone()),
        }
    }

    /// The id of the menu entry that stands for the variant's choice: "project", the id of an option, or "unavailable" for a choice
    /// that is not on offer any more.
    pub fn selection_id_of(&self, choice: &VariantChoice) -> String {
        if choice == &VariantChoice::Project {
            return VariantChoice::Project.stable_id();
        }
        self.options()
            .into_iter()
            .find(|option| &option.choice == choice)
            .map_or_else(|| "unavailable".to_string(), VariantOption::id)
    }

    /// The choice a menu entry stands for; `fallback` when it names none (the entry of an unavailable choice).
    pub fn choice_for_selection(&self, id: &str, fallback: VariantChoice) -> VariantChoice {
        if id == VariantChoice::Project.stable_id() {
            return VariantChoice::Project;
        }
        self.options()
            .into_iter()
            .find(|option| option.id() == id)
            .map_or(fallback, |option| option.choice.clone())
    }

    /// The cells a variant can change: every cell of the calibration matrix that a session of the lights needs, in the matrix's order
    /// (the session, then flat, dark and bias). A session that is left out of the stack has none.
    pub fn rows(
        matrix: &CalibrationMatrix,
        project: &FrameProject,
        suggestions: &[MasterSuggestion],
    ) -> Vec<VariantCellRow> {
        let sets = project.stacked_session().frame_sets();
        let mut rows = Vec::new();
        for row in matrix.rows.iter().filter(|row| !row.is_excluded) {
            for (index, column) in matrix.columns.iter().enumerate() {
                let Some(cell) = row.cells.get(index) else {
                    continue;
                };
                let Some(slot) = matrix.variant_slot_of(cell) else {
                    continue;
                };
                rows.push(VariantCellRow {
                    id: cell.id.clone(),
                    slot,
                    session_title: row.title.clone(),
                    column_title: column.title.clone(),
                    project_text: cell.text.clone(),
                    frames: Self::frame_options(column, &sets, project),
                    masters: Self::master_options(cell.slot.as_ref(), suggestions),
                    none: VariantOption {
                        choice: VariantChoice::None,
                        title: Self::none_title(column.kind).to_string(),
                        detail: String::new(),
                    },
                });
            }
        }
        rows
    }

    fn none_title(kind: MasterKind) -> String {
        match kind {
            MasterKind::Flat => tr("Without flat"),
            MasterKind::Dark => tr("Without dark"),
            MasterKind::Bias => tr("Without bias"),
        }
    }

    /// The frames of the project of this kind, one entry per set (the same filter or exposure time, the same sessions), told apart by
    /// the sessions they are assigned to. A flat column offers the flats of its filter only; darks and bias of any set.
    fn frame_options(
        column: &Column,
        sets: &crate::calibration_sets::FrameSets,
        project: &FrameProject,
    ) -> Vec<VariantOption> {
        let list: Vec<&FrameSet> = match column.kind {
            MasterKind::Flat => sets
                .flats
                .iter()
                .filter(|set| {
                    StackingSession::same_filter(set.label.as_deref(), column.label.as_deref())
                })
                .collect(),
            MasterKind::Dark => sets.darks.iter().collect(),
            MasterKind::Bias => sets.bias_sets.iter().collect(),
        };
        let mut seen = BTreeSet::new();
        let mut options = Vec::new();
        for set in list {
            // A flat is looked up by the cell's own filter, a dark by its exposure label, so the choice names no label for a flat.
            let label = if column.kind == MasterKind::Flat {
                None
            } else {
                set.label.clone()
            };
            let option = VariantOption {
                choice: VariantChoice::Frames {
                    session: set.session(),
                    label,
                },
                title: Self::frames_title(set, column.kind, project),
                detail: CalibrationMatrix::frame_count(set.frames.len()),
            };
            if seen.insert(option.id()) {
                options.push(option);
            }
        }
        options
    }

    fn frames_title(set: &FrameSet, kind: MasterKind, project: &FrameProject) -> String {
        let scope = project.title_of(&CaptureScope::new(set.sessions.iter().cloned().collect()));
        let what = match kind {
            MasterKind::Flat => FrameGroup::Flats.title().to_string(),
            MasterKind::Dark => set.label.as_deref().map_or_else(
                || FrameGroup::Darks.title().to_string(),
                |label| {
                    format!(
                        "{} {}",
                        FrameGroup::Darks.title(),
                        StackingSession::exposure_text_of_label(label)
                    )
                },
            ),
            MasterKind::Bias => FrameGroup::Bias.title().to_string(),
        };
        trf("%1$@ · %2$@", &[&what, &scope])
    }

    fn master_options(
        slot: Option<&crate::calibration_sets::MasterSlot>,
        suggestions: &[MasterSuggestion],
    ) -> Vec<VariantOption> {
        let Some(slot) = slot else {
            return Vec::new();
        };
        let Some(suggestion) = suggestions
            .iter()
            .find(|suggestion| &suggestion.slot == slot)
        else {
            return Vec::new();
        };
        suggestion
            .matches
            .iter()
            .map(|found| VariantOption {
                choice: VariantChoice::Master(found.entry.id.clone()),
                title: found.entry.origin.named(&found.entry.name),
                detail: String::new(),
            })
            .collect()
    }
}

// MARK: - The cells of the matrix

impl CalibrationMatrix {
    /// The cell as a cell of a stack variant: the kind and label of its column and the session of its lights (`None` while the
    /// project counts as one session). `None` for a cell no light needs.
    pub fn variant_slot_of(&self, cell: &Cell) -> Option<VariantSlot> {
        if cell.origin == Origin::NotNeeded {
            return None;
        }
        let column = self
            .columns
            .iter()
            .find(|column| column.id == cell.id.column)?;
        Some(VariantSlot::new(
            column.kind,
            column.label.as_deref(),
            if self.is_one_session {
                None
            } else {
                Some(cell.id.session.as_str())
            },
        ))
    }

    /// Every cell a variant can change: the cells a session of the stack needs.
    pub fn variant_slots(&self) -> BTreeSet<VariantSlot> {
        self.rows
            .iter()
            .filter(|row| !row.is_excluded)
            .flat_map(|row| {
                row.cells
                    .iter()
                    .filter_map(|cell| self.variant_slot_of(cell))
            })
            .collect()
    }
}

// MARK: - The sessions of a variant

/// A session as the dialog offers it to a variant: the lights it can stack (SIDEREA-225).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantSessionRow {
    /// The `CaptureSession::id`.
    pub id: String,
    pub title: String,
    /// The lights of the session that are not excluded one by one: what a variant that chooses it stacks.
    pub light_count: usize,
    /// The project leaves the session out ("Remove from Stack"): a variant has it off until it chooses it.
    pub is_excluded_in_project: bool,
}

impl VariantSessionRow {
    /// "36 frames".
    pub fn light_count_text(&self) -> String {
        CalibrationMatrix::frame_count(self.light_count)
    }
}

impl FrameProject {
    /// Adds a variant for every session that has lights, the ones the project leaves out too (SIDEREA-225): "Only 20 Apr 2026" stacks
    /// the lights of that session alone, switched on, so one run makes a stack per session next to the project's own. A name a variant
    /// has already gets the next number ("Only 20 Apr 2026 2"). Returns the variants added, in the order of the sessions. English only;
    /// the app translates "Only %@" (SIDEREA-252).
    pub fn add_variants_per_session(&mut self) -> Vec<StackVariant> {
        let mut added: Vec<StackVariant> = Vec::new();
        for row in self.variant_session_rows() {
            if row.light_count == 0 {
                continue;
            }
            let base = trf("Only %@", &[&row.title]);
            let mut name = base.clone();
            let mut number = 2;
            while self.variants.iter().any(|variant| variant.name == name) {
                name = format!("{base} {number}");
                number += 1;
            }
            let variant = StackVariant::from_parts(
                Uuid::generate(),
                name,
                true,
                [],
                Some(BTreeSet::from([row.id.clone()])),
            );
            self.variants.push(variant.clone());
            added.push(variant);
        }
        added
    }
}

impl FrameProject {
    /// Every session with lights, in the order of the session list, the ones the project leaves out included.
    pub fn variant_session_rows(&self) -> Vec<VariantSessionRow> {
        let scopes = self.capture_scope_map();
        let mut lights: BTreeMap<String, usize> = BTreeMap::new();
        for frame in self.session.frames_of(FrameGroup::Lights) {
            let Some(id) = scopes
                .get(&frame.url)
                .and_then(CaptureScope::single_session)
            else {
                continue;
            };
            *lights.entry(id.to_string()).or_default() +=
                usize::from(!self.is_excluded(&frame.url));
        }
        self.session_list_with(&scopes)
            .into_iter()
            .filter_map(|record| {
                lights.get(&record.id).map(|&count| VariantSessionRow {
                    id: record.id.clone(),
                    title: record.title(),
                    light_count: count,
                    is_excluded_in_project: self.is_session_excluded(&record.id),
                })
            })
            .collect()
    }

    /// The sessions a variant stacks: its own choice, else the sessions the project stacks.
    pub fn light_sessions_of(&self, variant: &StackVariant) -> BTreeSet<String> {
        variant.light_sessions().cloned().unwrap_or_else(|| {
            self.variant_session_rows()
                .into_iter()
                .filter(|row| !row.is_excluded_in_project)
                .map(|row| row.id)
                .collect()
        })
    }

    /// The variant with the lights of a session switched on or off. A choice that ends up as the project's own sessions is no choice.
    pub fn variant_stacking(
        &self,
        variant: &StackVariant,
        is_stacked: bool,
        session: &str,
    ) -> StackVariant {
        let mut chosen = self.light_sessions_of(variant);
        if is_stacked {
            chosen.insert(session.to_string());
        } else {
            chosen.remove(session);
        }
        let mut copy = variant.clone();
        let projects: BTreeSet<String> = self
            .variant_session_rows()
            .into_iter()
            .filter(|row| !row.is_excluded_in_project)
            .map(|row| row.id)
            .collect();
        copy.set_light_sessions(if chosen == projects {
            None
        } else {
            Some(chosen)
        });
        copy
    }
}

// MARK: - What a variant does

impl StackVariant {
    /// The cells the variant changes that the project no longer has (a session or filter that left the project, a flat nobody needs
    /// any more). A run ignores them; the dialog says so and offers to clear them.
    pub fn orphaned_slots(&self, matrix: &CalibrationMatrix) -> Vec<VariantSlot> {
        let present = matrix.variant_slots();
        // `choices` is ordered like the slots, which is the order the dialog lists them in.
        self.choices()
            .keys()
            .filter(|slot| {
                // A cell of all sessions is present while any session has the cell.
                if slot.session.is_none() {
                    !present
                        .iter()
                        .any(|other| other.kind == slot.kind && other.label == slot.label)
                } else {
                    !present.contains(*slot)
                }
            })
            .cloned()
            .collect()
    }

    /// How many things the variant changes in the project as it is now: the cells of `choices` without the orphaned ones, and the
    /// choice of sessions as one.
    pub fn change_count(&self, matrix: &CalibrationMatrix) -> usize {
        self.choices().len() - self.orphaned_slots(matrix).len()
            + usize::from(self.light_sessions().is_some())
    }

    /// The sessions the variant chooses that the project no longer has (a session that was deleted or merged away, or has no lights
    /// any more). A run ignores them; the dialog says so and offers to clear them.
    pub fn orphaned_sessions(&self, matrix: &CalibrationMatrix) -> Vec<String> {
        let Some(chosen) = self.light_sessions() else {
            return Vec::new();
        };
        let present: BTreeSet<&str> = matrix.rows.iter().map(|row| row.id.as_str()).collect();
        chosen
            .iter()
            .filter(|id| !present.contains(id.as_str()))
            .cloned()
            .collect()
    }

    /// The variant without the choices for these cells and without these sessions (the choice of sessions is the project's again
    /// when none is left of them).
    pub fn clearing(&self, slots: &[VariantSlot], sessions: &[String]) -> StackVariant {
        let mut copy = self.clone();
        for slot in slots {
            copy.set_choice(VariantChoice::Project, slot.clone());
        }
        if let Some(chosen) = self.light_sessions()
            && !sessions.is_empty()
        {
            let rest: BTreeSet<String> = chosen
                .iter()
                .filter(|id| !sessions.contains(id))
                .cloned()
                .collect();
            copy.set_light_sessions(if rest.is_empty() { None } else { Some(rest) });
        }
        copy
    }

    /// "No changes", "2 changes", and "· not stacked" where `effect` says a run would not stack the variant although it has changes.
    pub fn summary(&self, matrix: &CalibrationMatrix, effect: Option<&VariantEffect>) -> String {
        let count = self.change_count(matrix);
        let changes = match count {
            0 => tr("No changes"),
            1 => tr("1 change"),
            _ => trf("%lld changes", &[&count]),
        };
        match effect {
            Some(effect) if count > 0 && !effect.changes => trf("%@ · not stacked", &[&changes]),
            _ => changes,
        }
    }
}

impl FrameProject {
    /// What each variant of the project would do in a run, by variant id, from the headers alone (`StackingPipeline::variant_effects`).
    /// Every variant counts, switched on or not: the note tells what switching it on would do. Empty for a mosaic and without
    /// variants; errors with what reading the master library errors with.
    pub fn variant_effects(
        &self,
        library: &crate::master_library::MasterLibrary,
        project_masters: Option<&ProjectMasters>,
    ) -> Result<BTreeMap<Uuid, VariantEffect>, MasterLibraryError> {
        if self.variants.is_empty() || self.stack_settings.mosaic {
            return Ok(BTreeMap::new());
        }
        let mut all = self.clone();
        for variant in &mut all.variants {
            variant.stacks = true;
        }
        let mut settings = self.stack_settings.applied_to(&StackingSettings::default());
        settings.project_masters = project_masters.cloned();
        settings.variants = all.variant_runs(library, project_masters)?;
        settings.premade_masters = self.premade_masters(library, project_masters)?;
        let mut found = BTreeMap::new();
        for effect in StackingPipeline::variant_effects(&self.stacked_session(), &settings) {
            found.entry(effect.variant.id.clone()).or_insert(effect);
        }
        Ok(found)
    }
}
