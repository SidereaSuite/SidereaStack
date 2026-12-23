//! The Frames step's table as pure logic (Swift: `FrameTable.swift`, SIDEREA-102): one row per frame with its header values,
//! measurements and status, the sidebar's filter, the sort keys, the summary line, "exclude all marked" and stepping through the
//! rows. The app only draws it. Texts are English only (SIDEREA-252); numbers are written like the Swift tests' `en_GB`.
//!
//! The analysis types (`FrameMetrics`, `FrameAssessment`, `AnalysisReason`, `FrameAlignment`, `StackReference`, the mosaic tile
//! layout) are SIDEREA-254's / SIDEREA-255's. The table reads only a few fields of them, so `FrameTableInputs` carries exactly
//! those, **filled by the analysis later** (`FrameTableInputs.assessments` is what `project.assessments(metrics:)` makes in Swift,
//! `reference` what `project.stackReference(assessments:)` finds). Until then a caller fills them by hand, as the tests do.

use crate::l10n::{tr, trf};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::frame_listing::FrameListing;
use crate::frame_project::{FrameEntry, FrameProject};
use crate::sessions::CaptureScope;
use crate::stacking_checks::StackingWarning;
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::text_order::localized_standard_compare;
use crate::time::{CaptureTime, Moment, TextStyle};

const DASH: &str = "—";

// MARK: - Inputs the analysis fills

/// The metric a mark is about, and so the table column that stands out (Swift: `AnalysisMetric`, which SIDEREA-254 ports).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TableMetric {
    Stars,
    Fwhm,
    Roundness,
    Signal,
    Background,
}

/// One reason the analysis marks a frame, as the table reads it (Swift: `AnalysisReason`): the metric and the words
/// ("only 11 % of the stars").
#[derive(Debug, Clone, PartialEq)]
pub struct TableMark {
    pub metric: TableMetric,
    pub text: String,
}

impl TableMark {
    pub fn new(metric: TableMetric, text: impl Into<String>) -> TableMark {
        TableMark {
            metric,
            text: text.into(),
        }
    }
}

/// What the table reads of `FrameMetrics` (SIDEREA-254): the numbers of the metric columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTableMetrics {
    pub stars: usize,
    pub fwhm: Option<f64>,
    pub background: f64,
    pub roundness: Option<f64>,
}

/// What the table reads of `FrameAssessment` (SIDEREA-254).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FrameTableAssessment {
    /// Why the analysis marks the frame, the worst first; empty if it does not.
    pub reasons: Vec<TableMark>,
    /// The frame's signal divided by the median signal of its group; `None` without one.
    pub signal_ratio: Option<f64>,
    /// How good the frame is among the lights of its group, higher is better; `None` for a frame that is not assessed.
    pub score: Option<f64>,
    /// The comparison group the analysis put the frame in (filter × exposure time over all sessions); `None` for a frame that is not
    /// assessed (Swift: `AnalysisGroupKey`).
    pub group: Option<String>,
}

/// Who chose the reference frame (Swift: `ReferenceRole`, SIDEREA-254/247).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceRole {
    Automatic,
    Manual,
}

/// The mosaic tile a light is in, as a row of the Frames table shows it (SIDEREA-156).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameTile {
    pub id: String,
    /// "Tile 3" or the name the user gave it.
    pub title: String,
    /// The user put the light there (Frame ▸ Tile) instead of its position deciding.
    pub is_manual: bool,
}

/// What the table knows besides the project: the measurements and the app's per-frame messages (Swift: `FrameTableInputs`).
#[derive(Debug, Clone, Default)]
pub struct FrameTableInputs {
    pub metrics: BTreeMap<PathBuf, FrameTableMetrics>,
    /// The analysis' verdict per frame (Swift: `project.assessments(metrics:)`); computed over the whole group, so a filtered table
    /// keeps its marks.
    pub assessments: BTreeMap<PathBuf, FrameTableAssessment>,
    /// The frame the stack aligns onto and who chose it (Swift: `project.stackReference(assessments:)`).
    pub reference: Option<(PathBuf, ReferenceRole)>,
    /// Frames that could not be read for review, with the message.
    pub failures: BTreeMap<PathBuf, String>,
    /// Frames the last stacking run left out, with the reason.
    pub skipped: BTreeMap<PathBuf, String>,
    /// The fit checks' messages by frame (`StackingWarning::messages_by_frame`).
    pub warnings: BTreeMap<PathBuf, String>,
    /// The number of stars the last stacking run's alignment found per frame (Swift: `FrameAlignment.stars`).
    pub aligned_stars: BTreeMap<PathBuf, usize>,
    /// The mosaic tile of each light that has one (`TileLayout.frameTiles`); empty outside the mosaic mode.
    pub tiles: BTreeMap<PathBuf, FrameTile>,
}

