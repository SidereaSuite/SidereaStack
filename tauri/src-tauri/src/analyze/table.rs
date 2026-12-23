//! The table of the Analyze step (SIDEREA-259): one row per light with its measurements. Which rows there are and in which order is
//! `stack_stacking::FrameTable`; this turns them into what a cell draws and remembers the last answer, so scrolling does not sort again.
//! Only the rows in view are sent (the window asks for a range), like the Frames table.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use stack_stacking::frame_table::{FrameSort, FrameSortKey, ReferenceRole};
use stack_stacking::{
    FrameGroup, FrameStatus, FrameTable, FrameTableFilter, FrameTableInputs, FrameTableRow,
    ReferenceBlocker,
};

use crate::frames::table::{SortDto, StatusDto, SummaryDto};
use crate::l10n::tr;

/// What the window asks the table for: the frames of a review ("Review Selected Frames": only these) and the sort.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase", default)]
pub struct AnalyzeRequest {
    /// Only these lights; `null` for all.
    pub only: Option<Vec<String>>,
    /// `null` is the natural order of the table (session, time, name).
    pub sort: Option<SortDto>,
}

fn sort_key(name: &str) -> Option<FrameSortKey> {
    Some(match name {
        "name" => FrameSortKey::Name,
        "status" => FrameSortKey::Status,
        "session" => FrameSortKey::Session,
        "filter" => FrameSortKey::Filter,
        "stars" => FrameSortKey::Stars,
        "fwhm" => FrameSortKey::Fwhm,
        "roundness" => FrameSortKey::Roundness,
        "signal" => FrameSortKey::Signal,
        "background" => FrameSortKey::Background,
        "score" => FrameSortKey::Score,
        "alignedStars" => FrameSortKey::AlignedStars,
        _ => return None,
    })
}

