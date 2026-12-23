//! TIFF, PNG and JPEG decoders: the bytes of a file to interleaved samples with what the file says about their colors
//! (Swift: `CGImageSourceCreateImageAtIndex`). Gray stays gray, everything else becomes RGB, alpha is dropped and a
//! palette is expanded.
//!
//! Nothing a header claims is trusted: the size of the decoded image is checked before memory is reserved for it, and a
//! file that does not fit gives an error, never a panic.

use crate::l10n::tr_dual;
use std::io::Cursor;

use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use super::{ColorTag, Raster, Samples};
use crate::error::ImageFileError;

/// The most bytes a decoded image may take (2 GiB of samples in their stored width): a hostile header must not make the
/// decoder reserve more.
const MAXIMUM_BYTES: u64 = 2 << 30;

/// The format of a file by its first bytes, whatever its extension says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Container {
    Tiff,
    Png,
    Jpeg,
}

impl Container {
    pub(super) fn of(bytes: &[u8]) -> Option<Container> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Container::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Container::Jpeg)
        } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            Some(Container::Tiff)
        } else {
            None
        }
    }
}

fn check_size(
    width: u64,
    height: u64,
    channels: u64,
    bytes_per_sample: u64,
) -> Result<(), ImageFileError> {
    if width == 0 || height == 0 {
        return Err(ImageFileError::corrupt(tr_dual(
            "The image has no pixels",
            &[],
        )));
    }
    let bytes = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(channels))
        .and_then(|samples| samples.checked_mul(bytes_per_sample));
    match bytes {
        Some(bytes) if bytes <= MAXIMUM_BYTES => Ok(()),
        _ => Err(ImageFileError::unsupported_feature(
            format!("An image of {width} x {height} pixels is too large to open"),
            tr_dual("Open a smaller version of the image.", &[]),
        )),
    }
}

/// The interleaved samples of the first `channels` of `source_channels` per pixel (alpha and further samples dropped).
fn keep_channels<T: Copy>(samples: Vec<T>, source_channels: usize, channels: usize) -> Vec<T> {
    if source_channels == channels {
        return samples;
    }
    samples
        .chunks_exact(source_channels)
        .flat_map(|pixel| pixel[..channels].iter().copied())
        .collect()
}

// MARK: PNG

pub(super) fn decode_png(bytes: &[u8]) -> Result<Raster, ImageFileError> {
    let corrupt = |error: png::DecodingError| match error {
        png::DecodingError::LimitsExceeded => ImageFileError::unsupported_feature(
            tr_dual("The PNG image is too large to open", &[]),
            tr_dual("Open a smaller version of the image.", &[]),
        ),
        other => ImageFileError::corrupt(format!("PNG: {other}")),
    };
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // Palettes become RGB, gray below 8 bits becomes 8 bits, a transparency chunk becomes an alpha channel; 16 bits stay.
    decoder.set_transformations(png::Transformations::EXPAND);
    decoder.set_limits(png::Limits {
        bytes: MAXIMUM_BYTES as usize,
    });
    let mut reader = decoder.read_info().map_err(corrupt)?;
    let info = reader.info();
    let color = if let Some(profile) = &info.icc_profile {
        ColorTag::Profile(profile.to_vec())
    } else if info.srgb.is_some() {
        ColorTag::Srgb
    } else if let Some(gamma) = info.gama_chunk {
        ColorTag::Gamma(f64::from(gamma.into_value()))
    } else {
        ColorTag::Untagged
    };
    let (width, height) = (info.width as usize, info.height as usize);
    let (color_type, bit_depth) = reader.output_color_type();
    let source_channels = color_type.samples();
    let channels = if matches!(
        color_type,
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha
    ) {
        1
    } else {
        3
    };
    let bytes_per_sample = if bit_depth == png::BitDepth::Sixteen {
        2
    } else {
        1
    };
    check_size(
        width as u64,
        height as u64,
        source_channels as u64,
        bytes_per_sample,
    )?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| ImageFileError::corrupt(tr_dual("PNG: the image is too large", &[])))?;
    let mut buffer = vec![0_u8; size];
    let frame = reader.next_frame(&mut buffer).map_err(corrupt)?;
    buffer.truncate(frame.buffer_size());
    let samples = if bit_depth == png::BitDepth::Sixteen {
        let values: Vec<u16> = buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_be_bytes(pair))
            .collect();
        Samples::U16(keep_channels(values, source_channels, channels))
    } else {
        Samples::U8(keep_channels(buffer, source_channels, channels))
    };
    Ok(Raster {
        width,
        height,
        channels,
        samples,
        color,
    })
}

// MARK: JPEG

