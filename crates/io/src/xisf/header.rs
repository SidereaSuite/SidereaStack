//! The XML header of an XISF file, as far as the reader needs it (Swift: `XISFHeader`).

use crate::l10n::tr_dual;
use std::collections::BTreeMap;

use quick_xml::Reader;
use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use stack_core::l10n::DualText;
use stack_core::{ImageMetadata, SkyCoordinate};

use crate::error::ImageFileError;
use crate::fits::header::{Header, exposure, finite_number, positive};

pub(crate) const SIGNATURE: &[u8] = b"XISF0100";
/// Signature, header length (UInt32) and four reserved bytes.
pub(crate) const PREAMBLE_SIZE: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SampleFormat {
    UInt8,
    UInt16,
    Float32,
}

impl SampleFormat {
    fn from_name(name: &str) -> Option<SampleFormat> {
        match name {
            "UInt8" => Some(SampleFormat::UInt8),
            "UInt16" => Some(SampleFormat::UInt16),
            "Float32" => Some(SampleFormat::Float32),
            _ => None,
        }
    }

    pub(super) fn bytes_per_sample(self) -> usize {
        match self {
            SampleFormat::UInt8 => 1,
            SampleFormat::UInt16 => 2,
            SampleFormat::Float32 => 4,
        }
    }

