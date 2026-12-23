//! Swift: `OverlayCompositor.swift` and `ExportPixels.bordered`. Draws an overlay into the pixels of an export image: the border,
//! then the text blocks and logos in the overlay's order. The layout, the placeholders and the blending are portable; what a
//! platform supplies is the text (`OverlayTextRasterizer`) and the reading of a logo file (`OverlayLogoDecoder`).

use stack_core::ImageBuffer;
use stack_core::wcs::{Matrix, PixelPoint};

use super::layout::OverlayLayout;
use super::logo::OverlayLogoDecoder;
use super::model::{Overlay, OverlayContent, OverlayLogo, OverlayText};
use super::placeholder::{OverlayContext, OverlayLanguage};
use crate::export::pixels::{srgb_decode, srgb_encode};

/// A drawn piece of an overlay: premultiplied RGBA, sRGB-encoded 0...1, rows top-down.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayBitmap {
    width: usize,
    height: usize,
    pixels: Vec<f32>,
    /// The bitmap row where the top edge of the text block lies. `None` means `OverlayTextRequest::padding`, the room a bitmap
    /// of `(block height + 2 padding)` rows has above the block. A rasterizer that needs more room above and below the block
    /// (glyphs reaching beyond the line box when the line spacing is tight) returns a taller bitmap and says here where the
    /// block starts in it.
    pub block_top_row: Option<usize>,
    /// The bitmap column where the left edge of the text block lies; `None` means `OverlayTextRequest::padding`. The same for
    /// the sides: a rasterizer whose glyphs reach beyond the block left or right returns a wider bitmap and says here where the
    /// block starts in it.
    pub block_leading_column: Option<usize>,
}

impl OverlayBitmap {
    /// `None` when the size is zero or `pixels` does not hold `width * height * 4` values.
    pub fn new(width: usize, height: usize, pixels: Vec<f32>) -> Option<OverlayBitmap> {
        (width > 0 && height > 0 && width.checked_mul(height)?.checked_mul(4)? == pixels.len())
            .then_some(OverlayBitmap {
                width,
                height,
                pixels,
                block_top_row: None,
                block_leading_column: None,
            })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn pixels(&self) -> &[f32] {
        &self.pixels
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [f32] {
        &mut self.pixels
    }

    pub fn with_block_origin(mut self, top_row: usize, leading_column: usize) -> OverlayBitmap {
        self.block_top_row = Some(top_row);
        self.block_leading_column = Some(leading_column);
        self
    }
}

/// One text block to draw. All lengths are pixels except the shadow and outline of `text`, which are percentages of the
/// image height: `pixels_per_percent` turns them into pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayTextRequest {
    pub text: OverlayText,
    pub lines: Vec<String>,
    pub font_size: f64,
    pub line_height: f64,
    /// The block's own size, without padding. Lines are aligned within `block_width`.
    pub block_width: f64,
    pub block_height: f64,
    /// Extra pixels on every side for a shadow or an outline reaching beyond the block.
    pub padding: usize,
    pub pixels_per_percent: f64,
}

/// What a platform supplies to put text on an image: measuring and drawing in the fonts it has.
pub trait OverlayTextRasterizer {
    /// The width in pixels of `line` set in the font `text` names at `font_size` pixels.
    fn width_of(&self, line: &str, text: &OverlayText, font_size: f64) -> f64;
    /// The block as a bitmap of at least `(block_width + 2 padding)` pixels wide and `(block_height + 2 padding)` high: the lines
    /// top to bottom, `line_height` apart, aligned within the block, with the shadow and outline of the text style. Glyphs may
    /// reach beyond the block; then the bitmap grows in that direction and `block_top_row` and `block_leading_column` tell
    /// where the block starts.
    fn render(&self, request: &OverlayTextRequest) -> OverlayBitmap;
    /// The font families the overlay names that this platform does not have (drawn in a substitute).
    fn unavailable_font_families(&self, overlay: &Overlay) -> Vec<String>;
}

/// `image` inside the border of `overlay`: a larger picture, the border color around the untouched pixels (never cropped).
/// The border is opaque; its color is sRGB like the rest of an overlay and is decoded to the linear values of the buffer, a
/// mono picture takes its luminance. The world coordinates move with the picture. An overlay without a border (or with widths of
/// zero) returns the image itself.
pub fn bordered(image: &ImageBuffer, overlay: &Overlay) -> ImageBuffer {
    let Some(border) = &overlay.border else {
        return image.clone();
    };
    let widths = overlay.border_pixels(image.height());
    if widths.top + widths.leading + widths.bottom + widths.trailing == 0 {
        return image.clone();
    }
    let (canvas_width, canvas_height) = overlay.canvas_size(image.width(), image.height());
    let linear = [border.color.red, border.color.green, border.color.blue]
        .map(|value| srgb_decode((value as f32).clamp(0.0, 1.0)));
    let luminance = 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];

