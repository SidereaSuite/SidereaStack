//! Swift: `OverlayLayout.swift`. The arithmetic of an overlay: output size and one pixel rectangle per block, for a picture of a
//! given size. The same overlay gives the same relative layout at any size because every length is a percentage of the image
//! height. The width of a text line is the rasterizer's to say (`measure`); nothing else here depends on a font.

use uuid::Uuid;

use super::model::{Horizontal, Overlay, OverlayContent, OverlayText, Vertical};
use super::placeholder::{OverlayContext, OverlayLanguage, OverlayPlaceholder};

/// A rectangle in pixels, origin top-left, y down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl OverlayRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> OverlayRect {
        OverlayRect {
            x,
            y,
            width,
            height,
        }
    }
}

/// Where one block lands, in the pixels of the output (border included).
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayBlockFrame {
    pub id: Uuid,
    pub rect: OverlayRect,
    /// Text blocks: the lines after the placeholders are filled and the empty ones dropped. Empty for a logo.
    pub lines: Vec<String>,
    /// Pixels; zero for a logo.
    pub font_size: f64,
    pub line_height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayLayout {
    /// The size of the exported file: the picture plus the border.
    pub canvas_width: usize,
    pub canvas_height: usize,
    /// Where the picture sits in the canvas.
    pub image_rect: OverlayRect,
    /// In the overlay's order. A text block without a line left after the placeholders are filled is not in the list.
    pub frames: Vec<OverlayBlockFrame>,
}

impl OverlayLayout {
    /// `measure(line, text, font_size)` is the width in pixels of `line` set in the font `text` names at `font_size` pixels.
    pub fn new(
        overlay: &Overlay,
        image_width: usize,
        image_height: usize,
        context: &OverlayContext,
        language: OverlayLanguage,
        measure: &dyn Fn(&str, &OverlayText, f64) -> f64,
    ) -> OverlayLayout {
        let height = image_height as f64;
        let pixels = |percent: f64| percent / 100.0 * height;

        let border = overlay.border_pixels(image_height);
        let (canvas_width, canvas_height) = overlay.canvas_size(image_width, image_height);
        let image_rect = OverlayRect::new(
            border.leading as f64,
            border.top as f64,
            image_width as f64,
            height,
        );

        let mut frames = Vec::new();
        for block in &overlay.blocks {
            let placement = &block.placement;
            let size = pixels(placement.size);
            let mut lines = Vec::new();
            let (mut font_size, mut line_height) = (0.0, 0.0);
            let (block_width, block_height);

            match &block.content {
                OverlayContent::Text(text) => {
                    lines = OverlayPlaceholder::resolve(&text.text, context, language);
                    if lines.is_empty() {
                        continue;
                    }
                    font_size = size;
                    line_height = size * text.line_spacing;
                    block_width = lines
                        .iter()
                        .map(|line| measure(line, text, size))
                        .fold(0.0, f64::max);
                    block_height = line_height * lines.len() as f64;
                }
                OverlayContent::Logo(logo) => {
                    block_height = size;
                    block_width = size * logo.aspect_ratio;
                }
            }

            // The area the anchor grid spans: the picture, or the whole output including the border.
            let area = match placement.reference {
                super::model::OverlayReference::Image => image_rect,
                super::model::OverlayReference::Canvas => {
                    OverlayRect::new(0.0, 0.0, canvas_width as f64, canvas_height as f64)
                }
            };
            let margin_x = pixels(placement.margin_x);
            let margin_y = pixels(placement.margin_y);
            let x = match placement.anchor.horizontal() {
                Horizontal::Leading => area.x + margin_x,
                Horizontal::Center => area.x + (area.width - block_width) / 2.0 + margin_x,
                Horizontal::Trailing => area.x + area.width - block_width - margin_x,
            };
            let y = match placement.anchor.vertical() {
                Vertical::Top => area.y + margin_y,
                Vertical::Center => area.y + (area.height - block_height) / 2.0 + margin_y,
                Vertical::Bottom => area.y + area.height - block_height - margin_y,
            };

            frames.push(OverlayBlockFrame {
                id: block.id,
                rect: OverlayRect::new(x, y, block_width, block_height),
                lines,
                font_size,
                line_height,
            });
        }
        OverlayLayout {
            canvas_width,
            canvas_height,
            image_rect,
            frames,
        }
    }
}
