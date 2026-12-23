//! Swift: `StarCatalog`, `StarCatalogInfo`, `CatalogStar` and `StarCatalogWriter`. A star catalog held as flat arrays:
//! 6 bytes per star, a cone query touches only the cells it overlaps.
//!
//! See `CATALOG-FORMAT.md` in the Swift target for the byte layout (the Rust reader reads the files unchanged). Stars of
//! one cell are sorted by magnitude (brightest first), so a magnitude limit ends the walk of a cell at the first star that
//! is too faint.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::coordinate::CatalogCoordinate;
use crate::crc32;
use crate::error::CatalogError;
use crate::json_util;
use crate::layout::{
    BAND_COUNT, HEADER_SIZE, StarCatalogLayout, le16, padded_len, read_header, read_i16s,
    read_u16s, read_u32s,
};

/// One star of the catalog: J2000 / ICRS position in degrees and a magnitude (V-like; see the catalog's `info`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogStar {
    pub ra_degrees: f64,
    pub dec_degrees: f64,
    pub magnitude: f64,
}

impl CatalogStar {
    pub fn coordinate(&self) -> CatalogCoordinate {
        CatalogCoordinate::new(self.ra_degrees, self.dec_degrees)
    }
}

/// Where a star catalog comes from. Stored as JSON in the file header; the runtime never looks at the source otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StarCatalogInfo {
    /// Human readable name of the source, e.g. "Tycho-2".
    #[serde(rename = "sourceName")]
    pub source_name: String,
    /// Where the source can be obtained.
    #[serde(rename = "sourceURL")]
    pub source_url: String,
    /// The paper or credit line the source asks to be cited with.
    pub citation: String,
    /// Licence or terms of the source data.
    pub license: String,
    /// Epoch of the stored positions as a Julian year, e.g. 2000.0 (J2000) or 2016.0 (Gaia). No proper motion is stored.
    pub epoch: f64,
    /// Faintest magnitude the catalog was cut at (a limit of the build, not of the source).
    #[serde(rename = "magnitudeLimit")]
    pub magnitude_limit: f64,
}

impl StarCatalogInfo {
    /// The header JSON with sorted keys, as the Swift writer makes it.
    fn metadata_bytes(&self) -> Vec<u8> {
        json_util::object_bytes(vec![
            ("citation", Value::String(self.citation.clone())),
            ("epoch", json_util::number(self.epoch)),
            ("license", Value::String(self.license.clone())),
            ("magnitudeLimit", json_util::number(self.magnitude_limit)),
            ("sourceName", Value::String(self.source_name.clone())),
            ("sourceURL", Value::String(self.source_url.clone())),
        ])
    }
}

const MAGIC: &[u8; 8] = b"SDRSTARS";

pub struct StarCatalog {
    pub info: StarCatalogInfo,
    /// Format version of the file the catalog was read from.
    pub format_version: u32,
    /// Number of stars.
    pub count: usize,
    /// CRC-32 of the file after the checksum field (as stored and verified).
    pub checksum: u32,
    layout: StarCatalogLayout,
    cell_start: Vec<u32>,
    dx: Vec<u16>,
    dy: Vec<u16>,
    /// Milli-magnitudes.
    mag: Vec<i16>,
}

impl StarCatalog {
    /// The format version this build reads and writes.
    pub const SUPPORTED_FORMAT_VERSION: u32 = 1;