    let channels = image.channel_count();
    let mut pixels = vec![0.0f32; canvas_width * canvas_height * channels];
    let (source_plane, target_plane) = (image.pixels_per_channel(), canvas_width * canvas_height);
    for channel in 0..channels {
        let fill = if channels == 1 {
            luminance
        } else {
            linear[channel]
        };
        pixels[channel * target_plane..(channel + 1) * target_plane].fill(fill);
        for row in 0..image.height() {
            let source = channel * source_plane + row * image.width();
            let target =
                channel * target_plane + (row + widths.top) * canvas_width + widths.leading;
            pixels[target..target + image.width()]
                .copy_from_slice(&image.pixels()[source..source + image.width()]);
        }
    }
    let Ok(result) = ImageBuffer::new(canvas_width, canvas_height, channels, pixels) else {
        // A canvas too large for an image: the picture comes back as it was.
        return image.clone();
    };
    let mut result = result.with_metadata(image.metadata.clone());
    // The picture moves by (leading, top): the pixel p of the picture is p + (leading, top) here, so the world coordinates
    // follow with offset -(leading, top). One this cannot follow (none, or a projection of its own) is dropped.
    let moved = image.metadata.wcs.as_ref().and_then(|wcs| {
        wcs.remapped(
            Matrix::IDENTITY,
            PixelPoint {
                x: -(widths.leading as f64),
                y: -(widths.top as f64),
            },
        )
    });
    match moved {
        Some(wcs) => result.metadata.wcs = Some(wcs),
        None => result.metadata.remove_world_coordinates(),
    }
    result
}

/// How far a shadow or an outline reaches beyond the glyph boxes, in pixels, rounded up.
pub(crate) fn padding_for(text: &OverlayText, pixels_per_percent: f64) -> usize {
    let mut reach = 0.0f64;
    if let Some(outline) = &text.outline {
        reach = reach.max(outline.width * pixels_per_percent);
    }
    if let Some(shadow) = &text.shadow {
        reach = reach.max(
            shadow.offset_x.hypot(shadow.offset_y) * pixels_per_percent
                + 3.0 * shadow.blur * pixels_per_percent,
        );
    }
    // A NaN or negative reach (a stored overlay can hold any number) counts as none; a huge one is capped.
    if reach.is_nan() || reach < 0.0 {
        return 1;
    }
    reach.ceil().min(4096.0) as usize + 1
}

