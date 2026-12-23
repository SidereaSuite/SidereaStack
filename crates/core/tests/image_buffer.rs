//! Port of `ImageBufferTests` and `DownsamplingTests` (SidereaCoreTests/CoreTests.swift) and the buffer part of
//! `ImageBufferWCSTests` (WCSTests.swift), plus the checks that nonsensical input is an error and never a panic.

mod common;

use common::{close, image, image_with};
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_core::{BayerPattern, ImageBuffer, ImageError, ImageMetadata, SkyCoordinate};

#[test]
fn channel_range_addresses_planar_layout() {
    let image = ImageBuffer::filled(2, 3, 3, 0.0).unwrap();
    assert_eq!(image.channel_range(0), 0..6);
    assert_eq!(image.channel_range(2), 12..18);
    assert_eq!(image.pixels_per_channel(), 6);
}

#[test]
fn a_valid_image_keeps_what_it_was_built_from() {
    let image = ImageBuffer::new(2, 1, 3, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).unwrap();
    assert_eq!(
        (image.width(), image.height(), image.channel_count()),
        (2, 1, 3)
    );
    assert_eq!(image.pixels(), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert_eq!(image.channel(1), Some(&[3.0, 4.0][..]));
    assert_eq!(image.channel(3), None);
    assert_eq!(image.metadata, ImageMetadata::default());
}

#[test]
fn a_width_or_height_of_zero_is_an_error() {
    assert_eq!(
        ImageBuffer::new(0, 3, 1, vec![]),
        Err(ImageError::EmptyImage {
            width: 0,
            height: 3
        })
    );
    assert_eq!(
        ImageBuffer::filled(4, 0, 3, 0.5),
        Err(ImageError::EmptyImage {
            width: 4,
            height: 0
        })
    );
}

#[test]
fn only_mono_and_rgb_are_accepted() {
    for channels in [0, 2, 4, 7] {
        assert_eq!(
            ImageBuffer::filled(2, 2, channels, 0.0),
            Err(ImageError::UnsupportedChannelCount(channels))
        );
    }
}

#[test]
fn a_pixel_count_that_does_not_fit_the_size_is_an_error() {
    assert_eq!(
        ImageBuffer::new(2, 2, 3, vec![0.0; 11]),
        Err(ImageError::SizeMismatch {
            expected: 12,
            actual: 11
        })
    );
    assert_eq!(
        ImageBuffer::new(2, 2, 1, vec![0.0; 5]),
        Err(ImageError::SizeMismatch {
            expected: 4,
            actual: 5
        })
    );
}

#[test]
fn a_size_that_overflows_is_an_error_not_a_panic() {
    assert!(matches!(
        ImageBuffer::filled(usize::MAX, 2, 3, 0.0),
        Err(ImageError::TooLarge { .. })
    ));
}

#[test]
fn the_pixels_can_be_changed_but_not_resized() {
    let mut image = ImageBuffer::filled(2, 1, 1, 0.0).unwrap();
    image.pixels_mut()[1] = 0.75;
    assert_eq!(image.pixels(), &[0.0, 0.75]);
    assert_eq!(image.into_pixels(), vec![0.0, 0.75]);
}

#[test]
fn averages_boxes_per_channel_and_keeps_small_images() {
    // 4x2 RGB; channel 0 is 0...7, channel 1 is 10 + 0...7, channel 2 is constant 5.
    let red: Vec<f32> = (0..8).map(|v| v as f32).collect();
    let mut pixels = red.clone();
    pixels.extend(red.iter().map(|v| v + 10.0));
    pixels.extend([5.0; 8]);
    let source = image(4, 2, 3, &pixels);

    let small = source.downsampled(2).unwrap();
    assert_eq!((small.width(), small.height()), (2, 1));
    // Box (x 0-1, y 0-1) of channel 0 holds 0, 1, 4, 5; box (x 2-3) holds 2, 3, 6, 7.
    assert_eq!(small.pixels(), &[2.5, 4.5, 12.5, 14.5, 5.0, 5.0]);

    assert_eq!(source.downsampled(4).unwrap(), source);
}

#[test]
fn averages_only_the_pixels_that_exist_in_edge_boxes() {
    // 5x3 mono, values 0...14 row by row; factor 3 gives 2x1 with a full 3x3 box and a narrower 2x3 edge box.
    let pixels: Vec<f32> = (0..15).map(|v| v as f32).collect();
    let small = image(5, 3, 1, &pixels).downsampled(2).unwrap();
    assert_eq!((small.width(), small.height()), (2, 1));
    // Full box: (0+1+2+5+6+7+10+11+12) / 9 = 6. Edge box: (3+4+8+9+13+14) / 6 = 8.5, not divided by 9.
    assert_eq!(small.pixels(), &[6.0, 8.5]);
}

#[test]
fn shrinks_a_portrait_image_along_its_longer_side() {
    // 3x5 mono, values 0...14 row by row; factor 3 gives 1x2 with a full box and a shorter bottom edge box.
    let pixels: Vec<f32> = (0..15).map(|v| v as f32).collect();
    let small = image(3, 5, 1, &pixels).downsampled(2).unwrap();
    assert_eq!((small.width(), small.height()), (1, 2));
    // Full box: values 0...8 average 4. Edge box: values 9...14 average 11.5.
    assert_eq!(small.pixels(), &[4.0, 11.5]);
}

#[test]
fn keeps_metadata_of_non_bayer_images() {
    let metadata = ImageMetadata {
        exposure_time: Some(120.0),
        ..Default::default()
    };
    let source = ImageBuffer::filled(6, 4, 3, 0.5)
        .unwrap()
        .with_metadata(metadata.clone());
    let small = source.downsampled(3).unwrap();
    assert_eq!((small.width(), small.height()), (3, 2));
    assert_eq!(small.metadata, metadata);
}

#[test]
fn picks_bayer_source_pixels_of_the_same_row_and_column_parity() {
    // 10x6 is not a multiple of 2 * factor (6), so the last cells sit at the image edge.
    // Each pixel's value is its source index, so the source row and column can be read back.
    let width = 10;
    let pixels: Vec<f32> = (0..60).map(|v| v as f32).collect();
    let source = image_with(
        width,
        6,
        1,
        &pixels,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..Default::default()
        },
    );

    let small = source.downsampled(4).unwrap();

    assert_eq!((small.width(), small.height()), (4, 2));
    for y in 0..small.height() {
        for x in 0..small.width() {
            let from = small.pixels()[y * small.width() + x] as usize;
            assert_eq!(
                from % width % 2,
                x % 2,
                "column parity of output ({x}, {y})"
            );
            assert_eq!(from / width % 2, y % 2, "row parity of output ({x}, {y})");
        }
    }
}

