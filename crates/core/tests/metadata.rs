//! Port of `ImageMetadataTests` (CoreTests.swift), `ImageMetadataFieldsTests`, `ApproximatePixelScaleTests` and the
//! metadata part of `WCSKeywordTests` (WCSTests.swift), plus `BayerPattern.transformed` which Swift tests through the modules.

mod common;

use common::close;
use stack_core::wcs::{Matrix, PixelPoint, Wcs};
use stack_core::{
    BayerPattern, FrameType, ImageMetadata, ImageMetadataField, PixelBinning, RightAngleTransform,
    SkyCoordinate,
};

#[test]
fn normalizes_frame_type_spellings() {
    for (value, expected) in [
        ("LIGHT", FrameType::Light),
        ("Light Frame", FrameType::Light),
        ("Light", FrameType::Light),
        ("Dark Frame", FrameType::Dark),
        ("Flat Field", FrameType::Flat),
        ("Bias Frame", FrameType::Bias),
        ("Offset", FrameType::Bias),
        ("DarkFlat", FrameType::DarkFlat),
        ("Flat Dark", FrameType::DarkFlat),
        ("Science", FrameType::Light),
        ("Zero", FrameType::Bias),
    ] {
        assert_eq!(FrameType::from_fits_value(value), Some(expected), "{value}");
    }
}

#[test]
fn rejects_unknown_frame_type_spellings() {
    for value in ["Snapshot", "", "Preview", "Calibration", "Tricolor"] {
        assert_eq!(FrameType::from_fits_value(value), None, "{value:?}");
    }
}

#[test]
fn accepts_bayer_pattern_spellings() {
    for (value, expected) in [
        ("RGGB", BayerPattern::Rggb),
        (" rggb ", BayerPattern::Rggb),
        ("GrBg", BayerPattern::Grbg),
        ("bggr   ", BayerPattern::Bggr),
        ("  GBRG", BayerPattern::Gbrg),
    ] {
        assert_eq!(
            BayerPattern::from_fits_value(value),
            Some(expected),
            "{value:?}"
        );
    }
}

#[test]
fn rejects_unknown_bayer_pattern_spellings() {
    for value in ["", "   ", "X-Trans", "RGB", "RGGBB", "RG GB"] {
        assert_eq!(BayerPattern::from_fits_value(value), None, "{value:?}");
    }
}

#[test]
fn shifts_bayer_pattern_by_odd_offsets() {
    assert_eq!(BayerPattern::Rggb.shifted(1, 0), BayerPattern::Grbg);
    assert_eq!(BayerPattern::Rggb.shifted(0, 1), BayerPattern::Gbrg);
    assert_eq!(BayerPattern::Rggb.shifted(1, 1), BayerPattern::Bggr);
    assert_eq!(BayerPattern::Rggb.shifted(2, 4), BayerPattern::Rggb);
    // Negative offsets count by parity too.
    assert_eq!(BayerPattern::Rggb.shifted(-1, 0), BayerPattern::Grbg);
}

#[test]
fn a_bayer_pattern_names_its_cell() {
    assert_eq!(BayerPattern::Rggb.as_str(), "rggb");
    assert_eq!(BayerPattern::Gbrg.as_str(), "gbrg");
}

#[test]
fn right_angle_transforms_say_which_source_pixel_lands_where() {
    // A 6 x 4 source: the pixel that lands at (0, 0) of the result.
    let at = |transform: RightAngleTransform, x, y| transform.source_pixel(x, y, 6, 4);
    assert_eq!(at(RightAngleTransform::RotateClockwise, 0, 0), (0, 3));
    assert_eq!(
        at(RightAngleTransform::RotateCounterclockwise, 0, 0),
        (5, 0)
    );
    assert_eq!(at(RightAngleTransform::Rotate180, 0, 0), (5, 3));
    assert_eq!(at(RightAngleTransform::FlipHorizontal, 0, 0), (5, 0));
    assert_eq!(at(RightAngleTransform::FlipVertical, 0, 0), (0, 3));
    assert!(RightAngleTransform::RotateClockwise.swaps_axes());
    assert!(!RightAngleTransform::FlipVertical.swaps_axes());
}

#[test]
fn a_bayer_pattern_follows_a_right_angle_transform() {
    // Flipping an image with an even row count swaps the rows of the cell; an odd one keeps the parity of the top row.
    assert_eq!(
        BayerPattern::Rggb.transformed(RightAngleTransform::FlipVertical, 6, 4),
        BayerPattern::Gbrg
    );
    assert_eq!(
        BayerPattern::Rggb.transformed(RightAngleTransform::FlipVertical, 6, 5),
        BayerPattern::Rggb
    );
    assert_eq!(
        BayerPattern::Rggb.transformed(RightAngleTransform::FlipHorizontal, 6, 4),
        BayerPattern::Grbg
    );
    assert_eq!(
        BayerPattern::Rggb.transformed(RightAngleTransform::Rotate180, 6, 4),
        BayerPattern::Bggr
    );
}

