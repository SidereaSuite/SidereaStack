//! Port of `XISFWriterTests`: what the writer makes of an image, read back by the reader.

mod common;

use std::path::Path;

use common::*;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{
    ImageFileError, ImageFormatRegistry, ImageReader, ImageWriter, XisfReader, XisfWriter,
};

/// The XML header of an encoded file: the bytes after the preamble up to the first padding zero.
fn header_text(bytes: &[u8]) -> String {
    let xml: Vec<u8> = bytes[16..]
        .iter()
        .copied()
        .take_while(|&b| b != 0)
        .collect();
    String::from_utf8(xml).unwrap()
}

fn bits(image: &ImageBuffer) -> Vec<u32> {
    image.pixels().iter().map(|v| v.to_bits()).collect()
}

#[test]
fn round_trips_pixels_and_metadata_exactly() {
    let mut metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Grbg),
        exposure_time: Some(120.5),
        frame_type: Some(FrameType::Dark),
        gain: Some(100.0),
        sensor_temperature: Some(-10.0),
        filter: Some("L & <Ha>".into()),
        date_obs: Some("2026-10-24T21:13:05.123".into()),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("INSTRUME".into(), "'ASI \"2600\"'".into());
    metadata
        .header_cards
        .insert("TELESCOP".into(), "'M 31'".into());
    let pixels = vec![-0.25, 0.0, 0.5, 1.75, f32::NAN, 0.125];
    let image = ImageBuffer::new(2, 3, 1, pixels)
        .unwrap()
        .with_metadata(metadata);

    let decoded = XisfReader.decode(&XisfWriter.encode(&image)).unwrap();

    assert_eq!(decoded.metadata, image.metadata);
    assert_eq!(bits(&decoded), bits(&image));
    assert_eq!((decoded.width(), decoded.height()), (2, 3));
}

#[test]
fn round_trips_electron_gain_and_iso() {
    let metadata = ImageMetadata {
        gain: Some(120.0),
        electron_gain: Some(0.25),
        iso: Some(1600.0),
        ..ImageMetadata::default()
    };
    let image = ImageBuffer::new(1, 1, 1, vec![0.5])
        .unwrap()
        .with_metadata(metadata.clone());
    let decoded = XisfReader.decode(&XisfWriter.encode(&image)).unwrap();
    assert_eq!(decoded.metadata, metadata);
}

