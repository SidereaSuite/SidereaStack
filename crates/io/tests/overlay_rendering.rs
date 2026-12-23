//! Port of `OverlayRenderingTests` (SidereaIOApple, SIDEREA-172/175): the text of an overlay drawn by the Rust rasterizer in the
//! bundled IBM Plex Sans. Swift tests Helvetica with hand values read from the font file; here the hand values are those of
//! `IBMPlexSans-Regular.ttf` / `-Bold.ttf`, read once with fontTools (units per em 1000): hhea ascent 1025, descent -275; "H"
//! advance 707, xMin 93, xMax 614, yMin 0; "î" (Regular) advance 250, xMin -35, xMax 287; "î" (Bold) advance 286, xMin -50, xMax 338.

mod common;
mod overlay_support;

use common::TempDir;
use stack_core::ImageBuffer;
use stack_io::ImageFormatRegistry;
use stack_io::export::overlay::{
    BundledFontRasterizer, Overlay, OverlayAnchor, OverlayBlock, OverlayBlockFrame, OverlayBorder,
    OverlayColor, OverlayContent, OverlayContext, OverlayLanguage, OverlayLayout, OverlayOutline,
    OverlayPlacement, OverlayReference, OverlayShadow, OverlayText, OverlayTextAlignment,
    OverlayTextRasterizer, OverlayTextRequest, apply,
};
use stack_io::export::{ExportFormat, ExportSettings, ExportWriter};

const UNITS_PER_EM: f64 = 1000.0;
const ASCENT: f64 = 1025.0;
const DESCENT: f64 = 275.0;

struct Style {
    text: String,
    style: &'static str,
    anchor: OverlayAnchor,
    size: f64,
    alignment: OverlayTextAlignment,
    color: OverlayColor,
    shadow: Option<OverlayShadow>,
    outline: Option<OverlayOutline>,
    line_spacing: f64,
    family: &'static str,
}

impl Style {
    fn new(text: &str) -> Style {
        Style {
            text: text.to_string(),
            style: "Regular",
            anchor: OverlayAnchor::BottomLeading,
            size: 10.0,
            alignment: OverlayTextAlignment::Leading,
            color: OverlayColor::WHITE,
            shadow: None,
            outline: None,
            line_spacing: 1.2,
            family: "IBM Plex Sans",
        }
    }

    fn overlay(&self) -> Overlay {
        Overlay::new(
            None,
            vec![OverlayBlock::new(
                OverlayPlacement::new(self.anchor, OverlayReference::Image, 5.0, 5.0, self.size),
                OverlayContent::Text(OverlayText {
                    text: self.text.clone(),
                    font_family: self.family.to_string(),
                    font_style: self.style.to_string(),
                    color: self.color,
                    line_spacing: self.line_spacing,
                    alignment: self.alignment,
                    shadow: self.shadow,
                    outline: self.outline,
                }),
            )],
        )
    }
}

fn render(overlay: &Overlay, width: usize, height: usize, channels: usize) -> ImageBuffer {
    apply(
        overlay,
        &OverlayContext::default(),
        OverlayLanguage::English,
        &BundledFontRasterizer::new(),
        None,
        &ImageBuffer::filled(width, height, channels, 0.0).unwrap(),
    )
}

fn frame_of(overlay: &Overlay, width: usize, height: usize) -> OverlayBlockFrame {
    let rasterizer = BundledFontRasterizer::new();
    OverlayLayout::new(
        overlay,
        width,
        height,
        &OverlayContext::default(),
        OverlayLanguage::English,
        &|line, text, size| rasterizer.width_of(line, text, size),
    )
    .frames
    .remove(0)
}

#[derive(Debug, Clone, Copy)]
struct Box {
    min_x: usize,
    min_y: usize,
    max_x: usize,
    max_y: usize,
}

