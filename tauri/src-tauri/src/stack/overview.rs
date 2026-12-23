//! What the Stack step shows before a run (SIDEREA-259; Swift: `StackStepView`, `StackingSettingsColumn`, `StackingMasters`): the settings of
//! the project, the frames a run takes, the checks, the reason a start is blocked, the masters of every slot and the cache. Everything is
//! computed from a copy of the project, so a run, the Frames step and this view never wait for each other.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stack_core::BayerPattern;
use stack_stacking::calibration_sets::MasterSlot;
use stack_stacking::master_library::{MasterEntry, MasterKind};
use stack_stacking::master_matching::{MasterChoice, MasterSuggestion};
use stack_stacking::mosaic::settings::MosaicLimits;
use stack_stacking::project_masters::MasterOrigin;
use stack_stacking::stacking_checks::WarningSeverity;
use stack_stacking::stacking_pipeline::StackingPipeline;
use stack_stacking::stacking_session::FrameGroup;
use stack_stacking::{
    FrameProject, LightColors, ProjectCache, ProjectFolder, ProjectStackRun, StackStartBlocker,
    StackSummary, StackingSpace,
};

use super::host::Current;
use crate::l10n::{tr, trf};
use crate::monitor::SystemVolumes;

/// The range of the sigma fields (the Swift stepper).
pub const SIGMA_RANGE: (f32, f32) = (0.5, 10.0);

/// What the window changes in the settings column and in the masters block.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SettingsEdit {
    Bayer { value: Option<String> },
    Reference { path: Option<String> },
    LowSigma { value: f32 },
    HighSigma { value: f32 },
    Normalizes { value: bool },
    RejectionMap { value: bool },
    Cosmetics { value: bool },
    AddsMasters { value: bool },
    MirrorsResults { value: bool },
    Mosaic { value: bool },
    SavesDiskSpace { value: bool },
    AcceptMaster { slot: String, id: String },
    DeclineMaster { slot: String },
    ResetMaster { slot: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub bayer_override: Option<String>,
    pub reference: Option<String>,
    pub low_sigma: f32,
    pub high_sigma: f32,
    pub normalizes: bool,
    pub makes_rejection_map: bool,
    pub corrects_cosmetics: bool,
    pub adds_masters_to_library: bool,
    pub mirrors_results: bool,
    pub mosaic: bool,
    pub saves_disk_space: bool,
}

impl SettingsDto {
    fn of(project: &FrameProject) -> SettingsDto {
        let settings = &project.stack_settings;
        SettingsDto {
            bayer_override: settings
                .bayer_override
                .map(|pattern| pattern.as_str().to_string()),
            reference: settings
                .reference
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned()),
            low_sigma: settings.low_sigma,
            high_sigma: settings.high_sigma,
            normalizes: settings.normalizes,
            makes_rejection_map: settings.makes_rejection_map,
            corrects_cosmetics: settings.corrects_cosmetics,
            adds_masters_to_library: settings.adds_masters_to_library,
            mirrors_results: settings.mirrors_results,
            mosaic: settings.mosaic,
            saves_disk_space: settings.saves_disk_space,
        }
    }
}

/// The identity of a master slot in the window: kind, label and session, joined by `|`.
pub fn slot_key(slot: &MasterSlot) -> String {
    format!(
        "{}|{}|{}",
        slot.kind.raw_value(),
        slot.label.as_deref().unwrap_or(""),
        slot.session.as_deref().unwrap_or("")
    )
}

fn parse_slot(key: &str) -> Option<MasterSlot> {
    let mut parts = key.splitn(3, '|');
    let kind = MasterKind::from_raw_value(parts.next()?)?;
    let label = parts.next().filter(|text| !text.is_empty());
    let session = parts.next().filter(|text| !text.is_empty());
    Some(MasterSlot::new(kind, label, session))
}

