//! Swift: `OverlayLogoPixels.swift` and `SidereaIOApple/ImageIOLogoDecoder.swift`. Reading a logo file with its alpha channel
//! (the image readers drop it), scaling the bitmap to the size of its block and painting it in a tint at an opacity.

use std::io::Cursor;

use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use super::compositor::OverlayBitmap;
use super::model::{OverlayColor, OverlayLogo};

/// What a platform supplies to read a logo file with its alpha channel.
pub trait OverlayLogoDecoder {
    /// The picture as premultiplied RGBA, sRGB-encoded 0...1; `None` when the data is no picture.
    fn decode(&self, data: &[u8]) -> Option<OverlayBitmap>;
    /// The picture's pixel count read from its header, without decoding it; `None` when the decoder cannot tell cheaply. The
    /// compositor uses it to leave out a stored logo above `OverlayLogo::MAX_PIXELS` before decoding it (SIDEREA-174).
    fn pixel_count(&self, _data: &[u8]) -> Option<usize> {
        None
    }
}

/// One source pixel of an output pixel, with its weight.
type Taps = Vec<Vec<(usize, f32)>>;

impl OverlayBitmap {
    /// This bitmap at another size. Smaller: every new pixel is the area average of the pixels it covers; larger: bilinear.
    /// Premultiplied values average correctly, so edges of a transparent logo get no dark fringe.
    pub fn resized(&self, new_width: usize, new_height: usize) -> OverlayBitmap {
        let (width, height) = (self.width(), self.height());
        if new_width == 0 || new_height == 0 || (new_width == width && new_height == height) {
            return self.clone();
        }
        let columns = taps(width, new_width);
        let rows = taps(height, new_height);
        let source = self.pixels();

        // Horizontal pass: `height` rows of `new_width` pixels.
        let mut horizontal = vec![0.0f32; new_width * height * 4];
        for y in 0..height {
            for (x, column_taps) in columns.iter().enumerate() {
                let target = (y * new_width + x) * 4;
                for &(index, weight) in column_taps {
                    let from = (y * width + index) * 4;
                    for channel in 0..4 {
                        horizontal[target + channel] += source[from + channel] * weight;
                    }
                }
            }
        }
        // Vertical pass.
        let mut result = vec![0.0f32; new_width * new_height * 4];
        for (y, row_taps) in rows.iter().enumerate() {
            for x in 0..new_width {
                let target = (y * new_width + x) * 4;
                for &(index, weight) in row_taps {
                    let from = (index * new_width + x) * 4;
                    for channel in 0..4 {
                        result[target + channel] += horizontal[from + channel] * weight;
                    }
                }
            }
        }
        OverlayBitmap::new(new_width, new_height, result).unwrap_or_else(|| self.clone())
    }

    /// The bitmap painted in `tint` (keeping its transparency) and made `opacity` as strong.
    pub fn styled(&self, tint: Option<&OverlayColor>, opacity: f64) -> OverlayBitmap {
        let strength = if opacity.is_nan() {
            0.0
        } else {
            opacity.clamp(0.0, 1.0) as f32
        };
        let mut result = self.clone();
        let tint = tint.map(|tint| {
            [tint.red, tint.green, tint.blue].map(|value| {
                if value.is_nan() {
                    0.0
                } else {
                    value.clamp(0.0, 1.0) as f32
                }
            })
        });
        for pixel in result.pixels_mut().as_chunks_mut::<4>().0 {
            let alpha = pixel[3];
            if let Some(tint) = tint {
                pixel[0] = tint[0] * alpha;
                pixel[1] = tint[1] * alpha;
                pixel[2] = tint[2] * alpha;
            }
            for value in pixel.iter_mut() {
                *value *= strength;
            }
        }
        result
    }
}

/// The source pixels and weights (summing to 1) that make up each pixel of the new axis.
fn taps(source: usize, target: usize) -> Taps {
    let scale = source as f64 / target as f64;
    (0..target)
        .map(|index| {
            if scale > 1.0 {
                // Area average over [index * scale, (index + 1) * scale).
                let (start, end) = (index as f64 * scale, (index + 1) as f64 * scale);
                let mut taps = Vec::new();
                let mut pixel = start as usize;
                while (pixel as f64) < end && pixel < source {
                    let overlap = end.min((pixel + 1) as f64) - start.max(pixel as f64);
                    if overlap > 0.0 {
                        taps.push((pixel, (overlap / scale) as f32));
                    }
                    pixel += 1;
                }
                return taps;
            }
            // Bilinear between the two pixel centers around the new pixel's center.
            let center = (index as f64 + 0.5) * scale - 0.5;
            let low = center.floor() as i64;
            let fraction = (center - low as f64) as f32;
            let clamp = |value: i64| value.clamp(0, source as i64 - 1) as usize;
            let (first, second) = (clamp(low), clamp(low + 1));
            if first == second {
                return vec![(first, 1.0)];
            }
            vec![(first, 1.0 - fraction), (second, fraction)]
        })
        .collect()
}

