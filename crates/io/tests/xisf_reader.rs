//! Port of `XISFReaderTests` and `XISFPointingAndWorldCoordinateTests`: what the reader makes of hand-built XISF files, and
//! why it refuses the others.

mod common;

use common::*;
use stack_core::wcs::{Matrix, PixelPoint};
use stack_core::{BayerPattern, FrameType, ImageBuffer, SkyCoordinate};
use stack_io::{ImageFileError, XisfReader};

const ONE_BYTE: &str = r#"geometry="1:1:1" sampleFormat="UInt8""#;

fn decode(file: &XisfFile) -> Result<ImageBuffer, ImageFileError> {
    XisfReader.decode(&file.bytes())
}

fn one_byte_file(children: &str) -> XisfFile<'_> {
    let mut file = XisfFile::new(ONE_BYTE, vec![0]);
    file.children = children;
    file
}

/// What a refused file says: whether the file is of a kind Siderea does not read (`UnsupportedFeature`/`UnsupportedFormat`)
/// and the detail. `None` when the file was read.
fn refusal_of_bytes(bytes: &[u8]) -> Option<(bool, String)> {
    match XisfReader.decode(bytes) {
        Ok(_) => None,
        Err(ImageFileError::UnsupportedFormat(detail)) => Some((true, detail.english)),
        Err(ImageFileError::UnsupportedFeature { detail, .. }) => Some((true, detail.english)),
        Err(ImageFileError::CorruptFile(detail)) => Some((false, detail.english)),
        Err(other) => panic!("unexpected error {other:?}"),
    }
}

fn refusal(file: &XisfFile) -> Option<(bool, String)> {
    refusal_of_bytes(&file.bytes())
}

#[test]
fn reads_planar_uint16_mono_normalized_and_top_down() {
    let file = XisfFile::new(
        r#"geometry="2:2:1" sampleFormat="UInt16" colorSpace="Gray""#,
        little_endian_u16(&[0, 65535, 32768, 0]),
    );
    let image = decode(&file).unwrap();
    assert_eq!(
        (image.width(), image.height(), image.channel_count()),
        (2, 2, 1)
    );
    // The first sample is the top-left pixel: XISF stores the top row first.
    assert_eq!(image.pixels(), [0.0, 1.0, 32768.0 / 65535.0, 0.0]);
}

#[test]
fn reads_planar_uint8_rgb() {
    // One pixel, three planes: R = 255, G = 0, B = 51.
    let file = XisfFile::new(
        r#"geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB""#,
        vec![255, 0, 51],
    );
    let image = decode(&file).unwrap();
    assert_eq!(image.channel_count(), 3);
    assert_eq!(image.pixels(), [1.0, 0.0, 51.0 / 255.0]);
}

#[test]
fn reads_each_rgb_plane_into_its_own_channel_in_pixel_order() {
    let red = [10, 11, 12, 13];
    let green = [20, 21, 22, 23];
    let blue = [30, 31, 32, 33];
    let data = [red, green, blue].concat();
    let file = XisfFile::new(
        r#"geometry="2:2:3" sampleFormat="UInt8" colorSpace="RGB""#,
        data.clone(),
    );
    let image = decode(&file).unwrap();
    assert_eq!(
        (image.width(), image.height(), image.channel_count()),
        (2, 2, 3)
    );
    let samples: Vec<u8> = image
        .pixels()
        .iter()
        .map(|value| (value * 255.0).round() as u8)
        .collect();
    assert_eq!(samples, data);
}

#[test]
fn reads_float32_unchanged() {
    let values = [-0.5, 0.25, 1.5, 0.75];
    let file = XisfFile::new(
        r#"geometry="2:2:1" sampleFormat="Float32" bounds="0:1""#,
        little_endian_f32(&values),
    );
    assert_eq!(decode(&file).unwrap().pixels(), values);
}

