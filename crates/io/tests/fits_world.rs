//! Port of the FITS half of WorldCoordinateTests.swift: world coordinates and pointing hints in the header (the XISF
//! tests of that file come with the XISF reader).

mod common;

use common::*;
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, SipInverse, Term, Wcs};
use stack_core::{ImageBuffer, ImageMetadata, PixelBinning, SkyCoordinate};
use stack_io::{FitsReader, FitsWriter};

const SCALE: f64 = 3.2 / 3600.0;

fn decode_cards(extra: &[String]) -> ImageBuffer {
    decode_with(extra, 4)
}

/// The cards of an M42 field, north up, in the FITS convention (rows from the bottom).
fn standard_cards(cd: Option<Vec<String>>) -> Vec<String> {
    let mut all = cards(&[
        ("CTYPE1", "'RA---TAN'"),
        ("CTYPE2", "'DEC--TAN'"),
        ("CRVAL1", "83.82"),
        ("CRVAL2", "-5.39"),
        ("CRPIX1", "1.5"),
        ("CRPIX2", "3.25"),
    ]);
    all.extend(cd.unwrap_or_else(|| {
        vec![
            card("CD1_1", &format!("{}", -SCALE)),
            card("CD1_2", "0"),
            card("CD2_1", "0"),
            card("CD2_2", &format!("{SCALE}")),
        ]
    }));
    all
}

fn with_cards(base: Vec<String>, extra: Vec<String>) -> Vec<String> {
    base.into_iter().chain(extra).collect()
}

fn matrix(m11: f64, m12: f64, m21: f64, m22: f64) -> Matrix {
    Matrix { m11, m12, m21, m22 }
}

fn replace_card(cards: Vec<String>, keyword: &str, value: &str) -> Vec<String> {
    cards
        .into_iter()
        .map(|c| {
            if c.starts_with(keyword) {
                card(keyword, value)
            } else {
                c
            }
        })
        .collect()
}

fn tan_sip(cards: Vec<String>) -> Vec<String> {
    let cards = replace_card(cards, "CTYPE1", "'RA---TAN-SIP'");
    replace_card(cards, "CTYPE2", "'DEC--TAN-SIP'")
}

fn term(p: u32, q: u32, coefficient: f64) -> Term {
    Term { p, q, coefficient }
}

// MARK: Reading

#[test]
fn reads_a_cd_matrix_into_top_down_buffer_space() {
    let metadata = decode_cards(&standard_cards(None)).metadata;
    let wcs = metadata.wcs.expect("a WCS");
    assert_eq!(wcs.crval, SkyCoordinate::new(83.82, -5.39));
    // Height 4: file CRPIX2 3.25 counts from the bottom, 1-based: buffer row index 4 - 3.25 = 0.75; column 1.5 - 1 = 0.5.
    assert_eq!(wcs.crpix, PixelPoint { x: 0.5, y: 0.75 });
    assert_eq!(wcs.cd, matrix(-SCALE, 0.0, 0.0, -SCALE));
    assert!(
        !wcs.is_mirrored()
            && wcs.rotation_degrees().abs() < 1e-9
            && (wcs.pixel_scale() - 3.2).abs() < 1e-9
    );
}

#[test]
fn a_top_down_file_is_not_flipped() {
    let cd = vec![
        card("CD1_1", &format!("{}", -SCALE)),
        card("CD2_2", &format!("{}", -SCALE)),
    ];
    let metadata = decode_cards(&with_cards(
        standard_cards(Some(cd)),
        vec![card("ROWORDER", "'TOP-DOWN'")],
    ))
    .metadata;
    let wcs = metadata.wcs.expect("a WCS");
    assert_eq!(wcs.crpix, PixelPoint { x: 0.5, y: 2.25 });
    assert_eq!(wcs.cd, matrix(-SCALE, 0.0, 0.0, -SCALE));
}

