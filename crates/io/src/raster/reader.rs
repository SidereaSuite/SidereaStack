//! Swift: `ImageIOReader` and `ImageIOWriter`.

use crate::l10n::tr_dual;
use std::path::Path;

use stack_core::ImageBuffer;

use super::color::Decoding;
use super::decode::{Container, decode_jpeg, decode_png, decode_tiff};
use super::encode::{encode_png16_linear, encode_tiff32_linear};
use super::icc;
use super::{ColorTag, Raster, Samples};
use crate::error::ImageFileError;
use crate::format::{ImageReader, ImageWriter, write_atomically};

/// Reads TIFF, PNG and JPEG files.
#[derive(Debug, Clone, Copy, Default)]
pub struct RasterReader;

impl RasterReader {
    /// An image from the bytes of a whole file. The format is that of the bytes, not of a file name.
    pub fn decode(&self, bytes: &[u8]) -> Result<ImageBuffer, ImageFileError> {
        let raster = match Container::of(bytes) {
            Some(Container::Png) => decode_png(bytes)?,
            Some(Container::Jpeg) => decode_jpeg(bytes)?,
            Some(Container::Tiff) => decode_tiff(bytes)?,
            None => {
                return Err(ImageFileError::corrupt(tr_dual(
                    "The file is not a TIFF, PNG or JPEG image",
                    &[],
                )));
            }
        };
        raster.into_image()
    }
}

impl Raster {
    /// The decoding the file's color information asks for. Integers are sRGB unless the file says otherwise, floats are
    /// linear (see `color`); a profile that is not understood counts as no profile.
    fn decoding(&self) -> Decoding {
        let untagged = || match self.samples {
            Samples::F32(_) => Decoding::linear(self.channels),
            _ => Decoding::srgb(self.channels),
        };
        match &self.color {
            ColorTag::Untagged => untagged(),
            ColorTag::Srgb => Decoding::srgb(self.channels),
            ColorTag::Gamma(gamma) => Decoding::from_file_gamma(*gamma, self.channels),
            ColorTag::Profile(profile) => {
                icc::decoding(profile, self.channels).unwrap_or_else(untagged)
            }
        }
    }

    /// Linear planar float values.
    pub(super) fn into_image(self) -> Result<ImageBuffer, ImageFileError> {
        let decoding = self.decoding();
        let channels = self.channels;
        let pixels = match &self.samples {
            Samples::U8(values) => {
                decoding.to_planar(channels, values.iter().map(|&value| f32::from(value)), 256)
            }
            Samples::U16(values) => decoding.to_planar(
                channels,
                values.iter().map(|&value| f32::from(value)),
                65536,
            ),
            Samples::F32(values) => decoding.to_planar(channels, values.iter().copied(), 0),
        };
        Ok(ImageBuffer::new(self.width, self.height, channels, pixels)?)
    }
}

impl ImageReader for RasterReader {
    fn file_extensions(&self) -> &'static [&'static str] {
        &["tif", "tiff", "png", "jpg", "jpeg"]
    }

    fn read(&self, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        let bytes = std::fs::read(path).map_err(|error| ImageFileError::reading(path, &error))?;
        self.decode(&bytes)
    }
}

/// Writes 32-bit float TIFF (lossless for processed data) or 16-bit PNG, clamped to 0...1 and tagged linear, like
/// `ImageIOWriter`. The export formats with an sRGB encoding are `ExportWriter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RasterWriter;

impl RasterWriter {
    /// The bytes of a PNG for a path ending in `png`, else of a TIFF.
    pub fn encode(&self, image: &ImageBuffer, as_png: bool) -> Result<Vec<u8>, ImageFileError> {
        if as_png {
            encode_png16_linear(image)
        } else {
            encode_tiff32_linear(image)
        }
    }
}

impl ImageWriter for RasterWriter {
    fn file_extensions(&self) -> &'static [&'static str] {
        &["tif", "tiff", "png"]
    }

    fn write(&self, image: &ImageBuffer, path: &Path) -> Result<(), ImageFileError> {
        let is_png = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        write_atomically(path, &self.encode(image, is_png)?)
    }
}
