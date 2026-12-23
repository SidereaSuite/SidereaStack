//! Swift: `FrameReport` (SIDEREA-112). The frame report of one stack as a model of ready-made texts. It is made from a
//! [`FrameReportRecord`] alone and has no layout: [`csv`](super::csv) and [`pdf`](super::pdf) turn it into the files the app writes.
//! The overview is page one: header, tiles, the table per night, the calibration per session; the detailed report adds every file,
//! grouped by night and type.
//!
//! The texts are English in the en_GB style (decimal point, "20 Apr 2026", 24 hour clock); localization is SIDEREA-252.

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};

use super::field::{degrees_text, pixel_scale_text};
use super::record::{
    CalibrationSource, CalibrationUse, File, FrameReportRecord, Status, origin_of_code,
};
use crate::calibration_matrix::{CalibrationMatrix, Origin};
use crate::calibration_sets::MasterSlot;
use crate::frame_listing::FrameListing;
use crate::frame_table::FrameStatus;
use crate::project_masters::MasterOrigin;
use crate::session_calibration::SessionMap;
use crate::session_manager::SessionManager;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::text_order::localized_standard_compare;
use crate::time::{CaptureTime, Moment, OffsetMarking, Zone};

/// Swift: `FrameReport.Level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportLevel {
    Overview,
    Detailed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub value: String,
    pub label: String,
    /// Under the label: lights that were left out, or a finished master standing in for frames.
    pub note: Option<String>,
}

/// One night of the overview table.
#[derive(Debug, Clone, PartialEq)]
pub struct NightRow {
    /// "2026-10-20", or "nodate".
    pub id: String,
    pub title: String,
    /// "CL 36 × 180 s" per filter and exposure time of the lights in the stack.
    pub lights: Vec<String>,
    /// "2 left out": lights of the night the stack does not contain.
    pub left_out: Option<String>,
    /// The number of frames, or "–".
    pub flats: String,
    pub darks: String,
    pub bias: String,
}

/// One tile of a mosaic in the overview's table of tiles (SIDEREA-156).
#[derive(Debug, Clone, PartialEq)]
pub struct TileRow {
    pub title: String,
    pub lights: String,
    /// The exposure of those lights together ("1 h 20 min").
    pub exposure: String,
    /// The file name of the light whose plate solution placed the tile.
    pub reference: String,
    /// The tile's share of the blend ("27.4 %", with a no-break space).
    pub weight: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixCellText {
    pub text: String,
    pub warns: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixRowText {
    pub title: String,
    pub is_excluded: bool,
    pub cells: Vec<MatrixCellText>,
}

/// The calibration per session: the window "Sessions and Calibration" as it was when the stack was made.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationTable {
    pub columns: Vec<String>,
    pub rows: Vec<MatrixRowText>,
    /// The warnings of the checks about the calibration.
    pub warnings: Vec<String>,
}

/// What one group of lights was calibrated with.
#[derive(Debug, Clone, PartialEq)]
pub struct AssignmentRow {
    pub session: String,
    pub lights: String,
    pub flat: String,
    pub dark: String,
    pub bias: String,
}

/// The masthead's lines about the field, from the plate solution of the reference frame.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldLines {
    /// "Field: 05h35m17.3s  −05°23′28″ · 2.1° × 1.4° · 3.2″/px", with "Mirrored" behind it for a mirror image.
    pub line: String,
    /// "Main objects: M 42 · Orion Nebula, NGC 1977"; `None` without objects.
    pub objects_line: Option<String>,
    /// "Solved from the reference frame IMG_0001.fits".
    pub source_line: String,
}