#[test]
fn the_same_buffer_stored_bottom_up_and_top_down_gives_the_same_wcs() {
    // A top-down file holds the rows of the bottom-up file in reverse order: its CRPIX2 is height + 1 - 3.25 and the
    // second column of its CD matrix changes sign. Both files fill the buffer alike, so their WCS must be equal.
    let bottom_up = decode_cards(&standard_cards(None))
        .metadata
        .wcs
        .expect("a WCS");
    let cd = vec![
        card("CD1_1", &format!("{}", -SCALE)),
        card("CD2_2", &format!("{}", -SCALE)),
    ];
    let top_down_cards = with_cards(
        replace_card(standard_cards(Some(cd)), "CRPIX2", "1.75"),
        vec![card("ROWORDER", "'TOP-DOWN'")],
    );
    let top_down = decode_cards(&top_down_cards).metadata.wcs.expect("a WCS");
    assert_eq!(bottom_up, top_down);
    assert_eq!(bottom_up.crpix, PixelPoint { x: 0.5, y: 0.75 });
}

#[test]
fn reads_cdelt_with_a_pc_matrix() {
    let cd = vec![
        card("CDELT1", &format!("{}", -SCALE)),
        card("CDELT2", &format!("{SCALE}")),
        card("PC1_1", "0.8"),
        card("PC1_2", "0.6"),
        card("PC2_1", "-0.6"),
        card("PC2_2", "0.8"),
    ];
    let wcs = decode_cards(&standard_cards(Some(cd)))
        .metadata
        .wcs
        .expect("a WCS");
    // File CD = CDELT * PC; the buffer flips its second column.
    assert_eq!(
        wcs.cd,
        matrix(-SCALE * 0.8, -(-SCALE * 0.6), SCALE * -0.6, -(SCALE * 0.8))
    );
}

#[test]
fn missing_pc_entries_are_the_identity_and_missing_cd_entries_are_zero() {
    let diagonal = vec![
        card("CDELT1", &format!("{}", -SCALE)),
        card("CDELT2", &format!("{SCALE}")),
    ];
    let wcs = decode_cards(&standard_cards(Some(diagonal)))
        .metadata
        .wcs
        .expect("a WCS");
    assert_eq!(wcs.cd, matrix(-SCALE, 0.0, 0.0, -SCALE));
    let partial = vec![
        card("CD1_1", &format!("{}", -SCALE)),
        card("CD2_2", &format!("{SCALE}")),
    ];
    let wcs = decode_cards(&standard_cards(Some(partial)))
        .metadata
        .wcs
        .expect("a WCS");
    assert_eq!(wcs.cd, matrix(-SCALE, 0.0, 0.0, -SCALE));
}

#[test]
fn reads_cdelt_with_crota2() {
    let cd = vec![
        card("CDELT1", &format!("{}", -SCALE)),
        card("CDELT2", &format!("{SCALE}")),
        card("CROTA2", "30"),
    ];
    let wcs = decode_cards(&standard_cards(Some(cd)))
        .metadata
        .wcs
        .expect("a WCS");
    // Paper I: CD1_1 = CDELT1 cos r, CD1_2 = -CDELT2 sin r, CD2_1 = CDELT1 sin r, CD2_2 = CDELT2 cos r (file side).
    let (c, s) = (30.0_f64.to_radians().cos(), 30.0_f64.to_radians().sin());
    assert!((wcs.cd.m11 - -SCALE * c).abs() < 1e-15 && (wcs.cd.m12 - SCALE * s).abs() < 1e-15);
    assert!((wcs.cd.m21 - -SCALE * s).abs() < 1e-15 && (wcs.cd.m22 - -SCALE * c).abs() < 1e-15);
    assert!((wcs.rotation_degrees().abs() - 30.0).abs() < 1e-9 && !wcs.is_mirrored());
}

#[test]
fn a_cd_matrix_wins_over_cdelt_and_pc() {
    let extra = cards(&[("CDELT1", "5"), ("CDELT2", "5"), ("CROTA2", "45")]);
    let wcs = decode_cards(&with_cards(standard_cards(None), extra))
        .metadata
        .wcs
        .expect("a WCS");
    assert_eq!(wcs.cd, matrix(-SCALE, 0.0, 0.0, -SCALE));
}

#[test]
fn accepts_icrs_and_fk5_j2000() {
    let variants = [
        vec![card("RADESYS", "'ICRS'")],
        vec![card("RADESYS", "'FK5'"), card("EQUINOX", "2000.0")],
        vec![card("EQUINOX", "2000")],
        vec![],
    ];
    for extra in variants {
        let text = format!("{extra:?}");
        assert!(
            decode_cards(&with_cards(standard_cards(None), extra))
                .metadata
                .wcs
                .is_some(),
            "{text}"
        );
    }
}

