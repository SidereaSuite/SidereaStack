//! Swift: `StarColorCatalog`, `StarColorCatalogInfo`, `StarColorCatalogWriter`, `StarColorProvider` and
//! `TychoColorTemperature`. Stars with a magnitude and one color for the color calibration, held as flat arrays: 8 bytes
//! per star, a cone query touches only the cells it overlaps. The reader knows no source; the header says which one the
//! file was built from and which color it holds. Layout: `CATALOG-FORMAT-COLORS.md` in the Swift target; the grid is the
//! one of the star catalog.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use stack_core::{CatalogStarColor, CatalogStarColorProvider, CatalogStarColorRegistry};

use crate::catalogs;
use crate::coordinate::CatalogCoordinate;
use crate::crc32;
use crate::error::CatalogError;
use crate::json_util;
use crate::layout::{
    BAND_COUNT, HEADER_SIZE, StarCatalogLayout, le16, padded_len, read_header, read_i16s,
    read_u16s, read_u32s,
};
use crate::star_catalog::{assemble_file, cell_starts, grid_position};

/// One star of a star color catalog: ICRS position in degrees at the epoch of the catalog, the visual magnitude and the
/// color the catalog holds (`StarColorCatalogInfo::color_name`, for the shipped file Tycho-2's BT-VT), both in magnitudes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarColor {
    pub ra_degrees: f64,
    pub dec_degrees: f64,
    /// Visual magnitude (for the shipped file V derived from Tycho-2's VT and BT).
    pub magnitude: f64,
    /// The color in magnitudes, as named by the catalog header's `colorName`.
    pub color: f64,
}

impl StarColor {
    pub fn coordinate(&self) -> CatalogCoordinate {
        CatalogCoordinate::new(self.ra_degrees, self.dec_degrees)
    }
}

/// Where a color catalog comes from and what its color is. Stored as JSON in the file header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StarColorCatalogInfo {
    #[serde(rename = "sourceName")]
    pub source_name: String,
    #[serde(rename = "sourceURL")]
    pub source_url: String,
    pub citation: String,
    pub license: String,
    /// Epoch of the stored positions as a Julian year (2000.0 for the Tycho-2 file).
    pub epoch: f64,
    /// The cuts and the way the subset was made, in words (for people reading the header, not for the program).
    pub selection: String,
    /// What the stored color is, e.g. "BT-VT" (Tycho-2 blue minus visual magnitude).
    #[serde(rename = "colorName")]
    pub color_name: String,
    /// The faintest magnitude the catalog holds (a limit of the build).
    #[serde(rename = "magnitudeLimit")]
    pub magnitude_limit: f64,
}

impl StarColorCatalogInfo {
    /// The header of a Tycho-2 BT-VT color catalog (credit and licence as the `tycho2` star source carries them), epoch J2000.
    pub fn tycho2(magnitude_limit: f64) -> StarColorCatalogInfo {
        StarColorCatalogInfo {
            source_name: "Tycho-2".to_string(),
            source_url: "https://cdsarc.cds.unistra.fr/viz-bin/cat/I/259".to_string(),
            citation: "Høg, Fabricius, Makarov, Urban, Corbin, Wycoff, Bastian, Schwekendiek, Wicenec 2000, A&A 355, L27".to_string(),
            license: "Tycho-2 data are provided by CDS and ESA/Hipparcos; free to use with the citation of Høg et al. (2000)".to_string(),
            epoch: 2000.0,
            selection: "Tycho-2 catalog.dat and suppl_1.dat (Hipparcos and Tycho-1 stars missing from the main catalog) rows with both BT and VT, V = VT - 0.090 (BT - VT) not fainter than the limit; positions at J2000 as for the star catalog".to_string(),
            color_name: "BT-VT".to_string(),
            magnitude_limit,
        }
    }

