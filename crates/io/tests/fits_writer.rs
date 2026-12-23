//! Port of `FITSWriterTests` (IOTests.swift). The error mapping test `tellsAFullDiskFromOtherWriteFailures` uses the
//! error kinds of `std::io` instead of Cocoa and POSIX codes.

mod common;

use std::collections::BTreeMap;

use common::*;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsReader, FitsWriter, ImageFileError, ImageWriter};

fn raw_cards(list: &[(&str, &str)]) -> BTreeMap<String, String> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn image(
    width: usize,
    height: usize,
    channels: usize,
    pixels: Vec<f32>,
    metadata: ImageMetadata,
) -> ImageBuffer {
    ImageBuffer::new(width, height, channels, pixels)
        .unwrap()
        .with_metadata(metadata)
}

fn decode(bytes: &[u8]) -> ImageBuffer {
    FitsReader
        .decode(bytes)
        .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn round_trips_rgb_through_the_reader() {
    // 3x2 RGB with distinct values per pixel and channel, including values outside 0...1.
    let pixels: Vec<f32> = (0..18).map(|i| i as f32 * 0.25 - 1.0).collect();
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Grbg),
        exposure_time: Some(300.0),
        frame_type: Some(FrameType::DarkFlat),
        gain: Some(100.0),
        sensor_temperature: Some(-10.0),
        filter: Some("Dual Band".into()),
        date_obs: Some("2026-10-24T21:13:05".into()),
        header_cards: raw_cards(&[("TELESCOP", "'NGC 7000'")]),
        ..ImageMetadata::default()
    };
    let original = image(3, 2, 3, pixels, metadata);

    let bytes = FitsWriter.encode(&original);

    assert_eq!(bytes.len() % 2880, 0);
    assert_eq!(decode(&bytes), original);
}

#[test]
fn round_trips_electron_gain_and_iso_as_egain_and_isospeed_cards() {
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        gain: Some(120.0),
        electron_gain: Some(0.25),
        iso: Some(1600.0),
        ..ImageMetadata::default()
    };
    let original = image(2, 1, 1, vec![0.25, 0.75], metadata);

    let bytes = FitsWriter.encode(&original);

    assert_eq!(entry(&bytes, "EGAIN").as_deref(), Some("0.25"));
    assert_eq!(entry(&bytes, "ISOSPEED").as_deref(), Some("1600.0"));
    assert_eq!(keywords(&bytes).iter().filter(|k| *k == "GAIN").count(), 1);
    assert_eq!(decode(&bytes), original);
}

#[test]
fn round_trips_mono_with_two_axes() {
    // 4x3 mono with values below 0 and above 1.
    let pixels = vec![
        -2.5, 0.0, 0.5, 1.0, 7.0, 0.25, -0.125, 3.0, 0.75, 1.5, -1.0, 0.001,
    ];
    let original = image(4, 3, 1, pixels, ImageMetadata::default());

    let bytes = FitsWriter.encode(&original);

    let keywords = keywords(&bytes);
    assert!(keywords.contains(&"NAXIS".to_string()));
    assert!(!keywords.contains(&"NAXIS3".to_string()));
    assert_eq!(entry(&bytes, "NAXIS").as_deref(), Some("2"));
    assert_eq!(decode(&bytes), original);
}

#[test]
fn round_trips_mono_with_odd_height_and_bayer_pattern() {
    // With an odd row count the flip keeps every row's parity, so the pattern must stay RGGB in the file.
    let pixels: Vec<f32> = (0..9).map(|i| i as f32 * 0.125).collect();
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        exposure_time: Some(60.0),
        ..ImageMetadata::default()
    };
    let original = image(3, 3, 1, pixels, metadata);

    let bytes = FitsWriter.encode(&original);

    assert_eq!(decode(&bytes), original);
    assert_eq!(entry(&bytes, "BAYERPAT").as_deref(), Some("'RGGB    '"));
}

