//! Cards of a FITS header and `ImageMetadata` (Swift: `FITSHeader`), shared by the reader and the writer.

use std::collections::{BTreeMap, BTreeSet};

use stack_core::{BayerPattern, FrameType, ImageMetadata};

use super::CARD_SIZE;
use super::world;

/// Keywords that describe the data layout; the reader and writer handle them, they never become metadata.
pub(crate) const STRUCTURAL_KEYWORDS: &[&str] = &[
    "SIMPLE", "BITPIX", "NAXIS", "NAXIS1", "NAXIS2", "NAXIS3", "EXTEND", "BSCALE", "BZERO", "END",
    "ROWORDER",
];

/// The header of a file: keyword to raw value (comments stripped, strings still quoted). A keyword that occurs twice
/// keeps its last card.
pub(crate) type Header = BTreeMap<String, String>;

/// What Swift's `CharacterSet.whitespaces` trims: blanks and tabs, no line breaks.
pub(crate) fn is_blank(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace()
            && !matches!(
                c,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ))
}

pub(crate) fn trim_blanks(text: &str) -> &str {
    text.trim_matches(is_blank)
}

/// The keywords whose value `metadata` already holds in a typed field. These are written from the field and never as
/// raw cards. A typed keyword whose field stayed empty because the value did not fit (BAYERPAT 'XTRANS', GAIN 'high',
/// IMAGETYP 'Snapshot') is not covered: it travels as a raw card so it is not lost. BAYERPAT, XBAYROFF and YBAYROFF
/// belong together: the offsets only mean something with a readable pattern.
pub(crate) fn keywords_covered_by(metadata: &ImageMetadata) -> BTreeSet<String> {
    let mut covered: BTreeSet<String> = BTreeSet::new();
    let mut add = |keywords: &[&str]| covered.extend(keywords.iter().map(|k| k.to_string()));
    if metadata.bayer_pattern.is_some() {
        add(&["BAYERPAT", "XBAYROFF", "YBAYROFF"]);
    }
    if metadata.exposure_time.is_some() {
        add(&["EXPTIME", "EXPOSURE"]);
    }
    if metadata.frame_type.is_some() {
        add(&["IMAGETYP", "FRAMETYP"]);
    }
    if metadata.gain.is_some() {
        add(&["GAIN"]);
    }
    if metadata.electron_gain.is_some() {
        add(&["EGAIN"]);
    }
    if metadata.iso.is_some() {
        add(&["ISOSPEED"]);
    }
    if metadata.sensor_temperature.is_some() {
        add(&["CCD-TEMP"]);
    }
    if metadata.filter.is_some() {
        add(&["FILTER"]);
    }
    if metadata.date_obs.is_some() {
        add(&["DATE-OBS"]);
    }
    if metadata.pointing.is_some() {
        add(&["RA", "DEC", "OBJCTRA", "OBJCTDEC"]);
    }
    if metadata.object_name.is_some() {
        add(&["OBJECT"]);
    }
    if metadata.focal_length.is_some() {
        add(&["FOCALLEN"]);
    }
    if metadata.pixel_size.is_some() {
        add(&["XPIXSZ", "PIXSIZE1", "PIXSIZE"]);
    }
    if metadata.binning.is_some() {
        add(&["XBINNING", "YBINNING"]);
    }
    if let Some(wcs) = &metadata.wcs {
        covered.extend(world::world_coordinate_keywords(wcs));
    }
    covered
}

/// The value part of a card (columns 11-80) without its comment. A quoted string may contain `/`, so the comment only
/// starts after the closing quote.
pub(crate) fn raw_value_in_field(field: &str) -> String {
    let trimmed = field.trim_start_matches(' ');
    if !trimmed.starts_with('\'') {
        let value = field.split('/').next().unwrap_or("");
        return trim_blanks(value).to_string();
    }
    let chars: Vec<(usize, char)> = trimmed.char_indices().collect();
    let mut index = 1;
    while index < chars.len() {
        if chars[index].1 == '\'' {
            if chars.get(index + 1).is_some_and(|&(_, c)| c == '\'') {
                index += 2; // '' is an escaped quote
            } else {
                // Up to and including the closing quote.
                return trimmed[..chars[index].0 + 1].to_string();
            }
        } else {
            index += 1;
        }
    }
    trimmed.to_string()
}

/// A string value without quotes, escapes and trailing blanks; other values unchanged.
pub(crate) fn string_from_raw(raw: &str) -> String {
    if !raw.starts_with('\'') {
        return raw.to_string();
    }
    let inner = &raw[1..];
    let inner = if raw.chars().count() > 1 && raw.ends_with('\'') {
        &inner[..inner.len() - 1]
    } else {
        inner
    };
    trim_blanks(&inner.replace("''", "'")).to_string()
}

/// A real number from a header value: `D` counts as the exponent letter like `E` ("1.8D2" is 180), NaN and infinity
/// are no numbers (a card like `GAIN = 1E999` or `EXPTIME = INF` would otherwise travel into every sum and every text).
pub(crate) fn finite_number(text: &str) -> Option<f64> {
    let trimmed = trim_blanks(text);
    let value = trimmed.parse::<f64>().ok().or_else(|| {
        trimmed
            .replace('D', "E")
            .replace('d', "e")
            .parse::<f64>()
            .ok()
    });
    value.filter(|v| v.is_finite())
}

