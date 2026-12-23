//! Swift: `FrameReportRecord` (SIDEREA-112). What went into one stack, saved next to the result file (`<result>.frames.json`). The frame
//! report (PDF and CSV) is made from this record alone, so it can be exported long after the run, when the project's frames and
//! masters may have changed. Everything in it is a fact of the run: the plan's lights and calibration ([`StackBasis`]), what the run
//! left out ([`StackRunEvents`](crate::stack_basis::StackRunEvents)), the header values of each file, the measurements of the Analyze
//! step where stored, and the calibration matrix as the project had it at the start.
//!
//! The JSON is the Swift app's, key for key: a sidecar written by either app reads in the other.

use crate::l10n::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::field::FrameReportField;
use super::wire;
use crate::alignment_report::{AlignmentResults, AlignmentStatus};
use crate::calibration_matrix::{CalibrationMatrix, Origin};
use crate::frame_analysis::FrameMetrics;
use crate::frame_project::FrameProject;
use crate::frame_table::{FrameTable, FrameTableAssessment, FrameTableInputs, FrameTableMetrics};
use crate::master_library::{MasterEntry, MasterKind, MasterLibrary};
use crate::master_matching::PremadeMasters;
use crate::mosaic::settings::MosaicInfo;
use crate::project_masters::{MasterOrigin, ProjectMasters};
use crate::sessions::CaptureScope;
use crate::stack_basis::{BasisCalibration, StackBasis};
use crate::stack_variant::{StackVariantInfo, Uuid};
use crate::stacking_checks::WarningSeverity;
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::swift_json::{SwiftJsonStyle, to_swift_json};
use crate::text_order::localized_standard_compare;
use crate::time::{CaptureTime, Moment, Zone};

/// What became of a frame in this stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// In the stack.
    Used,
    /// In the stack, and the frame all the others were aligned onto.
    Reference,
    /// The run left it out; `reason` says why.
    Skipped,
    /// Left out of the stack by the user.
    Excluded,
    /// Left out because its session is.
    ExcludedBySession,
    /// The file was not found when the stack was made.
    Missing,
}

impl Status {
    /// In the stack.
    pub fn is_in_stack(self) -> bool {
        matches!(self, Status::Used | Status::Reference)
    }
}

/// A night or session as the project knew it; the title is made from this when the report is written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub night: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// One frame with the header values of the time of the run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub name: String,
    pub path: String,
    #[serde(with = "wire::group")]
    pub group: FrameGroup,
    /// `CaptureScope::key`: "all", a `CaptureSession::id`, or the ids of a set of sessions joined with "+".
    pub session: String,
    /// The night the frame was captured in, "yyyy-MM-dd" (a camera RAW frame read in UTC); `None` without a readable DATE-OBS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub night: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exposure: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// DATE-OBS as the file wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_obs: Option<String>,
    /// DATE-OBS is the camera's wall-clock reading (camera RAW), not UTC.
    #[serde(default)]
    pub uses_camera_clock: bool,
    /// DATE-OBS as a moment (`CaptureTime::parse`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "wire::optional_date"
    )]
    pub captured_at: Option<Moment>,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fwhm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stars: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// The title of the mosaic tile a light belongs to (SIDEREA-156); `None` outside a mosaic and for the calibration frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<String>,
}

impl File {
    /// The moment the file is ordered by: `captured_at` for FITS, the camera's wall clock in `zone` for RAW.
    pub fn sort_moment(&self, zone: &Zone) -> Option<Moment> {
        self.captured_at.map(|moment| {
            if self.uses_camera_clock {
                CaptureTime::moment_of_clock(moment, zone)
            } else {
                moment
            }
        })
    }
}

/// A finished master of the project or the library that stood in for the frames of a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MasterUse {
    #[serde(with = "wire::kind")]
    pub kind: MasterKind,
    /// The filter of a flat, the exposure label of a dark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    pub name: String,
    pub file_name: String,
    pub path: String,
    /// "project" or "library"; `None` when the run could not tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalibrationSource {
    None,
    Frames,
    Premade,
}

/// Where one kind of calibration of a light group came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationUse {
    pub source: CalibrationSource,
    /// The frames the master was built from; 0 for the others.
    pub frame_count: usize,
    /// The finished master: its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_origin: Option<String>,
}