#[test]
fn writes_row_order_bayer_pattern_and_image_type_as_cards() {
    // Two rows: the file starts with the buffer's bottom row, so the RGGB cell [R G / G B] reads [G B / R G] there.
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        frame_type: Some(FrameType::DarkFlat),
        filter: Some("L".into()),
        ..ImageMetadata::default()
    };
    let bytes = FitsWriter.encode(&image(2, 2, 1, vec![0.0, 1.0, 2.0, 3.0], metadata));

    assert_eq!(entry(&bytes, "ROWORDER").as_deref(), Some("'BOTTOM-UP'"));
    assert_eq!(entry(&bytes, "BAYERPAT").as_deref(), Some("'GBRG    '"));
    assert_eq!(entry(&bytes, "XBAYROFF").as_deref(), Some("0"));
    assert_eq!(entry(&bytes, "YBAYROFF").as_deref(), Some("0"));
    assert_eq!(entry(&bytes, "IMAGETYP").as_deref(), Some("'Dark Flat'"));
    assert_eq!(entry(&bytes, "FILTER").as_deref(), Some("'L       '"));
}

#[test]
fn writes_numbers_with_an_upper_case_exponent_and_reads_them_back() {
    // FITS allows only E or D as exponent letter; Swift prints 3e-05 and so does this writer, in upper case.
    let metadata = ImageMetadata {
        exposure_time: Some(3e-05),
        gain: Some(1.5e20),
        sensor_temperature: Some(-1.25e-7),
        ..ImageMetadata::default()
    };
    let bytes = FitsWriter.encode(&image(1, 1, 1, vec![0.5], metadata.clone()));

    assert_eq!(entry(&bytes, "EXPTIME").as_deref(), Some("3E-05"));
    assert_eq!(entry(&bytes, "GAIN").as_deref(), Some("1.5E+20"));
    assert_eq!(entry(&bytes, "CCD-TEMP").as_deref(), Some("-1.25E-07"));
    assert_eq!(decode(&bytes).metadata, metadata);
}

#[test]
fn writes_numbers_like_swift_does() {
    // Swift's description of a Double: shortest round-trip digits, decimal between 1e-4 and 2^53, else exponent form.
    for (value, expected) in [
        (0.0001, "0.0001"),
        (0.000099999, "9.9999E-05"),
        (1e15, "1000000000000000.0"),
        (9.99e15, "9.99E+15"),
        (9007199254740992.0, "9007199254740992.0"),
        (1e16, "1E+16"),
        (1e300, "1E+300"),
        (100.0, "100.0"),
        (-0.0, "-0.0"),
        (0.0, "0.0"),
        (123456.789, "123456.789"),
        (0.1 + 0.2, "0.30000000000000004"),
        (5e-324, "5E-324"),
        // The literal 83.82208333333333 is the same double as ...332; Swift prints the latter.
        (83.82208333333333, "83.82208333333332"),
    ] {
        let metadata = ImageMetadata {
            gain: Some(value),
            ..ImageMetadata::default()
        };
        let bytes = FitsWriter.encode(&image(1, 1, 1, vec![0.5], metadata));
        assert_eq!(
            entry(&bytes, "GAIN").as_deref(),
            Some(expected),
            "{value:e}"
        );
    }
}

#[test]
fn writes_no_card_for_non_finite_numbers() {
    let metadata = ImageMetadata {
        exposure_time: Some(f64::NAN),
        gain: Some(f64::INFINITY),
        sensor_temperature: Some(f64::NEG_INFINITY),
        ..ImageMetadata::default()
    };
    let bytes = FitsWriter.encode(&image(1, 1, 1, vec![0.5], metadata));
    let keywords = keywords(&bytes);

    assert!(
        keywords.contains(&"BITPIX".to_string()),
        "a header was written"
    );
    for keyword in ["EXPTIME", "GAIN", "CCD-TEMP"] {
        assert!(!keywords.contains(&keyword.to_string()), "{keyword}");
    }
    let decoded = decode(&bytes).metadata;
    assert!(
        decoded.exposure_time.is_none()
            && decoded.gain.is_none()
            && decoded.sensor_temperature.is_none()
    );
}

