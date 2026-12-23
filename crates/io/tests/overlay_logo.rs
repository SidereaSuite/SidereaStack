//! Swift: `OverlayLogoTests` (SIDEREA-254), and the file decoder of the Rust core (`RasterLogoDecoder`; Swift reads with ImageIO).

mod overlay_support;

use std::cell::Cell;

use overlay_support::ColorRasterizer;
use stack_core::ImageBuffer;
use stack_io::export::overlay::{
    Overlay, OverlayAnchor, OverlayBitmap, OverlayBlock, OverlayColor, OverlayContent,
    OverlayContext, OverlayLanguage, OverlayLogo, OverlayLogoDecoder, OverlayLogoError,
    OverlayPlacement, OverlayReference, RasterLogoDecoder, apply,
};
use stack_io::export::pixels::srgb_decode;

struct FakeLogoDecoder(Option<OverlayBitmap>);

impl OverlayLogoDecoder for FakeLogoDecoder {
    fn decode(&self, _data: &[u8]) -> Option<OverlayBitmap> {
        self.0.clone()
    }
}

/// Tells a pixel count from the "header" and counts how often it was asked to decode.
struct HeaderOnlyLogoDecoder {
    pixels: usize,
    decodes: Cell<usize>,
}

impl OverlayLogoDecoder for HeaderOnlyLogoDecoder {
    fn pixel_count(&self, _data: &[u8]) -> Option<usize> {
        Some(self.pixels)
    }

    fn decode(&self, _data: &[u8]) -> Option<OverlayBitmap> {
        self.decodes.set(self.decodes.get() + 1);
        OverlayBitmap::new(2, 2, vec![1.0; 16])
    }
}

/// A solid premultiplied RGBA bitmap.
fn solid(
    width: usize,
    height: usize,
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
) -> OverlayBitmap {
    let pixels = (0..width * height)
        .flat_map(|_| [red * alpha, green * alpha, blue * alpha, alpha])
        .collect();
    OverlayBitmap::new(width, height, pixels).unwrap()
}

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() < tolerance
}

fn logo_overlay(logo: OverlayLogo) -> Overlay {
    Overlay::new(
        None,
        vec![OverlayBlock::new(
            OverlayPlacement::new(
                OverlayAnchor::BottomTrailing,
                OverlayReference::Image,
                0.0,
                0.0,
                10.0,
            ),
            OverlayContent::Logo(logo),
        )],
    )
}

fn apply_logo(
    overlay: &Overlay,
    decoder: Option<&dyn OverlayLogoDecoder>,
    source: &ImageBuffer,
) -> ImageBuffer {
    apply(
        overlay,
        &OverlayContext::default(),
        OverlayLanguage::English,
        &ColorRasterizer::white(0.0),
        decoder,
        source,
    )
}

fn plain_logo(opacity: f64, tint: Option<OverlayColor>) -> OverlayLogo {
    OverlayLogo::new(1.0, vec![1], opacity, tint)
}

fn picture(width: usize, height: usize, channels: usize, value: f32) -> ImageBuffer {
    ImageBuffer::filled(width, height, channels, value).unwrap()
}

#[test]
fn smaller_averages_the_covered_area_and_premultiplied_edges_get_no_fringe() {
    // One opaque white and one transparent pixel average to half-covered white: premultiplied (0.5, 0.5, 0.5, 0.5).
    let bitmap = OverlayBitmap::new(2, 1, vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(bitmap.resized(1, 1).pixels(), &[0.5, 0.5, 0.5, 0.5]);
    // 4 x 2 -> 2 x 1 averages blocks of 2 x 2.
    let grid = OverlayBitmap::new(
        4,
        2,
        [0.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 28.0]
            .iter()
            .flat_map(|v| [v / 32.0, 0.0, 0.0, 1.0])
            .collect(),
    )
    .unwrap();
    let reduced = grid.resized(2, 1);
    assert!(near(
        reduced.pixels()[0],
        (0.0 + 4.0 + 16.0 + 20.0) / 4.0 / 32.0,
        1e-6
    ));
    assert!(near(
        reduced.pixels()[4],
        (8.0 + 12.0 + 24.0 + 28.0) / 4.0 / 32.0,
        1e-6
    ));
}

#[test]
fn larger_interpolates_and_keeps_constants_constant() {
    let flat = solid(2, 2, 0.2, 0.4, 0.6, 0.8).resized(5, 7);
    assert_eq!((flat.width(), flat.height()), (5, 7));
    for pixel in flat.pixels().as_chunks::<4>().0 {
        assert!(near(pixel[3], 0.8, 1e-6) && near(pixel[0], 0.16, 1e-6));
    }
    // A gradient between two pixels is monotonic.
    let ramp = OverlayBitmap::new(2, 1, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0])
        .unwrap()
        .resized(6, 1);
    let reds: Vec<f32> = ramp
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0])
        .collect();
    assert!(reds.windows(2).all(|w| w[0] <= w[1]) && reds[0] == 0.0 && reds[5] == 1.0);
}

