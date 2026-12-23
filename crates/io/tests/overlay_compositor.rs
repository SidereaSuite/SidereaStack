//! Swift: `OverlayCompositorTests`, the pixel cases of `OverlayBorderTests`, `ExportEstimateOverlayTests` (SIDEREA-254).

mod overlay_support;

use overlay_support::{ColorRasterizer, ShiftedRasterizer, text_block};
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{ImageBuffer, ImageMetadata, SkyCoordinate};
use stack_io::export::estimate_size as estimate;
use stack_io::export::overlay::{
    Overlay, OverlayAnchor, OverlayBorder, OverlayColor, OverlayContext, OverlayLanguage,
    OverlayTextRasterizer, apply, bordered, estimate_with_overlay,
};
use stack_io::export::pixels::{srgb_decode, srgb_encode};
use stack_io::export::{ExportFormat, ExportSettings, ExportSize};

fn overlay() -> Overlay {
    Overlay::new(
        None,
        vec![text_block(
            "abcd",
            OverlayAnchor::TopLeading,
            10.0,
            10.0,
            10.0,
        )],
    )
}

fn compose(
    overlay: &Overlay,
    rasterizer: &dyn OverlayTextRasterizer,
    image: &ImageBuffer,
) -> ImageBuffer {
    apply(
        overlay,
        &OverlayContext::default(),
        OverlayLanguage::English,
        rasterizer,
        None,
        image,
    )
}

fn image(width: usize, height: usize, channels: usize, value: f32) -> ImageBuffer {
    ImageBuffer::filled(width, height, channels, value).unwrap()
}

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() < tolerance
}

#[test]
fn srgb_decoding_inverts_encoding() {
    for step in 0..=20 {
        let value = step as f32 * 0.05;
        assert!(near(srgb_decode(srgb_encode(value)), value, 1e-5));
    }
}

#[test]
fn srgb_decoding_matches_the_standard_at_fixed_points() {
    // IEC 61966-2-1, worked by hand. The ends map to themselves.
    assert_eq!(srgb_decode(0.0), 0.0);
    assert_eq!(srgb_decode(1.0), 1.0);
    // The linear segment ends at 0.04045: 0.04045 / 12.92 = 0.00313080...
    assert!(near(srgb_decode(0.04045), 0.0031308, 1e-7));
    // 0.1 -> (0.155 / 1.055)^2.4 = 0.010023
    assert!(near(srgb_decode(0.1), 0.010023, 1e-6));
    // 0.5: ((0.5 + 0.055) / 1.055)^2.4 = 0.214041
    assert!(near(srgb_decode(0.5), 0.214041, 1e-6));
}

#[test]
fn half_covered_text_blends_on_the_encoded_values() {
    // Black picture, 100 x 100: font 10 px, block 20 x 12 at (10, 10). Half white over black is 0.5 encoded:
    // 0.5 * 1 + 0.5 * 0 = 0.5, stored linear 0.214041 (worked by hand, not taken from the code).
    let result = compose(
        &overlay(),
        &ColorRasterizer::white(0.5),
        &image(100, 100, 3, 0.0),
    );
    let inside = 15 * 100 + 15;
    for channel in 0..3 {
        assert!(near(
            result.pixels()[channel * 10_000 + inside],
            0.214041,
            1e-5
        ));
    }
    // Outside the block nothing changes.
    assert_eq!(result.pixels()[50 * 100 + 50], 0.0);
    assert_eq!(result.pixels()[9 * 100 + 9], 0.0);
}

#[test]
fn a_mono_image_takes_the_luminance_of_the_text_color() {
    // Opaque pure red: encoded 0.2126, stored linear 0.037167. Pure green: 0.7152 -> 0.469940.
    let source = image(100, 100, 1, 0.5);
    let color = |red, green, blue| ColorRasterizer {
        red,
        green,
        blue,
        alpha: 1.0,
    };
    let red = compose(&overlay(), &color(1.0, 0.0, 0.0), &source);
    let green = compose(&overlay(), &color(0.0, 1.0, 0.0), &source);
    assert!(near(red.pixels()[15 * 100 + 15], 0.037167, 1e-5));
    assert!(near(green.pixels()[15 * 100 + 15], 0.469940, 1e-5));
    // The picture outside the block stays as it was.
    assert_eq!(red.pixels()[50 * 100 + 50], 0.5);
}