#[test]
fn writes_the_bayer_pattern_of_the_top_left_pixel_without_offsets_at_an_even_height() {
    // At an even height a FITS-style row flip would move the pattern by one row; XISF rows are top-down, so it must not.
    let pattern = BayerPattern::Rggb.shifted(1, 1);
    let image = ImageBuffer::new(2, 2, 1, vec![0.1, 0.2, 0.3, 0.4])
        .unwrap()
        .with_metadata(ImageMetadata {
            bayer_pattern: Some(pattern),
            ..ImageMetadata::default()
        });

    let bytes = XisfWriter.encode(&image);
    let header = header_text(&bytes);

    assert_eq!(
        XisfReader.decode(&bytes).unwrap().metadata.bayer_pattern,
        Some(pattern)
    );
    // FITS pads string values to eight characters: 'BGGR    '.
    let expected = format!(
        r#"<FITSKeyword name="BAYERPAT" value="'{} "#,
        pattern.as_str().to_uppercase()
    );
    assert!(header.contains(&expected), "{header}");
    assert!(header.contains(r#"<FITSKeyword name="XBAYROFF" value="0""#));
    assert!(header.contains(r#"<FITSKeyword name="YBAYROFF" value="0""#));
}

#[test]
fn round_trips_rgb_planes() {
    let pixels: Vec<f32> = (0..12).map(|i| i as f32 / 12.0).collect();
    let image = ImageBuffer::new(2, 2, 3, pixels.clone()).unwrap();
    let decoded = XisfReader.decode(&XisfWriter.encode(&image)).unwrap();
    assert_eq!(decoded.channel_count(), 3);
    assert_eq!(decoded.pixels(), pixels);
}

#[test]
fn the_header_names_the_creator_and_the_creation_time() {
    let bytes = XisfWriter.encode(&ImageBuffer::new(1, 1, 1, vec![1.0]).unwrap());
    let header = header_text(&bytes);

    assert!(header.contains(
        r#"<Property id="XISF:CreatorApplication" type="String" value="Siderea Stack"/>"#
    ));
    // Both are required in a file's `<Metadata>`; the time is UTC and of fixed length, so `encoded_size` stays exact.
    let marker = r#"<Property id="XISF:CreationTime" type="TimePoint" value=""#;
    let start = header.find(marker).expect("a creation time") + marker.len();
    let time = &header[start..start + 20];
    assert!(header[start + 20..].starts_with("\"/>"), "{time}");
    let digits: Vec<bool> = time.chars().map(|c| c.is_ascii_digit()).collect();
    assert_eq!(
        digits,
        "dddd-dd-ddTdd:dd:ddZ"
            .chars()
            .map(|c| c == 'd')
            .collect::<Vec<_>>(),
        "{time}"
    );
    // The time is now (within a year of the average calendar: the test must not depend on New Year's Eve).
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let year: u64 = time[..4].parse().unwrap();
    assert!(year.abs_diff(1970 + seconds / 31_556_952) <= 1, "{time}");
}

#[test]
fn starts_the_data_on_a_4096_byte_boundary() {
    let bytes = XisfWriter.encode(&ImageBuffer::new(1, 1, 1, vec![1.0]).unwrap());
    assert_eq!(&bytes[..8], b"XISF0100");
    assert_eq!(bytes.len(), 4096 + 4);
}

#[test]
fn a_wide_header_pushes_the_data_to_the_next_boundary() {
    let mut metadata = ImageMetadata::default();
    for index in 0..200 {
        metadata
            .header_cards
            .insert(format!("KEY{index}"), format!("'value number {index}'"));
    }
    let image = ImageBuffer::new(1, 1, 1, vec![0.5])
        .unwrap()
        .with_metadata(metadata);

    let bytes = XisfWriter.encode(&image);
    let decoded = XisfReader.decode(&bytes).unwrap();

    assert_eq!(bytes.len() % 4096, 4);
    assert!(bytes.len() > 4096 + 4);
    assert_eq!(decoded.pixels(), [0.5]);
    // FITS keywords are at most 8 characters, which all 200 of these (KEY0...KEY199) fit.
    assert_eq!(decoded.metadata.header_cards.len(), 200);
}

#[test]
fn the_encoded_size_is_exact() {
    let image = ImageBuffer::new(37, 23, 3, vec![0.25; 37 * 23 * 3])
        .unwrap()
        .with_metadata(ImageMetadata {
            filter: Some("Ha".into()),
            ..ImageMetadata::default()
        });
    assert_eq!(
        XisfWriter::encoded_size(37, 23, 3, &image.metadata),
        XisfWriter.encode(&image).len()
    );
}

#[test]
fn the_format_registry_knows_xisf_for_reading_and_writing() {
    let registry = ImageFormatRegistry::portable();
    assert!(registry.reader_for(Path::new("/tmp/frame.XISF")).is_some());
    assert!(registry.writer_for(Path::new("/tmp/frame.XISF")).is_some());
}

#[test]
fn writes_and_reads_a_file_on_disk() {
    let dir = TempDir::new();
    let path = dir.file("XISFTests.xisf");
    let image = ImageBuffer::new(3, 2, 1, vec![0.0, 0.1, 0.2, 0.3, 0.4, 0.5]).unwrap();

    XisfWriter.write(&image, &path).unwrap();

    assert_eq!(XisfReader.read(&path).unwrap().pixels(), image.pixels());
}

#[test]
fn writing_into_a_missing_folder_gives_write_failed() {
    let dir = TempDir::new();
    let missing = dir.file("nope/out.xisf");
    let image = ImageBuffer::new(1, 1, 1, vec![0.5]).unwrap();

    match XisfWriter.write(&image, &missing) {
        Err(ImageFileError::WriteFailed { file, reason }) => {
            assert_eq!(file, "out.xisf");
            assert!(reason.is_some_and(|text| !text.is_empty()));
        }
        other => panic!("expected WriteFailed, got {other:?}"),
    }
}

#[test]
fn a_missing_file_is_a_read_error_naming_the_file() {
    let dir = TempDir::new();
    match XisfReader.read(&dir.file("absent.xisf")) {
        Err(ImageFileError::ReadFailed { file, .. }) => assert_eq!(file, "absent.xisf"),
        other => panic!("expected ReadFailed, got {other:?}"),
    }
}