impl FrameTableInputs {
    /// The inputs of a table that only knows the fit checks' messages (Swift: the part of `FrameTableInputs.stored(project:folder:warnings:)`
    /// that needs no stored analysis; the measurements join it with SIDEREA-254).
    pub fn with_warnings(warnings: &[StackingWarning]) -> FrameTableInputs {
        FrameTableInputs {
            warnings: StackingWarning::messages_by_frame(warnings),
            ..FrameTableInputs::default()
        }
    }
}

// MARK: - Status

/// What a row of the frame table says in its status column. When several apply the first of `rank` wins, and the status column sorts
/// by it.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameStatus {
    /// The file was not found.
    Missing,
    /// The file could not be read for review.
    Unreadable(String),
    /// The last stacking run left the frame out, with the reason.
    Skipped(String),
    /// Its session is left out of the stack.
    ExcludedBySession,
    /// The frame itself is left out of the stack.
    Excluded,
    /// The analysis marks it: it stands out against the other lights of its filter and exposure time (worst reason first).
    Marked(Vec<TableMark>),
    /// The analysis marks it, but the user keeps it anyway.
    Kept,
    /// The fit checks have something to say about it.
    Warning(String),
    Ok,
    /// Not measured yet and nothing else to say.
    Pending,
}

impl FrameStatus {
    /// The status in words.
    pub fn text(&self) -> String {
        match self {
            FrameStatus::Missing => tr("File not found"),
            FrameStatus::Unreadable(message) | FrameStatus::Warning(message) => message.clone(),
            FrameStatus::Skipped(reason) => FrameListing::skipped_text(reason),
            FrameStatus::ExcludedBySession => tr("Session excluded"),
            FrameStatus::Excluded => tr("Excluded"),
            FrameStatus::Marked(reasons) => reasons
                .first()
                .map_or_else(String::new, |reason| reason.text.clone()),
            FrameStatus::Kept => tr("Kept anyway"),
            FrameStatus::Ok | FrameStatus::Pending => String::new(),
        }
    }

    /// Where the status sorts: the ones that need a look first.
    pub fn rank(&self) -> usize {
        match self {
            FrameStatus::Missing => 0,
            FrameStatus::Skipped(_) => 1,
            FrameStatus::ExcludedBySession => 2,
            FrameStatus::Excluded => 3,
            FrameStatus::Unreadable(_) => 4,
            FrameStatus::Marked(_) => 5,
            FrameStatus::Kept => 6,
            FrameStatus::Warning(_) => 7,
            FrameStatus::Ok => 8,
            FrameStatus::Pending => 9,
        }
    }
}

// MARK: - Row

