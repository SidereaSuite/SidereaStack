//! Port of `SkyCoordinateTests`: normalization, separation, the sexagesimal text and its parsing (the pointing cards of
//! a FITS header need the text half, SIDEREA-235).

use stack_core::SkyCoordinate;

#[test]
fn normalizes_right_ascension_and_clamps_declination() {
    assert_eq!(SkyCoordinate::new(-10.0, 0.0).ra, 350.0);
    assert_eq!(SkyCoordinate::new(370.0, 0.0).ra, 10.0);
    assert_eq!(SkyCoordinate::new(360.0, 0.0).ra, 0.0);
    assert_eq!(SkyCoordinate::new(0.0, 95.0).dec, 90.0);
    assert_eq!(SkyCoordinate::new(0.0, -95.0).dec, -90.0);
}

#[test]
fn angular_separation_along_the_equator_and_across_the_wrap() {
    let sep = |a: (f64, f64), b: (f64, f64)| {
        SkyCoordinate::new(a.0, a.1).angular_separation(&SkyCoordinate::new(b.0, b.1))
    };
    assert!((sep((10.0, 0.0), (25.0, 0.0)) - 15.0).abs() < 1e-12);
    assert!((sep((359.0, 0.0), (1.0, 0.0)) - 2.0).abs() < 1e-12);
    assert!((sep((0.0, 90.0), (77.0, -90.0)) - 180.0).abs() < 1e-12);
    // One degree of right ascension at declination 60 is half a degree on the sky.
    assert!((sep((10.0, 60.0), (10.001, 60.0)) - 0.0005).abs() < 1e-7);
}

fn close(actual: Option<f64>, expected: f64, text: &str) {
    match actual {
        Some(actual) => assert!(
            (actual - expected).abs() < 1e-12,
            "{text}: {actual} is not {expected}"
        ),
        None => panic!("{text} did not parse"),
    }
}

#[test]
fn formats_hours_minutes_seconds_in_ascii_with_a_dot() {
    let orion = SkyCoordinate::new(
        (5.0 + 35.0 / 60.0 + 17.3 / 3600.0) * 15.0,
        -(5.0 + 23.0 / 60.0 + 28.0 / 3600.0),
    );
    assert_eq!(orion.right_ascension_text(1), "05h35m17.3s");
    assert_eq!(orion.right_ascension_text(0), "05h35m17s");
    assert_eq!(orion.declination_text(0), "-05d23m28s");
    assert_eq!(orion.declination_text(1), "-05d23m28.0s");
    assert_eq!(
        SkyCoordinate::new(0.0, 41.269).declination_text(0),
        "+41d16m08s"
    );
}

#[test]
fn rounding_carries_into_minutes_and_hours_and_wraps_at_twenty_four() {
    // 59.96 s at one digit is 60.0 s, which must read 01m00.0s and not 00m60.0s.
    let carry = SkyCoordinate::new((59.96 / 3600.0) * 15.0, 0.0);
    assert_eq!(carry.right_ascension_text(1), "00h01m00.0s");
    assert_eq!(
        SkyCoordinate::new(359.9999999, 0.0).right_ascension_text(1),
        "00h00m00.0s"
    );
    // A tiny negative declination rounds to zero and carries no minus sign.
    assert_eq!(
        SkyCoordinate::new(0.0, -0.0000001).declination_text(0),
        "+00d00m00s"
    );
}

#[test]
fn parses_sexagesimal_right_ascension_as_hours() {
    let expected = (5.0 + 35.0 / 60.0 + 17.3 / 3600.0) * 15.0;
    for text in ["05 35 17.3", "05:35:17.3", "05h35m17.3s", "  5 35 17.3 "] {
        close(SkyCoordinate::parse_right_ascension(text), expected, text);
    }
    close(
        SkyCoordinate::parse_right_ascension("05 35"),
        (5.0 + 35.0 / 60.0) * 15.0,
        "05 35",
    );
}

#[test]
fn parses_a_single_plain_number_as_degrees() {
    assert_eq!(SkyCoordinate::parse_right_ascension("83.82"), Some(83.82));
    assert_eq!(SkyCoordinate::parse_right_ascension("360"), Some(0.0));
    assert_eq!(SkyCoordinate::parse_declination("-5.39"), Some(-5.39));
    assert_eq!(SkyCoordinate::parse_declination("41.269"), Some(41.269));
}

#[test]
fn a_sign_in_front_of_declination_belongs_to_the_whole_value() {
    // The degrees are "-00": reading them as the number -0 would lose the sign.
    close(
        SkyCoordinate::parse_declination("-00 30 00"),
        -0.5,
        "-00 30 00",
    );
    close(
        SkyCoordinate::parse_declination("-00d30m00s"),
        -0.5,
        "-00d30m00s",
    );
    close(
        SkyCoordinate::parse_declination("-05 23 28"),
        -(5.0 + 23.0 / 60.0 + 28.0 / 3600.0),
        "-05 23 28",
    );
    close(
        SkyCoordinate::parse_declination("+41:16:09"),
        41.0 + 16.0 / 60.0 + 9.0 / 3600.0,
        "+41:16:09",
    );
}

#[test]
fn rejects_text_that_is_no_coordinate() {
    for text in [
        "",
        "abc",
        "nan",
        "inf",
        "05 35 17 12",
        "05 -35 17",
        "5 60 0",
        "5 30 60",
        "24 00 00",
        "-5 30",
        "1,5",
        "5.5.5",
        "361",
    ] {
        assert_eq!(
            SkyCoordinate::parse_right_ascension(text),
            None,
            "RA {text}"
        );
    }
    for text in [
        "",
        "abc",
        "91",
        "-91",
        "90 30 00",
        "-05 60 00",
        "05 30 60",
        "1 2 3 4",
        "--5",
    ] {
        assert_eq!(SkyCoordinate::parse_declination(text), None, "Dec {text}");
    }
    assert_eq!(SkyCoordinate::from_texts("05 35 17", "bad"), None);
}

#[test]
fn builds_a_position_from_both_texts() {
    let position = SkyCoordinate::from_texts("05 35 17.3", "-05 23 28").expect("both texts parse");
    assert!((position.ra - 83.82208333333333).abs() < 1e-9);
    assert!((position.dec - -5.391111111111111).abs() < 1e-9);
}
