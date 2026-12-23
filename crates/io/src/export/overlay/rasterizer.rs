//! Swift: `SidereaIOApple/CoreTextOverlayRasterizer.swift`. Draws the text blocks of an export overlay in pure Rust, the same on
//! every platform: the bundled IBM Plex Sans (OFL) is shaped by harfrust (the maintained successor of rustybuzz) (kerning and ligatures, like Core Text) and its outlines
//! are rasterized with exact-area coverage at fractional positions (no hinting, no font smoothing, like the Swift setup:
//! anti-aliased, subpixel positioned, no LCD thickening). The shadow and the outline of the text style are made from the coverage:
//! the outline is the glyph shape grown by its width, the shadow the shape moved and blurred with a Gaussian of sigma = blur / 2.
//!
//! Swift offers every installed font family; the bundled font is the only one here. A style naming "bold" takes the bold face,
//! any other family or style is drawn in the regular face and reported by `unavailable_font_families`.

use ab_glyph_rasterizer::{Point, Rasterizer, point};
use harfrust::font::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use harfrust::{Buffer, Font, GlyphId, ShapeOptions, ShaperFont};

use super::compositor::{OverlayBitmap, OverlayTextRasterizer, OverlayTextRequest};
use super::model::{
    BUNDLED_FONT_FAMILY, Overlay, OverlayColor, OverlayContent, OverlayText, OverlayTextAlignment,
};

/// The bundled font files (IBM Plex Sans, SIL Open Font License 1.1, the licence text is next to them).
pub const PLEX_SANS_REGULAR: &[u8] = include_bytes!("fonts/IBMPlexSans-Regular.ttf");
pub const PLEX_SANS_BOLD: &[u8] = include_bytes!("fonts/IBMPlexSans-Bold.ttf");

/// The overlay text rasterizer of the Rust core.
pub struct BundledFontRasterizer {
    regular: Font,
    bold: Font,
}

impl Default for BundledFontRasterizer {
    fn default() -> BundledFontRasterizer {
        BundledFontRasterizer::new()
    }
}

/// One glyph of a shaped line: its id and where its origin lies, in pixels, from the line's start (x right, y up).
struct PlacedGlyph {
    id: GlyphId,
    x: f64,
    y: f64,
}

struct ShapedLine {
    glyphs: Vec<PlacedGlyph>,
    /// The typographic width: the sum of the advances.
    width: f64,
}

/// A box in pixels, y up from the baseline.
#[derive(Clone, Copy)]
struct Ink {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl BundledFontRasterizer {
    pub fn new() -> BundledFontRasterizer {
        BundledFontRasterizer {
            // The files are part of the binary and valid.
            regular: Font::new(PLEX_SANS_REGULAR, 0).expect("bundled regular font"),
            bold: Font::new(PLEX_SANS_BOLD, 0).expect("bundled bold font"),
        }
    }

    fn face(&self, text: &OverlayText) -> &Font {
        if text.font_style.to_lowercase().contains("bold") {
            &self.bold
        } else {
            &self.regular
        }
    }

    fn shape(face: &Font, line: &str, size: f64) -> ShapedLine {
        let scale = size / f64::from(face.units_per_em());
        let mut buffer = Buffer::new();
        buffer.push_str(line);
        buffer.guess_segment_properties();
        let shaper_font = ShaperFont::new(face);
        let mut glyphs = Vec::new();
        let mut pen = 0.0f64;
        // A line the shaper refuses (it cannot happen for the bundled fonts) is drawn as empty.
        if harfrust::shape(&shaper_font, &mut buffer, ShapeOptions::new()).is_ok() {
            let (infos, positions) = (buffer.glyph_infos(), buffer.glyph_positions());
            glyphs.reserve(infos.len());
            for (info, position) in infos.iter().zip(positions) {
                glyphs.push(PlacedGlyph {
                    id: GlyphId::new(info.glyph_id),
                    x: pen + f64::from(position.x_offset) * scale,
                    y: f64::from(position.y_offset) * scale,
                });
                pen += f64::from(position.x_advance) * scale;
            }
        }
        ShapedLine { glyphs, width: pen }
    }

