//! Swift: `StackVariantStepsTests` (SIDEREA-159): the camera RAW conversion of a variant's own frames, the masters only a variant
//! builds, and the cache keys of the steps. Header-only projects, so the plan decides everything.
//!
//! Where Swift's cache key of a plain step is free of the word "variant", the Rust key is the step's `Debug` text (the Rust cache
//! is a folder of its own, `stack-rust`), which names the field: the tests check what the key is for instead, that the tag of a
//! variant is in it and its name is not.

mod common;
mod results_support;

use std::collections::BTreeSet;
use std::path::PathBuf;

use results_support::{NIGHT_A, NIGHT_B, flat_cl_of_a};
use stack_core::{BayerPattern, FrameType, ImageMetadata};
use stack_stacking::pipeline_plan::Plan;
use stack_stacking::raw_conversion_step::RawConversionStep;
use stack_stacking::stack_variant::{StackVariant, StackVariantRun, Uuid, VariantChoice};
use stack_stacking::step::{StackingStep, StepVariant};
use stack_stacking::{
    CaptureScope, FrameGroup, FrameInfo, FrameProject, SessionFrame, StackingPipeline,
    StackingSession, StackingSettings,
};

const NIGHT_C: &str = "night-2026-04-22";

fn raw_frame(name: &str, frame_type: FrameType, exposure: f64, date_obs: &str) -> SessionFrame {
    SessionFrame::new(
        PathBuf::from(format!("/frames/{name}.cr2")),
        FrameInfo {
            width: 10,
            height: 10,
            channel_count: 1,
            metadata: ImageMetadata {
                bayer_pattern: Some(BayerPattern::Rggb),
                exposure_time: Some(exposure),
                frame_type: Some(frame_type),
                filter: Some("CL".to_string()),
                date_obs: Some(date_obs.to_string()),
                ..ImageMetadata::default()
            },
        },
    )
}

/// Two nights of raw lights with the flats of each night, and flats of a third night that no lights belong to: the project never
/// reads them, a variant that takes them is the only one that does.
fn raw_project() -> FrameProject {
    let mut project = FrameProject::new("Raw");
    for (tag, night, day) in [
        ("a", NIGHT_A, "2026-04-20"),
        ("b", NIGHT_B, "2026-04-21"),
        ("c", NIGHT_C, "2026-04-22"),
    ] {
        if tag != "c" {
            for index in 0..3 {
                project.session.restore(
                    raw_frame(
                        &format!("l{tag}{index}"),
                        FrameType::Light,
                        60.0,
                        &format!("{day}T22:0{index}:00"),
                    ),
                    FrameGroup::Lights,
                );
            }
        }
        let flats: Vec<SessionFrame> = (0..2)
            .map(|index| {
                raw_frame(
                    &format!("f{tag}{index}"),
                    FrameType::Flat,
                    1.0,
                    &format!("{day}T18:0{index}:00"),
                )
            })
            .collect();
        let urls: BTreeSet<PathBuf> = flats.iter().map(|frame| frame.url.clone()).collect();
        for flat in flats {
            project.session.restore(flat, FrameGroup::Flats);
        }
        project.assign(&urls, &CaptureScope::session(night));
    }
    project
}

fn variant_c(name: &str, id: &str) -> StackVariant {
    StackVariant::from_parts(
        Uuid::parse(id).expect("an id"),
        name,
        true,
        [(
            flat_cl_of_a(),
            VariantChoice::Frames {
                session: Some(NIGHT_C.to_string()),
                label: None,
            },
        )],
        None,
    )
}

fn night_c() -> StackVariant {
    variant_c("Night C flats", "1A2B3C4D-0000-4000-8000-0000000000C1")
}

fn settings(variants: &[StackVariant]) -> StackingSettings {
    StackingSettings {
        variants: variants.iter().cloned().map(StackVariantRun::new).collect(),
        ..StackingSettings::default()
    }
}

