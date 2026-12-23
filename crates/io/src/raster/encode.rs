//! TIFF, PNG and JPEG encoders (Swift: `CGImageDestination`). Every file carries the profile of its encoding (see `icc`):
//! sRGB for the integer files that are made to be looked at, linear for the float TIFF and for what `ImageIOWriter` writes.

use crate::l10n::tr_dual;
use std::borrow::Cow;

use image::codecs::jpeg::JpegEncoder;
use image::{ExtendedColorType, ImageEncoder};
use stack_core::ImageBuffer;
use stack_core::l10n::DualText;

use super::icc::{Tone, profile};
use crate::error::ImageFileError;

/// A strip of a TIFF holds about this many bytes (whole rows).
const STRIP_BYTES: usize = 256 * 1024;

fn write_failed(detail: impl Into<DualText>) -> ImageFileError {
    ImageFileError::unsupported_feature(
        detail,
        tr_dual("Save the image in another format, or make it smaller.", &[]),
    )
}

/// An entry of the TIFF directory: the value is stored in the entry when it takes 4 bytes or fewer, else behind the
/// directory's data.
struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    value: Vec<u8>,
}

const SHORT: u16 = 3;
const LONG: u32 = 4;
const UNDEFINED: u16 = 7;

fn short(tag: u16, values: &[u16]) -> Entry {
    Entry {
        tag,
        kind: SHORT,
        count: values.len() as u32,
        value: values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect(),
    }
}

fn long(tag: u16, values: &[u32]) -> Entry {
    Entry {
        tag,
        kind: LONG as u16,
        count: values.len() as u32,
        value: values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect(),
    }
}

/// An uncompressed little-endian baseline TIFF with interleaved samples of `bytes_per_sample` bytes, in strips of whole
/// rows. `sample_format` is 1 (unsigned integer) or 3 (float).
fn tiff(
    width: usize,
    height: usize,
    channels: usize,
    sample_bytes: Vec<u8>,
    bytes_per_sample: usize,
    sample_format: u16,
    tone: Tone,
) -> Result<Vec<u8>, ImageFileError> {
    let row_bytes = width * channels * bytes_per_sample;
    let rows_per_strip = (STRIP_BYTES / row_bytes.max(1)).clamp(1, height);
    let strips = height.div_ceil(rows_per_strip);
    let profile = profile(channels, tone);
    // 8 bytes of header, the data, then the values that do not fit an entry, then the directory.
    let data_end = 8 + sample_bytes.len();
    if data_end + profile.len() + strips * 8 + 512 > u32::MAX as usize {
        return Err(write_failed(tr_dual(
            "A TIFF file holds at most 4 GiB",
            &[],
        )));
    }
    let strip_offsets: Vec<u32> = (0..strips)
        .map(|strip| (8 + strip * rows_per_strip * row_bytes) as u32)
        .collect();
    let strip_sizes: Vec<u32> = (0..strips)
        .map(|strip| {
            let rows = rows_per_strip.min(height - strip * rows_per_strip);
            (rows * row_bytes) as u32
        })
        .collect();
    let mut entries = vec![
        long(256, &[width as u32]),
        long(257, &[height as u32]),
        short(258, &vec![(bytes_per_sample * 8) as u16; channels]),
        short(259, &[1]),
        short(262, &[if channels == 1 { 1 } else { 2 }]),
        long(273, &strip_offsets),
        short(277, &[channels as u16]),
        long(278, &[rows_per_strip as u32]),
        long(279, &strip_sizes),
        short(284, &[1]),
        short(339, &vec![sample_format; channels]),
        Entry {
            tag: 34675,
            kind: UNDEFINED,
            count: profile.len() as u32,
            value: profile,
        },
    ];
    entries.sort_by_key(|entry| entry.tag);

    let mut bytes = Vec::with_capacity(data_end + 4096);
    bytes.extend_from_slice(b"II*\0");
    bytes.extend_from_slice(&[0; 4]); // the directory's offset, set below
    bytes.extend(sample_bytes);
    // Values that do not fit their entry, each on an even offset.
    let mut offsets = Vec::new();
    for entry in &entries {
        if entry.value.len() > 4 {
            if bytes.len() % 2 == 1 {
                bytes.push(0);
            }
            offsets.push(Some(bytes.len() as u32));
            bytes.extend_from_slice(&entry.value);
        } else {
            offsets.push(None);
        }
    }
    if bytes.len() % 2 == 1 {
        bytes.push(0);
    }
    let directory = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&directory.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (entry, offset) in entries.iter().zip(offsets) {
        bytes.extend_from_slice(&entry.tag.to_le_bytes());
        bytes.extend_from_slice(&entry.kind.to_le_bytes());
        bytes.extend_from_slice(&entry.count.to_le_bytes());
        match offset {
            Some(offset) => bytes.extend_from_slice(&offset.to_le_bytes()),
            None => {
                let mut inline = entry.value.clone();
                inline.resize(4, 0);
                bytes.extend_from_slice(&inline);
            }
        }
    }
    bytes.extend_from_slice(&[0; 4]); // no further directory
    Ok(bytes)
}