    /// The box of the ink of a line, relative to the line's origin and baseline; `None` for a line without any.
    fn ink(face: &Font, line: &ShapedLine, size: f64) -> Option<Ink> {
        let scale = size / f64::from(face.units_per_em());
        let mut result: Option<Ink> = None;
        for glyph in &line.glyphs {
            // The extents are a bearing and a size, y counted upward from the top edge.
            let Some(bounds) = face.glyph_metrics().extents(glyph.id) else {
                continue;
            };
            if bounds.width <= 0.0 && bounds.height <= 0.0 {
                continue;
            }
            let found = Ink {
                min_x: glyph.x + f64::from(bounds.x_bearing) * scale,
                max_x: glyph.x + f64::from(bounds.x_bearing + bounds.width) * scale,
                min_y: glyph.y + f64::from(bounds.y_bearing - bounds.height) * scale,
                max_y: glyph.y + f64::from(bounds.y_bearing) * scale,
            };
            result = Some(match result {
                None => found,
                Some(ink) => Ink {
                    min_x: ink.min_x.min(found.min_x),
                    max_x: ink.max_x.max(found.max_x),
                    min_y: ink.min_y.min(found.min_y),
                    max_y: ink.max_y.max(found.max_y),
                },
            });
        }
        result
    }

    /// Ascent and descent in pixels (both positive): the typographic line when the font asks for it, else `hhea`.
    fn ascent_descent(face: &Font, size: f64) -> (f64, f64) {
        let scale = size / f64::from(face.units_per_em());
        let metrics = face.metrics();
        let line = if metrics.use_typo_metrics {
            metrics.typo_line.or(metrics.hhea_line)
        } else {
            metrics.hhea_line
        };
        let (ascender, descender) = line.map_or((0.0, 0.0), |line| {
            (line.ascender.to_f32(), line.descender.to_f32())
        });
        (f64::from(ascender) * scale, -f64::from(descender) * scale)
    }

    /// Where a line starts inside the block, by the text's alignment; the typographic width decides, not the ink.
    fn line_offset(width: f64, request: &OverlayTextRequest) -> f64 {
        match request.text.alignment {
            OverlayTextAlignment::Leading => 0.0,
            OverlayTextAlignment::Center => (request.block_width - width) / 2.0,
            OverlayTextAlignment::Trailing => request.block_width - width,
        }
    }

    /// The baseline of line `index`, in pixels from the top of the block.
    fn baseline(index: usize, request: &OverlayTextRequest, ascent: f64, descent: f64) -> f64 {
        index as f64 * request.line_height
            + (request.line_height - (ascent + descent)) / 2.0
            + ascent
    }
}

impl OverlayTextRasterizer for BundledFontRasterizer {
    fn width_of(&self, line: &str, text: &OverlayText, font_size: f64) -> f64 {
        Self::shape(self.face(text), line, font_size).width
    }

    fn unavailable_font_families(&self, overlay: &Overlay) -> Vec<String> {
        let mut missing: Vec<String> = Vec::new();
        for block in &overlay.blocks {
            if let OverlayContent::Text(text) = &block.content
                && !text.font_family.eq_ignore_ascii_case(BUNDLED_FONT_FAMILY)
                && !missing.contains(&text.font_family)
            {
                missing.push(text.font_family.clone());
            }
        }
        missing
    }

