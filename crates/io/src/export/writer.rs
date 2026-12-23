//! Swift: `ExportWriter` (SidereaIOApple): writes a prepared export image (see `prepared`) in the format the user chose.
//!
//! The 32-bit float TIFF holds the values clamped to 0...1 and tagged linear. The integer files (16-bit TIFF and PNG, 8-bit
//! JPEG) are sRGB-encoded and tagged sRGB: every viewer shows them like the canvas shows the image, which a linear-tagged
//! integer file would not outside color-managed apps. Mono files carry a gray profile with the sRGB curve (the Swift app
//! gets the same from the profile CoreGraphics calls "Generic Gray Gamma 2.2").

use std::path::Path;

use stack_core::ImageBuffer;

use super::pixels::{samples8, samples16};
use super::settings::{ExportFormat, ExportSettings};
use crate::error::ImageFileError;
use crate::fits::FitsWriter;
use crate::format::write_atomically;
use crate::raster::{Tone, encode_jpeg, encode_png16, encode_tiff16, encode_tiff32_linear};
use crate::xisf::XisfWriter;

#[derive(Debug, Clone, Copy, Default)]
pub struct ExportWriter;

impl ExportWriter {
    /// The bytes of the file for an image already prepared by `prepared`. FITS and XISF write the values as they are.
    pub fn encode(
        &self,
        image: &ImageBuffer,
        settings: &ExportSettings,
    ) -> Result<Vec<u8>, ImageFileError> {
        let (width, height, channels) = (image.width(), image.height(), image.channel_count());
        match settings.format {
            ExportFormat::Fits32 => Ok(FitsWriter.encode(image)),
            ExportFormat::Xisf32 => Ok(XisfWriter.encode(image)),
            ExportFormat::Tiff32 => encode_tiff32_linear(image),
            ExportFormat::Tiff16 => {
                encode_tiff16(width, height, channels, &samples16(image), Tone::Srgb)
            }
            ExportFormat::Png16 => {
                encode_png16(width, height, channels, &samples16(image), Tone::Srgb)
            }
            ExportFormat::Jpeg8 => encode_jpeg(
                width,
                height,
                channels,
                &samples8(image),
                settings.jpeg_quality() as u8,
            ),
        }
    }

    /// Writes the file, next to the target first so a failed write never leaves half a file under its name.
    pub fn write(
        &self,
        image: &ImageBuffer,
        settings: &ExportSettings,
        path: &Path,
    ) -> Result<(), ImageFileError> {
        write_atomically(path, &self.encode(image, settings)?)
    }
}