/// A frame as a row of the frame table (Swift: `FrameTableRow`).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameTableRow {
    pub url: PathBuf,
    pub group: FrameGroup,
    pub scope: CaptureScope,
    /// "20 Apr 2026", "No Date", "All Sessions", or the name the user gave; the titles of the sessions one after the other for flats,
    /// darks and bias assigned to several.
    pub session_title: String,
    /// Where the session stands in the sidebar's list; sorts the session column.
    pub session_order: usize,
    pub captured_at: Option<Moment>,
    /// The moment the row is ordered by (`FrameProject::sort_moment_of`): `captured_at` for FITS, the camera's wall clock in the
    /// project's time zone for a camera RAW frame. The sort, the night chart and the session's first and last light read this.
    pub moment: Option<Moment>,
    /// DATE-OBS is the camera's wall clock (camera RAW), not UTC.
    pub uses_camera_clock: bool,
    /// "21:14", the local time of DATE-OBS; "02:40 CEST" in the hour that repeats when the clocks go back, "21:14 †" for the camera
    /// clock of a RAW frame, and with the date for calibration frames of all sessions (`FrameProject::capture_text_of`).
    pub capture_time: Option<String>,
    /// The calendar day of the clock reading in the medium form ("20 Apr 2026"), in the same zone as `capture_time`.
    pub capture_date: Option<String>,
    pub filter: Option<String>,
    pub exposure: Option<f64>,
    pub gain: Option<f64>,
    pub temperature: Option<f64>,
    pub metrics: Option<FrameTableMetrics>,
    /// The stars the last stacking run's alignment found in the frame; `None` before a run and for a frame it did not reach.
    pub aligned_stars: Option<usize>,
    /// Why the analysis marks the frame, the worst first; empty if it does not (or is not measured).
    pub reasons: Vec<TableMark>,
    pub signal_ratio: Option<f64>,
    pub score: Option<f64>,
    pub analysis_group: Option<String>,
    pub is_missing: bool,
    /// Left out of the stack by its own flag.
    pub is_excluded: bool,
    /// The user keeps the frame although the analysis marks it.
    pub is_kept: bool,
    /// Its session is left out of the stack.
    pub is_in_excluded_session: bool,
    pub status: FrameStatus,
    /// Set on the one frame the stack aligns onto: chosen by the user or picked from the measurements.
    pub reference_role: Option<ReferenceRole>,
    /// The mosaic tile of a light; `None` for other frames, for a light without a tile and outside the mosaic mode.
    pub tile: Option<FrameTile>,
}

impl FrameTableRow {
    pub fn file_name(&self) -> String {
        self.url
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    /// Marked by the analysis and not kept by the user.
    pub fn is_marked(&self) -> bool {
        !self.reasons.is_empty() && !self.is_kept
    }

    /// Whether the cell of this metric stands out: a reason of that metric, while the frame is marked.
    pub fn deviates(&self, metric: TableMetric) -> bool {
        self.is_marked() && self.reasons.iter().any(|reason| reason.metric == metric)
    }

    /// By its own flag or because its session is.
    pub fn is_excluded_from_stack(&self) -> bool {
        self.is_excluded || self.is_in_excluded_session
    }

    /// What VoiceOver and the tooltip say for the time: the text without the mark, and for a RAW frame that it is the camera's clock.
    pub fn capture_time_label(&self) -> Option<String> {
        let time = self.capture_time.as_ref()?;
        if !self.uses_camera_clock {
            return Some(time.clone());
        }
        let plain = time.replace(&format!(" {}", FrameProject::CAMERA_CLOCK_MARK), "");
        Some(trf("%@, camera clock", &[&plain]))
    }

    pub fn exposure_text(&self) -> String {
        self.exposure
            .map_or_else(|| DASH.to_string(), StackingSession::exposure_text)
    }

    pub fn gain_text(&self) -> String {
        self.gain
            .map_or_else(|| DASH.to_string(), StackingSession::gain_text)
    }

    pub fn temperature_text(&self) -> String {
        self.temperature
            .map_or_else(|| DASH.to_string(), FrameListing::temperature_text)
    }

    pub fn fwhm_text(&self) -> String {
        self.metrics
            .and_then(|metrics| metrics.fwhm)
            .map_or_else(|| DASH.to_string(), |value| format!("{value:.2}"))
    }

    pub fn stars_text(&self) -> String {
        self.metrics
            .map_or_else(|| DASH.to_string(), |metrics| metrics.stars.to_string())
    }

    pub fn aligned_stars_text(&self) -> String {
        self.aligned_stars
            .map_or_else(|| DASH.to_string(), |stars| stars.to_string())
    }

    pub fn background_text(&self) -> String {
        self.metrics.map_or_else(
            || DASH.to_string(),
            |metrics| format!("{:.3}", metrics.background),
        )
    }

    pub fn roundness_text(&self) -> String {
        self.metrics
            .and_then(|metrics| metrics.roundness)
            .map_or_else(|| DASH.to_string(), |value| format!("{value:.2}"))
    }

    pub fn signal_text(&self) -> String {
        self.signal_ratio.map_or_else(
            || DASH.to_string(),
            |ratio| format!("{:.0} %", ratio * 100.0),
        )
    }

    pub fn score_text(&self) -> String {
        self.score
            .map_or_else(|| DASH.to_string(), |score| format!("{score:.2}"))
    }
}

// MARK: - Filter and sort

/// What the sidebar has selected. Nothing selected in a section means everything of it; the sections combine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameTableFilter {
    pub scopes: HashSet<CaptureScope>,
    pub groups: HashSet<FrameGroup>,
    /// The mosaic tiles whose lights are shown (SIDEREA-156); lights without a tile are not.
    pub tiles: HashSet<String>,
    /// Limits the table to these frames ("Review Selected Frames"); `None` shows all.
    pub only: Option<BTreeSet<PathBuf>>,
}