#[test]
fn maps_fits_keywords_onto_metadata() {
    let keywords = r#"
        <FITSKeyword name="EXPTIME" value="180" comment="s"/>
        <FITSKeyword name="IMAGETYP" value="'Light Frame'" comment=""/>
        <FITSKeyword name="FILTER" value="Ha" comment=""/>
        <FITSKeyword name="BAYERPAT" value="'RGGB'" comment=""/>
        <FITSKeyword name="XBAYROFF" value="0" comment=""/>
        <FITSKeyword name="YBAYROFF" value="1" comment=""/>
        <FITSKeyword name="INSTRUME" value="'ASI2600MC'" comment=""/>
    "#;
    let metadata = decode(&one_byte_file(keywords)).unwrap().metadata;
    assert_eq!(metadata.exposure_time, Some(180.0));
    assert_eq!(metadata.frame_type, Some(FrameType::Light));
    assert_eq!(metadata.filter.as_deref(), Some("Ha"));
    // YBAYROFF 1 moves the pattern by one row relative to the top-left pixel.
    assert_eq!(
        metadata.bayer_pattern,
        Some(BayerPattern::Rggb.shifted(0, 1))
    );
    assert_eq!(
        metadata.header_cards.get("INSTRUME").map(String::as_str),
        Some("'ASI2600MC'")
    );
}

#[test]
fn skips_comment_and_history_keywords_like_fits_does() {
    let keywords = r#"
        <FITSKeyword name="COMMENT" value="" comment="Calibrated with PixInsight"/>
        <FITSKeyword name="HISTORY" value="" comment="ImageIntegration"/>
        <FITSKeyword name="TELESCOP" value="'M 31'" comment=""/>
    "#;
    let cards = decode(&one_byte_file(keywords))
        .unwrap()
        .metadata
        .header_cards;
    assert!(!cards.contains_key("COMMENT") && !cards.contains_key("HISTORY"));
    assert_eq!(cards.get("TELESCOP").map(String::as_str), Some("'M 31'"));
}

#[test]
fn properties_fill_only_what_no_keyword_provided() {
    let children = r#"
        <FITSKeyword name="EXPTIME" value="60" comment=""/>
        <Property id="Instrument:ExposureTime" type="Float64" value="999"/>
        <Property id="Instrument:Camera:Gain" type="Float32" value="0.25"/>
        <Property id="Instrument:Sensor:Temperature" type="Float32" value="-10.5"/>
        <Property id="Instrument:Filter:Name" type="String">  OIII  </Property>
        <Property id="Observation:Time:Start" type="TimePoint" value="2026-10-24T21:13:05Z"/>
    "#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert_eq!(metadata.exposure_time, Some(60.0));
    // The property is the conversion gain in e-/ADU (SIDEREA-120), not the camera setting.
    assert_eq!(metadata.gain, None);
    assert_eq!(metadata.electron_gain, Some(0.25));
    assert_eq!(metadata.sensor_temperature, Some(-10.5));
    assert_eq!(metadata.filter.as_deref(), Some("OIII"));
    assert_eq!(metadata.date_obs.as_deref(), Some("2026-10-24T21:13:05Z"));
}

#[test]
fn the_gain_card_keeps_the_setting_and_the_gain_property_becomes_the_electron_gain() {
    let children = r#"
        <FITSKeyword name="GAIN" value="120" comment=""/>
        <FITSKeyword name="ISOSPEED" value="800" comment=""/>
        <Property id="Instrument:Camera:Gain" type="Float32" value="0.25"/>
    "#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert_eq!(metadata.gain, Some(120.0));
    assert_eq!(metadata.electron_gain, Some(0.25));
    assert_eq!(metadata.iso, Some(800.0));
}

#[test]
fn an_egain_card_wins_over_the_gain_property() {
    let children = r#"
        <FITSKeyword name="EGAIN" value="0.5" comment=""/>
        <Property id="Instrument:Camera:Gain" type="Float32" value="0.25"/>
    "#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert_eq!(metadata.gain, None);
    assert_eq!(metadata.electron_gain, Some(0.5));
}

#[test]
fn a_property_text_may_hold_entities_and_cdata() {
    let children = r#"<Property id="Instrument:Filter:Name" type="String">  O&amp;III <![CDATA[<b>]]> &#65; </Property>"#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert_eq!(metadata.filter.as_deref(), Some("O&III <b> A"));
}

#[test]
fn rejects_compressed_images_with_a_clear_message() {
    let file = XisfFile::new(
        r#"geometry="1:1:1" sampleFormat="UInt8" compression="zlib:1""#,
        vec![0],
    );
    let error = XisfReader.decode(&file.bytes()).unwrap_err();
    assert!(error.to_string().contains("Compressed"), "{error}");
}