impl CalibrationUse {
    fn nothing() -> CalibrationUse {
        CalibrationUse {
            source: CalibrationSource::None,
            frame_count: 0,
            master_name: None,
            master_origin: None,
        }
    }
}

/// One tile of a mosaic and how it went into the canvas (SIDEREA-156).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TileRecord {
    /// The tile's title when the stack was made ("Tile 2" or the name the user gave it).
    pub title: String,
    /// The lights in the tile's stack.
    pub lights: usize,
    /// The exposure of those lights together, in seconds.
    pub seconds: f64,
    /// The file name of the light whose plate solution placed the tile.
    pub reference_file: String,
    /// The brightness factor the tile was leveled to the reference tile with.
    pub brightness: f64,
    /// The share of the tile in the blend weights (`1 / noise²` of each tile, summed to 100), in percent.
    pub weight: f64,
}

impl TileRecord {
    /// The tiles of a composed mosaic. The weight is each tile's share of the blend weights in percent (`1 / noise²`, as the log tells it).
    pub fn records(mosaic: &MosaicInfo) -> Vec<TileRecord> {
        let weights: Vec<f64> = mosaic
            .placements
            .iter()
            .map(|placement| {
                1.0 / (placement.background.noise * placement.background.noise)
                    .max(f64::MIN_POSITIVE)
            })
            .collect();
        let total: f64 = weights.iter().sum();
        mosaic
            .placements
            .iter()
            .zip(weights)
            .map(|(placement, weight)| TileRecord {
                title: placement.title.clone(),
                lights: placement.frames,
                seconds: placement.seconds,
                reference_file: file_name_of(&placement.reference),
                brightness: placement.background.scale,
                weight: if total > 0.0 {
                    100.0 * weight / total
                } else {
                    0.0
                },
            })
            .collect()
    }
}

/// The lights of one session, filter and exposure time and what they were calibrated with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exposure_label: Option<String>,
    pub light_count: usize,
    pub bias: CalibrationUse,
    pub dark: CalibrationUse,
    pub flat: CalibrationUse,
    /// The bias the flat or the dark was corrected with when it was built from frames; `None` where the group has no flat or no dark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flat_bias: Option<CalibrationUse>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark_bias: Option<CalibrationUse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatrixColumn {
    pub id: String,
    #[serde(with = "wire::kind")]
    pub kind: MasterKind,
    /// The filter or the exposure label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixCell {
    /// `Origin::raw_value`.
    pub origin: String,
    pub frame_count: usize,
    pub warns: bool,
    /// The finished master the plan used for the cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixRow {
    pub session: String,
    pub is_excluded: bool,
    /// One per column.
    pub cells: Vec<MatrixCell>,
}

/// The calibration matrix of the project when the run started, reduced to the sessions, flat and dark columns of this stack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Matrix {
    pub columns: Vec<MatrixColumn>,
    pub rows: Vec<MatrixRow>,
    /// The warnings of the checks that are about the calibration, as the window "Sessions and Calibration" worded them.
    pub warnings: Vec<String>,
}

/// Swift: `FrameReportRecord` itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameReportRecord {
    pub version: u32,
    pub project_name: String,
    /// The result file's name, e.g. "NGC281-CL-20261020-221500.fits".
    pub result_file: String,
    /// The filter of the stack when the run made one per filter; `None` otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(with = "wire::date")]
    pub created_at: Moment,
    /// The identifier of the project's time zone, which decides where a night ends and what "local time" means.
    pub time_zone: String,
    /// Seconds, summed over the lights in the stack.
    pub total_exposure: f64,
    /// The file name of the frame the run aligned everything onto; it may be a light of another filter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_file: Option<String>,
    /// Lights first, then flats, darks and bias.
    pub files: Vec<File>,
    pub sessions: Vec<SessionInfo>,
    pub masters: Vec<MasterUse>,
    pub assignments: Vec<Assignment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matrix: Option<Matrix>,
    /// The sky the stack shows (SIDEREA-115); absent when its reference frame was not solved, and in records of earlier versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<FrameReportField>,
    /// The tiles of a mosaic (SIDEREA-156), in the order of the canvas' placements; `None` for an ordinary stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiles: Option<Vec<TileRecord>>,
    /// The stack variant this stack is of (SIDEREA-159); `None` for the stack of the project's own assignment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<StackVariantInfo>,
    /// The run that made the stack: the stacks of one run share it. `None` for a record of an earlier version.
    #[serde(default, rename = "runID", skip_serializing_if = "Option::is_none")]
    pub run_id: Option<Uuid>,
}