/// Reads PNG (with transparency) and JPEG logo files; the colors are taken as sRGB. Swift reads through ImageIO, which also takes
/// TIFF and applies an EXIF orientation and ICC profiles; this reader does none of the three.
#[derive(Debug, Clone, Copy, Default)]
pub struct RasterLogoDecoder;

impl RasterLogoDecoder {
    /// A safety cap above `OverlayLogo::MAX_PIXELS`: a picture bigger than this is not decoded at all ("not a picture"), one
    /// between the two is decoded once when it is picked, so `OverlayLogo` can refuse it with the message that names its size.
    const MAX_PIXELS: usize = 4 * OverlayLogo::MAX_PIXELS;
}

impl OverlayLogoDecoder for RasterLogoDecoder {
    fn pixel_count(&self, data: &[u8]) -> Option<usize> {
        let (width, height) = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            // The IHDR chunk comes first: its width and height are the 4 bytes at 16 and 20.
            let width = u32::from_be_bytes(data.get(16..20)?.try_into().ok()?);
            let height = u32::from_be_bytes(data.get(20..24)?.try_into().ok()?);
            (width as usize, height as usize)
        } else if data.starts_with(&[0xFF, 0xD8]) {
            let mut decoder = JpegDecoder::new(ZCursor::new(data));
            decoder.decode_headers().ok()?;
            decoder.dimensions()?
        } else {
            return None;
        };
        (width > 0 && height > 0).then(|| width.saturating_mul(height))
    }

    fn decode(&self, data: &[u8]) -> Option<OverlayBitmap> {
        if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            decode_png(data)
        } else if data.starts_with(&[0xFF, 0xD8]) {
            decode_jpeg(data)
        } else {
            None
        }
    }
}

/// Premultiplied RGBA floats from interleaved samples of `channels` per pixel (1 gray, 2 gray + alpha, 3 RGB, 4 RGBA).
fn premultiplied(
    width: usize,
    height: usize,
    channels: usize,
    sample: impl Fn(usize) -> f32,
) -> Option<OverlayBitmap> {
    let mut pixels = vec![0.0f32; width.checked_mul(height)?.checked_mul(4)?];
    for (index, out) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let base = index * channels;
        let (red, green, blue, alpha) = match channels {
            1 => (sample(base), sample(base), sample(base), 1.0),
            2 => (sample(base), sample(base), sample(base), sample(base + 1)),
            3 => (sample(base), sample(base + 1), sample(base + 2), 1.0),
            _ => (
                sample(base),
                sample(base + 1),
                sample(base + 2),
                sample(base + 3),
            ),
        };
        out[0] = red * alpha;
        out[1] = green * alpha;
        out[2] = blue * alpha;
        out[3] = alpha;
    }
    OverlayBitmap::new(width, height, pixels)
}

fn decode_png(data: &[u8]) -> Option<OverlayBitmap> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    // Palettes become RGB, gray below 8 bits becomes 8 bits, a transparency chunk becomes an alpha channel; 16 bits stay.
    decoder.set_transformations(png::Transformations::EXPAND);
    decoder.set_limits(png::Limits {
        bytes: RasterLogoDecoder::MAX_PIXELS * 8,
    });
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    let (width, height) = (info.width as usize, info.height as usize);
    if width == 0 || height == 0 || width > RasterLogoDecoder::MAX_PIXELS / height {
        return None;
    }
    let (color_type, bit_depth) = reader.output_color_type();
    let channels = color_type.samples();
    let mut buffer = vec![0u8; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(frame.buffer_size());
    if bit_depth == png::BitDepth::Sixteen {
        if buffer.len() < width * height * channels * 2 {
            return None;
        }
        premultiplied(width, height, channels, |index| {
            f32::from(u16::from_be_bytes([
                buffer[index * 2],
                buffer[index * 2 + 1],
            ])) / 65535.0
        })
    } else {
        if buffer.len() < width * height * channels {
            return None;
        }
        premultiplied(width, height, channels, |index| {
            f32::from(buffer[index]) / 255.0
        })
    }
}

fn decode_jpeg(data: &[u8]) -> Option<OverlayBitmap> {
    let mut decoder = JpegDecoder::new(ZCursor::new(data));
    decoder.decode_headers().ok()?;
    let (width, height) = decoder.dimensions()?;
    if width == 0 || height == 0 || width > RasterLogoDecoder::MAX_PIXELS / height {
        return None;
    }
    let (output, channels) = match decoder.input_colorspace()? {
        ColorSpace::Luma => (ColorSpace::Luma, 1),
        ColorSpace::YCbCr | ColorSpace::RGB => (ColorSpace::RGB, 3),
        _ => return None,
    };
    decoder.set_options(DecoderOptions::default().jpeg_set_out_colorspace(output));
    let samples = decoder.decode().ok()?;
    if samples.len() != width * height * channels {
        return None;
    }
    premultiplied(width, height, channels, |index| {
        f32::from(samples[index]) / 255.0
    })
}
