//! Processing modules of Siderea Stack: pure pixel math, no file access (Swift: SidereaModules). Depends on stack-core only.
//!
//! A new module is one file here plus one line in [`builtin_modules`]; `ADDING_A_MODULE.md` has the steps.

mod arcsinh_stretch;
mod background_neutralization;
mod channel_shift;
mod color_calibration;
mod crop;
mod curves;
mod debayer;
mod deconvolution;
mod gradient_removal;
mod green_removal;
mod histogram_stretch;
mod invert;
pub mod l10n;
mod luminance_combine;
mod noise_reduction;
mod recombine_stars;
mod remove_stars;
mod resample;
mod rotate;
mod saturation;
mod spectral_curve_library;
mod star_reduction;
mod unsharp_mask;

pub use arcsinh_stretch::ArcsinhStretchModule;
pub use background_neutralization::BackgroundNeutralizationModule;
pub use channel_shift::{ChannelShiftModule, formatted_offset};
pub use color_calibration::{
    CATALOG_MATCH_RADIUS, ColorCalibrationModule, MINIMUM_USABLE_STARS, SATURATION_LEVEL,
    UsableStar,
};
pub use crop::{CropAspect, CropModule};
pub use curves::CurvesModule;
pub use debayer::DebayerModule;
pub use deconvolution::DeconvolutionModule;
pub use gradient_removal::GradientRemovalModule;
pub use green_removal::GreenRemovalModule;
pub use histogram_stretch::HistogramStretchModule;
pub use invert::InvertModule;
pub use luminance_combine::LuminanceCombineModule;
pub use noise_reduction::NoiseReductionModule;
pub use recombine_stars::RecombineStarsModule;
pub use remove_stars::RemoveStarsModule;
pub use resample::ResampleModule;
pub use rotate::RotateModule;
pub use saturation::SaturationModule;
pub use spectral_curve_library::{SpectralCurveEntry, SpectralCurveKind, SpectralCurveLibrary};
pub use star_reduction::StarReductionModule;
pub use unsharp_mask::UnsharpMaskModule;

use stack_core::{DuplicateModuleId, ModuleRegistry, ProcessingModule};

/// Every module that ships with the app, in the order the registry lists them. A new module becomes available by
/// adding it here (Swift: `BuiltinModules.all`).
pub fn builtin_modules() -> Vec<Box<dyn ProcessingModule>> {
    vec![
        Box::new(InvertModule::new()),
        Box::new(HistogramStretchModule::new()),
        Box::new(ArcsinhStretchModule::new()),
        Box::new(DebayerModule::new()),
        Box::new(CropModule::new()),
        Box::new(RotateModule::new()),
        Box::new(ResampleModule::new()),
        Box::new(ChannelShiftModule::new()),
        Box::new(GradientRemovalModule::new()),
        Box::new(NoiseReductionModule::new()),
        Box::new(UnsharpMaskModule::new()),
        Box::new(StarReductionModule::new()),
        Box::new(RemoveStarsModule::new()),
        Box::new(RecombineStarsModule::new()),
        Box::new(BackgroundNeutralizationModule::new()),
        Box::new(ColorCalibrationModule::new()),
        Box::new(DeconvolutionModule::new()),
        Box::new(GreenRemovalModule::new()),
        Box::new(SaturationModule::new()),
        Box::new(LuminanceCombineModule::new()),
        Box::new(CurvesModule::new()),
    ]
}

/// The registry of [`builtin_modules`]. An error only if two of them share an id, which the registry test rules out.
pub fn builtin_registry() -> Result<ModuleRegistry, DuplicateModuleId> {
    ModuleRegistry::new(builtin_modules())
}
