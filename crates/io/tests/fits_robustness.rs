//! Broken files give a descriptive error and never a panic; the header's claims are checked against the file before
//! any pixel memory is reserved (new in the Rust port; the Swift reader trapped on some of these).

mod common;

use common::*;
use stack_core::ImageBuffer;
use stack_io::{FitsReader, FitsWriter, ImageFileError, ImageReader};

fn float_file(width: usize, height: usize, planes: usize) -> Vec<u8> {
    let mut header = cards(&[("SIMPLE", "T"), ("BITPIX", "-32")]);
    header.push(card("NAXIS", if planes == 1 { "2" } else { "3" }));
    header.push(card("NAXIS1", &width.to_string()));
    header.push(card("NAXIS2", &height.to_string()));
    if planes != 1 {
        header.push(card("NAXIS3", &planes.to_string()));
    }
    let data = float_bytes(&vec![0.5; width * height * planes]);
    make_fits(&header, &data)
}

fn corrupt_message(result: Result<ImageBuffer, ImageFileError>) -> String {
    match result {
        Err(ImageFileError::CorruptFile(detail)) => detail.english,
        other => panic!("expected CorruptFile, got {other:?}"),
    }
}

#[test]
fn a_header_that_claims_more_data_than_the_file_has_is_refused_before_any_allocation() {
    // 10^6 x 10^6 float pixels would be 4 TB: an allocation before the size check would abort the process.
    let header = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", "-32"),
        ("NAXIS", "2"),
        ("NAXIS1", "1000000"),
        ("NAXIS2", "1000000"),
    ]);
    let bytes = make_fits(&header, &[0; 16]);
    let dir = TempDir::new();
    let path = dir.write("huge.fits", &bytes);

    assert_eq!(
        corrupt_message(FitsReader.decode(&bytes)),
        "Data section is truncated"
    );
    assert_eq!(
        corrupt_message(FitsReader.read(&path)),
        "Data section is truncated"
    );
    assert_eq!(
        corrupt_message(FitsReader.read_rows(0..10, &path)),
        "Data section is truncated"
    );
    assert!(FitsReader.validate_data_section(&path).is_err());
    // The header alone is fine to read: no pixel is touched.
    let info = FitsReader.read_info(&path).unwrap();
    assert_eq!((info.width, info.height), (1_000_000, 1_000_000));
}

#[test]
fn a_geometry_that_overflows_is_refused() {
    let header = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", "-64"),
        ("NAXIS", "3"),
        ("NAXIS1", "4611686018427387904"),
        ("NAXIS2", "4611686018427387904"),
        ("NAXIS3", "3"),
    ]);
    let bytes = make_fits(&header, &[]);
    let dir = TempDir::new();
    let path = dir.write("overflow.fits", &bytes);

    assert_eq!(
        corrupt_message(FitsReader.decode(&bytes)),
        "FITS image geometry is invalid"
    );
    assert_eq!(
        corrupt_message(FitsReader.read(&path)),
        "FITS image geometry is invalid"
    );
    assert!(FitsReader.read_info(&path).is_err());
    assert!(FitsReader.read_rows(0..1, &path).is_err());
}

#[test]
fn unsupported_layouts_are_named() {
    let decode = |extra: &[(&str, &str)]| FitsReader.decode(&make_fits(&cards(extra), &[0; 64]));
    let base = |bitpix: &'static str, naxis: &'static str| {
        vec![
            ("SIMPLE", "T"),
            ("BITPIX", bitpix),
            ("NAXIS", naxis),
            ("NAXIS1", "2"),
            ("NAXIS2", "2"),
        ]
    };
    let unsupported = |result: Result<ImageBuffer, ImageFileError>| match result {
        Err(ImageFileError::UnsupportedFormat(detail)) => detail.english,
        other => panic!("expected UnsupportedFormat, got {other:?}"),
    };

    assert_eq!(unsupported(decode(&base("12", "2"))), "FITS with BITPIX=12");
    assert_eq!(
        unsupported(decode(&base("8", "1"))),
        "FITS with NAXIS=1 and 1 planes"
    );
    let mut two_planes = base("8", "3");
    two_planes.push(("NAXIS3", "2"));
    assert_eq!(
        unsupported(decode(&two_planes)),
        "FITS with NAXIS=3 and 2 planes"
    );
    let mut no_planes = base("8", "3");
    no_planes.retain(|(k, _)| *k != "NAXIS3");
    assert_eq!(
        unsupported(decode(&no_planes)),
        "FITS with NAXIS=3 and 0 planes"
    );
    let mut negative = base("8", "2");
    negative[3] = ("NAXIS1", "-4");
    assert!(matches!(
        decode(&negative),
        Err(ImageFileError::UnsupportedFormat(_))
    ));
    let mut zero = base("8", "2");
    zero[4] = ("NAXIS2", "0");
    assert!(matches!(
        decode(&zero),
        Err(ImageFileError::UnsupportedFormat(_))
    ));
}