    /// Reads a catalog file image. Verifies magic, version, sizes and the checksum.
    pub fn from_bytes(data: &[u8]) -> Result<StarCatalog, CatalogError> {
        let header = read_header(data, MAGIC, Self::SUPPORTED_FORMAT_VERSION)?;
        let metadata_end = HEADER_SIZE + header.metadata_length;
        let padded_metadata_end = padded_len(metadata_end);
        let band_table_end = padded_metadata_end + 2 * BAND_COUNT;
        if data.len() < band_table_end {
            return Err(CatalogError::Truncated);
        }
        if crc32::checksum(data, HEADER_SIZE) != header.stored_checksum {
            return Err(CatalogError::ChecksumMismatch);
        }
        let info: StarCatalogInfo = serde_json::from_slice(&data[HEADER_SIZE..metadata_end])
            .map_err(|_| CatalogError::Malformed("unreadable metadata".to_string()))?;

        let cells: Vec<usize> = (0..BAND_COUNT)
            .map(|b| usize::from(le16(data, padded_metadata_end + 2 * b)))
            .collect();
        if cells.iter().any(|&n| n < 1) {
            return Err(CatalogError::Malformed("empty band".to_string()));
        }
        let layout = StarCatalogLayout::new(cells);

        let star_count = header.star_count;
        let cell_table_end = band_table_end + 4 * (layout.cell_count() + 1);
        let padded = |n: usize| padded_len(2 * n);
        let dx_end = cell_table_end + padded(star_count);
        let dy_end = dx_end + padded(star_count);
        let mag_end = dy_end + padded(star_count);
        if data.len() < mag_end {
            return Err(CatalogError::Truncated);
        }
        if data.len() != mag_end {
            return Err(CatalogError::Malformed("trailing bytes".to_string()));
        }

        let starts = read_u32s(data, band_table_end, layout.cell_count() + 1);
        let consistent = starts.first() == Some(&0)
            && starts[layout.cell_count()] as usize == star_count
            && starts.windows(2).all(|pair| pair[0] <= pair[1]);
        if !consistent {
            return Err(CatalogError::Malformed("cell table".to_string()));
        }
        Ok(StarCatalog {
            info,
            format_version: Self::SUPPORTED_FORMAT_VERSION,
            count: star_count,
            checksum: header.stored_checksum,
            dx: read_u16s(data, cell_table_end, star_count),
            dy: read_u16s(data, dx_end, star_count),
            mag: read_i16s(data, dy_end, star_count),
            cell_start: starts,
            layout,
        })
    }

    /// Reads the catalog file at `path` (the file is read as a whole and every table copied, so nothing refers to it
    /// afterwards).
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<StarCatalog, CatalogError> {
        StarCatalog::from_bytes(&crate::catalogs::read_file(path.as_ref())?)
    }

    #[inline]
    fn star(&self, index: usize, band: usize, cell: usize) -> CatalogStar {
        let n = self.layout.cells_per_band[band];
        let width = 360.0 / n as f64;
        let ra = (cell as f64 + (f64::from(self.dx[index]) + 0.5) / 65536.0) * width;
        let dec = (band as f64 - 90.0) + (f64::from(self.dy[index]) + 0.5) / 65536.0;
        CatalogStar {
            ra_degrees: ra,
            dec_degrees: dec,
            magnitude: f64::from(self.mag[index]) / 1000.0,
        }
    }

    /// Calls `body` for every star within `radius_degrees` of `center` that is not fainter than `magnitude_limit` (use
    /// `f64::INFINITY` for no limit).
    pub fn for_each_star_in_cone(
        &self,
        center: CatalogCoordinate,
        radius_degrees: f64,
        magnitude_limit: f64,
        mut body: impl FnMut(CatalogStar),
    ) {
        if radius_degrees.is_nan() || radius_degrees < 0.0 || self.count == 0 {
            return;
        }
        let radius = radius_degrees.min(180.0);
        let limit: i32 = if magnitude_limit >= 32.0 {
            i32::from(i16::MAX)
        } else {
            (magnitude_limit * 1000.0).floor() as i32
        };
        let center_vector = center.unit_vector();
        let cos_radius = radius.to_radians().cos();
        self.layout
            .for_each_cell(center, radius, |band, cell, flat| {
                let end = self.cell_start[flat + 1] as usize;
                let mut i = self.cell_start[flat] as usize;
                while i < end {
                    if i32::from(self.mag[i]) > limit {
                        break;
                    }
                    let star = self.star(i, band, cell);
                    if star.coordinate().unit_vector().dot(center_vector) >= cos_radius {
                        body(star);
                    }
                    i += 1;
                }
            });
    }

    /// All stars within `radius_degrees` of `center`, not fainter than `magnitude_limit`, in no particular order.
    pub fn stars_in_cone(
        &self,
        center: CatalogCoordinate,
        radius_degrees: f64,
        magnitude_limit: f64,
    ) -> Vec<CatalogStar> {
        let mut result = Vec::new();
        self.for_each_star_in_cone(center, radius_degrees, magnitude_limit, |star| {
            result.push(star)
        });
        result
    }

    /// Calls `body` for every star of the catalog (a whole-sky pass), cell by cell.
    pub fn for_each_star(&self, mut body: impl FnMut(CatalogStar)) {
        for band in 0..BAND_COUNT {
            for cell in 0..self.layout.cells_per_band[band] {
                let flat = self.layout.band_offsets[band] + cell;
                for i in self.cell_start[flat] as usize..self.cell_start[flat + 1] as usize {
                    body(self.star(i, band, cell));
                }
            }
        }
    }
}

// MARK: Writer

