//! The window "Manage Sessions" (Swift: `SessionManager.swift`, SIDEREA-109). A list of the sessions of the lights and, for the one
//! chosen, its name and night, four tiles (lights, exposure, FWHM, sensor temperature), how its lights are calibrated, the
//! calibration frames that count for it, a note, and what can be done with it (leave it out of the stack, merge it into another
//! session, delete it). Everything the window shows and every change it offers is decided here, from the project, the measurements
//! and the `CalibrationMatrix`, so every front end gets the same window. The calibration lines are the matrix's cells, read again,
//! never a second answer to "what does this session get". English only (localization is SIDEREA-252).

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::calibration_matrix::{Action, CalibrationMatrix, CellId, Origin};
use crate::calibration_sets::FrameSets;
use crate::frame_listing::FrameListing;
use crate::frame_project::{FrameEntry, FrameProject};
use crate::frame_table::{FrameTable, FrameTableInputs, FrameTableRow};
use crate::master_library::MasterKind;
use crate::session_calibration::SessionMap;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::time::{CaptureTime, Moment, TextStyle};

const DASH: &str = "—";

/// Where a session comes from: a night of lights, the lights without a readable DATE-OBS, or a session the user made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Night,
    NoDate,
    Manual,
}

impl SessionKind {
    /// The Swift case name ("night", "noDate", "manual").
    pub fn raw_value(self) -> &'static str {
        match self {
            SessionKind::Night => "night",
            SessionKind::NoDate => "noDate",
            SessionKind::Manual => "manual",
        }
    }
}

/// A session in the list on the left.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionRow {
    /// The `CaptureSession::id`.
    pub id: String,
    /// The name, else the date of the night.
    pub title: String,
    pub kind: SessionKind,
    /// All lights of the session, also the ones left out one by one.
    pub light_count: usize,
    /// One line: the night (where the title is a name) and the filters with their count and exposure time, "20 Apr 2026 · CL 36 × 180 s".
    pub meta: String,
    /// The whole session is left out of the stack. The row says so in words, not only by its dot.
    pub is_excluded: bool,
    /// "Title, 36 lights, meta, Excluded" for VoiceOver.
    pub accessibility_label: String,
}

impl SessionRow {
    pub fn count_text(&self) -> String {
        self.light_count.to_string()
    }

    /// The mark in the list; `None` unless the session is excluded.
    pub fn excluded_mark(&self) -> Option<&'static str> {
        self.is_excluded.then_some(SessionManager::EXCLUDED_WORD)
    }
}

/// Which of the four tiles above the calibration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileId {
    Lights,
    Exposure,
    Fwhm,
    Sensor,
}

impl TileId {
    pub fn raw_value(self) -> &'static str {
        match self {
            TileId::Lights => "lights",
            TileId::Exposure => "exposure",
            TileId::Fwhm => "fwhm",
            TileId::Sensor => "sensor",
        }
    }
}

/// One of the four tiles above the calibration.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionTile {
    pub id: TileId,
    pub label: String,
    pub value: String,
    /// Under the value; empty where there is nothing to add.
    pub hint: String,
    /// The value is off against what it is compared with (the sensor against the darks).
    pub warns: bool,
    /// "Label, value, hint" for VoiceOver; "Warning: " in front where `warns`.
    pub accessibility_label: String,
}

/// The flat, a dark or the bias of a calibration line: one cell of the matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationPart {
    /// The matrix cell this is; a click on it opens the matrix with this cell marked.
    pub cell: CellId,
    /// "Flat CL", "Dark 180 s", "Bias".
    pub title: String,
    /// "28 frames", "No flat", "Without flat".
    pub text: String,
    pub origin: Origin,
    /// "All Sessions", "Only this session", "Shared with other sessions", "Missing".
    pub origin_text: String,
    pub warns: bool,
    pub accessibility_label: String,
}

/// The switch "Without flat" of a line: what turning it does is the matrix's action.
#[derive(Debug, Clone, PartialEq)]
pub struct WithoutFlat {
    pub is_on: bool,
    /// The session is left out of the stack, so its choices count for nothing and are only shown.
    pub is_read_only: bool,
    pub action: Action,
}

/// The calibration of the lights of one filter: its flat, the dark of each exposure time, the bias.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationLine {
    /// The filter, or "No filter".
    pub filter: String,
    /// "36 × 180 s", several exposure times joined by commas.
    pub lights: String,
    pub flat: CalibrationPart,
    pub darks: Vec<CalibrationPart>,
    pub bias: Option<CalibrationPart>,
    pub without_flat: Option<WithoutFlat>,
}

