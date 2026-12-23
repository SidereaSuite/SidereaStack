//! Port of `StepMaskSessionTests` (SIDEREA-165): what a step records about its mask, only a mask that was really blended in;
//! plus the companion image of a step (`CompanionSessionTests`) and a replay through the saved masks.

mod support;

use stack_core::{
    CompanionImage, ImageBuffer, ModuleCategory, ModuleError, PaintedMask, ParameterDescriptor,
    ParameterValues, ProcessingModule, StepMask, StepMaskKind,
};
use stack_session::{AppliedStep, ApplyOutcome, Session};
use support::*;

fn painted_blank() -> StepMask {
    StepMask::new(
        StepMaskKind::Painted,
        2.0,
        0.5,
        Some(PaintedMask::new(8, 4, 0.0).unwrap()),
    )
}

#[test]
fn a_mask_that_was_blended_in_is_recorded() {
    let session = mask_session(8, 4, 1);

    let job = session
        .apply_masked("test.add", add(0.1), painted_blank())
        .unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);

    assert_eq!(
        session.history().last().unwrap().mask.kind(),
        StepMaskKind::Painted
    );
    assert_eq!(
        snapshot(&session).history[0].mask.kind(),
        StepMaskKind::Painted
    );
}

#[test]
fn a_step_whose_result_has_another_size_records_no_mask() {
    let session = mask_session(8, 4, 1);

    let job = session
        .apply_masked("test.narrowing", ParameterValues::new(), painted_blank())
        .unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);

    assert_eq!(
        session.current_image().unwrap().width(),
        4,
        "the module's own result is the step's result"
    );
    assert_eq!(
        session.history().last().unwrap().mask,
        StepMask::none(),
        "the mask was not applied, so the history must not claim it"
    );
}

#[test]
fn a_geometry_step_takes_no_mask_and_records_none() {
    let session = mask_session(8, 4, 1);
    let mut values = ParameterValues::new();
    values.set("left", stack_core::ParameterValue::Number(2.0));

    let job = session
        .apply_masked(
            "test.crop-left",
            values,
            StepMask::of_kind(StepMaskKind::Stars),
        )
        .unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);

    assert_eq!(session.history().last().unwrap().mask, StepMask::none());
}

#[test]
fn the_applied_steps_carry_the_mask_and_a_replay_runs_through_it() {
    let session = mask_session(8, 4, 1);
    let mut layer = vec![0.0_f32; 32];
    layer[0] = 1.0;
    session.restore_painted_mask(Some(PaintedMask::from_values(8, 4, layer).unwrap()));
    let job = session
        .apply_masked(
            "test.add",
            add(0.1),
            StepMask::of_kind(StepMaskKind::Painted),
        )
        .unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);
    let steps = session.applied_steps();
    assert_eq!(steps[0].mask.kind(), StepMaskKind::Painted);
    // The saved step names the kind; the layer is not part of its JSON.
    let json = serde_json::to_string(&steps).unwrap();
    assert!(json.contains("\"mask\":{\"kind\":\"painted\""), "{json}");
    let restored: Vec<AppliedStep> = serde_json::from_str(&json).unwrap();

    let other = mask_session(8, 4, 1);
    let mut layer = vec![0.0_f32; 32];
    layer[0] = 1.0;
    other.restore_painted_mask(Some(PaintedMask::from_values(8, 4, layer).unwrap()));
    assert_eq!(other.replay(&restored), Ok(()));

    let pixels = other.current_image().unwrap().pixels().to_vec();
    assert!((pixels[0] - 0.3).abs() < 1e-6, "brightened where painted");
    assert_eq!(pixels[1], 0.2, "untouched where not");
    assert_eq!(other.history()[0].mask.kind(), StepMaskKind::Painted);
}

#[test]
fn a_step_without_a_mask_leaves_it_out_of_the_saved_json() {
    let session = mask_session(8, 4, 1);
    let job = session.apply("test.add", add(0.1)).unwrap();
    assert_eq!(job.wait(), ApplyOutcome::Applied);

    let json = serde_json::to_string(&session.applied_steps()).unwrap();

    assert!(!json.contains("mask"), "{json}");
}

/// Hands over the pixels it took away as a second image, like Remove Stars.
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

fn splitting_session() -> Session {
    let session = Session::new(registry(vec![Box::new(SplittingModule)]));
    session.start(ImageBuffer::filled(4, 4, 1, 0.5).unwrap());
    session
}

#[test]
fn a_step_hands_over_its_companion_image() {
    let session = splitting_session();

    let job = session.apply("test.split", ParameterValues::new()).unwrap();
    assert!(
        job.companion().is_none(),
        "nothing before the step ended or without one"
    );
    assert_eq!(job.wait(), ApplyOutcome::Applied);

    let companion = job.companion().expect("a companion");
    assert_eq!(companion.title_suffix, "Stars");
    assert!((companion.image.pixels()[0] - 0.1).abs() < 1e-6);
    assert!((session.current_image().unwrap().pixels()[0] - 0.4).abs() < 1e-6);
    assert_eq!(
        session.history().len(),
        1,
        "the session keeps no second image"
    );
}

#[test]
fn a_step_without_a_companion_hands_over_none() {
    let session = mask_session(4, 4, 1);

    let job = session.apply("test.add", add(0.1)).unwrap();
    job.wait();

    assert!(job.companion().is_none());
}

#[test]
fn a_cancelled_step_hands_over_no_companion() {
    let session = splitting_session();
    let job = session.apply("test.split", ParameterValues::new()).unwrap();
    job.cancel();
    session.start(ImageBuffer::filled(4, 4, 1, 0.5).unwrap());
    settle();

    assert_eq!(job.wait(), ApplyOutcome::Cancelled);
    assert!(job.companion().is_none());
}
