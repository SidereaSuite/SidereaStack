//! Swift: `FileHeader`. The complete header of a FITS or XISF file, every card in file order. `ImageMetadata` only keeps
//! what Siderea understands (and the rest unordered), so this reads the file again: header only, never the pixel data.

use crate::l10n::tr_dual;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::ImageFileError;
use crate::fits::header::raw_value_in_field;
use crate::fits::reader::read_header_bytes;
use crate::fits::{CARD_SIZE, header::trim_blanks};
use crate::xisf::{HeaderCard, PREAMBLE_SIZE, SIGNATURE, cards_of_first_image};

/// An XISF header larger than this is not read: it is a hostile or damaged file.
pub const MAXIMUM_XISF_HEADER_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHeader {
    /// "FITS" or "XISF".
    pub format: &'static str,
    pub cards: Vec<HeaderCard>,
}

impl FileHeader {
    /// Reads the header of `path`, by its extension: FITS (`fits`, `fit`, `fts`) or XISF. Any other file has no header to
    /// show.
    pub fn read(path: &Path) -> Result<FileHeader, ImageFileError> {
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "fits" | "fit" | "fts" => {
                let mut file = open(path)?;
                Self::read_fits(&mut file, |error| ImageFileError::reading(path, &error))
            }
            "xisf" => {
                let mut file = open(path)?;
                Self::read_xisf(&mut file, path)
            }
            _ => Err(ImageFileError::unsupported_feature(
                tr_dual("This kind of file has no FITS header", &[]),
                tr_dual("The header can be shown for FITS and XISF files.", &[]),
            )),
        }
    }

    /// The header of the bytes of a FITS file.
    pub fn from_fits_bytes(bytes: &[u8]) -> Result<FileHeader, ImageFileError> {
        let mut rest = bytes;
        Self::read_fits(&mut rest, |error| {
            ImageFileError::corrupt(error.to_string())
        })
    }

    fn read_fits(
        reader: &mut impl Read,
        on_error: impl Fn(std::io::Error) -> ImageFileError,
    ) -> Result<FileHeader, ImageFileError> {
        let bytes = read_header_bytes(reader, on_error)?;
        let mut cards = Vec::new();
        for card in bytes.chunks(CARD_SIZE) {
            let text = String::from_utf8_lossy(card);
            if text.starts_with("END") && text[3..].chars().all(|character| character == ' ') {
                break;
            }
            if let Some(card) = fits_card(&text) {
                cards.push(card);
            }
        }
        Ok(FileHeader {
            format: "FITS",
            cards,
        })
    }

    fn read_xisf(file: &mut File, path: &Path) -> Result<FileHeader, ImageFileError> {
        let mut preamble = [0_u8; PREAMBLE_SIZE];
        let read = read_up_to(file, &mut preamble, path)?;
        if read != PREAMBLE_SIZE || &preamble[..SIGNATURE.len()] != SIGNATURE {
            return Err(ImageFileError::corrupt(tr_dual("Not an XISF file", &[])));
        }
        let length =
            u32::from_le_bytes([preamble[8], preamble[9], preamble[10], preamble[11]]) as usize;
        if length == 0 || length > MAXIMUM_XISF_HEADER_BYTES {
            return Err(ImageFileError::corrupt(tr_dual(
                "XISF header is truncated",
                &[],
            )));
        }
        let mut xml = vec![0_u8; length];
        if read_up_to(file, &mut xml, path)? != length {
            return Err(ImageFileError::corrupt(tr_dual(
                "XISF header is truncated",
                &[],
            )));
        }
        Ok(FileHeader {
            format: "XISF",
            cards: cards_of_first_image(&xml)?,
        })
    }
}

fn open(path: &Path) -> Result<File, ImageFileError> {
    File::open(path).map_err(|error| ImageFileError::reading(path, &error))
}

/// Fills `buffer` as far as the file goes and returns how many bytes it got.
fn read_up_to(file: &mut File, buffer: &mut [u8], path: &Path) -> Result<usize, ImageFileError> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(count) => filled += count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(ImageFileError::reading(path, &error)),
        }
    }
    Ok(filled)
}

/// A card of 80 characters: keyword in columns 1-8, "= " in 9-10 for a card with a value, then value, "/" and comment. A
/// blank card is dropped.
fn fits_card(text: &str) -> Option<HeaderCard> {
    let characters: Vec<char> = text.chars().collect();
    let keyword: String = characters
        .iter()
        .take(8)
        .collect::<String>()
        .trim_matches(' ')
        .to_string();
    let rest: String = characters.iter().skip(8).collect();
    let commentary = keyword.is_empty()
        || keyword == "COMMENT"
        || keyword == "HISTORY"
        || !rest.starts_with("= ");
    if commentary {
        let line = rest.trim_matches(' ').to_string();
        if keyword.is_empty() && line.is_empty() {
            return None;
        }
        return Some(HeaderCard {
            keyword,
            value: line,
            comment: String::new(),
        });
    }
    let field = rest[2..].trim_start_matches(' ');
    let raw = raw_value_in_field(field);
    // The comment follows the value: after a quoted string at once, else behind the first "/".
    let after = if field.starts_with('\'') {
        &field[raw.len().min(field.len())..]
    } else {
        field.find('/').map_or("", |slash| &field[slash..])
    };
    let after = after.trim_start_matches(' ');
    let after = after.strip_prefix('/').unwrap_or(after);
    Some(HeaderCard {
        keyword,
        value: raw,
        comment: trim_blanks(after).to_string(),
    })
}
