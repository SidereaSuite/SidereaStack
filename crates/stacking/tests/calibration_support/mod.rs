//! Header-only projects for the calibration tests (Swift: the private `frame`/`project`/`lights`/`flats`/`darks` helpers of
//! `SessionCalibrationTests` and `CalibrationMatrixTests`). Frames never touch the disk.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::calibration_matrix::{CalibrationMatrix, CellId};
use stack_stacking::project_masters::MasterOrigin;
use stack_stacking::time::{CaptureTime, Zone};
use stack_stacking::{
    CaptureScope, FrameGroup, FrameInfo, FrameProject, MasterEntry, MasterKind, MasterSlot,
    SessionFrame, StackingSession,
};

pub const NIGHT_A: &str = "night-2026-04-20";
pub const NIGHT_B: &str = "night-2026-04-21";
pub const NIGHT_C: &str = "night-2026-04-22";
pub const TITLE_A: &str = "20 Apr 2026";
pub const TITLE_B: &str = "21 Apr 2026";
pub const TITLE_C: &str = "22 Apr 2026";

pub type Frames = Vec<(SessionFrame, FrameGroup)>;

pub fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

/// A 10 x 10 mono RGGB frame with the header fields the calibration logic reads.
pub fn frame_with(
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
    temperature: Option<f64>,
) -> SessionFrame {
    SessionFrame::new(
        url(name),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: exposure,
                frame_type: Some(frame_type),
                sensor_temperature: temperature,
                filter: filter.map(str::to_string),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

pub fn frame(
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
) -> SessionFrame {
    frame_with(name, frame_type, filter, exposure, date_obs, None)
}

/// A project in UTC holding the frames, nothing assigned (the project of `CalibrationMatrixTests`).
pub fn project(frames: Frames) -> FrameProject {
    let mut project = FrameProject::new("Matrix");
    project.time_zone = Zone::utc();
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
    project
}

/// `project` with every flat assigned to the session of the night it was taken in, where that night has lights (the default
/// `flatsOfTheirNight: true` of `SessionCalibrationTests`).
pub fn project_flats_of_their_night(frames: Frames) -> FrameProject {
    let mut project = project(frames);
    let utc = Zone::utc();
    let light_nights: BTreeSet<String> = project
        .entries_in(FrameGroup::Lights)
        .iter()
        .filter_map(|entry| entry.captured_at)
        .map(|moment| CaptureTime::night_of(moment, &utc))
        .collect();
    for entry in project.entries_in(FrameGroup::Flats) {
        let Some(moment) = entry.captured_at else {
            continue;
        };
        let night = CaptureTime::night_of(moment, &utc);
        if light_nights.contains(&night) {
            project.assign(
                &BTreeSet::from([entry.url.clone()]),
                &CaptureScope::session(stack_stacking::CaptureSession::night_id(&night)),
            );
        }
    }
    project
}

pub fn lights_of(
    prefix: &str,
    night: &str,
    count: usize,
    filter: Option<&str>,
    exposure: f64,
    temperature: Option<f64>,
) -> Frames {
    (0..count)
        .map(|index| {
            (
                frame_with(
                    &format!("{prefix}{index}"),
                    FrameType::Light,
                    filter,
                    Some(exposure),
                    Some(&format!("{night}T22:0{index}:00")),
                    temperature,
                ),
                FrameGroup::Lights,
            )
        })
        .collect()
}

/// Three 60 s CL lights of a night.
pub fn lights(prefix: &str, night: &str) -> Frames {
    lights_of(prefix, night, 3, Some("CL"), 60.0, None)
}

pub fn lights_exposed(prefix: &str, night: &str, exposure: f64) -> Frames {
    lights_of(prefix, night, 3, Some("CL"), exposure, None)
}

pub fn flats_of(prefix: &str, night: &str, count: usize, filter: Option<&str>) -> Frames {
    (0..count)
        .map(|index| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Flat,
                    filter,
                    Some(1.0),
                    Some(&format!("{night}T18:0{index}:00")),
                ),
                FrameGroup::Flats,
            )
        })
        .collect()
}

/// Two CL flats of a night.
pub fn flats(prefix: &str, night: &str) -> Frames {
    flats_of(prefix, night, 2, Some("CL"))
}

pub fn flats_filter(prefix: &str, night: &str, filter: Option<&str>) -> Frames {
    flats_of(prefix, night, 2, filter)
}

pub fn darks_of(
    prefix: &str,
    exposure: f64,
    count: usize,
    night: &str,
    temperature: Option<f64>,
) -> Frames {
    (0..count)
        .map(|index| {
            (
                frame_with(
                    &format!("{prefix}{index}"),
                    FrameType::Dark,
                    None,
                    Some(exposure),
                    Some(&format!("{night}T10:0{index}:00")),
                    temperature,
                ),
                FrameGroup::Darks,
            )
        })
        .collect()
}

