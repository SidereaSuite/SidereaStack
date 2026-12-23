//! The views of the project the Frames step shows besides the table (SIDEREA-257): the sidebar, the menu of the selected frames, the
//! window "Sessions and Calibration" and the window "Manage Sessions". Every word and every decision comes from `stack-stacking`
//! (`FrameTable::sidebar_of`, `FrameListing`, `CalibrationMatrix`, `SessionManager`); this only turns them into JSON.
//!
//! The changes the matrix offers carry master entries and file lists that the window must not hold. Each is handed out as an index into
//! the `ActionList` of that answer, and the window sends the index back; an index of an older answer is refused.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Serialize;
use stack_stacking::calibration_matrix::{Action, Cell, Popover};
use stack_stacking::session_manager::{CalibrationLine, CalibrationPart, FrameSetLine};
use stack_stacking::{
    CalibrationMatrix, FrameGroup, FrameListing, FrameProject, FrameTable, SessionChoiceMode,
    SessionDetail, SessionManager, SessionRow, WarningSeverity,
};

/// The changes of one matrix answer, by the index the window got.
#[derive(Debug, Default)]
pub struct ActionList {
    actions: Vec<Action>,
}

impl ActionList {
    pub fn add(&mut self, action: &Action) -> usize {
        self.actions.push(action.clone());
        self.actions.len() - 1
    }

    pub fn get(&self, index: usize) -> Option<&Action> {
        self.actions.get(index)
    }
}