fn names(frames: &[SessionFrame]) -> Vec<String> {
    frames
        .iter()
        .map(|frame| {
            frame
                .url
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn the_projects_raw_conversion_is_the_same_whatever_variants_are_switched_on() {
    let project = raw_project();
    let session = project.stacked_session();
    let conversion = |variants: &[StackVariant]| -> Vec<PathBuf> {
        Plan::new(&session, &settings(variants))
            .used_frames()
            .into_iter()
            .map(|frame| frame.url)
            .filter(|url| !StackingSession::is_fits(url))
            .collect()
    };

    assert_eq!(conversion(&[]), conversion(&[night_c()]));
    assert!(!conversion(&[]).is_empty());
}

#[test]
fn a_variants_own_raw_frames_are_converted_in_a_step_of_its_own_under_its_tag() {
    let project = raw_project();
    let session = project.stacked_session();
    let first = night_c();
    let second = variant_c("Night C again", "1A2B3C4D-0000-4000-8000-0000000000C2");
    let run = settings(&[first.clone(), second]);
    let plan = Plan::new(&session, &run);
    let passes = StackingPipeline::variant_passes(&plan, &session, &run);

    let conversions = StackingPipeline::variant_raw_conversions(&plan, &passes);

    // Both variants read the flats of night C; the first converts them, the second finds them converted.
    assert_eq!(conversions.len(), 1);
    assert_eq!(conversions[0].step.id(), format!("raw-{}", first.tag()));
    assert_eq!(names(&conversions[0].frames), ["fc0.cr2", "fc1.cr2"]);
    assert_eq!(conversions[0].step.name(), "Read RAW Files · Night C flats");
    // The list of steps names it after the project's conversion, and the disk space plan counts its files.
    let steps = StackingPipeline::steps(&session, &run);
    assert_eq!(steps.first().map(String::as_str), Some("Read RAW Files"));
    assert!(steps.contains(&"Read RAW Files · Night C flats".to_string()));
    let space = StackingPipeline::space_plan(&session, &run);
    assert!(
        space
            .steps
            .iter()
            .any(|step| step.id == format!("raw-{}", first.tag()))
    );
    let plain = StackingPipeline::space_plan(&session, &settings(&[]));
    assert_eq!(
        space.steps.iter().find(|step| step.id == "raw"),
        plain.steps.iter().find(|step| step.id == "raw")
    );
}

#[test]
fn a_master_only_a_variant_builds_is_tagged_while_one_the_project_builds_too() {
    let project = raw_project();
    let session = project.stacked_session();
    let for_c = night_c();
    let for_b = StackVariant::from_parts(
        Uuid::generate(),
        "Night B flats",
        true,
        [(
            flat_cl_of_a(),
            VariantChoice::Frames {
                session: Some(NIGHT_B.to_string()),
                label: None,
            },
        )],
        None,
    );
    let flat_steps = |variant: &StackVariant| -> Vec<String> {
        let run = settings(std::slice::from_ref(variant));
        let plan = Plan::new(&session, &run);
        let variant_plan = Plan::for_variant(
            &session,
            &run,
            &StackVariantRun::new(variant.clone()),
            &plan,
        );
        variant_plan
            .built_flat_indexes()
            .into_iter()
            .map(|index| variant_plan.flat_step(index, None).id())
            .collect()
    };

    // Night C's flats are built for this variant only: they go to a folder of its own, and never to the project's masters.
    assert!(
        flat_steps(&for_c)
            .iter()
            .any(|id| id.ends_with(&for_c.tag()))
    );
    // Night B's flats are the project's own master, shared.
    assert!(
        flat_steps(&for_b)
            .iter()
            .all(|id| !id.ends_with(&for_b.tag()))
    );
}

#[test]
fn the_cache_key_of_a_step_has_the_tag_of_its_variant_and_never_its_name() {
    let variant = |tag: &str, title: &str| StepVariant {
        tag: tag.to_string(),
        title: title.to_string(),
    };
    let plain = RawConversionStep::default();
    let tagged = RawConversionStep {
        variant: Some(variant("v1a2b3c4d", "x")),
    };
    let renamed = RawConversionStep {
        variant: Some(variant("v1a2b3c4d", "another name")),
    };
    let other = RawConversionStep {
        variant: Some(variant("v5e6f7a8b", "x")),
    };

    assert!(tagged.cache_key().contains("v1a2b3c4d"));
    assert!(!plain.cache_key().contains("v1a2b3c4d"));
    // The name only names the step on the screen: renaming a variant keeps its saved steps.
    assert_eq!(tagged.cache_key(), renamed.cache_key());
    assert!(!tagged.cache_key().contains("another name") && !tagged.cache_key().contains('x'));
    assert_ne!(tagged.cache_key(), other.cache_key());
    assert_ne!(tagged.cache_key(), plain.cache_key());
    // Without a variant the key is a function of the step alone.
    assert_eq!(plain.cache_key(), RawConversionStep::default().cache_key());
}