/// The box around every pixel brighter than 0.02 in the first channel (inside `rows` when given).
fn changed_box(image: &ImageBuffer, rows: Option<std::ops::Range<usize>>) -> Option<Box> {
    let mut found: Option<Box> = None;
    for y in rows.unwrap_or(0..image.height()) {
        for x in 0..image.width() {
            if image.pixels()[y * image.width() + x] > 0.02 {
                found = Some(match found {
                    None => Box {
                        min_x: x,
                        min_y: y,
                        max_x: x,
                        max_y: y,
                    },
                    Some(b) => Box {
                        min_x: b.min_x.min(x),
                        min_y: b.min_y.min(y),
                        max_x: b.max_x.max(x),
                        max_y: b.max_y.max(y),
                    },
                });
            }
        }
    }
    found
}

fn peak(image: &ImageBuffer) -> f32 {
    image.pixels().iter().copied().fold(0.0, f32::max)
}

#[test]
fn text_lands_in_the_rectangle_the_layout_promises() {
    let overlay = Style::new("HELLO").overlay();
    let image = render(&overlay, 600, 300, 3);
    let frame = frame_of(&overlay, 600, 300);
    let found = changed_box(&image, None).expect("ink");
    // Glyph ink stays inside the line box, give or take a pixel of anti-aliasing.
    assert!(found.min_x as f64 >= frame.rect.x - 1.0);
    assert!(found.max_x as f64 <= frame.rect.x + frame.rect.width + 1.0);
    assert!(found.min_y as f64 >= frame.rect.y - 1.0);
    assert!(found.max_y as f64 <= frame.rect.y + frame.rect.height + 1.0);
    // White text on black reaches full white in the glyph bodies.
    assert!(peak(&image) > 0.9);
}

#[test]
fn the_anchor_bottom_leading_holds_at_two_output_sizes() {
    let small = changed_box(&render(&Style::new("HELLO").overlay(), 400, 200, 3), None).unwrap();
    let large = changed_box(&render(&Style::new("HELLO").overlay(), 1600, 800, 3), None).unwrap();
    // Same place relative to the height, within a few percent of it.
    for (a, b) in [
        (small.min_x, large.min_x),
        (small.max_x, large.max_x),
        (small.min_y, large.min_y),
        (small.max_y, large.max_y),
    ] {
        assert!(
            (a as f64 / 200.0 - b as f64 / 800.0).abs() < 0.03,
            "{a} {b}"
        );
    }
    // And in the bottom left corner: left of the middle, below the middle.
    assert!(small.max_x < 200 && small.min_y > 100);
}

#[test]
fn mono_images_get_gray_text() {
    let image = render(&Style::new("HELLO").overlay(), 400, 200, 1);
    assert_eq!(image.channel_count(), 1);
    assert!(peak(&image) > 0.9);
}

#[test]
fn an_outline_and_a_shadow_reach_beyond_the_glyphs() {
    let plain = changed_box(&render(&Style::new("HELLO").overlay(), 800, 400, 3), None).unwrap();
    let mut outlined = Style::new("HELLO");
    outlined.outline = Some(OverlayOutline {
        width: 0.5,
        color: OverlayColor::WHITE,
    });
    let outlined = changed_box(&render(&outlined.overlay(), 800, 400, 3), None).unwrap();
    assert!(outlined.min_x < plain.min_x && outlined.max_y > plain.max_y);
    let mut shadowed = Style::new("HELLO");
    shadowed.shadow = Some(OverlayShadow {
        offset_x: 0.8,
        offset_y: 0.8,
        blur: 0.3,
        color: OverlayColor::WHITE,
    });
    let shadowed = changed_box(&render(&shadowed.overlay(), 800, 400, 3), None).unwrap();
    assert!(shadowed.max_x > plain.max_x && shadowed.max_y > plain.max_y);
}