impl CalibrationLine {
    /// Swift: `id` (the flat's column).
    pub fn id(&self) -> &str {
        &self.flat.cell.column
    }
}

/// A set of flats, darks or bias that counts for the session: all of them in the project when they are in All Sessions, or the ones
/// assigned to it, alone or with other sessions.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSetLine {
    pub id: String,
    pub group: FrameGroup,
    /// "Flats CL · 30 frames · 22 Apr 2026".
    pub title: String,
    /// Where the frames count: "All Sessions", "Only this session", "Shared with 21 Apr 2026" — with "(not needed here)" behind it
    /// where none of the session's lights use them.
    pub scope: String,
    pub is_used: bool,
    /// The frames, which the "Sessions…" menu of the Frames step assigns (`FrameListing::session_menu`).
    pub urls: BTreeSet<PathBuf>,
    /// Whether assigning them to sessions means anything here: not in a project that counts as one session, and not for a session
    /// left out of the stack, where giving it a set of All Sessions would take that set from the others.
    pub can_assign: bool,
    pub accessibility_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MergeTarget {
    pub id: String,
    pub title: String,
}

/// The right half for one session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionDetail {
    pub id: String,
    /// The title now: the name, else the date.
    pub title: String,
    /// The name the user gave; empty while the title is the date. The field starts from it.
    pub name: String,
    /// The field's placeholder: what the title is without a name.
    pub placeholder: String,
    /// Names and nights are only shown where there is nothing to change ("No Date").
    pub can_rename: bool,
    /// "20 Apr 2026 · 21:14 – 03:52", "No Date", "Made by hand".
    pub night: String,
    pub notes: String,
    pub is_excluded: bool,
    pub tiles: Vec<SessionTile>,
    pub calibration: Vec<CalibrationLine>,
    /// Under an empty calibration: why there is none.
    pub calibration_note: Option<String>,
    pub frame_sets: Vec<FrameSetLine>,
    /// The other sessions, in the order of the list.
    pub merge_targets: Vec<MergeTarget>,
    pub can_delete: bool,
}

/// A change the window can make to a session. Each one is exactly what the Frames step's context menu makes (`rename_session`,
/// `set_session_excluded`, `merge_session`, `delete_session`), plus the note. A new session is `FrameProject::new_session`, which
/// hands back the id the package gave it (Swift: `SessionManager.Action`).
#[derive(Debug, Clone, PartialEq)]
pub enum SessionAction {
    /// An empty name goes back to the date of a night; a session made by hand keeps its name.
    Rename {
        id: String,
        to: String,
    },
    SetNotes {
        id: String,
        text: String,
    },
    SetExcluded {
        id: String,
        is_excluded: bool,
    },
    Merge {
        id: String,
        into: String,
    },
    Delete(String),
}

/// What the window "Manage Sessions" shows for the sessions of a project.
#[derive(Debug, Clone)]
pub struct SessionManager {
    /// "3 nights · 1 without date · 133 lights · 9 h 18 min exposure". The exposure is that of the lights that go into the stack, so a
    /// session left out of it adds none.
    pub summary: String,
    pub rows: Vec<SessionRow>,
    context: Context,
}

/// What the details are made from. The list and the summary are made at once; the details are made for the session asked for
/// (`detail_of`), so the window does not build the calibration and the lists of calibration frames of every session whenever it is
/// drawn.
#[derive(Debug, Clone)]
struct Context {
    project: FrameProject,
    matrix: CalibrationMatrix,
    list: Vec<CaptureSession>,
    /// The table rows of the lights of each session (loaded and missing).
    light_rows: BTreeMap<String, Vec<FrameTableRow>>,
    /// The lights of each session that go into the stack by their own flag (a session left out is not looked at here).
    stacked_lights: BTreeMap<String, Vec<SessionFrame>>,
    /// The median FWHM of the project's stack, which a session is compared with.
    project_fwhm: Option<f64>,
}

/// A frame count and exposure time of one filter's lights: (filter, label, count).
type GroupLine = (Option<String>, Option<String>, usize);

impl SessionManager {
    /// Swift: `excludedWord`.
    pub const EXCLUDED_WORD: &'static str = "Excluded";

