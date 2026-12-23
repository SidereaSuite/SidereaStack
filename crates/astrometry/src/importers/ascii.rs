//! Swift: `ASCIIParsing.swift`. Byte-level helpers for the catalog importers. The Tycho-2 main catalog is 528 MB of text, so
//! its lines are parsed without creating a `String` per field.

use std::io::{BufRead, BufReader};
use std::ops::Range;
use std::path::Path;

/// Calls `body` for every non-empty line of `data` (without the line break).
pub fn for_each_line(data: &[u8], mut body: impl FnMut(&[u8])) {
    for raw in data.split(|b| *b == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if !line.is_empty() {
            body(line);
        }
    }
}

/// [`for_each_line`] over a file, read in a stream (the file is not held in memory).
pub fn for_each_line_in_file(path: &Path, mut body: impl FnMut(&[u8])) -> std::io::Result<()> {
    let mut reader = BufReader::with_capacity(1 << 20, std::fs::File::open(path)?);
    let mut buffer = Vec::with_capacity(512);
    loop {
        buffer.clear();
        if reader.read_until(b'\n', &mut buffer)? == 0 {
            return Ok(());
        }
        if buffer.last() == Some(&b'\n') {
            buffer.pop();
        }
        if buffer.last() == Some(&b'\r') {
            buffer.pop();
        }
        if !buffer.is_empty() {
            body(&buffer);
        }
    }
}

/// Splits `line` at `separator` into the ranges of its fields, reusing `fields`' storage.
pub fn split(line: &[u8], separator: u8, fields: &mut Vec<Range<usize>>) {
    fields.clear();
    let mut start = 0;
    for (i, byte) in line.iter().enumerate() {
        if *byte == separator {
            fields.push(start..i);
            start = i + 1;
        }
    }
    fields.push(start..line.len());
}

/// `[+-]digits[.digits]` with surrounding blanks; `None` for a blank or anything else. The digits are collected as an
/// integer and divided once, so the result is the correctly rounded decimal value.
pub fn decimal(line: &[u8], range: &Range<usize>) -> Option<f64> {
    let mut i = range.start;
    let mut end = range.end;
    while i < end && line[i] == b' ' {
        i += 1;
    }
    while end > i && line[end - 1] == b' ' {
        end -= 1;
    }
    if i >= end {
        return None;
    }
    let mut negative = false;
    if line[i] == b'+' || line[i] == b'-' {
        negative = line[i] == b'-';
        i += 1;
    }
    let mut mantissa: i64 = 0;
    let mut digits = 0;
    let mut fraction_digits = 0;
    while i < end && line[i].is_ascii_digit() && digits < 18 {
        mantissa = mantissa * 10 + i64::from(line[i] - b'0');
        digits += 1;
        i += 1;
    }
    if i < end && line[i] == b'.' {
        i += 1;
        while i < end && line[i].is_ascii_digit() && digits < 18 {
            mantissa = mantissa * 10 + i64::from(line[i] - b'0');
            digits += 1;
            fraction_digits += 1;
            i += 1;
        }
    }
    if digits == 0 || i != end {
        return None;
    }
    let value = mantissa as f64 / 10f64.powi(fraction_digits);
    Some(if negative { -value } else { value })
}

/// The field as text, trimmed.
pub fn string(line: &[u8], range: &Range<usize>) -> String {
    String::from_utf8_lossy(&line[range.clone()])
        .trim()
        .to_string()
}
