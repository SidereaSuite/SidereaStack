//! Swift: `Tycho2ColorSource.swift`. Source adapter for the color catalog build: Tycho-2 as distributed by CDS (I/259), a
//! folder with `catalog.dat` and `suppl_1.dat`, read with the same column layout, epoch and proper-motion handling as
//! `Tycho2Source`. A star is kept when it has both BT and VT: the color is BT - VT, the magnitude V = VT - 0.090 (BT - VT)
//! (the formula of `Tycho2Source`), the position at J2000.

use std::ops::Range;
use std::path::Path;

use super::ascii;
use super::star_sources::{StarImportError, Tycho2Layout, Tycho2RowResult, Tycho2Source};
use crate::star_colors::{StarColor, StarColorCatalogInfo};

/// What the Tycho-2 color importer found: the stars it kept and why it dropped the others.
#[derive(Debug, Clone)]
pub struct StarColorImportResult {
    pub stars: Vec<StarColor>,
    /// Rows read from the source.
    pub rows_read: usize,
    /// Rows without a usable position, and lines that are not a Tycho-2 row at all.
    pub skipped_no_position: usize,
    /// Rows without BT or without VT (Tycho-2 has a few thousand with only one of them): no color.
    pub skipped_no_color: usize,
    pub skipped_too_faint: usize,
    /// Header values for a catalog built from this source.
    pub info: StarColorCatalogInfo,
}

impl StarColorImportResult {
    pub fn summary(&self) -> String {
        format!(
            "{} rows read, {} kept, {} fainter than the limit, {} without both BT and VT, {} without a position",
            self.rows_read,
            self.stars.len(),
            self.skipped_too_faint,
            self.skipped_no_color,
            self.skipped_no_position
        )
    }
}

/// Outcome of one line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tycho2ColorLineResult {
    Star(StarColor),
    NoPosition,
    NoColor,
    Malformed,
}

pub struct Tycho2ColorSource;

impl Tycho2ColorSource {
    pub fn parse_line(line: &str, layout: Tycho2Layout) -> Tycho2ColorLineResult {
        let mut fields = Vec::new();
        Tycho2ColorSource::parse(line.as_bytes(), layout, &mut fields)
    }

    fn parse(
        line: &[u8],
        layout: Tycho2Layout,
        fields: &mut Vec<Range<usize>>,
    ) -> Tycho2ColorLineResult {
        match Tycho2Source::parse_row(line, layout, fields) {
            Tycho2RowResult::Malformed => Tycho2ColorLineResult::Malformed,
            Tycho2RowResult::NoPosition => Tycho2ColorLineResult::NoPosition,
            Tycho2RowResult::Row(row) => {
                let (Some(bt), Some(vt)) = (row.bt, row.vt) else {
                    return Tycho2ColorLineResult::NoColor;
                };
                let Some(magnitude) = Tycho2Source::visual_magnitude(Some(bt), Some(vt)) else {
                    return Tycho2ColorLineResult::NoColor;
                };
                Tycho2ColorLineResult::Star(StarColor {
                    ra_degrees: row.ra_degrees,
                    dec_degrees: row.dec_degrees,
                    magnitude,
                    color: bt - vt,
                })
            }
        }
    }

    pub fn load(
        directory: &Path,
        magnitude_limit: f64,
    ) -> Result<StarColorImportResult, StarImportError> {
        let mut result = StarColorImportResult {
            stars: Vec::new(),
            rows_read: 0,
            skipped_no_position: 0,
            skipped_no_color: 0,
            skipped_too_faint: 0,
            info: StarColorCatalogInfo::tycho2(magnitude_limit),
        };
        for (name, layout) in [
            ("catalog.dat", Tycho2Layout::Main),
            ("suppl_1.dat", Tycho2Layout::Supplement),
        ] {
            let path = directory.join(name);
            if !path.exists() {
                if layout == Tycho2Layout::Main {
                    return Err(StarImportError::MissingFile(path.display().to_string()));
                }
                continue;
            }
            let mut fields: Vec<Range<usize>> = Vec::with_capacity(32);
            ascii::for_each_line_in_file(&path, |line| {
                result.rows_read += 1;
                match Tycho2ColorSource::parse(line, layout, &mut fields) {
                    Tycho2ColorLineResult::Star(star) => {
                        if star.magnitude <= magnitude_limit {
                            result.stars.push(star);
                        } else {
                            result.skipped_too_faint += 1;
                        }
                    }
                    Tycho2ColorLineResult::NoPosition | Tycho2ColorLineResult::Malformed => {
                        result.skipped_no_position += 1;
                    }
                    Tycho2ColorLineResult::NoColor => result.skipped_no_color += 1,
                }
            })
            .map_err(|error| StarImportError::Io {
                path: path.display().to_string(),
                message: error.to_string(),
            })?;
        }
        Ok(result)
    }
}