/// A 32-bit float TIFF from interleaved samples.
pub(crate) fn encode_tiff32(
    width: usize,
    height: usize,
    channels: usize,
    samples: &[f32],
    tone: Tone,
) -> Result<Vec<u8>, ImageFileError> {
    let bytes = samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    tiff(width, height, channels, bytes, 4, 3, tone)
}

/// A 16-bit TIFF from interleaved samples.
pub(crate) fn encode_tiff16(
    width: usize,
    height: usize,
    channels: usize,
    samples: &[u16],
    tone: Tone,
) -> Result<Vec<u8>, ImageFileError> {
    let bytes = samples
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    tiff(width, height, channels, bytes, 2, 1, tone)
}

/// A 16-bit PNG from interleaved samples.
pub(crate) fn encode_png16(
    width: usize,
    height: usize,
    channels: usize,
    samples: &[u16],
    tone: Tone,
) -> Result<Vec<u8>, ImageFileError> {
    let failed = |error: png::EncodingError| write_failed(format!("PNG: {error}"));
    let mut info = png::Info::with_size(width as u32, height as u32);
    info.color_type = if channels == 1 {
        png::ColorType::Grayscale
    } else {
        png::ColorType::Rgb
    };
    info.bit_depth = png::BitDepth::Sixteen;
    info.icc_profile = Some(Cow::Owned(profile(channels, tone)));
    let mut bytes = Vec::new();
    let encoder = png::Encoder::with_info(&mut bytes, info).map_err(failed)?;
    let mut writer = encoder.write_header().map_err(failed)?;
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .collect();
    writer.write_image_data(&data).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(bytes)
}

/// An 8-bit JPEG from interleaved samples, sRGB-tagged. `quality` is a percent.
pub(crate) fn encode_jpeg(
    width: usize,
    height: usize,
    channels: usize,
    samples: &[u8],
    quality: u8,
) -> Result<Vec<u8>, ImageFileError> {
    let (width, height) = (
        u32::try_from(width).ok().filter(|&side| side <= 65535),
        u32::try_from(height).ok().filter(|&side| side <= 65535),
    );
    let (Some(width), Some(height)) = (width, height) else {
        return Err(write_failed(tr_dual(
            "A JPEG side is at most 65535 pixels",
            &[],
        )));
    };
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, quality.clamp(1, 100));
    encoder
        .set_icc_profile(profile(channels, Tone::Srgb))
        .map_err(|error| write_failed(format!("JPEG: {error}")))?;
    let color = if channels == 1 {
        ExtendedColorType::L8
    } else {
        ExtendedColorType::Rgb8
    };
    encoder
        .write_image(samples, width, height, color)
        .map_err(|error| write_failed(format!("JPEG: {error}")))?;
    Ok(bytes)
}

/// What `ImageIOWriter` writes: the image clamped to 0...1 (NaN as 0), as a 32-bit float TIFF tagged linear.
pub(crate) fn encode_tiff32_linear(image: &ImageBuffer) -> Result<Vec<u8>, ImageFileError> {
    let (samples, channels) = clamped_interleaved(image)?;
    encode_tiff32(
        image.width(),
        image.height(),
        channels,
        &samples,
        Tone::Linear,
    )
}

/// A 16-bit PNG of the clamped linear values, tagged linear.
pub(crate) fn encode_png16_linear(image: &ImageBuffer) -> Result<Vec<u8>, ImageFileError> {
    let (samples, channels) = clamped_interleaved(image)?;
    let quantized: Vec<u16> = samples
        .iter()
        .map(|value| (value * 65535.0).round() as u16)
        .collect();
    encode_png16(
        image.width(),
        image.height(),
        channels,
        &quantized,
        Tone::Linear,
    )
}

/// The image clamped to 0...1 as interleaved components: one per pixel for mono, three for RGB (the alpha slot that
/// `display_components` carries is dropped).
fn clamped_interleaved(image: &ImageBuffer) -> Result<(Vec<f32>, usize), ImageFileError> {
    let display = image.display_components(None)?;
    let channels = image.channel_count();
    if display.components_per_pixel == channels {
        return Ok((display.components, channels));
    }
    let samples = display
        .components
        .chunks_exact(display.components_per_pixel)
        .flat_map(|pixel| pixel[..channels].iter().copied())
        .collect();
    Ok((samples, channels))
}
