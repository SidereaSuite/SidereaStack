//! Swift: the overlay parts of `ExportSettings` (`supportsOverlay`, `outputDimensions(overlay:)`), `ExportSizeEstimator.estimate(overlay:)`
//! and `ExportWriter.write(overlay:context:)`. They sit here, next to the overlay, as additions to the types of the parent module.

use std::path::Path;

use stack_core::{ImageBuffer, ImageMetadata};

use super::compositor::apply;
use super::logo::RasterLogoDecoder;
use super::model::Overlay;
use super::placeholder::{OverlayContext, OverlayLanguage};
use super::rasterizer::BundledFontRasterizer;
use crate::error::ImageFileError;
use crate::export::estimate::{ExportSizeEstimate, estimate_for_output};
use crate::export::settings::{ExportFormat, ExportSettings};
use crate::export::writer::ExportWriter;
use crate::format::write_atomically;

impl ExportFormat {
    /// The formats made for viewing take an overlay. The data formats never do: their pixels stay as they are.
    pub fn supports_overlay(self) -> bool {
        matches!(
            self,
            ExportFormat::Tiff16 | ExportFormat::Png16 | ExportFormat::Jpeg8
        )
    }
}

impl ExportSettings {
    /// With an `overlay` that has a border the file is larger by the border, for the formats that take an overlay.
    pub fn output_dimensions_with_overlay(
        &self,
        width: usize,
        height: usize,
        channel_count: usize,
        metadata: &ImageMetadata,
        overlay: Option<&Overlay>,
    ) -> (usize, usize) {
        let (width, height) = self.output_dimensions(width, height, channel_count, metadata);
        match overlay {
            Some(overlay) if self.format.supports_overlay() => overlay.canvas_size(width, height),
            _ => (width, height),
        }
    }
}

/// The size of the file for an image of this geometry (before resizing) and metadata; the border of an overlay counts for the
/// formats that take one.
pub fn estimate_with_overlay(
    settings: &ExportSettings,
    width: usize,
    height: usize,
    channel_count: usize,
    metadata: &ImageMetadata,
    overlay: Option<&Overlay>,
) -> ExportSizeEstimate {
    let (width, height) =
        settings.output_dimensions_with_overlay(width, height, channel_count, metadata, overlay);
    estimate_for_output(settings, width, height, channel_count, metadata)
}

impl ExportWriter {
    /// The bytes of the file for an image already prepared by `prepared`, with the border, text and logos of `overlay` drawn into
    /// the pixels first for the formats that take one; FITS, XISF and the float TIFF are written exactly as without. `context`
    /// fills the placeholders of the text, `language` words them.
    pub fn encode_with_overlay(
        &self,
        image: &ImageBuffer,
        settings: &ExportSettings,
        overlay: Option<&Overlay>,
        context: &OverlayContext,
        language: OverlayLanguage,
    ) -> Result<Vec<u8>, ImageFileError> {
        match overlay {
            Some(overlay) if settings.format.supports_overlay() => {
                let drawn = apply(
                    overlay,
                    context,
                    language,
                    &BundledFontRasterizer::new(),
                    Some(&RasterLogoDecoder),
                    image,
                );
                self.encode(&drawn, settings)
            }
            _ => self.encode(image, settings),
        }
    }

    /// Writes the file like `encode_with_overlay`, next to the target first so a failed write never leaves half a file.
    pub fn write_with_overlay(
        &self,
        image: &ImageBuffer,
        settings: &ExportSettings,
        overlay: Option<&Overlay>,
        context: &OverlayContext,
        language: OverlayLanguage,
        path: &Path,
    ) -> Result<(), ImageFileError> {
        write_atomically(
            path,
            &self.encode_with_overlay(image, settings, overlay, context, language)?,
        )
    }
}