/// SIDEREA-131: a feature of an XISF file Siderea does not read says what to do about it. The generic advice of an unknown
/// format ("Open a FITS, XISF, TIFF ... file") would send the user in a circle, because the file already is an XISF.
#[test]
fn every_refused_xisf_feature_names_a_remedy_instead_of_the_advice_for_unknown_formats() {
    let files = [
        (
            "compressed",
            XisfFile::new(
                r#"geometry="1:1:1" sampleFormat="UInt8" compression="zlib:1""#,
                vec![0],
            ),
        ),
        (
            "big-endian",
            XisfFile::new(
                r#"geometry="1:1:1" sampleFormat="UInt16" byteOrder="big""#,
                vec![0, 0],
            ),
        ),
        (
            "sample format",
            XisfFile::new(r#"geometry="1:1:1" sampleFormat="Float64""#, vec![0; 8]),
        ),
        (
            "color space",
            XisfFile::new(r#"geometry="1:1:3" sampleFormat="UInt8""#, vec![0, 0, 0]),
        ),
        (
            "pixel storage",
            XisfFile::new(
                r#"geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" pixelStorage="Normal""#,
                vec![0, 0, 0],
            ),
        ),
        ("attachment", {
            let mut file = XisfFile::new(ONE_BYTE, vec![]);
            file.location = Some("inline:base64".into());
            file
        }),
    ];
    for (name, file) in files {
        let text = XisfReader.decode(&file.bytes()).unwrap_err().to_string();
        assert!(text.contains("export it as FITS"), "{name}: {text}");
        assert!(!text.contains("Open a FITS, XISF, TIFF"), "{name}: {text}");
    }
}

#[test]
fn refuses_interleaved_pixel_storage() {
    let file = XisfFile::new(
        r#"geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" pixelStorage="Normal""#,
        vec![0, 0, 0],
    );
    let (unsupported, detail) = refusal(&file).unwrap();
    assert!(unsupported);
    assert!(detail.contains("planar"), "{detail}");
}

#[test]
fn refuses_unsupported_sample_formats() {
    let file = XisfFile::new(r#"geometry="1:1:1" sampleFormat="Float64""#, vec![0; 8]);
    let (unsupported, detail) = refusal(&file).unwrap();
    assert!(unsupported);
    assert!(detail.contains("Float64"), "{detail}");
}

#[test]
fn refuses_image_data_that_is_not_an_attachment() {
    let mut file = XisfFile::new(ONE_BYTE, vec![]);
    file.location = Some("inline:base64".into());
    let (unsupported, detail) = refusal(&file).unwrap();
    assert!(unsupported);
    assert!(detail.contains("attachment"), "{detail}");
}

#[test]
fn refuses_text_that_is_not_xisf() {
    let (unsupported, detail) = refusal_of_bytes(b"not xisf at all, just text").unwrap();
    assert!(!unsupported);
    assert!(detail.contains("Not an XISF file"), "{detail}");
}

#[test]
fn refuses_a_header_with_a_document_type_declaration() {
    assert!(refusal(&XisfFile::new(ONE_BYTE, vec![0])).is_none());

    let mut file = XisfFile::new(ONE_BYTE, vec![0]);
    file.prolog = r#"<!DOCTYPE xisf [<!ENTITY a "b">]>"#;
    let (unsupported, detail) = refusal(&file).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("could not be parsed"), "{detail}");
}

#[test]
fn refuses_a_file_shorter_than_the_preamble() {
    for bytes in [Vec::new(), b"XISF0100".to_vec()] {
        let (unsupported, detail) = refusal_of_bytes(&bytes).unwrap();
        assert!(!unsupported, "{} bytes", bytes.len());
        assert!(detail.contains("Not an XISF file"), "{} bytes", bytes.len());
    }
}

#[test]
fn reads_a_horizontal_bayer_offset() {
    let keywords = r#"
        <FITSKeyword name="BAYERPAT" value="'RGGB'" comment=""/>
        <FITSKeyword name="XBAYROFF" value="1" comment=""/>
        <FITSKeyword name="YBAYROFF" value="0" comment=""/>
    "#;
    assert_eq!(
        decode(&one_byte_file(keywords))
            .unwrap()
            .metadata
            .bayer_pattern,
        Some(BayerPattern::Rggb.shifted(1, 0))
    );
}

#[test]
fn refuses_a_file_that_ends_after_the_signature() {
    // Signature plus a zero header length, but no XML at all: the parser has nothing to read.
    let (unsupported, detail) =
        refusal_of_bytes(&[b"XISF0100".as_slice(), &[0; 8]].concat()).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("could not be parsed"), "{detail}");
}

#[test]
fn refuses_a_non_empty_header_that_is_not_well_formed_xml() {
    // The length field is correct, but the XML stops inside the <Image> tag.
    let (unsupported, detail) = refusal_of_bytes(&xisf_bytes(b"<xisf><Image", 0, &[])).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("could not be parsed"), "{detail}");
}

