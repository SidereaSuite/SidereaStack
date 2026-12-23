//! Fixtures of the mosaic tile tests (Swift: the private helpers of `TileLayoutTests`, `FrameProjectTilesTests`, `TileExposureTests`,
//! `FramePositionsTests`) and a fake [`MosaicAnalysis`] that holds what the Swift tests save into the analysis and plate solve stores.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stack_core::{ImageMetadata, SkyCoordinate};
use stack_stacking::mosaic::reference_world::{
    MosaicAnalysis, ReferenceWorld, StarMark, TilePlate,
};
use stack_stacking::{FrameEntry, FrameGroup, FrameInfo, FrameProject, SessionFrame};

/// `/frames/<name>.fits`.
pub fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

/// A mono light of 100 x 80 pixels, 180 s, filter Ha, captured `minute` minutes after 22:00.
pub fn frame(name: &str, minute: u32) -> SessionFrame {
    frame_at(url(name), minute, 100, 80)
}

pub fn frame_at(file: PathBuf, minute: u32, width: usize, height: usize) -> SessionFrame {
    SessionFrame::new(
        file,
        FrameInfo {
            width,
            height,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: Some(180.0),
                filter: Some("Ha".into()),
                date_obs: Some(format!("2026-04-20T22:{minute:02}:00")),
                ..ImageMetadata::default()
            },
        },
    )
}

pub fn entry(name: &str, minute: u32) -> FrameEntry {
    FrameEntry::new(&frame(name, minute), FrameGroup::Lights)
}

/// A project in UTC with the frames in the groups given.
pub fn project(frames: Vec<(SessionFrame, FrameGroup)>) -> FrameProject {
    let mut project = FrameProject::new("Mosaic");
    for (frame, group) in frames {
        project.session.restore(frame, group);
    }
    project
}

pub fn point(ra: f64, dec: f64) -> SkyCoordinate {
    SkyCoordinate::new(ra, dec)
}

/// What the stores of the Analyze step hold, by light.
#[derive(Debug, Default)]
pub struct FakeAnalysis {
    pub plates: BTreeMap<PathBuf, TilePlate>,
    pub stars: BTreeMap<PathBuf, Vec<StarMark>>,
}

impl MosaicAnalysis for FakeAnalysis {
    fn world(&self, frame: &Path, _width: usize, _height: usize) -> Option<ReferenceWorld> {
        let plate = self.plates.get(frame)?;
        Some(ReferenceWorld::new(frame.to_path_buf(), plate.clone()))
    }

    fn is_usable_reference(&self, _frame: &Path) -> bool {
        true
    }

    fn stars(&self, frame: &Path) -> Option<Vec<StarMark>> {
        self.stars.get(frame).cloned()
    }

    fn best_reference(&self, _frames: &[PathBuf]) -> Option<PathBuf> {
        None
    }
}
