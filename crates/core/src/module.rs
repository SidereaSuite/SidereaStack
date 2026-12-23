//! Swift: `ProcessingModule.swift` (`ProcessingModule`, `ModuleCategory`, `ModuleError`, `ModuleRegistry`,
//! `ChannelLinking`) and `WorkflowStep`.
//!
//! A module is a pure function from an image and parameter values to an image. It has no UI: the inspector draws its
//! controls from [`ProcessingModule::parameters`]. Adding a module is one file in `stack-modules` plus one line in its
//! registry (`crates/modules/ADDING_A_MODULE.md`).

use std::borrow::Cow;
use std::fmt;

use serde::Serialize;

use crate::ImageBuffer;
use crate::painted_mask::PaintedMask;
use crate::parameters::{ParameterDescriptor, ParameterKind, ParameterValue, ParameterValues};
use crate::statistics::ChannelStatistics;
use crate::step_mask::{MaskedResult, StepMask, apply_reporting_mask};

/// Groups modules in the sidebar; the front end maps each case to a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModuleCategory {
    Calibration,
    Intensity,
    Color,
    Detail,
    Geometry,
}

impl ModuleCategory {
    /// The workflow step a module of this category goes to unless it names another one.
    pub fn workflow_step(self) -> WorkflowStep {
        match self {
            ModuleCategory::Calibration | ModuleCategory::Geometry => WorkflowStep::Linear,
            ModuleCategory::Intensity => WorkflowStep::Stretch,
            ModuleCategory::Color | ModuleCategory::Detail => WorkflowStep::Finish,
        }
    }
}

/// The seven steps from raw frames to a finished file. Linear, Stretch and Finish list processing modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkflowStep {
    Frames,
    Analyze,
    Stack,
    Linear,
    Stretch,
    Finish,
    Export,
}

/// Why a module refused its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleError {
    /// A value that does not make sense, with a sentence for the user (the English text is the key of its translation).
    InvalidParameter { id: String, reason: String },
    /// The values hold no parameter `id`, or one of another kind than the module reads. Values built from the module's
    /// descriptors never do; a file written by another version might.
    WrongParameter { id: String, expected: &'static str },
}

impl fmt::Display for ModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModuleError::InvalidParameter { reason, .. } => write!(f, "{reason}"),
            ModuleError::WrongParameter { id, expected } => {
                write!(f, "Parameter '{id}' is missing or is not {expected}")
            }
        }
    }
}

impl std::error::Error for ModuleError {}

/// One image processing function. Modules are pure: same input and parameters, same output, no file access and no
/// shared state. The metadata of the input stays on the result.
pub trait ProcessingModule: Send + Sync {
    /// Stable identifier `builtin.<kebab-name>`. Never change it once released: histories and edit projects refer to it.
    fn id(&self) -> &str;

    /// The English name, which is also the key of its translation.
    fn name(&self) -> &str;

    fn category(&self) -> ModuleCategory;

    /// The step that lists the module. By default the one its category belongs to.
    fn workflow_step(&self) -> WorkflowStep {
        self.category().workflow_step()
    }

    /// Name of the module's icon in the icon set of the front end.
    fn icon(&self) -> &str;

    fn parameters(&self) -> &[ParameterDescriptor];