/// One star put into the grid: its cell and the quantised offsets in it.
pub(crate) struct GridPosition {
    pub cell: usize,
    pub dx: u16,
    pub dy: u16,
}

pub(crate) fn grid_position(
    layout: &StarCatalogLayout,
    ra_degrees: f64,
    dec_degrees: f64,
) -> GridPosition {
    let coordinate = CatalogCoordinate::new(ra_degrees, dec_degrees);
    let band = StarCatalogLayout::band(coordinate.dec_degrees);
    let n = layout.cells_per_band[band];
    let width = 360.0 / n as f64;
    let cell = (n - 1).min((coordinate.ra_degrees / width) as usize);
    let fx = (coordinate.ra_degrees - cell as f64 * width) / width;
    let fy = coordinate.dec_degrees - (band as f64 - 90.0);
    GridPosition {
        cell: layout.band_offsets[band] + cell,
        dx: (fx * 65536.0).clamp(0.0, 65535.0) as u16,
        dy: (fy * 65536.0).clamp(0.0, 65535.0) as u16,
    }
}

/// Assembles a catalog file: header, metadata, the grid tables and the columns (each a little-endian array padded to a
/// multiple of 4), then the checksum.
pub(crate) fn assemble_file(
    magic: &[u8; 8],
    metadata: &[u8],
    layout: &StarCatalogLayout,
    cell_start: &[u32],
    star_count: usize,
    columns: &[Vec<u8>],
) -> Vec<u8> {
    let mut file = Vec::with_capacity(
        HEADER_SIZE
            + metadata.len()
            + 4 * (layout.cell_count() + 1)
            + columns.iter().map(|c| c.len() + 3).sum::<usize>()
            + 1024,
    );
    file.extend_from_slice(magic);
    file.extend_from_slice(&1u32.to_le_bytes());
    file.extend_from_slice(&(star_count as u32).to_le_bytes());
    file.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes()); // checksum, patched below
    file.extend_from_slice(metadata);
    file.resize(HEADER_SIZE + padded_len(metadata.len()), 0);
    for n in &layout.cells_per_band {
        file.extend_from_slice(&(*n as u16).to_le_bytes());
    }
    for start in cell_start {
        file.extend_from_slice(&start.to_le_bytes());
    }
    for column in columns {
        file.extend_from_slice(column);
        let length = file.len() + (4 - column.len() % 4) % 4;
        file.resize(length, 0);
    }
    let crc = crc32::checksum(&file, HEADER_SIZE);
    file[20..24].copy_from_slice(&crc.to_le_bytes());
    file
}

/// The first cell index of every cell for items sorted by cell.
pub(crate) fn cell_starts(
    layout: &StarCatalogLayout,
    cells: impl Iterator<Item = usize>,
) -> Vec<u32> {
    let mut starts = vec![0u32; layout.cell_count() + 1];
    for cell in cells {
        starts[cell + 1] += 1;
    }
    for i in 0..layout.cell_count() {
        starts[i + 1] += starts[i];
    }
    starts
}

/// Builds the file image for `stars` (Swift: `StarCatalogWriter.encode`). Stars with a non-finite value are dropped; the
/// result is deterministic (same input set, same bytes), whatever the input order.
pub fn encode_star_catalog(stars: &[CatalogStar], info: &StarCatalogInfo) -> Vec<u8> {
    let layout = StarCatalogLayout::standard();
    struct Item {
        cell: usize,
        mag: i16,
        dx: u16,
        dy: u16,
    }
    let mut items: Vec<Item> = stars
        .iter()
        .filter(|s| {
            s.ra_degrees.is_finite() && s.dec_degrees.is_finite() && s.magnitude.is_finite()
        })
        .map(|s| {
            let position = grid_position(&layout, s.ra_degrees, s.dec_degrees);
            let milli = (s.magnitude * 1000.0).round();
            Item {
                cell: position.cell,
                mag: milli.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16,
                dx: position.dx,
                dy: position.dy,
            }
        })
        .collect();
    items.sort_by_key(|a| (a.cell, a.mag, a.dx, a.dy));
    let starts = cell_starts(&layout, items.iter().map(|i| i.cell));
    let column =
        |value: &dyn Fn(&Item) -> [u8; 2]| -> Vec<u8> { items.iter().flat_map(value).collect() };
    let columns = [
        column(&|i| i.dx.to_le_bytes()),
        column(&|i| i.dy.to_le_bytes()),
        column(&|i| i.mag.to_le_bytes()),
    ];
    assemble_file(
        MAGIC,
        &info.metadata_bytes(),
        &layout,
        &starts,
        items.len(),
        &columns,
    )
}
