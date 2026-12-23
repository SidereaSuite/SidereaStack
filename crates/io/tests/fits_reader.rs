//! Port of `FITSReaderTests`, `FITSRowReadingTests` and `HeaderNumberTests` (IOTests.swift, HeaderNumberTests.swift).
//! The Swift test `manyRowReadsDoNotPileUpMemory` is not ported: it guards against autoreleased `Data` on Apple
//! platforms, a problem Rust does not have.

mod common;

use common::*;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsImageInfo, FitsReader, FitsWriter, ImageFileError};

fn is_corrupt<T: std::fmt::Debug>(result: Result<T, ImageFileError>) -> bool {
    matches!(result, Err(ImageFileError::CorruptFile(_)))
}

#[test]
fn normalizes_unsigned_16_bit_and_flips_rows() {
    // Unsigned 16-bit is stored as signed with BZERO 32768. File order is bottom row first.
    // Physical: 0, 65535 | 32768, 0.
    let data = int16_bytes(&[-32768, 32767, 0, -32768]);
    let fits = make_fits(
        &cards(&[
            ("SIMPLE", "T"),
            ("BITPIX", "16"),
            ("NAXIS", "2"),
            ("NAXIS1", "2"),
            ("NAXIS2", "2"),
            ("BZERO", "32768 / unsigned"),
        ]),
        &data,
    );

    let image = FitsReader.decode(&fits).unwrap();

    assert_eq!(
        (image.width(), image.height(), image.channel_count()),
        (2, 2, 1)
    );
    // The top row is the last row in the file.
    assert!((image.pixels()[0] - 32768.0 / 65535.0).abs() < 1e-6);
    assert_eq!(image.pixels()[1], 0.0);
    assert_eq!(image.pixels()[2], 0.0);
    assert_eq!(image.pixels()[3], 1.0);
}

#[test]
fn passes_float_data_through() {
    let fits = make_fits(
        &cards(&[
            ("SIMPLE", "T"),
            ("BITPIX", "-32"),
            ("NAXIS", "2"),
            ("NAXIS1", "2"),
            ("NAXIS2", "1"),
        ]),
        &float_bytes(&[0.125, 2.5]),
    );

    assert_eq!(FitsReader.decode(&fits).unwrap().pixels(), &[0.125, 2.5]);
}

#[test]
fn reads_every_bitpix_with_its_normalization() {
    // Two pixels in one row; BSCALE 2 and BZERO 10 apply before the normalization by the unsigned range of the type.
    let header = |bitpix: &str| {
        cards(&[
            ("SIMPLE", "T"),
            ("BITPIX", bitpix),
            ("NAXIS", "2"),
            ("NAXIS1", "2"),
            ("NAXIS2", "1"),
            ("BSCALE", "2"),
            ("BZERO", "10"),
        ])
    };
    let decode = |bitpix: &str, data: &[u8]| {
        FitsReader
            .decode(&make_fits(&header(bitpix), data))
            .unwrap()
            .into_pixels()
    };
    let scaled = |raw: f64, range: f64| ((raw * 2.0 + 10.0) / range) as f32;

    assert_eq!(
        decode("8", &[0, 255]),
        [scaled(0.0, 255.0), scaled(255.0, 255.0)]
    );
    assert_eq!(
        decode("16", &int16_bytes(&[-3, 300])),
        [scaled(-3.0, 65535.0), scaled(300.0, 65535.0)]
    );
    let int32: Vec<u8> = [-70_000_i32, 5]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    assert_eq!(
        decode("32", &int32),
        [
            scaled(-70_000.0, 4_294_967_295.0),
            scaled(5.0, 4_294_967_295.0)
        ]
    );
    let float32 = float_bytes(&[0.5, -4.0]);
    assert_eq!(
        decode("-32", &float32),
        [scaled(0.5, 1.0), scaled(-4.0, 1.0)]
    );
    let float64: Vec<u8> = [0.25_f64, 1e-3]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    assert_eq!(
        decode("-64", &float64),
        [scaled(0.25, 1.0), scaled(1e-3, 1.0)]
    );
}