/// How a file's status is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Used,
    Reference,
    Skipped,
    Left,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileRow {
    pub name: String,
    /// The capture time of day in UTC and in the project's time zone ("22:04:28"); the night's heading names the date. A time on
    /// another calendar day than the night's evening carries the difference ("03:12:05 +1d"). A camera RAW frame has no UTC time: its
    /// UTC cell is a dash and the local one holds the reading.
    pub utc: String,
    pub local: String,
    /// The capture time is the camera's wall clock, shown as it is in the local column.
    pub uses_camera_clock: bool,
    pub exposure: String,
    pub filter: String,
    pub gain: String,
    pub temperature: String,
    pub fwhm: String,
    pub stars: String,
    pub score: String,
    /// Short: "Used", "Reference", "Skipped", "Excluded"…
    pub status: String,
    pub status_kind: StatusKind,
    /// The tile of the light, or a dash for a calibration frame; `None` when the report is no mosaic's, which has no tile column.
    pub tile: Option<String>,
    /// Under the row, in full: why the run left the frame out.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileBlock {
    /// "Lights (36)", with the session behind it ("Flats (20) · All Sessions") where it is not the night's own.
    pub title: String,
    pub rows: Vec<FileRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NightSection {
    pub title: String,
    pub blocks: Vec<FileBlock>,
}

/// The headings of the columns of a file table, in the order of [`FileRow`]'s values; also the names of the sections.
#[derive(Debug, Clone, PartialEq)]
pub struct Headings {
    pub night: String,
    pub lights: String,
    pub flats: String,
    pub darks: String,
    pub bias: String,
    pub file: String,
    pub utc: String,
    pub local: String,
    pub exposure: String,
    pub filter: String,
    pub gain: String,
    pub temperature: String,
    pub fwhm: String,
    pub stars: String,
    pub score: String,
    pub status: String,
    pub session: String,
    pub light_group: String,
    /// The columns of the table of a mosaic's tiles (`tile` also heads the tile column of the file tables).
    pub tile: String,
    pub exposure_total: String,
    pub reference: String,
    pub weight: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionTitles {
    pub nights: String,
    pub calibration: String,
    pub calibration_per_group: String,
    pub files: String,
    pub tiles: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameReport {
    pub level: ReportLevel,
    /// The language of the report, for the document.
    pub language_code: String,
    /// "NGC 281 · CL"
    pub title: String,
    /// "Result NGC281-CL-20261020.fits"
    pub result_line: String,
    /// "12–21 Oct 2026 · 9 h 18 min exposure in the stack"
    pub span_line: String,
    /// "Created 1 Nov 2026 at 14:03": the time the record of the stack was made, which is the end of the run.
    pub created_line: String,
    /// The sky the stack shows; `None` when the reference frame of the stack was not solved.
    pub field: Option<FieldLines>,
    pub tiles: Vec<Tile>,
    /// The tiles of a mosaic with their numbers; empty for an ordinary stack.
    pub mosaic_tiles: Vec<TileRow>,
    pub nights: Vec<NightRow>,
    pub calibration: Option<CalibrationTable>,
    pub assignments: Vec<AssignmentRow>,
    pub headings: Headings,
    pub sections: Vec<NightSection>,
    /// Notes under the file tables: the camera clock, the time zone of the local times.
    pub footnotes: Vec<String>,
    pub section_titles: SectionTitles,
}

pub const DASH: &str = "–";

/// File names in the order the app's tables use: "img_2" before "img_10".
pub fn natural_precedes(lhs: &str, rhs: &str) -> bool {
    localized_standard_compare(lhs, rhs).is_lt()
}

/// What a file's status says in the report (also the CSV's).
pub fn status_text(status: Status) -> String {
    match status {
        Status::Used => tr("Used"),
        Status::Reference => tr("Reference"),
        Status::Skipped => tr("Skipped"),
        Status::Excluded => FrameStatus::Excluded.text(),
        Status::ExcludedBySession => FrameStatus::ExcludedBySession.text(),
        Status::Missing => FrameStatus::Missing.text(),
    }
}

/// The title of a session key: "All Sessions", or the titles of the sessions of the key one after the other.
pub fn session_title(record: &FrameReportRecord, key: &str) -> String {
    if key == CaptureScope::ALL_VALUE {
        return tr("All Sessions");
    }
    CaptureScope::ids_of_key(key)
        .iter()
        .map(|id| {
            let info = record.sessions.iter().find(|info| &info.id == id);
            CaptureSession {
                id: id.clone(),
                night: info.and_then(|info| info.night.clone()),
                name: info.and_then(|info| info.name.clone()),
                is_excluded: false,
                notes: None,
            }
            .title()
        })
        .collect::<Vec<_>>()
        .join(SessionMap::LIST_SEPARATOR)
}

/// The zone of a record (Swift: `TimeZone(storedIdentifier:) ?? .current`; the Rust core never reads the system zone, so UTC).
pub fn zone_of(record: &FrameReportRecord) -> Zone {
    Zone::stored(&record.time_zone).unwrap_or_else(Zone::utc)
}

/// "HH:mm:ss" of a moment in a zone.
fn clock_text(moment: Moment, zone: &Zone) -> String {
    let second = (moment + i64::from(zone.seconds_from_gmt(moment))).rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        second / 3600,
        second % 3600 / 60,
        second % 60
    )
}

/// The calendar day of a moment in a zone, as a day number.
fn day_of(moment: Moment, zone: &Zone) -> i64 {
    (moment + i64::from(zone.seconds_from_gmt(moment))).div_euclid(86_400)
}

/// The night is named by its evening; a capture on another calendar day is that many days off it.
fn day_offset(moment: Moment, zone: &Zone, night: Option<&str>) -> i64 {
    let Some(evening) = night.and_then(CaptureTime::parse) else {
        return 0;
    };
    day_of(moment, zone) - evening.div_euclid(86_400)
}

fn clock_with_offset(moment: Moment, zone: &Zone, night: Option<&str>) -> String {
    let text = clock_text(moment, zone);
    match day_offset(moment, zone, night) {
        0 => text,
        difference if difference > 0 => format!("{text} +{difference}d"),
        difference => format!("{text} \u{2212}{}d", -difference),
    }
}

/// "20 Apr 2026" for one night, "12–21 Apr 2026" for several (en_GB writes the interval with the shared parts once).
fn night_span(first: &str, last: &str) -> String {
    let one = |night: &str| {
        CaptureTime::display_date_of_night(night).unwrap_or_else(|| night.to_string())
    };
    if first == last || CaptureTime::parse(first).is_none() || CaptureTime::parse(last).is_none() {
        return one(first);
    }
    let (start, end) = (one(first), one(last));
    let parts = |text: &str| -> Vec<String> { text.split(' ').map(str::to_string).collect() };
    let (a, b) = (parts(&start), parts(&end));
    if a.len() == 3 && b.len() == 3 {
        if a[1] == b[1] && a[2] == b[2] {
            return format!("{}\u{2013}{}", a[0], end);
        }
        if a[2] == b[2] {
            return format!("{} {} \u{2013} {end}", a[0], a[1]);
        }
    }
    format!("{start} \u{2013} {end}")
}

fn master_text(name: &str, origin: Option<&str>) -> String {
    if origin == Some(MasterOrigin::Project.raw_value()) {
        trf("Project master: %@", &[&name])
    } else {
        trf("From library: %@", &[&name])
    }
}

fn describe(used: &CalibrationUse) -> String {
    match used.source {
        CalibrationSource::None => DASH.to_string(),
        CalibrationSource::Frames => trf(
            "Built from %@",
            &[&CalibrationMatrix::frame_count(used.frame_count)],
        ),
        CalibrationSource::Premade => master_text(
            used.master_name.as_deref().unwrap_or(""),
            used.master_origin.as_deref(),
        ),
    }
}

/// What a flat or dark built from frames was corrected with.
fn describe_with_bias(used: &CalibrationUse, bias: Option<&CalibrationUse>) -> String {
    let text = describe(used);
    match bias {
        Some(bias) if bias.source != CalibrationSource::None => {
            format!("{text} · Bias: {}", describe(bias))
        }
        _ => text,
    }
}

/// A group of lights in a night: filter and exposure label; how many there are and their exposure.
type LightGroupKey = (String, Option<String>);
type LightGroupCount = (usize, Option<f64>);

fn left_out_text(count: usize) -> String {
    trf("%lld left out", &[&count])
}

impl FrameReport {
    /// The report of a record at a level.
    pub fn new(record: &FrameReportRecord, level: ReportLevel) -> FrameReport {
        let zone = zone_of(record);
        let exposure_text = |exposure: Option<f64>| {
            exposure.map_or_else(|| DASH.to_string(), StackingSession::exposure_text)
        };
        let filter_text = |filter: &Option<String>| {
            filter
                .clone()
                .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
        };

        let lights: Vec<&File> = record
            .files
            .iter()
            .filter(|file| file.group == FrameGroup::Lights)
            .collect();
        let used_lights: Vec<&File> = lights
            .iter()
            .copied()
            .filter(|file| file.status.is_in_stack())
            .collect();
        let left_out: Vec<&File> = lights
            .iter()
            .copied()
            .filter(|file| !file.status.is_in_stack())
            .collect();
        let calibration_files: Vec<&File> = record
            .files
            .iter()
            .filter(|file| file.group != FrameGroup::Lights)
            .collect();
        let count = |group: FrameGroup| {
            calibration_files
                .iter()
                .filter(|file| file.group == group && file.status == Status::Used)
                .count()
        };

        // Header: the nights the lights in the stack were captured in, and the exposure time.
        let nights_of_lights: BTreeSet<&str> = used_lights
            .iter()
            .filter_map(|file| file.night.as_deref())
            .collect();
        let mut span: Vec<String> = Vec::new();
        if let (Some(first), Some(last)) = (nights_of_lights.first(), nights_of_lights.last()) {
            span.push(night_span(first, last));
        }
        if record.total_exposure > 0.0 {
            span.push(trf(
                "%@ exposure in the stack",
                &[&SessionManager::duration_text(record.total_exposure)],
            ));
        }

        let title = [
            Some(record.project_name.clone()),
            record.filter.clone(),
            record.variant.as_ref().map(|variant| variant.name.clone()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");

        let field = record.field.as_ref().map(|field| {
            let mut parts = vec![
                field.center_text(),
                format!(
                    "{} × {}",
                    degrees_text(field.width_degrees),
                    degrees_text(field.height_degrees)
                ),
                pixel_scale_text(field.pixel_scale),
            ];
            if field.is_mirrored {
                parts.push(tr("Mirrored"));
            }
            let names: Vec<&str> = field
                .objects
                .iter()
                .map(|object| field.name_of(object, "en"))
                .collect();
            let mut source = trf("Solved from the reference frame %@", &[&field.solved_from]);
            if let Some(tiles) = &record.tiles {
                source.push_str(&format!(" · Mosaic of {} tiles", tiles.len()));
            }
            FieldLines {
                line: trf("Field: %@", &[&parts.join(" · ")]),
                objects_line: (!names.is_empty())
                    .then(|| trf("Main objects: %@", &[&names.join(", ")])),
                source_line: source,
            }
        });

        // Tiles.
        let uses_master = |kind: crate::master_library::MasterKind| {
            record.masters.iter().any(|master| master.kind == kind)
        };
        let calibration_tile = |group: FrameGroup, kind| {
            let frames = count(group);
            Tile {
                value: if frames > 0 {
                    frames.to_string()
                } else {
                    DASH.to_string()
                },
                label: group.title().to_string(),
                note: uses_master(kind).then(|| tr("Master used")),
            }
        };
        let night_count = nights_of_lights.len()
            + usize::from(used_lights.iter().any(|file| file.night.is_none()));
        let tiles = vec![
            Tile {
                value: used_lights.len().to_string(),
                label: FrameGroup::Lights.title().to_string(),
                note: (!left_out.is_empty()).then(|| left_out_text(left_out.len())),
            },
            calibration_tile(FrameGroup::Flats, crate::master_library::MasterKind::Flat),
            calibration_tile(FrameGroup::Darks, crate::master_library::MasterKind::Dark),
            calibration_tile(FrameGroup::Bias, crate::master_library::MasterKind::Bias),
            Tile {
                value: night_count.to_string(),
                label: if night_count == 1 {
                    tr("Night")
                } else {
                    tr("Nights")
                },
                note: None,
            },
        ];

        // The tiles of a mosaic.
        let mosaic_tiles: Vec<TileRow> = record
            .tiles
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|tile| TileRow {
                title: tile.title.clone(),
                lights: tile.lights.to_string(),
                exposure: SessionManager::duration_text(tile.seconds),
                reference: tile.reference_file.clone(),
                weight: format!("{:.1}\u{00A0}%", tile.weight),
            })
            .collect();
        let is_mosaic = !mosaic_tiles.is_empty();

        // The table per night: lights by filter and exposure time, the calibration frames of the night.
        let mut ordered_keys: Vec<String> = record
            .files
            .iter()
            .map(|file| file.night.clone().unwrap_or_else(|| "nodate".to_string()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        ordered_keys.sort_by(|lhs, rhs| match (lhs == "nodate", rhs == "nodate") {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            (false, false) => lhs.cmp(rhs),
        });
        let night_title = |night: Option<&str>| {
            night
                .and_then(CaptureTime::display_date_of_night)
                .unwrap_or_else(|| tr("No Date"))
        };
        let night_key = |file: &File| file.night.clone().unwrap_or_else(|| "nodate".to_string());
        let night_row = |key: &str| -> Option<NightRow> {
            let used: Vec<&File> = used_lights
                .iter()
                .copied()
                .filter(|file| night_key(file) == key)
                .collect();
            // Lights count together when their exposure reads the same ("180 s"), whatever the doubles behind it are.
            let mut counts: BTreeMap<LightGroupKey, LightGroupCount> = BTreeMap::new();
            for light in &used {
                let line = (
                    filter_text(&light.filter),
                    StackingSession::exposure_label(light.exposure),
                );
                let entry = counts.entry(line).or_insert((0, light.exposure));
                entry.0 += 1;
            }
            let mut lines: Vec<(&LightGroupKey, &LightGroupCount)> = counts.iter().collect();
            lines.sort_by(|lhs, rhs| {
                localized_standard_compare(&lhs.0.0, &rhs.0.0)
                    .then_with(|| lhs.1.1.unwrap_or(-1.0).total_cmp(&rhs.1.1.unwrap_or(-1.0)))
            });
            let lines: Vec<String> = lines
                .iter()
                .map(|(key, (count, exposure))| {
                    format!("{} {count} × {}", key.0, exposure_text(*exposure))
                })
                .collect();
            let out = left_out
                .iter()
                .filter(|file| night_key(file) == key)
                .count();
            let frames = |group: FrameGroup| {
                let frames = calibration_files
                    .iter()
                    .filter(|file| {
                        file.group == group && file.status == Status::Used && night_key(file) == key
                    })
                    .count();
                if frames > 0 {
                    frames.to_string()
                } else {
                    DASH.to_string()
                }
            };
            let row = NightRow {
                id: key.to_string(),
                title: night_title((key != "nodate").then_some(key)),
                lights: lines,
                left_out: (out > 0).then(|| left_out_text(out)),
                flats: frames(FrameGroup::Flats),
                darks: frames(FrameGroup::Darks),
                bias: frames(FrameGroup::Bias),
            };
            let is_empty = row.lights.is_empty()
                && out == 0
                && row.flats == DASH
                && row.darks == DASH
                && row.bias == DASH;
            (!is_empty).then_some(row)
        };
        let nights: Vec<NightRow> = ordered_keys
            .iter()
            .filter_map(|key| night_row(key))
            .collect();

        // Calibration per session.
        let cell_text = |cell: &super::record::MatrixCell| -> String {
            if let Some(name) = &cell.master_name {
                return master_text(name, cell.master_origin.as_deref());
            }
            let frames = cell.frame_count;
            match origin_of_code(&cell.origin) {
                Some(Origin::Own) => trf("Own (%lld)", &[&frames]),
                Some(Origin::Shared) => trf("Shared (%lld)", &[&frames]),
                Some(Origin::AllSessions) => trf("All Sessions (%lld)", &[&frames]),
                Some(Origin::Missing) => Origin::Missing.title().to_string(),
                Some(Origin::NoneInProject) => Origin::NoneInProject.title().to_string(),
                Some(Origin::WithoutFlat) => tr("Without flat"),
                Some(Origin::NotNeeded) | None => DASH.to_string(),
            }
        };
        let calibration = record.matrix.as_ref().and_then(|matrix| {
            if matrix.rows.is_empty() || matrix.columns.is_empty() {
                return None;
            }
            Some(CalibrationTable {
                columns: matrix
                    .columns
                    .iter()
                    .map(|column| {
                        MasterSlot::new(column.kind, column.label.as_deref(), None).title()
                    })
                    .collect(),
                rows: matrix
                    .rows
                    .iter()
                    .map(|row| MatrixRowText {
                        title: session_title(record, &row.session),
                        is_excluded: row.is_excluded,
                        cells: row
                            .cells
                            .iter()
                            .map(|cell| MatrixCellText {
                                text: cell_text(cell),
                                warns: cell.warns,
                            })
                            .collect(),
                    })
                    .collect(),
                warnings: matrix.warnings.clone(),
            })
        });

        // What each group of lights was calibrated with.
        let assignments: Vec<AssignmentRow> = record
            .assignments
            .iter()
            .map(|group| {
                let exposure = group
                    .exposure_label
                    .as_deref()
                    .map(StackingSession::exposure_text_of_label);
                AssignmentRow {
                    session: group
                        .session
                        .as_deref()
                        .map_or_else(|| DASH.to_string(), |key| session_title(record, key)),
                    lights: format!(
                        "{} · {} · {}",
                        filter_text(&group.filter),
                        exposure.unwrap_or_else(|| StackingSession::NO_EXPOSURE_NAME.to_string()),
                        SessionManager::lights_text(group.light_count)
                    ),
                    flat: describe_with_bias(&group.flat, group.flat_bias.as_ref()),
                    dark: describe_with_bias(&group.dark, group.dark_bias.as_ref()),
                    bias: describe(&group.bias),
                }
            })
            .collect();

        let headings = Headings {
            night: tr("Night"),
            lights: FrameGroup::Lights.title().to_string(),
            flats: FrameGroup::Flats.title().to_string(),
            darks: FrameGroup::Darks.title().to_string(),
            bias: FrameGroup::Bias.title().to_string(),
            file: tr("File"),
            utc: tr("UTC"),
            local: tr("Local"),
            exposure: tr("Exp."),
            filter: tr("Filter"),
            gain: tr("Gain"),
            temperature: tr("Temp."),
            fwhm: tr("FWHM"),
            stars: tr("Stars"),
            score: tr("Score"),
            status: tr("Status"),
            session: tr("Session"),
            light_group: tr("Lights"),
            tile: tr("Tile"),
            exposure_total: tr("Exposure"),
            reference: tr("Reference"),
            weight: tr("Weight"),
        };
        let section_titles = SectionTitles {
            nights: tr("Nights"),
            calibration: tr("Calibration"),
            calibration_per_group: tr("Calibration per group of lights"),
            files: tr("Files"),
            tiles: tr("Tiles"),
        };

        // The detailed part: every file, by night and type.
        let mut sections: Vec<NightSection> = Vec::new();
        let mut footnotes: Vec<String> = Vec::new();
        if level == ReportLevel::Detailed {
            let utc = Zone::utc();
            let local_zone = |file: &File| if file.uses_camera_clock { &utc } else { &zone };
            let uses_day_offset = record.files.iter().any(|file| {
                file.captured_at.is_some_and(|moment| {
                    let night = file.night.as_deref();
                    day_offset(moment, &utc, night) != 0
                        || day_offset(moment, local_zone(file), night) != 0
                })
            });
            let gain_text = |value: Option<f64>| {
                value.map_or_else(|| DASH.to_string(), StackingSession::gain_text)
            };
            let row = |file: &File| -> FileRow {
                let (status, kind) = match file.status {
                    Status::Used => (status_text(file.status), StatusKind::Used),
                    Status::Reference => (status_text(file.status), StatusKind::Reference),
                    Status::Skipped => (status_text(file.status), StatusKind::Skipped),
                    _ => (status_text(file.status), StatusKind::Left),
                };
                let reason = file.reason.as_deref().map(str::trim).unwrap_or_default();
                FileRow {
                    name: file.name.clone(),
                    utc: file
                        .captured_at
                        .filter(|_| !file.uses_camera_clock)
                        .map_or_else(
                            || DASH.to_string(),
                            |moment| clock_with_offset(moment, &utc, file.night.as_deref()),
                        ),
                    local: file.captured_at.map_or_else(
                        || DASH.to_string(),
                        |moment| clock_with_offset(moment, local_zone(file), file.night.as_deref()),
                    ),
                    uses_camera_clock: file.uses_camera_clock,
                    exposure: exposure_text(file.exposure),
                    filter: file.filter.clone().unwrap_or_else(|| DASH.to_string()),
                    gain: gain_text(file.gain),
                    temperature: file
                        .temperature
                        .map_or_else(|| DASH.to_string(), FrameListing::temperature_text),
                    fwhm: file
                        .fwhm
                        .map_or_else(|| DASH.to_string(), |value| format!("{value:.2}")),
                    stars: file
                        .stars
                        .map_or_else(|| DASH.to_string(), |value| value.to_string()),
                    score: file
                        .score
                        .map_or_else(|| DASH.to_string(), |value| format!("{value:.2}")),
                    status,
                    status_kind: kind,
                    tile: is_mosaic.then(|| file.tile.clone().unwrap_or_else(|| DASH.to_string())),
                    note: (!reason.is_empty()).then(|| reason.to_string()),
                }
            };
            for key in &ordered_keys {
                let mine: Vec<&File> = record
                    .files
                    .iter()
                    .filter(|file| night_key(file) == *key)
                    .collect();
                let heading = night_title((key != "nodate").then_some(key.as_str()));
                let mut blocks: Vec<FileBlock> = Vec::new();
                for group in [
                    FrameGroup::Lights,
                    FrameGroup::Flats,
                    FrameGroup::Darks,
                    FrameGroup::Bias,
                ] {
                    let mut files: Vec<&File> = mine
                        .iter()
                        .copied()
                        .filter(|file| file.group == group)
                        .collect();
                    files.sort_by(|lhs, rhs| {
                        let left = lhs.sort_moment(&zone).unwrap_or(i64::MAX);
                        let right = rhs.sort_moment(&zone).unwrap_or(i64::MAX);
                        left.cmp(&right)
                            .then_with(|| localized_standard_compare(&lhs.name, &rhs.name))
                    });
                    // One block per session, in the order the files come: the frames of a night are mostly of its own session, but
                    // the flats of All Sessions, say, are told apart.
                    let mut order: Vec<&str> = Vec::new();
                    for file in &files {
                        if !order.contains(&file.session.as_str()) {
                            order.push(file.session.as_str());
                        }
                    }
                    for session in order {
                        let in_session: Vec<&File> = files
                            .iter()
                            .copied()
                            .filter(|file| file.session == session)
                            .collect();
                        let title = session_title(record, session);
                        blocks.push(FileBlock {
                            title: format!(
                                "{} ({}){}",
                                group.name(),
                                in_session.len(),
                                if title == heading {
                                    String::new()
                                } else {
                                    format!(" · {title}")
                                }
                            ),
                            rows: in_session.into_iter().map(row).collect(),
                        });
                    }
                }
                if !blocks.is_empty() {
                    sections.push(NightSection {
                        title: heading,
                        blocks,
                    });
                }
            }
            if record.files.iter().any(|file| file.uses_camera_clock) {
                footnotes.push(tr("† Camera RAW files carry the camera's clock reading as the capture time, which is not UTC: it is shown as it is in the Local column, and the UTC column stays empty."));
            }
            if uses_day_offset {
                footnotes.push(tr("+1d and −1d: the capture is on a later or earlier calendar day than the evening that names the night."));
            }
            footnotes.push(trf(
                "Local times are in the time zone %@.",
                &[&zone.identifier()],
            ));
        }

        FrameReport {
            level,
            language_code: "en".to_string(),
            title,
            result_line: trf("Result %@", &[&record.result_file]),
            span_line: span.join(" · "),
            created_line: format!(
                "Created {} at {}",
                CaptureTime::display_date(record.created_at, &zone),
                CaptureTime::clock(record.created_at, &zone, OffsetMarking::Never)
            ),
            field,
            tiles,
            mosaic_tiles,
            nights,
            calibration,
            assignments,
            headings,
            sections,
            footnotes,
            section_titles,
        }
    }
}
