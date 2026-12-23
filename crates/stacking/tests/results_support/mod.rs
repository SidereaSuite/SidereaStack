//! Helpers of the results, summary and variant tests (SIDEREA-247; Swift: the private helpers of `ProjectResultsTests`,
//! `StackSummaryTests` and `StackVariantTests`). Frames never touch the disk: the projects hold headers only.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_stacking::stack_variant::{StackVariant, Uuid, VariantChoice, VariantSlot};
use stack_stacking::{CaptureScope, FrameGroup, FrameInfo, FrameProject, MasterKind, SessionFrame};

pub const NIGHT_A: &str = "night-2026-04-20";
pub const NIGHT_B: &str = "night-2026-04-21";

/// A 3 x 2 RGB stack with an exposure time and an `NCOMBINE` card, as `ProjectResultsTests.image` has it.
pub fn image(value: f32) -> ImageBuffer {
    let mut metadata = ImageMetadata {
        exposure_time: Some(120.0),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("NCOMBINE".to_string(), "25".to_string());
    ImageBuffer::filled(3, 2, 3, value)
        .expect("a valid image")
        .with_metadata(metadata)
}

pub fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

/// A 10 x 10 mono frame with the header fields the session logic reads (`frame(_:_:filter:exposure:at:)` in `StackVariantTests`).
pub fn frame(
    name: &str,
    frame_type: FrameType,
    filter: Option<&str>,
    exposure: Option<f64>,
    date_obs: Option<&str>,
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
                filter: filter.map(str::to_string),
                date_obs: date_obs.map(str::to_string),
                ..ImageMetadata::default()
            },
        },
    )
}

/// Two nights of lights in the filters `filters`; for each night a flat per filter, a dark and a bias frame pair, each assigned to its
/// own night. So the lights of night A take the calibration of A, those of B the calibration of B, and the other night's sets exist
/// for a variant to take (Swift: `twoNights(filters:)`).
pub fn two_nights(filters: &[&str]) -> FrameProject {
    let mut project = FrameProject::new("Variants");
    let mut add = |frames: Vec<SessionFrame>, group: FrameGroup, night: Option<&str>| {
        let urls: BTreeSet<PathBuf> = frames.iter().map(|frame| frame.url.clone()).collect();
        for frame in frames {
            project.session.restore(frame, group);
        }
        if let Some(night) = night {
            project.assign(&urls, &CaptureScope::session(night));
        }
    };
    for (tag, night, day) in [("a", NIGHT_A, "2026-04-20"), ("b", NIGHT_B, "2026-04-21")] {
        for filter in filters {
            add(
                (0..3)
                    .map(|index| {
                        frame(
                            &format!("l{tag}{filter}{index}"),
                            FrameType::Light,
                            Some(filter),
                            Some(60.0),
                            Some(&format!("{day}T22:0{index}:00")),
                        )
                    })
                    .collect(),
                FrameGroup::Lights,
                None,
            );
            add(
                (0..2)
                    .map(|index| {
                        frame(
                            &format!("f{tag}{filter}{index}"),
                            FrameType::Flat,
                            Some(filter),
                            Some(1.0),
                            Some(&format!("{day}T18:0{index}:00")),
                        )
                    })
                    .collect(),
                FrameGroup::Flats,
                Some(night),
            );
        }
        add(
            (0..2)
                .map(|index| {
                    frame(
                        &format!("d{tag}{index}"),
                        FrameType::Dark,
                        None,
                        Some(60.0),
                        Some(&format!("{day}T10:0{index}:00")),
                    )
                })
                .collect(),
            FrameGroup::Darks,
            Some(night),
        );
        add(
            (0..2)
                .map(|index| {
                    frame(
                        &format!("b{tag}{index}"),
                        FrameType::Bias,
                        None,
                        Some(0.0),
                        Some(&format!("{day}T10:3{index}:00")),
                    )
                })
                .collect(),
            FrameGroup::Bias,
            Some(night),
        );
    }
    project
}

pub fn variant_id() -> Uuid {
    Uuid::parse("1A2B3C4D-0000-4000-8000-000000000001").unwrap()
}

/// A variant switched on with the fixed id of `StackVariantTests.variant(_:_:)`.
pub fn variant(
    name: &str,
    choices: impl IntoIterator<Item = (VariantSlot, VariantChoice)>,
) -> StackVariant {
    StackVariant::from_parts(variant_id(), name, true, choices, None)
}

pub fn flat_cl_of_a() -> VariantSlot {
    VariantSlot::new(MasterKind::Flat, Some("CL"), Some(NIGHT_A))
}

pub fn dark_of_a() -> VariantSlot {
    VariantSlot::new(MasterKind::Dark, Some("60"), Some(NIGHT_A))
}

pub fn bias_of_a() -> VariantSlot {
    VariantSlot::new(MasterKind::Bias, None, Some(NIGHT_A))
}
