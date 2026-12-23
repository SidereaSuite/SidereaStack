//! Pixel format, metadata and statistics of Siderea Stack (Swift: SidereaCore). Depends on no other crate.

mod analysis;
mod aperture_photometry;
mod catalog_color_fit;
mod catalog_star_color;
mod channel_response;
mod channel_shift;
pub mod core_texts;
mod cropping;
mod debayer;
mod deconvolution;
mod display;
mod distance_transform;
mod error;
mod gaussian_blur;
mod gaussian_psf;
mod histogram;
mod image_blending;
mod image_buffer;
pub mod l10n;
mod mask_overlay;
mod metadata;
mod midtones;
mod module;
mod paint_brush;
mod paint_history;
mod painted_mask;
pub mod parallel;
mod parameters;
mod psf_estimation;
mod readout;
mod resampling;
mod richardson_lucy;
mod sky;
mod spectral_curve;
mod star_color_model;
mod star_detection;
mod star_mask;
mod star_removal;
mod starlet;
mod statistics;
mod step_mask;
mod stretch;
mod stretch_measurements;
pub mod threads;
mod tone_curve;
pub mod wcs;

pub use analysis::ImageAnalysis;
pub use aperture_photometry::{ApertureMeasurement, MINIMUM_BACKGROUND_PIXELS};
pub use catalog_color_fit::{
    CatalogFitError, CatalogFitResult, CatalogFitStar, MINIMUM_STARS, fit_catalog_colors,
};
pub use catalog_star_color::{
    CatalogStarColor, CatalogStarColorProvider, CatalogStarColorRegistry,
};
pub use channel_response::{ChannelResponse, FilterDoesNotOverlap};
pub use channel_shift::{ChannelOffset, ChannelShift, MAX_MATCH_DISTANCE, MINIMUM_MATCHES};
pub use deconvolution::{Deconvolution, DeconvolutionError, DeconvolutionSettings};
pub use display::DisplayComponents;
pub use distance_transform::DistanceTransform;
pub use error::ImageError;
pub use gaussian_blur::GaussianBlur;
pub use gaussian_psf::{EllipticalKernel, GaussianPsf};
pub use histogram::Histogram;
pub use image_buffer::ImageBuffer;
pub use mask_overlay::{MaskOverlay, MaskTint};
pub use metadata::{
    BayerPattern, FrameType, ImageMetadata, ImageMetadataField, PixelBinning, RightAngleTransform,
};
pub use midtones::midtones_transfer;
pub use module::{
    ChannelLinking, CompanionImage, DuplicateModuleId, ModuleCategory, ModuleError, ModuleInfo,
    ModuleRegistry, ProcessingModule, TransferCurveProviding, WorkflowStep,
};
pub use paint_brush::{PaintBrush, PaintMode, PaintStroke};
pub use paint_history::{PaintEdit, PaintEditKind, PaintHistory};
pub use painted_mask::{MaskRegion, PaintedMask};
pub use parameters::{
    CurveChannelSwitch, HistogramMarker, ImageReference, ParameterChannel, ParameterCondition,
    ParameterDescriptor, ParameterKind, ParameterOption, ParameterScale, ParameterUnit,
    ParameterValue, ParameterValues,
};
pub use psf_estimation::{PsfEstimate, PsfEstimator};
pub use readout::{PixelReadout, ReadoutChannel};
pub use resampling::{Interpolation, SimilarityTransform, WarpGrid};
pub use richardson_lucy::{NoiseEstimate, RichardsonLucy};
pub use sky::SkyCoordinate;
pub use spectral_curve::{ImportedSpectralCurve, SpectralCurve, SpectralCurveError};
pub use star_color_model::{StarColorModel, StarColorRatios};
pub use star_detection::{BackgroundGrid, GridRow, Star, StarDetector};
pub use star_mask::StarMask;
pub use star_removal::StarRemoval;
pub use starlet::StarletTransform;
pub use statistics::{ChannelStatistics, median};
pub use step_mask::{MaskedResult, StepMask, StepMaskKind};
pub use stretch::{DisplayStretch, StretchChannel};
pub use stretch_measurements::{ChannelExtremes, ClippingCount};
pub use tone_curve::{
    CurveChannel, CurvePoint, CurveStrength, ToneCurve, ToneCurveProblem, ToneCurveSet,
};