    fn metadata_bytes(&self) -> Vec<u8> {
        json_util::object_bytes(vec![
            ("citation", Value::String(self.citation.clone())),
            ("colorName", Value::String(self.color_name.clone())),
            ("epoch", json_util::number(self.epoch)),
            ("license", Value::String(self.license.clone())),
            ("magnitudeLimit", json_util::number(self.magnitude_limit)),
            ("selection", Value::String(self.selection.clone())),
            ("sourceName", Value::String(self.source_name.clone())),
            ("sourceURL", Value::String(self.source_url.clone())),
        ])
    }
}

const MAGIC: &[u8; 8] = b"SDRCOLOR";

pub struct StarColorCatalog {
    pub info: StarColorCatalogInfo,
    /// Format version of the file the catalog was read from.
    pub format_version: u32,
    /// Number of stars.
    pub count: usize,
    /// CRC-32 of the file after the checksum field (as stored and verified).
    pub checksum: u32,
    /// Size of the file image the catalog was read from, in bytes.
    pub byte_count: usize,
    layout: StarCatalogLayout,
    cell_start: Vec<u32>,
    dx: Vec<u16>,
    dy: Vec<u16>,
    magnitude_milli: Vec<i16>,
    color_milli: Vec<i16>,
}

impl StarColorCatalog {
    pub const SUPPORTED_FORMAT_VERSION: u32 = 1;

    /// Reads a catalog file image. Verifies magic, version, sizes and the checksum; returns `Truncated` for a file that
    /// ends early and `ChecksumMismatch` for one that is damaged.
    pub fn from_bytes(data: &[u8]) -> Result<StarColorCatalog, CatalogError> {
        let header = read_header(data, MAGIC, Self::SUPPORTED_FORMAT_VERSION)?;
        let star_count = header.star_count;
        let metadata_end = HEADER_SIZE + header.metadata_length;
        let padded_metadata_end = padded_len(metadata_end);
        let band_table_end = padded_metadata_end + 2 * BAND_COUNT;
        if data.len() < band_table_end {
            return Err(CatalogError::Truncated);
        }
        let cells: Vec<usize> = (0..BAND_COUNT)
            .map(|b| usize::from(le16(data, padded_metadata_end + 2 * b)))
            .collect();
        let layout = StarCatalogLayout::new(cells.clone());
        let cell_table_end = band_table_end + 4 * (layout.cell_count() + 1);
        let padded = |n: usize| padded_len(2 * n);
        let dx_end = cell_table_end + padded(star_count);
        let dy_end = dx_end + padded(star_count);
        let magnitude_end = dy_end + padded(star_count);
        let expected_size = magnitude_end + padded(star_count);

        // The checksum first: a damaged file says so whatever else is wrong with it. A mismatch on a file shorter than its
        // own tables say is a truncated file, which is what the message should say.
        if data.len() < cell_table_end {
            return Err(CatalogError::Truncated);
        }
        if crc32::checksum(data, HEADER_SIZE) != header.stored_checksum {
            return Err(if data.len() < expected_size {
                CatalogError::Truncated
            } else {
                CatalogError::ChecksumMismatch
            });
        }
        if data.len() != expected_size {
            return Err(CatalogError::Malformed(
                if data.len() < expected_size {
                    "short tables"
                } else {
                    "trailing bytes"
                }
                .to_string(),
            ));
        }
        if cells.iter().any(|&n| n < 1) {
            return Err(CatalogError::Malformed("empty band".to_string()));
        }
        let info: StarColorCatalogInfo =
            serde_json::from_slice(&data[HEADER_SIZE..metadata_end])
                .map_err(|_| CatalogError::Malformed("unreadable metadata".to_string()))?;

        let starts = read_u32s(data, band_table_end, layout.cell_count() + 1);
        let consistent = starts.first() == Some(&0)
            && starts[layout.cell_count()] as usize == star_count
            && starts.windows(2).all(|pair| pair[0] <= pair[1]);
        if !consistent {
            return Err(CatalogError::Malformed("cell table".to_string()));
        }
        Ok(StarColorCatalog {
            info,
            format_version: Self::SUPPORTED_FORMAT_VERSION,
            count: star_count,
            checksum: header.stored_checksum,
            byte_count: data.len(),
            dx: read_u16s(data, cell_table_end, star_count),
            dy: read_u16s(data, dx_end, star_count),
            magnitude_milli: read_i16s(data, dy_end, star_count),
            color_milli: read_i16s(data, magnitude_end, star_count),
            cell_start: starts,
            layout,
        })
    }

