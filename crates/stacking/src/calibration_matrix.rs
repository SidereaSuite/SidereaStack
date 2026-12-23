//! The window "Sessions and Calibration" (Swift: `CalibrationMatrix.swift`, SIDEREA-107). Rows are the sessions of the lights,
//! columns what they are calibrated with — a flat per filter of the lights, a dark per exposure time, the bias — and every cell says
//! where its frames come from. Everything the window shows and every change it offers is decided here, from the project and the
//! masters, so a front end gets the same matrix; the app only draws it and forwards the actions to the project.
//!
//! There is one answer to "what does this session's light group get": `FrameSets::calibration` (the same call the pipeline's plan
//! and `StackingSession::master_slots` make) and `FrameSets::origin`. `SessionOverview`, the compact summary in the Stack step,
//! asks them too.

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::calibration_sets::{CalibrationCellState, FrameSet, FrameSets, MasterSlot};
use crate::frame_project::FrameProject;
use crate::master_library::{MasterEntry, MasterKind, is_master};
use crate::master_matching::{MasterChoice, MasterSuggestion, MatchOutcome};
use crate::master_naming::MasterNaming;
use crate::project_masters::MasterOrigin;
use crate::session_calibration::SessionMap;
use crate::session_editing::FlatOverrideKey;
use crate::sessions::CaptureScope;
use crate::stacking_checks::{StackingWarning, WarningSeverity};
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::time::CaptureTime;

/// Where the frames of a cell come from (Swift: `CalibrationMatrix.Origin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Frames of this session alone (the frames of All Sessions in a stack that counts as one session).
    Own,
    /// Frames assigned to this session and to others.
    Shared,
    /// Frames of All Sessions that this session uses.
    AllSessions,
    /// The session has lights that need a master and nothing provides it, although frames of that kind exist in the project.
    Missing,
    /// There are no frames of that kind in the whole project (an OSC stack without bias): a choice, not a mistake.
    NoneInProject,
    /// The user chose to run without a flat.
    WithoutFlat,
    /// The session has no lights of this filter or exposure time (the bias: no lights at all).
    NotNeeded,
}

impl Origin {
    /// Swift: `allCases`.
    pub const ALL: [Origin; 7] = [
        Origin::Own,
        Origin::Shared,
        Origin::AllSessions,
        Origin::Missing,
        Origin::NoneInProject,
        Origin::WithoutFlat,
        Origin::NotNeeded,
    ];

    /// The Swift case name, which the reference views write ("own", "allSessions", ...).
    pub fn raw_value(self) -> &'static str {
        match self {
            Origin::Own => "own",
            Origin::Shared => "shared",
            Origin::AllSessions => "allSessions",
            Origin::Missing => "missing",
            Origin::NoneInProject => "noneInProject",
            Origin::WithoutFlat => "withoutFlat",
            Origin::NotNeeded => "notNeeded",
        }
    }

    /// The legend's words, and the origin in a cell's accessibility label .
    pub fn title(self) -> String {
        match self {
            Origin::Own => tr("Only this session"),
            Origin::Shared => tr("Shared with other sessions"),
            Origin::AllSessions => tr("All Sessions"),
            Origin::Missing => tr("Missing"),
            Origin::NoneInProject => tr("None in project"),
            Origin::WithoutFlat => tr("Without flat (chosen)"),
            Origin::NotNeeded => tr("Not needed"),
        }
    }
}

/// One column: a flat per filter of the lights, a dark per exposure time, the bias (Swift: `CalibrationMatrix.Column`).
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// "flat:cl" (the filter lowercased), "dark:180", "bias".
    pub id: String,
    pub kind: MasterKind,
    /// The filter or the exposure time label; `None` for the bias and for lights that name neither.
    pub label: Option<String>,
    /// "Flat CL", "Dark 180 s", "Bias".
    pub title: String,
}

/// One cell: a session and a column (Swift: `CalibrationMatrix.CellID`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellId {
    pub session: String,
    pub column: String,
}

/// A change the window can make. Each one is exactly what the Frames step's context menu or the Stack step's Masters block does
/// (`FrameProject::choose`, `set_runs_without_flat`, `accept`, `decline_master`, `reset_master_choice`).
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Adds the session to the frames' sessions, or takes it out when every one of them has it.
    ChooseSession {
        session: String,
        urls: BTreeSet<PathBuf>,
    },
    RunWithoutFlat {
        on: bool,
        filter: Option<String>,
        session: String,
    },
    AcceptMaster {
        master: Box<MasterEntry>,
        slot: MasterSlot,
    },
    DeclineMaster(MasterSlot),
    ResetMaster(MasterSlot),
}

/// A set of frames that can be assigned to the session: the frames of one filter (flats) or exposure time (darks) with the same
/// sessions and the same day (Swift: `Popover.FrameChoice`).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameChoice {
    pub id: String,
    /// "Flats DB · 28 frames".
    pub title: String,
    /// "21 Apr 2026 · All Sessions".
    pub detail: String,
    /// Assigned to this session.
    pub is_on: bool,
    /// The cell takes these frames now (from this session or from All Sessions).
    pub is_used: bool,
    pub action: Action,
}

/// A finished master of the project or the library that fits the lights (Swift: `Popover.MasterChoice`).
#[derive(Debug, Clone, PartialEq)]
pub struct MasterOption {
    pub id: String,
    pub title: String,
    pub detail: String,
    /// The project uses it for this slot.
    pub is_on: bool,
    /// Clicking an unused master uses it, clicking the used one takes the choice back.
    pub action: Action,
}

/// Flats only: let the lights of this filter run without a flat. `is_on` is the current choice.
#[derive(Debug, Clone, PartialEq)]
pub struct WithoutFlatChoice {
    pub is_on: bool,
    pub action: Action,
}

/// What a click on a cell offers, for exactly this session and this column (Swift: `CalibrationMatrix.Popover`).
#[derive(Debug, Clone, PartialEq)]
pub struct Popover {
    pub title: String,
    pub frames: Vec<FrameChoice>,
    /// Whether the sessions' assignments mean anything: not in a project that counts as one session.
    pub assigns_frames: bool,
    pub masters: Vec<MasterOption>,
    /// "Build from the frames": the project does not want a finished master. `None` while there are none to decline.
    pub build_from_frames: Option<MasterOption>,
    pub without_flat: Option<WithoutFlatChoice>,
    /// Everything that puts the cell back to what All Sessions give it; empty when it is there already.
    pub reset: Vec<Action>,
    /// The row belongs to a session left out of the stack: its cells are shown and nothing in the popover acts.
    pub is_read_only: bool,
    /// A line above Reset: the frames are shared with other sessions, whose cells Reset changes too; or the session is excluded.
    pub note: Option<String>,
}

