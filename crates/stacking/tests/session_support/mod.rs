//! In-memory projects for the session tests (Swift: the private `frame`/`project`/`lights`/`flats` helpers of `SessionManagementTests`,
//! `SessionSetsTests` and `CaptureSessionTests`). Frames never touch the disk: the project holds headers only.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::time::Zone;
use stack_stacking::{CaptureScope, FrameGroup, FrameInfo, FrameProject, SessionFrame};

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

/// A 10 x 10 mono frame with the header fields the session logic reads (`frame(_:_:filter:exposure:at:)` in Swift).
pub fn frame(
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
) -> SessionFrame {
    frame_with_extension(name, "fits", frame_type, filter, exposure, date_obs)
}

pub fn frame_with_extension(
    name: &str,
    extension: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{name}.{extension}")),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: exposure,
                frame_type: Some(frame_type),
                filter: filter.map(str::to_string),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

/// A project in UTC holding the frames.
pub fn project(frames: Frames) -> FrameProject {
    project_in(frames, Zone::utc())
}

pub fn project_in(frames: Frames, zone: Zone) -> FrameProject {
    let mut project = FrameProject::new("Sessions");
    project.time_zone = zone;
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
    project
}

pub fn lights(prefix: &str, night: &str, count: usize, filter: Option<&str>) -> Frames {
    (0..count)
        .map(|index| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Light,
                    filter,
                    Some(60.0),
                    Some(&format!("{night}T22:0{index}:00")),
                ),
                FrameGroup::Lights,
            )
        })
        .collect()
}

/// Three CL lights of a night.
pub fn lights_cl(prefix: &str, night: &str) -> Frames {
    lights(prefix, night, 3, Some("CL"))
}

pub fn flats(prefix: &str, night: &str, count: usize, filter: Option<&str>) -> Frames {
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
pub fn flats_cl(prefix: &str, night: &str) -> Frames {
    flats(prefix, night, 2, Some("CL"))
}

/// Three 60 s darks of the night before the lights.
pub fn darks(prefix: &str) -> Frames {
    darks_of(prefix, 60.0, 3, "2026-04-19")
}

pub fn darks_of(prefix: &str, exposure: f64, count: usize, night: &str) -> Frames {
    (0..count)
        .map(|index| {
            (
                frame(
                    &format!("{prefix}{index}"),
                    FrameType::Dark,
                    None,
                    Some(exposure),
                    Some(&format!("{night}T10:0{index}:00")),
                ),
                FrameGroup::Darks,
            )
        })
        .collect()
}

pub fn bias_frames(prefix: &str, night: &str, count: usize) -> Frames {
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

pub fn urls(frames: &Frames) -> BTreeSet<PathBuf> {
    frames.iter().map(|(frame, _)| frame.url.clone()).collect()
}

pub fn set_of(ids: &[&str]) -> CaptureScope {
    CaptureScope::new(ids.iter().map(|id| id.to_string()).collect())
}

pub fn one(url: PathBuf) -> BTreeSet<PathBuf> {
    BTreeSet::from([url])
}

pub fn ids_of(project: &FrameProject) -> Vec<String> {
    project
        .session_list()
        .into_iter()
        .map(|session| session.id)
        .collect()
}

/// Two nights of CL lights with the flat of each night assigned to its night, and darks that belong to All Sessions.
pub fn two_nights() -> FrameProject {
    let mut project = project(
        [
            lights_cl("la", "2026-04-20"),
            lights_cl("lb", "2026-04-21"),
            flats_cl("fa", "2026-04-20"),
            flats_cl("fb", "2026-04-21"),
            darks("d"),
        ]
        .concat(),
    );
    project.assign(
        &urls(&flats_cl("fa", "2026-04-20")),
        &CaptureScope::session(NIGHT_A),
    );
    project.assign(
        &urls(&flats_cl("fb", "2026-04-21")),
        &CaptureScope::session(NIGHT_B),
    );
    project
}

/// Night A has lights and no flat, night B has lights and a flat assigned to it; the darks are in All Sessions.
pub fn flat_only_in_b() -> FrameProject {
    let mut project = project(
        [
            lights_cl("la", "2026-04-20"),
            lights_cl("lb", "2026-04-21"),
            flats_cl("fb", "2026-04-21"),
            darks("d"),
        ]
        .concat(),
    );
    project.assign(
        &urls(&flats_cl("fb", "2026-04-21")),
        &CaptureScope::session(NIGHT_B),
    );
    project
}

/// Three nights of CL lights; the only flat is assigned to night C, and the darks are in All Sessions.
pub fn three_nights_flat_in_c() -> FrameProject {
    let mut project = project(
        [
            lights_cl("la", "2026-04-20"),
            lights_cl("lb", "2026-04-21"),
            lights_cl("lc", "2026-04-22"),
            flats_cl("fc", "2026-04-22"),
            darks("d"),
        ]
        .concat(),
    );
    project.assign(
        &urls(&flats_cl("fc", "2026-04-22")),
        &CaptureScope::session(NIGHT_C),
    );
    project
}

/// Three nights of CL lights and nothing else.
pub fn three_nights() -> FrameProject {
    project(
        [
            lights_cl("la", "2026-04-20"),
            lights_cl("lb", "2026-04-21"),
            lights_cl("lc", "2026-04-22"),
        ]
        .concat(),
    )
}
