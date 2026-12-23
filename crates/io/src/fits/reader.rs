//! Swift: `FITSReader`. Reads the primary HDU of a FITS file: BITPIX 8/16/32/-32/-64, NAXIS 2, or NAXIS 3 with 1 or 3
//! planes.
//!
//! Integer data is scaled with BSCALE/BZERO and normalized by the unsigned range of its type (16 bit: divided by
//! 65535), so frames from the same camera stay comparable for stacking. Float data is passed through unchanged. FITS
//! stores the bottom row first, so rows are flipped into `ImageBuffer`'s top-down order, unless `ROWORDER = 'TOP-DOWN'`
//! says the capture program already wrote them top row first, as several capture programs do.
//!
//! Nothing the header says is trusted: the sizes it claims are checked against the length of the file before any pixel
//! memory is reserved, and a file that does not fit gives an error, never a panic.

use crate::l10n::tr_dual;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

use stack_core::{ImageBuffer, ImageMetadata};

use super::header::{
    Header, metadata_from_header, raw_value_in_field, string_from_raw, trim_blanks,
};
use super::{BLOCK_SIZE, CARD_SIZE, FILE_EXTENSIONS};
use crate::error::ImageFileError;
use crate::format::ImageReader;

/// A header without an END card stops here (1000 blocks, 36000 cards), not at the end of a hostile file.
const MAXIMUM_HEADER_BYTES: usize = 1000 * BLOCK_SIZE;

fn truncated() -> ImageFileError {
    ImageFileError::corrupt(tr_dual("Data section is truncated", &[]))
}

/// How many bytes of a file `read` takes at a time.
const BAND_BYTES: usize = 4 << 20;

/// Reads the primary HDU of a FITS file.
#[derive(Debug, Clone, Copy, Default)]
pub struct FitsReader;

/// What the header of a FITS file says about its image, see [`FitsReader::read_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct FitsImageInfo {
    pub width: usize,
    pub height: usize,
    pub channel_count: usize,
    pub metadata: ImageMetadata,
}

impl FitsReader {
    /// An image from the bytes of a whole file.
    pub fn decode(&self, bytes: &[u8]) -> Result<ImageBuffer, ImageFileError> {
        let mut rest = bytes;
        let header_bytes = read_header_bytes(&mut rest, |error| {
            ImageFileError::corrupt(error.to_string())
        })?;
        let layout = Layout::parse(&header_bytes)?;
        let data = &bytes[layout.data_offset..];
        if data.len() < layout.data_byte_count {
            return Err(truncated());
        }
        let mut pixels = vec![0.0_f32; layout.sample_count];
        for plane in 0..layout.planes {
            let start = plane * layout.plane_byte_count;
            layout.convert_plane(
                &data[start..start + layout.plane_byte_count],
                0..layout.height,
                plane,
                &mut pixels,
            );
        }
        layout.into_image(pixels)
    }

    /// Size and metadata of a file, read from the header alone: no pixel data is touched.
    pub fn read_info(&self, path: &Path) -> Result<FitsImageInfo, ImageFileError> {
        let mut file = open(path)?;
        let header_bytes = read_header_bytes(&mut file, |e| ImageFileError::reading(path, &e))?;
        let layout = Layout::parse(&header_bytes)?;
        Ok(FitsImageInfo {
            width: layout.width,
            height: layout.height,
            channel_count: layout.planes,
            metadata: layout.metadata,
        })
    }

    /// Fails with `CorruptFile` if the file is shorter than its header says: a cheap check (header and file size only)
    /// that lets block-wise readers drop a cut-off frame up front instead of failing in `read_rows`.
    pub fn validate_data_section(&self, path: &Path) -> Result<(), ImageFileError> {
        let mut file = open(path)?;
        let file_length = file_length(&file, path)?;
        let header_bytes = read_header_bytes(&mut file, |e| ImageFileError::reading(path, &e))?;
        let layout = Layout::parse(&header_bytes)?;
        if !layout.fits_in(file_length) {
            return Err(truncated());
        }
        Ok(())
    }