#[test]
fn reads_capture_metadata_and_moves_the_bayer_pattern_with_the_row_flip() {
    // Two rows, bottom-up: after the flip the top-left pixel sits in the file's second row, so RGGB becomes GBRG.
    let fits = make_fits(
        &mono8_cards(
            2,
            &cards(&[
                ("BAYERPAT", "'RGGB    '"),
                ("IMAGETYP", "'Light Frame' / capture program"),
                ("EXPTIME", "120."),
                ("FILTER", "'L/Pro'"),
                ("TELESCOP", "'M 42'"),
            ]),
        ),
        &[0, 0, 0, 0],
    );

    let metadata = FitsReader.decode(&fits).unwrap().metadata;

    assert_eq!(metadata.bayer_pattern, Some(BayerPattern::Gbrg));
    assert_eq!(metadata.frame_type, Some(FrameType::Light));
    assert_eq!(metadata.exposure_time, Some(120.0));
    assert_eq!(metadata.filter.as_deref(), Some("L/Pro"));
    assert_eq!(
        metadata.header_cards,
        [("TELESCOP".to_string(), "'M 42'".to_string())].into()
    );
}

#[test]
fn keeps_rows_and_bayer_pattern_for_top_down_files() {
    let fits = make_fits(
        &cards(&[
            ("SIMPLE", "T"),
            ("BITPIX", "8"),
            ("NAXIS", "2"),
            ("NAXIS1", "1"),
            ("NAXIS2", "2"),
            ("ROWORDER", "'TOP-DOWN'"),
            ("BAYERPAT", "'RGGB'"),
        ]),
        &[0, 255],
    );

    let image = FitsReader.decode(&fits).unwrap();

    assert_eq!(image.pixels(), &[0.0, 1.0]);
    assert_eq!(image.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

// The cell at the file position (XBAYROFF, YBAYROFF) starts as RGGB = [R G / G B]. An odd X offset swaps the columns,
// an odd Y offset the rows. A bottom-up file also moves its top row to the file's last row (height - 1), which adds
// that many rows to the Y shift.
#[test]
fn applies_bayer_offsets_relative_to_the_file() {
    use BayerPattern::*;
    // (ROWORDER, height, XBAYROFF, YBAYROFF, expected)
    let cases = [
        ("TOP-DOWN", 2, 1, 0, Grbg),
        ("TOP-DOWN", 2, 0, 1, Gbrg),
        ("TOP-DOWN", 2, 1, 1, Bggr),
        ("TOP-DOWN", 2, 2, 4, Rggb), // even offsets change nothing
        ("TOP-DOWN", 2, 3, 0, Grbg), // 3 is odd
        ("BOTTOM-UP", 2, 1, 0, Bggr),
        ("BOTTOM-UP", 2, 0, 1, Rggb),
        ("BOTTOM-UP", 2, 1, 1, Grbg),
        ("BOTTOM-UP", 3, 0, 1, Gbrg),
        ("BOTTOM-UP", 3, 1, 0, Grbg),
    ];
    for (order, height, x, y, expected) in cases {
        let metadata = decode_metadata(
            &[
                card("ROWORDER", &format!("'{order}'")),
                card("BAYERPAT", "'RGGB'"),
                card("XBAYROFF", &x.to_string()),
                card("YBAYROFF", &y.to_string()),
            ],
            height,
        );
        assert_eq!(
            metadata.bayer_pattern,
            Some(expected),
            "{order} height {height} x {x} y {y}"
        );
    }
}

// A broken header must not crash the reader: an offset that is not a finite, integral number of sane size leaves the
// pattern unset, so BAYERPAT and both offsets stay behind as raw cards.
#[test]
fn keeps_bayer_cards_raw_when_an_offset_is_not_a_usable_integer() {
    for keyword in ["XBAYROFF", "YBAYROFF"] {
        for value in ["nan", "inf", "1e30", "-1e30", "1.5"] {
            let other = if keyword == "XBAYROFF" {
                "YBAYROFF"
            } else {
                "XBAYROFF"
            };
            let metadata = decode_metadata(
                &[
                    card("BAYERPAT", "'RGGB'"),
                    card(keyword, value),
                    card(other, "1"),
                ],
                2,
            );

            assert_eq!(metadata.bayer_pattern, None, "{keyword} {value}");
            let expected: std::collections::BTreeMap<String, String> = [
                ("BAYERPAT".to_string(), "'RGGB'".to_string()),
                (keyword.to_string(), value.to_string()),
                (other.to_string(), "1".to_string()),
            ]
            .into();
            assert_eq!(metadata.header_cards, expected, "{keyword} {value}");
        }
    }
}

#[test]
fn reads_exposure_from_exptime_or_exposure() {
    // EXPTIME wins, EXPOSURE is the fallback.
    for (list, expected) in [
        (vec![("EXPOSURE", "30.5")], 30.5),
        (vec![("EXPTIME", "10"), ("EXPOSURE", "30")], 10.0),
        (vec![("EXPOSURE", "30 / seconds")], 30.0),
        (vec![("EXPTIME", "120. / s")], 120.0),
    ] {
        assert_eq!(
            decode_metadata(&cards(&list), 1).exposure_time,
            Some(expected),
            "{list:?}"
        );
    }
}

#[test]
fn reads_frametyp_when_imagetyp_is_missing() {
    assert_eq!(
        decode_metadata(&cards(&[("FRAMETYP", "'Dark Frame'")]), 1).frame_type,
        Some(FrameType::Dark)
    );
    // IMAGETYP wins when both are present.
    assert_eq!(
        decode_metadata(&cards(&[("IMAGETYP", "'Flat'"), ("FRAMETYP", "'Dark'")]), 1).frame_type,
        Some(FrameType::Flat)
    );
}

#[test]
fn ignores_comments_after_values() {
    let metadata = decode_metadata(
        &cards(&[
            ("GAIN", "100 / e-/ADU"),
            ("CCD-TEMP", "-10.5 / degC"),
            ("DATE-OBS", "'2026-10-24T21:13:05' / UTC"),
            ("FILTER", "'L/Pro'   / luminance"),
        ]),
        1,
    );

    assert_eq!(metadata.gain, Some(100.0));
    assert_eq!(metadata.sensor_temperature, Some(-10.5));
    assert_eq!(metadata.date_obs.as_deref(), Some("2026-10-24T21:13:05"));
    assert_eq!(metadata.filter.as_deref(), Some("L/Pro"));
}

#[test]
fn reads_the_gain_setting_electron_gain_and_iso_as_fields_of_their_own() {
    let metadata = decode_metadata(
        &cards(&[
            ("GAIN", "120"),
            ("EGAIN", "0.25 / e-/ADU"),
            ("ISOSPEED", "800"),
        ]),
        1,
    );

    assert_eq!(metadata.gain, Some(120.0));
    assert_eq!(metadata.electron_gain, Some(0.25));
    assert_eq!(metadata.iso, Some(800.0));
    // The typed fields hold the values, so they are no raw cards.
    assert!(metadata.header_cards.is_empty());
}

#[test]
fn leaves_typed_fields_unset_for_unreadable_values() {
    for (keyword, value) in [
        ("IMAGETYP", "'Snapshot'"),
        ("FRAMETYP", "'Preview'"),
        ("GAIN", "'high'"),
        ("GAIN", "n/a"),
        ("CCD-TEMP", "'cold'"),
        ("EXPTIME", "'long'"),
        ("EXPOSURE", "unknown"),
        ("BAYERPAT", "'XTRANS  '"),
    ] {
        let metadata = decode_metadata(&[card(keyword, value)], 1);

        assert_eq!(metadata.bayer_pattern, None, "{keyword}");
        assert_eq!(metadata.exposure_time, None, "{keyword}");
        assert_eq!(metadata.frame_type, None, "{keyword}");
        assert_eq!(metadata.gain, None, "{keyword}");
        assert_eq!(metadata.sensor_temperature, None, "{keyword}");
        // Whatever no field could hold stays behind as a raw card.
        assert_eq!(metadata.header_cards.len(), 1, "{keyword}");
    }
}

#[test]
fn rejects_a_header_without_end() {
    let block = vec![b' '; 2880];
    assert_eq!(
        FitsReader.decode(&block),
        Err(ImageFileError::corrupt("FITS header has no END card"))
    );
}

// MARK: Header numbers (HeaderNumberTests)

fn read_back(raw_cards: &[(&str, &str)]) -> ImageMetadata {
    let metadata = ImageMetadata {
        header_cards: raw_cards
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..ImageMetadata::default()
    };
    // Raw cards travel as they are, whatever the typed field holds (none, here).
    let image = ImageBuffer::filled(2, 2, 1, 0.5)
        .unwrap()
        .with_metadata(metadata);
    FitsReader
        .decode(&FitsWriter.encode(&image))
        .unwrap()
        .metadata
}

#[test]
fn a_fortran_exponent_is_a_number() {
    let metadata = read_back(&[
        ("EXPTIME", "1.8D2"),
        ("GAIN", "1.2d2"),
        ("CCD-TEMP", "-1.0D1"),
    ]);
    assert_eq!(metadata.exposure_time, Some(180.0));
    assert_eq!(metadata.gain, Some(120.0));
    assert_eq!(metadata.sensor_temperature, Some(-10.0));
}

#[test]
fn infinity_and_nan_are_no_values() {
    let metadata = read_back(&[("EXPTIME", "INF"), ("GAIN", "1E999"), ("CCD-TEMP", "NAN")]);
    assert_eq!(metadata.exposure_time, None);
    assert_eq!(metadata.gain, None);
    assert_eq!(metadata.sensor_temperature, None);
    // They are kept as raw cards instead of being lost.
    assert_eq!(
        metadata.header_cards.get("GAIN").map(String::as_str),
        Some("1E999")
    );
}

#[test]
fn a_negative_exposure_is_no_exposure() {
    let metadata = read_back(&[("EXPTIME", "-180")]);
    assert_eq!(metadata.exposure_time, None);
    assert_eq!(
        metadata.header_cards.get("EXPTIME").map(String::as_str),
        Some("-180")
    );
    // The other spelling takes over where it is usable.
    assert_eq!(
        read_back(&[("EXPTIME", "-180"), ("EXPOSURE", "60")]).exposure_time,
        Some(60.0)
    );
    // A negative temperature is a temperature.
    assert_eq!(
        read_back(&[("CCD-TEMP", "-10.5")]).sensor_temperature,
        Some(-10.5)
    );
}

// MARK: Reading rows (FITSRowReadingTests)

#[test]
fn read_rows_matches_the_same_rows_of_a_full_read() {
    let dir = TempDir::new();
    let (width, height) = (3, 5);
    let pixels: Vec<f32> = (0..width * height * 3).map(|i| i as f32 / 50.0).collect();
    let image = ImageBuffer::new(width, height, 3, pixels).unwrap();
    let path = dir.file("rgb.fits");
    stack_io::ImageWriter::write(&FitsWriter, &image, &path).unwrap();

    let full = stack_io::ImageReader::read(&FitsReader, &path).unwrap();
    let slice = FitsReader.read_rows(1..3, &path).unwrap();

    assert_eq!(
        (slice.width(), slice.height(), slice.channel_count()),
        (width, 2, 3)
    );
    for channel in 0..3 {
        let expected =
            &full.pixels()[(channel * height + 1) * width..(channel * height + 3) * width];
        let actual = &slice.pixels()[channel * 2 * width..(channel + 1) * 2 * width];
        assert_eq!(actual, expected, "channel {channel}");
    }
    assert_eq!(slice.metadata, full.metadata);

    let info = FitsReader.read_info(&path).unwrap();
    assert_eq!(
        info,
        FitsImageInfo {
            width,
            height,
            channel_count: 3,
            metadata: full.metadata.clone()
        }
    );
}

const WIDTH: usize = 3;
const HEIGHT: usize = 6; // even, so the Bayer shift of a bottom-up file is odd

/// The value of the image at (plane, buffer row, column): small integers, distinct per position.
fn logical_value(plane: usize, row: usize, column: usize) -> usize {
    plane * 100 + row * 10 + column
}

/// Hand-built file whose buffer (top-down) pixel at (plane, row, column) holds `logical_value`. `scaled` stores 16-bit
/// integers with BSCALE 2 / BZERO 100, otherwise 32-bit floats of value/100. Bottom-up files carry the rows in reverse
/// order; `extra` and `drop_last_row` shape header and data section.
fn make_file(
    top_down: bool,
    channels: usize,
    scaled: bool,
    extra: &[String],
    drop_last_row: bool,
) -> Vec<u8> {
    let mut header = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", if scaled { "16" } else { "-32" }),
        ("NAXIS", if channels == 3 { "3" } else { "2" }),
        ("NAXIS1", &WIDTH.to_string()),
        ("NAXIS2", &HEIGHT.to_string()),
    ]);
    if channels == 3 {
        header.push(card("NAXIS3", "3"));
    }
    if scaled {
        header.extend(cards(&[("BSCALE", "2"), ("BZERO", "100")]));
    }
    if top_down {
        header.push(card("ROWORDER", "'TOP-DOWN'"));
    }
    let mut data = Vec::new();
    for plane in 0..channels {
        for file_row in 0..HEIGHT {
            let row = if top_down {
                file_row
            } else {
                HEIGHT - 1 - file_row
            };
            for column in 0..WIDTH {
                let value = logical_value(plane, row, column);
                if scaled {
                    data.extend((value as i16).to_be_bytes());
                } else {
                    data.extend((value as f32 / 100.0).to_bits().to_be_bytes());
                }
            }
        }
    }
    if drop_last_row {
        data.truncate(data.len() - WIDTH * if scaled { 2 } else { 4 });
    }
    header.extend_from_slice(extra);
    let file = make_fits(&header, &data);
    // make_fits pads the data section to a full block; cut that padding so a missing row is really missing. The header
    // fits one block.
    if drop_last_row {
        file[..2880 + data.len()].to_vec()
    } else {
        file
    }
}

