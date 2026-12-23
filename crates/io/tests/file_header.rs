//! Port of `FileHeaderTests`.

mod common;

use common::*;
use stack_io::{FileHeader, HeaderCard, ImageFileError, MAXIMUM_XISF_HEADER_BYTES};

fn card(keyword: &str, value: &str, comment: &str) -> HeaderCard {
    HeaderCard {
        keyword: keyword.to_string(),
        value: value.to_string(),
        comment: comment.to_string(),
    }
}

/// A FITS file that has only a header: `cards` padded to 80 characters, the END card, padded with blanks to whole 2880-byte
/// blocks.
fn header_only_fits(cards: &[&str], end: bool) -> Vec<u8> {
    let mut text = String::new();
    for line in cards {
        text.push_str(&format!("{line:<80}"));
    }
    if end {
        text.push_str(&format!("{:<80}", "END"));
    }
    let length = text.len().div_ceil(2880) * 2880;
    format!("{text:<length$}").into_bytes()
}

/// The detail of the `CorruptFile` error that reading the header of `bytes` gives.
fn corrupt_detail(bytes: &[u8], name: &str) -> Option<String> {
    let dir = TempDir::new();
    let path = dir.write(name, bytes);
    match FileHeader::read(&path) {
        Err(ImageFileError::CorruptFile(detail)) => Some(detail.english),
        _ => None,
    }
}

