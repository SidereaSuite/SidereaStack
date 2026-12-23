//! The stack variants dialog (SIDEREA-259; Swift: `StackVariantsSheet`, SIDEREA-159, SIDEREA-225): other calibration of the same lights
//! that a run stacks along with the project's own, to compare. The variants, their cells, what a run would do with them and the edits
//! are the core's (`StackVariant`, `VariantCellRow`, `FrameProject::variant_effects`); this lists them for the window and applies what
//! the window chooses.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use stack_stacking::calibration_matrix::CalibrationMatrix;
use stack_stacking::stack_variant::{StackVariant, Uuid, VariantSlot};
use stack_stacking::stack_variant_cells::VariantCellRow;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::{FrameProject, ProjectStackRun};

use super::host::Current;
use crate::l10n::{tr, trf};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionDto {
    pub id: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellDto {
    /// Where the cell's slot is, for the edit: kind, label and session.
    pub slot: String,
    pub session_title: String,
    pub column_title: String,
    pub project_text: String,
    pub options: Vec<OptionDto>,
    /// The id of the option the variant has chosen ("project" for "As in Project").
    pub selected: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionChoiceDto {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub is_excluded_in_project: bool,
    pub chosen: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantDto {
    pub id: String,
    pub name: String,
    /// The variant is switched on: a run stacks it.
    pub stacks: bool,
    pub summary: String,
    pub cells: Vec<CellDto>,
    /// What a run would do with it: the filters it makes a result for, or why it adds nothing.
    pub notes: Vec<String>,
    /// Cells and sessions the variant changes that the project no longer has.
    pub orphans: usize,
    /// Sessions the variant stacks; `None` is the project's own choice.
    pub sessions: Vec<SessionChoiceDto>,
    pub has_own_sessions: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantsDto {
    pub variants: Vec<VariantDto>,
    /// The project counts as one session, so "One Variant per Session" has nothing to do.
    pub can_split_by_session: bool,
    /// The mosaic mode has no variants.
    pub is_mosaic: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum VariantEdit {
    Add,
    AddPerSession,
    Delete {
        id: String,
    },
    Rename {
        id: String,
        name: String,
    },
    Stacks {
        id: String,
        value: bool,
    },
    Choose {
        id: String,
        slot: String,
        option: String,
    },
    ChooseSession {
        id: String,
        session: String,
        value: bool,
    },
    ResetSessions {
        id: String,
    },
    ClearOrphans {
        id: String,
    },
}

pub fn slot_text(slot: &VariantSlot) -> String {
    format!(
        "{}|{}|{}",
        slot.kind.raw_value(),
        slot.label.as_deref().unwrap_or(""),
        slot.session.as_deref().unwrap_or("")
    )
}

fn parse_slot(text: &str) -> Option<VariantSlot> {
    let mut parts = text.splitn(3, '|');
    let kind = stack_stacking::master_library::MasterKind::from_raw_value(parts.next()?)?;
    let label = parts.next().filter(|part| !part.is_empty());
    let session = parts.next().filter(|part| !part.is_empty());
    Some(VariantSlot::new(kind, label, session))
}

fn option_dto(option: &stack_stacking::stack_variant_cells::VariantOption) -> OptionDto {
    OptionDto {
        id: option.id(),
        title: option.title.clone(),
        detail: option.detail.clone(),
    }
}

/// What the choices of a variant are made against: the calibration matrix and its cells, read from the files of the project and the
/// library. Made before an edit, outside the project's lock; `apply` only reads it.
pub struct Prepared {
    pub matrix: CalibrationMatrix,
    rows: Vec<VariantCellRow>,
}

pub fn prepare(current: &Current, library_folder: Option<&Path>) -> Prepared {
    let (folder, project) = (&current.folder, &current.project);
    let library = ProjectStackRun::library(library_folder);
    let candidates = ProjectStackRun::candidate_masters(Some(folder), &library).unwrap_or_default();
    let matrix = project.calibration_matrix(
        &candidates,
        &ProjectStackRun::warnings(project, Some(folder)),
        &|session, premade| StackingPipeline::built_master_slots(session, premade),
    );
    let suggestions = project.master_suggestions(&candidates);
    let rows = VariantCellRow::rows(&matrix, project, &suggestions);
    Prepared { matrix, rows }
}

/// What "Use This Variant" could not take over (Swift: `VariantAdoption`), as texts the window shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdoptionDto {
    /// "Flat CL · 20 Apr 2026": the cells the project cannot express.
    pub unadopted: Vec<String>,
    /// The calibration frames that were excluded so another session does not pick them up, by file name.
    pub excluded: Vec<String>,
    /// The sessions whose place in the stack could not be taken over, by title.
    pub unadopted_sessions: Vec<String>,
}

impl AdoptionDto {
    pub fn of(adoption: &stack_stacking::VariantAdoption) -> AdoptionDto {
        let project = &adoption.project;
        AdoptionDto {
            unadopted: adoption
                .unadopted
                .iter()
                .map(|slot| {
                    let session = slot.session.as_ref().map(|id| {
                        project.title_of(&stack_stacking::CaptureScope::session(id.clone()))
                    });
                    slot.master_slot().title_with_session(session.as_deref())
                })
                .collect(),
            excluded: adoption
                .excluded
                .iter()
                .map(|path| {
                    path.file_name()
                        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
                })
                .collect(),
            unadopted_sessions: adoption
                .unadopted_sessions
                .iter()
                .map(|id| project.title_of(&stack_stacking::CaptureScope::session(id.clone())))
                .collect(),
        }
    }
}

/// What the strip of a result window needs to know about the variant the result is of.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantTagDto {
    pub id: String,
    pub name: String,
    /// The project's calibration is this variant's (adopted, and Undo has not taken it back).
    pub adopted: bool,
    /// There are results of other variants of the run to discard.
    pub has_others: bool,
}

/// The variant "Try as Variant…" made and the cell it came from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TriedVariant {
    pub id: String,
    pub slot: String,
}

/// The slot of the matrix cell (session `session`, column `column`) as a cell of a variant, `None` for a cell no light needs.
pub fn slot_of_cell(prepared: &Prepared, session: &str, column: &str) -> Option<VariantSlot> {
    let cell = prepared
        .matrix
        .rows
        .iter()
        .find(|row| row.id == session)?
        .cells
        .iter()
        .find(|cell| cell.id.column == column)?;
    prepared.matrix.variant_slot_of(cell)
}

/// The dialog's state for the project as it is.
pub fn dialog(current: &Current, library_folder: Option<&Path>) -> VariantsDto {
    let folder = &current.folder;
    let project = &current.project;
    let library = ProjectStackRun::library(library_folder);
    let Prepared { matrix, rows } = prepare(current, library_folder);
    let masters = Some(folder.masters());
    let effects = project
        .variant_effects(&library, masters.as_ref())
        .unwrap_or_default();
    let session_rows = project.variant_session_rows();
    let variants = project
        .variants
        .iter()
        .map(|variant| {
            let effect = effects.get(&variant.id);
            let mut notes = Vec::new();
            if effect.is_none() && variant.is_empty() {
                notes.push(tr("This variant changes nothing yet. Choose another calibration for a cell below."));
            }
            if let Some(effect) = effect {
                if effect.changes {
                    let filters: Vec<String> = effect
                        .filters
                        .iter()
                        .map(|filter| filter.clone().unwrap_or_else(|| tr("No filter")))
                        .collect();
                    notes.push(trf("A run stacks this variant and makes a result for: %@", &[&filters.join(", ")]));
                    if !effect.without_lights.is_empty() {
                        let missing: Vec<String> = effect
                            .without_lights
                            .iter()
                            .map(|filter| filter.clone().unwrap_or_else(|| tr("No filter")))
                            .collect();
                        notes.push(trf("This variant has no lights for: %@", &[&missing.join(", ")]));
                    }
                } else {
                    notes.push(tr("This variant changes nothing for these lights yet, so a run does not stack it. Choose another calibration for a cell below."));
                }
            }
            let chosen = project.light_sessions_of(variant);
            VariantDto {
                id: variant.id.as_str().to_string(),
                name: variant.name.clone(),
                stacks: variant.stacks,
                summary: variant.summary(&matrix, effect),
                cells: rows
                    .iter()
                    .map(|row| {
                        let choice = variant.choice(&row.slot);
                        CellDto {
                            slot: slot_text(&row.slot),
                            session_title: row.session_title.clone(),
                            column_title: row.column_title.clone(),
                            project_text: row.project_text.clone(),
                            options: std::iter::once(OptionDto {
                                id: "project".to_string(),
                                title: tr("As in Project"),
                                detail: row.project_text.clone(),
                            })
                            .chain(row.options().into_iter().map(option_dto))
                            .collect(),
                            selected: row.selection_id_of(&choice),
                        }
                    })
                    .collect(),
                notes,
                orphans: variant.orphaned_slots(&matrix).len() + variant.orphaned_sessions(&matrix).len(),
                sessions: session_rows
                    .iter()
                    .map(|row| SessionChoiceDto {
                        id: row.id.clone(),
                        title: row.title.clone(),
                        summary: row.light_count_text(),
                        is_excluded_in_project: row.is_excluded_in_project,
                        chosen: chosen.contains(&row.id),
                    })
                    .collect(),
                has_own_sessions: variant.light_sessions().is_some(),
            }
        })
        .collect();
    VariantsDto {
        variants,
        can_split_by_session: session_rows.len() > 1,
        is_mosaic: project.stack_settings.mosaic,
    }
}

/// Applies an edit of the dialog. `rows` are the cells the choices refer to (read again, so a stale option id changes nothing).
pub fn apply(project: &mut FrameProject, edit: &VariantEdit, prepared: &Prepared) {
    let Prepared { matrix, rows } = prepared;
    let position = |project: &FrameProject, id: &str| {
        project
            .variants
            .iter()
            .position(|variant| variant.id.as_str() == id)
    };
    match edit {
        VariantEdit::Add => {
            // A blank name becomes "Variant <next number>" (the core's default).
            project.add_variant("");
        }
        VariantEdit::AddPerSession => {
            project.add_variants_per_session();
        }
        VariantEdit::Delete { id } => project.variants.retain(|variant| variant.id.as_str() != id),
        VariantEdit::Rename { id, name } => {
            if let Some(index) = position(project, id) {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    project.variants[index].name = trimmed.to_string();
                }
            }
        }
        VariantEdit::Stacks { id, value } => {
            if let Some(index) = position(project, id) {
                project.variants[index].stacks = *value;
            }
        }
        VariantEdit::Choose { id, slot, option } => {
            let (Some(index), Some(slot)) = (position(project, id), parse_slot(slot)) else {
                return;
            };
            let Some(row) = rows.iter().find(|row| row.slot == slot) else {
                return;
            };
            let current = project.variants[index].choice(&slot);
            let choice = row.choice_for_selection(option, current);
            project.variants[index].set_choice(choice, slot);
        }
        VariantEdit::ChooseSession { id, session, value } => {
            let Some(index) = position(project, id) else {
                return;
            };
            let mut chosen: BTreeSet<String> = project.light_sessions_of(&project.variants[index]);
            if *value {
                chosen.insert(session.clone());
            } else {
                chosen.remove(session);
            }
            project.variants[index].set_light_sessions(Some(chosen));
        }
        VariantEdit::ResetSessions { id } => {
            if let Some(index) = position(project, id) {
                project.variants[index].set_light_sessions(None);
            }
        }
        VariantEdit::ClearOrphans { id } => {
            let Some(index) = position(project, id) else {
                return;
            };
            let variant: &StackVariant = &project.variants[index];
            let cleared = variant.clearing(
                &variant.orphaned_slots(matrix),
                &variant.orphaned_sessions(matrix),
            );
            project.variants[index] = cleared;
        }
    }
}

/// Used by the tests: the id of the first variant.
pub fn first_variant_id(project: &FrameProject) -> Option<Uuid> {
    project.variants.first().map(|variant| variant.id.clone())
}