    /// One little-endian sample as a 0...1 value (floats unchanged); `bytes` holds exactly `bytes_per_sample` bytes.
    pub(super) fn sample(self, bytes: &[u8]) -> f32 {
        match self {
            SampleFormat::UInt8 => f32::from(bytes[0]) / f32::from(u8::MAX),
            SampleFormat::UInt16 => {
                f32::from(u16::from_le_bytes([bytes[0], bytes[1]])) / f32::from(u16::MAX)
            }
            SampleFormat::Float32 => {
                f32::from_bits(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
        }
    }
}

/// The first `<Image>` of the header.
pub(super) struct ImageHeader {
    pub width: usize,
    pub height: usize,
    pub channel_count: usize,
    pub sample_format: SampleFormat,
    /// `width * height * channel_count`, checked against overflow when the header is read.
    pub sample_count: usize,
    /// `sample_count * bytes_per_sample`: the size the attachment must have.
    pub data_byte_count: usize,
    /// Offset and byte count of the pixel data within the file, as the file states them (they may be negative).
    pub position: i64,
    pub size: i64,
    /// `<FITSKeyword>` name to value, as written in the file.
    pub keywords: Header,
    /// `<Property>` id to value.
    pub properties: BTreeMap<String, String>,
}

/// A header never needs a document type declaration; refusing it keeps entity tricks (billion laughs, external entities)
/// out.
pub(crate) fn is_safe_xml(data: &[u8]) -> bool {
    !contains(data, b"<!DOCTYPE") && !contains(data, b"<!ENTITY")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// One card of a FITS header or one keyword of an XISF header, as the file has it. `value` keeps its quotes for a string
/// (`'M31'`), so the kind of value stays visible; COMMENT and HISTORY cards carry their text in `value` and have no comment.
/// An XISF property stands with its id as the keyword and its type as the comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderCard {
    pub keyword: String,
    pub value: String,
    pub comment: String,
}

/// What the XML of the first `<Image>` holds.
struct Collected {
    image_attributes: Option<BTreeMap<String, String>>,
    /// Every keyword and property of the first image in document order, for `FileHeader`.
    cards: Vec<HeaderCard>,
    /// The digest the reader uses: the last card of a name wins.
    keywords: Header,
    properties: BTreeMap<String, String>,
}

fn corrupt(detail: DualText) -> ImageFileError {
    ImageFileError::corrupt(detail)
}

fn not_parsed() -> ImageFileError {
    corrupt(tr_dual("XISF header could not be parsed", &[]))
}

fn bad_geometry() -> ImageFileError {
    corrupt(tr_dual("XISF image geometry is invalid", &[]))
}

/// The text of a `<Property>` that is being read.
struct OpenProperty {
    id: String,
    kind: String,
    text: String,
}

/// The attributes, keywords and properties of the first `<Image>`. The document must be well-formed: mismatched or
/// unclosed tags, a second root element, an undefined entity or a broken attribute are refused.
fn collect(xml: &[u8]) -> Result<Collected, ImageFileError> {
    // A header that is not UTF-8 is not XML as the file declares it.
    let text = std::str::from_utf8(xml).map_err(|_| not_parsed())?;
    let mut reader = Reader::from_str(text);
    let mut collected = Collected {
        image_attributes: None,
        cards: Vec::new(),
        keywords: Header::new(),
        properties: BTreeMap::new(),
    };
    let mut depth = 0_usize;
    let mut root_seen = false;
    let mut root_closed = false;
    let mut in_first_image = false;
    let mut property: Option<OpenProperty> = None;
    loop {
        let event = reader.read_event().map_err(|_| not_parsed())?;
        let (start, is_empty) = match event {
            Event::Eof => break,
            Event::Start(start) => (start, false),
            Event::Empty(start) => (start, true),
            Event::End(end) => {
                if depth == 0 {
                    return Err(not_parsed());
                }
                depth -= 1;
                root_closed |= depth == 0;
                match end.name().as_ref() {
                    "Property" => {
                        if let Some(open) = property.take() {
                            let text = open.text.trim().to_string();
                            collected.cards.push(HeaderCard {
                                keyword: open.id.clone(),
                                value: text.clone(),
                                comment: open.kind,
                            });
                            collected.properties.insert(open.id, text);
                        }
                    }
                    "Image" => in_first_image = false,
                    _ => {}
                }
                continue;
            }
            Event::Text(text) => {
                if let Some(open) = property.as_mut() {
                    open.text.push_str(&text.xml10_content());
                }
                continue;
            }
            Event::CData(data) => {
                if let Some(open) = property.as_mut() {
                    open.text.push_str(&data.xml10_content());
                }
                continue;
            }
            Event::GeneralRef(reference) => {
                // `&amp;` and its siblings, or a character reference; any other entity is undefined without a DTD.
                let resolved = match reference.resolve_char_ref().map_err(|_| not_parsed())? {
                    Some(character) => character.to_string(),
                    None => resolve_predefined_entity(&reference)
                        .ok_or_else(not_parsed)?
                        .to_string(),
                };
                if let Some(open) = property.as_mut() {
                    open.text.push_str(&resolved);
                }
                continue;
            }
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) | Event::DocType(_) => continue,
        };
        if depth == 0 {
            // A second root element is not a document.
            if root_closed {
                return Err(not_parsed());
            }
            root_seen = true;
        }
        let attributes = attributes_of(&start)?;
        match start.name().as_ref() {
            "Image" if collected.image_attributes.is_none() => {
                collected.image_attributes = Some(attributes);
                in_first_image = true;
            }
            "FITSKeyword" if in_first_image => {
                if let Some(name) = attributes.get("name") {
                    keyword_card(&mut collected, name, &attributes);
                }
            }
            "Property" if in_first_image => {
                if let Some(id) = attributes.get("id") {
                    let kind = attributes.get("type").cloned().unwrap_or_default();
                    // The value is an attribute, or the text of the element (strings); `<Property .../>` has none.
                    if let Some(value) = attributes.get("value") {
                        property_card(&mut collected, id, value, kind);
                    } else if is_empty {
                        property_card(&mut collected, id, "", kind);
                    } else {
                        property = Some(OpenProperty {
                            id: id.clone(),
                            kind,
                            text: String::new(),
                        });
                    }
                }
            }
            _ => {}
        }
        if is_empty {
            // An empty element opens and closes at once; a self-closing `<Image/>` ends the first image.
            if start.name().as_ref() == "Image" {
                in_first_image = false;
            }
            root_closed |= depth == 0;
        } else {
            depth += 1;
        }
    }
    if depth != 0 || !root_seen {
        return Err(not_parsed());
    }
    Ok(collected)
}

fn keyword_card(collected: &mut Collected, name: &str, attributes: &BTreeMap<String, String>) {
    // COMMENT and HISTORY carry no value; FITS leaves them out as well. `FileHeader` lists them with their text, which
    // XISF keeps in the comment attribute.
    if name == "COMMENT" || name == "HISTORY" {
        collected.cards.push(HeaderCard {
            keyword: name.to_string(),
            value: attributes
                .get("comment")
                .or_else(|| attributes.get("value"))
                .cloned()
                .unwrap_or_default(),
            comment: String::new(),
        });
        return;
    }
    collected.cards.push(HeaderCard {
        keyword: name.to_string(),
        value: attributes.get("value").cloned().unwrap_or_default(),
        comment: attributes.get("comment").cloned().unwrap_or_default(),
    });
    if let Some(value) = attributes.get("value") {
        collected.keywords.insert(name.to_string(), value.clone());
    }
}

fn property_card(collected: &mut Collected, id: &str, value: &str, kind: String) {
    collected
        .properties
        .insert(id.to_string(), value.to_string());
    collected.cards.push(HeaderCard {
        keyword: id.to_string(),
        value: value.to_string(),
        comment: kind,
    });
}

fn attributes_of(start: &BytesStart<'_>) -> Result<BTreeMap<String, String>, ImageFileError> {
    let mut attributes = BTreeMap::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|_| not_parsed())?;
        let name = attribute.key.as_ref().to_string();
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|_| not_parsed())?;
        attributes.insert(name, value.into_owned());
    }
    Ok(attributes)
}