/// An exposure time is not negative; a negative one would scale a dark backwards, so the card stays a raw card.
pub(crate) fn exposure(value: f64) -> Option<f64> {
    (value >= 0.0).then_some(value)
}

/// A value above zero, for sizes and lengths: a zero or negative focal length would only mislead a solver.
pub(crate) fn positive(value: f64) -> Option<f64> {
    (value > 0.0).then_some(value)
}

/// A missing offset counts as 0. A present one must be a finite integer of sane size: a corrupt header must not
/// crash the reader.
fn bayer_offset(value: Option<f64>) -> Option<i64> {
    let Some(value) = value else { return Some(0) };
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 1_000_000.0 {
        Some(value as i64)
    } else {
        None
    }
}

/// `file_row_of_top_row` is the row in file order that became the buffer's top row (0, or height - 1 after the flip).
/// BAYERPAT describes the cell at file position (XBAYROFF, YBAYROFF), so the buffer's pattern is that cell shifted to
/// the buffer's top-left pixel. The world coordinates are converted into the buffer's pixel space (`Wcs`):
/// `image_height` is the buffer's height and `wcs_rows_run_up` says whether the card values count rows from the bottom
/// (FITS) or from the top (`ROWORDER = 'TOP-DOWN'`).
pub(crate) fn metadata_from_header(
    header: &Header,
    file_row_of_top_row: usize,
    image_height: usize,
    wcs_rows_run_up: bool,
) -> ImageMetadata {
    let string = |keyword: &str| header.get(keyword).map(|raw| string_from_raw(raw));
    let number = |keyword: &str| string(keyword).and_then(|text| finite_number(&text));
    // The offsets keep NaN and infinity: `bayer_offset` tells a missing card (0) from an unusable one (no pattern).
    let offset = |keyword: &str| string(keyword).and_then(|text| text.parse::<f64>().ok());

    let mut metadata = ImageMetadata::default();
    // An unusable offset leaves the pattern unset, so the three cards survive as raw cards.
    if let Some(pattern) = string("BAYERPAT").and_then(|text| BayerPattern::from_fits_value(&text))
        && let Some(x_offset) = bayer_offset(offset("XBAYROFF"))
        && let Some(y_offset) = bayer_offset(offset("YBAYROFF"))
    {
        metadata.bayer_pattern =
            Some(pattern.shifted(x_offset, y_offset + file_row_of_top_row as i64));
    }
    metadata.exposure_time = number("EXPTIME")
        .and_then(exposure)
        .or_else(|| number("EXPOSURE").and_then(exposure));
    // IMAGETYP wins over FRAMETYP even when it names no known type.
    metadata.frame_type = string("IMAGETYP")
        .or_else(|| string("FRAMETYP"))
        .and_then(|text| FrameType::from_fits_value(&text));
    metadata.gain = number("GAIN");
    metadata.electron_gain = number("EGAIN");
    metadata.iso = number("ISOSPEED");
    metadata.sensor_temperature = number("CCD-TEMP");
    metadata.filter = string("FILTER");
    metadata.date_obs = string("DATE-OBS");
    metadata.pointing = world::pointing(header);
    metadata.object_name = string("OBJECT").filter(|name| !name.is_empty());
    metadata.focal_length = number("FOCALLEN").and_then(positive);
    metadata.pixel_size = number("XPIXSZ")
        .and_then(positive)
        .or_else(|| number("PIXSIZE1").and_then(positive))
        .or_else(|| number("PIXSIZE").and_then(positive));
    metadata.binning = world::binning(header);
    metadata.wcs = world::world_coordinates(header, image_height, wcs_rows_run_up);
    let covered = keywords_covered_by(&metadata);
    metadata.header_cards = header
        .iter()
        .filter(|(keyword, _)| {
            !STRUCTURAL_KEYWORDS.contains(&keyword.as_str()) && !covered.contains(keyword.as_str())
        })
        .map(|(keyword, raw)| (keyword.clone(), raw.clone()))
        .collect();
    metadata
}

// MARK: Writing

/// Cards for the metadata of an image whose rows are written bottom-up: the pattern is moved back to the file's first
/// row, so reading the file again yields the same `bayer_pattern`. `height` is the buffer's height, which the world
/// coordinates need too (they count rows from the bottom in the file).
pub(crate) fn cards_for(metadata: &ImageMetadata, height: usize) -> Vec<String> {
    cards_with(metadata, height, height)
}