impl FrameTableFilter {
    pub fn new() -> FrameTableFilter {
        FrameTableFilter::default()
    }

    pub fn is_active(&self) -> bool {
        !self.scopes.is_empty()
            || !self.groups.is_empty()
            || !self.tiles.is_empty()
            || self.only.is_some()
    }

    /// A click on a session: it alone is shown; with `extending` (⌘) it is added or taken out. A plain click on the only one shown
    /// goes back to all. Either way the review of selected frames (`only`) ends: the click chooses what to show.
    pub fn select_scope(&mut self, scope: CaptureScope, extending: bool) {
        self.only = None;
        select_in(&mut self.scopes, scope, extending);
    }

    /// Like `select_scope` for a group.
    pub fn select_group(&mut self, group: FrameGroup, extending: bool) {
        self.only = None;
        select_in(&mut self.groups, group, extending);
    }

    /// Like `select_scope` for a mosaic tile.
    pub fn select_tile(&mut self, tile: impl Into<String>, extending: bool) {
        self.only = None;
        select_in(&mut self.tiles, tile.into(), extending);
    }
}

fn select_in<T: std::hash::Hash + Eq>(set: &mut HashSet<T>, element: T, extending: bool) {
    if extending {
        if !set.remove(&element) {
            set.insert(element);
        }
    } else if set.len() == 1 && set.contains(&element) {
        set.clear();
    } else {
        set.clear();
        set.insert(element);
    }
}

/// The columns the table sorts by (Swift: `FrameSortKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameSortKey {
    Name,
    Session,
    Captured,
    Group,
    Filter,
    Exposure,
    Gain,
    Temperature,
    Fwhm,
    Stars,
    AlignedStars,
    Background,
    Roundness,
    Signal,
    Score,
    Status,
    /// The mosaic tile (SIDEREA-156).
    Tile,
}

/// A column and a direction. Unknown values (no exposure, not measured) sort last in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameSort {
    pub key: FrameSortKey,
    pub ascending: bool,
}

impl FrameSort {
    pub fn new(key: FrameSortKey) -> FrameSort {
        FrameSort {
            key,
            ascending: true,
        }
    }

    pub fn descending(key: FrameSortKey) -> FrameSort {
        FrameSort {
            key,
            ascending: false,
        }
    }
}

/// The counts above the table: "126 frames · 2 sessions · 1 marked · 0 excluded".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTableSummary {
    pub frames: usize,
    pub sessions: usize,
    pub marked: usize,
    pub excluded: usize,
}

impl FrameTableSummary {
    pub fn text(&self) -> String {
        [
            if self.frames == 1 {
                tr("1 frame")
            } else {
                trf("%lld frames", &[&self.frames])
            },
            if self.sessions == 1 {
                tr("1 session")
            } else {
                trf("%lld sessions", &[&self.sessions])
            },
            if self.marked == 1 {
                tr("1 marked")
            } else {
                trf("%lld marked", &[&self.marked])
            },
            trf("%lld excluded", &[&self.excluded]),
        ]
        .join(" · ")
    }
}

// MARK: - Sidebar

/// A session of the sidebar's list (Swift: `FrameSidebar.SessionEntry`).
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarSession {
    pub scope: CaptureScope,
    pub title: String,
    pub count: usize,
    pub is_excluded: bool,
}

/// A group of the sidebar's list (Swift: `FrameSidebar.GroupEntry`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarGroup {
    pub group: FrameGroup,
    pub count: usize,
}

/// The sessions and groups the Frames step's sidebar lists, with counts over all frames (the filter does not change them).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSidebar {
    pub sessions: Vec<SidebarSession>,
    pub groups: Vec<SidebarGroup>,
}

// MARK: - FrameTable

/// Swift: the enum `FrameTable`.
pub struct FrameTable;

