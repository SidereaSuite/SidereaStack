//! Swift: `ExportSizeEstimator`: how big the file of an export will be.

use stack_core::ImageMetadata;

use super::settings::{ExportFormat, ExportSettings};
use crate::fits::FitsWriter;
use crate::xisf::XisfWriter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportSizeEstimate {
    pub bytes: usize,
    /// True where the size is known to the byte (FITS, XISF). TIFF is its pixel data plus a few kB of container, PNG and
    /// JPEG a rough guess; the UI shows those as "about".
    pub is_exact: bool,
}

/// What the TIFF writer adds to the pixel data (directory, strip table, color profile): under 2 kB.
const TIFF_OVERHEAD: usize = 4096;

/// Bits per pixel of a color JPEG at a quality in percent, measured on a 600 x 400 noisy gradient (the test image of
/// `export_writer.rs`) with this crate's encoder; in between the estimate interpolates. The jump near 100 is real: the
/// quantization stops. The Swift table (ImageIO) was 0.65, 1.8, 3.2, 3.5, 15 at the same qualities.
const JPEG_BITS_PER_PIXEL: [(f64, f64); 6] = [
    (1.0, 0.2),
    (50.0, 0.42),
    (70.0, 0.79),
    (90.0, 2.87),
    (95.0, 6.11),
    (100.0, 14.65),
];

fn jpeg_bits(quality: i32) -> f64 {
    let quality = f64::from(quality);
    let table = &JPEG_BITS_PER_PIXEL;
    let Some(upper) = table.iter().position(|entry| entry.0 >= quality) else {
        return table[table.len() - 1].1;
    };
    if upper == 0 {
        return table[0].1;
    }
    let (low, high) = (table[upper - 1], table[upper]);
    low.1 + (high.1 - low.1) * (quality - low.0) / (high.0 - low.0)
}

/// The size of the file for an image of this geometry (before resizing) and metadata, without preparing any pixels.
pub fn estimate(
    settings: &ExportSettings,
    width: usize,
    height: usize,
    channel_count: usize,
    metadata: &ImageMetadata,
) -> ExportSizeEstimate {
    let (width, height) = settings.output_dimensions(width, height, channel_count, metadata);
    estimate_for_output(settings, width, height, channel_count, metadata)
}

/// The size of the file for an image that already has the size of the file (after resizing and a border).
pub(crate) fn estimate_for_output(
    settings: &ExportSettings,
    width: usize,
    height: usize,
    channel_count: usize,
    metadata: &ImageMetadata,
) -> ExportSizeEstimate {
    let pixels = width * height;
    let inexact = |bytes: usize| ExportSizeEstimate {
        bytes,
        is_exact: false,
    };
    match settings.format {
        ExportFormat::Fits32 => ExportSizeEstimate {
            bytes: FitsWriter::encoded_size(width, height, channel_count, metadata),
            is_exact: true,
        },
        ExportFormat::Xisf32 => ExportSizeEstimate {
            bytes: XisfWriter::encoded_size(width, height, channel_count, metadata),
            is_exact: true,
        },
        ExportFormat::Tiff32 => inexact(pixels * channel_count * 4 + TIFF_OVERHEAD),
        ExportFormat::Tiff16 => inexact(pixels * channel_count * 2 + TIFF_OVERHEAD),
        // Stretched astro images are mostly noise, which deflate hardly shrinks (measured: 0.9 of the raw data).
        ExportFormat::Png16 => inexact(pixels * channel_count * 2 * 9 / 10),
        ExportFormat::Jpeg8 => {
            let bits_per_pixel =
                jpeg_bits(settings.jpeg_quality()) * if channel_count == 1 { 0.6 } else { 1.0 };
            inexact((pixels as f64 * bits_per_pixel / 8.0).round() as usize)
        }
    }
}
