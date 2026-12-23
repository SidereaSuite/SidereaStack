//! World coordinates and pointing hints in a header (Swift: `FITSWorldCoordinates`): `Wcs` and the optional fields of
//! `ImageMetadata` they come from.

use std::collections::BTreeSet;

use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, SipInverse, Term, Wcs};
use stack_core::{ImageMetadata, PixelBinning, SkyCoordinate};

use super::header::{Header, card, finite_number, number, push_number, quoted, string_from_raw};

// MARK: Reading

/// The pointing of the telescope: `RA`/`DEC` (degrees, or sexagesimal text) first, else `OBJCTRA`/`OBJCTDEC`
/// (sexagesimal hours and degrees, or degrees). Both halves must be readable.
pub(crate) fn pointing(header: &Header) -> Option<SkyCoordinate> {
    for (ra_keyword, dec_keyword) in [("RA", "DEC"), ("OBJCTRA", "OBJCTDEC")] {
        if let (Some(ra), Some(dec)) = (header.get(ra_keyword), header.get(dec_keyword))
            && let Some(position) =
                SkyCoordinate::from_texts(&string_from_raw(ra), &string_from_raw(dec))
        {
            return Some(position);
        }
    }
    None
}

/// `XBINNING` and `YBINNING`; when only one is there, it counts for both axes. Whole numbers of 1 and more only.
pub(crate) fn binning(header: &Header) -> Option<PixelBinning> {
    let read = |keyword: &str| -> Option<u32> {
        let value = finite_number(&string_from_raw(header.get(keyword)?))?;
        (value.fract() == 0.0 && (1.0..=f64::from(u32::MAX)).contains(&value))
            .then_some(value as u32)
    };
    let x = read("XBINNING").or_else(|| read("YBINNING"))?;
    Some(PixelBinning {
        x,
        y: read("YBINNING").unwrap_or(x),
    })
}

/// The gnomonic WCS of the header (`RA---TAN`/`DEC--TAN`, with or without the `-SIP` suffix) in the pixel space of the
/// buffer, or `None` when the header has none or one Siderea cannot use: another projection, a frame other than ICRS or
/// FK5 J2000, units other than degrees, a missing or unreadable reference point, a matrix that cannot be inverted, an
/// unreadable or partial SIP polynomial. The cards of such a WCS stay raw cards.
///
/// The matrix may come as `CDi_j`, as `CDELTi` with `PCi_j`, or as `CDELTi` with `CROTA2` (Greisen & Calabretta 2002,
/// section 6.1 and appendix; Calabretta & Greisen 2002, section 2.1.2). `CDi_j` wins when several are there.
pub(crate) fn world_coordinates(
    header: &Header,
    image_height: usize,
    rows_run_up: bool,
) -> Option<Wcs> {
    let text = |keyword: &str| header.get(keyword).map(|raw| string_from_raw(raw));
    let number = |keyword: &str| text(keyword).and_then(|value| finite_number(&value));
    let type1 = text("CTYPE1")?.to_uppercase();
    let type2 = text("CTYPE2")?.to_uppercase();
    let has_sip_suffix = match (type1.as_str(), type2.as_str()) {
        ("RA---TAN", "DEC--TAN") => false,
        ("RA---TAN-SIP", "DEC--TAN-SIP") => true,
        _ => return None,
    };
    // ICRS and FK5 (J2000) differ by tens of milliarcseconds; every other frame or equinox would shift stars.
    if let Some(system) = text("RADESYS").or_else(|| text("RADECSYS")) {
        let system = system.to_uppercase();
        if system != "ICRS" && system != "FK5" {
            return None;
        }
    }
    if header.contains_key("EQUINOX") {
        let equinox = number("EQUINOX")?;
        if (equinox - 2000.0).abs() >= 1e-6 {
            return None;
        }
    }
    for keyword in ["CUNIT1", "CUNIT2"] {
        if let Some(unit) = text(keyword)
            && unit.to_lowercase() != "deg"
        {
            return None;
        }
    }
    let ra = number("CRVAL1")?;
    let dec = number("CRVAL2")?;
    if dec.abs() > 90.0 {
        return None;
    }
    let pixel_x = number("CRPIX1")?;
    let pixel_y = number("CRPIX2")?;
    // LONPOLE only matters at the pole itself; any other value than the default would turn the picture.
    if header.contains_key("LONPOLE") {
        let longitude_pole = number("LONPOLE")?;
        if longitude_pole != if dec >= 90.0 { 0.0 } else { 180.0 } {
            return None;
        }
    }
    let cd = linear_matrix(header, &number)?;
    let determinant = cd.determinant();
    if determinant == 0.0 || !determinant.is_finite() || cd.inverse().is_none() {
        return None;
    }
    let sip = if has_sip_suffix {
        Some(sip_distortion(header, &number)?)
    } else {
        None
    };
    let file = Wcs {
        crval: SkyCoordinate::new(ra, dec),
        crpix: PixelPoint {
            x: pixel_x,
            y: pixel_y,
        },
        cd,
        sip,
    };
    Some(Wcs::from_fits(&file, image_height, rows_run_up))
}