/// The values of one row that differ between a loaded and a missing frame.
struct RowSource {
    url: PathBuf,
    group: FrameGroup,
    captured_at: Option<Moment>,
    moment: Option<Moment>,
    uses_camera_clock: bool,
    capture_time: Option<String>,
    capture_date: Option<String>,
    filter: Option<String>,
    exposure: Option<f64>,
    gain: Option<f64>,
    temperature: Option<f64>,
    is_missing: bool,
}

impl FrameTable {
    /// Every frame of the project, loaded and missing, in the natural order: group, then session (nights by date, sessions made by
    /// hand, "No Date", All Sessions last), then capture time, then file name. The marks come from the analysis
    /// (`FrameTableInputs::assessments`): per filter and exposure time over all sessions, whatever the filter shows, so a filtered
    /// table keeps its marks.
    pub fn rows_of(project: &FrameProject, inputs: &FrameTableInputs) -> Vec<FrameTableRow> {
        let scopes = project.capture_scope_map();
        let order = Self::session_order(project, &scopes);
        let out_sessions: BTreeSet<String> = project
            .capture_sessions
            .iter()
            .filter(|session| session.is_excluded)
            .map(|session| session.id.clone())
            .collect();
        let mut titles: HashMap<CaptureScope, String> = HashMap::new();
        let mut result = Vec::new();
        for group in FrameGroup::ALL {
            let mut sources: Vec<RowSource> = project
                .entries_in(group)
                .into_iter()
                .map(|entry| {
                    let scope = scopes.get(&entry.url).cloned().unwrap_or_default();
                    Self::source_of(project, &entry, &scope)
                })
                .collect();
            sources.extend(
                project
                    .missing_in(group)
                    .into_iter()
                    .map(|frame| RowSource {
                        url: frame.url.clone(),
                        group,
                        captured_at: None,
                        moment: None,
                        uses_camera_clock: false,
                        capture_time: None,
                        capture_date: None,
                        filter: None,
                        exposure: None,
                        gain: None,
                        temperature: None,
                        is_missing: true,
                    }),
            );
            for source in sources {
                let scope = scopes.get(&source.url).cloned().unwrap_or_default();
                let title = titles
                    .entry(scope.clone())
                    .or_insert_with(|| project.title_of(&scope))
                    .clone();
                result.push(Self::row(
                    project,
                    inputs,
                    source,
                    scope,
                    title,
                    &order,
                    &out_sessions,
                ));
            }
        }
        Self::sorted(&result, None)
    }

    fn source_of(project: &FrameProject, entry: &FrameEntry, scope: &CaptureScope) -> RowSource {
        RowSource {
            url: entry.url.clone(),
            group: entry.group,
            captured_at: entry.captured_at,
            moment: project.sort_moment_of(entry),
            uses_camera_clock: entry.uses_camera_clock,
            capture_time: project.capture_text_of(entry, scope, TextStyle::current()),
            capture_date: entry.captured_at.map(|captured| {
                CaptureTime::display_date_styled(
                    captured,
                    &project.clock_zone_of(entry),
                    TextStyle::current(),
                )
            }),
            filter: entry.filter.clone(),
            exposure: entry.exposure_time,
            gain: entry.gain,
            temperature: entry.sensor_temperature,
            is_missing: false,
        }
    }