/// `source` inside the border of `overlay` with its text blocks blended in. The image is the prepared export image (stretched,
/// resized, linear 0...1); the text is blended the way every image editor does, on the sRGB-encoded values, because that is the
/// picture the integer file shows. A logo needs a `logo_decoder`; without one, or for a file it cannot read, it is left out.
pub fn apply(
    overlay: &Overlay,
    context: &OverlayContext,
    language: OverlayLanguage,
    rasterizer: &dyn OverlayTextRasterizer,
    logo_decoder: Option<&dyn OverlayLogoDecoder>,
    source: &ImageBuffer,
) -> ImageBuffer {
    let layout = OverlayLayout::new(
        overlay,
        source.width(),
        source.height(),
        context,
        language,
        &|line, text, size| rasterizer.width_of(line, text, size),
    );
    let pixels_per_percent = source.height() as f64 / 100.0;
    let mut result = bordered(source, overlay);
    for frame in &layout.frames {
        let Some(block) = overlay.blocks.iter().find(|block| block.id == frame.id) else {
            continue;
        };
        match &block.content {
            OverlayContent::Text(text) => {
                let padding = padding_for(text, pixels_per_percent);
                if !(frame.rect.width > 0.0 && frame.rect.height > 0.0) {
                    continue;
                }
                let bitmap = rasterizer.render(&OverlayTextRequest {
                    text: text.clone(),
                    lines: frame.lines.clone(),
                    font_size: frame.font_size,
                    line_height: frame.line_height,
                    block_width: frame.rect.width,
                    block_height: frame.rect.height,
                    padding,
                    pixels_per_percent,
                });
                blend(
                    &bitmap,
                    frame.rect.x.round() as i64
                        - bitmap.block_leading_column.unwrap_or(padding) as i64,
                    frame.rect.y.round() as i64 - bitmap.block_top_row.unwrap_or(padding) as i64,
                    &mut result,
                );
            }
            OverlayContent::Logo(logo) => {
                let (width, height) = (frame.rect.width.round(), frame.rect.height.round());
                let Some(decoder) = logo_decoder else {
                    continue;
                };
                // Decoded on every apply on purpose, like Swift: a 2000 x 800 PNG with alpha takes about 10 ms, far below the
                // live-preview budget, so a cache would only add state to invalidate.
                // A logo above the limit got into the overlay without passing `OverlayLogo::from_file` (stored by an older
                // version, or in an imported preset): left out, before decoding when the decoder can read the size from the header.
                if decoder
                    .pixel_count(&logo.image_data)
                    .is_some_and(|count| count > OverlayLogo::MAX_PIXELS)
                {
                    continue;
                }
                if !(width >= 1.0 && height >= 1.0 && width < 1e6 && height < 1e6) {
                    continue;
                }
                let Some(decoded) = decoder.decode(&logo.image_data) else {
                    continue;
                };
                // The same for a decoder that cannot tell the size beforehand.
                if decoded.width() > OverlayLogo::MAX_PIXELS / decoded.height().max(1) {
                    continue;
                }
                let bitmap = decoded
                    .resized(width as usize, height as usize)
                    .styled(logo.tint.as_ref(), logo.opacity);
                blend(
                    &bitmap,
                    frame.rect.x.round() as i64,
                    frame.rect.y.round() as i64,
                    &mut result,
                );
            }
        }
    }
    result
}

/// Source-over on the sRGB-encoded values; a mono image takes the luminance of the text color.
fn blend(bitmap: &OverlayBitmap, origin_x: i64, origin_y: i64, image: &mut ImageBuffer) {
    let plane = image.pixels_per_channel();
    let (image_width, image_height, channels) = (
        image.width() as i64,
        image.height() as i64,
        image.channel_count(),
    );
    let pixels = image.pixels_mut();
    for row in 0..bitmap.height {
        let y = origin_y + row as i64;
        if y < 0 || y >= image_height {
            continue;
        }
        for column in 0..bitmap.width {
            let x = origin_x + column as i64;
            if x < 0 || x >= image_width {
                continue;
            }
            let source = (row * bitmap.width + column) * 4;
            let alpha = bitmap.pixels[source + 3];
            // Skips a NaN as well.
            if alpha.is_nan() || alpha <= 0.0 {
                continue;
            }
            let target = (y * image_width + x) as usize;
            for channel in 0..channels {
                let premultiplied = if channels == 1 {
                    0.2126 * bitmap.pixels[source]
                        + 0.7152 * bitmap.pixels[source + 1]
                        + 0.0722 * bitmap.pixels[source + 2]
                } else {
                    bitmap.pixels[source + channel]
                };
                let index = channel * plane + target;
                let below = if pixels[index].is_nan() {
                    0.0
                } else {
                    pixels[index].clamp(0.0, 1.0)
                };
                let encoded = premultiplied + srgb_encode(below) * (1.0 - alpha);
                pixels[index] = srgb_decode(encoded.clamp(0.0, 1.0));
            }
        }
    }
}