fn linear_matrix(header: &Header, number: &dyn Fn(&str) -> Option<f64>) -> Option<Matrix> {
    // The values of the listed keywords, `defaults` where a card is missing; `None` when a present card is unreadable.
    let entries = |keywords: [&str; 4], defaults: [f64; 4]| -> Option<[f64; 4]> {
        let mut values = defaults;
        for (index, keyword) in keywords.iter().enumerate() {
            if header.contains_key(*keyword) {
                values[index] = number(keyword)?;
            }
        }
        Some(values)
    };
    let cd_keywords = ["CD1_1", "CD1_2", "CD2_1", "CD2_2"];
    if cd_keywords.iter().any(|k| header.contains_key(*k)) {
        // Entries missing from a CD matrix are 0.
        let cd = entries(cd_keywords, [0.0; 4])?;
        return Some(Matrix {
            m11: cd[0],
            m12: cd[1],
            m21: cd[2],
            m22: cd[3],
        });
    }
    if !header.contains_key("CDELT1") || !header.contains_key("CDELT2") {
        return None;
    }
    let cdelt1 = number("CDELT1")?;
    let cdelt2 = number("CDELT2")?;
    let pc_keywords = ["PC1_1", "PC1_2", "PC2_1", "PC2_2"];
    if pc_keywords.iter().any(|k| header.contains_key(*k)) {
        let pc = entries(pc_keywords, [1.0, 0.0, 0.0, 1.0])?;
        return Some(Matrix {
            m11: cdelt1 * pc[0],
            m12: cdelt1 * pc[1],
            m21: cdelt2 * pc[2],
            m22: cdelt2 * pc[3],
        });
    }
    let mut rotation = 0.0;
    if header.contains_key("CROTA2") {
        rotation = number("CROTA2")? * std::f64::consts::PI / 180.0;
    }
    Some(Matrix {
        m11: cdelt1 * rotation.cos(),
        m12: -cdelt2 * rotation.sin(),
        m21: cdelt1 * rotation.sin(),
        m22: cdelt2 * rotation.cos(),
    })
}

enum PolynomialCards {
    Absent,
    Invalid,
    Found(Polynomial),
}

/// `A_ORDER`/`A_p_q` and the `B` set for the forward polynomials (both required), `AP`/`BP` for the inverse (both or
/// neither). `None` when a required set is missing or unreadable.
fn sip_distortion(header: &Header, number: &dyn Fn(&str) -> Option<f64>) -> Option<Sip> {
    let polynomial = |prefix: &str| -> PolynomialCards {
        if !header.contains_key(&format!("{prefix}_ORDER")) {
            return PolynomialCards::Absent;
        }
        let order = number(&format!("{prefix}_ORDER"))
            .filter(|value| value.fract() == 0.0 && (0.0..=9.0).contains(value))
            .map(|value| value as u32);
        let Some(order) = order else {
            return PolynomialCards::Invalid;
        };
        let mut terms = Vec::new();
        for p in 0..=order {
            for q in 0..=(order - p) {
                let keyword = format!("{prefix}_{p}_{q}");
                if header.contains_key(&keyword) {
                    let Some(coefficient) = number(&keyword) else {
                        return PolynomialCards::Invalid;
                    };
                    terms.push(Term { p, q, coefficient });
                }
            }
        }
        PolynomialCards::Found(Polynomial::new(order, terms))
    };
    let (PolynomialCards::Found(a), PolynomialCards::Found(b)) = (polynomial("A"), polynomial("B"))
    else {
        return None;
    };
    match (polynomial("AP"), polynomial("BP")) {
        (PolynomialCards::Absent, PolynomialCards::Absent) => Some(Sip {
            a,
            b,
            inverse: None,
        }),
        (PolynomialCards::Found(ap), PolynomialCards::Found(bp)) => Some(Sip {
            a,
            b,
            inverse: Some(SipInverse { ap, bp }),
        }),
        _ => None,
    }
}

// MARK: Writing