    fn row(
        project: &FrameProject,
        inputs: &FrameTableInputs,
        source: RowSource,
        scope: CaptureScope,
        session_title: String,
        order: &HashMap<CaptureScope, usize>,
        out_sessions: &BTreeSet<String>,
    ) -> FrameTableRow {
        let url = &source.url;
        let in_excluded_session = scope.is_out(out_sessions);
        let is_excluded = project.is_excluded(url);
        let is_kept = project.is_kept(url);
        let metrics = inputs.metrics.get(url).copied();
        let assessment = inputs.assessments.get(url);
        let reasons = assessment.map_or_else(Vec::new, |found| found.reasons.clone());
        let status = if source.is_missing {
            FrameStatus::Missing
        } else if let Some(reason) = inputs.skipped.get(url) {
            FrameStatus::Skipped(reason.clone())
        } else if in_excluded_session {
            FrameStatus::ExcludedBySession
        } else if is_excluded {
            FrameStatus::Excluded
        } else if let Some(failure) = inputs.failures.get(url) {
            FrameStatus::Unreadable(failure.clone())
        } else if !reasons.is_empty() {
            if is_kept {
                FrameStatus::Kept
            } else {
                FrameStatus::Marked(reasons.clone())
            }
        } else if let Some(warning) = inputs.warnings.get(url) {
            FrameStatus::Warning(warning.clone())
        } else if source.group == FrameGroup::Lights && metrics.is_none() {
            FrameStatus::Pending
        } else {
            FrameStatus::Ok
        };
        FrameTableRow {
            group: source.group,
            session_title,
            session_order: order.get(&scope).copied().unwrap_or(usize::MAX),
            captured_at: source.captured_at,
            moment: source.moment,
            uses_camera_clock: source.uses_camera_clock,
            capture_time: source.capture_time,
            capture_date: source.capture_date,
            filter: StackingSession::filter_label(source.filter.as_deref()),
            exposure: source.exposure,
            gain: source.gain,
            temperature: source.temperature,
            metrics,
            aligned_stars: inputs.aligned_stars.get(url).copied(),
            reasons,
            signal_ratio: assessment.and_then(|found| found.signal_ratio),
            score: assessment.and_then(|found| found.score),
            analysis_group: assessment.and_then(|found| found.group.clone()),
            is_missing: source.is_missing,
            is_excluded,
            is_kept,
            is_in_excluded_session: in_excluded_session,
            status,
            reference_role: inputs
                .reference
                .as_ref()
                .filter(|(reference, _)| reference == url)
                .map(|(_, role)| *role),
            tile: inputs.tiles.get(url).cloned(),
            scope,
            url: source.url,
        }
    }

    /// The scopes in the order the sidebar lists them: the sessions as `FrameProject::session_list` has them, then what is assigned
    /// to several sessions or to one that has no lights (the sidebar lists neither), All Sessions last.
    fn session_order(
        project: &FrameProject,
        scopes: &BTreeMap<PathBuf, CaptureScope>,
    ) -> HashMap<CaptureScope, usize> {
        let mut order: HashMap<CaptureScope, usize> = HashMap::new();
        for (index, session) in project.session_list_with(scopes).iter().enumerate() {
            order.insert(CaptureScope::session(session.id.clone()), index);
        }
        let mut unlisted: Vec<CaptureScope> = scopes
            .values()
            .filter(|scope| !scope.is_all() && !order.contains_key(*scope))
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        unlisted.sort_by(|lhs, rhs| {
            project
                .sort_key_of(lhs)
                .cmp(&project.sort_key_of(rhs))
                .then_with(|| lhs.key().cmp(&rhs.key()))
        });
        for scope in unlisted {
            let next = order.len();
            order.insert(scope, next);
        }
        let next = order.len();
        order.insert(CaptureScope::all(), next);
        order
    }

    /// A session in the filter shows the frames that are for it, those assigned to it alone or with others; All Sessions shows the
    /// frames of All Sessions.
    pub fn filtered(rows: &[FrameTableRow], filter: &FrameTableFilter) -> Vec<FrameTableRow> {
        if !filter.is_active() {
            return rows.to_vec();
        }
        rows.iter()
            .filter(|row| {
                (filter.scopes.is_empty()
                    || filter.scopes.iter().any(|scope| {
                        if scope.is_all() {
                            row.scope.is_all()
                        } else {
                            scope.session_ids.is_subset(&row.scope.session_ids)
                        }
                    }))
                    && (filter.groups.is_empty() || filter.groups.contains(&row.group))
                    && (filter.tiles.is_empty()
                        || row
                            .tile
                            .as_ref()
                            .is_some_and(|tile| filter.tiles.contains(&tile.id)))
                    && filter
                        .only
                        .as_ref()
                        .is_none_or(|only| only.contains(&row.url))
            })
            .cloned()
            .collect()
    }

    /// The rows sorted by a column; without one, in the natural order `rows_of` returns them in. Ties fall back to it.
    pub fn sorted(rows: &[FrameTableRow], sort: Option<FrameSort>) -> Vec<FrameTableRow> {
        let mut result = rows.to_vec();
        result.sort_by(|lhs, rhs| {
            if let Some(sort) = sort {
                let order = Self::compare(lhs, rhs, sort);
                if order != Ordering::Equal {
                    return order;
                }
            }
            Self::natural_compare(lhs, rhs)
        });
        result
    }