#[test]
fn refuses_what_it_cannot_use_and_keeps_the_cards_raw() {
    let cases = [
        ("another frame", card("RADESYS", "'FK4'")),
        ("another equinox", card("EQUINOX", "1950.0")),
        ("not an equinox", card("EQUINOX", "'J2000'")),
        ("arcminutes", card("CUNIT1", "'arcmin'")),
        ("a turned pole", card("LONPOLE", "0")),
        ("a broken matrix entry", card("CD1_2", "'x'")),
    ];
    for (name, extra) in cases {
        let metadata = decode_cards(&with_cards(standard_cards(None), vec![extra])).metadata;
        assert!(metadata.wcs.is_none(), "{name}");
        assert_eq!(
            metadata.header_cards.get("CRVAL1").map(String::as_str),
            Some("83.82"),
            "{name}"
        );
        assert_eq!(
            metadata.header_cards.get("CTYPE1").map(String::as_str),
            Some("'RA---TAN'"),
            "{name}"
        );
    }
}

#[test]
fn refuses_other_projections_and_partial_headers() {
    let arc = replace_card(standard_cards(None), "CTYPE1", "'RA---ARC'");
    let metadata = decode_cards(&arc).metadata;
    assert!(metadata.wcs.is_none());
    assert_eq!(
        metadata.header_cards.get("CTYPE1").map(String::as_str),
        Some("'RA---ARC'")
    );
    for missing in [
        "CTYPE1", "CTYPE2", "CRVAL1", "CRVAL2", "CRPIX1", "CRPIX2", "CD1_1",
    ] {
        let cards: Vec<String> = standard_cards(None)
            .into_iter()
            .filter(|c| !c.starts_with(missing))
            .collect();
        assert!(
            decode_cards(&cards).metadata.wcs.is_none(),
            "without {missing}"
        );
    }
    // Without any matrix there is no scale; a zero or singular matrix cannot be inverted.
    assert!(
        decode_cards(&standard_cards(Some(vec![])))
            .metadata
            .wcs
            .is_none()
    );
    let zero = vec![card("CD1_1", "0"), card("CD2_2", "0")];
    assert!(
        decode_cards(&standard_cards(Some(zero)))
            .metadata
            .wcs
            .is_none()
    );
    let singular = vec![
        card("CD1_1", "1"),
        card("CD1_2", "2"),
        card("CD2_1", "2"),
        card("CD2_2", "4"),
    ];
    assert!(
        decode_cards(&standard_cards(Some(singular)))
            .metadata
            .wcs
            .is_none()
    );
    // A declination beyond the pole.
    let beyond = replace_card(standard_cards(None), "CRVAL2", "95");
    assert!(decode_cards(&beyond).metadata.wcs.is_none());
}

#[test]
fn reads_sip_coefficients_in_buffer_space() {
    let extra = cards(&[
        ("A_ORDER", "2"),
        ("A_2_0", "1e-6"),
        ("A_0_2", "2e-6"),
        ("B_ORDER", "2"),
        ("B_1_1", "3e-6"),
        ("B_2_0", "4e-6"),
    ]);
    let wcs = decode_cards(&with_cards(tan_sip(standard_cards(None)), extra))
        .metadata
        .wcs
        .expect("a WCS");
    let sip = wcs.sip.expect("SIP polynomials");
    assert_eq!(sip.a.order(), 2);
    assert_eq!(sip.a.terms(), [term(0, 2, 2e-6), term(2, 0, 1e-6)]);
    // v runs the other way in the buffer: A_p_q changes its sign with an odd q, B_p_q with an even q.
    assert_eq!(sip.b.terms(), [term(1, 1, 3e-6), term(2, 0, -4e-6)]);
    assert!(sip.inverse.is_none());
}