#[test]
fn a_background_outside_the_valid_range_is_clamped_under_the_text() {
    // Half white: encoded result = 0.5 + 0.5 * encoded(background). NaN and negative backgrounds count as 0 -> 0.214041 linear.
    // A background above 1 counts as 1 -> 1 linear.
    let mut source = image(100, 100, 3, 0.0);
    let plane = 100 * 100;
    let mut set = |x: usize, y: usize, value: f32| {
        for channel in 0..3 {
            source.pixels_mut()[channel * plane + y * 100 + x] = value;
        }
    };
    set(15, 15, f32::NAN);
    set(16, 15, -0.3);
    set(17, 15, 1.7);
    set(50, 50, 1.7);
    let result = compose(&overlay(), &ColorRasterizer::white(0.5), &source);
    for channel in 0..3 {
        let base = channel * plane + 15 * 100;
        assert!(near(result.pixels()[base + 15], 0.214041, 1e-5));
        assert!(near(result.pixels()[base + 16], 0.214041, 1e-5));
        assert!(near(result.pixels()[base + 17], 1.0, 1e-6));
        // Outside the text the value is not touched, not even clamped.
        assert_eq!(result.pixels()[channel * plane + 50 * 100 + 50], 1.7);
    }
}

#[test]
fn fully_covered_text_over_bright_pixels_replaces_them() {
    let result = compose(
        &overlay(),
        &ColorRasterizer::white(1.0),
        &image(100, 100, 1, 0.3),
    );
    assert_eq!(result.pixels()[15 * 100 + 15], 1.0);
    assert_eq!(result.pixels()[50 * 100 + 50], 0.3);
}

#[test]
fn the_block_corner_the_rasterizer_reports_lands_on_the_blocks_place() {
    // 100 x 100 picture, top-leading block with margins 20 % and 30 %: the block starts at (20, 30). The bitmap has 3 more columns
    // and 2 more rows of room than the padding; its one opaque pixel is the block's corner and must land on (20, 30).
    let overlay = Overlay::new(
        None,
        vec![text_block(
            "abcd",
            OverlayAnchor::TopLeading,
            20.0,
            30.0,
            10.0,
        )],
    );
    let result = compose(
        &overlay,
        &ShiftedRasterizer {
            extra_columns: 3,
            extra_rows: 2,
        },
        &image(100, 100, 1, 0.0),
    );
    assert_eq!(result.pixels()[30 * 100 + 20], 1.0);
    assert_eq!(
        result.pixels().iter().filter(|&&value| value > 0.0).count(),
        1
    );
}

#[test]
fn a_block_partly_outside_the_picture_is_clipped() {
    let clipped = Overlay::new(
        None,
        vec![text_block(
            "abcdefgh",
            OverlayAnchor::BottomTrailing,
            -10.0,
            -10.0,
            10.0,
        )],
    );
    let source = image(100, 100, 1, 0.0);
    let result = compose(&clipped, &ColorRasterizer::white(1.0), &source);
    assert_eq!(result.pixels().len(), source.pixels().len());
    assert_eq!(result.pixels()[99 * 100 + 99], 1.0);
}

#[test]
fn only_viewing_formats_take_an_overlay() {
    let supporting: Vec<ExportFormat> = ExportFormat::ALL
        .into_iter()
        .filter(|f| f.supports_overlay())
        .collect();
    assert_eq!(
        supporting,
        [
            ExportFormat::Tiff16,
            ExportFormat::Png16,
            ExportFormat::Jpeg8
        ]
    );
}

#[test]
fn bordered_pictures_keep_the_pixels_in_the_middle_and_fill_the_rest() {
    let mut source = image(4, 2, 3, 0.25);
    source.pixels_mut()[0] = 0.9; // red of the top-left pixel
    let overlay = Overlay::new(
        Some(OverlayBorder::new(
            OverlayColor::rgb(1.0, 0.5, 0.0),
            0.0,
            50.0,
            50.0,
            0.0,
        )),
        vec![],
    );
    let result = bordered(&source, &overlay);
    // Height 2: 50 % = 1 px left and 1 px below: 5 x 3, 15 pixels per channel.
    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (5, 3, 3)
    );
    assert_eq!(result.pixels()[1], 0.9);
    assert_eq!(result.pixels()[5 + 4], 0.25);
    // The border color is sRGB; the buffer holds linear values.
    assert!(
        result.pixels()[0] == 1.0
            && near(result.pixels()[15], srgb_decode(0.5), 1e-6)
            && result.pixels()[30] == 0.0
    );
    assert_eq!(result.pixels()[2 * 5 + 2], 1.0);
}