impl AnalyzeRequest {
    /// The lights, narrowed to the frames of a review.
    pub fn table_filter(&self) -> FrameTableFilter {
        FrameTableFilter {
            groups: [FrameGroup::Lights].into_iter().collect(),
            only: self
                .only
                .as_ref()
                .map(|urls| urls.iter().map(PathBuf::from).collect::<BTreeSet<_>>()),
            ..FrameTableFilter::default()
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

fn status_of(row: &FrameTableRow) -> StatusDto {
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

/// Why "Use as Reference" is not offered for a frame (Swift: `ReferenceBlocker.message`).
pub fn blocker_text(blocker: ReferenceBlocker) -> String {
    match blocker {
        ReferenceBlocker::Missing => tr("The file is missing."),
        ReferenceBlocker::NotALight => tr("Only a light frame can be the reference."),
        ReferenceBlocker::Excluded => tr(
            "A frame left out of the stack cannot be the reference. Include it in the stack first.",
        ),
        ReferenceBlocker::NotMeasured => tr("The frame has not been measured yet."),
    }
}

/// Which cells the analysis marks the frame for, so the window draws them in the danger colour.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviationDto {
    pub stars: bool,
    pub fwhm: bool,
    pub roundness: bool,
    pub signal: bool,
    pub background: bool,
}

/// One row of the table. Only what a cell draws.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RowDto {
    pub url: String,
    pub file_name: String,
    pub status: StatusDto,
    pub session: String,
    pub filter: Option<String>,
    pub stars: String,
    pub fwhm: String,
    pub roundness: String,
    pub signal: String,
    pub background: String,
    pub score: String,
    pub aligned_stars: String,
    pub deviates: DeviationDto,
    pub is_missing: bool,
    /// Left out of the stack by its own flag or its session, or missing: dimmed in every column.
    pub dimmed: bool,
    pub is_excluded: bool,
    pub is_marked: bool,
    pub is_kept: bool,
    /// "manual" or "automatic" on the one frame the stack aligns onto.
    pub reference: Option<&'static str>,
    pub tile: Option<String>,
}

impl RowDto {
    pub fn of(row: &FrameTableRow) -> RowDto {
        let out = row.is_excluded_from_stack();
        let deviates = |metric| row.deviates(metric) && !out;
        use stack_stacking::frame_table::TableMetric;
        RowDto {
            url: row.url.to_string_lossy().into_owned(),
            file_name: row.file_name(),
            status: status_of(row),
            session: row.session_title.clone(),
            filter: row.filter.clone(),
            stars: row.stars_text(),
            fwhm: row.fwhm_text(),
            roundness: row.roundness_text(),
            signal: row.signal_text(),
            background: row.background_text(),
            score: row.score_text(),
            aligned_stars: row.aligned_stars_text(),
            deviates: DeviationDto {
                stars: deviates(TableMetric::Stars),
                fwhm: deviates(TableMetric::Fwhm),
                roundness: deviates(TableMetric::Roundness),
                signal: deviates(TableMetric::Signal),
                background: deviates(TableMetric::Background),
            },
            is_missing: row.is_missing,
            dimmed: out || row.is_missing,
            is_excluded: row.is_excluded,
            is_marked: row.is_marked(),
            is_kept: row.is_kept,
            reference: row.reference_role.map(|role| match role {
                ReferenceRole::Manual => "manual",
                ReferenceRole::Automatic => "automatic",
            }),
            tile: row.tile.as_ref().map(|tile| tile.title.clone()),
        }
    }
}

/// What `analyze_table` answers: how many rows the table has, the counts above it and what "Exclude All Marked" would do.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TableDto {
    pub count: usize,
    pub summary: SummaryDto,
    /// How many frames "Exclude All Marked" leaves out.
    pub to_exclude: usize,
    /// Only some frames are shown ("Review Selected Frames"): the bar offers "Show All".
    pub is_review: bool,
}

/// The rows of the last answer, sorted, with what they were made from.
pub struct TableCache {
    revision: u64,
    outcomes_revision: u64,
    request: AnalyzeRequest,
    /// Every light of the project, unfiltered: the series of the chart come from all of them.
    all: Vec<FrameTableRow>,
    rows: Vec<FrameTableRow>,
}

impl TableCache {
    pub fn build(
        project: &stack_stacking::FrameProject,
        inputs: &FrameTableInputs,
        revision: u64,
        outcomes_revision: u64,
        request: &AnalyzeRequest,
    ) -> TableCache {
        let everything = FrameTable::rows_of(project, inputs);
        let all = FrameTable::filtered(&everything, &AnalyzeRequest::default().table_filter());
        let filtered = FrameTable::filtered(&everything, &request.table_filter());
        let rows = FrameTable::sorted(&filtered, request.table_sort());
        TableCache {
            revision,
            outcomes_revision,
            request: request.clone(),
            all,
            rows,
        }
    }

    pub fn is_for(&self, revision: u64, outcomes_revision: u64, request: &AnalyzeRequest) -> bool {
        self.revision == revision
            && self.outcomes_revision == outcomes_revision
            && &self.request == request
    }

    pub fn dto(&self) -> TableDto {
        let summary = FrameTable::summary_of(&self.rows);
        TableDto {
            count: self.rows.len(),
            summary: SummaryDto {
                frames: summary.frames,
                sessions: summary.sessions,
                marked: summary.marked,
                excluded: summary.excluded,
                text: summary.text(),
            },
            to_exclude: FrameTable::marked_to_exclude(&self.rows).len(),
            is_review: self.request.only.is_some(),
        }
    }

    pub fn rows(&self) -> &[FrameTableRow] {
        &self.rows
    }

    /// Every light of the project (the chart's series, the reference).
    pub fn all(&self) -> &[FrameTableRow] {
        &self.all
    }

    pub fn slice(&self, start: usize, end: usize) -> Vec<RowDto> {
        let end = end.min(self.rows.len());
        let start = start.min(end);
        self.rows[start..end].iter().map(RowDto::of).collect()
    }

    pub fn urls(&self) -> Vec<String> {
        self.rows
            .iter()
            .map(|row| row.url.to_string_lossy().into_owned())
            .collect()
    }
}