#[test]
fn a_missing_font_family_is_reported_and_still_drawn() {
    let rasterizer = BundledFontRasterizer::new();
    let mut missing = Style::new("HELLO");
    missing.family = "No Such Font Family 42";
    assert_eq!(
        rasterizer.unavailable_font_families(&missing.overlay()),
        vec!["No Such Font Family 42".to_string()]
    );
    assert!(
        rasterizer
            .unavailable_font_families(&Style::new("HELLO").overlay())
            .is_empty()
    );
    // The family is compared without regard to case.
    let mut lower = Style::new("HELLO");
    lower.family = "ibm plex sans";
    assert!(
        rasterizer
            .unavailable_font_families(&lower.overlay())
            .is_empty()
    );
    // The substitute (the bundled font) still gives readable text.
    assert!(changed_box(&render(&missing.overlay(), 400, 200, 3), None).is_some());
}

#[test]
fn a_style_naming_bold_takes_the_bold_face() {
    let rasterizer = BundledFontRasterizer::new();
    let regular = OverlayText::with_text("Hamburg");
    let mut bold = regular.clone();
    bold.font_style = "Condensed Bold".to_string();
    let (regular_width, bold_width) = (
        rasterizer.width_of("Hamburg", &regular, 100.0),
        rasterizer.width_of("Hamburg", &bold, 100.0),
    );
    assert!(
        bold_width > regular_width + 1.0,
        "{regular_width} {bold_width}"
    );
    // "H" alone: the advances of the files, 707 and 724 units.
    assert!((rasterizer.width_of("H", &regular, 1000.0) - 707.0).abs() < 1e-6);
    assert!((rasterizer.width_of("H", &bold, 1000.0) - 724.0).abs() < 1e-6);
}

#[test]
fn a_family_without_the_named_face_is_not_missing() {
    let mut style = Style::new("x");
    style.style = "No Such Face";
    assert!(
        BundledFontRasterizer::new()
            .unavailable_font_families(&style.overlay())
            .is_empty()
    );
    assert!(changed_box(&render(&style.overlay(), 400, 200, 3), None).is_some());
}

// MARK: Shaping

#[test]
fn the_shaper_kerns_pairs_the_way_the_font_asks() {
    let rasterizer = BundledFontRasterizer::new();
    let text = OverlayText::with_text("");
    let single = |line: &str| rasterizer.width_of(line, &text, 1000.0);
    // "AV" has a kerning pair: the line is shorter than the two advances added up. "AH" has none: exactly their sum.
    assert!(single("AV") < single("A") + single("V") - 10.0);
    assert!((single("AH") - (single("A") + single("H"))).abs() < 1e-6);
}

#[test]
fn width_scales_with_the_font_size() {
    let rasterizer = BundledFontRasterizer::new();
    let text = OverlayText::with_text("");
    let at = |size: f64| rasterizer.width_of("Orion Nebula AV To fi", &text, size);
    assert!((at(200.0) - 2.0 * at(100.0)).abs() < 1e-6);
    assert_eq!(rasterizer.width_of("", &text, 100.0), 0.0);
}

// MARK: Vertical room (SIDEREA-172 review)

#[test]
fn tight_line_spacing_does_not_clip_the_top_or_the_descenders() {
    // Line height 0.8 em is less than ascent + descent (1.3 em); tall accented capitals and the g reach beyond the block.
    let mut tight = Style::new("ÄgÉ");
    tight.anchor = OverlayAnchor::TopLeading;
    tight.size = 20.0;
    tight.line_spacing = 0.8;
    let mut roomy = Style::new("ÄgÉ");
    roomy.anchor = OverlayAnchor::TopLeading;
    roomy.size = 20.0;
    roomy.line_spacing = 2.0;
    let tight_box = changed_box(&render(&tight.overlay(), 1000, 500, 3), None).unwrap();
    let roomy_box = changed_box(&render(&roomy.overlay(), 1000, 500, 3), None).unwrap();
    // The ink of the same glyphs is as tall with little room as with plenty of it.
    let height = |b: Box| b.max_y as i64 - b.min_y as i64;
    assert!((height(tight_box) - height(roomy_box)).abs() <= 1);
    // And it really reaches above and below the block rectangle, so the bitmap had to be taller than the block.
    let frame = frame_of(&tight.overlay(), 1000, 500);
    assert!((tight_box.min_y as f64) < frame.rect.y - 1.0);
    assert!(tight_box.max_y as f64 > frame.rect.y + frame.rect.height + 1.0);
}