    /// Under Merge and Delete, always.
    pub fn delete_hint() -> String {
        tr(
            "Automatic sessions come from the lights; only sessions you made yourself can be deleted.",
        )
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The details of every session, in the order of the list. Made on the call; the window asks for one session at a time.
    pub fn details(&self) -> Vec<SessionDetail> {
        self.context
            .list
            .iter()
            .map(|session| self.make_detail(session))
            .collect()
    }

    pub fn detail_of(&self, id: Option<&str>) -> Option<SessionDetail> {
        let id = id?;
        self.context
            .list
            .iter()
            .find(|session| session.id == id)
            .map(|session| self.make_detail(session))
    }

    /// The session to show: `id` while it is in the list, else the first one.
    pub fn selection(&self, id: Option<&str>) -> Option<String> {
        if let Some(id) = id
            && self.rows.iter().any(|row| row.id == id)
        {
            return Some(id.to_string());
        }
        self.rows.first().map(|row| row.id.clone())
    }

    /// The session to show once `id` is gone (merged or deleted): the next in the list, else the one before it.
    pub fn neighbor_of(&self, id: &str) -> Option<String> {
        let Some(index) = self.rows.iter().position(|row| row.id == id) else {
            return self.rows.first().map(|row| row.id.clone());
        };
        if index + 1 < self.rows.len() {
            return Some(self.rows[index + 1].id.clone());
        }
        (index > 0).then(|| self.rows[index - 1].id.clone())
    }

    // MARK: Texts

    pub fn lights_text(count: usize) -> String {
        if count == 1 {
            tr("1 light")
        } else {
            trf("%lld lights", &[&count])
        }
    }

    /// "1 h 48 min", "45 min", "30 s", "2 h". Whole minutes from a minute on. The one text for a total exposure time: the Stack step,
    /// the Manage Sessions window and the frame report all write it. The number is rounded before the unit is chosen (59.6 s is
    /// "1 min", not "60 s"), and a value no header can sensibly hold (NaN, infinity, 1E30) is clamped.
    pub fn duration_text(seconds: f64) -> String {
        let seconds = if seconds.is_finite() {
            seconds.clamp(0.0, 1e12)
        } else {
            0.0
        };
        if seconds.round() < 60.0 {
            return trf("%lld s", &[&(seconds.round() as i64)]);
        }
        let minutes = (seconds / 60.0).round() as i64;
        let (hours, rest) = (minutes / 60, minutes % 60);
        if hours == 0 {
            return trf("%lld min", &[&rest]);
        }
        if rest == 0 {
            return trf("%lld h", &[&hours]);
        }
        trf("%1$lld h %2$lld min", &[&hours, &rest])
    }

    /// "2.8 px" with one decimal.
    pub fn pixels_text(value: f64) -> String {
        trf("%@ px", &[&format!("{:.1}", value)])
    }

    /// "CL 36 × 180 s", or "CL 3 frames" where the lights name no exposure time.
    fn group_text(filter: Option<&str>, count: usize, label: Option<&str>) -> String {
        let name = filter.unwrap_or(StackingSession::NO_FILTER_NAME);
        match label {
            Some(label) => trf("%1$@ %2$lld × %3$@ s", &[&name, &count, &label]),
            None => trf(
                "%1$@ · %2$@",
                &[&name, &CalibrationMatrix::frame_count(count)],
            ),
        }
    }

    fn median(values: &[f64]) -> Option<f64> {
        if values.is_empty() {
            return None;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let middle = sorted.len() / 2;
        Some(if sorted.len().is_multiple_of(2) {
            (sorted[middle - 1] + sorted[middle]) / 2.0
        } else {
            sorted[middle]
        })
    }

    fn kind_of(id: &str) -> SessionKind {
        if id == CaptureSession::NO_DATE_ID {
            SessionKind::NoDate
        } else if id.starts_with(CaptureSession::NIGHT_PREFIX) {
            SessionKind::Night
        } else {
            SessionKind::Manual
        }
    }

    /// The filters of some lights with their number and exposure time.
    fn group_lines(frames: &[SessionFrame]) -> Vec<GroupLine> {
        FrameSets::plain(frames, &[], &[], &[])
            .lights
            .into_iter()
            .flat_map(|set| {
                let filter = set.filter.clone();
                set.groups
                    .into_iter()
                    .map(move |group| (filter.clone(), group.label.clone(), group.frames.len()))
            })
            .collect()
    }

    // MARK: Building

    /// Swift: `init(project:matrix:inputs:locale:)`.
    pub fn new(
        project: &FrameProject,
        matrix: &CalibrationMatrix,
        inputs: &FrameTableInputs,
    ) -> SessionManager {
        let scopes = project.capture_scope_map();
        let list = project.session_list_with(&scopes);
        let table_rows = FrameTable::rows_of(project, inputs);

        // The lights of every session: the table rows (loaded and missing) and the frames that go into the stack.
        let mut light_rows: BTreeMap<String, Vec<FrameTableRow>> = BTreeMap::new();
        for row in table_rows
            .iter()
            .filter(|row| row.group == FrameGroup::Lights)
        {
            if let Some(id) = row.scope.single_session() {
                light_rows
                    .entry(id.to_string())
                    .or_default()
                    .push(row.clone());
            }
        }
        let mut stacked_lights: BTreeMap<String, Vec<SessionFrame>> = BTreeMap::new();
        for frame in project.session[FrameGroup::Lights]
            .iter()
            .filter(|frame| !project.is_excluded(&frame.url))
        {
            if let Some(id) = scopes
                .get(&frame.url)
                .and_then(CaptureScope::single_session)
            {
                stacked_lights
                    .entry(id.to_string())
                    .or_default()
                    .push(frame.clone());
            }
        }
        let project_fwhm = Self::median(
            &table_rows
                .iter()
                .filter(|row| row.group == FrameGroup::Lights && !row.is_excluded_from_stack())
                .filter_map(|row| row.metrics.as_ref().and_then(|metrics| metrics.fwhm))
                .collect::<Vec<_>>(),
        );

        let mut rows: Vec<SessionRow> = Vec::new();
        let mut total_lights = 0;
        let mut total_exposure = 0.0;
        let (mut nights, mut no_date, mut manual, mut excluded_sessions) = (0, 0, 0, 0);

        for session in &list {
            let id = &session.id;
            let kind = Self::kind_of(id);
            let title = session.title();
            let excluded = project.is_session_excluded(id);
            let mine = light_rows.get(id).map_or(&[][..], Vec::as_slice);
            let stacked = stacked_lights.get(id).map_or(&[][..], Vec::as_slice);

            match kind {
                SessionKind::Night => nights += 1,
                SessionKind::NoDate => no_date += 1,
                SessionKind::Manual => manual += 1,
            }
            if excluded {
                excluded_sessions += 1;
            }
            total_lights += mine.len();
            // A session left out of the stack adds no exposure to the total.
            if !excluded {
                total_exposure += stacked
                    .iter()
                    .filter_map(|frame| frame.info.metadata.exposure_time)
                    .sum::<f64>();
            }

            let night: Option<String> = session
                .night
                .as_deref()
                .and_then(CaptureTime::display_date_of_night);
            let mut meta_parts: Vec<String> = Vec::new();
            if session.name.is_some()
                && let Some(night) = &night
            {
                meta_parts.push(night.clone());
            }
            meta_parts.extend(
                Self::group_lines(stacked)
                    .iter()
                    .map(|(filter, label, count)| {
                        Self::group_text(filter.as_deref(), *count, label.as_deref())
                    }),
            );
            let meta = if !meta_parts.is_empty() {
                meta_parts.join(" · ")
            } else if mine.is_empty() {
                tr("No lights yet")
            } else {
                tr("No lights in the stack")
            };
            let mut spoken = vec![title.clone(), Self::lights_text(mine.len()), meta.clone()];
            if excluded {
                spoken.push(Self::EXCLUDED_WORD.to_string());
            }
            rows.push(SessionRow {
                id: id.clone(),
                title,
                kind,
                light_count: mine.len(),
                meta,
                is_excluded: excluded,
                accessibility_label: spoken.join(", "),
            });
        }

        let mut parts: Vec<String> = Vec::new();
        if nights > 0 {
            parts.push(if nights == 1 {
                tr("1 automatic session")
            } else {
                trf("%lld automatic sessions", &[&nights])
            });
        }
        if no_date > 0 {
            parts.push(trf("%lld without date", &[&no_date]));
        }
        if manual > 0 {
            parts.push(trf("%lld made by hand", &[&manual]));
        }
        if !rows.is_empty() {
            parts.push(Self::lights_text(total_lights));
        }
        if total_exposure > 0.0 {
            parts.push(trf("%@ exposure", &[&Self::duration_text(total_exposure)]));
        }
        if excluded_sessions > 0 {
            parts.push(trf("Sessions excluded: %lld", &[&excluded_sessions]));
        }
        let summary = if rows.is_empty() {
            tr("No sessions yet")
        } else {
            parts.join(" · ")
        };

        SessionManager {
            summary,
            rows,
            context: Context {
                project: project.clone(),
                matrix: matrix.clone(),
                list,
                light_rows,
                stacked_lights,
                project_fwhm,
            },
        }
    }

    /// The right half for one session.
    fn make_detail(&self, session: &CaptureSession) -> SessionDetail {
        let context = &self.context;
        let project = &context.project;
        let matrix = &context.matrix;
        let scopes = project.capture_scope_map();
        let id = session.id.as_str();
        let kind = Self::kind_of(id);
        let title = session.title();
        let excluded = project.is_session_excluded(id);
        let mine: &[FrameTableRow] = context.light_rows.get(id).map_or(&[][..], Vec::as_slice);
        let stacked: &[SessionFrame] = context
            .stacked_lights
            .get(id)
            .map_or(&[][..], Vec::as_slice);
        let groups = Self::group_lines(stacked);
        let exposure: f64 = stacked
            .iter()
            .filter_map(|frame| frame.info.metadata.exposure_time)
            .sum();
        let row = matrix.rows.iter().find(|row| row.id == id);
        let night: Option<String> = session
            .night
            .as_deref()
            .and_then(CaptureTime::display_date_of_night);
        let groups_text = groups
            .iter()
            .map(|(filter, label, count)| {
                Self::group_text(filter.as_deref(), *count, label.as_deref())
            })
            .collect::<Vec<_>>()
            .join(" · ");

        // Night and period of the lights that carry a date, in the order of their real moments (a RAW frame's DATE-OBS is the camera
        // clock).
        let mut entries: BTreeMap<PathBuf, FrameEntry> = BTreeMap::new();
        for entry in project.entries_in(FrameGroup::Lights) {
            entries.entry(entry.url.clone()).or_insert(entry);
        }
        let dated: Vec<&FrameTableRow> = mine.iter().filter(|row| row.moment.is_some()).collect();
        let moment_of = |row: &&FrameTableRow| -> Moment { row.moment.unwrap_or(0) };
        let first_light = dated.iter().copied().reduce(|best, row| {
            if moment_of(&row) < moment_of(&best) {
                row
            } else {
                best
            }
        });
        let last_light = dated.iter().copied().reduce(|best, row| {
            if moment_of(&row) > moment_of(&best) {
                row
            } else {
                best
            }
        });
        let mut period: Option<String> = None;
        if let (Some(first), Some(last)) = (
            first_light.and_then(|row| entries.get(&row.url)),
            last_light.and_then(|row| entries.get(&row.url)),
        ) {
            // Lights of several nights (a session made by hand) name the nights, else the times alone could be of any day.
            let night_date = |entry: &FrameEntry| -> Option<String> {
                let scope = project.night_scope(entry.captured_at, entry.uses_camera_clock);
                let night_id = scope.single_session()?;
                CaptureTime::display_date_of_night(
                    night_id
                        .strip_prefix(CaptureSession::NIGHT_PREFIX)
                        .unwrap_or(night_id),
                )
            };
            let nights = night_date(first).and_then(|first_night| {
                night_date(last).map(|last_night| (first_night, last_night))
            });
            period = project.capture_span_text(
                first,
                last,
                nights
                    .as_ref()
                    .map(|(first, last)| (first.as_str(), last.as_str())),
                TextStyle::current(),
            );
        }
        let night_text = match kind {
            SessionKind::Night => [night.clone(), period.clone()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
            SessionKind::NoDate => tr("No Date"),
            SessionKind::Manual => period.clone().unwrap_or_else(|| tr("Made by hand")),
        };

        // Tiles.
        let own_excluded = mine.iter().filter(|row| row.is_excluded).count();
        let marked = mine
            .iter()
            .filter(|row| row.is_marked() && !row.is_excluded)
            .count();
        let mut lights_hint: Vec<String> = Vec::new();
        if own_excluded > 0 {
            lights_hint.push(trf("%lld excluded", &[&own_excluded]));
        }
        if marked > 0 {
            lights_hint.push(if marked == 1 {
                tr("1 marked")
            } else {
                trf("%lld marked", &[&marked])
            });
        }
        if mine.is_empty() {
            lights_hint.push(tr("No lights yet"));
        }

        let measured: Vec<f64> = mine
            .iter()
            .filter(|row| !row.is_excluded)
            .filter_map(|row| row.metrics.as_ref().and_then(|metrics| metrics.fwhm))
            .collect();
        let session_fwhm = Self::median(&measured);
        let fwhm_hint = if session_fwhm.is_none() {
            tr("Not measured yet")
        } else if let Some(project_fwhm) = context.project_fwhm {
            trf("Project: %@", &[&Self::pixels_text(project_fwhm)])
        } else {
            String::new()
        };

        // The sensor: the lights' mean temperature against each dark the lights get, one by one like the dark check does — the dark
        // set of the cell, or the finished master the project chose for it. A mean over all darks would hide a set that is off.
        let light_mean = StackingSession::mean_sensor_temperature(stacked);
        let mut darks_by_url: BTreeMap<&PathBuf, &SessionFrame> = BTreeMap::new();
        for frame in &project.session[FrameGroup::Darks] {
            darks_by_url.entry(&frame.url).or_insert(frame);
        }
        let mut lights_by_url: BTreeMap<&PathBuf, &SessionFrame> = BTreeMap::new();
        for frame in stacked {
            lights_by_url.entry(&frame.url).or_insert(frame);
        }
        let mut dark_temperatures: Vec<f64> = Vec::new();
        let mut has_dark = false;
        let mut sensor_warns = false;
        if let Some(row) = row {
            for (index, cell) in row.cells.iter().enumerate() {
                if matrix.columns[index].kind != MasterKind::Dark
                    || cell.origin == Origin::NotNeeded
                {
                    continue;
                }
                let temperature: Option<f64> = if let Some(master) = &cell.master {
                    master.temperature
                } else if !cell.source_frames.is_empty() {
                    let darks: Vec<SessionFrame> = cell
                        .source_frames
                        .iter()
                        .filter_map(|url| darks_by_url.get(url).map(|frame| (*frame).clone()))
                        .collect();
                    StackingSession::mean_sensor_temperature(&darks)
                } else {
                    continue;
                };
                has_dark = true;
                let Some(temperature) = temperature else {
                    continue;
                };
                dark_temperatures.push(temperature);
                let cell_lights: Vec<SessionFrame> = cell
                    .light_frames
                    .iter()
                    .filter_map(|url| lights_by_url.get(url).map(|frame| (*frame).clone()))
                    .collect();
                if let Some(cell_mean) = StackingSession::mean_sensor_temperature(&cell_lights)
                    && StackingSession::exceeds_temperature_tolerance(temperature, cell_mean)
                {
                    sensor_warns = true;
                }
            }
        }
        let mut seen_temperatures: BTreeSet<String> = BTreeSet::new();
        let dark_texts: Vec<String> = dark_temperatures
            .iter()
            .map(|temperature| FrameListing::temperature_text(*temperature))
            .filter(|text| seen_temperatures.insert(text.clone()))
            .collect();
        let sensor_hint = if has_dark {
            trf(
                "Darks: %@",
                &[&if dark_texts.is_empty() {
                    DASH.to_string()
                } else {
                    dark_texts.join(SessionMap::LIST_SEPARATOR)
                }],
            )
        } else {
            tr("No darks")
        };

        let tile = |id: TileId, label: &str, value: String, hint: String, warns: bool| {
            let spoken = [label.to_string(), value.clone(), hint.clone()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            SessionTile {
                id,
                label: label.to_string(),
                value,
                hint,
                warns,
                accessibility_label: if warns {
                    CalibrationMatrix::warned(&spoken)
                } else {
                    spoken
                },
            }
        };
        let exposure_hint = if excluded {
            [tr("Not stacked"), groups_text.clone()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        } else {
            groups_text.clone()
        };
        let tiles = vec![
            tile(
                TileId::Lights,
                &tr("Lights"),
                mine.len().to_string(),
                lights_hint.join(", "),
                false,
            ),
            tile(
                TileId::Exposure,
                &tr("Exposure"),
                if exposure > 0.0 {
                    Self::duration_text(exposure)
                } else {
                    DASH.to_string()
                },
                exposure_hint,
                false,
            ),
            tile(
                TileId::Fwhm,
                &tr("FWHM (median)"),
                session_fwhm.map_or_else(|| DASH.to_string(), Self::pixels_text),
                fwhm_hint,
                false,
            ),
            tile(
                TileId::Sensor,
                &tr("Sensor"),
                light_mean.map_or_else(|| DASH.to_string(), FrameListing::temperature_text),
                sensor_hint,
                sensor_warns,
            ),
        ];

        // Calibration: the cells of the matrix, one line per filter.
        let mut lines: Vec<CalibrationLine> = Vec::new();
        if let Some(row) = row {
            // `filter`: the line's filter, said before a dark or the bias, whose own title does not name it.
            let part = |index: usize, filter: Option<&str>| -> CalibrationPart {
                let cell = &row.cells[index];
                let column = &matrix.columns[index];
                let spoken = filter
                    .into_iter()
                    .chain([
                        column.title.as_str(),
                        cell.text.as_str(),
                        &cell.origin.title(),
                    ])
                    .collect::<Vec<_>>()
                    .join(", ");
                CalibrationPart {
                    cell: cell.id.clone(),
                    title: column.title.clone(),
                    text: cell.text.clone(),
                    origin: cell.origin,
                    origin_text: cell.origin.title().to_string(),
                    warns: cell.warns,
                    accessibility_label: if cell.warns {
                        CalibrationMatrix::warned(&spoken)
                    } else {
                        spoken
                    },
                }
            };
            let bias_index = matrix
                .columns
                .iter()
                .position(|column| column.kind == MasterKind::Bias);
            for (index, column) in matrix.columns.iter().enumerate() {
                if column.kind != MasterKind::Flat || row.cells[index].origin == Origin::NotNeeded {
                    continue;
                }
                let for_filter: Vec<&GroupLine> = groups
                    .iter()
                    .filter(|(filter, _, _)| {
                        StackingSession::same_filter(filter.as_deref(), column.label.as_deref())
                    })
                    .collect();
                let lights_text = for_filter
                    .iter()
                    .map(|(_, label, count)| match label {
                        Some(label) => trf("%1$lld × %2$@ s", &[&count, &label]),
                        None => CalibrationMatrix::frame_count(*count),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut dark_indexes: Vec<usize> = Vec::new();
                for (_, label, _) in &for_filter {
                    let wanted = CalibrationMatrix::dark_column_id(label.as_deref());
                    if let Some(dark_index) =
                        matrix.columns.iter().position(|column| column.id == wanted)
                        && !dark_indexes.contains(&dark_index)
                    {
                        dark_indexes.push(dark_index);
                    }
                }
                let flat_cell = &row.cells[index];
                let filter_name = column
                    .label
                    .clone()
                    .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
                lines.push(CalibrationLine {
                    filter: filter_name.clone(),
                    lights: lights_text,
                    flat: part(index, None),
                    darks: dark_indexes
                        .iter()
                        .map(|dark| part(*dark, Some(&filter_name)))
                        .collect(),
                    bias: bias_index.map(|bias| part(bias, Some(&filter_name))),
                    without_flat: flat_cell.popover.as_ref().and_then(|popover| {
                        popover.without_flat.as_ref().map(|choice| WithoutFlat {
                            is_on: choice.is_on,
                            is_read_only: popover.is_read_only,
                            action: choice.action.clone(),
                        })
                    }),
                });
            }
        }
        let calibration_note = lines.is_empty().then(|| tr("No lights to calibrate yet."));

        // Calibration frames that count for the session, in the sets the pipeline makes of them (`FrameSets`): a group, a filter or
        // an exposure time, and the sessions they are assigned to — not a day, so one master's frames are one line.
        let used_urls: BTreeSet<&PathBuf> = row
            .map(|row| {
                row.cells
                    .iter()
                    .flat_map(|cell| cell.source_frames.iter())
                    .collect()
            })
            .unwrap_or_default();
        let can_assign = !excluded && !(matrix.is_one_session && row.is_some());
        struct CalibrationFrame {
            frame: SessionFrame,
            group: FrameGroup,
            label: String,
            scope: CaptureScope,
        }
        let mut calibration_frames: Vec<CalibrationFrame> = Vec::new();
        // Darks are named after their set (times within the tolerance of each other), like `FrameSets` has them: from the darks that
        // count (`stacked_session`, as the pipeline and the matrix build them), an excluded one after the set it would fall into,
        // else its own.
        let dark_labels = StackingSession::exposure_labels_of_stacked(
            &project.session[FrameGroup::Darks],
            &project.stacked_session()[FrameGroup::Darks],
        );
        for group in [FrameGroup::Flats, FrameGroup::Darks, FrameGroup::Bias] {
            for frame in &project.session[group] {
                let scope = scopes
                    .get(&frame.url)
                    .cloned()
                    .unwrap_or_else(CaptureScope::all);
                if !(scope.is_all() || scope.contains(id)) {
                    continue;
                }
                let label = match group {
                    FrameGroup::Flats => {
                        StackingSession::filter_label(frame.info.metadata.filter.as_deref())
                            .unwrap_or_default()
                    }
                    FrameGroup::Darks => dark_labels.get(&frame.url).cloned().unwrap_or_default(),
                    _ => String::new(),
                };
                calibration_frames.push(CalibrationFrame {
                    frame: frame.clone(),
                    group,
                    label,
                    scope,
                });
            }
        }
        // Filters compare trimmed and ignoring case, like the pipeline.
        type SetKey = (FrameGroup, String, String);
        let mut grouped: BTreeMap<SetKey, (CaptureScope, Vec<&CalibrationFrame>)> = BTreeMap::new();
        for entry in &calibration_frames {
            let label = if entry.group == FrameGroup::Flats {
                entry.label.to_lowercase()
            } else {
                entry.label.clone()
            };
            grouped
                .entry((entry.group, label, entry.scope.key()))
                .or_insert_with(|| (entry.scope.clone(), Vec::new()))
                .1
                .push(entry);
        }
        let rank = |group: FrameGroup| -> usize {
            [FrameGroup::Flats, FrameGroup::Darks, FrameGroup::Bias]
                .iter()
                .position(|candidate| *candidate == group)
                .unwrap_or(0)
        };
        let mut keys: Vec<&SetKey> = grouped.keys().collect();
        keys.sort_by(|left, right| {
            let order = |key: &SetKey| -> (usize, f64, String, String) {
                (
                    rank(key.0),
                    if key.0 == FrameGroup::Darks {
                        key.1.parse::<f64>().unwrap_or(f64::INFINITY)
                    } else {
                        0.0
                    },
                    if key.0 == FrameGroup::Darks {
                        String::new()
                    } else {
                        key.1.clone()
                    },
                    key.2.clone(),
                )
            };
            let (a, b) = (order(left), order(right));
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.cmp(&b.2))
                .then(a.3.cmp(&b.3))
                .then(left.1.cmp(&right.1))
        });
        let mut frame_sets: Vec<FrameSetLine> = Vec::new();
        for key in keys {
            let (scope, entries) = &grouped[key];
            let label = entries
                .first()
                .map_or_else(|| key.1.clone(), |entry| entry.label.clone());
            let urls: BTreeSet<PathBuf> = entries
                .iter()
                .map(|entry| entry.frame.url.clone())
                .collect();
            let name = match key.0 {
                FrameGroup::Flats => format!(
                    "{} {}",
                    FrameGroup::Flats.title(),
                    if label.is_empty() {
                        StackingSession::NO_FILTER_NAME
                    } else {
                        &label
                    }
                ),
                FrameGroup::Darks => {
                    if label.is_empty() {
                        FrameGroup::Darks.title().to_string()
                    } else {
                        format!(
                            "{} {}",
                            FrameGroup::Darks.title(),
                            StackingSession::exposure_text_of_label(&label)
                        )
                    }
                }
                other => other.name().to_string(),
            };
            let frames: Vec<SessionFrame> =
                entries.iter().map(|entry| entry.frame.clone()).collect();
            let days = CalibrationMatrix::captured_days(&frames);
            let title = [
                Some(name),
                Some(CalibrationMatrix::frame_count(entries.len())),
                days,
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
            let is_used = urls.iter().any(|url| used_urls.contains(url));
            let mut scope_text = if scope.is_all() {
                Origin::AllSessions.title().to_string()
            } else if scope.single_session() == Some(id) {
                Origin::Own.title().to_string()
            } else {
                let others: Vec<String> = project
                    .session_ids_of(scope)
                    .into_iter()
                    .filter(|other| other != id)
                    .map(|other| project.capture_session_with_id(&other).title())
                    .collect();
                trf(
                    "Shared with %@",
                    &[&others.join(SessionMap::LIST_SEPARATOR)],
                )
            };
            if !is_used {
                scope_text = trf("%@ (not needed here)", &[&scope_text]);
            }
            frame_sets.push(FrameSetLine {
                id: format!("{}|{}|{}", key.0.raw_value(), key.1, key.2),
                group: key.0,
                accessibility_label: format!("{title}, {scope_text}"),
                title,
                scope: scope_text,
                is_used,
                urls,
                can_assign,
            });
        }

        SessionDetail {
            id: id.to_string(),
            title: title.clone(),
            name: project.session_name(id).unwrap_or_default(),
            placeholder: title,
            can_rename: project.can_rename_session(id),
            night: night_text,
            notes: project.session_notes(id),
            is_excluded: excluded,
            tiles,
            calibration: lines,
            calibration_note,
            frame_sets,
            merge_targets: context
                .list
                .iter()
                .filter(|other| other.id != id)
                .map(|other| MergeTarget {
                    id: other.id.clone(),
                    title: other.title(),
                })
                .collect(),
            can_delete: project.can_delete_session(id),
        }
    }
}

// MARK: - The project

impl FrameProject {
    /// The window "Manage Sessions" for the sessions of the lights. `matrix` is the one the calibration window shows
    /// (`calibration_matrix`), `inputs` the measurements of the review.
    pub fn session_manager(
        &self,
        matrix: &CalibrationMatrix,
        inputs: &FrameTableInputs,
    ) -> SessionManager {
        SessionManager::new(self, matrix, inputs)
    }

    /// Makes one change of the window, the same one the Frames step's session menu makes (Swift: `apply(_: SessionManager.Action)`).
    pub fn apply_session_action(&mut self, action: &SessionAction) {
        match action {
            SessionAction::Rename { id, to } => self.rename_session(id, Some(to)),
            SessionAction::SetNotes { id, text } => self.set_session_notes(id, Some(text)),
            SessionAction::SetExcluded { id, is_excluded } => {
                self.set_session_excluded(id, *is_excluded)
            }
            SessionAction::Merge { id, into } => self.merge_session(id, into),
            SessionAction::Delete(id) => self.delete_session(id),
        }
    }
}