#[test]
fn a_mono_picture_takes_the_luminance_of_the_border_color() {
    let result = bordered(
        &image(2, 2, 1, 0.1),
        &Overlay::new(Some(OverlayBorder::all(OverlayColor::WHITE, 50.0)), vec![]),
    );
    assert_eq!((result.width(), result.height()), (4, 4));
    assert!(near(result.pixels()[0], 1.0, 1e-5));
    assert_eq!(result.pixels()[4 + 1], 0.1);
}

#[test]
fn a_one_pixel_picture_gets_a_border_only_when_it_rounds_to_a_whole_pixel() {
    let source = image(1, 1, 1, 0.3);
    // 40 % of a 1 px high picture is 0.4 px, rounded to 0 on every side: the picture comes back unchanged.
    let thin = bordered(
        &source,
        &Overlay::new(Some(OverlayBorder::all(OverlayColor::WHITE, 40.0)), vec![]),
    );
    assert_eq!((thin.width(), thin.height()), (1, 1));
    assert_eq!(thin.pixels(), &[0.3]);
    // 60 % is 0.6 px, rounded to 1: a 3 x 3 canvas, white around the picture in the middle.
    let thick = bordered(
        &source,
        &Overlay::new(Some(OverlayBorder::all(OverlayColor::WHITE, 60.0)), vec![]),
    );
    assert_eq!((thick.width(), thick.height()), (3, 3));
    for (index, &value) in thick.pixels().iter().enumerate() {
        if index == 4 {
            assert_eq!(value, 0.3);
        } else {
            assert!(near(value, 1.0, 1e-5), "pixel {index} = {value}");
        }
    }
}

#[test]
fn picture_pixels_outside_zero_to_one_pass_through_unclamped() {
    // 2 x 1 RGB picture, border 50 % of 1 px = 0.5 px, rounded to 1 px: canvas 4 x 3, the picture at (1, 1) and (2, 1).
    let mut source = image(2, 1, 3, 0.0);
    source
        .pixels_mut()
        .copy_from_slice(&[-0.2, 1.7, 0.5, -3.0, 2.25, 1.0001]);
    let result = bordered(
        &source,
        &Overlay::new(Some(OverlayBorder::all(OverlayColor::BLACK, 50.0)), vec![]),
    );
    assert_eq!((result.width(), result.height()), (4, 3));
    for channel in 0..3 {
        assert_eq!(
            result.pixels()[channel * 12 + 4 + 1],
            source.pixels()[channel * 2]
        );
        assert_eq!(
            result.pixels()[channel * 12 + 4 + 2],
            source.pixels()[channel * 2 + 1]
        );
    }
}

#[test]
fn the_luminance_of_the_border_color_weights_the_decoded_channels() {
    // Border (1, 0.5, 0) decodes to linear (1, 0.214041, 0); luminance = 0.2126 + 0.7152 * 0.214041 = 0.365682.
    let result = bordered(
        &image(2, 2, 1, 0.1),
        &Overlay::new(
            Some(OverlayBorder::all(OverlayColor::rgb(1.0, 0.5, 0.0), 50.0)),
            vec![],
        ),
    );
    assert!(near(result.pixels()[0], 0.365682, 1e-4));
}

#[test]
fn border_colors_outside_the_valid_range_are_clamped() {
    let color = OverlayColor::rgb(1.5, -0.2, 0.5);
    let result = bordered(
        &image(2, 2, 3, 0.1),
        &Overlay::new(Some(OverlayBorder::all(color, 50.0)), vec![]),
    );
    assert_eq!(result.pixels()[0], 1.0);
    assert_eq!(result.pixels()[16], 0.0);
    assert!(near(result.pixels()[32], 0.214041, 1e-4));
}

#[test]
fn a_border_moves_the_world_coordinates_with_the_picture() {
    // 4 x 2 picture, 50 % of 2 px = 1 px to the left and 1 px on top: the reference pixel (1.5, 0.5) lies at (2.5, 1.5) in the
    // bordered one. Sky position and scale stay.
    let wcs = Wcs {
        crval: SkyCoordinate {
            ra: 83.82,
            dec: -5.39,
        },
        crpix: PixelPoint { x: 1.5, y: 0.5 },
        cd: Matrix {
            m11: -0.001,
            m12: 0.0,
            m21: 0.0,
            m22: -0.001,
        },
        sip: None,
    };
    let metadata = ImageMetadata {
        wcs: Some(wcs.clone()),
        ..ImageMetadata::default()
    };
    let source = image(4, 2, 1, 0.0).with_metadata(metadata);
    let overlay = Overlay::new(
        Some(OverlayBorder::new(
            OverlayColor::BLACK,
            50.0,
            50.0,
            0.0,
            0.0,
        )),
        vec![],
    );
    let moved = bordered(&source, &overlay).metadata.wcs.unwrap();
    assert_eq!(moved.crpix, PixelPoint { x: 2.5, y: 1.5 });
    assert_eq!(moved.crval, wcs.crval);
    assert_eq!(moved.cd, wcs.cd);
}