    fn render(&self, request: &OverlayTextRequest) -> OverlayBitmap {
        let face = self.face(&request.text);
        let size = request.font_size;
        let (ascent, descent) = Self::ascent_descent(face, size);
        let shaped: Vec<ShapedLine> = request
            .lines
            .iter()
            .map(|line| Self::shape(face, line, size))
            .collect();

        // Glyphs may leave the block: the bitmap gets the room beyond the padding, and the block starts inside it.
        let (mut above, mut below, mut left, mut right) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for (index, line) in shaped.iter().enumerate() {
            let Some(ink) = Self::ink(face, line, size) else {
                continue;
            };
            let baseline = Self::baseline(index, request, ascent, descent);
            above = above.max(-(baseline - ink.max_y));
            below = below.max(baseline - ink.min_y - request.block_height);
            let offset = Self::line_offset(line.width, request);
            left = left.max(-(offset + ink.min_x));
            right = right.max(offset + ink.max_x - request.block_width);
        }
        let ceil = |value: f64| value.max(0.0).ceil().min(4096.0) as usize;
        let (overhang, leading_room, trailing_room) =
            (ceil(above.max(below)), ceil(left), ceil(right));
        let top_row = request.padding + overhang;
        let leading_column = request.padding + leading_room;
        let width =
            (ceil(request.block_width) + 2 * request.padding + leading_room + trailing_room).max(1);
        let height = (ceil(request.block_height) + 2 * top_row).max(1);

        // Coverage of the glyphs of every line.
        let mut rasterizer = Rasterizer::new(width, height);
        let outlines = face.outline_glyphs();
        for (index, line) in shaped.iter().enumerate() {
            let origin_x = leading_column as f64 + Self::line_offset(line.width, request);
            let baseline = top_row as f64 + Self::baseline(index, request, ascent, descent);
            let scale = size / f64::from(face.units_per_em());
            for glyph in &line.glyphs {
                let Some(outline) = outlines.get(glyph.id) else {
                    continue;
                };
                let mut pen = GlyphPath::new(
                    &mut rasterizer,
                    (origin_x + glyph.x) as f32,
                    (baseline - glyph.y) as f32,
                    scale as f32,
                );
                // Unscaled (font units): `GlyphPath` applies the scale. A glyph that cannot be drawn stays blank.
                let _ = outline.draw(&DrawOptions::new(), DrawMemory::Scratch, &mut pen);
            }
        }
        let mut fill = vec![0.0f32; width * height];
        // The accumulation of the rasterizer leaves float noise (about 1e-7) beside the glyphs; no ink is below a thousandth.
        rasterizer.for_each_pixel(|index, coverage| {
            fill[index] = if coverage < 1e-3 { 0.0 } else { coverage };
        });

        let unit = request.pixels_per_percent;
        let mut bitmap = vec![0.0f32; width * height * 4];

        // The shape that casts the shadow: the glyphs, grown by the outline when there is one.
        let outline_radius = request
            .text
            .outline
            .map_or(0.0, |outline| (outline.width * unit).max(0.0));
        let grown = (outline_radius > 0.0).then(|| grown_by(&fill, width, height, outline_radius));

        if let Some(shadow) = &request.text.shadow {
            let source = grown.as_deref().unwrap_or(&fill);
            let shifted = shifted(
                source,
                width,
                height,
                shadow.offset_x * unit,
                shadow.offset_y * unit,
            );
            let blurred = blurred(&shifted, width, height, shadow.blur * unit / 2.0);
            paint(&mut bitmap, &blurred, &shadow.color);
        }
        if let (Some(outline), Some(grown)) = (&request.text.outline, &grown) {
            paint(&mut bitmap, grown, &outline.color);
        }
        paint(&mut bitmap, &fill, &request.text.color);

        // The size is at least 1 x 1 plus the padding by construction, and `bitmap` holds exactly that many pixels.
        OverlayBitmap::new(width, height, bitmap)
            .expect("bitmap size")
            .with_block_origin(top_row, leading_column)
    }
}

/// Feeds a glyph outline (font units, y up) to the coverage rasterizer (pixels, y down) at the glyph's position.
struct GlyphPath<'a> {
    rasterizer: &'a mut Rasterizer,
    x: f32,
    y: f32,
    scale: f32,
    start: Point,
    current: Point,
}

impl<'a> GlyphPath<'a> {
    fn new(rasterizer: &'a mut Rasterizer, x: f32, y: f32, scale: f32) -> GlyphPath<'a> {
        GlyphPath {
            rasterizer,
            x,
            y,
            scale,
            start: point(0.0, 0.0),
            current: point(0.0, 0.0),
        }
    }

    fn map(&self, x: f32, y: f32) -> Point {
        point(self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl PathSink for GlyphPath<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.map(x, y);
        self.current = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.map(x, y);
        self.rasterizer.draw_line(self.current, to);
        self.current = to;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (control, to) = (self.map(x1, y1), self.map(x, y));
        self.rasterizer.draw_quad(self.current, control, to);
        self.current = to;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (first, second, to) = (self.map(x1, y1), self.map(x2, y2), self.map(x, y));
        self.rasterizer.draw_cubic(self.current, first, second, to);
        self.current = to;
    }

    fn close(&mut self) {
        self.rasterizer.draw_line(self.current, self.start);
        self.current = self.start;
    }
}

/// `coverage` grown by `radius` pixels: each pixel is the largest coverage within the radius, the pixels at the rim weighted by
/// how much of them the disc covers (round joins, anti-aliased edge).
fn grown_by(coverage: &[f32], width: usize, height: usize, radius: f64) -> Vec<f32> {
    let reach = (radius + 0.5).ceil() as i64;
    let mut offsets: Vec<(i64, i64, f32)> = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let weight = (radius + 0.5 - ((dx * dx + dy * dy) as f64).sqrt()).clamp(0.0, 1.0);
            if weight > 0.0 {
                offsets.push((dx, dy, weight as f32));
            }
        }
    }
    let mut result = vec![0.0f32; coverage.len()];
    // Scatter from the pixels that have ink: the glyphs fill a small part of the bitmap.
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            let value = coverage[y as usize * width + x as usize];
            if value <= 0.0 {
                continue;
            }
            for &(dx, dy, weight) in &offsets {
                let (tx, ty) = (x + dx, y + dy);
                if tx < 0 || ty < 0 || tx >= width as i64 || ty >= height as i64 {
                    continue;
                }
                let target = &mut result[ty as usize * width + tx as usize];
                *target = target.max(value * weight);
            }
        }
    }
    result
}