fn expected_value(plane: usize, row: usize, column: usize, scaled: bool) -> f32 {
    let value = logical_value(plane, row, column) as f64;
    if scaled {
        ((value * 2.0 + 100.0) / 65535.0) as f32
    } else {
        value as f32 / 100.0
    }
}

#[test]
fn reads_row_ranges_in_both_row_orders_mono_and_rgb() {
    for (top_down, channels, scaled) in [
        (true, 1, false),
        (true, 3, false),
        (false, 1, false),
        (false, 3, false),
        (true, 1, true),
        (true, 3, true),
        (false, 1, true),
        (false, 3, true),
    ] {
        let dir = TempDir::new();
        let path = dir.write(
            "frame.fits",
            &make_file(top_down, channels, scaled, &[], false),
        );
        let full = stack_io::ImageReader::read(&FitsReader, &path).unwrap();

        // Both edges (0..n and (h-n)..h), a range inside, and the whole image.
        for rows in [0..2, 1..4, 4..6, 0..6] {
            let slice = FitsReader.read_rows(rows.clone(), &path).unwrap();
            assert_eq!(
                (slice.width(), slice.height(), slice.channel_count()),
                (WIDTH, rows.len(), channels)
            );
            for plane in 0..channels {
                for (slice_row, row) in rows.clone().enumerate() {
                    for column in 0..WIDTH {
                        let expected = expected_value(plane, row, column, scaled);
                        let actual =
                            slice.pixels()[(plane * rows.len() + slice_row) * WIDTH + column];
                        let context = format!(
                            "top_down {top_down} channels {channels} scaled {scaled} plane {plane} row {row} column {column}"
                        );
                        assert!((actual - expected).abs() < 1e-6, "{context}");
                        assert_eq!(
                            actual,
                            full.pixels()[(plane * HEIGHT + row) * WIDTH + column],
                            "{context}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn read_rows_rejects_empty_and_out_of_bounds_ranges() {
    let dir = TempDir::new();
    let path = dir.write("frame.fits", &make_file(false, 1, false, &[], false));

    assert!(is_corrupt(FitsReader.read_rows(0..0, &path)));
    assert!(is_corrupt(FitsReader.read_rows(3..9, &path)));
}

#[test]
fn read_rows_throws_when_the_data_section_is_truncated() {
    // The last file row is missing: in a bottom-up file that is buffer row 0, in a top-down file row 5.
    let dir = TempDir::new();
    let bottom_up = dir.write("bottom-up.fits", &make_file(false, 1, true, &[], true));
    let top_down = dir.write("top-down.fits", &make_file(true, 1, true, &[], true));

    assert!(is_corrupt(FitsReader.read_rows(0..2, &bottom_up)));
    assert!(is_corrupt(FitsReader.read_rows(4..6, &top_down)));
    // Rows that are still complete can be read.
    assert_eq!(FitsReader.read_rows(0..2, &top_down).unwrap().height(), 2);
    assert_eq!(FitsReader.read_rows(2..6, &bottom_up).unwrap().height(), 4);
}

#[test]
fn validate_data_section_fails_only_for_a_truncated_file() {
    let dir = TempDir::new();
    let complete = dir.write("complete.fits", &make_file(false, 3, true, &[], false));
    let truncated = dir.write("truncated.fits", &make_file(false, 3, true, &[], true));

    FitsReader.validate_data_section(&complete).unwrap();
    assert!(is_corrupt(FitsReader.validate_data_section(&truncated)));
}

#[test]
fn header_reading_fails_without_an_end_card() {
    let mut header: Vec<u8> = cards(&[
        ("SIMPLE", "T"),
        ("BITPIX", "8"),
        ("NAXIS", "2"),
        ("NAXIS1", "2"),
        ("NAXIS2", "2"),
    ])
    .iter()
    .flat_map(|card| {
        let mut padded = card.as_bytes().to_vec();
        padded.resize(80, b' ');
        padded
    })
    .collect();
    header.resize(2880, b' ');
    header.extend([0, 1, 2, 3]);
    let dir = TempDir::new();
    let path = dir.write("frame.fits", &header);

    assert!(is_corrupt(FitsReader.read_info(&path)));
    assert!(is_corrupt(FitsReader.read_rows(0..1, &path)));
}

#[test]
fn slice_metadata_matches_a_full_read_including_the_bayer_pattern() {
    // (top-down, YBAYROFF, expected pattern): the pattern is relative to the buffer's top-left pixel.
    for (top_down, y_offset, expected) in [
        (true, 1, BayerPattern::Gbrg),
        (false, 0, BayerPattern::Gbrg), // top row is file row 5 (odd)
        (false, 1, BayerPattern::Rggb),
    ] {
        let extra = [
            card("BAYERPAT", "'RGGB'"),
            card("XBAYROFF", "0"),
            card("YBAYROFF", &y_offset.to_string()),
            card("EXPTIME", "30"),
            card("TELESCOP", "'M 42'"),
        ];
        let dir = TempDir::new();
        let path = dir.write("frame.fits", &make_file(top_down, 1, false, &extra, false));
        let full = stack_io::ImageReader::read(&FitsReader, &path).unwrap();

        // Odd and even start rows alike: the slice keeps the whole image's metadata.
        for rows in [0..2, 1..4, 4..6] {
            let slice = FitsReader.read_rows(rows, &path).unwrap();
            assert_eq!(slice.metadata, full.metadata);
            assert_eq!(slice.metadata.bayer_pattern, Some(expected));
        }
        assert_eq!(FitsReader.read_info(&path).unwrap().metadata, full.metadata);
    }
}

/// A file larger than the bands `read` takes at a time (several per plane): the same pixels as reading all rows at once,
/// in both row orders.
#[test]
fn a_full_read_in_several_bands_gives_the_pixels_of_a_read_of_all_rows() {
    let (width, height, channels) = (1500, 700, 3);
    for top_down in [true, false] {
        let mut header = cards(&[
            ("SIMPLE", "T"),
            ("BITPIX", "-32"),
            ("NAXIS", "3"),
            ("NAXIS1", &width.to_string()),
            ("NAXIS2", &height.to_string()),
            ("NAXIS3", &channels.to_string()),
        ]);
        if top_down {
            header.push(card("ROWORDER", "'TOP-DOWN'"));
        }
        let mut data = Vec::with_capacity(width * height * channels * 4);
        for plane in 0..channels {
            for row in 0..height {
                for column in 0..width {
                    let value = (plane * 7 + row * 3 + column) as f32 / 1000.0;
                    data.extend(value.to_bits().to_be_bytes());
                }
            }
        }
        let dir = TempDir::new();
        let path = dir.file("banded.fits");
        std::fs::write(&path, make_fits(&header, &data)).unwrap();

        let full = stack_io::ImageReader::read(&FitsReader, &path).unwrap();
        let rows = FitsReader.read_rows(0..height, &path).unwrap();
        assert_eq!(full.pixels(), rows.pixels(), "top-down: {top_down}");
        assert_eq!(full.metadata, rows.metadata);
        // The first pixel of the first plane is the file's first value (top-down) or sits in the file's last row (bottom-up).
        let first_row = if top_down { 0 } else { height - 1 };
        assert_eq!(full.pixels()[0], (first_row * 3) as f32 / 1000.0);
    }
}
