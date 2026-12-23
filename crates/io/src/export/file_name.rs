//! Swift: `ExportFileName` and `FileNameText`: file names of an export, built from the image's title, made safe, numbered
//! where they clash.

use std::collections::HashSet;

use super::settings::ExportFormat;

/// The most bytes a file name holds: 255, counted in UTF-8 (APFS and ext4; a German umlaut takes two bytes, an emoji four).
pub const MAX_FILE_NAME_BYTES: usize = 255;

/// The name an image gets when it has no title (the user interface shows its own translation).
pub const FALLBACK_NAME: &str = "Untitled";

/// The most bytes of a name before its extension: room is left for the longest extension (".fits", ".xisf") and for " 2",
/// the number the first clash gets, so a name that is taken can still be numbered without outgrowing the limit.
pub const MAXIMUM_BYTES: usize = MAX_FILE_NAME_BYTES - ".fits".len() - " 2".len();

/// Image extensions that are dropped from a title, so "M31.fits" does not become "M31.fits.jpg".
const IMAGE_EXTENSIONS: [&str; 9] = [
    "fits", "fit", "fts", "xisf", "tif", "tiff", "png", "jpg", "jpeg",
];

/// Whether a file name cannot hold the character: one of `/ : \ * ? " < > |` (macOS and Windows) or a control character.
pub fn is_forbidden(character: char) -> bool {
    matches!(
        character,
        '/' | ':' | '\\' | '*' | '?' | '"' | '<' | '>' | '|'
    ) || character.is_control()
}

