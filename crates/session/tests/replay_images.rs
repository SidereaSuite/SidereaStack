//! What a replay and a live preview do with the second images of a step (SIDEREA-266): the companion images of replayed steps
//! (Paste Steps opens the stars of a pasted Remove Stars), the images an image parameter points at, and the preview that shrinks
//! them like the open image.

mod support;

use std::sync::Arc;
use std::time::Duration;

use stack_core::{
    CompanionImage, ImageBuffer, ImageReference, ModuleCategory, ModuleError, ParameterDescriptor,
    ParameterValue, ParameterValues, ProcessingModule, StepMask,
};
use stack_session::{
    AppliedStep, ImageLookup, PreviewRequest, PreviewStatus, ReplayFailure, Session,
};
use support::*;

/// Takes 0.1 away and hands the pixels over as a second image, like Remove Stars.
struct SplittingModule;

impl ProcessingModule for SplittingModule {
    fn id(&self) -> &str {
        "test.split"
    }
    fn name(&self) -> &str {
        "Split"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &[]
    }
    fn apply(&self, image: &ImageBuffer, _: &ParameterValues) -> Result<ImageBuffer, ModuleError> {
        let mut result = image.clone();
        result
            .pixels_mut()
            .iter_mut()
            .for_each(|value| *value -= 0.1);
        Ok(result)
    }
    fn companion(
        &self,
        input: &ImageBuffer,
        result: &ImageBuffer,
        _: &ParameterValues,
    ) -> Option<CompanionImage> {
        let mut stars = input.clone();
        for (star, rest) in stars.pixels_mut().iter_mut().zip(result.pixels()) {
            *star -= rest;
        }
        Some(CompanionImage {
            image: stars,
            title_suffix: "Stars".to_string(),
        })
    }
}

/// Adds the other image to this one; it refuses an image of another size and none at all, like Recombine Stars.
struct PairModule {
    parameters: Vec<ParameterDescriptor>,
}

impl PairModule {
    fn new() -> PairModule {
        PairModule {
            parameters: vec![ParameterDescriptor::image("image", "Other image")],
        }
    }
}

impl ProcessingModule for PairModule {
    fn id(&self) -> &str {
        "test.pair"
    }
    fn name(&self) -> &str {
        "Pair"
    }
    fn category(&self) -> ModuleCategory {
        ModuleCategory::Color
    }
    fn icon(&self) -> &str {
        "sliders"
    }
    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }
    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        let Some(other) = parameters.resolved_image("image") else {
            return Err(ModuleError::InvalidParameter {
                id: "image".to_string(),
                reason: "No other image.".to_string(),
            });
        };
        if other.width() != image.width() || other.height() != image.height() {
            return Err(ModuleError::InvalidParameter {
                id: "image".to_string(),
                reason: format!(
                    "The other image is {} x {}, this one {} x {}.",
                    other.width(),
                    other.height(),
                    image.width(),
                    image.height()
                ),
            });
        }
        let mut result = image.clone();
        for (value, added) in result.pixels_mut().iter_mut().zip(other.pixels()) {
            *value += added;
        }
        Ok(result)
    }
}

fn modules() -> Vec<Box<dyn ProcessingModule>> {
    vec![
        Box::new(SplittingModule),
        Box::new(PairModule::new()),
        Box::new(AddModule::new()),
    ]
}

fn session_of(width: usize, height: usize, value: f32) -> Session {
    let session = session_with(modules(), Duration::ZERO);
    session.start(image(width, height, value));
    session
}

fn step(module_id: &str, parameters: ParameterValues) -> AppliedStep {
    AppliedStep {
        module_id: module_id.to_string(),
        module_name: module_id.to_string(),
        parameters,
        mask: StepMask::none(),
        group: None,
    }
}

fn pointing_at(title: &str) -> ParameterValues {
    let mut values = ParameterValues::new();
    values.set(
        "image",
        ParameterValue::Image(Some(ImageReference {
            title: title.to_string(),
            path: None,
        })),
    );
    values
}

#[test]
fn a_replay_hands_over_the_companions_of_its_steps_in_order() {
    let session = session_of(4, 4, 0.5);
    let steps = [
        step("test.split", ParameterValues::new()),
        step("test.add", add(0.2)),
        step("test.split", ParameterValues::new()),
    ];

    let companions = session
        .replay_with(&steps, &|_| ImageLookup::Missing)
        .unwrap();

    assert_eq!(companions.len(), 2);
    assert!((companions[0].image.pixels()[0] - 0.1).abs() < 1e-6);
    assert_eq!(companions[0].title_suffix, "Stars");
    assert_eq!(
        session.history().len(),
        3,
        "the session keeps no second image"
    );
}