// MARK: - Coding

/// Swift: `FrameReportError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameReportError {
    /// The record has a version this build does not know.
    UnsupportedVersion(u32),
    /// The sidecar is no frame report record.
    Damaged(String),
}

impl fmt::Display for FrameReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameReportError::UnsupportedVersion(_) => f.write_str(
                &tr("The frame report was written by a newer version of Siderea Stack. Update Siderea Stack to open it."),
            ),
            FrameReportError::Damaged(message) => {
                write!(f, "The frame report is damaged: {message}")
            }
        }
    }
}

impl std::error::Error for FrameReportError {}

impl FrameReportRecord {
    /// The format version. A file with a higher one is refused rather than half read.
    pub const CURRENT_VERSION: u32 = 1;

    /// The sidecar's text the way Swift writes it (`.prettyPrinted`, `.sortedKeys`, ISO 8601 dates).
    pub fn encoded(&self) -> String {
        let value = serde_json::to_value(self).unwrap_or(Value::Null);
        to_swift_json(&value, SwiftJsonStyle::PRETTY)
    }

    /// Reads a sidecar; a version above [`FrameReportRecord::CURRENT_VERSION`] is refused.
    pub fn decoding(data: &[u8]) -> Result<FrameReportRecord, FrameReportError> {
        let record: FrameReportRecord = serde_json::from_slice(data)
            .map_err(|error| FrameReportError::Damaged(error.to_string()))?;
        if record.version > Self::CURRENT_VERSION {
            return Err(FrameReportError::UnsupportedVersion(record.version));
        }
        Ok(record)
    }
}

// MARK: - Building

/// What the app knows about a finished master a run used: its name and where it lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PremadeMasterInfo {
    pub name: String,
    pub origin: MasterOrigin,
}

/// Everything the record of one stack is made of (Swift: the parameters of `FrameReportRecord.init(project:basis:...)`).
pub struct RecordSource<'a> {
    /// The project as the run started (a snapshot; the run's frames and exclusions).
    pub project: &'a FrameProject,
    /// The plan's lights and calibration for this stack (`StackedResult::basis`).
    pub basis: &'a StackBasis,
    /// `StackedResult::filter`.
    pub filter: Option<String>,
    /// The file name the stack was saved under.
    pub result_file: String,
    /// The frames the run left out, with the reason (the user's files as keys).
    pub skipped: &'a BTreeMap<PathBuf, String>,
    pub alignments: &'a AlignmentResults,
    /// The stored measurements of the Analyze step.
    pub metrics: BTreeMap<PathBuf, FrameMetrics>,
    /// The calibration matrix at the start of the run.
    pub matrix: Option<&'a CalibrationMatrix>,
    /// Names and origins of the finished masters the run used, by file.
    pub premade: BTreeMap<PathBuf, PremadeMasterInfo>,
    /// The summary of the stack's plate solution; `None` when its reference was not solved.
    pub field: Option<FrameReportField>,
    /// `StackedResult::mosaic`; the record then lists the tiles and names the tile of every light.
    pub mosaic: Option<&'a MosaicInfo>,
    /// The tile of each light (the user's files as keys); only read with `mosaic`.
    pub tile_of: BTreeMap<PathBuf, String>,
    pub variant: Option<StackVariantInfo>,
    /// The run that made the stack; the same for all of its results.
    pub run_id: Option<Uuid>,
    pub created_at: Moment,
}