/// An XISF file with the preamble's length field set to `declared` and `xml` as the header text that follows it.
fn xisf(declared: usize, xml: &str, signature: &str) -> Vec<u8> {
    let mut bytes = signature.as_bytes().to_vec();
    bytes.extend_from_slice(&(declared as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(xml.as_bytes());
    bytes
}

fn read(bytes: &[u8], name: &str) -> FileHeader {
    let dir = TempDir::new();
    FileHeader::read(&dir.write(name, bytes)).unwrap()
}

#[test]
fn a_fits_header_comes_back_card_for_card_in_file_order() {
    let header = read(
        &header_only_fits(
            &[
                "SIMPLE  =                    T / conforms to FITS",
                "OBJECT  = 'M 31 / core'        / target, the slash is part of the name",
                "EXPTIME =                300.0",
                "COMMENT   taken from the roof",
                "HISTORY   stacked by hand",
                "FILTER  = 'L'",
            ],
            true,
        ),
        "a.fits",
    );
    assert_eq!(header.format, "FITS");
    assert_eq!(
        header.cards,
        [
            card("SIMPLE", "T", "conforms to FITS"),
            card(
                "OBJECT",
                "'M 31 / core'",
                "target, the slash is part of the name"
            ),
            card("EXPTIME", "300.0", ""),
            card("COMMENT", "taken from the roof", ""),
            card("HISTORY", "stacked by hand", ""),
            card("FILTER", "'L'", ""),
        ]
    );
}

#[test]
fn a_quote_inside_a_string_does_not_end_it_and_blank_cards_are_left_out() {
    let header = read(
        &header_only_fits(
            &[
                "AUTHOR  = 'O''Brien'           / escaped quote",
                "",
                "GAIN    =                  120 /",
            ],
            true,
        ),
        "b.fit",
    );
    assert_eq!(
        header.cards,
        [
            card("AUTHOR", "'O''Brien'", "escaped quote"),
            card("GAIN", "120", ""),
        ]
    );
}

#[test]
fn a_header_without_an_end_card_is_corrupt() {
    let data = header_only_fits(&["SIMPLE  =                    T"], false);
    assert!(corrupt_detail(&data, "c.fits").is_some_and(|detail| detail.contains("END")));
}

#[test]
fn an_xisf_header_lists_its_keywords_and_properties_in_document_order() {
    let children = r#"
<FITSKeyword name="OBJECT" value="'M31'" comment="target"/>
<FITSKeyword name="COMMENT" value="" comment="taken from the roof"/>
<Property id="Instrument:Camera:Name" type="String" value="ASI2600"/>
<FITSKeyword name="GAIN" value="100" comment=""/>
"#;
    let mut file = XisfFile::new(r#"geometry="1:1:1" sampleFormat="UInt8""#, vec![0]);
    file.children = children;
    let header = read(&file.bytes(), "d.xisf");
    assert_eq!(header.format, "XISF");
    assert_eq!(
        header.cards,
        [
            card("OBJECT", "'M31'", "target"),
            card("COMMENT", "taken from the roof", ""),
            card("Instrument:Camera:Name", "ASI2600", "String"),
            card("GAIN", "100", ""),
        ]
    );
}

#[test]
fn a_file_that_is_not_fits_or_xisf_has_no_header_to_show() {
    let dir = TempDir::new();
    let path = dir.write("e.png", &[0x89, 0x50, 0x4E, 0x47]);
    match FileHeader::read(&path) {
        Err(ImageFileError::UnsupportedFeature { detail, .. }) => {
            assert_eq!(detail, "This kind of file has no FITS header");
        }
        other => panic!("{other:?}"),
    }
}

/// Three paths of the XISF reading: a property whose value is its element text, a commentary keyword with its text only in the
/// value attribute, and the keywords of a second image, which are not this file's header (only the first image counts).
#[test]
fn an_xisf_property_text_a_commentary_value_and_only_the_first_image_are_read() {
    let xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?><xisf version="1.0">"#,
        r#"<Image geometry="1:1:1" sampleFormat="UInt8">"#,
        r#"<Property id="Observation:Object:Name" type="String">  M 42  </Property>"#,
        r#"<FITSKeyword name="HISTORY" value="calibrated"/>"#,
        r#"<FITSKeyword name="FILTER" value="'Ha'" comment="first image"/>"#,
        "</Image>",
        r#"<Image geometry="1:1:1" sampleFormat="UInt8">"#,
        r#"<FITSKeyword name="FILTER" value="'OIII'" comment="second image"/>"#,
        r#"<Property id="Second:Only" type="String" value="x"/>"#,
        "</Image></xisf>"
    );
    let header = read(&xisf(xml.len(), xml, "XISF0100"), "f.xisf");
    assert_eq!(
        header.cards,
        [
            card("Observation:Object:Name", "M 42", "String"),
            card("HISTORY", "calibrated", ""),
            card("FILTER", "'Ha'", "first image"),
        ]
    );
}

// MARK: Error paths

#[test]
fn a_fits_file_shorter_than_one_block_is_corrupt() {
    // Under 2880 bytes: not even one block, so there is no END card to find.
    let data = format!("{:<80}END", "SIMPLE  =                    T").into_bytes();
    assert!(data.len() < 2880);
    assert!(corrupt_detail(&data, "short.fits").is_some_and(|detail| detail.contains("END")));
}

#[test]
fn an_xisf_file_with_another_signature_is_not_an_xisf_file() {
    let xml = "<xisf/>";
    assert_eq!(
        corrupt_detail(&xisf(xml.len(), xml, "XISF0200"), "sig.xisf").as_deref(),
        Some("Not an XISF file")
    );
}

#[test]
fn an_xisf_header_shorter_than_its_declared_length_is_truncated() {
    let xml = "<xisf/>";
    assert_eq!(
        corrupt_detail(&xisf(xml.len() + 50, xml, "XISF0100"), "cut.xisf").as_deref(),
        Some("XISF header is truncated")
    );
}

#[test]
fn an_xisf_header_of_length_zero_is_refused() {
    assert_eq!(
        corrupt_detail(&xisf(0, "<xisf/>", "XISF0100"), "zero.xisf").as_deref(),
        Some("XISF header is truncated")
    );
}

#[test]
fn an_xisf_header_over_the_size_limit_is_refused_even_when_the_file_holds_it() {
    // The file really is as long as it declares, so only the limit (not a short read) can refuse it.
    let huge = MAXIMUM_XISF_HEADER_BYTES + 1;
    let xml = " ".repeat(huge);
    assert_eq!(
        corrupt_detail(&xisf(huge, &xml, "XISF0100"), "huge.xisf").as_deref(),
        Some("XISF header is truncated")
    );
}

#[test]
fn an_xisf_header_with_a_document_type_or_entity_is_never_parsed() {
    for xml in [
        r#"<?xml version="1.0"?><!DOCTYPE xisf [<!ENTITY a "b">]><xisf/>"#,
        r#"<?xml version="1.0"?><xisf><!ENTITY a "b"></xisf>"#,
    ] {
        assert_eq!(
            corrupt_detail(&xisf(xml.len(), xml, "XISF0100"), "doctype.xisf").as_deref(),
            Some("XISF header could not be parsed"),
            "{xml}"
        );
    }
}

#[test]
fn an_xisf_header_that_is_not_well_formed_xml_could_not_be_parsed() {
    let xml = r#"<xisf><Image geometry="1:1:1"></xisf>"#;
    assert_eq!(
        corrupt_detail(&xisf(xml.len(), xml, "XISF0100"), "bad.xisf").as_deref(),
        Some("XISF header could not be parsed")
    );
}

// MARK: Documented limit

/// The header window shows the cards as the file spells them, one per 80 characters. HIERARCH keywords (a long keyword in the
/// value field) and CONTINUE cards (a string over several cards) are not interpreted: that is the limit the docs name, pinned here.
#[test]
fn a_hierarch_and_a_continue_card_are_shown_as_their_raw_columns_without_being_interpreted() {
    let header = read(
        &header_only_fits(
            &[
                "SIMPLE  =                    T",
                "HIERARCH ESO DET CHIP1 ID = 'CCD-1' / chip name",
                "LONGSTR = 'A long string&'",
                "CONTINUE  'goes on here' / and a comment",
            ],
            true,
        ),
        "limit.fits",
    );
    // No "= " in columns 9-10 of the HIERARCH card, so it is a commentary line: keyword HIERARCH, the rest as text.
    assert_eq!(
        header.cards[1],
        card("HIERARCH", "ESO DET CHIP1 ID = 'CCD-1' / chip name", "")
    );
    // The string stays in two cards, the first one still ending in its "&".
    assert_eq!(header.cards[2], card("LONGSTR", "'A long string&'", ""));
    assert_eq!(
        header.cards[3],
        card("CONTINUE", "'goes on here' / and a comment", "")
    );
}

#[test]
fn a_missing_file_has_no_header() {
    let dir = TempDir::new();
    assert!(matches!(
        FileHeader::read(&dir.file("absent.fits")),
        Err(ImageFileError::ReadFailed { .. })
    ));
    assert!(
        FileHeader::from_fits_bytes(&header_only_fits(&["SIMPLE  =                    T"], true))
            .is_ok()
    );
}