#[test]
fn a_non_integer_reduction_weights_a_split_source_pixel_by_the_area_it_covers() {
    // 3 -> 2 is a scale of 1.5: target 0 covers [0, 1.5), target 1 covers [1.5, 3). Source pixel 1 is split in half.
    let row = OverlayBitmap::new(
        3,
        1,
        vec![0.9, 0.0, 0.3, 1.0, 0.3, 0.6, 0.0, 0.6, 0.0, 0.3, 0.6, 0.9],
    )
    .unwrap();
    let reduced = row.resized(2, 1);
    let expected = [0.7, 0.2, 0.2, 0.866667, 0.1, 0.4, 0.4, 0.8];
    assert_eq!(reduced.pixels().len(), 8);
    for (value, hand) in reduced.pixels().iter().zip(expected) {
        assert!(near(*value, hand, 1e-5), "{value} vs {hand}");
    }
    // The vertical pass uses the same weights: 5 -> 2 is a scale of 2.5, weights 0.4, 0.4, 0.2 and 0.2, 0.4, 0.4.
    let column = OverlayBitmap::new(
        1,
        5,
        [0.0, 0.5, 1.0, 0.25, 0.75]
            .iter()
            .flat_map(|&v| [v; 4])
            .collect(),
    )
    .unwrap();
    let shorter = column.resized(1, 2);
    for channel in 0..4 {
        assert!(near(shorter.pixels()[channel], 0.4, 1e-5));
        assert!(near(shorter.pixels()[4 + channel], 0.6, 1e-5));
    }
}

#[test]
fn larger_places_new_pixels_between_the_old_centers_with_clamped_ends() {
    // 2 -> 6: new pixel i sits at old coordinate (i + 0.5) / 3 - 0.5.
    let ramp = OverlayBitmap::new(2, 1, vec![0.2, 0.0, 0.0, 0.4, 0.8, 0.0, 0.0, 1.0])
        .unwrap()
        .resized(6, 1);
    let reds = [0.2, 0.2, 0.4, 0.6, 0.8, 0.8];
    let alphas = [0.4, 0.4, 0.6, 0.8, 1.0, 1.0];
    for index in 0..6 {
        assert!(near(ramp.pixels()[index * 4], reds[index], 1e-5));
        assert!(near(ramp.pixels()[index * 4 + 3], alphas[index], 1e-5));
    }
}

#[test]
fn a_logo_lands_at_its_placement_with_its_opacity() {
    // 10 % of 100 px = 10 px high, aspect 2 -> 20 px wide, in the bottom right corner.
    let logo = OverlayLogo::new(2.0, vec![1], 0.5, None);
    let decoder = FakeLogoDecoder(Some(solid(4, 2, 1.0, 1.0, 1.0, 1.0)));
    let result = apply_logo(
        &logo_overlay(logo),
        Some(&decoder),
        &picture(100, 100, 1, 0.0),
    );
    assert!(near(result.pixels()[95 * 100 + 90], srgb_decode(0.5), 1e-5));
    assert!(near(result.pixels()[99 * 100 + 99], srgb_decode(0.5), 1e-5));
    assert!(result.pixels()[89 * 100 + 95] == 0.0 && result.pixels()[95 * 100 + 79] == 0.0);
}

#[test]
fn a_stored_logo_above_the_megapixel_limit_is_left_out() {
    // 4001 x 4000 = 16 004 000 pixels: the compositor leaves it out instead of decoding and scaling it on every preview.
    let decoder = FakeLogoDecoder(Some(solid(4001, 4000, 1.0, 1.0, 1.0, 1.0)));
    let result = apply_logo(
        &logo_overlay(plain_logo(1.0, None)),
        Some(&decoder),
        &picture(100, 100, 1, 0.0),
    );
    assert!(result.pixels().iter().all(|&value| value == 0.0));
}

#[test]
fn a_stored_logo_whose_header_is_above_the_limit_is_not_even_decoded() {
    let decoder = HeaderOnlyLogoDecoder {
        pixels: 16_000_001,
        decodes: Cell::new(0),
    };
    let result = apply_logo(
        &logo_overlay(plain_logo(1.0, None)),
        Some(&decoder),
        &picture(100, 100, 1, 0.0),
    );
    assert_eq!(decoder.decodes.get(), 0);
    assert!(result.pixels().iter().all(|&value| value == 0.0));
    // At the limit it is decoded and drawn.
    let at_limit = HeaderOnlyLogoDecoder {
        pixels: 16_000_000,
        decodes: Cell::new(0),
    };
    apply_logo(
        &logo_overlay(plain_logo(1.0, None)),
        Some(&at_limit),
        &picture(100, 100, 1, 0.0),
    );
    assert_eq!(at_limit.decodes.get(), 1);
}

