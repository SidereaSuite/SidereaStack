//! The frame table as the window sees it (SIDEREA-257): the rows `FrameTable` makes for the project, filtered and sorted in Rust, and the
//! part of them the window asks for. The window draws only the rows that are in view, so a project of 5,000 frames sends a few dozen
//! small row objects per scroll instead of everything.
//!
//! What a row says and in which order the rows come is `stack_stacking::FrameTable`; this only turns it into JSON and remembers the last
//! answer, so scrolling does not sort again.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use stack_stacking::frame_table::{FrameSort, FrameSortKey};
use stack_stacking::{
    CaptureScope, FrameGroup, FrameProject, FrameStatus, FrameTable, FrameTableFilter,
    FrameTableInputs, FrameTableRow,
};

/// What the sidebar selected, as the window sends it: the sessions by their key (`CaptureScope::key`), the groups by their raw value.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase", default)]
pub struct FilterDto {
    pub scopes: Vec<String>,
    pub groups: Vec<String>,
    pub tiles: Vec<String>,
    /// Only these frames ("Review Selected Frames"); `null` for all.
    pub only: Option<Vec<String>>,
}

/// The column the table is sorted by and the direction; `null` is the natural order (group, session, time, name).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct SortDto {
    pub key: String,
    pub ascending: bool,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase", default)]
pub struct TableRequest {
    pub filter: FilterDto,
    pub sort: Option<SortDto>,
}

/// The scope a key names; "all" (and an empty key) is All Sessions.
pub fn scope_of_key(key: &str) -> CaptureScope {
    if key == CaptureScope::ALL_VALUE {
        return CaptureScope::all();
    }
    CaptureScope::new(CaptureScope::ids_of_key(key).into_iter().collect())
}

fn sort_key(name: &str) -> Option<FrameSortKey> {
    Some(match name {
        "name" => FrameSortKey::Name,
        "session" => FrameSortKey::Session,
        "captured" => FrameSortKey::Captured,
        "group" => FrameSortKey::Group,
        "filter" => FrameSortKey::Filter,
        "exposure" => FrameSortKey::Exposure,
        "gain" => FrameSortKey::Gain,
        "temperature" => FrameSortKey::Temperature,
        "status" => FrameSortKey::Status,
        "tile" => FrameSortKey::Tile,
        _ => return None,
    })
}

impl TableRequest {
    fn table_filter(&self) -> FrameTableFilter {
        FrameTableFilter {
            scopes: self
                .filter
                .scopes
                .iter()
                .map(|key| scope_of_key(key))
                .collect(),
            groups: self
                .filter
                .groups
                .iter()
                .filter_map(|group| FrameGroup::from_raw_value(group))
                .collect::<HashSet<_>>(),
            tiles: self.filter.tiles.iter().cloned().collect(),
            only: self
                .filter
                .only
                .as_ref()
                .map(|urls| urls.iter().map(PathBuf::from).collect::<BTreeSet<_>>()),
        }
    }

    fn table_sort(&self) -> Option<FrameSort> {
        let sort = self.sort.as_ref()?;
        Some(FrameSort {
            key: sort_key(&sort.key)?,
            ascending: sort.ascending,
        })
    }
}

/// The status of a row: what kind it is (the window picks the mark and the colour), the text, and the tooltip that lists every reason of
/// a marked frame.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub kind: &'static str,
    pub text: String,
    pub help: String,
}

