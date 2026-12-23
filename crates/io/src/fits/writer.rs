//! Swift: `FITSWriter`. Writes an image as the primary HDU of a FITS file with 32-bit float data (BITPIX -32): NAXIS 2
//! for mono, NAXIS 3 with three planes for RGB. Values are written as they are, unclamped. Rows are flipped back to
//! FITS's bottom-up order and the metadata goes into the header, so `FitsReader` returns the same buffer.

use std::io::Write;
use std::path::Path;

use stack_core::{ImageBuffer, ImageMetadata};

use super::header::{card, cards_for};
use super::{BLOCK_SIZE, CARD_SIZE, FILE_EXTENSIONS};
use crate::error::ImageFileError;
use crate::format::{ImageWriter, write_atomically_with};

/// How many bytes of pixel data `write` collects before it hands them to the file.
const BAND_BYTES: usize = 4 << 20;

#[derive(Debug, Clone, Copy, Default)]
pub struct FitsWriter;

impl FitsWriter {
    /// The bytes of the file.
    pub fn encode(&self, image: &ImageBuffer) -> Vec<u8> {
        let mut bytes = header(
            image.width(),
            image.height(),
            image.channel_count(),
            &image.metadata,
        );
        bytes.reserve(image.pixels().len() * 4 + BLOCK_SIZE);
        for channel in 0..image.channel_count() {
            let plane = &image.pixels()[image.channel_range(channel)];
            for row in plane.chunks_exact(image.width()).rev() {
                for value in row {
                    bytes.extend_from_slice(&value.to_bits().to_be_bytes());
                }
            }
        }
        let padding = padding_for(bytes.len());
        bytes.resize(bytes.len() + padding, 0);
        bytes
    }

    /// The size of the file `write` produces for an image of this geometry and metadata, without any pixel data at hand.
    pub fn encoded_size(
        width: usize,
        height: usize,
        channel_count: usize,
        metadata: &ImageMetadata,
    ) -> usize {
        let header = header(width, height, channel_count, metadata).len();
        let data = width * height * channel_count * 4;
        header + data + padding_for(data)
    }
}

impl ImageWriter for FitsWriter {
    fn file_extensions(&self) -> &'static [&'static str] {
        FILE_EXTENSIONS
    }

    /// Writes to a file next to the target and renames it, so a failed write never leaves a half-written file under
    /// the target's name.
    ///
    /// The bytes go out a band of rows at a time, the same bytes as [`FitsWriter::encode`]: the whole file would be a
    /// second copy of the image in memory.
    fn write(&self, image: &ImageBuffer, path: &Path) -> Result<(), ImageFileError> {
        write_atomically_with(path, |file| {
            let header = header(
                image.width(),
                image.height(),
                image.channel_count(),
                &image.metadata,
            );
            file.write_all(&header)?;
            let mut written = header.len();
            let mut band: Vec<u8> = Vec::with_capacity(BAND_BYTES + image.width() * 4);
            for channel in 0..image.channel_count() {
                let plane = &image.pixels()[image.channel_range(channel)];
                for row in plane.chunks_exact(image.width()).rev() {
                    for value in row {
                        band.extend_from_slice(&value.to_bits().to_be_bytes());
                    }
                    if band.len() >= BAND_BYTES {
                        file.write_all(&band)?;
                        written += band.len();
                        band.clear();
                    }
                }
            }
            written += band.len();
            band.resize(band.len() + padding_for(written), 0);
            file.write_all(&band)
        })
    }
}

/// The header cards, padded to whole blocks; they depend on the geometry and the metadata only.
fn header(width: usize, height: usize, channel_count: usize, metadata: &ImageMetadata) -> Vec<u8> {
    let mut cards = vec![
        card("SIMPLE", "T"),
        card("BITPIX", "-32"),
        card("NAXIS", if channel_count == 1 { "2" } else { "3" }),
        card("NAXIS1", &width.to_string()),
        card("NAXIS2", &height.to_string()),
    ];
    if channel_count != 1 {
        cards.push(card("NAXIS3", &channel_count.to_string()));
    }
    cards.push(card("ROWORDER", "'BOTTOM-UP'"));
    cards.extend(cards_for(metadata, height));
    cards.push("END".to_string());

    let mut bytes = Vec::with_capacity(cards.len() * CARD_SIZE + BLOCK_SIZE);
    for text in &cards {
        // Padded or cut to exactly one card; the text is ASCII.
        let mut line = text.clone().into_bytes();
        line.resize(CARD_SIZE, b' ');
        bytes.extend(line);
    }
    let padding = padding_for(bytes.len());
    bytes.resize(bytes.len() + padding, b' ');
    bytes
}

fn padding_for(count: usize) -> usize {
    (BLOCK_SIZE - count % BLOCK_SIZE) % BLOCK_SIZE
}