/// `coverage` moved right by `dx` and down by `dy` pixels (bilinear for a fractional offset).
fn shifted(coverage: &[f32], width: usize, height: usize, dx: f64, dy: f64) -> Vec<f32> {
    if dx == 0.0 && dy == 0.0 {
        return coverage.to_vec();
    }
    let (ix, iy) = (dx.floor(), dy.floor());
    let (fx, fy) = ((dx - ix) as f32, (dy - iy) as f32);
    let (ix, iy) = (ix as i64, iy as i64);
    let at = |x: i64, y: i64| -> f32 {
        if x < 0 || y < 0 || x >= width as i64 || y >= height as i64 {
            0.0
        } else {
            coverage[y as usize * width + x as usize]
        }
    };
    let mut result = vec![0.0f32; coverage.len()];
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            // The output pixel (x, y) shows the source pixel (x - dx, y - dy).
            let (sx, sy) = (x - ix, y - iy);
            let value = at(sx, sy) * (1.0 - fx) * (1.0 - fy)
                + at(sx - 1, sy) * fx * (1.0 - fy)
                + at(sx, sy - 1) * (1.0 - fx) * fy
                + at(sx - 1, sy - 1) * fx * fy;
            result[y as usize * width + x as usize] = value;
        }
    }
    result
}

/// `coverage` blurred with a Gaussian of standard deviation `sigma` pixels.
fn blurred(coverage: &[f32], width: usize, height: usize, sigma: f64) -> Vec<f32> {
    if sigma.is_nan() || sigma < 0.05 {
        return coverage.to_vec();
    }
    let radius = (3.0 * sigma).ceil() as i64;
    let mut kernel: Vec<f32> = (-radius..=radius)
        .map(|i| (-((i * i) as f64) / (2.0 * sigma * sigma)).exp() as f32)
        .collect();
    let sum: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|weight| *weight /= sum);

    let mut horizontal = vec![0.0f32; coverage.len()];
    for y in 0..height {
        for x in 0..width as i64 {
            let mut total = 0.0f32;
            for (k, weight) in kernel.iter().enumerate() {
                let source = x + k as i64 - radius;
                if source >= 0 && source < width as i64 {
                    total += coverage[y * width + source as usize] * weight;
                }
            }
            horizontal[y * width + x as usize] = total;
        }
    }
    let mut result = vec![0.0f32; coverage.len()];
    for y in 0..height as i64 {
        for x in 0..width {
            let mut total = 0.0f32;
            for (k, weight) in kernel.iter().enumerate() {
                let source = y + k as i64 - radius;
                if source >= 0 && source < height as i64 {
                    total += horizontal[source as usize * width + x] * weight;
                }
            }
            result[y as usize * width + x] = total;
        }
    }
    result
}

/// Source-over of `color` (sRGB, with its alpha) through `coverage` onto the premultiplied RGBA bitmap.
fn paint(bitmap: &mut [f32], coverage: &[f32], color: &OverlayColor) {
    let component = |value: f64| {
        if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 1.0) as f32
        }
    };
    let (red, green, blue, alpha) = (
        component(color.red),
        component(color.green),
        component(color.blue),
        component(color.alpha),
    );
    for (pixel, &covered) in bitmap.as_chunks_mut::<4>().0.iter_mut().zip(coverage) {
        let source = covered.clamp(0.0, 1.0) * alpha;
        if source <= 0.0 {
            continue;
        }
        let keep = 1.0 - source;
        pixel[0] = red * source + pixel[0] * keep;
        pixel[1] = green * source + pixel[1] * keep;
        pixel[2] = blue * source + pixel[2] * keep;
        pixel[3] = source + pixel[3] * keep;
    }
}