/// The XML of a file: the bytes between the preamble and the end of the header, checked for the signature and for the
/// length the preamble claims.
fn xml_of(bytes: &[u8]) -> Result<&[u8], ImageFileError> {
    if bytes.len() < PREAMBLE_SIZE || &bytes[..SIGNATURE.len()] != SIGNATURE {
        return Err(corrupt(tr_dual("Not an XISF file", &[])));
    }
    let length = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if PREAMBLE_SIZE + length > bytes.len() {
        return Err(corrupt(tr_dual("XISF header is truncated", &[])));
    }
    Ok(&bytes[PREAMBLE_SIZE..PREAMBLE_SIZE + length])
}

/// The keywords and properties of the first image in document order, for the header sheet (`xml` is the header without
/// the preamble).
pub(crate) fn cards_of_first_image(xml: &[u8]) -> Result<Vec<HeaderCard>, ImageFileError> {
    if !is_safe_xml(xml) {
        return Err(not_parsed());
    }
    Ok(collect(xml)?.cards)
}

pub(super) fn parse(bytes: &[u8]) -> Result<ImageHeader, ImageFileError> {
    let xml = xml_of(bytes)?;
    if !is_safe_xml(xml) || xml.is_empty() {
        return Err(not_parsed());
    }
    let collected = collect(xml)?;
    let attributes = collected
        .image_attributes
        .ok_or_else(|| corrupt(tr_dual("XISF file has no image", &[])))?;
    image(&attributes, collected.keywords, collected.properties)
}

fn image(
    attributes: &BTreeMap<String, String>,
    keywords: Header,
    properties: BTreeMap<String, String>,
) -> Result<ImageHeader, ImageFileError> {
    let attribute = |name: &str| attributes.get(name).map(String::as_str);
    if attribute("compression").is_some() {
        return Err(ImageFileError::unsupported_feature(
            tr_dual("Compressed XISF images are not supported", &[]),
            tr_dual(
                "Save the image uncompressed in the program that wrote it, or export it as FITS.",
                &[],
            ),
        ));
    }
    // The components that are numbers, as in Swift's `compactMap`: a piece that is no number is dropped, not refused.
    let geometry: Vec<i64> = attribute("geometry")
        .unwrap_or("")
        .split(':')
        .filter(|piece| !piece.is_empty())
        .filter_map(|piece| piece.parse::<i64>().ok())
        .collect();
    if geometry.len() != 3 || geometry.iter().any(|&value| value <= 0) {
        return Err(bad_geometry());
    }
    let sample_name = attribute("sampleFormat").unwrap_or("");
    let Some(sample_format) = SampleFormat::from_name(sample_name) else {
        return Err(ImageFileError::unsupported_feature(
            tr_dual("XISF with sample format %@", &[&sample_name]),
            tr_dual(
                "Save the image with 8-bit, 16-bit or 32-bit float samples in the program that wrote it, or export it as FITS.",
                &[],
            ),
        ));
    };
    // Samples are read little-endian; a single byte has no byte order, so only wider formats matter.
    if attribute("byteOrder") == Some("big") && sample_format.bytes_per_sample() > 1 {
        return Err(ImageFileError::unsupported_feature(
            tr_dual("XISF with big-endian samples is not supported", &[]),
            tr_dual(
                "Save the image with little-endian samples in the program that wrote it, or export it as FITS.",
                &[],
            ),
        ));
    }
    let color_space = attribute("colorSpace").unwrap_or("Gray");
    let matches_channels =
        (color_space == "Gray" && geometry[2] == 1) || (color_space == "RGB" && geometry[2] == 3);
    if !matches_channels {
        return Err(ImageFileError::unsupported_feature(
            tr_dual(
                "XISF with color space %@ and %lld channels",
                &[&color_space, &geometry[2]],
            ),
            tr_dual(
                "Save the image as one gray channel or as RGB with three channels in the program that wrote it, or export it as FITS.",
                &[],
            ),
        ));
    }
    if attribute("pixelStorage").unwrap_or("Planar") != "Planar" {
        return Err(ImageFileError::unsupported_feature(
            tr_dual("XISF pixel storage must be planar", &[]),
            tr_dual(
                "Save the image with planar pixel storage in the program that wrote it, or export it as FITS.",
                &[],
            ),
        ));
    }
    // A hostile header can claim a geometry whose sample count or byte count does not fit.
    let sample_count = (geometry[0] as u64)
        .checked_mul(geometry[1] as u64)
        .and_then(|pixels| pixels.checked_mul(geometry[2] as u64))
        .and_then(|count| usize::try_from(count).ok());
    let data_byte_count =
        sample_count.and_then(|count| count.checked_mul(sample_format.bytes_per_sample()));
    let (Some(sample_count), Some(data_byte_count)) = (sample_count, data_byte_count) else {
        return Err(bad_geometry());
    };
    let (Ok(width), Ok(height), Ok(channel_count)) = (
        usize::try_from(geometry[0]),
        usize::try_from(geometry[1]),
        usize::try_from(geometry[2]),
    ) else {
        return Err(bad_geometry());
    };
    let location: Vec<&str> = attribute("location").unwrap_or("").split(':').collect();
    let attachment = if location.len() == 3 && location[0] == "attachment" {
        location[1]
            .parse::<i64>()
            .ok()
            .zip(location[2].parse::<i64>().ok())
    } else {
        None
    };
    let Some((position, size)) = attachment else {
        return Err(ImageFileError::unsupported_feature(
            tr_dual("XISF image data is not an attachment of the file", &[]),
            tr_dual(
                "Save the image as one XISF file with the pixels attached in the program that wrote it, or export it as FITS.",
                &[],
            ),
        ));
    };
    Ok(ImageHeader {
        width,
        height,
        channel_count,
        sample_format,
        sample_count,
        data_byte_count,
        position,
        size,
        keywords,
        properties,
    })
}

