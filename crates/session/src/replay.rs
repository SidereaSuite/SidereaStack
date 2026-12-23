//! Swift: `Replay.swift` (`ReplayFailure`, `restoredStep`, `restoredValues`) and `AppliedStep` of `EditProject.swift`.
//!
//! The replay itself is [`crate::Session::replay`]. The images that an image parameter points at are found by the caller
//! ([`ImageLookup`]): the workspace of several images knows the open ones. A step another program made (GraXpert, [`EXTERNAL_STEP_PREFIX`]) stops the replay with its own message.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use stack_core::{
    ImageBuffer, ModuleRegistry, ParameterKind, ParameterValue, ParameterValues, ProcessingModule,
    StepMask,
};

use uuid::Uuid;

use crate::apply_blocker::ApplyBlocker;
use crate::l10n::trf;

/// What a replay finds for the image a step points at (an image parameter): the app looks it up among its open images.
#[derive(Debug, Clone)]
pub enum ImageLookup {
    Found(Arc<ImageBuffer>),
    /// More than one open image fits the reference.
    Ambiguous,
    Missing,
}

/// The module ids of steps another program made start with this (Swift: `ExternalStep.idPrefix`); they have no module and no values.
pub const EXTERNAL_STEP_PREFIX: &str = "external.";

/// One step of an edit project: the module and the values it ran with. The stored form is the JSON the UI gets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedStep {
    pub module_id: String,
    pub module_name: String,
    pub parameters: ParameterValues,
    /// The mask the step ran through; none for a step without one and for every project written before masks existed. A
    /// painted kind is replayed with the layer of the open image: the layer a step ran through is not part of this JSON.
    #[serde(default, skip_serializing_if = "step_mask_is_none")]
    pub mask: StepMask,
    /// The paste the step belongs to (SIDEREA-223): the steps of one paste share an id, and undo, redo and jumping in the history
    /// treat them as one. `None` for an ordinary step and for every project written before pastes existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Uuid>,
}

fn step_mask_is_none(mask: &StepMask) -> bool {
    !mask.is_active()
}

/// Why [`crate::Session::replay`] stopped before the last step. The steps before it are applied and stay in the history.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplayFailure {
    /// No module with this id exists in this version of the app. `position` is 1-based.
    UnknownModule {
        position: usize,
        id: String,
        name: String,
    },
    /// The module refused its saved values or failed.
    StepFailed {
        position: usize,
        name: String,
        reason: String,
    },
    /// The replay was cancelled (or the image was replaced) while this step was running.
    Cancelled { position: usize, name: String },
    /// The step was made by another program (GraXpert), which this app cannot run again.
    ExternalStep { position: usize, name: String },
    /// No replay was started: there is no image, or another operation is running.
    Blocked(ApplyBlocker),
}

impl fmt::Display for ReplayFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReplayFailure::UnknownModule { position, id, name } => f.write_str(&trf(
                "Step %lld (%@) was not restored: this version of Siderea Stack has no module “%@”. The steps before it were applied.",
                &[position, name, id],
            )),
            ReplayFailure::StepFailed {
                position,
                name,
                reason,
            } => f.write_str(&trf(
                "Step %lld (%@) failed: %@ The steps before it were applied.",
                &[position, name, reason],
            )),
            ReplayFailure::Cancelled { position, name } => f.write_str(&trf(
                "Step %lld (%@) was not applied because the replay was cancelled. The steps before it were applied.",
                &[position, name],
            )),
            ReplayFailure::ExternalStep { position, name } => f.write_str(&trf(
                "Step %lld (%@) was made in another program and cannot be repeated. The steps before it were applied.",
                &[position, name],
            )),
            ReplayFailure::Blocked(blocker) => write!(f, "{blocker}"),
        }
    }
}

impl std::error::Error for ReplayFailure {}

/// The module of a saved step and the values to apply it with, or why the replay stops at this step (`position` is 1-based).
pub(crate) fn restored_step<'a>(
    step: &AppliedStep,
    position: usize,
    registry: &'a ModuleRegistry,
) -> Result<(&'a dyn ProcessingModule, ParameterValues), ReplayFailure> {
    if step.module_id.starts_with(EXTERNAL_STEP_PREFIX) {
        return Err(ReplayFailure::ExternalStep {
            position,
            name: step.module_name.clone(),
        });
    }
    let module = registry
        .module(&step.module_id)
        .ok_or_else(|| ReplayFailure::UnknownModule {
            position,
            id: step.module_id.clone(),
            name: step.module_name.clone(),
        })?;
    let values = restored_values(step, module).map_err(|reason| ReplayFailure::StepFailed {
        position,
        name: step.module_name.clone(),
        reason,
    })?;
    Ok((module, values))
}

/// The values to apply `step` with, built from the module's own descriptors so that a module never meets a missing or
/// mistyped value. A saved value for a parameter the module no longer has is dropped, a parameter missing from the project
/// (added after it was saved) takes its default, and a saved value of the wrong kind or a choice that is not one of the
/// options fails the step. A number outside the range is passed on as saved: the module decides what that means.
pub(crate) fn restored_values(
    step: &AppliedStep,
    module: &dyn ProcessingModule,
) -> Result<ParameterValues, String> {
    let mut values = ParameterValues::from_defaults(module.parameters());
    for descriptor in module.parameters() {
        let Some(saved) = step.parameters.get(&descriptor.id) else {
            continue;
        };
        match (&descriptor.kind, saved) {
            (ParameterKind::Number { .. }, ParameterValue::Number(_))
            | (ParameterKind::Toggle, ParameterValue::Toggle(_))
            | (ParameterKind::Image, ParameterValue::Image(_))
            | (ParameterKind::Curve { .. }, ParameterValue::Curve(_))
            | (ParameterKind::SpectralCurve, ParameterValue::SpectralCurve(_)) => {}
            (ParameterKind::Choice { options }, ParameterValue::Choice(id)) => {
                if !options.iter().any(|option| &option.id == id) {
                    return Err(trf(
                        "The saved value “%@” is not one of the options of “%@”.",
                        &[id, &descriptor.label],
                    ));
                }
            }
            _ => {
                return Err(trf(
                    "The saved value of “%@” does not fit this parameter.",
                    &[&descriptor.label],
                ));
            }
        }
        values.set(descriptor.id.clone(), saved.clone());
    }
    Ok(values)
}
