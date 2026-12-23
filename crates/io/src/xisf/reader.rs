//! Swift: `XISFReader`. Reads a monolithic XISF file: the first `<Image>` with planar `UInt8`, `UInt16` or `Float32`
//! samples, mono or RGB, stored uncompressed as an attachment of the file. Integers are normalized by the unsigned range
//! of their type (16 bit: divided by 65535), floats are passed through, like the FITS reader. XISF stores the top row
//! first, so rows are not flipped.
//!
//! The header's `<FITSKeyword>` elements become `ImageMetadata` like FITS cards do. A few XISF properties fill the fields
//! no keyword provided. Nothing the header says is trusted: the geometry is checked against the size of the file before
//! pixel memory is reserved.

use crate::l10n::tr_dual;
use std::path::Path;

use stack_core::ImageBuffer;

use super::FILE_EXTENSIONS;
use super::header::{apply_properties, parse};
use crate::error::ImageFileError;
use crate::fits::header::metadata_from_header;
use crate::format::ImageReader;

/// Reads XISF files.
#[derive(Debug, Clone, Copy, Default)]
pub struct XisfReader;

impl XisfReader {
    /// An image from the bytes of a whole file.
    pub fn decode(&self, bytes: &[u8]) -> Result<ImageBuffer, ImageFileError> {
        let header = parse(bytes)?;
        // More data than the geometry asks for is a mismatch, not a cut-off file.
        if header.size > header.data_byte_count as i64 {
            return Err(ImageFileError::corrupt(tr_dual(
                "Data section does not match the image geometry",
                &[],
            )));
        }
        // `position + size` comes straight from the file, so it is added with overflow checking.
        let end = header.position.checked_add(header.size);
        let in_file = header.size == header.data_byte_count as i64
            && header.position >= 0
            && end.is_some_and(|end| end <= bytes.len() as i64);
        if !in_file {
            return Err(ImageFileError::corrupt(tr_dual(
                "Data section is truncated",
                &[],
            )));
        }
        let start = header.position as usize;
        let data = &bytes[start..start + header.data_byte_count];
        let width_of_sample = header.sample_format.bytes_per_sample();
        let pixels: Vec<f32> = data
            .chunks_exact(width_of_sample)
            .map(|sample| header.sample_format.sample(sample))
            .collect();
        debug_assert_eq!(pixels.len(), header.sample_count);
        // The keywords follow the FITS convention for world coordinates (rows counted from the bottom), though the rows
        // are top-down.
        let mut metadata = metadata_from_header(&header.keywords, 0, header.height, true);
        apply_properties(&header.properties, &mut metadata);
        Ok(
            ImageBuffer::new(header.width, header.height, header.channel_count, pixels)?
                .with_metadata(metadata),
        )
    }
}

impl ImageReader for XisfReader {
    fn file_extensions(&self) -> &'static [&'static str] {
        FILE_EXTENSIONS
    }

    fn read(&self, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        let bytes = std::fs::read(path).map_err(|error| ImageFileError::reading(path, &error))?;
        self.decode(&bytes)
    }
}