    /// Reads only buffer rows `rows` (top-down, as in `ImageBuffer`) of every plane, normalized exactly like `read`.
    /// The result is `rows.len()` high and carries the file's metadata. Block-wise stacking uses this to hold a slice
    /// of every frame instead of whole frames.
    pub fn read_rows(
        &self,
        rows: Range<usize>,
        path: &Path,
    ) -> Result<ImageBuffer, ImageFileError> {
        let mut file = open(path)?;
        let file_length = file_length(&file, path)?;
        let header_bytes = read_header_bytes(&mut file, |e| ImageFileError::reading(path, &e))?;
        let layout = Layout::parse(&header_bytes)?;
        if rows.is_empty() || rows.end > layout.height {
            return Err(ImageFileError::corrupt(tr_dual(
                "Requested rows are outside the image",
                &[],
            )));
        }
        // Bottom-up files keep the buffer's top rows at the end of each plane, but a range of rows stays contiguous.
        let file_rows = layout.file_rows(&rows);
        let row_bytes = layout.width * layout.bytes_per_value;
        // The header decides the allocation below: the bytes of the requested rows must lie in the file (rows of a
        // truncated file that are still complete can be read).
        let last_byte =
            layout.data_offset + ((layout.planes - 1) * layout.height + file_rows.end) * row_bytes;
        if file_length < last_byte as u64 {
            return Err(truncated());
        }
        let mut pixels = vec![0.0_f32; layout.width * rows.len() * layout.planes];
        let mut chunk = vec![0_u8; file_rows.len() * row_bytes];
        for plane in 0..layout.planes {
            let offset = layout.data_offset + (plane * layout.height + file_rows.start) * row_bytes;
            file.seek(SeekFrom::Start(offset as u64))
                .map_err(|e| ImageFileError::reading(path, &e))?;
            read_exactly(&mut file, &mut chunk, path)?;
            layout.convert_plane(&chunk, rows.clone(), plane, &mut pixels);
        }
        let width = layout.width;
        let planes = layout.planes;
        let metadata = layout.metadata;
        Ok(ImageBuffer::new(width, rows.len(), planes, pixels)?.with_metadata(metadata))
    }
}

impl ImageReader for FitsReader {
    fn file_extensions(&self) -> &'static [&'static str] {
        FILE_EXTENSIONS
    }

    fn read(&self, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        let mut file = open(path)?;
        let file_length = file_length(&file, path)?;
        let header_bytes = read_header_bytes(&mut file, |e| ImageFileError::reading(path, &e))?;
        let layout = Layout::parse(&header_bytes)?;
        // The pixel memory is reserved only after the file is known to hold all the data the header claims.
        if !layout.fits_in(file_length) {
            return Err(truncated());
        }
        let mut pixels = vec![0.0_f32; layout.sample_count];
        // A band of rows at a time: the file bytes of a whole plane would be a second copy of the frame in memory.
        let row_bytes = layout.width * layout.bytes_per_value;
        let band_rows = (BAND_BYTES / row_bytes.max(1)).clamp(1, layout.height.max(1));
        let mut band_bytes = vec![0_u8; band_rows * row_bytes];
        for plane in 0..layout.planes {
            for first in (0..layout.height).step_by(band_rows) {
                let rows = first..(first + band_rows).min(layout.height);
                let file_rows = layout.file_rows(&rows);
                let offset =
                    layout.data_offset + (plane * layout.height + file_rows.start) * row_bytes;
                file.seek(SeekFrom::Start(offset as u64))
                    .map_err(|e| ImageFileError::reading(path, &e))?;
                let bytes = &mut band_bytes[..file_rows.len() * row_bytes];
                read_exactly(&mut file, bytes, path)?;
                let start = plane * layout.width * layout.height + rows.start * layout.width;
                layout.convert_plane(bytes, rows, 0, &mut pixels[start..]);
            }
        }
        layout.into_image(pixels)
    }
}

fn open(path: &Path) -> Result<File, ImageFileError> {
    File::open(path).map_err(|e| ImageFileError::reading(path, &e))
}

fn file_length(file: &File, path: &Path) -> Result<u64, ImageFileError> {
    file.metadata()
        .map(|metadata| metadata.len())
        .map_err(|e| ImageFileError::reading(path, &e))
}