#[test]
fn writes_the_bayer_pattern_seen_from_the_first_file_row() {
    use BayerPattern::*;
    // (pattern in the buffer, buffer height, pattern of the file's first row)
    for (pattern, height, expected) in [
        (Rggb, 1, Rggb),
        (Rggb, 2, Gbrg),
        (Rggb, 3, Rggb),
        (Rggb, 4, Gbrg),
        (Bggr, 2, Grbg),
        (Grbg, 2, Bggr),
        (Gbrg, 3, Gbrg),
    ] {
        let metadata = ImageMetadata {
            bayer_pattern: Some(pattern),
            ..ImageMetadata::default()
        };
        let bytes = FitsWriter.encode(&image(2, height, 1, vec![0.0; 2 * height], metadata));

        assert_eq!(
            entry(&bytes, "BAYERPAT"),
            Some(format!("'{}    '", expected.as_str().to_uppercase())),
            "{pattern:?} height {height}"
        );
    }
}

#[test]
fn drops_header_cards_that_cannot_be_written_as_fixed_format() {
    // A string card is 10 + raw.len() wide: 70 characters fit exactly into 80, 71 do not.
    let fitting = format!("'{}'", "a".repeat(68));
    let too_wide = format!("'{}'", "a".repeat(69));
    let metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        gain: Some(100.0),
        header_cards: raw_cards(&[
            ("OBJECT", "'Zeta Oph'"),
            ("TELESCOP", "'RC8'"),
            ("FITS80", &fitting),
            ("FITS81", &too_wide), // line length limit
            ("NINECHARS", "1"),
            ("TOOLONGKEY", "'x'"),             // keyword limit is 8
            ("ASCII", "'M42 \u{2013} Orion'"), // non-ASCII becomes "?"
            ("NAXIS1", "99"),
            ("BITPIX", "8"),
            ("ROWORDER", "'TOP-DOWN'"),
            ("END", ""),
            ("SIMPLE", "F"), // structural
            ("GAIN", "999"),
            ("BAYERPAT", "'BGGR'"),
            ("XBAYROFF", "1"), // typed fields are set, so the cards are stale
        ]),
        ..ImageMetadata::default()
    };
    let bytes = FitsWriter.encode(&image(1, 1, 1, vec![0.5], metadata));

    assert_eq!(
        keywords(&bytes),
        [
            "SIMPLE", "BITPIX", "NAXIS", "NAXIS1", "NAXIS2", "ROWORDER", "BAYERPAT", "XBAYROFF",
            "YBAYROFF", "GAIN", "ASCII", "FITS80", "OBJECT", "TELESCOP", "END",
        ]
    );
    assert_eq!(entry(&bytes, "SIMPLE").as_deref(), Some("T"));
    assert_eq!(entry(&bytes, "BITPIX").as_deref(), Some("-32"));
    assert_eq!(entry(&bytes, "NAXIS1").as_deref(), Some("1"));
    assert_eq!(entry(&bytes, "ROWORDER").as_deref(), Some("'BOTTOM-UP'"));
    assert_eq!(entry(&bytes, "BAYERPAT").as_deref(), Some("'RGGB    '"));
    assert_eq!(entry(&bytes, "XBAYROFF").as_deref(), Some("0"));
    assert_eq!(entry(&bytes, "GAIN").as_deref(), Some("100.0"));
    assert_eq!(entry(&bytes, "ASCII").as_deref(), Some("'M42 ? Orion'"));
    assert_eq!(entry(&bytes, "FITS80"), Some(fitting));
    assert_eq!(header_cards(&bytes).len() % 36, 0);
}