#[test]
fn a_sip_suffix_needs_both_forward_polynomials() {
    let suffixed = tan_sip(standard_cards(None));
    let has_wcs = |extra: Vec<String>| {
        decode_cards(&with_cards(suffixed.clone(), extra))
            .metadata
            .wcs
            .is_some()
    };
    assert!(!has_wcs(vec![]));
    assert!(!has_wcs(cards(&[("A_ORDER", "2"), ("A_2_0", "1e-6")])));
    assert!(!has_wcs(cards(&[("A_ORDER", "2"), ("B_ORDER", "12")])));
    assert!(!has_wcs(cards(&[
        ("A_ORDER", "2"),
        ("B_ORDER", "2"),
        ("A_2_0", "'x'")
    ])));
    // Only one of the inverse polynomials is not an inverse.
    assert!(!has_wcs(cards(&[
        ("A_ORDER", "2"),
        ("B_ORDER", "2"),
        ("AP_ORDER", "2")
    ])));
    // Both forward polynomials and both inverse ones are a full SIP.
    assert!(has_wcs(cards(&[("A_ORDER", "2"), ("B_ORDER", "2")])));
    // SIP keywords next to a plain TAN are not used.
    let extra = cards(&[("A_ORDER", "2"), ("B_ORDER", "2"), ("A_2_0", "1e-6")]);
    let plain = decode_cards(&with_cards(standard_cards(None), extra)).metadata;
    assert!(plain.wcs.is_some() && plain.wcs.is_some_and(|wcs| wcs.sip.is_none()));
}

// MARK: Pointing hints

#[test]
fn reads_ra_and_dec_in_degrees() {
    let metadata = decode_cards(&cards(&[("RA", "83.82"), ("DEC", "-5.39")])).metadata;
    assert_eq!(metadata.pointing, Some(SkyCoordinate::new(83.82, -5.39)));
    assert!(
        !metadata.header_cards.contains_key("RA") && !metadata.header_cards.contains_key("DEC")
    );
}

#[test]
fn reads_sexagesimal_objctra_and_objctdec() {
    let metadata = decode_cards(&cards(&[
        ("OBJCTRA", "'05 35 17.3'"),
        ("OBJCTDEC", "'-05 23 28'"),
    ]))
    .metadata;
    let position = metadata.pointing.expect("a pointing");
    assert!(
        (position.ra - 83.82208333333333).abs() < 1e-9
            && (position.dec - -5.391111111111111).abs() < 1e-9
    );
    assert!(!metadata.header_cards.contains_key("OBJCTRA"));
}

#[test]
fn reads_decimal_objctra_as_degrees_and_colon_separated_text() {
    let decimal = decode_cards(&cards(&[("OBJCTRA", "83.82"), ("OBJCTDEC", "-5.39")]))
        .metadata
        .pointing;
    assert_eq!(decimal, Some(SkyCoordinate::new(83.82, -5.39)));
    let colon = decode_cards(&cards(&[("RA", "'05:35:17'"), ("DEC", "'-00:30:00'")]))
        .metadata
        .pointing
        .expect("a pointing");
    assert!((colon.dec - -0.5).abs() < 1e-12 && (colon.ra - 83.82083333333334).abs() < 1e-9);
}

#[test]
fn an_unreadable_pair_stays_a_raw_card_and_the_other_pair_is_tried() {
    let broken = decode_cards(&cards(&[("RA", "'unknown'"), ("DEC", "-5.39")])).metadata;
    assert!(broken.pointing.is_none());
    assert_eq!(
        broken.header_cards.get("RA").map(String::as_str),
        Some("'unknown'")
    );
    let fallback = decode_cards(&cards(&[
        ("RA", "'unknown'"),
        ("DEC", "-5.39"),
        ("OBJCTRA", "'05 35 17'"),
        ("OBJCTDEC", "'-05 23 28'"),
    ]))
    .metadata;
    assert!(fallback.pointing.is_some());
    assert!(
        decode_cards(&cards(&[("RA", "83.82")]))
            .metadata
            .pointing
            .is_none()
    );
    assert!(
        decode_cards(&cards(&[("RA", "83.82"), ("DEC", "-95")]))
            .metadata
            .pointing
            .is_none()
    );
}

#[test]
fn reads_target_optics_and_binning() {
    let metadata = decode_cards(&cards(&[
        ("OBJECT", "'M 42'"),
        ("FOCALLEN", "480"),
        ("XPIXSZ", "3.76"),
        ("XBINNING", "2"),
        ("YBINNING", "2"),
    ]))
    .metadata;
    assert_eq!(metadata.object_name.as_deref(), Some("M 42"));
    assert_eq!(metadata.focal_length, Some(480.0));
    assert_eq!(metadata.pixel_size, Some(3.76));
    assert_eq!(metadata.binning, Some(PixelBinning { x: 2, y: 2 }));
    assert!(metadata.header_cards.is_empty());
    assert!(
        (metadata.approximate_pixel_scale().expect("a scale") - 206.265 * 3.76 * 2.0 / 480.0).abs()
            < 1e-12
    );
}