/// Fills the capture fields that no FITS keyword provided from the standard XISF properties
/// (`Instrument:ExposureTime`, `Instrument:Camera:Gain`, `Instrument:Sensor:Temperature`, `Instrument:Filter:Name`,
/// `Observation:Time:Start`). A keyword always wins. `Instrument:Camera:Gain` is the conversion gain in e-/ADU, not the
/// camera's gain setting, so it fills `electron_gain` (like `EGAIN`) and never `gain`.
pub(super) fn apply_properties(
    properties: &BTreeMap<String, String>,
    metadata: &mut ImageMetadata,
) {
    let number = |id: &str| properties.get(id).and_then(|text| finite_number(text));
    if metadata.exposure_time.is_none() {
        metadata.exposure_time = number("Instrument:ExposureTime").and_then(exposure);
    }
    if metadata.electron_gain.is_none() {
        metadata.electron_gain = number("Instrument:Camera:Gain");
    }
    if metadata.sensor_temperature.is_none() {
        metadata.sensor_temperature = number("Instrument:Sensor:Temperature");
    }
    if metadata.filter.is_none() {
        metadata.filter = properties.get("Instrument:Filter:Name").cloned();
    }
    if metadata.date_obs.is_none() {
        metadata.date_obs = properties.get("Observation:Time:Start").cloned();
    }
    // Pointing hints. Observation:Center is where the telescope pointed, in degrees; it is not the image's solution
    // (PixInsight's astrometric solution properties are not read), so it only fills `pointing`, never `wcs`.
    if metadata.pointing.is_none()
        && let Some(ra) = number("Observation:Center:RA")
        && let Some(dec) = number("Observation:Center:Dec")
        && (0.0..=360.0).contains(&ra)
        && (-90.0..=90.0).contains(&dec)
    {
        metadata.pointing = Some(SkyCoordinate::new(ra, dec));
    }
    // The focal length is in meters in XISF, the pixel size in micrometers.
    if metadata.focal_length.is_none() {
        metadata.focal_length =
            number("Instrument:Telescope:FocalLength").and_then(|meters| positive(meters * 1000.0));
    }
    if metadata.pixel_size.is_none() {
        metadata.pixel_size = number("Instrument:Sensor:XPixelSize").and_then(positive);
    }
}