pub(super) fn decode_jpeg(bytes: &[u8]) -> Result<Raster, ImageFileError> {
    let corrupt =
        |error: zune_jpeg::errors::DecodeErrors| ImageFileError::corrupt(format!("JPEG: {error}"));
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
    decoder.decode_headers().map_err(corrupt)?;
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| ImageFileError::corrupt(tr_dual("JPEG: the header has no size", &[])))?;
    let (output, channels) = match decoder.input_colorspace() {
        Some(ColorSpace::Luma) => (ColorSpace::Luma, 1),
        Some(ColorSpace::YCbCr | ColorSpace::RGB) => (ColorSpace::RGB, 3),
        other => {
            return Err(ImageFileError::unsupported_feature(
                format!("JPEG with the colors {other:?}"),
                tr_dual(
                    "Save the image as an RGB or gray JPEG, or as TIFF or PNG.",
                    &[],
                ),
            ));
        }
    };
    check_size(width as u64, height as u64, channels as u64, 1)?;
    decoder.set_options(DecoderOptions::default().jpeg_set_out_colorspace(output));
    let color = decoder
        .icc_profile()
        .map_or(ColorTag::Untagged, ColorTag::Profile);
    let samples = decoder.decode().map_err(corrupt)?;
    if samples.len() != width * height * channels {
        return Err(ImageFileError::corrupt(tr_dual(
            "JPEG: the data does not fit the size",
            &[],
        )));
    }
    Ok(Raster {
        width,
        height,
        channels,
        samples: Samples::U8(samples),
        color,
    })
}

// MARK: TIFF

pub(super) fn decode_tiff(bytes: &[u8]) -> Result<Raster, ImageFileError> {
    use tiff::decoder::{Decoder, DecodingResult, Limits};
    use tiff::tags::Tag;

    let corrupt = |error: tiff::TiffError| match error {
        tiff::TiffError::UnsupportedError(detail) => ImageFileError::unsupported_feature(
            format!("TIFF: {detail}"),
            tr_dual(
                "Save the image as an uncompressed or deflate-compressed gray or RGB TIFF, or as PNG.",
                &[],
            ),
        ),
        tiff::TiffError::LimitsExceeded => ImageFileError::unsupported_feature(
            tr_dual("The TIFF image is too large to open", &[]),
            tr_dual("Open a smaller version of the image.", &[]),
        ),
        other => ImageFileError::corrupt(format!("TIFF: {other}")),
    };
    let mut limits = Limits::default();
    limits.decoding_buffer_size = MAXIMUM_BYTES as usize;
    limits.intermediate_buffer_size = MAXIMUM_BYTES as usize;
    let mut decoder = Decoder::new(Cursor::new(bytes))
        .map_err(corrupt)?
        .with_limits(limits);
    let (width, height) = decoder.dimensions().map_err(corrupt)?;
    let color_type = decoder.colortype().map_err(corrupt)?;
    let (source_channels, channels) = match color_type {
        tiff::ColorType::Gray(_) => (1, 1),
        tiff::ColorType::GrayA(_) => (2, 1),
        tiff::ColorType::RGB(_) => (3, 3),
        tiff::ColorType::RGBA(_) => (4, 3),
        other => {
            return Err(ImageFileError::unsupported_feature(
                format!("TIFF with the colors {other:?}"),
                tr_dual("Save the image as a gray or RGB TIFF, or as PNG.", &[]),
            ));
        }
    };
    check_size(
        u64::from(width),
        u64::from(height),
        source_channels as u64,
        8,
    )?;
    // The decoder inverts a "white is zero" gray image itself.
    let profile = decoder.get_tag_u8_vec(Tag::IccProfile).ok();
    let color = profile.map_or(ColorTag::Untagged, ColorTag::Profile);
    let (width, height) = (width as usize, height as usize);
    let samples = match decoder.read_image().map_err(corrupt)? {
        DecodingResult::U8(values) => {
            let values = keep_channels(values, source_channels, channels);
            Samples::U8(values)
        }
        DecodingResult::U16(values) => {
            let values = keep_channels(values, source_channels, channels);
            Samples::U16(values)
        }
        DecodingResult::F32(values) => {
            let values = keep_channels(values, source_channels, channels);
            Samples::F32(values)
        }
        DecodingResult::F64(values) => {
            let values: Vec<f32> = values.iter().map(|&value| value as f32).collect();
            let values = keep_channels(values, source_channels, channels);
            Samples::F32(values)
        }
        _ => {
            return Err(ImageFileError::unsupported_feature(
                tr_dual(
                    "TIFF with samples that are neither 8 or 16 bit integers nor floats",
                    &[],
                ),
                tr_dual(
                    "Save the image with 8-bit or 16-bit integer samples or 32-bit float samples, or as PNG.",
                    &[],
                ),
            ));
        }
    };
    let expected = width * height * channels;
    let actual = match &samples {
        Samples::U8(values) => values.len(),
        Samples::U16(values) => values.len(),
        Samples::F32(values) => values.len(),
    };
    if actual != expected {
        return Err(ImageFileError::corrupt(tr_dual(
            "TIFF: the data does not fit the size",
            &[],
        )));
    }
    Ok(Raster {
        width,
        height,
        channels,
        samples,
        color,
    })
}