#[test]
fn falls_back_to_pixsize_and_only_accepts_sane_numbers() {
    let pixel_size = |list: &[(&str, &str)]| decode_cards(&cards(list)).metadata.pixel_size;
    assert_eq!(pixel_size(&[("PIXSIZE1", "4.63")]), Some(4.63));
    assert_eq!(pixel_size(&[("PIXSIZE", "5.9")]), Some(5.9));
    assert_eq!(
        pixel_size(&[("XPIXSZ", "3.76"), ("PIXSIZE1", "4.63")]),
        Some(3.76)
    );
    let bad = decode_cards(&cards(&[
        ("FOCALLEN", "-5"),
        ("XPIXSZ", "0"),
        ("XBINNING", "0"),
        ("OBJECT", "''"),
    ]))
    .metadata;
    assert!(
        bad.focal_length.is_none()
            && bad.pixel_size.is_none()
            && bad.binning.is_none()
            && bad.object_name.is_none()
    );
    assert_eq!(
        bad.header_cards.get("FOCALLEN").map(String::as_str),
        Some("-5")
    );
    let binning = |list: &[(&str, &str)]| decode_cards(&cards(list)).metadata.binning;
    assert_eq!(
        binning(&[("XBINNING", "3")]),
        Some(PixelBinning { x: 3, y: 3 })
    );
    assert_eq!(
        binning(&[("XBINNING", "2"), ("YBINNING", "1")]),
        Some(PixelBinning { x: 2, y: 1 })
    );
}

// MARK: Round trip

fn sample(sip: bool, inverse: bool) -> Wcs {
    let polynomials = Sip {
        a: Polynomial::new(2, vec![term(2, 0, 2.5e-7), term(1, 1, -3.125e-7)]),
        b: Polynomial::new(3, vec![term(0, 2, 1.5e-7), term(3, 0, -1.25e-10)]),
        inverse: inverse.then(|| SipInverse {
            ap: Polynomial::new(2, vec![term(2, 0, -2.5e-7), term(0, 2, 7.5e-8)]),
            bp: Polynomial::new(2, vec![term(1, 1, 1.0e-7)]),
        }),
    };
    Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: PixelPoint { x: 4.25, y: 2.75 },
        cd: matrix(-0.000873, 0.000041, -0.000042, -0.000871),
        sip: sip.then_some(polynomials),
    }
}

fn image_with(metadata: ImageMetadata) -> ImageBuffer {
    ImageBuffer::filled(8, 6, 1, 0.5)
        .unwrap()
        .with_metadata(metadata)
}

fn full_metadata(sip: bool, inverse: bool) -> ImageMetadata {
    ImageMetadata {
        exposure_time: Some(60.0),
        frame_type: Some(stack_core::FrameType::Light),
        filter: Some("L".into()),
        pointing: Some(SkyCoordinate::new(83.8225, -5.3875)),
        object_name: Some("M 42".into()),
        focal_length: Some(480.0),
        pixel_size: Some(3.76),
        binning: Some(PixelBinning { x: 2, y: 1 }),
        wcs: Some(sample(sip, inverse)),
        header_cards: [("TELESCOP".to_string(), "'RC8'".to_string())].into(),
        ..ImageMetadata::default()
    }
}

#[test]
fn fits_writes_and_reads_the_same_wcs() {
    for with_sip in [false, true] {
        let original = image_with(full_metadata(with_sip, true));
        let loaded = FitsReader.decode(&FitsWriter.encode(&original)).unwrap();
        assert_eq!(loaded.metadata.wcs, original.metadata.wcs, "sip {with_sip}");
        assert_eq!(loaded.metadata, original.metadata, "sip {with_sip}");
        if with_sip {
            assert!(
                loaded
                    .metadata
                    .wcs
                    .and_then(|wcs| wcs.sip)
                    .is_some_and(|sip| sip.inverse.is_some())
            );
        }
    }
}