/// The keywords `world_coordinate_cards` writes for `wcs` and the reader consumes with it: everything that would be a
/// duplicate or a contradiction if it stayed behind as a raw card.
pub(crate) fn world_coordinate_keywords(wcs: &Wcs) -> BTreeSet<String> {
    let mut keywords: BTreeSet<String> = [
        "CTYPE1", "CTYPE2", "CUNIT1", "CUNIT2", "CRVAL1", "CRVAL2", "CRPIX1", "CRPIX2", "CD1_1",
        "CD1_2", "CD2_1", "CD2_2", "CDELT1", "CDELT2", "CROTA1", "CROTA2", "PC1_1", "PC1_2",
        "PC2_1", "PC2_2", "RADESYS", "RADECSYS", "EQUINOX", "LONPOLE", "LATPOLE",
    ]
    .iter()
    .map(|k| k.to_string())
    .collect();
    if wcs.sip.is_some() {
        for prefix in ["A", "B", "AP", "BP"] {
            keywords.insert(format!("{prefix}_ORDER"));
            for p in 0..=9 {
                for q in 0..=9 {
                    keywords.insert(format!("{prefix}_{p}_{q}"));
                }
            }
        }
    }
    keywords
}

/// The cards of `wcs` for an image of this height, in FITS pixel space. Empty when a number is not finite, since FITS
/// has no text for it.
pub(crate) fn world_coordinate_cards(wcs: &Wcs, image_height: usize) -> Vec<String> {
    let file = wcs.for_fits(image_height, true);
    let values = [
        file.crval.ra,
        file.crval.dec,
        file.crpix.x,
        file.crpix.y,
        file.cd.m11,
        file.cd.m12,
        file.cd.m21,
        file.cd.m22,
    ];
    let texts: Vec<String> = values.iter().filter_map(|value| number(*value)).collect();
    if texts.len() != values.len() {
        return Vec::new();
    }
    let suffix = if file.sip.is_some() { "-SIP" } else { "" };
    let mut cards = vec![
        card("CTYPE1", &quoted(&format!("RA---TAN{suffix}"))),
        card("CTYPE2", &quoted(&format!("DEC--TAN{suffix}"))),
        card("CUNIT1", &quoted("deg")),
        card("CUNIT2", &quoted("deg")),
        card("CRVAL1", &texts[0]),
        card("CRVAL2", &texts[1]),
        card("CRPIX1", &texts[2]),
        card("CRPIX2", &texts[3]),
        card("CD1_1", &texts[4]),
        card("CD1_2", &texts[5]),
        card("CD2_1", &texts[6]),
        card("CD2_2", &texts[7]),
        card("RADESYS", &quoted("ICRS")),
    ];
    if let Some(sip) = &file.sip {
        cards.extend(polynomial_cards("A", &sip.a));
        cards.extend(polynomial_cards("B", &sip.b));
        if let Some(inverse) = &sip.inverse {
            cards.extend(polynomial_cards("AP", &inverse.ap));
            cards.extend(polynomial_cards("BP", &inverse.bp));
        }
    }
    cards
}

/// `<prefix>_ORDER` and one card per non-zero term. A term whose number has no FITS text is left out.
fn polynomial_cards(prefix: &str, polynomial: &Polynomial) -> Vec<String> {
    let mut cards = vec![card(
        &format!("{prefix}_ORDER"),
        &polynomial.order().to_string(),
    )];
    for term in polynomial.terms() {
        if term.p <= 9
            && term.q <= 9
            && let Some(text) = number(term.coefficient)
        {
            cards.push(card(&format!("{prefix}_{}_{}", term.p, term.q), &text));
        }
    }
    cards
}

/// Pointing, target, optics and binning as standard cards. The position goes out twice, as `RA`/`DEC` in degrees (the
/// exact value the reader prefers) and as `OBJCTRA`/`OBJCTDEC` in sexagesimal text for programs that read only those.
pub(crate) fn hint_cards(metadata: &ImageMetadata) -> Vec<String> {
    let mut cards = Vec::new();
    if let Some(position) = metadata.pointing
        && let (Some(ra), Some(dec)) = (number(position.ra), number(position.dec))
    {
        cards.push(card("RA", &ra));
        cards.push(card("DEC", &dec));
        cards.push(card(
            "OBJCTRA",
            &quoted(&spaced(&position.right_ascension_text(2))),
        ));
        cards.push(card(
            "OBJCTDEC",
            &quoted(&spaced(&position.declination_text(1))),
        ));
    }
    if let Some(name) = &metadata.object_name {
        cards.push(card("OBJECT", &quoted(name)));
    }
    push_number(&mut cards, "FOCALLEN", metadata.focal_length);
    push_number(&mut cards, "XPIXSZ", metadata.pixel_size);
    if let Some(binning) = metadata.binning {
        cards.push(card("XBINNING", &binning.x.to_string()));
        cards.push(card("YBINNING", &binning.y.to_string()));
    }
    cards
}

/// "05h35m17.30s" as "05 35 17.30": the blank-separated form capture programs write into `OBJCTRA`.
fn spaced(text: &str) -> String {
    text.replace(['h', 'd', 'm'], " ").replace('s', "")
}