#[test]
fn the_baseline_stays_where_the_line_height_puts_it() {
    for line_spacing in [0.8, 1.2, 2.0] {
        // "H" has no descender: the bottom of its ink is the baseline, which sits at the block top plus half of the line
        // height's surplus over ascent + descent, plus the ascent.
        let mut style = Style::new("H");
        style.anchor = OverlayAnchor::TopLeading;
        style.size = 20.0;
        style.line_spacing = line_spacing;
        let overlay = style.overlay();
        let frame = frame_of(&overlay, 1000, 500);
        let ascent = ASCENT / UNITS_PER_EM * frame.font_size;
        let descent = DESCENT / UNITS_PER_EM * frame.font_size;
        let baseline = frame.rect.y + (frame.line_height - (ascent + descent)) / 2.0 + ascent;
        let found = changed_box(&render(&overlay, 1000, 500, 3), None).unwrap();
        // The last ink row is the one just above the baseline.
        assert!(
            ((found.max_y + 1) as f64 - baseline).abs() <= 1.0,
            "{line_spacing}: {} vs {baseline}",
            found.max_y + 1
        );
    }
}

#[test]
fn a_larger_line_height_moves_the_baseline_by_half_the_difference() {
    // No font metric needed: the baseline of a single line sits half a line-height surplus lower for every pixel the line grows.
    let mut baselines: Vec<(f64, usize)> = Vec::new();
    for line_spacing in [0.8, 1.2, 2.0] {
        let mut style = Style::new("H");
        style.anchor = OverlayAnchor::TopLeading;
        style.size = 20.0;
        style.line_spacing = line_spacing;
        let overlay = style.overlay();
        let frame = frame_of(&overlay, 1000, 500);
        let found = changed_box(&render(&overlay, 1000, 500, 3), None).unwrap();
        baselines.push((frame.line_height, found.max_y));
    }
    for later in &baselines[1..] {
        let moved = later.1 as f64 - baselines[0].1 as f64;
        assert!((moved - (later.0 - baselines[0].0) / 2.0).abs() <= 1.0);
    }
    // The three line heights differ by tens of pixels, so a baseline that ignores them would fail above.
    assert!(baselines[2].1 - baselines[0].1 > 40);
}

#[test]
fn the_text_starts_at_the_left_side_bearing_of_its_first_glyph() {
    let mut style = Style::new("H");
    style.anchor = OverlayAnchor::TopLeading;
    style.size = 20.0;
    let overlay = style.overlay();
    let frame = frame_of(&overlay, 1000, 500);
    let found = changed_box(&render(&overlay, 1000, 500, 3), None).unwrap();
    // The ink of the "H" stem starts 93 / 1000 em right of the block edge.
    let expected = frame.rect.x + 93.0 / UNITS_PER_EM * frame.font_size;
    assert!((found.min_x as f64 - expected).abs() <= 1.0);
}

// MARK: Alignment of lines of different length

#[test]
fn lines_of_different_length_are_aligned_within_the_block() {
    for alignment in [OverlayTextAlignment::Center, OverlayTextAlignment::Trailing] {
        // Line spacing 1.5: the two lines' ink bands are well apart, so every row belongs to exactly one line.
        let mut style = Style::new("HHHHH\nHH");
        style.anchor = OverlayAnchor::TopLeading;
        style.size = 20.0;
        style.alignment = alignment;
        style.line_spacing = 1.5;
        let overlay = style.overlay();
        let frame = frame_of(&overlay, 1000, 800);
        let image = render(&overlay, 1000, 800, 3);
        let (top, line_height) = (frame.rect.y as usize, frame.line_height as usize);
        let first = changed_box(&image, Some(top..top + line_height)).unwrap();
        let second = changed_box(&image, Some(top + line_height..top + 2 * line_height)).unwrap();
        // The lines really differ: five H against two.
        assert!(first.max_x - first.min_x > second.max_x - second.min_x + 100);
        let centre = frame.rect.x + frame.rect.width / 2.0;
        if alignment == OverlayTextAlignment::Trailing {
            assert!((first.max_x as i64 - second.max_x as i64).abs() <= 1);
            // The ink ends the right side bearing of the "H" (707 - 614 units) before the block edge.
            let expected =
                frame.rect.x + frame.rect.width - (707.0 - 614.0) / UNITS_PER_EM * frame.font_size;
            assert!(((first.max_x + 1) as f64 - expected).abs() <= 1.0);
        } else {
            for found in [first, second] {
                assert!(((found.min_x + found.max_x + 1) as f64 / 2.0 - centre).abs() <= 1.0);
            }
        }
    }
}