impl StatusDto {
    fn of(row: &FrameTableRow) -> StatusDto {
        let kind = match &row.status {
            FrameStatus::Missing => "missing",
            FrameStatus::Unreadable(_) => "unreadable",
            FrameStatus::Skipped(_) => "skipped",
            FrameStatus::ExcludedBySession => "excludedBySession",
            FrameStatus::Excluded => "excluded",
            FrameStatus::Marked(_) => "marked",
            FrameStatus::Kept => "kept",
            FrameStatus::Warning(_) => "warning",
            FrameStatus::Ok => "ok",
            FrameStatus::Pending => "pending",
        };
        let text = row.status.text();
        let help = match &row.status {
            FrameStatus::Marked(reasons) => reasons
                .iter()
                .map(|reason| reason.text.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            _ => text.clone(),
        };
        StatusDto { kind, text, help }
    }
}

/// One row of the table. Only what a cell draws.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RowDto {
    pub url: String,
    pub file_name: String,
    pub group: &'static str,
    pub group_name: String,
    pub status: StatusDto,
    pub session: String,
    pub time: Option<String>,
    /// What a screen reader and the tooltip say for the time (the camera clock of a RAW frame says so).
    pub time_label: Option<String>,
    pub filter: Option<String>,
    pub exposure: String,
    pub gain: String,
    pub temperature: String,
    pub is_missing: bool,
    /// Left out of the stack by its own flag or its session, or missing: dimmed in every column.
    pub dimmed: bool,
    pub is_excluded: bool,
    pub is_marked: bool,
    pub is_kept: bool,
    /// The tile of a light in the mosaic mode, `null` elsewhere.
    pub tile: Option<String>,
}

impl RowDto {
    pub fn of(row: &FrameTableRow) -> RowDto {
        RowDto {
            url: row.url.to_string_lossy().into_owned(),
            file_name: row.file_name(),
            group: row.group.raw_value(),
            group_name: row.group.title(),
            status: StatusDto::of(row),
            session: row.session_title.clone(),
            time: row.capture_time.clone(),
            time_label: row.capture_time_label(),
            filter: row.filter.clone(),
            exposure: row.exposure_text(),
            gain: row.gain_text(),
            temperature: row.temperature_text(),
            is_missing: row.is_missing,
            dimmed: row.is_excluded_from_stack() || row.is_missing,
            is_excluded: row.is_excluded,
            is_marked: row.is_marked(),
            is_kept: row.is_kept,
            tile: row.tile.as_ref().map(|tile| tile.title.clone()),
        }
    }
}

/// The counts above the table (`FrameTable::summary_of`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryDto {
    pub frames: usize,
    pub sessions: usize,
    pub marked: usize,
    pub excluded: usize,
    pub text: String,
}

/// What `frames_table` answers: how many rows the table has and the counts of what it shows.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TableDto {
    pub count: usize,
    pub summary: SummaryDto,
    pub revision: u64,
}

/// The rows of the last answer, sorted, with what they were made from.
pub struct TableCache {
    revision: u64,
    inputs_revision: u64,
    request: TableRequest,
    rows: Vec<FrameTableRow>,
    summary: SummaryDto,
}

impl TableCache {
    /// Builds the table of the project. `inputs` are what the table knows besides the project (the analysis, the fit checks).
    pub fn build(
        project: &FrameProject,
        inputs: &FrameTableInputs,
        revision: u64,
        inputs_revision: u64,
        request: &TableRequest,
    ) -> TableCache {
        let all = FrameTable::rows_of(project, inputs);
        let filtered = FrameTable::filtered(&all, &request.table_filter());
        let rows = FrameTable::sorted(&filtered, request.table_sort());
        let summary = FrameTable::summary_of(&rows);
        TableCache {
            revision,
            inputs_revision,
            request: request.clone(),
            summary: SummaryDto {
                frames: summary.frames,
                sessions: summary.sessions,
                marked: summary.marked,
                excluded: summary.excluded,
                text: summary.text(),
            },
            rows,
        }
    }

    /// Whether this answer is still the answer to the same question about the same project.
    pub fn is_for(&self, revision: u64, inputs_revision: u64, request: &TableRequest) -> bool {
        self.revision == revision
            && self.inputs_revision == inputs_revision
            && &self.request == request
    }

    pub fn dto(&self) -> TableDto {
        TableDto {
            count: self.rows.len(),
            summary: self.summary.clone(),
            revision: self.revision,
        }
    }

    pub fn rows(&self) -> &[FrameTableRow] {
        &self.rows
    }

    /// The rows `start..end` (cut to what there is).
    pub fn slice(&self, start: usize, end: usize) -> Vec<RowDto> {
        let end = end.min(self.rows.len());
        let start = start.min(end);
        self.rows[start..end].iter().map(RowDto::of).collect()
    }

    /// Every url of the table in its order: what select all and the keys of the table step through.
    pub fn urls(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|row| row.url.to_string_lossy().into_owned())
            .collect()
    }
}