    /// Whether the step can run through a mask: its result has the size and channels of its input. The default is every
    /// module but the geometry ones; a module that changes the channel count (Debayer) says no.
    fn supports_mask(&self) -> bool {
        self.category() != ModuleCategory::Geometry
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError>;

    /// `apply` together with a short note for the history on how the module decided to run, or `None` (Color Calibration
    /// in its Automatic mode says whether the catalog or the stars gave the factors). The image must be what `apply`
    /// returns for the same input. The default is `apply` and no note.
    fn apply_noting(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<(ImageBuffer, Option<String>), ModuleError> {
        Ok((self.apply(image, parameters)?, None))
    }

    /// [`ProcessingModule::apply_noting`] through `mask` (Swift: `apply(to:parameters:mask:scale:)`): the step changes the
    /// image only where the mask lets it. `scale` is the width ratio when `image` is a shrunk preview copy, so pixel lengths
    /// of the mask follow it. Without a mask, for a module that takes none and for a result of another size or channel
    /// count the plain result is returned.
    fn apply_with_mask(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
        mask: &StepMask,
        scale: f64,
    ) -> Result<ImageBuffer, ModuleError> {
        Ok(self
            .apply_reporting_mask(image, parameters, mask, scale)?
            .image)
    }

    /// [`ProcessingModule::apply_with_mask`] together with the mask that really shaped the result and the note of
    /// `apply_noting`. A history entry or an edit project records this mask, so it never claims one that did not run.
    fn apply_reporting_mask(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
        mask: &StepMask,
        scale: f64,
    ) -> Result<MaskedResult, ModuleError> {
        apply_reporting_mask(self, image, parameters, mask, scale)
    }

    /// The second image the step made from `input` besides `result` (`apply` through the step's mask, if any), or `None`.
    /// Most modules have none, which is the default. Pure, like `apply`; the session calls it once after a step is applied,
    /// never for the live preview.
    fn companion(
        &self,
        _input: &ImageBuffer,
        _result: &ImageBuffer,
        _parameters: &ParameterValues,
    ) -> Option<CompanionImage> {
        None
    }

    /// The painted mask of `image` after this step ran on it with `parameters`: a step that changes the geometry of the
    /// image (crop, rotate, scale) moves the mask the same way, so it keeps covering the same part of the picture. The
    /// default is the mask unchanged for every module but the geometry ones; for those it is the mask run through `apply`
    /// as a one-channel image, which is right for any module that only moves or resamples pixels. A module whose geometry
    /// depends on the picture's content (the automatic crop) overrides it.
    fn carrying(
        &self,
        mask: &PaintedMask,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<PaintedMask, ModuleError> {
        if self.category() != ModuleCategory::Geometry {
            return Ok(mask.clone());
        }
        // A layer that does not fit the image is fitted first, so the step sees the geometry it was built for.
        let fitted = mask
            .resampled(image.width(), image.height())
            .map_err(|error| ModuleError::InvalidParameter {
                id: "mask".to_string(),
                reason: error.to_string(),
            })?;
        let moved = self.apply(&fitted.as_image(), parameters)?;
        Ok(PaintedMask::from_image(&moved))
    }

    /// True for a module whose result depends on the size of the pixels in the image (Deconvolution: the width of the PSF
    /// in pixels), so the live preview of a shrunk copy would show something else than Apply does: the preview then runs
    /// on a full-resolution crop of the visible area instead.
    fn previews_full_resolution_region(&self) -> bool {
        false
    }

    /// True for a module whose result for a part of the picture equals that part of the result for the whole picture once
    /// [`ProcessingModule::parameters_for_region_preview`] settled what depends on the whole image (Background
    /// Neutralization: the background levels).
    fn previews_zoomed_region(&self) -> bool {
        false
    }

    /// True for a module whose settings are judged channel by channel (Channel Shift): its panel shows a small crop of
    /// every color channel, before and after the module.
    fn shows_channel_tiles(&self) -> bool {
        false
    }

    /// The parameters a preview of a part of `image` runs with. A module that measures something on the whole picture
    /// settles it here, so the crop gives what the whole image would. The default is `parameters` unchanged.
    fn parameters_for_region_preview(
        &self,
        _image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ParameterValues, ModuleError> {
        Ok(parameters.clone())
    }

    /// A hint for the panel below the parameters, judged on the channel statistics of the open image (Deconvolution: the image
    /// already looks stretched). The default is no hint; a hint never blocks.
    fn hint(&self, _statistics: &[ChannelStatistics]) -> Option<String> {
        None
    }

    /// The module as a [`TransferCurveProviding`], for the stretch modules that the Stretch window can draw.
    fn transfer_curve(&self) -> Option<&dyn TransferCurveProviding> {
        None
    }

    /// Whether the module has a floating window of its own: Stretch draws a transfer curve and Curves edits a curve
    /// parameter, so both keep their controls there. The front end decides by this, not by module ids.
    fn has_own_window(&self) -> bool {
        self.transfer_curve().is_some()
            || self
                .parameters()
                .iter()
                .any(|parameter| matches!(parameter.kind, ParameterKind::Curve { .. }))
    }
}

/// A second image a step produces besides its result (Remove Stars leaves the starless image in the step and hands over the
/// stars). The front end opens it as an image of its own.
#[derive(Debug, Clone)]
pub struct CompanionImage {
    pub image: ImageBuffer,
    /// The English word for the companion's name; the front end names it "<name of the image> - <title_suffix>".
    pub title_suffix: String,
}

/// A module whose result for one value is a function of that value alone (per channel), so the Stretch window can draw it.
/// Only the stretch modules adopt it.
pub trait TransferCurveProviding: ProcessingModule {
    /// The output (0...1) for the input level `x` (0...1) of `channel` in an image with `channel_count` channels, with
    /// `parameters` applied.
    fn transfer(
        &self,
        x: f32,
        channel: usize,
        channel_count: usize,
        parameters: &ParameterValues,
    ) -> Result<f32, ModuleError>;
}

/// The shared "Channels" choice of the modules that can work on the red, green and blue channel separately.
pub struct ChannelLinking;

impl ChannelLinking {
    pub const PARAMETER_ID: &'static str = "channels";
    /// One set of values for all channels (the default).
    pub const LINKED: &'static str = "linked";
    /// Own values per channel (`ParameterChannel`); ignored for a mono image.
    pub const SEPARATE: &'static str = "separate";

    /// Whether `values` ask for the per-channel parameters of an image with `channel_count` channels. Only a three-channel
    /// image has red, green and blue to separate; a mono image always uses the linked set, and a value set that does not
    /// carry the choice at all (a step saved before it existed) reads as linked.
    pub fn uses_separate_values(values: &ParameterValues, channel_count: usize) -> bool {
        channel_count == 3
            && matches!(
                values.get(Self::PARAMETER_ID),
                Some(ParameterValue::Choice(option)) if option == Self::SEPARATE
            )
    }
}

/// A module list with two modules of the same id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateModuleId(pub String);

impl fmt::Display for DuplicateModuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Module ids must be unique, \"{}\" is there twice",
            self.0
        )
    }
}

impl std::error::Error for DuplicateModuleId {}

/// The set of modules available in the app.
pub struct ModuleRegistry {
    modules: Vec<Box<dyn ProcessingModule>>,
}

impl ModuleRegistry {
    pub fn new(
        modules: Vec<Box<dyn ProcessingModule>>,
    ) -> Result<ModuleRegistry, DuplicateModuleId> {
        for (index, module) in modules.iter().enumerate() {
            if modules[..index]
                .iter()
                .any(|earlier| earlier.id() == module.id())
            {
                return Err(DuplicateModuleId(module.id().to_string()));
            }
        }
        Ok(ModuleRegistry { modules })
    }

