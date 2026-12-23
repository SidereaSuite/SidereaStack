//! Swift: `ResampleModule`.

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, Interpolation, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule, SimilarityTransform,
};

const METHOD: &str = "method";
const FACTOR: &str = "factor";
const INTERPOLATION: &str = "interpolation";

const BIN2: &str = "bin2";
const BIN3: &str = "bin3";
const SCALE: &str = "scale";

const BILINEAR: &str = "bilinear";
const LANCZOS3: &str = "lanczos3";

/// Changes the pixel size of the image: binning averages whole blocks of pixels (less noise, smaller image), scaling
/// resamples by an arbitrary factor. The resampling itself is `ImageBuffer::resampled`, shared with alignment.
pub struct ResampleModule {
    parameters: Vec<ParameterDescriptor>,
}

impl ResampleModule {
    pub const ID: &'static str = "builtin.resample";

    pub fn new() -> ResampleModule {
        ResampleModule {
            parameters: vec![
                ParameterDescriptor::choice(
                    METHOD,
                    "Method",
                    vec![
                        ParameterOption::new(BIN2, "Bin 2×2"),
                        ParameterOption::new(BIN3, "Bin 3×3"),
                        ParameterOption::new(SCALE, "Scale"),
                    ],
                    BIN2,
                ),
                ParameterDescriptor::number(FACTOR, "Factor (Scale only)", 0.1, 4.0, 0.5)
                    .logarithmic(),
                ParameterDescriptor::choice(
                    INTERPOLATION,
                    "Interpolation (Scale only)",
                    vec![
                        ParameterOption::new(BILINEAR, "Bilinear"),
                        ParameterOption::new(LANCZOS3, "Lanczos"),
                    ],
                    BILINEAR,
                ),
            ],
        }
    }

    /// The mean of each `size` x `size` block, NaN pixels ignored; a block without data gives NaN. Blocks at the right and
    /// bottom edge may be smaller and average over the pixels they have.
    fn binned(image: &ImageBuffer, size: usize) -> ImageBuffer {
        let width = image.width().div_ceil(size);
        let height = image.height().div_ceil(size);
        let source = image.pixels();
        let source_plane = image.pixels_per_channel();
        let mut pixels = Vec::with_capacity(width * height * image.channel_count());
        for channel in 0..image.channel_count() {
            let base = channel * source_plane;
            for y in 0..height {
                let rows = (y * size)..((y + 1) * size).min(image.height());
                for x in 0..width {
                    let columns = (x * size)..((x + 1) * size).min(image.width());
                    let mut sum = 0.0_f32;
                    let mut count = 0.0_f32;
                    for row in rows.clone() {
                        let start = base + row * image.width();
                        for &value in &source[start + columns.start..start + columns.end] {
                            if !value.is_nan() {
                                sum += value;
                                count += 1.0;
                            }
                        }
                    }
                    pixels.push(if count > 0.0 { sum / count } else { f32::NAN });
                }
            }
        }
        let mut result = ImageBuffer::new(width, height, image.channel_count(), pixels)
            .expect("a binned image has at least one pixel")
            .with_metadata(image.metadata.clone());
        match image.metadata.wcs.as_ref().and_then(|wcs| wcs.binned(size)) {
            Some(wcs) => result.metadata.wcs = Some(wcs),
            None => result.metadata.remove_world_coordinates(),
        }
        result
    }

    /// Resamples to `round(size * factor)` per axis, aligning pixel centers: output pixel x reads the source at
    /// `(x + 0.5) / factor - 0.5`.
    fn scaled(
        image: &ImageBuffer,
        factor: f64,
        interpolation: Interpolation,
    ) -> Result<ImageBuffer, ModuleError> {
        // Written so that NaN, 0 and negative factors are refused too.
        if !(factor > 0.0 && factor.is_finite()) {
            return Err(ModuleError::InvalidParameter {
                id: FACTOR.to_string(),
                reason: "The scale factor must be a positive number.".to_string(),
            });
        }
        let size = |length: usize| ((length as f64 * factor).round() as usize).max(1);
        let (width, height) = (size(image.width()), size(image.height()));
        let offset = 0.5 / factor - 0.5;
        let transform = SimilarityTransform {
            scale: 1.0 / factor,
            tx: offset,
            ty: offset,
            ..SimilarityTransform::IDENTITY
        };
        image
            .resampled(transform, interpolation, Some((width, height)), true)
            .map_err(|error| ModuleError::InvalidParameter {
                id: FACTOR.to_string(),
                reason: error.to_string(),
            })
    }
}

impl Default for ResampleModule {
    fn default() -> ResampleModule {
        ResampleModule::new()
    }
}

impl ProcessingModule for ResampleModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Bin and Scale"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Geometry
    }

    fn icon(&self) -> &str {
        "resize"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // Averaging or interpolating a Bayer mosaic would mix its colors.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: METHOD.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; binning or scaling would mix its colors. Debayer it first.",
                ),
            });
        }
        match parameters.choice(METHOD)? {
            BIN2 => Ok(Self::binned(image, 2)),
            BIN3 => Ok(Self::binned(image, 3)),
            SCALE => {
                let interpolation = if parameters.choice(INTERPOLATION)? == LANCZOS3 {
                    Interpolation::Lanczos3
                } else {
                    Interpolation::Bilinear
                };
                Self::scaled(image, parameters.number(FACTOR)?, interpolation)
            }
            other => Err(ModuleError::InvalidParameter {
                id: METHOD.to_string(),
                reason: format!("Unknown resample method: {other}."),
            }),
        }
    }
}