/// One cell of the matrix (Swift: `CalibrationMatrix.Cell`).
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub id: CellId,
    pub origin: Origin,
    /// The Frames view: "28 frames", "No flat", "Not needed".
    pub text: String,
    /// Under `text`: the day the frames were taken and where they come from.
    pub detail: String,
    /// The Masters view: the master that is built from the frames, or the finished one the project chose.
    pub masters_text: String,
    pub masters_detail: String,
    pub frame_count: usize,
    /// Something is off: nothing where frames of that kind exist elsewhere in the project, a dark of another exposure time, or a
    /// warning of the checks. A cell in a project without frames of its kind never warns for that.
    pub warns: bool,
    /// "Session, column, origin, frames" for VoiceOver; "Warning: " in front where `warns`.
    pub accessibility_label: String,
    pub masters_accessibility_label: String,
    /// The slot of the master the cell is about; `None` for a cell that is not needed.
    pub slot: Option<MasterSlot>,
    /// The calibration frames the cell takes (what the pipeline reads), and the lights that need them.
    pub source_frames: Vec<PathBuf>,
    pub light_frames: Vec<PathBuf>,
    /// The finished master the project chose for the slot and that can be found; `None` where the cell is built from its frames,
    /// or where the chosen master is gone.
    pub master: Option<MasterEntry>,
    /// Indexes into `CalibrationMatrix::checks` of the checks that are about this cell.
    pub checks: Vec<usize>,
    /// What a click on the cell offers; `None` for a cell that is not needed.
    pub popover: Option<Popover>,
}

impl Cell {
    /// The cell with the checks that are about it; a warning among them makes it warn, which VoiceOver is told first.
    fn with(&self, checks: Vec<usize>, warns: bool) -> Cell {
        let newly_warns = warns && !self.warns;
        Cell {
            warns,
            accessibility_label: if newly_warns {
                CalibrationMatrix::warned(&self.accessibility_label)
            } else {
                self.accessibility_label.clone()
            },
            masters_accessibility_label: if newly_warns {
                CalibrationMatrix::warned(&self.masters_accessibility_label)
            } else {
                self.masters_accessibility_label.clone()
            },
            checks,
            ..self.clone()
        }
    }
}

/// One row: a session of the lights (Swift: `CalibrationMatrix.Row`).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The `CaptureSession::id`.
    pub id: String,
    pub title: String,
    /// The night of a session that has a name, or "Excluded".
    pub subtitle: Option<String>,
    pub is_excluded: bool,
    /// "CL · 36 × 180 s" per filter and exposure time.
    pub lights: Vec<String>,
    /// One per column, in the order of `columns`.
    pub cells: Vec<Cell>,
}

/// A warning or note of the stack checks that is about the calibration, and the cells it is about (Swift:
/// `CalibrationMatrix.Check`).
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// The index of the warning in the list the matrix was made from.
    pub id: usize,
    pub severity: WarningSeverity,
    pub message: String,
    pub cells: Vec<CellId>,
}

/// "2 stacks (CL, DB) · 7 masters are built · 1 master from the library" (Swift: `CalibrationMatrix.Result`).
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixResult {
    pub stack_count: usize,
    /// The filters of the stacks when there are several.
    pub stacks: Vec<String>,
    /// The masters a run builds from the frames (`built_master_slots`).
    pub built: Vec<MasterSlot>,
    pub from_library: usize,
    pub from_project: usize,
    pub text: String,
}

/// The masters a run of a session builds from its frames: `StackingPipeline.builtMasterSlots` of Swift (`built_master_slots` below
/// asks the pipeline).
pub type BuiltMasterSlots = dyn Fn(&StackingSession, &BTreeSet<MasterSlot>) -> Vec<MasterSlot>;

/// What the stacking window shows for the sessions of the lights and their calibration.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationMatrix {
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    pub checks: Vec<Check>,
    pub result: MatrixResult,
    /// The lights are in one session: assigning frames to sessions changes nothing, the window only decides about the masters.
    pub is_one_session: bool,
}

#[derive(Clone)]
struct LightGroup {
    filter: Option<String>,
    label: Option<String>,
    exposure: Option<f64>,
    frames: Vec<SessionFrame>,
}

struct RowInput {
    id: String,
    title: String,
    subtitle: Option<String>,
    is_excluded: bool,
    /// The session the sets know the lights by: `None` while the frames count as one session.
    set_session: Option<String>,
    groups: Vec<LightGroup>,
}

impl CalibrationMatrix {
    pub const BIAS_COLUMN_ID: &'static str = "bias";

    /// The column id of the flat of a filter, however it is spelled.
    pub fn flat_column_id(filter: Option<&str>) -> String {
        format!(
            "flat:{}",
            StackingSession::filter_label(filter)
                .map(|label| label.to_lowercase())
                .unwrap_or_default()
        )
    }