/// Fills `buffer` from the file; a file that ends first is truncated, not unreadable.
fn read_exactly(file: &mut File, buffer: &mut [u8], path: &Path) -> Result<(), ImageFileError> {
    file.read_exact(buffer).map_err(|error| {
        if error.kind() == std::io::ErrorKind::UnexpectedEof {
            truncated()
        } else {
            ImageFileError::reading(path, &error)
        }
    })
}

/// One block of a file, or `None` when fewer than 2880 bytes are left.
fn read_block(reader: &mut impl Read) -> std::io::Result<Option<Vec<u8>>> {
    let mut block = vec![0_u8; BLOCK_SIZE];
    let mut filled = 0;
    while filled < BLOCK_SIZE {
        let count = reader.read(&mut block[filled..])?;
        if count == 0 {
            return Ok(None);
        }
        filled += count;
    }
    Ok(Some(block))
}

/// Reads header blocks until the one that holds the END card; the data section starts right after them.
pub(crate) fn read_header_bytes(
    reader: &mut impl Read,
    on_error: impl Fn(std::io::Error) -> ImageFileError,
) -> Result<Vec<u8>, ImageFileError> {
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(block) = read_block(reader).map_err(&on_error)? {
        if bytes.len() >= MAXIMUM_HEADER_BYTES {
            return Err(ImageFileError::corrupt(tr_dual(
                "FITS header is too long",
                &[],
            )));
        }
        let has_end = block
            .as_chunks::<CARD_SIZE>()
            .0
            .iter()
            .any(|card| card.starts_with(b"END") && card[3] == b' ');
        bytes.extend_from_slice(&block);
        if has_end {
            return Ok(bytes);
        }
    }
    Err(ImageFileError::corrupt(tr_dual(
        "FITS header has no END card",
        &[],
    )))
}

/// The keywords of a header with their raw values (comments stripped, strings still quoted).
fn parse_header(header_bytes: &[u8]) -> Result<Header, ImageFileError> {
    let mut header = Header::new();
    for card in header_bytes.as_chunks::<CARD_SIZE>().0 {
        let keyword = trim_blanks(&String::from_utf8_lossy(&card[..8])).to_string();
        if keyword == "END" {
            return Ok(header);
        }
        if &card[8..10] != b"= " {
            continue;
        }
        header.insert(
            keyword,
            raw_value_in_field(&String::from_utf8_lossy(&card[10..])),
        );
    }
    Err(ImageFileError::corrupt(tr_dual(
        "FITS header has no END card",
        &[],
    )))
}

/// Everything the header says about the data layout, parsed once and shared by whole-file and row-range reads.
struct Layout {
    width: usize,
    height: usize,
    planes: usize,
    bytes_per_value: usize,
    /// Values of the whole data section (all planes).
    sample_count: usize,
    /// Bytes of one plane.
    plane_byte_count: usize,
    /// Bytes of the whole data section (all planes).
    data_byte_count: usize,
    data_offset: usize,
    bitpix: i64,
    bscale: f64,
    bzero: f64,
    normalization: f64,
    is_top_down: bool,
    metadata: ImageMetadata,
}

