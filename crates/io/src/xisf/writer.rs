//! Swift: `XISFWriter`. Writes an image as a monolithic XISF file with planar Float32 samples (little-endian, unclamped)
//! and the metadata as `<FITSKeyword>` elements, so `XisfReader` returns the same buffer. Pixel data starts at a 4096-byte
//! boundary after the header, as PixInsight does.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use stack_core::{ImageBuffer, ImageMetadata};

use super::{FILE_EXTENSIONS, PREAMBLE_SIZE, SIGNATURE};
use crate::error::ImageFileError;
use crate::fits::header::{cards_with, raw_value_in_field};
use crate::format::{ImageWriter, write_atomically};

const ALIGNMENT: usize = 4096;

/// Writes XISF files.
#[derive(Debug, Clone, Copy, Default)]
pub struct XisfWriter;

impl XisfWriter {
    /// The bytes of the file.
    pub fn encode(&self, image: &ImageBuffer) -> Vec<u8> {
        let (header, position) = layout(
            image.width(),
            image.height(),
            image.channel_count(),
            &image.metadata,
        );
        let mut bytes = Vec::with_capacity(position + image.pixels().len() * 4);
        bytes.extend_from_slice(SIGNATURE);
        bytes.extend_from_slice(&(header.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&header);
        bytes.resize(position, 0);
        for value in image.pixels() {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        bytes
    }

    /// The size of the file `write` produces for an image of this geometry and metadata, without any pixel data at hand.
    pub fn encoded_size(
        width: usize,
        height: usize,
        channel_count: usize,
        metadata: &ImageMetadata,
    ) -> usize {
        layout(width, height, channel_count, metadata).1 + width * height * channel_count * 4
    }
}

impl ImageWriter for XisfWriter {
    fn file_extensions(&self) -> &'static [&'static str] {
        FILE_EXTENSIONS
    }

    fn write(&self, image: &ImageBuffer, path: &Path) -> Result<(), ImageFileError> {
        write_atomically(path, &self.encode(image))
    }
}

/// The XML header and where the pixel data starts. The header names that position, whose digits change the header's
/// length: try boundaries upwards.
fn layout(
    width: usize,
    height: usize,
    channel_count: usize,
    metadata: &ImageMetadata,
) -> (Vec<u8>, usize) {
    let data_size = width * height * channel_count * 4;
    let mut position = ALIGNMENT;
    let mut bytes = header(width, height, channel_count, metadata, position, data_size);
    while PREAMBLE_SIZE + bytes.len() > position {
        position += ALIGNMENT;
        bytes = header(width, height, channel_count, metadata, position, data_size);
    }
    (bytes, position)
}

fn header(
    width: usize,
    height: usize,
    channel_count: usize,
    metadata: &ImageMetadata,
    position: usize,
    size: usize,
) -> Vec<u8> {
    let color_space = if channel_count == 1 { "Gray" } else { "RGB" };
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <xisf version=\"1.0\" xmlns=\"http://www.pixinsight.com/xisf\">\n\
         <Image geometry=\"{width}:{height}:{channel_count}\" sampleFormat=\"Float32\" bounds=\"0:1\" \
         colorSpace=\"{color_space}\" pixelStorage=\"Planar\" location=\"attachment:{position}:{size}\">\n"
    );
    // Height 1 keeps the Bayer pattern relative to the top-left pixel, which is how XISF stores rows.
    for card in cards_with(metadata, 1, height) {
        let keyword: String = card.chars().take(8).collect();
        let value = raw_value_in_field(card.get(10..).unwrap_or(""));
        xml.push_str(&format!(
            "<FITSKeyword name=\"{}\" value=\"{}\" comment=\"\"/>\n",
            escaped(keyword.trim_matches(' ')),
            escaped(&value)
        ));
    }
    xml.push_str(&format!(
        "</Image>\n\
         <Metadata><Property id=\"XISF:CreationTime\" type=\"TimePoint\" value=\"{}\"/>\
         <Property id=\"XISF:CreatorApplication\" type=\"String\" value=\"Siderea Stack\"/></Metadata>\n\
         </xisf>",
        creation_time()
    ));
    xml.into_bytes()
}

/// Now in UTC to the second, "2026-04-20T22:15:03Z": always the same length, so the header's size does not depend on the
/// moment and `encoded_size` stays exact.
fn creation_time() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