#[test]
fn refuses_xml_that_is_broken_in_other_ways() {
    let cases: [(&str, &[u8]); 7] = [
        ("unclosed element", b"<xisf><Image geometry=\"1:1:1\">"),
        ("mismatched end tag", b"<xisf><Image></xisf></Image>"),
        ("a second root", b"<xisf></xisf><xisf></xisf>"),
        ("an end tag without a start", b"</xisf>"),
        ("an undefined entity", b"<xisf a=\"&nope;\"/>"),
        ("a duplicate attribute", b"<xisf a=\"1\" a=\"2\"/>"),
        ("bytes that are no UTF-8", b"<xisf a=\"\xff\"/>"),
    ];
    for (name, xml) in cases {
        let (unsupported, detail) = refusal_of_bytes(&xisf_bytes(xml, 0, &[])).unwrap();
        assert!(!unsupported, "{name}");
        assert!(detail.contains("could not be parsed"), "{name}: {detail}");
    }
}

#[test]
fn refuses_a_header_without_an_image() {
    // Valid XML, but no <Image> element in it.
    let xml = br#"<?xml version="1.0" encoding="UTF-8"?><xisf version="1.0"></xisf>"#;
    let (unsupported, detail) = refusal_of_bytes(&xisf_bytes(xml, 0, &[])).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("no image"), "{detail}");
}

#[test]
fn refuses_a_geometry_that_is_not_three_positive_integers() {
    for geometry in [
        "0:1:1", "1:0:1", "1:1:0", "-2:1:1", "a:b:c", "1:1", "1:1:1:1", "",
    ] {
        let attributes = format!(r#"geometry="{geometry}" sampleFormat="UInt8""#);
        let (unsupported, detail) = refusal(&XisfFile::new(&attributes, vec![0])).unwrap();
        assert!(!unsupported, "geometry \"{geometry}\"");
        assert!(
            detail.contains("geometry"),
            "geometry \"{geometry}\": {detail}"
        );
    }
}

/// The claimed sample or byte count does not fit; the reader has to refuse, not trap.
#[test]
fn refuses_a_geometry_whose_size_overflows() {
    let cases = [
        // width * height alone overflows.
        (
            r#"geometry="4294967296:4294967296:1" sampleFormat="UInt8""#,
            "width times height",
        ),
        // The sample count fits, the byte count (times 4 for Float32) does not.
        (
            r#"geometry="4611686018427387904:1:1" sampleFormat="Float32""#,
            "bytes of Float32 samples",
        ),
    ];
    for (attributes, label) in cases {
        let (unsupported, detail) = refusal(&XisfFile::new(attributes, vec![0])).unwrap();
        assert!(!unsupported, "{label}");
        assert!(detail.contains("geometry"), "{label}: {detail}");
    }
}

#[test]
fn refuses_a_geometry_too_big_for_the_data_without_allocating_it() {
    // 10^10 samples fit an integer but the attachment holds one byte.
    let file = XisfFile::new(
        r#"geometry="100000:100000:1" sampleFormat="UInt8""#,
        vec![0],
    );
    let (unsupported, detail) = refusal(&file).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("truncated"), "{detail}");
}

fn refused_attachment(location: &str, data: Vec<u8>, attributes: &str) -> (bool, String) {
    let mut file = XisfFile::new(attributes, data);
    file.location = Some(location.to_string());
    refusal(&file).unwrap()
}

#[test]
fn refuses_an_attachment_behind_the_end_of_the_file() {
    let (unsupported, detail) = refused_attachment("attachment:100000:1", vec![0], ONE_BYTE);
    assert!(!unsupported);
    assert!(detail.contains("Data section is truncated"), "{detail}");
}

#[test]
fn refuses_an_attachment_larger_than_the_geometry() {
    let (unsupported, detail) = refused_attachment("attachment:4096:5", vec![0; 5], ONE_BYTE);
    assert!(!unsupported);
    assert!(
        detail.contains("Data section does not match the image geometry"),
        "{detail}"
    );
}