impl Layout {
    fn parse(header_bytes: &[u8]) -> Result<Layout, ImageFileError> {
        let header = parse_header(header_bytes)?;
        let data_offset = header_bytes.len();
        let integer = |keyword: &str| header.get(keyword).and_then(|raw| raw.parse::<i64>().ok());
        let (Some(bitpix), Some(naxis), Some(width), Some(height)) = (
            integer("BITPIX"),
            integer("NAXIS"),
            integer("NAXIS1"),
            integer("NAXIS2"),
        ) else {
            return Err(ImageFileError::corrupt(tr_dual(
                "Missing BITPIX or NAXIS keywords",
                &[],
            )));
        };
        let planes = if naxis == 3 {
            integer("NAXIS3").unwrap_or(0)
        } else {
            1
        };
        if !(naxis == 2 || naxis == 3) || !(planes == 1 || planes == 3) || width <= 0 || height <= 0
        {
            return Err(ImageFileError::unsupported(tr_dual(
                "FITS with NAXIS=%lld and %lld planes",
                &[&naxis, &planes],
            )));
        }
        let normalization = match bitpix {
            8 => f64::from(u8::MAX),
            16 => f64::from(u16::MAX),
            32 => f64::from(u32::MAX),
            -32 | -64 => 1.0,
            _ => {
                return Err(ImageFileError::unsupported(tr_dual(
                    "FITS with BITPIX=%lld",
                    &[&bitpix],
                )));
            }
        };
        // NAXIS values come from the file: a hostile header must not overflow the multiplications below.
        let bytes_per_value = (bitpix.unsigned_abs() / 8) as usize;
        let geometry_error =
            || ImageFileError::corrupt(tr_dual("FITS image geometry is invalid", &[]));
        let (width, height, planes) = (width as usize, height as usize, planes as usize);
        let plane_pixels = width.checked_mul(height).ok_or_else(geometry_error)?;
        let sample_count = plane_pixels
            .checked_mul(planes)
            .ok_or_else(geometry_error)?;
        let data_byte_count = sample_count
            .checked_mul(bytes_per_value)
            .ok_or_else(geometry_error)?;
        data_offset
            .checked_add(data_byte_count)
            .ok_or_else(geometry_error)?;
        let bscale = header
            .get("BSCALE")
            .and_then(|raw| raw.parse::<f64>().ok())
            .unwrap_or(1.0);
        let bzero = header
            .get("BZERO")
            .and_then(|raw| raw.parse::<f64>().ok())
            .unwrap_or(0.0);
        let is_top_down = header
            .get("ROWORDER")
            .map(|raw| string_from_raw(raw).to_uppercase())
            .is_some_and(|order| order == "TOP-DOWN");
        let metadata = metadata_from_header(
            &header,
            if is_top_down { 0 } else { height - 1 },
            height,
            !is_top_down,
        );
        Ok(Layout {
            width,
            height,
            planes,
            bytes_per_value,
            sample_count,
            plane_byte_count: plane_pixels * bytes_per_value,
            data_byte_count,
            data_offset,
            bitpix,
            bscale,
            bzero,
            normalization,
            is_top_down,
            metadata,
        })
    }

    /// Whether a file of this length holds the whole data section (its block padding may be missing).
    fn fits_in(&self, file_length: u64) -> bool {
        file_length >= (self.data_offset + self.data_byte_count) as u64
    }

    fn into_image(self, pixels: Vec<f32>) -> Result<ImageBuffer, ImageFileError> {
        Ok(
            ImageBuffer::new(self.width, self.height, self.planes, pixels)?
                .with_metadata(self.metadata),
        )
    }

    /// The rows of one file plane that hold buffer rows `rows`.
    fn file_rows(&self, rows: &Range<usize>) -> Range<usize> {
        if self.is_top_down {
            rows.clone()
        } else {
            (self.height - rows.end)..(self.height - rows.start)
        }
    }

    /// Converts the file rows behind buffer rows `rows` of one plane, stored from the start of `source`, into `pixels`
    /// (planar, `rows.len()` high), flipping bottom-up files.
    fn convert_plane(&self, source: &[u8], rows: Range<usize>, plane: usize, pixels: &mut [f32]) {
        let file_rows = self.file_rows(&rows);
        let plane_start = plane * self.width * rows.len();
        let row_bytes = self.width * self.bytes_per_value;
        for file_row in file_rows.clone() {
            let buffer_row = if self.is_top_down {
                file_row
            } else {
                self.height - 1 - file_row
            };
            let target = plane_start + (buffer_row - rows.start) * self.width;
            let start = (file_row - file_rows.start) * row_bytes;
            self.convert_row(
                &source[start..start + row_bytes],
                &mut pixels[target..target + self.width],
            );
        }
    }

    fn convert_row(&self, row: &[u8], output: &mut [f32]) {
        let width = self.bytes_per_value;
        let raw: fn(&[u8]) -> f64 = match self.bitpix {
            8 => |b| f64::from(b[0]),
            16 => |b| f64::from(i16::from_be_bytes([b[0], b[1]])),
            32 => |b| f64::from(i32::from_be_bytes([b[0], b[1], b[2], b[3]])),
            -32 => |b| f64::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]])),
            _ => |b| f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        };
        for (value, bytes) in output.iter_mut().zip(row.chunks_exact(width)) {
            *value = ((raw(bytes) * self.bscale + self.bzero) / self.normalization) as f32;
        }
    }
}