    /// Whether `lhs` stands before `rhs` when sorted by `sort`, ties by the natural order. A strict order.
    pub fn precedes(lhs: &FrameTableRow, rhs: &FrameTableRow, sort: FrameSort) -> bool {
        let order = Self::compare(lhs, rhs, sort);
        (if order == Ordering::Equal {
            Self::natural_compare(lhs, rhs)
        } else {
            order
        }) == Ordering::Less
    }

    fn natural_compare(lhs: &FrameTableRow, rhs: &FrameTableRow) -> Ordering {
        lhs.group
            .cmp(&rhs.group)
            .then(lhs.session_order.cmp(&rhs.session_order))
            .then_with(|| compare_optional(&lhs.moment, &rhs.moment, true, |a, b| a.cmp(b)))
            .then_with(|| Self::compare_names(lhs, rhs))
    }

    fn compare_names(lhs: &FrameTableRow, rhs: &FrameTableRow) -> Ordering {
        localized_standard_compare(&lhs.file_name(), &rhs.file_name())
            .then_with(|| lhs.url.to_string_lossy().cmp(&rhs.url.to_string_lossy()))
    }

    fn compare(lhs: &FrameTableRow, rhs: &FrameTableRow, sort: FrameSort) -> Ordering {
        let up = sort.ascending;
        let numbers = |a: Option<f64>, b: Option<f64>| {
            compare_optional(&a, &b, up, |x, y| {
                x.partial_cmp(y).unwrap_or(Ordering::Equal)
            })
        };
        match sort.key {
            FrameSortKey::Name => directed(Self::compare_names(lhs, rhs), up),
            FrameSortKey::Session => numbers(
                Some(lhs.session_order as f64),
                Some(rhs.session_order as f64),
            ),
            FrameSortKey::Captured => {
                compare_optional(&lhs.moment, &rhs.moment, up, |a, b| a.cmp(b))
            }
            FrameSortKey::Group => numbers(
                Some(lhs.group as usize as f64),
                Some(rhs.group as usize as f64),
            ),
            FrameSortKey::Filter => compare_optional(&lhs.filter, &rhs.filter, up, |a, b| {
                localized_standard_compare(a, b)
            }),
            FrameSortKey::Exposure => numbers(lhs.exposure, rhs.exposure),
            FrameSortKey::Gain => numbers(lhs.gain, rhs.gain),
            FrameSortKey::Temperature => numbers(lhs.temperature, rhs.temperature),
            FrameSortKey::Fwhm => numbers(
                lhs.metrics.and_then(|metrics| metrics.fwhm),
                rhs.metrics.and_then(|metrics| metrics.fwhm),
            ),
            FrameSortKey::Stars => numbers(
                lhs.metrics.map(|metrics| metrics.stars as f64),
                rhs.metrics.map(|metrics| metrics.stars as f64),
            ),
            FrameSortKey::AlignedStars => numbers(
                lhs.aligned_stars.map(|stars| stars as f64),
                rhs.aligned_stars.map(|stars| stars as f64),
            ),
            FrameSortKey::Background => numbers(
                lhs.metrics.map(|metrics| metrics.background),
                rhs.metrics.map(|metrics| metrics.background),
            ),
            FrameSortKey::Roundness => numbers(
                lhs.metrics.and_then(|metrics| metrics.roundness),
                rhs.metrics.and_then(|metrics| metrics.roundness),
            ),
            FrameSortKey::Signal => numbers(lhs.signal_ratio, rhs.signal_ratio),
            FrameSortKey::Score => numbers(lhs.score, rhs.score),
            FrameSortKey::Status => numbers(
                Some(lhs.status.rank() as f64),
                Some(rhs.status.rank() as f64),
            ),
            FrameSortKey::Tile => compare_optional(
                &lhs.tile.as_ref().map(|tile| tile.title.clone()),
                &rhs.tile.as_ref().map(|tile| tile.title.clone()),
                up,
                |a, b| localized_standard_compare(a, b),
            ),
        }
    }

    // MARK: Counts and actions

    pub fn summary_of(rows: &[FrameTableRow]) -> FrameTableSummary {
        let mut sessions: BTreeSet<&str> = BTreeSet::new();
        for row in rows {
            sessions.extend(row.scope.session_ids.iter().map(String::as_str));
        }
        FrameTableSummary {
            frames: rows.len(),
            sessions: sessions.len(),
            marked: rows.iter().filter(|row| row.is_marked()).count(),
            excluded: rows
                .iter()
                .filter(|row| row.is_excluded_from_stack())
                .count(),
        }
    }