#[test]
fn writes_unreadable_typed_cards_back_and_reads_them_again() {
    // Values the typed fields cannot hold stay raw cards; they come back exactly as they went in.
    let cards = [
        ("BAYERPAT", "'XTRANS'"),
        ("XBAYROFF", "1"),
        ("YBAYROFF", "0"),
        ("EXPTIME", "'n/a'"),
        ("EXPOSURE", "'long'"),
        ("IMAGETYP", "'Snapshot'"),
        ("FRAMETYP", "'Preview'"),
        ("GAIN", "'high'"),
        ("CCD-TEMP", "cold"),
    ];
    let metadata = ImageMetadata {
        header_cards: raw_cards(&cards),
        ..ImageMetadata::default()
    };
    let original = image(1, 2, 1, vec![0.25, 0.75], metadata);

    let bytes = FitsWriter.encode(&original);

    for (keyword, raw) in cards {
        let found: Vec<String> = header_entries(&bytes)
            .into_iter()
            .filter(|(k, _)| k == keyword)
            .map(|(_, v)| v)
            .collect();
        assert_eq!(found, [raw], "{keyword}");
    }
    let decoded = decode(&bytes);
    assert_eq!(decoded, original);
    assert!(
        decoded.metadata.bayer_pattern.is_none()
            && decoded.metadata.gain.is_none()
            && decoded.metadata.frame_type.is_none()
    );
}

#[test]
fn round_trips_unreadable_typed_cards_through_an_existing_file() {
    let fits = make_fits(
        &cards(&[
            ("SIMPLE", "T"),
            ("BITPIX", "8"),
            ("NAXIS", "2"),
            ("NAXIS1", "1"),
            ("NAXIS2", "2"),
            ("BAYERPAT", "'XTRANS  '"),
            ("XBAYROFF", "1"),
            ("GAIN", "'high'"),
            ("IMAGETYP", "'Snapshot'"),
            ("EXPOSURE", "'n/a'"),
        ]),
        &[0, 255],
    );

    let first = decode(&fits);
    let second = decode(&FitsWriter.encode(&first));

    assert_eq!(
        first.metadata.header_cards,
        raw_cards(&[
            ("BAYERPAT", "'XTRANS  '"),
            ("XBAYROFF", "1"),
            ("GAIN", "'high'"),
            ("IMAGETYP", "'Snapshot'"),
            ("EXPOSURE", "'n/a'"),
        ])
    );
    assert_eq!(second, first);
}

#[test]
fn round_trips_nan_and_infinity_bit_for_bit() {
    // `==` on ImageBuffer never matches NaN, so compare the raw bit patterns.
    let pixels = vec![
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.5,
        0.0,
        f32::NAN,
    ];
    let original = image(3, 2, 1, pixels.clone(), ImageMetadata::default());

    let decoded = decode(&FitsWriter.encode(&original));

    let bits = |values: &[f32]| values.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(decoded.pixels()), bits(&pixels));
}

#[test]
fn produces_a_well_formed_header_and_block_aligned_data() {
    let pixels: Vec<f32> = (0..6).map(|i| i as f32 + 0.5).collect();
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        filter: Some("L".into()),
        header_cards: raw_cards(&[("TELESCOP", "'M42'")]),
        ..ImageMetadata::default()
    };
    let bytes = FitsWriter.encode(&image(3, 2, 1, pixels.clone(), metadata));

    // The header ends with the first block that holds the END card.
    let cards = header_cards(&bytes);
    let end_index = cards
        .iter()
        .position(|c| c.starts_with("END") && c[3..].bytes().all(|b| b == b' '))
        .expect("an END card");
    // Cut by position, so any card that is not exactly 80 bytes shifts the following ones off their grid.
    assert_eq!(cards.len() % 36, 0);
    assert!(cards[..end_index].iter().all(|c| c[8..].starts_with("= ")));
    let header_end = cards.len() * 80;
    assert_eq!(header_end % 2880, 0);
    // Everything after END up to the block end is spaces.
    assert!(
        bytes[(end_index + 1) * 80..header_end]
            .iter()
            .all(|&b| b == b' ')
    );
    // Data starts right after the header with the file's first row, which is the image's bottom row.
    let first = u32::from_be_bytes(bytes[header_end..header_end + 4].try_into().unwrap());
    assert_eq!(f32::from_bits(first), pixels[3]);
    assert_eq!((bytes.len() - header_end) % 2880, 0);
}