// MARK: Sidebar

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SidebarSessionDto {
    pub key: String,
    pub title: String,
    pub count: usize,
    pub is_excluded: bool,
    /// The session id for a session of its own, `null` for All Sessions.
    pub id: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SidebarGroupDto {
    pub group: &'static str,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SidebarDto {
    pub sessions: Vec<SidebarSessionDto>,
    pub groups: Vec<SidebarGroupDto>,
    pub total: usize,
}

pub fn sidebar_of(project: &FrameProject) -> SidebarDto {
    let sidebar = FrameTable::sidebar_of(project);
    let total = sidebar.groups.iter().map(|group| group.count).sum();
    SidebarDto {
        sessions: sidebar
            .sessions
            .into_iter()
            .map(|session| SidebarSessionDto {
                key: session.scope.key(),
                id: session.scope.single_session().map(str::to_string),
                title: session.title,
                count: session.count,
                is_excluded: session.is_excluded,
            })
            .collect(),
        groups: sidebar
            .groups
            .into_iter()
            .map(|entry| SidebarGroupDto {
                group: entry.group.raw_value(),
                name: entry.group.title(),
                count: entry.count,
            })
            .collect(),
        total,
    }
}

/// The line under the project's name: "112 frames · 4 groups".
pub fn summary_of(project: &FrameProject) -> String {
    FrameListing::summary_of(project)
}

// MARK: Menu of the selected frames

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuGroupDto {
    pub group: &'static str,
    pub name: String,
    /// Every selected frame is in this group already.
    pub disabled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuSessionDto {
    pub id: String,
    pub title: String,
    pub is_current: bool,
    pub is_mixed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuTileDto {
    pub id: String,
    pub title: String,
    /// Every selected light was put into this tile by hand.
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuDto {
    pub count: usize,
    pub groups: Vec<MenuGroupDto>,
    /// "single": a click replaces the session of the lights; "several": it adds the session to the set of flats, darks and bias.
    pub mode: &'static str,
    pub sessions: Vec<MenuSessionDto>,
    pub offers_all_sessions: bool,
    pub all_sessions_is_current: bool,
    pub can_return_to_night: bool,
    /// Every selected frame is left out of the stack by its own flag: the item says "Include".
    pub excludes_all: bool,
    /// Lights among the selection that the analysis marks, and lights that are kept anyway.
    pub keep_anyway: Vec<String>,
    pub remove_keep: Vec<String>,
    /// How many of the selected frames are lights.
    pub lights: usize,
    pub has_missing_frames: bool,
    /// The selected frames whose files exist (Show in Finder, Open as Image), sorted.
    pub existing: Vec<String>,
    /// One frame is selected, its file exists and has a header to show (FITS or XISF).
    pub can_show_header: bool,
    /// The Tile submenu (mosaic mode, SIDEREA-259): shown when the project is a mosaic and lights are selected.
    pub offers_tiles: bool,
    pub tiles: Vec<MenuTileDto>,
    /// Every selected light is placed by its position (none was put into a tile by hand).
    pub automatic_tile_is_current: bool,
}

/// The menu of `urls`; `marked` and `kept` are the lights of the table that the analysis marks and the person keeps.
pub fn menu_of(
    project: &FrameProject,
    urls: &BTreeSet<PathBuf>,
    marked: &BTreeSet<PathBuf>,
    kept: &BTreeSet<PathBuf>,
) -> MenuDto {
    let session_menu = FrameListing::session_menu(urls, project);
    let groups = FrameGroup::ALL
        .into_iter()
        .map(|target| {
            let in_target: BTreeSet<PathBuf> = project
                .entries_in(target)
                .into_iter()
                .map(|entry| entry.url)
                .chain(
                    project
                        .missing_in(target)
                        .into_iter()
                        .map(|frame| frame.url.clone()),
                )
                .collect();
            MenuGroupDto {
                group: target.raw_value(),
                name: target.title(),
                disabled: urls.is_subset(&in_target),
            }
        })
        .collect();
    let light_urls: BTreeSet<PathBuf> = project.session[FrameGroup::Lights]
        .iter()
        .map(|frame| frame.url.clone())
        .chain(
            project
                .missing_in(FrameGroup::Lights)
                .into_iter()
                .map(|frame| frame.url.clone()),
        )
        .collect();
    let existing: Vec<PathBuf> = urls.iter().filter(|url| url.exists()).cloned().collect();
    let selected_lights: Vec<&PathBuf> = urls.intersection(&light_urls).collect();
    let text_of = |paths: &[PathBuf]| -> Vec<String> {
        paths
            .iter()
            .map(|url| url.to_string_lossy().into_owned())
            .collect()
    };
    let text = |set: &BTreeSet<PathBuf>| -> Vec<String> {
        set.iter()
            .map(|url| url.to_string_lossy().into_owned())
            .collect()
    };
    MenuDto {
        count: urls.len(),
        groups,
        mode: match session_menu.mode {
            SessionChoiceMode::Single => "single",
            SessionChoiceMode::Several => "several",
        },
        sessions: session_menu
            .sessions
            .iter()
            .filter_map(|choice| {
                Some(MenuSessionDto {
                    id: choice.scope.single_session()?.to_string(),
                    title: choice.title.clone(),
                    is_current: choice.is_current,
                    is_mixed: choice.is_mixed,
                })
            })
            .collect(),
        offers_all_sessions: session_menu.offers_all_sessions,
        all_sessions_is_current: session_menu.all_sessions_is_current,
        can_return_to_night: session_menu.can_return_to_night,
        excludes_all: !urls.is_empty() && urls.iter().all(|url| project.is_excluded(url)),
        keep_anyway: text(&urls.intersection(marked).cloned().collect()),
        remove_keep: text(&urls.intersection(kept).cloned().collect()),
        lights: urls.intersection(&light_urls).count(),
        has_missing_frames: !project.missing.is_empty(),
        can_show_header: existing.len() == 1
            && urls.len() == 1
            && super::reveal::has_header(&existing[0]),
        existing: text_of(&existing),
        offers_tiles: project.stack_settings.mosaic && !selected_lights.is_empty(),
        tiles: project
            .tiles
            .iter()
            .map(|tile| MenuTileDto {
                id: tile.id.clone(),
                title: tile.title(),
                is_current: !selected_lights.is_empty()
                    && selected_lights
                        .iter()
                        .all(|url| project.tile_overrides.get(*url) == Some(&tile.id)),
            })
            .collect(),
        automatic_tile_is_current: selected_lights
            .iter()
            .all(|url| !project.tile_overrides.contains_key(*url)),
    }
}

/// The context menu of a session of the sidebar: what can be done with the whole session.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionNodeMenuDto {
    pub id: String,
    pub title: String,
    pub name: String,
    pub can_rename: bool,
    pub is_excluded: bool,
    pub merge_targets: Vec<MergeTargetDto>,
    pub can_delete: bool,
}

/// `None` for All Sessions, which has no such menu.
pub fn session_node_menu_of(
    project: &FrameProject,
    scope: &stack_stacking::CaptureScope,
) -> Option<SessionNodeMenuDto> {
    let menu = FrameListing::session_node_menu(scope, project)?;
    Some(SessionNodeMenuDto {
        id: menu.session_id,
        title: menu.title,
        name: menu.name.unwrap_or_default(),
        can_rename: menu.can_rename,
        is_excluded: menu.is_excluded,
        merge_targets: menu
            .merge_targets
            .into_iter()
            .filter_map(|target| {
                Some(MergeTargetDto {
                    id: target.scope.single_session()?.to_string(),
                    title: target.title,
                })
            })
            .collect(),
        can_delete: menu.can_delete,
    })
}

// MARK: Sessions and Calibration

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ColumnDto {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceDto {
    pub title: String,
    pub detail: String,
    pub is_on: bool,
    pub is_used: bool,
    pub action: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PopoverDto {
    pub title: String,
    pub frames: Vec<ChoiceDto>,
    pub assigns_frames: bool,
    pub masters: Vec<ChoiceDto>,
    pub build_from_frames: Option<ChoiceDto>,
    pub without_flat: Option<(bool, usize)>,
    pub reset: Vec<usize>,
    pub is_read_only: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CellDto {
    pub session: String,
    pub column: String,
    pub origin: &'static str,
    pub text: String,
    pub detail: String,
    pub masters_text: String,
    pub masters_detail: String,
    pub warns: bool,
    pub accessibility_label: String,
    pub masters_accessibility_label: String,
    /// The messages of the checks that are about this cell, which the screen reader gets with it.
    pub checks: Vec<String>,
    pub popover: Option<PopoverDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixRowDto {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub is_excluded: bool,
    pub lights: Vec<String>,
    pub cells: Vec<CellDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CheckDto {
    pub severity: &'static str,
    pub message: String,
    /// The cells it is about, as `session|column`.
    pub cells: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixDto {
    pub columns: Vec<ColumnDto>,
    pub rows: Vec<MatrixRowDto>,
    pub checks: Vec<CheckDto>,
    pub result: String,
    pub is_one_session: bool,
    pub is_empty: bool,
}

fn severity_text(severity: WarningSeverity) -> &'static str {
    match severity {
        WarningSeverity::Warning => "warning",
        _ => "info",
    }
}

fn choice(
    actions: &mut ActionList,
    title: &str,
    detail: &str,
    is_on: bool,
    is_used: bool,
    action: &Action,
) -> ChoiceDto {
    ChoiceDto {
        title: title.to_string(),
        detail: detail.to_string(),
        is_on,
        is_used,
        action: actions.add(action),
    }
}

fn popover_of(actions: &mut ActionList, popover: &Popover) -> PopoverDto {
    PopoverDto {
        title: popover.title.clone(),
        frames: popover
            .frames
            .iter()
            .map(|frames| {
                choice(
                    actions,
                    &frames.title,
                    &frames.detail,
                    frames.is_on,
                    frames.is_used,
                    &frames.action,
                )
            })
            .collect(),
        assigns_frames: popover.assigns_frames,
        masters: popover
            .masters
            .iter()
            .map(|master| {
                choice(
                    actions,
                    &master.title,
                    &master.detail,
                    master.is_on,
                    false,
                    &master.action,
                )
            })
            .collect(),
        build_from_frames: popover.build_from_frames.as_ref().map(|build| {
            choice(
                actions,
                &build.title,
                &build.detail,
                build.is_on,
                false,
                &build.action,
            )
        }),
        without_flat: popover
            .without_flat
            .as_ref()
            .map(|without| (without.is_on, actions.add(&without.action))),
        reset: popover
            .reset
            .iter()
            .map(|action| actions.add(action))
            .collect(),
        is_read_only: popover.is_read_only,
        note: popover.note.clone(),
    }
}

fn cell_of(actions: &mut ActionList, matrix: &CalibrationMatrix, cell: &Cell) -> CellDto {
    CellDto {
        session: cell.id.session.clone(),
        column: cell.id.column.clone(),
        origin: cell.origin.raw_value(),
        text: cell.text.clone(),
        detail: cell.detail.clone(),
        masters_text: cell.masters_text.clone(),
        masters_detail: cell.masters_detail.clone(),
        warns: cell.warns,
        accessibility_label: cell.accessibility_label.clone(),
        masters_accessibility_label: cell.masters_accessibility_label.clone(),
        checks: cell
            .checks
            .iter()
            .filter_map(|index| matrix.checks.iter().find(|check| check.id == *index))
            .map(|check| check.message.clone())
            .collect(),
        popover: cell
            .popover
            .as_ref()
            .map(|popover| popover_of(actions, popover)),
    }
}

/// The matrix as the window draws it, with the list of the changes its cells offer.
pub fn matrix_of(matrix: &CalibrationMatrix) -> (MatrixDto, ActionList) {
    let mut actions = ActionList::default();
    let rows = matrix
        .rows
        .iter()
        .map(|row| MatrixRowDto {
            id: row.id.clone(),
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            is_excluded: row.is_excluded,
            lights: row.lights.clone(),
            cells: row
                .cells
                .iter()
                .map(|cell| cell_of(&mut actions, matrix, cell))
                .collect(),
        })
        .collect();
    let dto = MatrixDto {
        columns: matrix
            .columns
            .iter()
            .map(|column| ColumnDto {
                id: column.id.clone(),
                kind: column.kind.raw_value(),
                title: column.title.clone(),
            })
            .collect(),
        rows,
        checks: matrix
            .checks
            .iter()
            .map(|check| CheckDto {
                severity: severity_text(check.severity),
                message: check.message.clone(),
                cells: check
                    .cells
                    .iter()
                    .map(|cell| (cell.session.clone(), cell.column.clone()))
                    .collect(),
            })
            .collect(),
        result: matrix.result.text.clone(),
        is_one_session: matrix.is_one_session,
        is_empty: matrix.is_empty(),
    };
    (dto, actions)
}

// MARK: Manage Sessions

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionRowDto {
    pub id: String,
    pub title: String,
    pub kind: &'static str,
    pub light_count: usize,
    pub meta: String,
    pub is_excluded: bool,
    pub accessibility_label: String,
}

impl SessionRowDto {
    fn of(row: &SessionRow) -> SessionRowDto {
        SessionRowDto {
            id: row.id.clone(),
            title: row.title.clone(),
            kind: row.kind.raw_value(),
            light_count: row.light_count,
            meta: row.meta.clone(),
            is_excluded: row.is_excluded,
            accessibility_label: row.accessibility_label.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TileDto {
    pub id: &'static str,
    pub label: String,
    pub value: String,
    pub hint: String,
    pub warns: bool,
    pub accessibility_label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PartDto {
    pub session: String,
    pub column: String,
    pub title: String,
    pub text: String,
    pub origin: &'static str,
    pub origin_text: String,
    pub warns: bool,
    pub accessibility_label: String,
}

impl PartDto {
    fn of(part: &CalibrationPart) -> PartDto {
        PartDto {
            session: part.cell.session.clone(),
            column: part.cell.column.clone(),
            title: part.title.clone(),
            text: part.text.clone(),
            origin: part.origin.raw_value(),
            origin_text: part.origin_text.clone(),
            warns: part.warns,
            accessibility_label: part.accessibility_label.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LineDto {
    pub filter: String,
    pub lights: String,
    pub flat: PartDto,
    pub darks: Vec<PartDto>,
    pub bias: Option<PartDto>,
    /// `[is_on, is_read_only, action]`.
    pub without_flat: Option<(bool, bool, usize)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FrameSetDto {
    pub id: String,
    pub group: &'static str,
    pub title: String,
    pub scope: String,
    pub is_used: bool,
    pub urls: Vec<String>,
    pub can_assign: bool,
    pub accessibility_label: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MergeTargetDto {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DetailDto {
    pub id: String,
    pub title: String,
    pub name: String,
    pub placeholder: String,
    pub can_rename: bool,
    pub night: String,
    pub notes: String,
    pub is_excluded: bool,
    pub tiles: Vec<TileDto>,
    pub calibration: Vec<LineDto>,
    pub calibration_note: Option<String>,
    pub frame_sets: Vec<FrameSetDto>,
    pub merge_targets: Vec<MergeTargetDto>,
    pub can_delete: bool,
}

fn line_of(actions: &mut ActionList, line: &CalibrationLine) -> LineDto {
    LineDto {
        filter: line.filter.clone(),
        lights: line.lights.clone(),
        flat: PartDto::of(&line.flat),
        darks: line.darks.iter().map(PartDto::of).collect(),
        bias: line.bias.as_ref().map(PartDto::of),
        without_flat: line.without_flat.as_ref().map(|without| {
            (
                without.is_on,
                without.is_read_only,
                actions.add(&without.action),
            )
        }),
    }
}

fn frame_set_of(set: &FrameSetLine) -> FrameSetDto {
    FrameSetDto {
        id: set.id.clone(),
        group: set.group.raw_value(),
        title: set.title.clone(),
        scope: set.scope.clone(),
        is_used: set.is_used,
        urls: set
            .urls
            .iter()
            .map(|url| url.to_string_lossy().into_owned())
            .collect(),
        can_assign: set.can_assign,
        accessibility_label: set.accessibility_label.clone(),
    }
}

fn detail_of(actions: &mut ActionList, detail: &SessionDetail) -> DetailDto {
    DetailDto {
        id: detail.id.clone(),
        title: detail.title.clone(),
        name: detail.name.clone(),
        placeholder: detail.placeholder.clone(),
        can_rename: detail.can_rename,
        night: detail.night.clone(),
        notes: detail.notes.clone(),
        is_excluded: detail.is_excluded,
        tiles: detail
            .tiles
            .iter()
            .map(|tile| TileDto {
                id: tile.id.raw_value(),
                label: tile.label.clone(),
                value: tile.value.clone(),
                hint: tile.hint.clone(),
                warns: tile.warns,
                accessibility_label: tile.accessibility_label.clone(),
            })
            .collect(),
        calibration: detail
            .calibration
            .iter()
            .map(|line| line_of(actions, line))
            .collect(),
        calibration_note: detail.calibration_note.clone(),
        frame_sets: detail.frame_sets.iter().map(frame_set_of).collect(),
        merge_targets: detail
            .merge_targets
            .iter()
            .map(|target| MergeTargetDto {
                id: target.id.clone(),
                title: target.title.clone(),
            })
            .collect(),
        can_delete: detail.can_delete,
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionsDto {
    pub summary: String,
    pub rows: Vec<SessionRowDto>,
    /// The session the window shows: the one asked for while it is in the list, else the first.
    pub selected: Option<String>,
    pub detail: Option<DetailDto>,
    pub time_zone: String,
    pub delete_hint: String,
}

/// The window "Manage Sessions" with the details of the session `wanted` (or the first one).
pub fn sessions_of(
    manager: &SessionManager,
    wanted: Option<&str>,
    time_zone: &str,
    actions: &mut ActionList,
) -> SessionsDto {
    let selected = manager.selection(wanted);
    let detail = manager
        .detail_of(selected.as_deref())
        .map(|detail| detail_of(actions, &detail));
    SessionsDto {
        summary: manager.summary.clone(),
        rows: manager.rows.iter().map(SessionRowDto::of).collect(),
        selected,
        detail,
        time_zone: time_zone.to_string(),
        delete_hint: SessionManager::delete_hint(),
    }
}