    /// The frames "Exclude All Marked" leaves out: the marked ones that are still in the stack. A kept frame is never one of them.
    pub fn marked_to_exclude(rows: &[FrameTableRow]) -> BTreeSet<PathBuf> {
        rows.iter()
            .filter(|row| row.is_marked() && !row.is_excluded_from_stack())
            .map(|row| row.url.clone())
            .collect()
    }

    /// The frame after (`delta` 1) or before (-1) `current` in `rows`, wrapping around; with `skipping_excluded` the frames left out
    /// of the stack are passed over. Without a current frame (or one that is not in `rows`) it starts at the first (forward) or last
    /// (backward) frame. `None` for no rows.
    pub fn step(
        current: Option<&Path>,
        delta: i64,
        rows: &[FrameTableRow],
        skipping_excluded: bool,
    ) -> Option<PathBuf> {
        if rows.is_empty() {
            return None;
        }
        let Some(index) = current.and_then(|url| rows.iter().position(|row| row.url == url)) else {
            return if delta >= 0 {
                rows.first()
            } else {
                rows.last()
            }
            .map(|row| row.url.clone());
        };
        let skipping: BTreeSet<usize> = if skipping_excluded {
            (0..rows.len())
                .filter(|index| rows[*index].is_excluded_from_stack())
                .collect()
        } else {
            BTreeSet::new()
        };
        Some(
            rows[review_step(index, delta, rows.len(), &skipping)]
                .url
                .clone(),
        )
    }

    /// The sessions and groups the sidebar lists, with their counts.
    pub fn sidebar_of(project: &FrameProject) -> FrameSidebar {
        let scopes = project.capture_scope_map();
        // A frame counts for every session it is assigned to; All Sessions has the frames that are assigned to none.
        let mut counts: HashMap<CaptureScope, usize> = HashMap::new();
        for scope in scopes.values() {
            if scope.is_all() {
                *counts.entry(CaptureScope::all()).or_default() += 1;
            } else {
                for id in &scope.session_ids {
                    *counts.entry(CaptureScope::session(id.clone())).or_default() += 1;
                }
            }
        }
        let mut sessions: Vec<SidebarSession> = project
            .session_list_with(&scopes)
            .into_iter()
            .map(|session| {
                let scope = CaptureScope::session(session.id.clone());
                SidebarSession {
                    count: counts.get(&scope).copied().unwrap_or(0),
                    title: session.title(),
                    is_excluded: session.is_excluded,
                    scope,
                }
            })
            .collect();
        if let Some(all) = counts.get(&CaptureScope::all()) {
            sessions.push(SidebarSession {
                scope: CaptureScope::all(),
                title: project.title_of(&CaptureScope::all()),
                count: *all,
                is_excluded: false,
            });
        }
        let groups = FrameListing::shown_groups(project)
            .into_iter()
            .map(|group| SidebarGroup {
                group,
                count: project.session[group].len() + project.missing_in(group).len(),
            })
            .collect();
        FrameSidebar { sessions, groups }
    }
}

/// The frame after (`delta` 1) or before (-1) `index`, wrapping around and passing over the indices in `skipping`. Stays at `index`
/// when every other frame is skipped (Swift: `FrameReview.step(from:by:count:skipping:)`, whose home is SIDEREA-254).
pub fn review_step(index: usize, delta: i64, count: usize, skipping: &BTreeSet<usize>) -> usize {
    if count == 0 {
        return index;
    }
    let count_i = count as i64;
    let mut candidate = index as i64;
    for _ in 0..count {
        candidate = (candidate + delta).rem_euclid(count_i);
        if !skipping.contains(&(candidate as usize)) {
            return candidate as usize;
        }
    }
    index
}

fn directed(order: Ordering, ascending: bool) -> Ordering {
    if ascending { order } else { order.reverse() }
}

/// Compares two optional values; an unknown one is last whichever way the direction goes.
fn compare_optional<T>(
    lhs: &Option<T>,
    rhs: &Option<T>,
    ascending: bool,
    compare: impl Fn(&T, &T) -> Ordering,
) -> Ordering {
    match (lhs, rhs) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => directed(compare(a, b), ascending),
    }
}