/// Whether the character ends a line (what Swift's `Character.isNewline` accepts).
fn is_line_break(character: char) -> bool {
    matches!(
        character,
        '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// The text as a part of a file name that every platform accepts: forbidden and control characters become "-", a line break
/// becomes a space (several in a row one), surrounding whitespace and leading dots (which would hide the file) go, and the
/// rest is cut to `limit` UTF-8 bytes (a file system counts bytes, not characters), never inside a character and without
/// a blank left at the cut. Blanks the user typed stay as they are. Empty when nothing is left.
///
/// Windows additionally refuses names ending in a dot or blank and the device names (`CON`, `NUL.fits`, `COM1`...): those
/// are dealt with on Windows only, like the Swift original.
pub fn sanitized_text(text: &str, limit: usize) -> String {
    let mut replaced = String::new();
    let mut previous_was_line_break = false;
    for character in text.chars() {
        if is_line_break(character) {
            if !previous_was_line_break {
                replaced.push(' ');
            }
            previous_was_line_break = true;
        } else {
            previous_was_line_break = false;
            replaced.push(if is_forbidden(character) {
                '-'
            } else {
                character
            });
        }
    }
    // Leading blanks and dots go together, so ". ." leaves nothing rather than a dot behind a blank.
    let start = replaced
        .trim_start_matches(|character: char| character == '.' || character.is_whitespace());
    let mut kept = String::new();
    for character in start.chars() {
        if kept.len() + character.len_utf8() > limit {
            break;
        }
        kept.push(character);
    }
    let trimmed = kept.trim().to_string();
    if cfg!(windows) {
        windows_safe(&trimmed)
    } else {
        trimmed
    }
}

const RESERVED_ON_WINDOWS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Windows refuses a name that ends in a dot or a blank and the device names: the dots and blanks go, a device name gets a
/// `-` after its first part.
pub fn windows_safe(name: &str) -> String {
    let result =
        name.trim_end_matches(|character: char| character == '.' || character.is_whitespace());
    let base_length = result.find('.').unwrap_or(result.len());
    let base = &result[..base_length];
    if RESERVED_ON_WINDOWS.contains(&base.to_uppercase().as_str()) {
        format!("{base}-{}", &result[base_length..])
    } else {
        result.to_string()
    }
}

/// The name as part of a file name every platform accepts, by the same rule as the masters' names: see [`sanitized_text`].
/// May return an empty string.
pub fn sanitized(name: &str) -> String {
    sanitized_text(name, MAXIMUM_BYTES)
}

/// What the Name field starts with: the title without a trailing image extension, sanitized.
pub fn default_name(title: Option<&str>) -> String {
    let Some(title) = title else {
        return FALLBACK_NAME.to_string();
    };
    let mut name = title;
    if let Some(dot) = name.rfind('.')
        && IMAGE_EXTENSIONS.contains(&name[dot + 1..].to_lowercase().as_str())
    {
        name = &name[..dot];
    }
    let result = sanitized(name);
    if result.is_empty() {
        FALLBACK_NAME.to_string()
    } else {
        result
    }
}

/// The file name for `base` in `format`. A base that already ends in one of the format's extensions keeps just one.
pub fn file_name(base: &str, format: ExportFormat) -> String {
    format!("{}.{}", stem_of(base, format), format.file_extension())
}

/// One file name per base, none equal to another or to an `existing` one (compared without regard to case, like the Mac's
/// file system): a clash becomes "name 2.ext", "name 3.ext", ..., the name trimmed where the number would push the file name
/// beyond 255 bytes.
pub fn resolve(bases: &[&str], format: ExportFormat, existing: &HashSet<String>) -> Vec<String> {
    let mut taken: HashSet<String> = existing.iter().map(|name| name.to_lowercase()).collect();
    bases
        .iter()
        .map(|base| {
            let stem = stem_of(base, format);
            let mut candidate = format!("{stem}.{}", format.file_extension());
            let mut number = 2;
            while taken.contains(&candidate.to_lowercase()) {
                candidate = numbered(&stem, number, format);
                number += 1;
            }
            taken.insert(candidate.to_lowercase());
            candidate
        })
        .collect()
}

/// File names for files that belong together (the PDF and the CSV of a report): one per extension, all with the same stem.
/// If any of them is taken (compared without regard to case), all get the next number, so the pair stays recognisable:
/// "name 2.pdf" and "name 2.csv". The stem is trimmed where the number would push the longest file name beyond 255 bytes.
pub fn resolve_together(
    base: &str,
    extensions: &[&str],
    existing: &HashSet<String>,
) -> Vec<String> {
    let taken: HashSet<String> = existing.iter().map(|name| name.to_lowercase()).collect();
    let mut stem = sanitized(base);
    if stem.is_empty() {
        stem = FALLBACK_NAME.to_string();
    }
    let names = |stem: &str| -> Vec<String> {
        extensions
            .iter()
            .map(|extension| format!("{stem}.{extension}"))
            .collect()
    };
    let mut candidate = stem.clone();
    let mut number = 2;
    while names(&candidate)
        .iter()
        .any(|name| taken.contains(&name.to_lowercase()))
    {
        let suffix = format!(" {number}");
        let longest = extensions
            .iter()
            .map(|extension| extension.len())
            .max()
            .unwrap_or(0);
        let room = MAX_FILE_NAME_BYTES - longest - 1 - suffix.len();
        let fitted = if stem.len() <= room {
            stem.clone()
        } else {
            sanitized_text(&stem, room)
        };
        candidate = fitted + &suffix;
        number += 1;
    }
    names(&candidate)
}

fn numbered(stem: &str, number: usize, format: ExportFormat) -> String {
    let suffix = format!(" {number}");
    let room = MAX_FILE_NAME_BYTES - format.file_extension().len() - 1 - suffix.len();
    let fitted = if stem.len() <= room {
        stem.to_string()
    } else {
        sanitized_text(stem, room)
    };
    format!("{fitted}{suffix}.{}", format.file_extension())
}

fn stem_of(base: &str, format: ExportFormat) -> String {
    let mut name = sanitized(base);
    if let Some(dot) = name.rfind('.')
        && format
            .known_extensions()
            .contains(&name[dot + 1..].to_lowercase().as_str())
    {
        name = sanitized(&name[..dot]);
    }
    if name.is_empty() {
        FALLBACK_NAME.to_string()
    } else {
        name
    }
}
