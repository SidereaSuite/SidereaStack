//! Header-only projects for the frame report tests (Swift: the private helpers at the top of `FrameReportTests`). Frames never touch
//! the disk.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::alignment_report::{AlignmentResults, AlignmentStatus, FrameAlignment};
use stack_stacking::project_masters::MasterOrigin;
use stack_stacking::report::record::{FrameReportRecord, RecordSource};
use stack_stacking::step::StackingEvent;
use stack_stacking::time::Zone;
use stack_stacking::{
    CalibrationMatrix, FrameGroup, FrameInfo, FrameProject, MasterEntry, MasterKind, SessionFrame,
    StackBasis, StackingPipeline, StackingSettings,
};

pub const NIGHT_A: &str = "night-2026-04-20";
pub const NIGHT_B: &str = "night-2026-04-21";

pub type Frames = Vec<(SessionFrame, FrameGroup)>;

pub fn file_url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

pub fn frame(
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
    gain: Option<f64>,
) -> SessionFrame {
    SessionFrame::new(
        file_url(name),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: exposure,
                frame_type: Some(frame_type),
                gain,
                filter: filter.map(str::to_string),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

pub fn project(frames: Frames) -> FrameProject {
    let mut project = FrameProject::new("NGC 281");
    project.time_zone = Zone::utc();
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
    project
}

pub fn lights_of(prefix: &str, times: &[&str], filter: Option<&str>, exposure: f64) -> Frames {
    times
        .iter()
        .enumerate()
        .map(|(index, time)| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Light,
                    filter,
                    Some(exposure),
                    Some(time),
                    None,
                ),
                FrameGroup::Lights,
            )
        })
        .collect()
}

pub fn lights(prefix: &str, times: &[&str]) -> Frames {
    lights_of(prefix, times, Some("CL"), 60.0)
}

pub fn flats_of(prefix: &str, times: &[&str], filter: Option<&str>) -> Frames {
    times
        .iter()
        .enumerate()
        .map(|(index, time)| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Flat,
                    filter,
                    Some(1.0),
                    Some(time),
                    None,
                ),
                FrameGroup::Flats,
            )
        })
        .collect()
}

pub fn flats(prefix: &str, times: &[&str]) -> Frames {
    flats_of(prefix, times, Some("CL"))
}

pub fn darks_of(prefix: &str, times: &[&str], exposure: f64) -> Frames {
    times
        .iter()
        .enumerate()
        .map(|(index, time)| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Dark,
                    None,
                    Some(exposure),
                    Some(time),
                    None,
                ),
                FrameGroup::Darks,
            )
        })
        .collect()
}

pub fn darks(prefix: &str, times: &[&str]) -> Frames {
    darks_of(prefix, times, 60.0)
}

pub fn bias_frames(prefix: &str, times: &[&str]) -> Frames {
    times
        .iter()
        .enumerate()
        .map(|(index, time)| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Bias,
                    None,
                    Some(0.0),
                    Some(time),
                    None,
                ),
                FrameGroup::Bias,
            )
        })
        .collect()
}

pub fn entry(kind: MasterKind, id: &str, filter: &str, exposure: Option<f64>) -> MasterEntry {
    let mut entry = MasterEntry::new(id, kind);
    entry.exposure_time = exposure;
    entry.width = 10;
    entry.height = 10;
    entry.channel_count = 1;
    entry.filter = (kind == MasterKind::Flat).then(|| filter.to_string());
    entry.created_at = 1_000_000;
    entry.origin = MasterOrigin::Library;
    entry
}

/// Two nights of CL lights (the second one's last light is after local noon, so it opens a third night), flats before the first night,
/// darks and bias in between.
pub fn fixture() -> FrameProject {
    let mut frames = lights(
        "la",
        &[
            "2026-04-20T22:00:00",
            "2026-04-20T23:00:00",
            "2026-04-21T03:00:00",
            "2026-04-21T13:00:00",
        ],
    );
    frames.extend(flats("fc", &["2026-04-20T18:00:00", "2026-04-21T10:00:00"]));
    frames.extend(darks(
        "d",
        &[
            "2026-04-19T10:00:00",
            "2026-04-19T10:05:00",
            "2026-04-19T10:10:00",
        ],
    ));
    frames.extend(bias_frames(
        "b",
        &["2026-04-19T10:30:00", "2026-04-19T10:31:00"],
    ));
    project(frames)
}

pub fn first_basis(project: &FrameProject, settings: &StackingSettings) -> StackBasis {
    StackingPipeline::stack_bases(&project.stacked_session(), settings).remove(0)
}

pub const CREATED_AT: i64 = 1_776_000_000;

/// What `record(...)` of the Swift tests takes besides the project.
#[derive(Default)]
pub struct RecordParts {
    pub skipped: BTreeMap<PathBuf, String>,
    pub alignments: AlignmentResults,
    pub matrix: Option<CalibrationMatrix>,
    pub premade: BTreeMap<PathBuf, stack_stacking::report::PremadeMasterInfo>,
    pub settings: StackingSettings,
}

pub fn record(project: &FrameProject) -> FrameReportRecord {
    record_with(project, RecordParts::default())
}

pub fn record_with(project: &FrameProject, parts: RecordParts) -> FrameReportRecord {
    let basis = first_basis(project, &parts.settings);
    let mut source = RecordSource::new(
        project,
        &basis,
        "NGC281-20260421-120000.fits",
        &parts.skipped,
        &parts.alignments,
    );
    source.matrix = parts.matrix.as_ref();
    source.premade = parts.premade.clone();
    source.created_at = CREATED_AT;
    FrameReportRecord::new(source)
}

pub fn reference(name: &str) -> AlignmentResults {
    let mut results = AlignmentResults::new();
    results.record(&StackingEvent::Aligned(FrameAlignment::new(
        file_url(name),
        100,
        None,
        None,
        AlignmentStatus::Reference,
    )));
    results
}

pub fn matrix_of(project: &FrameProject, masters: &[MasterEntry]) -> CalibrationMatrix {
    project.calibration_matrix(
        masters,
        &[],
        &stack_stacking::calibration_matrix::built_master_slots,
    )
}

/// A camera RAW light: its DATE-OBS is the camera's wall clock.
pub fn raw_light(name: &str, date_obs: &str, exposure: f64) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{name}.CR2")),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: Some(exposure),
                frame_type: Some(FrameType::Light),
                date_obs: Some(date_obs.to_string()),
                ..ImageMetadata::default()
            },
        },
    )
}
