//! Port of the plan parts of Swift's `MasterCaptureNightTests` (SIDEREA-247, left by 246): the DATE-OBS and the clock marker of a
//! master built from FITS and camera RAW frames, and the project's zone reaching the plan and its master step.

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use common::TempDir;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsReader, FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::pipeline_plan::Plan;
use stack_stacking::stacking_session::{FrameInfo, SessionFrame};
use stack_stacking::stacking_settings::StackingSettings;
use stack_stacking::step::{StackingContext, StackingRun, StackingStep};
use stack_stacking::time::Zone;
use stack_stacking::{FrameGroup, StackingSession};

fn frame(name: &str, date_obs: Option<&str>) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{name}")),
        FrameInfo {
            width: 4,
            height: 4,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: Some(1.0),
                frame_type: Some(FrameType::Flat),
                filter: Some("CL".to_string()),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

fn session(frames: Vec<SessionFrame>, zone: Zone) -> StackingSession {
    let mut session = StackingSession::new();
    for frame in frames {
        session.restore(frame, FrameGroup::Flats);
    }
    session.time_zone = zone;
    session
}

fn zone(id: &str) -> Zone {
    Zone::from_identifier(id).expect("a zone")
}

/// The master the plan of `frames` (flats of one filter, in `zone`) builds when the files it integrates hold the frames' DATE-OBS
/// texts, as converted RAW frames do (the camera's wall clock text), plus its planned step.
fn master_from_plan(
    frames: Vec<SessionFrame>,
    zone: Zone,
) -> (
    ImageMetadata,
    stack_stacking::master_frame_step::MasterFrameStep,
) {
    let plan = Plan::new(&session(frames.clone(), zone), &StackingSettings::default());
    let step = plan.flat_step(0, None);
    let directory = TempDir::new();
    let files: Vec<PathBuf> = frames
        .iter()
        .enumerate()
        .map(|(index, frame)| {
            let metadata = ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                date_obs: frame.info.metadata.date_obs.clone(),
                ..ImageMetadata::default()
            };
            let image = ImageBuffer::filled(4, 4, 1, 0.2)
                .unwrap()
                .with_metadata(metadata);
            let path = directory.join(&format!("frame{index}.fits"));
            FitsWriter.write(&image, &path).unwrap();
            path
        })
        .collect();
    let context = StackingContext::new(directory.path(), Arc::new(ImageFormatRegistry::portable()));
    let metadata = StackingRun::perform(directory.path(), None, context, |context| {
        let master = step.run(&files, context)?;
        Ok(FitsReader.read_info(&master).unwrap().metadata)
    })
    .expect("a master");
    (metadata, step)
}

fn marker(metadata: &ImageMetadata) -> Option<String> {
    metadata.header_cards.get("TIMESYS").map(|text| {
        text.trim_matches(|c: char| c == '\'' || c == ' ')
            .to_string()
    })
}

#[test]
fn a_master_from_fits_and_raw_frames_takes_the_date_and_the_clock_of_the_frame_taken_first() {
    // New York is UTC-4 in April. The FITS frame is 2026-04-21T15:00Z = 11:00 EDT; the RAW wall clock 13:00 is 13:00 local. By the
    // local clock the FITS frame is first: its UTC text is the DATE-OBS and there is no camera-clock marker. Compared as raw texts
    // (13:00 < 15:00) the RAW frame would give its wall clock as DATE-OBS without a TIMESYS, four hours off.
    let (metadata, step) = master_from_plan(
        vec![
            frame("a.cr2", Some("2026-04-21T13:00:00")),
            frame("b.fits", Some("2026-04-21T15:00:00")),
        ],
        zone("America/New_York"),
    );
    assert_eq!(metadata.date_obs.as_deref(), Some("2026-04-21T15:00:00"));
    assert_eq!(marker(&metadata), None);
    assert!(!step.uses_camera_clock);
}

#[test]
fn a_master_whose_raw_frame_was_taken_first_carries_the_camera_clock_and_its_marker() {
    // Berlin is UTC+2 in April. The FITS frame is 2026-04-21T10:00Z = 12:00 CEST; the RAW wall clock 11:00 is 11:00 local, so the RAW
    // frame is first although its text (11:00) is later than the FITS text (10:00): its wall clock is the DATE-OBS and TIMESYS says
    // LOCAL.
    let (metadata, step) = master_from_plan(
        vec![
            frame("a.cr2", Some("2026-04-21T11:00:00")),
            frame("b.fits", Some("2026-04-21T10:00:00")),
        ],
        zone("Europe/Berlin"),
    );
    assert_eq!(metadata.date_obs.as_deref(), Some("2026-04-21T11:00:00"));
    assert_eq!(marker(&metadata).as_deref(), Some("LOCAL"));
    assert!(step.uses_camera_clock);
}

#[test]
fn the_projects_zone_reaches_the_plan_and_its_master_step() {
    // The same two frames: in New York the FITS one (11:00 local) is first, in UTC the RAW one (13:00 against 15:00).
    let frames = vec![
        frame("a.cr2", Some("2026-04-21T13:00:00")),
        frame("b.fits", Some("2026-04-21T15:00:00")),
    ];
    let in_new_york = Plan::new(
        &session(frames.clone(), zone("America/New_York")),
        &StackingSettings::default(),
    );
    let in_utc = Plan::new(&session(frames, Zone::utc()), &StackingSettings::default());
    assert!(in_new_york.time_zone == zone("America/New_York") && in_utc.time_zone == Zone::utc());
    assert!(!in_new_york.flat_step(0, None).uses_camera_clock);
    assert_eq!(
        in_new_york.flat_step(0, None).earliest_date_obs.as_deref(),
        Some("2026-04-21T15:00:00")
    );
    assert!(in_utc.flat_step(0, None).uses_camera_clock);
    assert_eq!(
        in_utc.flat_step(0, None).earliest_date_obs.as_deref(),
        Some("2026-04-21T13:00:00")
    );
}