#[test]
fn a_replay_without_a_lookup_still_applies_steps_and_drops_the_companions() {
    let session = session_of(4, 4, 0.5);

    assert_eq!(
        session.replay(&[step("test.split", ParameterValues::new())]),
        Ok(())
    );
    assert_eq!(session.history().len(), 1);
}

#[test]
fn a_failing_replay_hands_over_no_companions() {
    let session = session_of(4, 4, 0.5);
    let steps = [
        step("test.split", ParameterValues::new()),
        step("test.pair", pointing_at("Gone")),
    ];

    let failure = session
        .replay_with(&steps, &|_| ImageLookup::Missing)
        .unwrap_err();

    assert!(matches!(
        failure,
        ReplayFailure::StepFailed { position: 2, .. }
    ));
    assert_eq!(
        session.history().len(),
        1,
        "the steps before it stay applied"
    );
}

#[test]
fn a_replay_gives_a_step_the_pixels_of_the_image_it_points_at() {
    let session = session_of(4, 4, 0.5);
    let other = Arc::new(image(4, 4, 0.25));
    let steps = [step("test.pair", pointing_at("Stars"))];

    let looked_up = |reference: &ImageReference| {
        assert_eq!(reference.title, "Stars");
        ImageLookup::Found(Arc::clone(&other))
    };
    session.replay_with(&steps, &looked_up).unwrap();

    assert!((brightness(&session.current_image().unwrap()) - 0.75).abs() < 1e-6);
    // The history keeps the reference, never the pixels.
    let stored = session.history()[0].parameters.clone();
    assert!(stored.resolved_image("image").is_none());
    assert!(matches!(
        stored.get("image"),
        Some(ParameterValue::Image(Some(_)))
    ));
}

#[test]
fn an_image_that_is_not_open_ends_the_replay_with_its_name() {
    let session = session_of(4, 4, 0.5);

    let failure = session
        .replay_with(&[step("test.pair", pointing_at("Stack CL"))], &|_| {
            ImageLookup::Missing
        })
        .unwrap_err();

    let message = failure.to_string();
    assert!(
        message.contains("Stack CL") && message.contains("is not open"),
        "{message}"
    );
    assert_eq!(session.history().len(), 0);
}

#[test]
fn an_ambiguous_image_is_named_and_never_guessed() {
    let session = session_of(4, 4, 0.5);

    let failure = session
        .replay_with(&[step("test.pair", pointing_at("Stack CL"))], &|_| {
            ImageLookup::Ambiguous
        })
        .unwrap_err();

    let message = failure.to_string();
    assert!(
        message.contains("Stack CL") && message.contains("ambiguous"),
        "{message}"
    );
}

#[test]
fn the_live_preview_shrinks_the_other_image_like_the_open_one() {
    // 256 x 256 shrunk to 64: the module sees two images of 64 x 64.
    let session = session_of(256, 256, 0.5);
    let values = pointing_at("Stars")
        .resolving_shared_images([("image".to_string(), Arc::new(image(256, 256, 0.25)))].into());

    session
        .start_live_preview(PreviewRequest::new("test.pair", values, 64))
        .unwrap();
    wait_until(|| {
        let preview = snapshot(&session).preview;
        preview.has_picture || preview.status == PreviewStatus::Failed
    });

    let preview = snapshot(&session).preview;
    assert_eq!(preview.status, PreviewStatus::Ready, "{:?}", preview.error);
    let after = session.preview_after_image().unwrap();
    assert_eq!(after.width(), 64);
    assert!((brightness(&after) - 0.75).abs() < 1e-6);
}

#[test]
fn the_live_preview_leaves_an_image_of_another_size_alone_so_the_module_refuses_it() {
    let session = session_of(256, 256, 0.5);
    let values = pointing_at("Small")
        .resolving_shared_images([("image".to_string(), Arc::new(image(128, 128, 0.25)))].into());

    session
        .start_live_preview(PreviewRequest::new("test.pair", values, 64))
        .unwrap();
    wait_until(|| snapshot(&session).preview.status == PreviewStatus::Failed);

    let error = snapshot(&session).preview.error.unwrap();
    assert!(
        error.contains("The other image is 128 x 128, this one 64 x 64"),
        "{error}"
    );
}