#[test]
fn a_border_drops_raw_world_coordinate_cards_it_cannot_follow() {
    let mut metadata = ImageMetadata::default();
    metadata
        .header_cards
        .insert("CTYPE1".into(), "'RA---ZPN'".into());
    metadata
        .header_cards
        .insert("OBJECT".into(), "'M 42'".into());
    let source = image(4, 2, 1, 0.0).with_metadata(metadata);
    let result = bordered(
        &source,
        &Overlay::new(Some(OverlayBorder::all(OverlayColor::BLACK, 50.0)), vec![]),
    );
    let keys: Vec<&String> = result.metadata.header_cards.keys().collect();
    assert_eq!(keys, ["OBJECT"]);
}

#[test]
fn no_border_leaves_the_picture_alone() {
    let source = image(3, 3, 1, 0.4);
    assert_eq!(bordered(&source, &Overlay::default()), source);
    assert_eq!(
        bordered(
            &source,
            &Overlay::new(Some(OverlayBorder::default()), vec![])
        ),
        source
    );
}

#[test]
fn the_compositor_draws_in_canvas_coordinates() {
    let overlay = Overlay::new(
        Some(OverlayBorder::new(
            OverlayColor::rgb(0.5, 0.5, 0.5),
            0.0,
            10.0,
            0.0,
            0.0,
        )),
        vec![text_block(
            "abcd",
            OverlayAnchor::TopLeading,
            0.0,
            0.0,
            10.0,
        )],
    );
    let result = compose(
        &overlay,
        &ColorRasterizer::white(1.0),
        &image(100, 100, 1, 0.0),
    );
    assert_eq!((result.width(), result.height()), (110, 100));
    // The border is gray; the block (20 x 12 px) starts at the picture's edge, x = 10, and is white.
    assert!(near(result.pixels()[5], srgb_decode(0.5), 1e-5));
    assert_eq!(result.pixels()[5 * 110 + 15], 1.0);
    assert_eq!(result.pixels()[50 * 110 + 50], 0.0);
}

#[test]
fn the_output_size_counts_the_border_for_viewing_formats_only() {
    let overlay = Overlay::new(
        Some(OverlayBorder::new(OverlayColor::BLACK, 0.0, 0.0, 10.0, 0.0)),
        vec![],
    );
    let metadata = ImageMetadata::default();
    // 4000 x 3000 shrunk to a long edge of 2000 is 2000 x 1500; 10 % of 1500 is 150 px below.
    let mut jpeg = ExportSettings::new(ExportFormat::Jpeg8, None, ExportSize::LongEdge(2000), 90);
    assert_eq!(
        jpeg.output_dimensions_with_overlay(4000, 3000, 3, &metadata, Some(&overlay)),
        (2000, 1650)
    );
    assert_eq!(
        jpeg.output_dimensions_with_overlay(4000, 3000, 3, &metadata, None),
        (2000, 1500)
    );
    jpeg.format = ExportFormat::Fits32;
    assert_eq!(
        jpeg.output_dimensions_with_overlay(4000, 3000, 3, &metadata, Some(&overlay)),
        (2000, 1500)
    );
}

#[test]
fn the_estimate_counts_the_border_of_a_viewing_format() {
    let overlay = Overlay::new(
        Some(OverlayBorder::new(OverlayColor::BLACK, 0.0, 0.0, 10.0, 0.0)),
        vec![],
    );
    let settings = ExportSettings::of(ExportFormat::Tiff16);
    let metadata = ImageMetadata::default();
    let plain = estimate(&settings, 1000, 1000, 1, &metadata);
    let framed = estimate_with_overlay(&settings, 1000, 1000, 1, &metadata, Some(&overlay));
    // 1000 x 100 more pixels at two bytes each.
    assert_eq!(framed.bytes - plain.bytes, 1000 * 100 * 2);
    let data = ExportSettings::of(ExportFormat::Tiff32);
    assert_eq!(
        estimate_with_overlay(&data, 1000, 1000, 1, &metadata, Some(&overlay)).bytes,
        estimate(&data, 1000, 1000, 1, &metadata).bytes
    );
}