// MARK: Horizontal room (SIDEREA-172 review)

fn bitmap_request(
    string: &str,
    style: &str,
    alignment: OverlayTextAlignment,
) -> OverlayTextRequest {
    let rasterizer = BundledFontRasterizer::new();
    let text = OverlayText {
        text: string.to_string(),
        font_style: style.to_string(),
        alignment,
        ..OverlayText::default()
    };
    let lines: Vec<String> = string.split('\n').map(str::to_string).collect();
    let width = lines
        .iter()
        .map(|line| rasterizer.width_of(line, &text, 100.0))
        .fold(0.0, f64::max);
    OverlayTextRequest {
        text,
        font_size: 100.0,
        line_height: 120.0,
        block_width: width,
        block_height: 120.0 * lines.len() as f64,
        lines,
        padding: 1,
        pixels_per_percent: 4.0,
    }
}

#[test]
fn no_ink_touches_the_left_or_right_edge_of_the_text_bitmap() {
    for (string, alignment) in [
        ("îH", OverlayTextAlignment::Leading),
        ("HHHHH\nîîî", OverlayTextAlignment::Trailing),
    ] {
        let bitmap =
            BundledFontRasterizer::new().render(&bitmap_request(string, "Bold", alignment));
        let (width, height) = (bitmap.width(), bitmap.height());
        let left = (0..height).filter(|row| bitmap.pixels()[(row * width) * 4 + 3] > 0.0);
        let right =
            (0..height).filter(|row| bitmap.pixels()[(row * width + width - 1) * 4 + 3] > 0.0);
        assert_eq!(left.count(), 0, "ink in the first column of {string:?}");
        assert_eq!(right.count(), 0, "ink in the last column of {string:?}");
        // The block itself starts where the bitmap says: the typographic position of the text does not move with the room. The
        // bold "î" reaches 50/1000 em = 5 px left of the block at 100 px, so the block starts at padding 1 + 5 = 6 (± 1); the
        // trailing case ends with "î" and starts with "H", whose left side bearing is positive: it keeps the padding.
        if alignment == OverlayTextAlignment::Leading {
            let column = bitmap.block_leading_column.expect("block column");
            assert!((5..=7).contains(&column), "block starts at column {column}");
        } else {
            assert_eq!(bitmap.block_leading_column.unwrap_or(1), 1);
        }
    }
}

#[test]
fn ink_beyond_the_advance_width_arrives_at_the_trailing_end() {
    // The last "î" of the line reaches 287 - 250 units beyond its advance, so beyond the block's right edge.
    let mut style = Style::new("HHHHH\nîîî");
    style.anchor = OverlayAnchor::TopLeading;
    style.size = 20.0;
    style.alignment = OverlayTextAlignment::Trailing;
    style.line_spacing = 1.5;
    let overlay = style.overlay();
    let frame = frame_of(&overlay, 1000, 800);
    let (top, line_height) = (frame.rect.y as usize, frame.line_height as usize);
    let found = changed_box(
        &render(&overlay, 1000, 800, 3),
        Some(top + line_height..top + 2 * line_height),
    )
    .unwrap();
    let expected =
        frame.rect.x + frame.rect.width + (287.0 - 250.0) / UNITS_PER_EM * frame.font_size;
    assert!(((found.max_x + 1) as f64 - expected).abs() <= 1.0);
}