#[test]
fn a_header_without_the_required_keywords_is_corrupt() {
    for missing in ["BITPIX", "NAXIS", "NAXIS1", "NAXIS2"] {
        let list: Vec<(&str, &str)> = [
            ("SIMPLE", "T"),
            ("BITPIX", "8"),
            ("NAXIS", "2"),
            ("NAXIS1", "2"),
            ("NAXIS2", "2"),
        ]
        .into_iter()
        .filter(|(k, _)| *k != missing)
        .collect();
        let detail = corrupt_message(FitsReader.decode(&make_fits(&cards(&list), &[0; 4])));
        assert_eq!(
            detail, "Missing BITPIX or NAXIS keywords",
            "without {missing}"
        );
    }
    // A number that is no integer.
    let list = [
        ("SIMPLE", "T"),
        ("BITPIX", "8"),
        ("NAXIS", "2"),
        ("NAXIS1", "2.0"),
        ("NAXIS2", "2"),
    ];
    assert!(
        FitsReader
            .decode(&make_fits(&cards(&list), &[0; 4]))
            .is_err()
    );
}

#[test]
fn a_header_without_end_that_never_stops_is_refused_at_the_limit() {
    let mut bytes = vec![b' '; 1001 * 2880];
    bytes[..80].copy_from_slice(&{
        let mut card = card("SIMPLE", "T").into_bytes();
        card.resize(80, b' ');
        card
    });
    let dir = TempDir::new();
    let path = dir.write("endless.fits", &bytes);

    assert_eq!(
        corrupt_message(FitsReader.read(&path)),
        "FITS header is too long"
    );
    assert!(FitsReader.read_info(&path).is_err());
}

#[test]
fn files_that_are_too_short_to_hold_a_header_are_corrupt() {
    let dir = TempDir::new();
    for (name, bytes) in [
        ("empty.fits", vec![]),
        ("one-card.fits", b"SIMPLE  =                    T".to_vec()),
        ("block-minus-one.fits", vec![b' '; 2879]),
    ] {
        let path = dir.write(name, &bytes);
        assert!(
            matches!(FitsReader.read(&path), Err(ImageFileError::CorruptFile(_))),
            "{name}"
        );
        assert!(
            matches!(
                FitsReader.read_info(&path),
                Err(ImageFileError::CorruptFile(_))
            ),
            "{name}"
        );
        assert!(
            matches!(
                FitsReader.decode(&bytes),
                Err(ImageFileError::CorruptFile(_))
            ),
            "{name}"
        );
    }
}

#[test]
fn a_file_cut_at_any_length_is_an_error_or_the_image_never_a_panic() {
    let image = ImageBuffer::new(3, 2, 3, (0..18).map(|v| v as f32).collect()).unwrap();
    let bytes = FitsWriter.encode(&image);
    let data_start = bytes.len() - 2880;
    let data_end = data_start + 18 * 4;
    let dir = TempDir::new();
    for length in
        (0..bytes.len())
            .step_by(7)
            .chain([data_end - 1, data_end, data_end + 1, bytes.len() - 1])
    {
        let cut = &bytes[..length];
        let from_bytes = FitsReader.decode(cut);
        let path = dir.write("cut.fits", cut);
        let from_file = FitsReader.read(&path);
        // The data must lie in the file; the padding of the last block may be missing.
        let expected_ok = length >= data_end;
        assert_eq!(from_bytes.is_ok(), expected_ok, "decode of {length} bytes");
        assert_eq!(from_file.is_ok(), expected_ok, "read of {length} bytes");
        if expected_ok {
            assert_eq!(from_bytes.unwrap().pixels(), image.pixels());
        }
        let _ = FitsReader.read_info(&path);
        let _ = FitsReader.read_rows(0..1, &path);
        let _ = FitsReader.validate_data_section(&path);
    }
}

#[test]
fn trailing_bytes_after_the_data_are_ignored() {
    let mut bytes = float_file(3, 2, 1);
    bytes.extend_from_slice(b"extra HDU or junk");
    assert_eq!(FitsReader.decode(&bytes).unwrap().pixels(), &[0.5; 6]);
}

#[test]
fn damaged_headers_never_panic() {
    // Deterministic pseudo-random damage to the header block of an RGB file with world coordinates.
    let metadata = {
        use stack_core::wcs::{Matrix, PixelPoint, Wcs};
        use stack_core::{ImageMetadata, SkyCoordinate};
        ImageMetadata {
            exposure_time: Some(30.0),
            pointing: Some(SkyCoordinate::new(10.0, 20.0)),
            wcs: Some(Wcs {
                crval: SkyCoordinate::new(10.0, 20.0),
                crpix: PixelPoint { x: 2.0, y: 1.0 },
                cd: Matrix {
                    m11: -0.001,
                    m12: 0.0,
                    m21: 0.0,
                    m22: -0.001,
                },
                sip: None,
            }),
            ..ImageMetadata::default()
        }
    };
    let image = ImageBuffer::filled(4, 3, 3, 0.5)
        .unwrap()
        .with_metadata(metadata);
    let original = FitsWriter.encode(&image);
    assert!(
        original.len() >= 2 * 2880,
        "a header block and a data block"
    );
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..3000 {
        let mut bytes = original.clone();
        for _ in 0..(1 + next() % 4) {
            let position = (next() % 2880) as usize;
            bytes[position] = (next() % 256) as u8;
        }
        let _ = FitsReader.decode(&bytes);
    }
}
