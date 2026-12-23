//! Port of `ImageBuffer.cropped` as exercised by `CropModuleTests` (GeometryModuleTests.swift) and
//! `ImageBufferWCSTests` (WCSTests.swift), which `crates/core/tests/wcs.rs` left for this ticket.

mod common;

use std::collections::BTreeMap;

use common::image;
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_core::{BayerPattern, ImageBuffer, ImageError, ImageMetadata, SkyCoordinate};

/// A mono image whose pixel (x, y) holds `y * 10 + x`.
fn ramp(width: usize, height: usize, metadata: ImageMetadata) -> ImageBuffer {
    let pixels: Vec<f32> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (y * 10 + x) as f32))
        .collect();
    image(width, height, 1, &pixels).with_metadata(metadata)
}

fn with_pattern(pattern: BayerPattern) -> ImageMetadata {
    ImageMetadata {
        bayer_pattern: Some(pattern),
        ..ImageMetadata::default()
    }
}

#[test]
fn keeps_the_chosen_rectangle() {
    let result = ramp(6, 5, ImageMetadata::default())
        .cropped(2, 1, 3, 2)
        .unwrap();
    assert_eq!((result.width(), result.height()), (3, 2));
    assert_eq!(result.pixels(), [12.0, 13.0, 14.0, 22.0, 23.0, 24.0]);
}

#[test]
fn the_whole_image_is_a_valid_rectangle() {
    let source = ramp(4, 3, ImageMetadata::default());
    assert_eq!(source.cropped(0, 0, 4, 3).unwrap(), source);
}

#[test]
fn crops_every_plane_of_an_rgb_image() {
    // 3x2 RGB, plane c holds 100 * c + y * 10 + x.
    let source = image(
        3,
        2,
        3,
        &[
            0.0, 1.0, 2.0, 10.0, 11.0, 12.0, 100.0, 101.0, 102.0, 110.0, 111.0, 112.0, 200.0,
            201.0, 202.0, 210.0, 211.0, 212.0,
        ],
    );
    let result = source.cropped(1, 1, 2, 1).unwrap();
    assert_eq!(result.channel_count(), 3);
    assert_eq!(result.pixels(), [11.0, 12.0, 111.0, 112.0, 211.0, 212.0]);
}

#[test]
fn shifts_the_bayer_pattern_by_an_odd_left_offset() {
    let source = ramp(6, 6, with_pattern(BayerPattern::Rggb));
    let result = source.cropped(1, 0, 5, 6).unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Grbg));
}

#[test]
fn shifts_the_bayer_pattern_by_an_odd_top_offset() {
    let source = ramp(6, 6, with_pattern(BayerPattern::Rggb));
    let result = source.cropped(0, 1, 6, 5).unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Gbrg));
}

#[test]
fn shifts_the_bayer_pattern_by_both_offsets() {
    let source = ramp(6, 6, with_pattern(BayerPattern::Rggb));
    let result = source.cropped(1, 1, 5, 5).unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Bggr));
}

#[test]
fn keeps_the_bayer_pattern_for_even_offsets() {
    let source = ramp(8, 8, with_pattern(BayerPattern::Rggb));
    let result = source.cropped(4, 2, 1, 5).unwrap();
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

#[test]
fn keeps_the_rest_of_the_metadata() {
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        filter: Some("L".to_string()),
        header_cards: BTreeMap::from([("OBJECT".to_string(), "'M31'".to_string())]),
        ..ImageMetadata::default()
    };
    let result = ramp(4, 4, metadata.clone()).cropped(1, 1, 2, 2).unwrap();
    assert_eq!(result.metadata, metadata);
}

#[test]
fn refuses_a_rectangle_that_is_empty_or_outside_the_image() {
    let source = ramp(4, 3, ImageMetadata::default());
    for (x, y, width, height) in [
        (0, 0, 0, 1),
        (0, 0, 1, 0),
        (4, 0, 1, 1),
        (0, 3, 1, 1),
        (1, 0, 4, 3),
        (0, 1, 4, 3),
        (usize::MAX, 0, 2, 1),
        (0, 0, usize::MAX, 1),
    ] {
        assert_eq!(
            source.cropped(x, y, width, height),
            Err(ImageError::CropOutsideImage),
            "{x} {y} {width} {height}"
        );
    }
}

// MARK: World coordinates (ImageBufferWCSTests)

fn orion(with_distortion: bool) -> Wcs {
    let scale = 3.2 / 3600.0;
    let term = |p, q, coefficient| Term { p, q, coefficient };
    Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: PixelPoint { x: 5.5, y: 3.5 },
        cd: Matrix {
            m11: -scale,
            m12: 0.0,
            m21: 0.0,
            m22: -scale,
        },
        sip: with_distortion.then(|| Sip {
            a: Polynomial::new(
                2,
                vec![term(2, 0, 2e-5), term(1, 1, -3e-5), term(0, 2, 1e-5)],
            ),
            b: Polynomial::new(
                2,
                vec![term(2, 0, -1e-5), term(1, 1, 2.5e-5), term(0, 2, 4e-5)],
            ),
            inverse: None,
        }),
    }
}

fn buffer(wcs: Option<Wcs>, cards: &[(&str, &str)]) -> ImageBuffer {
    let metadata = ImageMetadata {
        wcs,
        header_cards: cards
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        ..ImageMetadata::default()
    };
    ImageBuffer::filled(12, 8, 1, 1.0)
        .unwrap()
        .with_metadata(metadata)
}

#[test]
fn cropping_moves_the_wcs() {
    let source = buffer(Some(orion(true)), &[]);
    let result = source.cropped(3, 2, 5, 4).unwrap();
    let after = result
        .metadata
        .wcs
        .as_ref()
        .unwrap()
        .sky_coordinate(PixelPoint { x: 1.0, y: 1.0 });
    let before = source
        .metadata
        .wcs
        .as_ref()
        .unwrap()
        .sky_coordinate(PixelPoint { x: 4.0, y: 3.0 });
    assert!(after.angular_separation(&before) < 1e-11);
}

#[test]
fn without_a_wcs_the_stale_raw_cards_go_too() {
    let source = buffer(None, &[("CTYPE1", "'RA---ARC'"), ("TELESCOP", "'RC8'")]);
    let result = source.cropped(1, 1, 4, 4).unwrap();
    assert_eq!(
        result.metadata.header_cards,
        BTreeMap::from([("TELESCOP".to_string(), "'RC8'".to_string())])
    );
    assert!(result.metadata.wcs.is_none());
}
