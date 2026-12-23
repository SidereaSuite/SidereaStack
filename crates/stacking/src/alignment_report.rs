//! Swift: `AlignmentReport.swift`. What the alignment tells about each frame (SIDEREA-104): how many stars were found, how many
//! of them matched the reference's, and the transform that came out. The step reports it as events; the run log, the Stack step
//! and the Frames step's table read it through [`AlignmentResults`]. The text for the app (status words, tooltips) is the app's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stack_core::SimilarityTransform;

use crate::step::StackingEvent;

/// How a frame was moved onto the reference: the displacement of the frame's center, the rotation in degrees and the scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AlignmentGeometry {
    pub shift_x: f64,
    pub shift_y: f64,
    /// Degrees, in image coordinates (y down), reference to frame; a positive angle turns clockwise on the screen.
    pub rotation: f64,
    pub scale: f64,
}

impl AlignmentGeometry {
    /// The transform (reference to frame) seen from the image center: where the center of a `width` x `height` frame lands,
    /// minus where it started, a number that means something even when the frame is rotated, unlike the transform's
    /// translation, which is the shift of the corner the rotation turns around.
    pub fn new(transform: &SimilarityTransform, width: usize, height: usize) -> AlignmentGeometry {
        let center_x = (width as f64 - 1.0) / 2.0;
        let center_y = (height as f64 - 1.0) / 2.0;
        let (x, y) = transform.apply(center_x, center_y);
        AlignmentGeometry {
            shift_x: x - center_x,
            shift_y: y - center_y,
            rotation: transform.rotation * 180.0 / std::f64::consts::PI,
            scale: transform.scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlignmentStatus {
    /// Only the stars were counted (the alignment stopped before it matched this frame).
    Detected,
    /// The frame the others were aligned onto; it comes out unchanged.
    Reference,
    Aligned,
    /// Too few stars matched the reference's; the frame was left out.
    NotMatched,
}

/// What the alignment found out about one frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameAlignment {
    pub frame: PathBuf,
    /// Stars the detector found in the frame.
    pub stars: usize,
    /// Stars of the reference that landed on a star of this frame. `None` where nothing was matched (the reference, a frame
    /// that was only counted).
    pub matched: Option<usize>,
    pub geometry: Option<AlignmentGeometry>,
    pub status: AlignmentStatus,
}

impl FrameAlignment {
    pub fn new(
        frame: impl Into<PathBuf>,
        stars: usize,
        matched: Option<usize>,
        geometry: Option<AlignmentGeometry>,
        status: AlignmentStatus,
    ) -> FrameAlignment {
        FrameAlignment {
            frame: frame.into(),
            stars,
            matched,
            geometry,
            status,
        }
    }
}

/// The frame the others were aligned onto, with what made it the choice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReferenceChoice {
    pub frame: PathBuf,
    pub stars: usize,
    /// Median FWHM of its stars, in pixels.
    pub fwhm: f64,
}

/// How the integration matched one frame to the first before combining: `v' = v * scale + offset`, the mean over the channels.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameNormalization {
    pub frame: PathBuf,
    pub scale: f64,
    pub offset: f64,
}

/// The alignment events of a run (or of one step), collected: one entry per frame in the order each was first heard of, and
/// the reference.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AlignmentResults {
    frames: Vec<FrameAlignment>,
    reference: Option<ReferenceChoice>,
    positions: BTreeMap<PathBuf, usize>,
}

impl AlignmentResults {
    pub fn new() -> AlignmentResults {
        AlignmentResults::default()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty() && self.reference.is_none()
    }

    pub fn frames(&self) -> &[FrameAlignment] {
        &self.frames
    }

    pub fn reference(&self) -> Option<&ReferenceChoice> {
        self.reference.as_ref()
    }

    pub fn get(&self, frame: &Path) -> Option<&FrameAlignment> {
        self.positions
            .get(frame)
            .map(|&position| &self.frames[position])
    }

    /// Takes in what an event says about the alignment; every other event is ignored. A star count never replaces the result
    /// of the matching.
    pub fn record(&mut self, event: &StackingEvent) {
        match event {
            StackingEvent::StarsDetected { frame, stars } => {
                if let Some(&position) = self.positions.get(frame) {
                    if self.frames[position].status == AlignmentStatus::Detected {
                        self.frames[position].stars = *stars;
                    }
                } else {
                    self.insert(FrameAlignment::new(
                        frame.clone(),
                        *stars,
                        None,
                        None,
                        AlignmentStatus::Detected,
                    ));
                }
            }
            StackingEvent::Aligned(alignment) => {
                if let Some(&position) = self.positions.get(&alignment.frame) {
                    self.frames[position] = alignment.clone();
                } else {
                    self.insert(alignment.clone());
                }
            }
            StackingEvent::ReferenceChosen { frame, stars, fwhm } => {
                self.reference = Some(ReferenceChoice {
                    frame: frame.clone(),
                    stars: *stars,
                    fwhm: *fwhm,
                });
            }
            _ => {}
        }
    }

    /// Forgets the frames that left the project.
    pub fn remove(&mut self, urls: &std::collections::BTreeSet<PathBuf>) {
        if !self.frames.iter().any(|frame| urls.contains(&frame.frame)) {
            return;
        }
        self.frames.retain(|frame| !urls.contains(&frame.frame));
        self.positions = self
            .frames
            .iter()
            .enumerate()
            .map(|(position, frame)| (frame.frame.clone(), position))
            .collect();
    }

    fn insert(&mut self, alignment: FrameAlignment) {
        self.positions
            .insert(alignment.frame.clone(), self.frames.len());
        self.frames.push(alignment);
    }
}