    /// Reads the catalog file at `path`.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<StarColorCatalog, CatalogError> {
        StarColorCatalog::from_bytes(&catalogs::read_file(path.as_ref())?)
    }

    #[inline]
    fn star(&self, index: usize, band: usize, cell: usize) -> StarColor {
        let n = self.layout.cells_per_band[band];
        let width = 360.0 / n as f64;
        StarColor {
            ra_degrees: (cell as f64 + (f64::from(self.dx[index]) + 0.5) / 65536.0) * width,
            dec_degrees: (band as f64 - 90.0) + (f64::from(self.dy[index]) + 0.5) / 65536.0,
            magnitude: f64::from(self.magnitude_milli[index]) / 1000.0,
            color: f64::from(self.color_milli[index]) / 1000.0,
        }
    }

    /// Calls `body` for every star within `radius_degrees` of `center`.
    pub fn for_each_star_in_cone(
        &self,
        center: CatalogCoordinate,
        radius_degrees: f64,
        mut body: impl FnMut(StarColor),
    ) {
        if radius_degrees.is_nan() || radius_degrees < 0.0 || self.count == 0 {
            return;
        }
        let radius = radius_degrees.min(180.0);
        let center_vector = center.unit_vector();
        let cos_radius = radius.to_radians().cos();
        self.layout
            .for_each_cell(center, radius, |band, cell, flat| {
                for i in self.cell_start[flat] as usize..self.cell_start[flat + 1] as usize {
                    let star = self.star(i, band, cell);
                    if star.coordinate().unit_vector().dot(center_vector) >= cos_radius {
                        body(star);
                    }
                }
            });
    }

    /// All stars within `radius_degrees` of `center`, in no particular order.
    pub fn stars_in_cone(&self, center: CatalogCoordinate, radius_degrees: f64) -> Vec<StarColor> {
        let mut result = Vec::new();
        self.for_each_star_in_cone(center, radius_degrees, |star| result.push(star));
        result
    }

    /// Calls `body` for every star of the catalog (a whole-sky pass), cell by cell.
    pub fn for_each_star(&self, mut body: impl FnMut(StarColor)) {
        for band in 0..BAND_COUNT {
            for cell in 0..self.layout.cells_per_band[band] {
                let flat = self.layout.band_offsets[band] + cell;
                for i in self.cell_start[flat] as usize..self.cell_start[flat + 1] as usize {
                    body(self.star(i, band, cell));
                }
            }
        }
    }

    /// A provider for `CatalogStarColorRegistry` (Swift: `starColorProvider()`): the stars of the cone with the effective
    /// temperature [`tycho_temperature_kelvin`] gives for their BT-VT. A star whose color lies outside the relation's range
    /// has no temperature and is left out. Meant for a catalog whose `info.color_name` is "BT-VT" (the shipped Tycho-2 file).
    pub fn star_color_provider(self: Arc<StarColorCatalog>) -> CatalogStarColorProvider {
        Arc::new(move |center_ra, center_dec, radius_degrees| {
            let mut result = Vec::new();
            self.for_each_star_in_cone(
                CatalogCoordinate::new(center_ra, center_dec),
                radius_degrees,
                |star| {
                    if let Some(kelvin) = tycho_temperature_kelvin(star.color) {
                        result.push(CatalogStarColor {
                            right_ascension_degrees: star.ra_degrees,
                            declination_degrees: star.dec_degrees,
                            temperature_kelvin: kelvin,
                        });
                    }
                },
            );
            result
        })
    }

    /// Installs the provider of this catalog in `registry` (Swift: `AstrometryCatalogs.installBundledStarColors`, which
    /// loads the bundled file first; the caller of the Rust version loads it, see [`catalogs::AstrometryCatalogs`]).
    pub fn install_in(self: Arc<StarColorCatalog>, registry: &CatalogStarColorRegistry) {
        registry.set(Some(self.star_color_provider()));
    }
}