#[test]
fn refuses_an_attachment_smaller_than_the_geometry_as_truncated() {
    let (unsupported, detail) = refused_attachment(
        "attachment:4096:3",
        vec![0; 5],
        r#"geometry="2:2:1" sampleFormat="UInt8""#,
    );
    assert!(!unsupported);
    assert!(detail.contains("Data section is truncated"), "{detail}");
}

/// A negative offset or size comes straight from the file; it has to be refused before any byte is read.
#[test]
fn refuses_a_negative_attachment_offset_or_size() {
    for location in ["attachment:-1:1", "attachment:4096:-1"] {
        let (unsupported, detail) = refused_attachment(location, vec![0], ONE_BYTE);
        assert!(!unsupported, "location \"{location}\"");
        assert!(
            detail.contains("Data section is truncated"),
            "location \"{location}\": {detail}"
        );
    }
}

#[test]
fn refuses_a_non_numeric_attachment_offset_or_size() {
    for location in [
        "attachment:abc:1",
        "attachment:4096:x",
        "attachment:4096:",
        "attachment::1",
    ] {
        let (unsupported, detail) = refused_attachment(location, vec![0], ONE_BYTE);
        assert!(unsupported, "location \"{location}\"");
        assert!(
            detail.contains("attachment"),
            "location \"{location}\": {detail}"
        );
    }
}

#[test]
fn refuses_an_attachment_whose_end_overflows() {
    // Offset i64::MAX plus one byte of data: the sum must not be formed unchecked.
    let (unsupported, detail) =
        refused_attachment("attachment:9223372036854775807:1", vec![0], ONE_BYTE);
    assert!(!unsupported);
    assert!(detail.contains("Data section is truncated"), "{detail}");
}

#[test]
fn refuses_a_header_longer_than_the_file() {
    let mut bytes = XisfFile::new(ONE_BYTE, vec![0]).bytes();
    // Claim a header of 1 MB in a file of a few KB.
    bytes[8..12].copy_from_slice(&(1_u32 << 20).to_le_bytes());
    let (unsupported, detail) = refusal_of_bytes(&bytes).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("truncated"), "{detail}");
}

#[test]
fn refuses_a_color_space_that_does_not_match_the_channel_count() {
    let rgb_with_one_plane = XisfFile::new(
        r#"geometry="1:1:1" sampleFormat="UInt8" colorSpace="RGB""#,
        vec![0],
    );
    let gray_with_three_planes = XisfFile::new(
        r#"geometry="1:1:3" sampleFormat="UInt8" colorSpace="Gray""#,
        vec![0, 0, 0],
    );
    for file in [rgb_with_one_plane, gray_with_three_planes] {
        let (unsupported, detail) = refusal(&file).unwrap();
        assert!(unsupported);
        assert!(detail.contains("color space"), "{detail}");
    }
}

#[test]
fn refuses_big_endian_samples_but_accepts_them_for_single_bytes() {
    let sixteen_bit = XisfFile::new(
        r#"geometry="1:1:1" sampleFormat="UInt16" byteOrder="big""#,
        vec![0x12, 0x34],
    );
    let float = XisfFile::new(
        r#"geometry="1:1:1" sampleFormat="Float32" byteOrder="big""#,
        vec![0; 4],
    );
    // One byte per sample has no byte order, so the attribute changes nothing.
    let eight_bit = XisfFile::new(
        r#"geometry="1:1:1" sampleFormat="UInt8" byteOrder="big""#,
        vec![255],
    );
    for file in [sixteen_bit, float] {
        let (unsupported, detail) = refusal(&file).unwrap();
        assert!(unsupported);
        assert!(detail.contains("big-endian"), "{detail}");
    }
    assert_eq!(decode(&eight_bit).unwrap().pixels(), [1.0]);
}

#[test]
fn reads_little_endian_when_the_byte_order_is_spelled_out() {
    let file = XisfFile::new(
        r#"geometry="1:1:1" sampleFormat="UInt16" byteOrder="little""#,
        little_endian_u16(&[65535]),
    );
    assert_eq!(decode(&file).unwrap().pixels(), [1.0]);
}