/// Like [`cards_for`] with the two heights apart, for XISF: its rows are top-down, so the Bayer pattern keeps the position
/// it has relative to the top-left pixel (`pattern_height` 1), while the world coordinates still follow the FITS convention
/// (rows counted from the bottom of an image `image_height` high).
pub(crate) fn cards_with(
    metadata: &ImageMetadata,
    pattern_height: usize,
    image_height: usize,
) -> Vec<String> {
    let mut cards = Vec::new();
    if let Some(pattern) = metadata.bayer_pattern {
        let seen = pattern.shifted(0, pattern_height as i64 - 1);
        cards.push(card("BAYERPAT", &quoted(&seen.as_str().to_uppercase())));
        cards.push(card("XBAYROFF", "0"));
        cards.push(card("YBAYROFF", "0"));
    }
    push_number(&mut cards, "EXPTIME", metadata.exposure_time);
    if let Some(frame_type) = metadata.frame_type {
        cards.push(card("IMAGETYP", &quoted(image_type(frame_type))));
    }
    push_number(&mut cards, "GAIN", metadata.gain);
    push_number(&mut cards, "EGAIN", metadata.electron_gain);
    push_number(&mut cards, "ISOSPEED", metadata.iso);
    push_number(&mut cards, "CCD-TEMP", metadata.sensor_temperature);
    if let Some(value) = &metadata.filter {
        cards.push(card("FILTER", &quoted(value)));
    }
    if let Some(value) = &metadata.date_obs {
        cards.push(card("DATE-OBS", &quoted(value)));
    }
    cards.extend(world::hint_cards(metadata));
    if let Some(wcs) = &metadata.wcs {
        cards.extend(world::world_coordinate_cards(wcs, image_height));
    }
    let covered = keywords_covered_by(metadata);
    for (keyword, raw) in &metadata.header_cards {
        if keyword.chars().count() <= 8
            && !STRUCTURAL_KEYWORDS.contains(&keyword.as_str())
            && !covered.contains(keyword.as_str())
        {
            let line = card(keyword, raw);
            if line.chars().count() <= CARD_SIZE {
                cards.push(line);
            }
        }
    }
    cards
}

/// A card for a number; none when the value is missing or has no FITS text.
pub(crate) fn push_number(cards: &mut Vec<String>, keyword: &str, value: Option<f64>) {
    if let Some(text) = value.and_then(number) {
        cards.push(card(keyword, &text));
    }
}

/// A fixed-format card: keyword in columns 1-8, "= ", strings left-aligned from column 11, other values right-aligned
/// to column 30. Headers are ASCII, so anything else becomes "?". A keyword longer than 8 characters is cut, a line
/// longer than 80 is cut when the header is assembled (as in Swift).
pub(crate) fn card(keyword: &str, raw: &str) -> String {
    let value = if raw.starts_with('\'') {
        raw.to_string()
    } else {
        format!("{raw:>20}")
    };
    let keyword: String = keyword.chars().take(8).collect();
    let line = format!("{keyword:<8}= {value}");
    line.chars()
        .map(|c| if c.is_ascii() { c } else { '?' })
        .collect()
}

/// A real number as FITS text: the standard allows only `E` or `D` as exponent letter. The digits and the layout are
/// those of Swift's `Double.description` (shortest digits that read back as the same number; plain decimal from 1e-4
/// up to 2^53, exponent form `1.5e+20` outside), in upper case. FITS has no NaN or infinity, so those have no text and
/// the card is left out.
pub(crate) fn number(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    Some(swift_description(value).to_uppercase())
}

fn swift_description(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .to_string();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let magnitude = value.abs();
    // "d.ddde<exp>": the shortest digits that round-trip.
    let scientific = format!("{magnitude:e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if (1e-4..=9_007_199_254_740_992.0).contains(&magnitude) {
        let point = exponent + 1; // digits before the decimal point
        let text = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if digits.len() as i32 <= point {
            format!("{}{}.0", digits, "0".repeat(point as usize - digits.len()))
        } else {
            format!(
                "{}.{}",
                &digits[..point as usize],
                &digits[point as usize..]
            )
        };
        return format!("{sign}{text}");
    }
    let mantissa = if digits.len() == 1 {
        digits
    } else {
        format!("{}.{}", &digits[..1], &digits[1..])
    };
    let exponent_sign = if exponent < 0 { '-' } else { '+' };
    format!("{sign}{mantissa}e{exponent_sign}{:02}", exponent.abs())
}

pub(crate) fn quoted(value: &str) -> String {
    let escaped = value.replace('\'', "''");
    format!("'{escaped:<8}'")
}

fn image_type(frame_type: FrameType) -> &'static str {
    match frame_type {
        FrameType::Light => "Light",
        FrameType::Dark => "Dark",
        FrameType::Flat => "Flat",
        FrameType::Bias => "Bias",
        FrameType::DarkFlat => "Dark Flat",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_string_and_number_value_fields() {
        for (field, expected) in [
            ("'O''Brien'          ", "O'Brien"),
            ("'a/b' / comment", "a/b"),
            ("'it''s / here' / c", "it's / here"),
            ("'L'      / filter", "L"),
            ("'unterminated     ", "unterminated"),
            ("'unterminated / x  ", "unterminated / x"),
            ("  12.5 / comment", "12.5"),
        ] {
            assert_eq!(
                string_from_raw(&raw_value_in_field(field)),
                expected,
                "{field}"
            );
        }
    }
}