#[test]
fn fits_writes_the_file_convention_and_each_card_once() {
    let bytes = FitsWriter.encode(&image_with(full_metadata(true, true)));
    let keywords = keywords(&bytes);
    let unique: std::collections::BTreeSet<_> = keywords.iter().collect();
    assert_eq!(unique.len(), keywords.len());
    // Height 6, buffer CRPIX (4.25, 2.75): file CRPIX = (5.25, 6 - 1 - 2.75 + 1 = 3.25), and CD flips its second column.
    assert_eq!(entry(&bytes, "CRPIX1").as_deref(), Some("5.25"));
    assert_eq!(entry(&bytes, "CRPIX2").as_deref(), Some("3.25"));
    assert_eq!(entry(&bytes, "CD1_1").as_deref(), Some("-0.000873"));
    assert_eq!(entry(&bytes, "CD1_2").as_deref(), Some("-4.1E-05"));
    assert_eq!(entry(&bytes, "CD2_1").as_deref(), Some("-4.2E-05"));
    assert_eq!(entry(&bytes, "CD2_2").as_deref(), Some("0.000871"));
    assert_eq!(entry(&bytes, "CTYPE1").as_deref(), Some("'RA---TAN-SIP'"));
    assert_eq!(entry(&bytes, "CTYPE2").as_deref(), Some("'DEC--TAN-SIP'"));
    for keyword in ["A_ORDER", "A_2_0", "BP_1_1", "TELESCOP"] {
        assert!(keywords.contains(&keyword.to_string()), "{keyword}");
    }
}

#[test]
fn a_raw_wcs_card_cannot_duplicate_the_typed_one() {
    let mut metadata = ImageMetadata {
        wcs: Some(sample(false, true)),
        header_cards: [
            ("CRVAL1", "1"),
            ("CTYPE1", "'RA---ARC'"),
            ("CDELT1", "2"),
            ("A_ORDER", "2"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect(),
        ..ImageMetadata::default()
    };
    metadata.pointing = Some(SkyCoordinate::new(1.0, 2.0));
    metadata.header_cards.insert("RA".into(), "9".into());
    let bytes = FitsWriter.encode(&image_with(metadata.clone()));
    let keywords = keywords(&bytes);
    let unique: std::collections::BTreeSet<_> = keywords.iter().collect();
    assert_eq!(unique.len(), keywords.len());
    // A_ORDER is not covered by a WCS without SIP, so it stays what the file had; the covered ones are gone.
    assert!(keywords.contains(&"A_ORDER".to_string()) && !keywords.contains(&"CDELT1".to_string()));
    let loaded = FitsReader.decode(&bytes).unwrap().metadata;
    assert!(loaded.wcs == metadata.wcs && loaded.pointing == metadata.pointing);
}

#[test]
fn a_header_without_a_usable_wcs_writes_its_raw_cards_back() {
    let original = decode_cards(&replace_card(standard_cards(None), "CTYPE1", "'RA---ARC'"));
    assert!(original.metadata.wcs.is_none());
    let loaded = FitsReader.decode(&FitsWriter.encode(&original)).unwrap();
    assert!(
        loaded.metadata.wcs.is_none()
            && loaded.metadata.header_cards == original.metadata.header_cards
    );
    assert_eq!(
        loaded
            .metadata
            .header_cards
            .get("CTYPE1")
            .map(String::as_str),
        Some("'RA---ARC'")
    );
}

#[test]
fn the_size_of_the_file_includes_the_world_coordinate_cards() {
    let metadata = full_metadata(true, true);
    let bytes = FitsWriter.encode(&image_with(metadata.clone()));
    assert_eq!(bytes.len(), FitsWriter::encoded_size(8, 6, 1, &metadata));
    assert!(bytes.len() > 2 * 2880);
}

#[test]
fn hints_also_go_out_as_sexagesimal_cards() {
    let metadata = ImageMetadata {
        pointing: Some(SkyCoordinate::new(83.82208333333333, -5.391111111111111)),
        ..ImageMetadata::default()
    };
    let bytes = FitsWriter.encode(&image_with(metadata));
    assert_eq!(entry(&bytes, "OBJCTRA").as_deref(), Some("'05 35 17.30'"));
    assert_eq!(entry(&bytes, "OBJCTDEC").as_deref(), Some("'-05 23 28.0'"));
    // The decimal cards hold the exact position: the reader prefers them.
    assert_eq!(
        entry(&bytes, "RA").and_then(|v| v.parse::<f64>().ok()),
        Some(83.82208333333333)
    );
    assert_eq!(
        entry(&bytes, "DEC").and_then(|v| v.parse::<f64>().ok()),
        Some(-5.391111111111111)
    );
}