#[test]
fn a_tint_paints_the_visible_part_keeping_transparency() {
    // A white logo, half transparent, tinted black over a white picture: black at half strength.
    let decoder = FakeLogoDecoder(Some(solid(2, 2, 1.0, 1.0, 1.0, 0.5)));
    let result = apply_logo(
        &logo_overlay(plain_logo(1.0, Some(OverlayColor::BLACK))),
        Some(&decoder),
        &picture(50, 100, 1, 1.0),
    );
    assert!(near(result.pixels()[95 * 50 + 45], srgb_decode(0.5), 1e-5));
}

#[test]
fn a_colored_tint_paints_each_channel_in_its_own_color_over_a_rgb_picture() {
    // Tint (1, 0.5, 0) with its own alpha 0.3 (ignored) on a logo of alpha 0.5 over black: premultiplied (0.5, 0.25, 0).
    let tint = OverlayColor::new(1.0, 0.5, 0.0, 0.3);
    let decoder = FakeLogoDecoder(Some(solid(2, 2, 1.0, 1.0, 1.0, 0.5)));
    let result = apply_logo(
        &logo_overlay(plain_logo(1.0, Some(tint))),
        Some(&decoder),
        &picture(50, 100, 3, 0.0),
    );
    let (plane, pixel) = (50 * 100, 95 * 50 + 45);
    assert!(near(result.pixels()[pixel], 0.214041, 1e-5));
    assert!(near(result.pixels()[plane + pixel], 0.050876, 1e-5));
    assert!(result.pixels()[2 * plane + pixel].abs() < 1e-6);
}

#[test]
fn an_opacity_outside_zero_to_one_is_clamped() {
    let white = FakeLogoDecoder(Some(solid(2, 2, 1.0, 1.0, 1.0, 0.5)));
    let source = picture(50, 100, 1, 0.0);
    // 1.5 behaves as 1: premultiplied 0.5 over black, 0.214041 (an unclamped 1.5 would give 0.522).
    let strong = apply_logo(&logo_overlay(plain_logo(1.5, None)), Some(&white), &source);
    assert!(near(strong.pixels()[95 * 50 + 45], 0.214041, 1e-5));
    assert_eq!(
        strong,
        apply_logo(&logo_overlay(plain_logo(1.0, None)), Some(&white), &source)
    );
    // -0.2 behaves as 0: nothing is drawn.
    assert_eq!(
        apply_logo(&logo_overlay(plain_logo(-0.2, None)), Some(&white), &source),
        source
    );
}

#[test]
fn a_tint_component_outside_zero_to_one_is_clamped() {
    // (2, -1, 0.5) paints as (1, 0, 0.5) on a logo of alpha 0.5 over black.
    let tint = OverlayColor::rgb(2.0, -1.0, 0.5);
    let decoder = FakeLogoDecoder(Some(solid(2, 2, 1.0, 1.0, 1.0, 0.5)));
    let result = apply_logo(
        &logo_overlay(plain_logo(1.0, Some(tint))),
        Some(&decoder),
        &picture(50, 100, 3, 0.0),
    );
    let (plane, pixel) = (50 * 100, 95 * 50 + 45);
    assert!(near(result.pixels()[pixel], 0.214041, 1e-5));
    assert_eq!(result.pixels()[plane + pixel], 0.0);
    assert!(near(result.pixels()[2 * plane + pixel], 0.050876, 1e-5));
}

#[test]
fn a_logo_that_cannot_be_read_or_decoded_is_left_out() {
    let logo = OverlayLogo::new(2.0, vec![1], 1.0, None);
    let source = picture(100, 100, 1, 0.3);
    assert_eq!(
        apply_logo(&logo_overlay(logo.clone()), None, &source),
        source
    );
    assert_eq!(
        apply_logo(&logo_overlay(logo), Some(&FakeLogoDecoder(None)), &source),
        source
    );
}

#[test]
fn a_picked_file_becomes_a_logo_with_its_aspect_ratio() {
    let decoder = FakeLogoDecoder(Some(solid(30, 10, 1.0, 1.0, 1.0, 1.0)));
    let logo = OverlayLogo::from_file(vec![1, 2, 3], &decoder, 0.8, None).unwrap();
    assert!(logo.aspect_ratio == 3.0 && logo.opacity == 0.8 && logo.image_data == vec![1, 2, 3]);
}

