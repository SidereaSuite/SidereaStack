//! Swift: `StarCatalogLayout` and the little-endian readers of `StarCatalog.swift`. The cell grid of a star catalog: 180
//! declination bands of 1 degree, each cut into equal RA cells. The number of cells per band is stored in the file, so the
//! grid never depends on floating point details of the machine reading it.

use crate::coordinate::CatalogCoordinate;
use crate::error::CatalogError;

pub const BAND_COUNT: usize = 180;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarCatalogLayout {
    pub cells_per_band: Vec<usize>,
    /// `band_offsets[b]` is the flat index of band b's first cell; one more entry at the end for the total.
    pub band_offsets: Vec<usize>,
}

impl StarCatalogLayout {
    pub fn new(cells_per_band: Vec<usize>) -> StarCatalogLayout {
        let mut band_offsets = vec![0];
        for n in &cells_per_band {
            band_offsets.push(band_offsets[band_offsets.len() - 1] + n);
        }
        StarCatalogLayout {
            cells_per_band,
            band_offsets,
        }
    }

    pub fn cell_count(&self) -> usize {
        self.band_offsets[BAND_COUNT]
    }

    /// The layout the writer uses: cells of about 1 degree on the sky, fewer towards the poles. A cell is a rectangle in
    /// (RA, Dec), so a cell is as narrow on the sky as `cos(dec)` allows at its high-declination edge; the second bound keeps
    /// the quantisation step (cell width / 65536, scaled by `cos(dec)` at the low-declination edge) below 0.1 arcsecond,
    /// which matters in the polar bands where the first bound alone would make cells 360 degrees wide.
    pub fn standard() -> StarCatalogLayout {
        StarCatalogLayout::new(
            (0..BAND_COUNT)
                .map(|band| {
                    let lo = band as f64 - 90.0;
                    let hi = band as f64 - 89.0;
                    let farthest = lo.abs().max(hi.abs()).to_radians();
                    let nearest = lo.abs().min(hi.abs()).to_radians();
                    let by_width = (360.0 * farthest.cos()).floor() as i64;
                    let by_precision = (200.0 * nearest.cos()).ceil() as i64;
                    1.max(by_width).max(by_precision) as usize
                })
                .collect(),
        )
    }

    pub fn band(dec: f64) -> usize {
        ((dec + 90.0).floor().max(0.0) as usize).min(BAND_COUNT - 1)
    }

    /// Calls `body(band, cell, flat_index)` for every cell that can hold a star within `radius_degrees` (at most 180) of
    /// `center`: the bands the cone spans, and in each of them the RA cells of the cone's RA range. A cell is a superset test
    /// only; the caller checks the distance of each star.
    pub fn for_each_cell(
        &self,
        center: CatalogCoordinate,
        radius_degrees: f64,
        mut body: impl FnMut(usize, usize, usize),
    ) {
        let dec_lo = center.dec_degrees - radius_degrees;
        let dec_hi = center.dec_degrees + radius_degrees;
        let polar_cap = dec_lo <= -90.0 || dec_hi >= 90.0;
        let first_band = Self::band(dec_lo.max(-90.0));
        let last_band = Self::band(dec_hi.min(90.0));

        // Half width in RA of the whole cone (valid while the cone contains no pole): sin(dRA) = sin(r) / cos(dec).
        let mut half_width_ra = 180.0;
        if !polar_cap {
            let ratio = radius_degrees.to_radians().sin() / center.dec_degrees.to_radians().cos();
            if ratio < 1.0 {
                half_width_ra = ratio.asin().to_degrees() + 1e-9;
            }
        }

        for band in first_band..=last_band {
            let n = self.cells_per_band[band];
            let width = 360.0 / n as f64;
            let (first_cell, cell_span): (i64, usize) = if polar_cap || 2.0 * half_width_ra >= 360.0
            {
                (0_i64, n)
            } else {
                let lo = (center.ra_degrees - half_width_ra) / width;
                let hi = (center.ra_degrees + half_width_ra) / width;
                let first = lo.floor() as i64;
                (
                    first,
                    (n as i64).min(hi.floor() as i64 - first + 1).max(0) as usize,
                )
            };
            for k in 0..cell_span {
                let cell = (first_cell + k as i64).rem_euclid(n as i64) as usize;
                body(band, cell, self.band_offsets[band] + cell);
            }
        }
    }
}

// MARK: Little-endian helpers

pub fn le32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

pub fn le16(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

/// `count` little-endian values starting at `offset`; the caller has checked that the bytes are there.
pub fn read_u16s(data: &[u8], offset: usize, count: usize) -> Vec<u16> {
    data[offset..offset + 2 * count]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect()
}

pub fn read_i16s(data: &[u8], offset: usize, count: usize) -> Vec<i16> {
    data[offset..offset + 2 * count]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c))
        .collect()
}

pub fn read_u32s(data: &[u8], offset: usize, count: usize) -> Vec<u32> {
    data[offset..offset + 4 * count]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

/// The bytes of a column padded to a multiple of 4.
pub fn padded_len(bytes: usize) -> usize {
    (bytes + 3) & !3
}

/// The header fields every sdr catalog file starts with.
pub struct RawHeader {
    pub star_count: usize,
    pub metadata_length: usize,
    pub stored_checksum: u32,
}

/// Magic, version and the four header integers of an `.sdrstars` / `.sdrcolors` file.
pub fn read_header(
    data: &[u8],
    magic: &[u8; 8],
    supported_version: u32,
) -> Result<RawHeader, CatalogError> {
    if data.len() < 8 || &data[..8] != magic {
        return Err(CatalogError::NotACatalog);
    }
    if data.len() < HEADER_SIZE {
        return Err(CatalogError::Truncated);
    }
    let version = le32(data, 8);
    if version != supported_version {
        return Err(CatalogError::UnsupportedVersion {
            found: version,
            supported: supported_version,
        });
    }
    Ok(RawHeader {
        star_count: le32(data, 12) as usize,
        metadata_length: le32(data, 16) as usize,
        stored_checksum: le32(data, 20),
    })
}

pub const HEADER_SIZE: usize = 24;