/// Builds the file image for `stars` (Swift: `StarColorCatalogWriter.encode`). Stars with a non-finite value are dropped;
/// the result is deterministic (same input set, same bytes), whatever the input order.
pub fn encode_star_color_catalog(stars: &[StarColor], info: &StarColorCatalogInfo) -> Vec<u8> {
    let layout = StarCatalogLayout::standard();
    struct Item {
        cell: usize,
        magnitude: i16,
        color: i16,
        dx: u16,
        dy: u16,
    }
    let milli = |value: f64| -> i16 {
        (value * 1000.0)
            .round()
            .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
    };
    let mut items: Vec<Item> = stars
        .iter()
        .filter(|s| {
            s.ra_degrees.is_finite()
                && s.dec_degrees.is_finite()
                && s.magnitude.is_finite()
                && s.color.is_finite()
        })
        .map(|s| {
            let position = grid_position(&layout, s.ra_degrees, s.dec_degrees);
            Item {
                cell: position.cell,
                magnitude: milli(s.magnitude),
                color: milli(s.color),
                dx: position.dx,
                dy: position.dy,
            }
        })
        .collect();
    items.sort_by_key(|a| (a.cell, a.magnitude, a.dx, a.dy, a.color));
    let starts = cell_starts(&layout, items.iter().map(|i| i.cell));
    let column =
        |value: &dyn Fn(&Item) -> [u8; 2]| -> Vec<u8> { items.iter().flat_map(value).collect() };
    let columns = [
        column(&|i| i.dx.to_le_bytes()),
        column(&|i| i.dy.to_le_bytes()),
        column(&|i| i.magnitude.to_le_bytes()),
        column(&|i| i.color.to_le_bytes()),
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

// MARK: Temperature

/// The colors BT-VT for which the relation is valid (Swift: `TychoColorTemperature.validColorRange`, Table 4, row
/// (B - V)T of Casagrande et al. 2010).
pub const TYCHO_VALID_COLOR_RANGE: std::ops::RangeInclusive<f64> = 0.19..=1.49;

/// Effective temperature in kelvin from the Tycho-2 color BT-VT (Swift: `TychoColorTemperature.kelvin(forBTMinusVT:)`): the
/// colour-temperature-metallicity relation for the Tycho2 (B-V)T system of Casagrande, Ramírez, Meléndez, Bessell &
/// Asplund 2010, A&A 512, A54 (arXiv:1001.3142), equation 3 with the coefficients of the row (B - V)T in its Table 4,
/// at [Fe/H] = 0:
///
/// ```text
/// theta = 0.5839 + 0.4000 X - 0.0067 X^2,    Teff = 5040 / theta       (X = BT - VT)
/// ```
///
/// `None` when the color is NaN or outside [`TYCHO_VALID_COLOR_RANGE`]. The assumptions behind the relation (dereddened
/// colour, solar metallicity, dwarfs and subgiants) are discussed at `TychoColorTemperature` in the Swift target.
pub fn tycho_temperature_kelvin(color: f64) -> Option<f64> {
    if !TYCHO_VALID_COLOR_RANGE.contains(&color) {
        return None;
    }
    let theta = 0.5839 + 0.4000 * color + -0.0067 * color * color;
    Some(5040.0 / theta)
}