/// Applies an edit of the settings column or the masters block to the project; returns whether it changed anything.
pub fn apply_edit(project: &mut FrameProject, edit: &SettingsEdit, candidates: &[MasterEntry]) {
    let settings = &mut project.stack_settings;
    match edit {
        SettingsEdit::Bayer { value } => {
            settings.bayer_override = value.as_deref().and_then(BayerPattern::from_fits_value);
        }
        SettingsEdit::Reference { path } => {
            settings.reference = path.as_ref().map(PathBuf::from);
        }
        SettingsEdit::LowSigma { value } => settings.low_sigma = clamp_sigma(*value),
        SettingsEdit::HighSigma { value } => settings.high_sigma = clamp_sigma(*value),
        SettingsEdit::Normalizes { value } => settings.normalizes = *value,
        SettingsEdit::RejectionMap { value } => settings.makes_rejection_map = *value,
        SettingsEdit::Cosmetics { value } => settings.corrects_cosmetics = *value,
        SettingsEdit::AddsMasters { value } => settings.adds_masters_to_library = *value,
        SettingsEdit::MirrorsResults { value } => settings.mirrors_results = *value,
        SettingsEdit::Mosaic { value } => settings.mosaic = *value,
        SettingsEdit::SavesDiskSpace { value } => settings.saves_disk_space = *value,
        SettingsEdit::AcceptMaster { slot, id } => {
            if let (Some(slot), Some(master)) = (
                parse_slot(slot),
                candidates.iter().find(|entry| &entry.id == id),
            ) {
                project.accept(master, &slot);
            }
        }
        SettingsEdit::DeclineMaster { slot } => {
            if let Some(slot) = parse_slot(slot) {
                project.decline_master(&slot);
            }
        }
        SettingsEdit::ResetMaster { slot } => {
            if let Some(slot) = parse_slot(slot) {
                project.reset_master_choice(&slot);
            }
        }
    }
}

fn clamp_sigma(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(SIGMA_RANGE.0, SIGMA_RANGE.1)
    } else {
        SIGMA_RANGE.0
    }
}

/// The name Undo shows for an edit of the masters block (the settings column has no Undo).
pub fn undo_name(edit: &SettingsEdit) -> Option<&'static str> {
    match edit {
        SettingsEdit::AcceptMaster { .. }
        | SettingsEdit::DeclineMaster { .. }
        | SettingsEdit::ResetMaster { .. } => Some("Change Master"),
        _ => None,
    }
}