    /// The column id of a dark of an exposure label.
    pub fn dark_column_id(label: Option<&str>) -> String {
        format!("dark:{}", label.unwrap_or_default())
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The first session in the order of the rows that one of the cells is in; what the window's "Manage Sessions…" opens on.
    pub fn first_session(&self, cells: &BTreeSet<CellId>) -> Option<&str> {
        self.rows
            .iter()
            .find(|row| cells.iter().any(|cell| cell.session == row.id))
            .map(|row| row.id.as_str())
    }

    pub fn cell(&self, id: &CellId) -> Option<&Cell> {
        let column = self
            .columns
            .iter()
            .position(|column| column.id == id.column)?;
        self.rows
            .iter()
            .find(|row| row.id == id.session)
            .map(|row| &row.cells[column])
    }

    /// "3 frames", "1 frame" (Swift: `frameCount`; the singular is a key of its own there).
    pub fn frame_count(count: usize) -> String {
        if count == 1 {
            tr("1 frame")
        } else {
            trf("%lld frames", &[&count])
        }
    }

    /// The day, or first and last day, the frames were taken (UTC); `None` when no frame has a readable DATE-OBS. The matrix's
    /// cells and the session manager's lists of calibration frames (SIDEREA-109) write the days the same way.
    pub fn captured_days(frames: &[SessionFrame]) -> Option<String> {
        let days: BTreeSet<String> = frames
            .iter()
            .filter_map(|frame| {
                frame
                    .info
                    .metadata
                    .date_obs
                    .as_deref()
                    .and_then(CaptureTime::parse)
                    .map(CaptureTime::utc_day)
            })
            .collect();
        let first = days.first()?;
        let last = days.last()?;
        let shown =
            |day: &String| CaptureTime::display_date_of_night(day).unwrap_or_else(|| day.clone());
        Some(if first == last {
            shown(first)
        } else {
            format!("{} – {}", shown(first), shown(last))
        })
    }

    /// "Excluded": the subtitle of a session that is left out of the stack, and the last word of the label of its cells.
    pub const EXCLUDED_WORD: &'static str = "Excluded";

    /// "Warning: <label>", the word the session overview puts before a warning cell for VoiceOver.
    pub fn warned(label: &str) -> String {
        format!("Warning: {label}")
    }

    /// The window "Sessions and Calibration" of a project (Swift: `FrameProject.calibrationMatrix(masters:warnings:)`).
    /// `built_master_slots` answers what a run would build (`built_master_slots` of this module until the pipeline exists).
    pub fn new(
        project: &FrameProject,
        masters: &[MasterEntry],
        warnings: &[StackingWarning],
        built_master_slots: &BuiltMasterSlots,
    ) -> CalibrationMatrix {
        let stacked = project.stacked_session();
        let sets = stacked.frame_sets();
        let map = stacked.session_map.clone();
        let plain = map.is_empty();
        let scopes = project.capture_scope_map();

        // The sessions of the lights, with the lights that count (the excluded session's too: its row is dimmed, not hidden).
        let mut lights_of: BTreeMap<String, Vec<SessionFrame>> = BTreeMap::new();
        for frame in &project.session[FrameGroup::Lights] {
            if let Some(id) = scopes
                .get(&frame.url)
                .and_then(CaptureScope::single_session)
            {
                lights_of
                    .entry(id.to_string())
                    .or_default()
                    .push(frame.clone());
            }
        }
        // A stacked session's groups are the pipeline's (`stacked.frame_sets()`): one exposure set per filter over the lights of all
        // sessions, cut by session, so 60 s in one session and 60.4 s in another are both "60.2" here and in the plan (SIDEREA-119).
        // Only a session that is left out has no group there: each of its lights takes the stacked set of the same filter its time
        // falls into within the tolerance (nearest first), so the row reads like the plan and adds no set of its own; lights that
        // fall into none are grouped among themselves (`exposure_groups_joining`).
        let groups_of = |frames: &[SessionFrame],
                         set_session: Option<&str>,
                         is_excluded: bool|
         -> Vec<LightGroup> {
            if !is_excluded {
                return sets
                    .lights
                    .iter()
                    .flat_map(|set| {
                        set.groups
                            .iter()
                            .filter(|group| group.session().as_deref() == set_session)
                            .map(|group| LightGroup {
                                filter: set.filter.clone(),
                                label: group.label.clone(),
                                exposure: group.exposure,
                                frames: group.frames.clone(),
                            })
                    })
                    .collect();
            }
            FrameSets::plain(frames, &[], &[], &[])
                .lights
                .iter()
                .flat_map(|set| {
                    let stacked_sets: Vec<(Option<String>, Option<f64>)> = sets
                        .lights
                        .iter()
                        .filter(|stacked| {
                            StackingSession::same_filter(
                                stacked.filter.as_deref(),
                                set.filter.as_deref(),
                            )
                        })
                        .flat_map(|stacked| stacked.groups.iter())
                        .map(|group| (group.label.clone(), group.exposure))
                        .collect();
                    let lights = set.frames();
                    let times: Vec<Option<f64>> = lights
                        .iter()
                        .map(|frame| frame.info.metadata.exposure_time)
                        .collect();
                    StackingSession::exposure_groups_joining(&times, &stacked_sets)
                        .into_iter()
                        .map(|group| LightGroup {
                            filter: set.filter.clone(),
                            label: group.label,
                            exposure: group.exposure,
                            frames: group
                                .indices
                                .iter()
                                .map(|&index| lights[index].clone())
                                .collect(),
                        })
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        let mut inputs: Vec<RowInput> = Vec::new();
        for session in project.session_list_with(&scopes) {
            let Some(all) = lights_of.get(&session.id) else {
                continue;
            };
            let excluded = project.is_session_excluded(&session.id);
            let record = project.capture_session_with_id(&session.id);
            let subtitle = if excluded {
                Some(Self::EXCLUDED_WORD.to_string())
            } else if record.name.is_some() {
                record
                    .night
                    .as_deref()
                    .and_then(CaptureTime::display_date_of_night)
            } else {
                None
            };
            let set_session = if plain && !excluded {
                None
            } else {
                Some(session.id.clone())
            };
            let counted: Vec<SessionFrame> = all
                .iter()
                .filter(|frame| !project.is_excluded(&frame.url))
                .cloned()
                .collect();
            inputs.push(RowInput {
                id: session.id.clone(),
                title: session.title(),
                subtitle,
                is_excluded: excluded,
                groups: groups_of(&counted, set_session.as_deref(), excluded),
                set_session,
            });
        }

        // Columns: a flat per filter and a dark per exposure time of any session's lights, then the bias.
        let all_groups: Vec<&LightGroup> = inputs.iter().flat_map(|input| &input.groups).collect();
        let mut columns: Vec<Column> = Vec::new();
        let all_light_frames: Vec<SessionFrame> = all_groups
            .iter()
            .flat_map(|group| group.frames.iter().cloned())
            .collect();
        for set in FrameSets::plain(&all_light_frames, &[], &[], &[]).lights {
            columns.push(Column {
                id: Self::flat_column_id(set.filter.as_deref()),
                kind: MasterKind::Flat,
                title: MasterSlot::new(MasterKind::Flat, set.filter.as_deref(), None).title(),
                label: set.filter,
            });
        }
        // The dark columns are the sets the run knows: those of the stacked rows (only when nothing is stacked, the excluded rows' own).
        let stacked_groups: Vec<&LightGroup> = inputs
            .iter()
            .filter(|input| !input.is_excluded)
            .flat_map(|input| &input.groups)
            .collect();
        let mut seen_labels: BTreeSet<String> = BTreeSet::new();
        let mut exposures: Vec<&LightGroup> = (if stacked_groups.is_empty() {
            &all_groups
        } else {
            &stacked_groups
        })
        .iter()
        .copied()
        .filter(|group| seen_labels.insert(group.label.clone().unwrap_or_default()))
        .collect();
        exposures.sort_by(|a, b| {
            a.exposure
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.exposure.unwrap_or(f64::INFINITY))
        });
        for group in exposures {
            columns.push(Column {
                id: Self::dark_column_id(group.label.as_deref()),
                kind: MasterKind::Dark,
                label: group.label.clone(),
                title: MasterSlot::new(MasterKind::Dark, group.label.as_deref(), None).title(),
            });
        }
        if !all_groups.is_empty() {
            columns.push(Column {
                id: Self::BIAS_COLUMN_ID.to_string(),
                kind: MasterKind::Bias,
                label: None,
                title: MasterSlot::new(MasterKind::Bias, None, None).title(),
            });
        }

        // The masters the project could use, per slot (the first suggestion of a slot wins).
        let mut suggestions: BTreeMap<MasterSlot, MasterSuggestion> = BTreeMap::new();
        for suggestion in project.master_suggestions(masters) {
            suggestions
                .entry(suggestion.slot.clone())
                .or_insert(suggestion);
        }
        let builder = CellBuilder {
            project,
            sets: &sets,
            map: &map,
            plain,
            scopes: &scopes,
            masters,
            suggestions: &suggestions,
            flat_frames: stacked[FrameGroup::Flats].to_vec(),
            dark_frames: stacked[FrameGroup::Darks].to_vec(),
            bias_frames: stacked[FrameGroup::Bias].to_vec(),
        };

        let mut rows: Vec<Row> = inputs
            .iter()
            .map(|input| {
                let lights = input
                    .groups
                    .iter()
                    .map(|group| {
                        let filter = group
                            .filter
                            .clone()
                            .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
                        match &group.label {
                            Some(label) => trf(
                                "%1$@ · %2$lld × %3$@ s",
                                &[
                                    &filter,
                                    &group.frames.len(),
                                    &StackingSession::exposure_number_of_label(label),
                                ],
                            ),
                            None => trf(
                                "%1$@ · %2$@",
                                &[&filter, &Self::frame_count(group.frames.len())],
                            ),
                        }
                    })
                    .collect();
                Row {
                    id: input.id.clone(),
                    title: input.title.clone(),
                    subtitle: input.subtitle.clone(),
                    is_excluded: input.is_excluded,
                    lights,
                    cells: columns
                        .iter()
                        .map(|column| builder.cell(column, input))
                        .collect(),
                }
            })
            .collect();

        // The checks that are about the calibration, and the cells each one is about.
        let mut checks: Vec<Check> = Vec::new();
        let cell_frames: Vec<(CellId, MasterKind, BTreeSet<&PathBuf>, BTreeSet<&PathBuf>)> = rows
            .iter()
            .flat_map(|row| &row.cells)
            .filter_map(|cell| {
                let kind = columns
                    .iter()
                    .find(|column| column.id == cell.id.column)?
                    .kind;
                Some((
                    cell.id.clone(),
                    kind,
                    cell.source_frames.iter().collect(),
                    cell.light_frames.iter().collect(),
                ))
            })
            .collect();
        for (index, warning) in warnings.iter().enumerate() {
            let Some(kind) = warning.calibration else {
                continue;
            };
            // A cell is meant when its column is the kind of master the warning is about, the frames it names are the cell's or are
            // the lights that need it, and — where the warning says which lights — those lights are among the cell's.
            let named: BTreeSet<&PathBuf> = warning.frames.iter().collect();
            let lights: BTreeSet<&PathBuf> = warning.lights.iter().collect();
            let cells = cell_frames
                .iter()
                .filter(|(_, cell_kind, source, needing)| {
                    *cell_kind == kind
                        && (!source.is_disjoint(&named) || !needing.is_disjoint(&named))
                        && (lights.is_empty() || !needing.is_disjoint(&lights))
                })
                .map(|(id, ..)| id.clone())
                .collect();
            checks.push(Check {
                id: index,
                severity: warning.severity,
                message: warning.message.clone(),
                cells,
            });
        }
        if !checks.is_empty() {
            for row in &mut rows {
                for cell in &mut row.cells {
                    let mine: Vec<&Check> = checks
                        .iter()
                        .filter(|check| check.cells.contains(&cell.id))
                        .collect();
                    if mine.is_empty() {
                        continue;
                    }
                    let warns = cell.warns
                        || mine
                            .iter()
                            .any(|check| check.severity == WarningSeverity::Warning);
                    *cell = cell.with(mine.iter().map(|check| check.id).collect(), warns);
                }
            }
        }

        CalibrationMatrix {
            columns,
            rows,
            checks,
            is_one_session: plain,
            result: Self::make_result(project, &stacked, masters, built_master_slots),
        }
    }

    fn make_result(
        project: &FrameProject,
        stacked: &StackingSession,
        masters: &[MasterEntry],
        built_master_slots: &BuiltMasterSlots,
    ) -> MatrixResult {
        // Only the finished masters that can be found count as such; one that is gone is built after all.
        let (mut from_library, mut from_project) = (0, 0);
        let mut premade: BTreeSet<MasterSlot> = BTreeSet::new();
        for slot in project.accepted_master_slots() {
            let Some(MasterChoice::Accepted(id)) = project.master_choice(&slot) else {
                continue;
            };
            let Some(master) = masters
                .iter()
                .find(|master| master.id == id && master.kind == slot.kind)
            else {
                continue;
            };
            premade.insert(slot);
            if master.origin.is_project() {
                from_project += 1;
            } else {
                from_library += 1;
            }
        }
        let built = built_master_slots(stacked, &premade);
        let light_sets = stacked.frame_sets().lights;
        let filters: Vec<String> = if light_sets.len() > 1 {
            light_sets
                .iter()
                .map(|set| {
                    set.filter
                        .clone()
                        .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
                })
                .collect()
        } else {
            Vec::new()
        };

        let mut parts: Vec<String> = Vec::new();
        if !light_sets.is_empty() {
            // Several light sets always have their filters named.
            parts.push(if light_sets.len() == 1 {
                tr("1 stack")
            } else {
                trf(
                    "%1$lld stacks (%2$@)",
                    &[&light_sets.len(), &filters.join(", ")],
                )
            });
        }
        parts.push(match built.len() {
            0 => tr("No masters are built"),
            1 => tr("1 master is built"),
            count => trf("%lld masters are built", &[&count]),
        });
        if from_library > 0 {
            parts.push(if from_library == 1 {
                tr("1 master from the library")
            } else {
                trf("%lld masters from the library", &[&from_library])
            });
        }
        if from_project > 0 {
            parts.push(if from_project == 1 {
                tr("1 master from the project")
            } else {
                trf("%lld masters from the project", &[&from_project])
            });
        }
        MatrixResult {
            stack_count: light_sets.len(),
            stacks: filters,
            built,
            from_library,
            from_project,
            text: parts.join(" · "),
        }
    }
}

// MARK: - Cells

/// Makes the cells; it holds what every cell needs from the project (Swift: `CalibrationMatrix.CellBuilder`).
struct CellBuilder<'a> {
    project: &'a FrameProject,
    sets: &'a FrameSets,
    map: &'a SessionMap,
    plain: bool,
    scopes: &'a BTreeMap<PathBuf, CaptureScope>,
    masters: &'a [MasterEntry],
    suggestions: &'a BTreeMap<MasterSlot, MasterSuggestion>,
    flat_frames: Vec<SessionFrame>,
    dark_frames: Vec<SessionFrame>,
    bias_frames: Vec<SessionFrame>,
}

impl CellBuilder<'_> {
    fn title_of_session(&self, id: &str) -> String {
        self.map
            .titles
            .get(id)
            .cloned()
            .unwrap_or_else(|| self.project.title_of(&CaptureScope::session(id)))
    }

    fn cell(&self, column: &Column, row: &RowInput) -> Cell {
        let row_title = &row.title;
        let id = CellId {
            session: row.id.clone(),
            column: column.id.clone(),
        };

        // The lights of this session that need the column, and what they get.
        let needing: Vec<&LightGroup> = match column.kind {
            MasterKind::Flat => row
                .groups
                .iter()
                .filter(|group| {
                    StackingSession::same_filter(group.filter.as_deref(), column.label.as_deref())
                })
                .collect(),
            MasterKind::Dark => row
                .groups
                .iter()
                .filter(|group| group.label == column.label)
                .collect(),
            MasterKind::Bias => row.groups.iter().collect(),
        };
        let Some(group) = needing.first() else {
            return Self::not_needed(&id, column, row_title);
        };
        let light_frames: Vec<PathBuf> = needing
            .iter()
            .flat_map(|group| group.frames.iter().map(|frame| frame.url.clone()))
            .collect();
        let set_session = row.set_session.as_deref();
        let found = self.sets.calibration(
            group.filter.as_deref(),
            group.exposure,
            group.label.as_deref(),
            set_session,
        );

        let (slot, state): (MasterSlot, CalibrationCellState) = match column.kind {
            MasterKind::Flat => {
                let runs_without = if row.is_excluded {
                    self.project.flat_overrides.contains(&FlatOverrideKey::new(
                        row.id.clone(),
                        group.filter.as_deref(),
                    ))
                } else {
                    self.sets
                        .runs_without_flat(group.filter.as_deref(), set_session)
                };
                (
                    found.flat_slot.clone(),
                    self.sets
                        .flat_state(&found, set_session, runs_without, row.is_excluded),
                )
            }
            MasterKind::Dark => (
                found.dark_slot.clone(),
                self.sets.dark_state(&found, set_session, row.is_excluded),
            ),
            MasterKind::Bias => (
                found.bias_slot.clone(),
                self.sets.bias_state(&found, set_session, row.is_excluded),
            ),
        };
        let set = state.set.as_ref();
        let origin = state.origin;
        let others = &state.others;
        let warns = state.warns;
        let misfit: Option<&str> = if state.misfits_exposure {
            group.label.as_deref()
        } else {
            None
        };
        let source_frames: Vec<PathBuf> = set
            .map(|set| set.frames.iter().map(|frame| frame.url.clone()).collect())
            .unwrap_or_default();

        // Frames view.
        let text: String;
        let mut detail_parts: Vec<String> = Vec::new();
        if let Some(set) = set {
            text = CalibrationMatrix::frame_count(set.frames.len());
            if let Some(day) = CalibrationMatrix::captured_days(&set.frames) {
                detail_parts.push(day);
            }
            match origin {
                Origin::Own => {
                    if !self.plain {
                        detail_parts.push(Origin::Own.title().to_string());
                    }
                }
                Origin::AllSessions => detail_parts.push(Origin::AllSessions.title().to_string()),
                Origin::Shared => {
                    let titles = self.titles_of(others);
                    detail_parts.push(trf(
                        "Shared with %@",
                        &[&titles.join(SessionMap::LIST_SEPARATOR)],
                    ));
                }
                _ => {}
            }
            if let Some(misfit) = misfit {
                detail_parts.push(trf(
                    "For lights of %@ s",
                    &[&StackingSession::exposure_number_of_label(misfit)],
                ));
            }
        } else if origin == Origin::WithoutFlat {
            text = tr("Without flat");
            detail_parts.push(tr("Chosen"));
        } else if origin == Origin::NoneInProject {
            // Nothing to click for: a finished master from the library can still be chosen in the popover.
            text = Origin::NoneInProject.title().to_string();
        } else {
            text = match column.kind {
                MasterKind::Flat => tr("No flat"),
                MasterKind::Dark => tr("No dark"),
                MasterKind::Bias => tr("No bias"),
            };
            detail_parts.push(tr("Click to assign"));
        }
        let detail = detail_parts.join(" · ");

        // Masters view.
        let (masters_text, masters_detail) = self.master_texts(&slot, column.kind, set, origin);

        let origin_word = origin.title();
        // What the tile shows under its text goes into the label too; the day of the session and the origin are said already.
        let spoken_detail: Vec<&String> = detail_parts
            .iter()
            .filter(|part| part.as_str() != origin_word && part.as_str() != row_title)
            .collect();
        let mut accessibility: Vec<String> = vec![
            row_title.clone(),
            column.title.clone(),
            origin_word.to_string(),
        ];
        if set.is_some() {
            accessibility.push(text.clone());
        }
        accessibility.extend(spoken_detail.into_iter().cloned());
        let mut accessibility = accessibility.join(", ");
        let mut masters_accessibility = [
            row_title.as_str(),
            column.title.as_str(),
            masters_text.as_str(),
            masters_detail.as_str(),
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
        // A dimmed row is only dimmed on screen.
        if row.is_excluded {
            accessibility += &format!(", {}", CalibrationMatrix::EXCLUDED_WORD);
            masters_accessibility += &format!(", {}", CalibrationMatrix::EXCLUDED_WORD);
        }
        if warns {
            accessibility = CalibrationMatrix::warned(&accessibility);
            masters_accessibility = CalibrationMatrix::warned(&masters_accessibility);
        }

        let shared_with: Vec<String> = if origin == Origin::Shared {
            self.titles_of(others)
        } else {
            Vec::new()
        };
        let used: BTreeSet<PathBuf> = source_frames.iter().cloned().collect();
        let popover = self.popover(
            column,
            row,
            row_title,
            group,
            &slot,
            &used,
            origin == Origin::WithoutFlat,
            &shared_with,
        );
        Cell {
            id,
            origin,
            text,
            detail,
            masters_text,
            masters_detail,
            frame_count: set.map_or(0, |set| set.frames.len()),
            warns,
            accessibility_label: accessibility,
            masters_accessibility_label: masters_accessibility,
            master: self.chosen_master(&slot),
            slot: Some(slot),
            source_frames,
            light_frames,
            checks: Vec::new(),
            popover: Some(popover),
        }
    }

    /// The titles of sessions in the order of the map, with the project's title where the map has none.
    fn titles_of(&self, ids: &[String]) -> Vec<String> {
        self.map
            .sorted(ids)
            .iter()
            .map(|id| self.title_of_session(id))
            .collect()
    }

    fn not_needed(id: &CellId, column: &Column, row_title: &str) -> Cell {
        let text = Origin::NotNeeded.title().to_string();
        let label = [row_title, column.title.as_str(), text.as_str()].join(", ");
        Cell {
            id: id.clone(),
            origin: Origin::NotNeeded,
            text,
            detail: String::new(),
            masters_text: "—".to_string(),
            masters_detail: String::new(),
            frame_count: 0,
            warns: false,
            accessibility_label: label.clone(),
            masters_accessibility_label: label,
            slot: None,
            source_frames: Vec::new(),
            light_frames: Vec::new(),
            master: None,
            checks: Vec::new(),
            popover: None,
        }
    }

    /// The finished master the project chose for the slot, if it can still be found among the candidates.
    fn chosen_master(&self, slot: &MasterSlot) -> Option<MasterEntry> {
        let Some(MasterChoice::Accepted(id)) = self.project.master_choice(slot) else {
            return None;
        };
        self.masters
            .iter()
            .find(|master| master.id == id && master.kind == slot.kind)
            .cloned()
    }

    // MARK: Masters view

    /// The master the project uses for the slot: its name, where it lives and why it no longer fits the lights, if it does not
    /// (the accepted state of Swift's `MasterPanelRow`). An accepted master that left the project folder and the library counts as
    /// undecided.
    fn accepted_master(&self, slot: &MasterSlot) -> Option<(String, MasterOrigin, Option<String>)> {
        let suggestion = self.suggestions.get(slot);
        let decided = self.project.master_choice(slot);
        let choice = match suggestion {
            Some(suggestion) => suggestion.choice.clone(),
            None => match decided {
                Some(MasterChoice::Accepted(id)) => self
                    .masters
                    .iter()
                    .any(|master| master.id == id)
                    .then_some(MasterChoice::Accepted(id)),
                other => other,
            },
        };
        let Some(MasterChoice::Accepted(id)) = choice else {
            return None;
        };
        let assigned = suggestion.and_then(|suggestion| suggestion.assigned.as_ref());
        let entry = assigned
            .map(|found| &found.entry)
            .or_else(|| self.masters.iter().find(|master| master.id == id));
        let failures: Vec<&str> = assigned
            .map(|found| {
                found
                    .failures()
                    .into_iter()
                    .map(|reason| reason.message.as_str())
                    .collect()
            })
            .unwrap_or_default();
        Some((
            entry.map_or_else(|| id.clone(), |entry| entry.name.clone()),
            entry.map_or(MasterOrigin::Library, |entry| entry.origin),
            (!failures.is_empty())
                .then(|| trf("Does not fit the lights: %@", &[&failures.join("; ")])),
        ))
    }

    /// The master the cell builds, named like the library names it, or the finished master the project chose.
    fn master_texts(
        &self,
        slot: &MasterSlot,
        kind: MasterKind,
        set: Option<&FrameSet>,
        origin: Origin,
    ) -> (String, String) {
        if let Some((name, master_origin, misfit)) = self.accepted_master(slot) {
            return (
                master_origin.named(&name),
                misfit.unwrap_or_else(|| tr("Chosen master")),
            );
        }
        let Some(set) = set else {
            if origin == Origin::WithoutFlat {
                return ("—".to_string(), Origin::WithoutFlat.title().to_string());
            }
            return ("—".to_string(), tr("Nothing to build it from"));
        };
        let session_label = slot
            .session
            .as_deref()
            .and_then(|key| self.map.label_of_key(key));
        let title = MasterNaming::master_title(
            kind,
            set.exposure,
            set.label.as_deref(),
            session_label.as_deref(),
        );
        let detail = if set.frames.len() == 1 && is_master(&set.frames[0].info.metadata) {
            tr("Finished master, used as it is")
        } else {
            trf(
                "Built from %@",
                &[&CalibrationMatrix::frame_count(set.frames.len())],
            )
        };
        (title, detail)
    }

    // MARK: Popover

    #[allow(clippy::too_many_arguments)]
    fn popover(
        &self,
        column: &Column,
        row: &RowInput,
        row_title: &str,
        group: &LightGroup,
        slot: &MasterSlot,
        used: &BTreeSet<PathBuf>,
        runs_without_flat: bool,
        shared_with: &[String],
    ) -> Popover {
        let title = trf("%1$@ for “%2$@”", &[&column.title, &row_title]);
        let frames = self.frame_choices(column, row, group, used);
        let choice = self.project.master_choice(slot);
        let suggestion = self.suggestions.get(slot);

        // Finished masters that fit, and the one in use even if it no longer does.
        let mut entries: Vec<&crate::master_matching::MasterMatch> = suggestion
            .map(|suggestion| suggestion.matches.iter().collect())
            .unwrap_or_default();
        if let Some(MasterChoice::Accepted(id)) = &choice
            && !entries.iter().any(|entry| &entry.entry.id == id)
            && let Some(assigned) = suggestion.and_then(|suggestion| suggestion.assigned.as_ref())
        {
            entries.push(assigned);
        }
        let master_choices: Vec<MasterOption> = entries
            .iter()
            .map(|found| {
                let is_on = choice == Some(MasterChoice::Accepted(found.entry.id.clone()));
                let compared: Vec<&str> = found
                    .reasons
                    .iter()
                    .filter(|reason| reason.outcome != MatchOutcome::NotCompared)
                    .map(|reason| reason.message.as_str())
                    .collect();
                let reasons = if compared.is_empty() {
                    found
                        .reasons
                        .iter()
                        .map(|reason| reason.message.as_str())
                        .collect::<Vec<_>>()
                } else {
                    compared
                }
                .join(" · ");
                MasterOption {
                    id: found.entry.id.clone(),
                    title: found.entry.origin.named(&found.entry.name),
                    detail: reasons,
                    is_on,
                    action: if is_on {
                        Action::ResetMaster(slot.clone())
                    } else {
                        Action::AcceptMaster {
                            master: Box::new(found.entry.clone()),
                            slot: slot.clone(),
                        }
                    },
                }
            })
            .collect();
        let declined = choice == Some(MasterChoice::Declined);
        let decline = (!master_choices.is_empty() || declined).then(|| MasterOption {
            id: "build".to_string(),
            title: tr("Build from the frames"),
            detail: String::new(),
            is_on: declined,
            action: if declined {
                Action::ResetMaster(slot.clone())
            } else {
                Action::DeclineMaster(slot.clone())
            },
        });

        let flat = column.kind == MasterKind::Flat;
        let without_flat = flat.then(|| WithoutFlatChoice {
            is_on: runs_without_flat,
            action: Action::RunWithoutFlat {
                on: !runs_without_flat,
                filter: group.filter.clone(),
                session: row.id.clone(),
            },
        });

        // Reset: take the session out of the frames it is assigned to (they fall back to All Sessions or the sessions left), and
        // take back the choices about this cell.
        // A session left out of the stack only shows its cells: what it is assigned to would change what the other sessions get (an
        // All Sessions set given to it is taken from every other session), and its own flat choices and masters count for nothing.
        let mut reset: Vec<Action> = Vec::new();
        if !row.is_excluded {
            if !self.plain {
                for frame_choice in &frames {
                    if frame_choice.is_on && self.assigned(frame_choice) {
                        reset.push(frame_choice.action.clone());
                    }
                }
            }
            if flat && runs_without_flat {
                reset.push(Action::RunWithoutFlat {
                    on: false,
                    filter: group.filter.clone(),
                    session: row.id.clone(),
                });
            }
            if choice.is_some() {
                reset.push(Action::ResetMaster(slot.clone()));
            }
        }

        // Reset takes the session out of a shared set and resets the choice of that set's master, which the other sessions use too.
        let note = if row.is_excluded {
            Some(tr(
                "This session is left out of the stack. Its cells are shown, not changed.",
            ))
        } else if !shared_with.is_empty() && !reset.is_empty() {
            Some(trf(
                "These frames are shared with %@. Reset changes what they get too.",
                &[&shared_with.join(SessionMap::LIST_SEPARATOR)],
            ))
        } else {
            None
        };

        Popover {
            title,
            frames,
            assigns_frames: !self.plain && !row.is_excluded,
            masters: master_choices,
            build_from_frames: decline,
            without_flat,
            reset,
            is_read_only: row.is_excluded,
            note,
        }
    }

    /// Whether the frames of a choice are assigned to sessions at all (a frame of All Sessions has nothing to take back).
    fn assigned(&self, choice: &FrameChoice) -> bool {
        if let Action::ChooseSession { urls, .. } = &choice.action {
            return urls
                .iter()
                .any(|url| !self.scopes.get(url).is_none_or(CaptureScope::is_all));
        }
        false
    }

    /// The calibration frames the column can take, split into sets of one filter or exposure time, the same sessions and the same
    /// day. A flat column offers only the flats of its filter — filters are never mixed — and, by the pairing rule of
    /// `FrameSets::flat_set`, an unnamed flat when the session has one filter of lights and the project one kind of flat. What the
    /// cell uses now is always among them.
    fn frame_choices(
        &self,
        column: &Column,
        row: &RowInput,
        group: &LightGroup,
        used: &BTreeSet<PathBuf>,
    ) -> Vec<FrameChoice> {
        // A dark is named after its set (the median of the times within the tolerance), not after its own time.
        let dark_label_of: BTreeMap<PathBuf, String> = if column.kind == MasterKind::Dark {
            StackingSession::exposure_labels_of(&self.dark_frames)
        } else {
            BTreeMap::new()
        };
        let pool: Vec<&SessionFrame> = match column.kind {
            MasterKind::Flat => {
                let filter_key = |filter: Option<&str>| {
                    StackingSession::filter_label(filter).map(|label| label.to_lowercase())
                };
                let named: BTreeSet<Option<String>> = self
                    .flat_frames
                    .iter()
                    .map(|frame| filter_key(frame.info.metadata.filter.as_deref()))
                    .collect();
                let filters: BTreeSet<Option<String>> = row
                    .groups
                    .iter()
                    .map(|group| filter_key(group.filter.as_deref()))
                    .collect();
                let pairs = filters.len() == 1
                    && named.len() == 1
                    && (column.label.is_none() || named == BTreeSet::from([None]));
                self.flat_frames
                    .iter()
                    .filter(|frame| {
                        StackingSession::same_filter(
                            frame.info.metadata.filter.as_deref(),
                            column.label.as_deref(),
                        ) || pairs
                            || used.contains(&frame.url)
                    })
                    .collect()
            }
            MasterKind::Dark => {
                // The darks of the dark set these lights are calibrated with, when its time is the lights' within the tolerance: the
                // set the pipeline's lookup picks for this session (`FrameSets::dark_set_in_session`, the same as the cell's: the
                // session's own darks first, then All Sessions), whose frames `exposure_groups` has put together. Another set, such
                // as a dark of 60.5 s next to the 59.6 s set the 60 s lights take, is a master slot of its own and not offered here.
                let dark_set = self
                    .sets
                    .dark_set_in_session(group.exposure, row.set_session.as_deref())
                    .filter(|found| found.matches)
                    .map(|found| &self.sets.darks[found.index]);
                self.dark_frames
                    .iter()
                    .filter(|frame| {
                        dark_set
                            .is_some_and(|set| dark_label_of.get(&frame.url) == set.label.as_ref())
                            || used.contains(&frame.url)
                    })
                    .collect()
            }
            MasterKind::Bias => self.bias_frames.iter().collect(),
        };

        // Keyed like Swift's `Key`: ordered by (label, day, scope).
        let mut grouped: BTreeMap<(String, String, String), Vec<&SessionFrame>> = BTreeMap::new();
        for frame in pool {
            let day = frame
                .info
                .metadata
                .date_obs
                .as_deref()
                .and_then(CaptureTime::parse)
                .map(CaptureTime::utc_day)
                .unwrap_or_default();
            let scope = self
                .scopes
                .get(&frame.url)
                .cloned()
                .unwrap_or_else(CaptureScope::all);
            let label = match column.kind {
                MasterKind::Flat => {
                    StackingSession::filter_label(frame.info.metadata.filter.as_deref())
                        .unwrap_or_default()
                }
                MasterKind::Dark => dark_label_of.get(&frame.url).cloned().unwrap_or_default(),
                MasterKind::Bias => String::new(),
            };
            grouped
                .entry((label, day, scope.key()))
                .or_default()
                .push(frame);
        }
        grouped
            .into_iter()
            .map(|((label, day, scope_key), frames)| {
                let urls: BTreeSet<PathBuf> =
                    frames.iter().map(|frame| frame.url.clone()).collect();
                let scope = self
                    .scopes
                    .get(&frames[0].url)
                    .cloned()
                    .unwrap_or_else(CaptureScope::all);
                let name = match column.kind {
                    MasterKind::Flat => format!(
                        "{} {}",
                        FrameGroup::Flats.title(),
                        if label.is_empty() {
                            StackingSession::NO_FILTER_NAME
                        } else {
                            &label
                        }
                    ),
                    MasterKind::Dark if label.is_empty() => FrameGroup::Darks.title().to_string(),
                    MasterKind::Dark => format!(
                        "{} {}",
                        FrameGroup::Darks.title(),
                        StackingSession::exposure_text_of_label(&label)
                    ),
                    MasterKind::Bias => FrameGroup::Bias.title().to_string(),
                };
                let shown_day = if day.is_empty() {
                    None
                } else {
                    CaptureTime::display_date_of_night(&day)
                };
                let detail = shown_day
                    .into_iter()
                    .chain([self.project.title_of(&scope)])
                    .collect::<Vec<_>>()
                    .join(" · ");
                FrameChoice {
                    id: format!("{label}|{day}|{scope_key}"),
                    title: trf(
                        "%1$@ · %2$@",
                        &[&name, &CalibrationMatrix::frame_count(frames.len())],
                    ),
                    detail,
                    is_on: if self.plain {
                        urls.is_subset(used)
                    } else {
                        frames.iter().all(|frame| {
                            self.scopes
                                .get(&frame.url)
                                .is_some_and(|scope| scope.contains(&row.id))
                        })
                    },
                    is_used: urls.is_subset(used),
                    action: Action::ChooseSession {
                        session: row.id.clone(),
                        urls,
                    },
                }
            })
            .collect()
    }
}

// MARK: - What a run builds

/// The masters a run of this session builds from its frames, in build order: `StackingPipeline::built_master_slots`, the plan of the
/// pipeline (the matrix is handed it as a function so it never builds a plan of its own).
pub fn built_master_slots(
    session: &StackingSession,
    premade: &BTreeSet<MasterSlot>,
) -> Vec<MasterSlot> {
    crate::stacking_pipeline::StackingPipeline::built_master_slots(session, premade)
}

// MARK: - The project

impl FrameProject {
    /// Whether the window "Sessions and Calibration" has anything to show: the project has lights, whether they are stacked or left
    /// out. The one condition for its button, the sidebar entry and the menu item.
    pub fn has_calibration_matrix(&self) -> bool {
        !self.session[FrameGroup::Lights].is_empty()
    }

    /// The window "Sessions and Calibration": the sessions of the lights against the flat, dark and bias each one gets, with the
    /// checks that are about them and what a run would build. `masters` are the project's and the library's finished masters,
    /// `warnings` the stack checks; `built_master_slots` is this module's until the pipeline offers its own.
    pub fn calibration_matrix(
        &self,
        masters: &[MasterEntry],
        warnings: &[StackingWarning],
        built_master_slots: &BuiltMasterSlots,
    ) -> CalibrationMatrix {
        CalibrationMatrix::new(self, masters, warnings, built_master_slots)
    }

    /// Makes one change of the window, the same one the context menu of the Frames step or the Masters block of the Stack step
    /// makes.
    pub fn apply(&mut self, action: &Action) {
        match action {
            Action::ChooseSession { session, urls } => self.choose(session, urls),
            Action::RunWithoutFlat {
                on,
                filter,
                session,
            } => self.set_runs_without_flat(*on, filter.as_deref(), session),
            Action::AcceptMaster { master, slot } => self.accept(master, slot),
            Action::DeclineMaster(slot) => self.decline_master(slot),
            Action::ResetMaster(slot) => self.reset_master_choice(slot),
        }
    }
}