#[test]
fn averages_a_color_image_that_still_carries_a_bayer_pattern() {
    // Only a single-channel image is a mosaic; a leftover pattern on an RGB image must not switch to pixel picking.
    let pixels: Vec<f32> = (0..24).map(|v| v as f32).collect();
    let source = image_with(
        4,
        2,
        3,
        &pixels,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..Default::default()
        },
    );
    let small = source.downsampled(2).unwrap();
    assert_eq!(
        (small.width(), small.height(), small.channel_count()),
        (2, 1, 3)
    );
    assert_eq!(small.pixels(), &[2.5, 4.5, 10.5, 12.5, 18.5, 20.5]);
}

#[test]
fn keeps_the_bayer_mosaic_when_shrinking_a_raw_frame() {
    // 8x4 RGGB mosaic: red 1, green 0.5, blue 0. A box average would mix the colors into grey.
    let pixels: Vec<f32> = (0..32)
        .map(|index| match (index % 8 % 2, index / 8 % 2) {
            (0, 0) => 1.0,
            (1, 1) => 0.0,
            _ => 0.5,
        })
        .collect();
    let source = image_with(
        8,
        4,
        1,
        &pixels,
        ImageMetadata {
            bayer_pattern: Some(BayerPattern::Rggb),
            ..Default::default()
        },
    );
    let small = source.downsampled(4).unwrap();
    assert_eq!((small.width(), small.height()), (4, 2));
    assert_eq!(small.pixels(), &[1.0, 0.5, 1.0, 0.5, 0.5, 0.0, 0.5, 0.0]);
    assert_eq!(small.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

#[test]
fn a_shrink_to_nothing_is_an_error() {
    let source = ImageBuffer::filled(4, 4, 1, 0.0).unwrap();
    assert_eq!(
        source.downsampled(0),
        Err(ImageError::ZeroParameter("max_dimension"))
    );
    assert_eq!(
        source.downsampled_by(0),
        Err(ImageError::ZeroParameter("factor"))
    );
}

#[test]
fn a_factor_of_one_returns_the_image_unchanged() {
    let source = ImageBuffer::filled(5, 3, 3, 0.25).unwrap();
    assert_eq!(source.downsampled_by(1).unwrap(), source);
}

fn orion(sip: Option<Sip>) -> Wcs {
    let scale = 3.2 / 3600.0;
    Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: PixelPoint { x: 499.5, y: 399.5 },
        cd: Matrix {
            m11: -scale,
            m12: 0.0,
            m21: 0.0,
            m22: -scale,
        },
        sip,
    }
}

fn distortion() -> Sip {
    let term = |p, q, coefficient| Term { p, q, coefficient };
    Sip {
        a: Polynomial::new(
            2,
            vec![term(2, 0, 2e-5), term(1, 1, -3e-5), term(0, 2, 1e-5)],
        ),
        b: Polynomial::new(
            2,
            vec![term(2, 0, -1e-5), term(1, 1, 2.5e-5), term(0, 2, 4e-5)],
        ),
        inverse: None,
    }
}

#[test]
fn downsampling_bins_the_wcs() {
    let source = ImageBuffer::filled(12, 8, 1, 1.0)
        .unwrap()
        .with_metadata(ImageMetadata {
            wcs: Some(orion(None)),
            ..Default::default()
        });
    let result = source.downsampled_by(2).unwrap();
    let wcs = result.metadata.wcs.as_ref().unwrap();
    assert!(close(wcs.pixel_scale(), 6.4, 1e-12));
    let sky = wcs.sky_coordinate(PixelPoint { x: 2.0, y: 1.0 });
    let expected = source
        .metadata
        .wcs
        .as_ref()
        .unwrap()
        .sky_coordinate(PixelPoint { x: 4.5, y: 2.5 });
    assert!(sky.angular_separation(&expected) < 1e-11);
    assert_eq!(
        source.downsampled_by(1).unwrap().metadata.wcs,
        source.metadata.wcs
    );
}

#[test]
fn downsampling_with_a_distorted_wcs_keeps_the_sky() {
    let source = ImageBuffer::filled(12, 8, 1, 1.0)
        .unwrap()
        .with_metadata(ImageMetadata {
            wcs: Some(orion(Some(distortion()))),
            ..Default::default()
        });
    let result = source.downsampled_by(3).unwrap();
    let sky = result
        .metadata
        .wcs
        .as_ref()
        .unwrap()
        .sky_coordinate(PixelPoint { x: 1.0, y: 1.0 });
    let expected = source
        .metadata
        .wcs
        .as_ref()
        .unwrap()
        .sky_coordinate(PixelPoint { x: 4.0, y: 4.0 });
    assert!(sky.angular_separation(&expected) < 1e-11);
}

#[test]
fn without_a_wcs_the_stale_raw_cards_go_too() {
    let mut metadata = ImageMetadata::default();
    metadata
        .header_cards
        .insert("CTYPE1".into(), "'RA---ARC'".into());
    metadata
        .header_cards
        .insert("TELESCOP".into(), "'RC8'".into());
    let source = ImageBuffer::filled(12, 8, 1, 1.0)
        .unwrap()
        .with_metadata(metadata);
    let result = source.downsampled_by(2).unwrap();
    let cards: Vec<_> = result.metadata.header_cards.keys().collect();
    assert_eq!(cards, ["TELESCOP"]);
}