#[test]
fn lists_only_the_fields_that_have_a_value() {
    let metadata = ImageMetadata {
        exposure_time: Some(180.0),
        gain: Some(120.0),
        ..Default::default()
    };
    assert_eq!(
        metadata.present_fields(),
        vec![
            ImageMetadataField::ExposureTime(180.0),
            ImageMetadataField::Gain(120.0)
        ]
    );
}

#[test]
fn gives_nothing_for_empty_metadata() {
    assert!(ImageMetadata::default().present_fields().is_empty());
}

#[test]
fn keeps_the_display_order_whatever_is_set() {
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(30.0),
        frame_type: Some(FrameType::Light),
        gain: Some(100.0),
        sensor_temperature: Some(-10.5),
        filter: Some("Ha".into()),
        date_obs: Some("2026-10-24T21:13:05".into()),
        ..Default::default()
    };
    assert_eq!(
        metadata.present_fields(),
        vec![
            ImageMetadataField::BayerPattern(BayerPattern::Rggb),
            ImageMetadataField::ExposureTime(30.0),
            ImageMetadataField::Gain(100.0),
            ImageMetadataField::SensorTemperature(-10.5),
            ImageMetadataField::Filter("Ha".into()),
            ImageMetadataField::DateObs("2026-10-24T21:13:05".into()),
            ImageMetadataField::FrameType(FrameType::Light),
        ]
    );
}

#[test]
fn treats_blank_text_as_missing_and_trims_the_rest() {
    let blank = ImageMetadata {
        filter: Some("  ".into()),
        date_obs: Some(String::new()),
        ..Default::default()
    };
    assert!(blank.present_fields().is_empty());
    let padded = ImageMetadata {
        filter: Some(" L ".into()),
        ..Default::default()
    };
    assert_eq!(
        padded.present_fields(),
        vec![ImageMetadataField::Filter("L".into())]
    );
}

#[test]
fn ignores_raw_header_cards() {
    let mut metadata = ImageMetadata::default();
    metadata
        .header_cards
        .insert("OBJECT".into(), "'M31'".into());
    assert!(metadata.present_fields().is_empty());
}

#[test]
fn approximate_pixel_scale_is_the_textbook_formula() {
    // 3.76 um pixels on a 480 mm telescope: 206.265 * 3.76 / 480 = 1.6157 arcseconds per pixel.
    let metadata = ImageMetadata {
        focal_length: Some(480.0),
        pixel_size: Some(3.76),
        ..Default::default()
    };
    assert!(close(
        metadata.approximate_pixel_scale().unwrap(),
        1.61574,
        1e-4
    ));
    let binned = ImageMetadata {
        binning: Some(PixelBinning { x: 2, y: 2 }),
        ..metadata
    };
    assert!(close(
        binned.approximate_pixel_scale().unwrap(),
        3.23148,
        1e-4
    ));
}

#[test]
fn approximate_pixel_scale_needs_pixel_size_and_focal_length() {
    let only = |pixel_size, focal_length| ImageMetadata {
        pixel_size,
        focal_length,
        ..Default::default()
    };
    assert_eq!(only(Some(3.76), None).approximate_pixel_scale(), None);
    assert_eq!(only(None, Some(480.0)).approximate_pixel_scale(), None);
    assert_eq!(only(Some(3.76), Some(0.0)).approximate_pixel_scale(), None);
}

fn some_wcs() -> Wcs {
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
        sip: None,
    }
}

#[test]
fn removing_world_coordinates_also_removes_raw_cards() {
    let mut metadata = ImageMetadata {
        wcs: Some(some_wcs()),
        ..Default::default()
    };
    for (key, value) in [
        ("CTYPE1", "'RA---ARC'"),
        ("CRVAL1", "1"),
        ("A_ORDER", "2"),
        ("TELESCOP", "'RC8'"),
        ("CD1_1", "-1"),
    ] {
        metadata.header_cards.insert(key.into(), value.into());
    }
    metadata.remove_world_coordinates();
    assert_eq!(metadata.wcs, None);
    let cards: Vec<_> = metadata.header_cards.iter().collect();
    assert_eq!(cards, [(&"TELESCOP".to_string(), &"'RC8'".to_string())]);
}