#[test]
fn too_large_and_unreadable_files_are_refused_with_a_message() {
    let decoder = FakeLogoDecoder(Some(solid(1, 1, 1.0, 1.0, 1.0, 1.0)));
    let big = vec![0u8; OverlayLogo::MAX_EMBEDDED_BYTES + 1];
    assert_eq!(
        OverlayLogo::from_file(big.clone(), &decoder, 1.0, None),
        Err(OverlayLogoError::TooLarge {
            bytes: big.len(),
            limit: OverlayLogo::MAX_EMBEDDED_BYTES
        })
    );
    assert_eq!(
        OverlayLogo::from_file(vec![1], &FakeLogoDecoder(None), 1.0, None),
        Err(OverlayLogoError::Unreadable)
    );
}

#[test]
fn a_picture_above_the_megapixel_limit_is_refused_and_one_at_the_limit_accepted() {
    // 16 000 001 x 1 pixels is one more than the 16 megapixels allowed (a small file can still hold that many).
    let too_many = FakeLogoDecoder(OverlayBitmap::new(16_000_001, 1, vec![0.0; 64_000_004]));
    assert_eq!(
        OverlayLogo::from_file(vec![1], &too_many, 1.0, None),
        Err(OverlayLogoError::TooManyPixels {
            width: 16_000_001,
            height: 1,
            limit: 16_000_000
        })
    );
    // 4000 x 4000 = 16 000 000 pixels: the limit itself is allowed.
    let at_limit = FakeLogoDecoder(OverlayBitmap::new(4000, 4000, vec![0.0; 64_000_000]));
    assert_eq!(
        OverlayLogo::from_file(vec![1], &at_limit, 1.0, None)
            .unwrap()
            .aspect_ratio,
        1.0
    );
}

// MARK: The file decoder

fn png_file(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(data)
        .unwrap();
    bytes
}

#[test]
fn a_png_with_transparency_is_read_premultiplied() {
    // Two pixels: opaque red and half transparent white.
    let file = png_file(
        2,
        1,
        png::ColorType::Rgba,
        &[255, 0, 0, 255, 255, 255, 255, 128],
    );
    let decoder = RasterLogoDecoder;
    assert_eq!(decoder.pixel_count(&file), Some(2));
    let bitmap = decoder.decode(&file).unwrap();
    assert_eq!((bitmap.width(), bitmap.height()), (2, 1));
    let half = 128.0 / 255.0;
    let expected = [1.0, 0.0, 0.0, 1.0, half, half, half, half];
    for (value, want) in bitmap.pixels().iter().zip(expected) {
        assert!(near(*value, want, 1e-6), "{value} vs {want}");
    }
}

#[test]
fn a_gray_png_with_alpha_and_an_rgb_png_are_read() {
    let gray = RasterLogoDecoder
        .decode(&png_file(1, 1, png::ColorType::GrayscaleAlpha, &[200, 255]))
        .unwrap();
    assert!(
        near(gray.pixels()[0], 200.0 / 255.0, 1e-6)
            && gray.pixels()[0] == gray.pixels()[2]
            && gray.pixels()[3] == 1.0
    );
    let rgb = RasterLogoDecoder
        .decode(&png_file(1, 1, png::ColorType::Rgb, &[10, 20, 30]))
        .unwrap();
    assert!(near(rgb.pixels()[1], 20.0 / 255.0, 1e-6) && rgb.pixels()[3] == 1.0);
}

#[test]
fn something_that_is_no_picture_is_not_decoded() {
    assert!(RasterLogoDecoder.decode(b"not a picture").is_none());
    assert!(RasterLogoDecoder.decode(&[]).is_none());
    assert!(RasterLogoDecoder.pixel_count(b"not a picture").is_none());
    // A truncated PNG.
    let file = png_file(4, 4, png::ColorType::Rgb, &[0; 48]);
    assert!(RasterLogoDecoder.decode(&file[..file.len() / 2]).is_none());
}

#[test]
fn a_png_logo_is_drawn_through_the_compositor() {
    // A 2 x 2 opaque white PNG as the logo of a 10 % high block over a black picture.
    let file = png_file(2, 2, png::ColorType::Rgba, &[255; 16]);
    let logo = OverlayLogo::from_file(file, &RasterLogoDecoder, 1.0, None).unwrap();
    let result = apply_logo(
        &logo_overlay(logo),
        Some(&RasterLogoDecoder),
        &picture(100, 100, 1, 0.0),
    );
    assert!(near(result.pixels()[95 * 100 + 95], 1.0, 1e-5));
    assert_eq!(result.pixels()[50 * 100 + 50], 0.0);
}
