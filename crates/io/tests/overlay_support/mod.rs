//! Shared by the overlay tests: stand-ins for a platform's text, like the private helpers of the Swift `OverlayTests`.
#![allow(dead_code)]

use stack_io::export::overlay::{
    Overlay, OverlayAnchor, OverlayBitmap, OverlayBlock, OverlayContent, OverlayContext,
    OverlayLanguage, OverlayLayout, OverlayPlacement, OverlayReference, OverlayText,
    OverlayTextRasterizer, OverlayTextRequest,
};

/// Half the font size per character: a stand-in for a platform's text measurement.
pub fn monospaced(line: &str, _text: &OverlayText, font_size: f64) -> f64 {
    line.chars().count() as f64 * font_size * 0.5
}

pub fn layout(
    overlay: &Overlay,
    width: usize,
    height: usize,
    context: &OverlayContext,
) -> OverlayLayout {
    OverlayLayout::new(
        overlay,
        width,
        height,
        context,
        OverlayLanguage::English,
        &monospaced,
    )
}

pub fn text_block(
    text: &str,
    anchor: OverlayAnchor,
    margin_x: f64,
    margin_y: f64,
    size: f64,
) -> OverlayBlock {
    OverlayBlock::new(
        OverlayPlacement::new(anchor, OverlayReference::Image, margin_x, margin_y, size),
        OverlayContent::Text(OverlayText::with_text(text)),
    )
}

/// The default block of the Swift tests: bottom leading, margins 2, size 3.
pub fn plain_block(text: &str) -> OverlayBlock {
    text_block(text, OverlayAnchor::BottomLeading, 2.0, 2.0, 3.0)
}

/// Draws a solid block instead of glyphs: premultiplied color at the given alpha, so the blending is what is tested.
pub struct ColorRasterizer {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl ColorRasterizer {
    pub fn white(alpha: f32) -> ColorRasterizer {
        ColorRasterizer {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha,
        }
    }
}

impl OverlayTextRasterizer for ColorRasterizer {
    fn width_of(&self, line: &str, text: &OverlayText, font_size: f64) -> f64 {
        monospaced(line, text, font_size)
    }

    fn render(&self, request: &OverlayTextRequest) -> OverlayBitmap {
        let width = request.block_width.ceil() as usize + 2 * request.padding;
        let height = request.block_height.ceil() as usize + 2 * request.padding;
        let mut pixels = vec![0.0f32; width * height * 4];
        for row in request.padding..height - request.padding {
            for column in request.padding..width - request.padding {
                let index = (row * width + column) * 4;
                pixels[index] = self.red * self.alpha;
                pixels[index + 1] = self.green * self.alpha;
                pixels[index + 2] = self.blue * self.alpha;
                pixels[index + 3] = self.alpha;
            }
        }
        OverlayBitmap::new(width, height, pixels).unwrap()
    }

    fn unavailable_font_families(&self, _overlay: &Overlay) -> Vec<String> {
        Vec::new()
    }
}

/// A rasterizer whose bitmap has `extra_columns` more room on the left and `extra_rows` more on top than the padding, like one
/// whose glyphs reach beyond the block, with one opaque white pixel exactly at the block's top-left corner.
pub struct ShiftedRasterizer {
    pub extra_columns: usize,
    pub extra_rows: usize,
}

impl OverlayTextRasterizer for ShiftedRasterizer {
    fn width_of(&self, line: &str, text: &OverlayText, font_size: f64) -> f64 {
        monospaced(line, text, font_size)
    }

    fn render(&self, request: &OverlayTextRequest) -> OverlayBitmap {
        let leading = request.padding + self.extra_columns;
        let top = request.padding + self.extra_rows;
        let width = request.block_width.ceil() as usize + leading + request.padding;
        let height = request.block_height.ceil() as usize + top + request.padding;
        let mut pixels = vec![0.0f32; width * height * 4];
        for channel in 0..4 {
            pixels[(top * width + leading) * 4 + channel] = 1.0;
        }
        OverlayBitmap::new(width, height, pixels)
            .unwrap()
            .with_block_origin(top, leading)
    }

    fn unavailable_font_families(&self, _overlay: &Overlay) -> Vec<String> {
        Vec::new()
    }
}