#[test]
fn a_negative_left_side_bearing_arrives_at_the_leading_start() {
    // The "î" starts 35 units left of the block's left edge.
    let mut style = Style::new("îH");
    style.anchor = OverlayAnchor::TopLeading;
    style.size = 20.0;
    let overlay = style.overlay();
    let frame = frame_of(&overlay, 1000, 500);
    let found = changed_box(&render(&overlay, 1000, 500, 3), None).unwrap();
    let expected = frame.rect.x - 35.0 / UNITS_PER_EM * frame.font_size;
    assert!(
        (found.min_x as f64 - expected).abs() <= 1.0,
        "{} vs {expected}",
        found.min_x
    );
}

// MARK: Outline and shadow together (SIDEREA-172 review)

#[test]
fn the_shadow_of_the_outlined_text_does_not_darken_the_outline() {
    // Red outline 1 % of the height (4 px) around a white "I", a black opaque shadow 0.8 % (3.2 px) to the right. The shadow
    // belongs behind the whole text, so the outline right of the stem keeps its color; drawn over the outline it turned black.
    let mut style = Style::new("I");
    style.anchor = OverlayAnchor::TopLeading;
    style.size = 25.0;
    style.shadow = Some(OverlayShadow {
        offset_x: 0.8,
        offset_y: 0.0,
        blur: 0.0,
        color: OverlayColor::BLACK,
    });
    style.outline = Some(OverlayOutline {
        width: 1.0,
        color: OverlayColor::rgb(1.0, 0.0, 0.0),
    });
    let image = render(&style.overlay(), 800, 400, 3);
    let found = changed_box(&image, None).unwrap();
    let row = (found.min_y + found.max_y) / 2;
    // The stem: white pixels (green channel) in the middle row; its right edge is where the white ends.
    let plane = image.pixels_per_channel();
    let edge = (0..image.width())
        .filter(|x| image.pixels()[plane + row * image.width() + x] > 0.9)
        .max()
        .expect("a white stem");
    // Two pixels right of the edge lies inside the 4 px outline and inside the 3.2 px the shadow is shifted: pure red on black.
    let x = edge + 2;
    assert!((image.pixels()[row * image.width() + x] - 1.0).abs() < 0.02);
    assert!(image.pixels()[plane + row * image.width() + x] < 0.02);
    assert!(image.pixels()[2 * plane + row * image.width() + x] < 0.02);
}

#[test]
fn the_shadow_follows_the_outline_not_only_the_glyphs() {
    // Blue sharp shadow 0.8 % (3.2 px) to the right of a white "I" with a red outline of 1 % (4 px): the shadow is cast by
    // glyph and outline together, so it reaches 4 + 3.2 px beyond the stem and shows 6 px out, but not 9 px out.
    let mut style = Style::new("I");
    style.anchor = OverlayAnchor::TopLeading;
    style.size = 25.0;
    style.shadow = Some(OverlayShadow {
        offset_x: 0.8,
        offset_y: 0.0,
        blur: 0.0,
        color: OverlayColor::rgb(0.0, 0.0, 1.0),
    });
    style.outline = Some(OverlayOutline {
        width: 1.0,
        color: OverlayColor::rgb(1.0, 0.0, 0.0),
    });
    let image = render(&style.overlay(), 800, 400, 3);
    let found = changed_box(&image, None).unwrap();
    let row = (found.min_y + found.max_y) / 2;
    let plane = image.pixels_per_channel();
    let edge = (0..image.width())
        .filter(|x| image.pixels()[plane + row * image.width() + x] > 0.9)
        .max()
        .expect("a white stem");
    let blue = |x: usize| image.pixels()[2 * plane + row * image.width() + x];
    assert!(blue(edge + 6) > 0.9, "{}", blue(edge + 6));
    assert!(blue(edge + 9) < 0.05, "{}", blue(edge + 9));
}