impl<'a> RecordSource<'a> {
    pub fn new(
        project: &'a FrameProject,
        basis: &'a StackBasis,
        result_file: impl Into<String>,
        skipped: &'a BTreeMap<PathBuf, String>,
        alignments: &'a AlignmentResults,
    ) -> RecordSource<'a> {
        RecordSource {
            project,
            basis,
            filter: None,
            result_file: result_file.into(),
            skipped,
            alignments,
            metrics: BTreeMap::new(),
            matrix: None,
            premade: BTreeMap::new(),
            field: None,
            mosaic: None,
            tile_of: BTreeMap::new(),
            variant: None,
            run_id: None,
            created_at: 0,
        }
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

impl FrameReportRecord {
    /// The record of one stack of a finished run.
    pub fn new(source: RecordSource) -> FrameReportRecord {
        let RecordSource {
            project,
            basis,
            filter,
            result_file,
            skipped,
            alignments,
            metrics,
            matrix,
            premade,
            field,
            mosaic,
            tile_of,
            variant,
            run_id,
            created_at,
        } = source;
        let assessments = project.assessments(&metrics);
        let inputs = FrameTableInputs {
            metrics: metrics
                .iter()
                .map(|(url, metrics)| (url.clone(), FrameTableMetrics::from(metrics)))
                .collect(),
            assessments: assessments
                .iter()
                .map(|(url, assessment)| (url.clone(), FrameTableAssessment::from(assessment)))
                .collect(),
            skipped: skipped.clone(),
            aligned_stars: alignments
                .frames()
                .iter()
                .map(|alignment| (alignment.frame.clone(), alignment.stars))
                .collect(),
            ..FrameTableInputs::default()
        };
        let rows = FrameTable::rows_of(project, &inputs);
        let mut row_of = BTreeMap::new();
        for row in &rows {
            row_of.entry(row.url.clone()).or_insert(row);
        }
        let mut entry_of = BTreeMap::new();
        let entries = project.entries();
        for entry in &entries {
            entry_of.entry(entry.url.clone()).or_insert(entry);
        }
        let utc = Zone::utc();
        let in_stack: BTreeSet<PathBuf> = basis.lights().into_iter().collect();
        let tile_records = mosaic
            .map(TileRecord::records)
            .filter(|records| !records.is_empty());
        let title_of_tile: BTreeMap<&str, &str> = mosaic
            .map(|mosaic| {
                mosaic
                    .placements
                    .iter()
                    .map(|placement| (placement.tile.as_str(), placement.title.as_str()))
                    .collect()
            })
            .unwrap_or_default();

        let make = |row: &crate::frame_table::FrameTableRow,
                    status: Status,
                    reason: Option<String>|
         -> File {
            let entry = entry_of.get(&row.url);
            let night = entry.and_then(|entry| {
                entry.captured_at.map(|moment| {
                    let zone = if entry.uses_camera_clock {
                        &utc
                    } else {
                        &project.time_zone
                    };
                    CaptureTime::night_of(moment, zone)
                })
            });
            File {
                name: row.file_name(),
                path: row.url.to_string_lossy().into_owned(),
                group: row.group,
                session: row.scope.key(),
                night,
                filter: row.filter.clone(),
                exposure: row.exposure,
                gain: row.gain,
                temperature: row.temperature,
                date_obs: entry.and_then(|entry| entry.date_obs.clone()),
                uses_camera_clock: entry.is_some_and(|entry| entry.uses_camera_clock),
                captured_at: entry.and_then(|entry| entry.captured_at),
                status,
                reason,
                fwhm: row.metrics.and_then(|metrics| metrics.fwhm),
                stars: row.metrics.map(|metrics| metrics.stars as i64),
                score: row.score,
                tile: if row.group == FrameGroup::Lights {
                    tile_of
                        .get(&row.url)
                        .and_then(|tile| title_of_tile.get(tile.as_str()))
                        .map(|title| (*title).to_string())
                } else {
                    None
                },
            }
        };

        // Lights: those the plan handed to the stack, and the lights of this filter that never reached it.
        let mut lights: Vec<File> = Vec::new();
        for row in rows.iter().filter(|row| row.group == FrameGroup::Lights) {
            // A missing file has no header to name its filter, so it is listed in every report of the run.
            let is_ours = in_stack.contains(&row.url)
                || basis.is_only_filter
                || row.is_missing
                || StackingSession::same_filter(row.filter.as_deref(), basis.filter.as_deref());
            if !is_ours {
                continue;
            }
            if row.is_missing {
                lights.push(make(row, Status::Missing, None));
            } else if let Some(reason) = skipped.get(&row.url) {
                lights.push(make(row, Status::Skipped, Some(reason.clone())));
            } else if in_stack.contains(&row.url) {
                match alignments.get(&row.url).map(|alignment| alignment.status) {
                    Some(AlignmentStatus::Reference) => {
                        lights.push(make(row, Status::Reference, None));
                    }
                    Some(AlignmentStatus::NotMatched) => {
                        lights.push(make(row, Status::Skipped, Some(tr("Not matched"))));
                    }
                    _ => lights.push(make(row, Status::Used, None)),
                }
            } else if row.is_in_excluded_session {
                lights.push(make(row, Status::ExcludedBySession, None));
            } else if row.is_excluded {
                lights.push(make(row, Status::Excluded, None));
            }
        }

        // Calibration frames the stack read, once each, and the finished masters that stood in for the rest.
        let mut calibration: Vec<File> = Vec::new();
        let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
        let mut uses: Vec<MasterUse> = Vec::new();
        let mut seen_masters: BTreeSet<PathBuf> = BTreeSet::new();
        let mut note = |used: &BasisCalibration| -> CalibrationUse {
            match used {
                BasisCalibration::None => CalibrationUse::nothing(),
                BasisCalibration::Frames(_, urls) => {
                    for url in urls {
                        if !seen.insert(url.clone()) {
                            continue;
                        }
                        let Some(row) = row_of.get(url) else {
                            continue;
                        };
                        if let Some(reason) = skipped.get(url) {
                            calibration.push(make(row, Status::Skipped, Some(reason.clone())));
                        } else {
                            calibration.push(make(row, Status::Used, None));
                        }
                    }
                    // The frames the run left out (a frame that could not be read) did not go into the master.
                    CalibrationUse {
                        source: CalibrationSource::Frames,
                        frame_count: urls
                            .iter()
                            .filter(|url| !skipped.contains_key(*url))
                            .count(),
                        master_name: None,
                        master_origin: None,
                    }
                }
                BasisCalibration::Premade(slot, url) => {
                    let info = premade.get(url);
                    let name = info.map_or_else(|| stem_of(url), |info| info.name.clone());
                    let origin = info.map(|info| info.origin.raw_value().to_string());
                    if seen_masters.insert(url.clone()) {
                        uses.push(MasterUse {
                            kind: slot.kind,
                            label: slot.label.clone(),
                            session: slot.session.clone(),
                            name: name.clone(),
                            file_name: file_name_of(url),
                            path: url.to_string_lossy().into_owned(),
                            origin: origin.clone(),
                        });
                    }
                    CalibrationUse {
                        source: CalibrationSource::Premade,
                        frame_count: 0,
                        master_name: Some(name),
                        master_origin: origin,
                    }
                }
            }
        };
        let assignments: Vec<Assignment> = basis
            .groups
            .iter()
            .map(|group| {
                let bias = note(&group.bias);
                let dark = note(&group.dark);
                let flat = note(&group.flat);
                let flat_bias = if group.flat == BasisCalibration::None {
                    None
                } else {
                    Some(note(&group.flat_bias))
                };
                let dark_bias = if group.dark == BasisCalibration::None {
                    None
                } else {
                    Some(note(&group.dark_bias))
                };
                Assignment {
                    session: group.session.clone(),
                    filter: group.filter.clone(),
                    exposure_label: group.exposure_label.clone(),
                    light_count: group.lights.len(),
                    bias,
                    dark,
                    flat,
                    flat_bias,
                    dark_bias,
                }
            })
            .collect();
        let group_rank = |group: FrameGroup| match group {
            FrameGroup::Flats => 0,
            FrameGroup::Darks => 1,
            FrameGroup::Bias => 2,
            _ => 3,
        };
        calibration.sort_by(|lhs, rhs| {
            (group_rank(lhs.group), &lhs.session)
                .cmp(&(group_rank(rhs.group), &rhs.session))
                .then_with(|| localized_standard_compare(&lhs.name, &rhs.name))
        });

        let total_exposure = lights
            .iter()
            .filter(|file| file.status.is_in_stack())
            .map(|file| file.exposure.unwrap_or(0.0))
            .sum();
        let mut files = lights;
        files.extend(calibration);
        let mut session_ids: Vec<String> = Vec::new();
        let mut add_ids = |key: &str| {
            for id in CaptureScope::ids_of_key(key) {
                if !session_ids.contains(&id) {
                    session_ids.push(id);
                }
            }
        };
        for file in &files {
            if file.session != CaptureScope::ALL_VALUE {
                add_ids(&file.session);
            }
        }
        for assignment in &assignments {
            if let Some(session) = &assignment.session {
                add_ids(session);
            }
        }
        let sessions = session_ids
            .iter()
            .map(|id| {
                let session = project.capture_session_with_id(id);
                SessionInfo {
                    id: session.id,
                    night: session.night,
                    name: session.name,
                }
            })
            .collect();
        let reference_file = alignments
            .frames()
            .iter()
            .find(|alignment| alignment.status == AlignmentStatus::Reference)
            .map(|alignment| file_name_of(&alignment.frame));
        let matrix = matrix.map(|matrix| build_matrix(matrix, &files, basis, &premade));
        FrameReportRecord {
            version: Self::CURRENT_VERSION,
            project_name: project.name.clone(),
            result_file,
            filter,
            created_at,
            time_zone: project.time_zone.identifier().to_string(),
            total_exposure,
            reference_file,
            files,
            sessions,
            masters: uses,
            assignments,
            matrix,
            field,
            tiles: tile_records,
            variant,
            run_id,
        }
    }
}

fn stem_of(path: &Path) -> String {
    path.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// The part of the window's matrix that is about this stack: the sessions that have its lights, its filter's flat column, the darks
/// of the exposure times of the lights that went into the run (used, reference or skipped, not the excluded or missing ones) and the
/// bias. A dark cell of a session without lights of that exposure time in this stack is not needed. The finished master a cell names is
/// the one the plan used (`basis`), not the matrix' own choice, which was made before the run looked for the masters (a master that
/// left the library meanwhile is built after all); the warnings are the checks about the cells that are kept.
fn build_matrix(
    matrix: &CalibrationMatrix,
    lights: &[File],
    basis: &StackBasis,
    premade: &BTreeMap<PathBuf, PremadeMasterInfo>,
) -> Matrix {
    let ran: Vec<&File> = lights
        .iter()
        .filter(|file| {
            matches!(
                file.status,
                Status::Used | Status::Reference | Status::Skipped
            )
        })
        .collect();
    let light_sessions: BTreeSet<&str> = lights.iter().map(|file| file.session.as_str()).collect();
    // The label of a light's exposure set is the plan's (`basis.groups`), not a recount of the lights listed here: the plan may have
    // left lights out (another size or channel count) and so named the set differently. A light that is not in the plan has no set.
    let mut plan_label_of: BTreeMap<String, Option<String>> = BTreeMap::new();
    for group in &basis.groups {
        for light in &group.lights {
            plan_label_of.insert(
                light.to_string_lossy().into_owned(),
                group.exposure_label.clone(),
            );
        }
    }
    let mut exposure_labels: BTreeSet<String> = BTreeSet::new();
    let mut per_session: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for file in &ran {
        if let Some(label) = plan_label_of.get(&file.path) {
            if let Some(label) = label {
                exposure_labels.insert(label.clone());
            }
            per_session
                .entry(file.session.as_str())
                .or_default()
                .insert(label.clone().unwrap_or_default());
        }
    }
    let wanted: Vec<(usize, &crate::calibration_matrix::Column)> = matrix
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| match column.kind {
            MasterKind::Flat => {
                basis.is_only_filter
                    || column.id == CalibrationMatrix::flat_column_id(basis.filter.as_deref())
            }
            MasterKind::Dark => exposure_labels.contains(column.label.as_deref().unwrap_or("")),
            MasterKind::Bias => true,
        })
        .collect();
    let columns = wanted
        .iter()
        .map(|(_, column)| MatrixColumn {
            id: column.id.clone(),
            kind: column.kind,
            label: column.label.clone(),
        })
        .collect();

    // The finished master the plan used for the cell of this session and column, if any.
    let master = |session: &str, column: &crate::calibration_matrix::Column| {
        // A project that counts as one session has groups without a session; the one row is theirs.
        for group in &basis.groups {
            if group.session.as_deref().is_some_and(|own| own != session) {
                continue;
            }
            let source = match column.kind {
                MasterKind::Flat => {
                    if !StackingSession::same_filter(
                        group.filter.as_deref(),
                        column.label.as_deref(),
                    ) {
                        continue;
                    }
                    &group.flat
                }
                MasterKind::Dark => {
                    if group.exposure_label != column.label {
                        continue;
                    }
                    &group.dark
                }
                MasterKind::Bias => &group.bias,
            };
            if let BasisCalibration::Premade(_, file) = source {
                let info = premade.get(file);
                return Some((
                    info.map_or_else(|| stem_of(file), |info| info.name.clone()),
                    info.map(|info| info.origin.raw_value().to_string()),
                ));
            }
        }
        None
    };

    let kept_rows: Vec<&crate::calibration_matrix::Row> = matrix
        .rows
        .iter()
        .filter(|row| light_sessions.contains(row.id.as_str()))
        .collect();
    let rows = kept_rows
        .iter()
        .map(|row| MatrixRow {
            session: row.id.clone(),
            is_excluded: row.is_excluded,
            cells: wanted
                .iter()
                .map(|(index, column)| {
                    let cell = &row.cells[*index];
                    let needed = per_session.get(row.id.as_str()).is_some_and(|labels| {
                        labels.contains(column.label.as_deref().unwrap_or(""))
                    });
                    if column.kind == MasterKind::Dark && !needed {
                        return MatrixCell {
                            origin: Origin::NotNeeded.raw_value().to_string(),
                            frame_count: 0,
                            warns: false,
                            master_name: None,
                            master_origin: None,
                        };
                    }
                    let used = master(&row.id, column);
                    MatrixCell {
                        origin: cell.origin.raw_value().to_string(),
                        frame_count: cell.frame_count,
                        warns: cell.warns,
                        master_name: used.as_ref().map(|(name, _)| name.clone()),
                        master_origin: used.and_then(|(_, origin)| origin),
                    }
                })
                .collect(),
        })
        .collect();
    let kept_sessions: BTreeSet<&str> = kept_rows.iter().map(|row| row.id.as_str()).collect();
    let kept_columns: BTreeSet<&str> = wanted
        .iter()
        .map(|(_, column)| column.id.as_str())
        .collect();
    let warnings = matrix
        .checks
        .iter()
        .filter(|check| check.severity == WarningSeverity::Warning)
        .filter(|check| {
            check.cells.iter().any(|cell| {
                kept_sessions.contains(cell.session.as_str())
                    && kept_columns.contains(cell.column.as_str())
            })
        })
        .map(|check| check.message.clone())
        .collect();
    Matrix {
        columns,
        rows,
        warnings,
    }
}

/// A word of a cell's origin back to the origin (Swift: `CalibrationMatrix.Origin.init(code:)`).
pub fn origin_of_code(code: &str) -> Option<Origin> {
    Origin::ALL
        .into_iter()
        .find(|origin| origin.raw_value() == code)
}

impl PremadeMasters {
    /// The names and origins of the finished masters in `files`, found among `masters` (the project's and the library's), by file. A
    /// file that is no entry's (a master that left the folder since) has none, and the report names it by its file name (Swift:
    /// `infos(among:projectMasters:library:alsoUsing:)`).
    pub fn infos(
        &self,
        masters: &[MasterEntry],
        project_masters: Option<&ProjectMasters>,
        library: &MasterLibrary,
        also_using: &[PathBuf],
    ) -> BTreeMap<PathBuf, PremadeMasterInfo> {
        let used: BTreeSet<&PathBuf> = self.files.values().chain(also_using).collect();
        let mut infos = BTreeMap::new();
        for master in masters {
            let url = if master.origin == MasterOrigin::Project {
                project_masters.map(|folder| folder.url_for(master))
            } else {
                Some(library.url_for(master))
            };
            let Some(url) = url.filter(|url| used.contains(url)) else {
                continue;
            };
            infos.insert(
                url,
                PremadeMasterInfo {
                    name: master.name.clone(),
                    origin: master.origin,
                },
            );
        }
        infos
    }
}