#[test]
fn fails_with_the_reason_for_a_missing_directory() {
    let dir = TempDir::new();
    let missing = dir.file("nope/out.fits");
    let original = image(1, 1, 1, vec![0.5], ImageMetadata::default());

    match FitsWriter.write(&original, &missing) {
        Err(ImageFileError::WriteFailed { file, reason }) => {
            assert_eq!(file, "out.fits");
            assert!(reason.is_some_and(|reason| !reason.is_empty()));
        }
        other => panic!("writing into a missing folder must fail with WriteFailed, got {other:?}"),
    }
}

#[test]
fn tells_a_full_disk_from_other_write_failures() {
    use std::io::{Error, ErrorKind};
    let path = std::path::Path::new("/tmp/00000-light.fits");

    assert_eq!(
        ImageFileError::writing(path, &Error::from(ErrorKind::StorageFull)),
        ImageFileError::OutOfSpace("00000-light.fits".into())
    );
    assert_eq!(
        ImageFileError::writing(path, &Error::from(ErrorKind::QuotaExceeded)),
        ImageFileError::OutOfSpace("00000-light.fits".into())
    );
    let denied = Error::from(ErrorKind::PermissionDenied);
    assert_eq!(
        ImageFileError::writing(path, &denied),
        ImageFileError::WriteFailed {
            file: "00000-light.fits".into(),
            reason: Some(denied.to_string())
        }
    );
}

#[test]
fn the_error_messages_name_the_file_and_the_cause() {
    let full = ImageFileError::OutOfSpace("00000-light.fits".into()).to_string();
    assert!(
        full.contains("00000-light.fits") && full.contains("space"),
        "{full}"
    );
    let failed = ImageFileError::WriteFailed {
        file: "a.fits".into(),
        reason: Some("Permission denied".into()),
    }
    .to_string();
    assert!(
        failed.contains("a.fits") && failed.contains("Permission denied"),
        "{failed}"
    );
}

#[test]
fn writing_replaces_a_file_whole_and_leaves_no_temporary_file_behind() {
    let dir = TempDir::new();
    let path = dir.write("frame.fits", b"old content that is no FITS file");
    let original = image(2, 2, 1, vec![0.1, 0.2, 0.3, 0.4], ImageMetadata::default());

    FitsWriter.write(&original, &path).unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), FitsWriter.encode(&original));
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["frame.fits"]);
}

#[test]
fn the_size_of_a_file_is_known_without_its_pixels() {
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        filter: Some("L".into()),
        header_cards: raw_cards(&[("TELESCOP", "'M42'")]),
        ..ImageMetadata::default()
    };
    for (width, height, channels) in [(3, 2, 1), (5, 7, 3), (1, 1, 1)] {
        let original = image(
            width,
            height,
            channels,
            vec![0.5; width * height * channels],
            metadata.clone(),
        );
        let size = FitsWriter::encoded_size(width, height, channels, &metadata);
        assert!(size >= 2 * 2880 && size.is_multiple_of(2880), "{size}");
        assert_eq!(size, FitsWriter.encode(&original).len());
    }
}

#[test]
fn a_file_of_several_bands_is_the_bytes_of_an_encode() {
    // Several times the bytes `write` hands to the file at a time, and a data size that is no multiple of a block.
    let (width, height, channels) = (1501, 701, 3);
    let pixels: Vec<f32> = (0..width * height * channels)
        .map(|index| (index % 4099) as f32 / 4099.0 - 0.25)
        .collect();
    let original = image(width, height, channels, pixels, ImageMetadata::default());
    let dir = TempDir::new();
    let path = dir.file("large.fits");
    FitsWriter.write(&original, &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), FitsWriter.encode(&original));
}