// MARK: Overview

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupDto {
    pub group: &'static str,
    pub title: String,
    pub count: usize,
    pub excluded: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterDto {
    pub filter: Option<String>,
    pub lights: usize,
    pub exposure: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatDto {
    /// "bayer", "mono" or "rgb".
    pub colors: &'static str,
    pub pattern: Option<String>,
    pub size: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryDto {
    pub groups: Vec<GroupDto>,
    pub filters: Vec<FilterDto>,
    pub sessions: usize,
    pub format: Option<FormatDto>,
    pub stacked_count: usize,
    pub excluded_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckDto {
    pub severity: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockerDto {
    pub reason: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MasterRowDto {
    pub key: String,
    pub kind: &'static str,
    pub title: String,
    /// "accepted", "declined", "proposed", "noFit" or "none".
    pub state: &'static str,
    pub master_id: Option<String>,
    pub master_name: Option<String>,
    /// "project" or "library".
    pub origin: Option<&'static str>,
    /// Why an accepted master no longer fits.
    pub misfit: Option<String>,
    /// Why a proposed master fits, or the note of "no fit".
    pub reasons: Option<String>,
    pub details: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltMasterDto {
    pub key: String,
    pub title: String,
    /// The name the master gets when the field stays empty (the day its frames were captured).
    pub placeholder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheDto {
    pub stacking: i64,
    pub history: i64,
    pub analysis: i64,
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LightDto {
    pub path: String,
    pub name: String,
}

/// A row of the read-only session overview: what each night has and where its calibration comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRowDto {
    pub title: String,
    pub lights: Vec<String>,
    pub flats: Vec<CellDto>,
    pub darks: Vec<CellDto>,
    pub bias: Option<CellDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellDto {
    pub text: String,
    pub warns: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDto {
    pub project_name: String,
    pub revision: u64,
    pub settings: SettingsDto,
    pub summary: SummaryDto,
    pub checks: Vec<CheckDto>,
    /// Why Start is disabled; `None` when a run can start.
    pub blocker: Option<BlockerDto>,
    pub masters: Vec<MasterRowDto>,
    pub built_masters: Vec<BuiltMasterDto>,
    pub sessions: Vec<SessionRowDto>,
    pub cache: CacheDto,
    pub lights: Vec<LightDto>,
    /// The run builds masters only: there are no lights, only calibration frames that need a master.
    pub masters_only: bool,
    pub variants: usize,
    pub folder: String,
}

/// What the overview needs besides the project.
pub struct OverviewInput<'a> {
    pub current: &'a Current,
    /// The master library's folder; `None` for none.
    pub library_folder: Option<&'a Path>,
    pub is_running: bool,
    pub is_importing: bool,
    /// The first error of the mosaic checks, when the mosaic mode is on (`MosaicOverview::blocking_message`).
    pub mosaic_error: Option<String>,
}

fn candidates_of(folder: &ProjectFolder, library_folder: Option<&Path>) -> Vec<MasterEntry> {
    let library = ProjectStackRun::library(library_folder);
    ProjectStackRun::candidate_masters(Some(folder), &library).unwrap_or_default()
}

/// The overview of the project as it is now.
pub fn overview(input: &OverviewInput<'_>) -> OverviewDto {
    let Current {
        folder,
        project,
        revision,
        ..
    } = input.current;
    let summary = StackSummary::of(project, project.stack_settings.bayer_override);
    let stacked = project.stacked_session();
    let candidates = candidates_of(folder, input.library_folder);
    let library = ProjectStackRun::library(input.library_folder);
    let settings = ProjectStackRun::settings(
        project,
        Some(folder),
        Some(&library),
        &BTreeMap::new(),
        None,
        None,
        MosaicLimits::default(),
    );
    let has_work = StackingPipeline::has_work(&stacked, &settings);
    let blocker = StackStartBlocker::reason(
        input.is_running,
        input.is_importing,
        summary.stacked_count(),
        has_work,
        input.mosaic_error.as_deref(),
    )
    .map(|blocker| BlockerDto {
        reason: blocker.raw_value(),
        message: blocker.message(),
    });

    // The disk warning comes first, like in the Swift list: it decides whether the run can finish at all.
    let mut checks: Vec<CheckDto> = Vec::new();
    if let Some(space) = StackingSpace::check(&stacked, &settings, &SystemVolumes) {
        checks.push(check_of(space.severity, space.message));
    }
    checks.extend(
        ProjectStackRun::warnings(project, Some(folder))
            .into_iter()
            .map(|warning| check_of(warning.severity, warning.message)),
    );

    let suggestions = project.master_suggestions(&candidates);
    let masters = suggestions
        .iter()
        .map(|suggestion| master_row(project, suggestion, &candidates))
        .collect();
    let accepted = project.accepted_master_slots();
    let built = StackingPipeline::built_master_slots(&stacked, &accepted);
    let defaults = stacked.built_master_names(&built, &BTreeMap::new());
    let built_masters = built
        .iter()
        .map(|slot| BuiltMasterDto {
            key: slot_key(slot),
            title: stacked.title_of_slot(slot),
            placeholder: defaults.get(slot).cloned(),
        })
        .collect();

    let sizes = ProjectCache::new(folder.cache_url()).sizes();
    OverviewDto {
        project_name: project.name.clone(),
        revision: *revision,
        settings: SettingsDto::of(project),
        summary: summary_of(&summary),
        checks,
        blocker,
        masters,
        built_masters,
        sessions: session_rows(project),
        cache: CacheDto {
            stacking: sizes.stacking,
            history: sizes.history,
            analysis: sizes.analysis,
            total: sizes.total(),
        },
        lights: stacked[FrameGroup::Lights]
            .iter()
            .map(|frame| LightDto {
                path: frame.url.to_string_lossy().into_owned(),
                name: frame
                    .url
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            })
            .collect(),
        masters_only: stacked.builds_masters_only(),
        variants: project.variants.len(),
        folder: folder.url.to_string_lossy().into_owned(),
    }
}

fn check_of(severity: WarningSeverity, message: String) -> CheckDto {
    CheckDto {
        severity: severity.raw_value(),
        message,
    }
}

fn summary_of(summary: &StackSummary) -> SummaryDto {
    SummaryDto {
        groups: summary
            .groups
            .iter()
            .map(|line| GroupDto {
                group: line.group.raw_value(),
                title: line.group.title(),
                count: line.count,
                excluded: line.excluded,
            })
            .collect(),
        filters: summary
            .filters
            .iter()
            .map(|line| FilterDto {
                filter: line.filter.clone(),
                lights: line.lights,
                exposure: line.exposure_text(),
            })
            .collect(),
        sessions: summary.sessions,
        format: summary.format.map(|format| {
            let (colors, pattern) = match format.colors {
                LightColors::Bayer(pattern) => ("bayer", Some(pattern.as_str().to_uppercase())),
                LightColors::Mono => ("mono", None),
                LightColors::Rgb => ("rgb", None),
            };
            FormatDto {
                colors,
                pattern,
                size: format.size_text(),
            }
        }),
        stacked_count: summary.stacked_count(),
        excluded_count: summary.excluded_count(),
    }
}

fn session_rows(project: &FrameProject) -> Vec<SessionRowDto> {
    let cell = |cell: &stack_stacking::session_calibration::OverviewCell| CellDto {
        text: cell.text.clone(),
        warns: cell.warns,
    };
    project
        .session_overview()
        .rows
        .iter()
        .map(|row| SessionRowDto {
            title: row.title.clone(),
            lights: row.lights.clone(),
            flats: row.flats.iter().map(cell).collect(),
            darks: row.darks.iter().map(cell).collect(),
            bias: row.bias.as_ref().map(cell),
        })
        .collect()
}

/// The state of one master slot (Swift: `MasterPanelRow`).
fn master_row(
    project: &FrameProject,
    suggestion: &MasterSuggestion,
    candidates: &[MasterEntry],
) -> MasterRowDto {
    let slot = &suggestion.slot;
    let stacked = project.stacked_session();
    let mut row = MasterRowDto {
        key: slot_key(slot),
        kind: slot.kind.raw_value(),
        title: stacked.title_of_slot(slot),
        state: "none",
        master_id: None,
        master_name: None,
        origin: None,
        misfit: None,
        reasons: None,
        details: None,
    };
    // An accepted master that left the project folder and the library counts as undecided (`suggestion.choice` already says so).
    match &suggestion.choice {
        Some(MasterChoice::Accepted(id)) => {
            let entry = suggestion
                .assigned
                .as_ref()
                .map(|assigned| &assigned.entry)
                .or_else(|| candidates.iter().find(|entry| &entry.id == id));
            let failures: Vec<String> = suggestion
                .assigned
                .as_ref()
                .map(|assigned| {
                    assigned
                        .failures()
                        .iter()
                        .map(|reason| reason.message.clone())
                        .collect()
                })
                .unwrap_or_default();
            row.state = "accepted";
            row.master_id = Some(id.clone());
            row.master_name = Some(entry.map_or_else(|| id.clone(), |entry| entry.name.clone()));
            row.origin = Some(
                match entry.map_or(MasterOrigin::Library, |entry| entry.origin) {
                    MasterOrigin::Project => "project",
                    MasterOrigin::Library => "library",
                },
            );
            if !failures.is_empty() {
                row.misfit = Some(trf("Does not fit the lights: %@", &[&failures.join("; ")]));
            }
        }
        Some(MasterChoice::Declined) => row.state = "declined",
        None => {
            if let Some(proposal) = suggestion.proposal() {
                // What was compared and found equal, else what was not compared.
                let compared: Vec<&str> = proposal
                    .reasons
                    .iter()
                    .filter(|reason| {
                        reason.outcome != stack_stacking::master_matching::MatchOutcome::NotCompared
                    })
                    .map(|reason| reason.message.as_str())
                    .collect();
                let all: Vec<&str> = proposal
                    .reasons
                    .iter()
                    .map(|reason| reason.message.as_str())
                    .collect();
                row.state = "proposed";
                row.master_id = Some(proposal.entry.id.clone());
                row.master_name = Some(proposal.entry.name.clone());
                row.origin = Some(match proposal.entry.origin {
                    MasterOrigin::Project => "project",
                    MasterOrigin::Library => "library",
                });
                row.reasons =
                    Some(if compared.is_empty() { all } else { compared }.join(" \u{B7} "));
            } else if !suggestion.rejected.is_empty() {
                row.state = "noFit";
                row.reasons = Some(tr("No master from the project or the library fits"));
                row.details = Some(
                    suggestion
                        .rejected
                        .iter()
                        .take(5)
                        .map(|rejected| {
                            let reasons: Vec<String> = rejected
                                .failures()
                                .iter()
                                .map(|reason| reason.message.clone())
                                .collect();
                            format!("{}: {}", rejected.entry.name, reasons.join("; "))
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
        }
    }
    row
}

/// The slots the window typed names for, keyed back to slots (a key that names no slot is dropped).
pub fn typed_names(names: &BTreeMap<String, String>) -> BTreeMap<MasterSlot, String> {
    names
        .iter()
        .filter_map(|(key, text)| parse_slot(key).map(|slot| (slot, text.clone())))
        .collect()
}

/// Used by the tests and the run: the lights a reference can be chosen from.
pub fn light_paths(project: &FrameProject) -> BTreeSet<PathBuf> {
    project.stacked_session()[FrameGroup::Lights]
        .iter()
        .map(|frame| frame.url.clone())
        .collect()
}