#[test]
fn only_the_first_image_counts() {
    // The helper writes one <Image>; a second one with other geometry and keywords goes in after it.
    let second = r#"<Image geometry="9:9:1" sampleFormat="UInt8" location="attachment:4096:81"><FITSKeyword name="EXPTIME" value="999" comment=""/></Image>"#;
    let mut file = XisfFile::new(ONE_BYTE, vec![255]);
    file.children = r#"<FITSKeyword name="EXPTIME" value="5" comment=""/>"#;
    file.extra_root = second;
    let image = decode(&file).unwrap();
    assert_eq!((image.width(), image.height()), (1, 1));
    assert_eq!(image.pixels(), [1.0]);
    assert_eq!(image.metadata.exposure_time, Some(5.0));
}

#[test]
fn rejects_a_truncated_data_section() {
    let mut bytes = XisfFile::new(
        r#"geometry="2:2:1" sampleFormat="UInt16""#,
        little_endian_u16(&[1, 2, 3, 4]),
    )
    .bytes();
    bytes.truncate(bytes.len() - 2);
    let (unsupported, detail) = refusal_of_bytes(&bytes).unwrap();
    assert!(!unsupported);
    assert!(detail.contains("Data section is truncated"), "{detail}");
}

// MARK: Pointing and world coordinates

#[test]
fn the_center_properties_only_fill_the_pointing_hint() {
    let children = r#"
        <Property id="Observation:Center:RA" type="Float64" value="83.82"/>
        <Property id="Observation:Center:Dec" type="Float64" value="-5.39"/>
        <Property id="Instrument:Telescope:FocalLength" type="Float32" value="0.48"/>
        <Property id="Instrument:Sensor:XPixelSize" type="Float32" value="3.76"/>
    "#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert_eq!(metadata.pointing, Some(SkyCoordinate::new(83.82, -5.39)));
    assert!(metadata.wcs.is_none());
    // The focal length is in meters in XISF.
    assert!((metadata.focal_length.unwrap() - 480.0).abs() < 1e-9);
    assert_eq!(metadata.pixel_size, Some(3.76));
}

#[test]
fn keywords_beat_the_center_properties() {
    let children = r#"
        <FITSKeyword name="RA" value="10.5" comment=""/>
        <FITSKeyword name="DEC" value="20.25" comment=""/>
        <FITSKeyword name="FOCALLEN" value="1000" comment=""/>
        <Property id="Observation:Center:RA" type="Float64" value="83.82"/>
        <Property id="Observation:Center:Dec" type="Float64" value="-5.39"/>
        <Property id="Instrument:Telescope:FocalLength" type="Float32" value="0.48"/>
    "#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert_eq!(metadata.pointing, Some(SkyCoordinate::new(10.5, 20.25)));
    assert_eq!(metadata.focal_length, Some(1000.0));
}

#[test]
fn unreadable_center_properties_are_ignored() {
    let children = r#"
        <Property id="Observation:Center:RA" type="Float64" value="400"/>
        <Property id="Observation:Center:Dec" type="Float64" value="-5.39"/>
        <Property id="Instrument:Telescope:FocalLength" type="Float32" value="-1"/>
    "#;
    let metadata = decode(&one_byte_file(children)).unwrap().metadata;
    assert!(metadata.pointing.is_none() && metadata.focal_length.is_none());
}

#[test]
fn world_coordinate_keywords_follow_the_fits_convention_with_top_down_rows() {
    // Height 4, CRPIX2 3.25 from the bottom: row 0.75 from the top, although XISF stores the top row first.
    let children = r#"
        <FITSKeyword name="CTYPE1" value="'RA---TAN'" comment=""/>
        <FITSKeyword name="CTYPE2" value="'DEC--TAN'" comment=""/>
        <FITSKeyword name="CRVAL1" value="83.82" comment=""/>
        <FITSKeyword name="CRVAL2" value="-5.39" comment=""/>
        <FITSKeyword name="CRPIX1" value="1.5" comment=""/>
        <FITSKeyword name="CRPIX2" value="3.25" comment=""/>
        <FITSKeyword name="CD1_1" value="-0.5" comment=""/>
        <FITSKeyword name="CD2_2" value="0.5" comment=""/>
    "#;
    let mut file = XisfFile::new(r#"geometry="2:4:1" sampleFormat="UInt8""#, vec![0; 8]);
    file.children = children;
    let wcs = decode(&file).unwrap().metadata.wcs.unwrap();
    assert_eq!(wcs.crpix, PixelPoint { x: 0.5, y: 0.75 });
    assert_eq!(
        wcs.cd,
        Matrix {
            m11: -0.5,
            m12: 0.0,
            m21: 0.0,
            m22: -0.5
        }
    );
}