    /// In registration order.
    pub fn modules(&self) -> &[Box<dyn ProcessingModule>] {
        &self.modules
    }

    pub fn module(&self, id: &str) -> Option<&dyn ProcessingModule> {
        self.modules
            .iter()
            .find(|module| module.id() == id)
            .map(|module| module.as_ref())
    }

    pub fn modules_in(
        &self,
        category: ModuleCategory,
    ) -> impl Iterator<Item = &dyn ProcessingModule> {
        self.modules
            .iter()
            .map(|module| module.as_ref())
            .filter(move |module| module.category() == category)
    }

    /// What the front end needs to list and draw every module.
    pub fn infos(&self) -> Vec<ModuleInfo<'_>> {
        self.modules
            .iter()
            .map(|module| ModuleInfo::of(module.as_ref()))
            .collect()
    }

    /// [`ModuleRegistry::infos`] with the names, labels and option labels (the English texts, which are the keys of their
    /// translations) run through `translate`: what the window shows. History and files keep the English names.
    pub fn infos_translated(&self, translate: &dyn Fn(&str) -> String) -> Vec<ModuleInfo<'_>> {
        self.modules
            .iter()
            .map(|module| ModuleInfo::of(module.as_ref()).translated(translate))
            .collect()
    }
}

/// A module as the front end sees it: everything but `apply`, serializable to JSON.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo<'a> {
    pub id: &'a str,
    pub name: Cow<'a, str>,
    pub category: ModuleCategory,
    pub workflow_step: WorkflowStep,
    pub icon: &'a str,
    pub supports_mask: bool,
    pub has_own_window: bool,
    pub previews_full_resolution_region: bool,
    pub previews_zoomed_region: bool,
    pub shows_channel_tiles: bool,
    pub parameters: Cow<'a, [ParameterDescriptor]>,
}

impl<'a> ModuleInfo<'a> {
    pub fn of(module: &'a dyn ProcessingModule) -> ModuleInfo<'a> {
        ModuleInfo {
            id: module.id(),
            name: Cow::Borrowed(module.name()),
            category: module.category(),
            workflow_step: module.workflow_step(),
            icon: module.icon(),
            supports_mask: module.supports_mask(),
            has_own_window: module.has_own_window(),
            previews_full_resolution_region: module.previews_full_resolution_region(),
            previews_zoomed_region: module.previews_zoomed_region(),
            shows_channel_tiles: module.shows_channel_tiles(),
            parameters: Cow::Borrowed(module.parameters()),
        }
    }

    /// The same module with its name and the labels of its parameters and options translated.
    pub fn translated(self, translate: &dyn Fn(&str) -> String) -> ModuleInfo<'a> {
        ModuleInfo {
            name: Cow::Owned(translate(&self.name)),
            parameters: Cow::Owned(
                self.parameters
                    .iter()
                    .map(|parameter| parameter.translated(translate))
                    .collect(),
            ),
            ..self
        }
    }
}