#[test]
fn a_shadow_is_blurred_and_an_outline_is_round() {
    let mut style = Style::new("I");
    style.anchor = OverlayAnchor::Center;
    style.size = 25.0;
    style.shadow = Some(OverlayShadow {
        offset_x: 2.0,
        offset_y: 2.0,
        blur: 1.0,
        color: OverlayColor::WHITE,
    });
    let blurred = render(&style.overlay(), 800, 400, 3);
    style.shadow = Some(OverlayShadow {
        blur: 0.0,
        ..style.shadow.unwrap()
    });
    let sharp = render(&style.overlay(), 800, 400, 3);
    // A blur spreads the same amount of light over more pixels, so fewer pixels are at full strength.
    let full = |image: &ImageBuffer| image.pixels().iter().filter(|v| **v > 0.98).count();
    assert!(full(&blurred) < full(&sharp));
    let lit = |image: &ImageBuffer| image.pixels().iter().filter(|v| **v > 0.01).count();
    assert!(lit(&blurred) > lit(&sharp));
}

// MARK: Files

#[test]
fn data_formats_are_written_exactly_as_without_an_overlay() {
    let image = ImageBuffer::filled(64, 48, 3, 0.25).unwrap();
    let overlay = Style::new("HELLO").overlay();
    for format in [
        ExportFormat::Fits32,
        ExportFormat::Xisf32,
        ExportFormat::Tiff32,
    ] {
        let settings = ExportSettings::of(format);
        let writer = ExportWriter;
        let plain = writer
            .encode_with_overlay(
                &image,
                &settings,
                None,
                &OverlayContext::default(),
                OverlayLanguage::English,
            )
            .unwrap();
        let overlaid = writer
            .encode_with_overlay(
                &image,
                &settings,
                Some(&overlay),
                &OverlayContext::default(),
                OverlayLanguage::English,
            )
            .unwrap();
        assert!(plain == overlaid, "{format:?}");
    }
}

#[test]
fn viewing_formats_carry_the_text() {
    let image = ImageBuffer::filled(400, 200, 3, 0.0).unwrap();
    let overlay = Style::new("HELLO").overlay();
    let dir = TempDir::new();
    for format in [
        ExportFormat::Png16,
        ExportFormat::Tiff16,
        ExportFormat::Jpeg8,
    ] {
        let path = dir.path().join(format!("text.{}", format.file_extension()));
        ExportWriter
            .write_with_overlay(
                &image,
                &ExportSettings::of(format),
                Some(&overlay),
                &OverlayContext::default(),
                OverlayLanguage::English,
                &path,
            )
            .unwrap();
        let read = ImageFormatRegistry::standard()
            .reader_for(&path)
            .unwrap()
            .read(&path)
            .unwrap();
        assert!(peak(&read) > 0.8, "{format:?}");
    }
}

#[test]
fn a_border_makes_the_written_file_larger_and_colors_it() {
    let image = ImageBuffer::filled(200, 100, 3, 0.25).unwrap();
    let overlay = Overlay::new(
        Some(OverlayBorder::new(
            OverlayColor::WHITE,
            0.0,
            0.0,
            20.0,
            10.0,
        )),
        Vec::new(),
    );
    let dir = TempDir::new();
    let path = dir.path().join("border.png");
    ExportWriter
        .write_with_overlay(
            &image,
            &ExportSettings::of(ExportFormat::Png16),
            Some(&overlay),
            &OverlayContext::default(),
            OverlayLanguage::English,
            &path,
        )
        .unwrap();
    let read = ImageFormatRegistry::standard()
        .reader_for(&path)
        .unwrap()
        .read(&path)
        .unwrap();
    // 20 % of 100 px below, 10 % to the right.
    assert_eq!((read.width(), read.height()), (210, 120));
    assert!(read.pixels()[119 * 210 + 209] > 0.99);
    assert!((read.pixels()[50 * 210 + 100] - 0.25).abs() < 1e-3);
}