/// Three 60 s darks of the night before the lights.
pub fn darks(prefix: &str) -> Frames {
    darks_of(prefix, 60.0, 3, "2026-04-19", None)
}

pub fn darks_exposed(prefix: &str, exposure: f64) -> Frames {
    darks_of(prefix, exposure, 3, "2026-04-19", None)
}

pub fn bias_of(prefix: &str, night: &str, count: usize) -> Frames {
    (0..count)
        .map(|index| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Bias,
                    None,
                    Some(0.0),
                    Some(&format!("{night}T10:3{index}:00")),
                ),
                FrameGroup::Bias,
            )
        })
        .collect()
}

/// Two bias frames of the night before the lights.
pub fn bias_frames(prefix: &str) -> Frames {
    bias_of(prefix, "2026-04-19", 2)
}

pub fn urls(frames: &Frames) -> BTreeSet<PathBuf> {
    frames.iter().map(|(frame, _)| frame.url.clone()).collect()
}

pub fn scope_of(ids: &[&str]) -> CaptureScope {
    CaptureScope::new(ids.iter().map(|id| id.to_string()).collect())
}

pub fn cell_id(session: &str, column: &str) -> CellId {
    CellId {
        session: session.to_string(),
        column: column.to_string(),
    }
}

pub fn slot(kind: MasterKind, label: Option<&str>, session: Option<&str>) -> MasterSlot {
    MasterSlot::new(kind, label, session)
}

pub fn bias_slot() -> MasterSlot {
    slot(MasterKind::Bias, None, None)
}

pub fn dark(exposure: &str) -> MasterSlot {
    slot(MasterKind::Dark, Some(exposure), None)
}

pub fn dark_in(exposure: &str, session: &str) -> MasterSlot {
    slot(MasterKind::Dark, Some(exposure), Some(session))
}

pub fn flat(filter: &str) -> MasterSlot {
    slot(MasterKind::Flat, Some(filter), None)
}

pub fn flat_in(filter: &str, session: &str) -> MasterSlot {
    slot(MasterKind::Flat, Some(filter), Some(session))
}

/// A finished master of the library that fits 10 x 10 lights.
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

/// The matrix the way the window builds it: the built masters are the crate's provisional answer.
pub fn matrix_of(project: &FrameProject) -> CalibrationMatrix {
    matrix_with(project, &[], &[])
}

pub fn matrix_with(
    project: &FrameProject,
    masters: &[MasterEntry],
    warnings: &[stack_stacking::StackingWarning],
) -> CalibrationMatrix {
    project.calibration_matrix(
        masters,
        warnings,
        &stack_stacking::calibration_matrix::built_master_slots,
    )
}

pub fn stacked(project: &FrameProject) -> StackingSession {
    project.stacked_session()
}

/// What the plan of a run calibrates each light group with (Swift: `StackingPipeline.plannedCalibrations`, which belongs to the
/// pipeline ticket SIDEREA-247): the group's session, filter and exposure, the slot of each master and the frames of the set it is
/// built from. Built from `FrameSets::calibration`, the one lookup the plan, the slots and the matrix share.
pub struct PlannedCalibration {
    pub session: Option<String>,
    pub filter: Option<String>,
    pub exposure_label: Option<String>,
    pub bias_slot: MasterSlot,
    pub dark_slot: MasterSlot,
    pub flat_slot: MasterSlot,
    pub bias: Option<Vec<PathBuf>>,
    pub dark: Option<Vec<PathBuf>>,
    pub flat: Option<Vec<PathBuf>>,
}

pub fn planned_calibrations(session: &StackingSession) -> Vec<PlannedCalibration> {
    let sets = session.frame_sets();
    let urls = |frames: &[SessionFrame]| frames.iter().map(|f| f.url.clone()).collect::<Vec<_>>();
    let mut plan = Vec::new();
    for set in &sets.lights {
        for group in &set.groups {
            let found = sets.calibration(
                set.filter.as_deref(),
                group.exposure,
                group.label.as_deref(),
                group.session().as_deref(),
            );
            plan.push(PlannedCalibration {
                session: group.session(),
                filter: set.filter.clone(),
                exposure_label: group.label.clone(),
                bias_slot: found.bias_slot.clone(),
                dark_slot: found.dark_slot.clone(),
                flat_slot: found.flat_slot.clone(),
                bias: found.bias.map(|index| urls(&sets.bias_sets[index].frames)),
                dark: found.dark.map(|dark| urls(&sets.darks[dark.index].frames)),
                flat: found.flat.map(|index| urls(&sets.flats[index].frames)),
            });
        }
    }
    plan
}
