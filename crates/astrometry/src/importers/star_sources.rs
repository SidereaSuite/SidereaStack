//! Swift: `StarSources.swift`. Source adapters for the star catalog build: every one turns some file format into
//! `(ra, dec, magnitude)`. To use another source, convert it to the neutral CSV or add a case here; the runtime only knows the
//! binary format.

use std::fmt;
use std::ops::Range;
use std::path::Path;

use super::ascii;
use super::text_lines;
use crate::star_catalog::{CatalogStar, StarCatalogInfo};

/// What an importer found in a source: the stars it kept and why it dropped the others.
#[derive(Debug, Clone)]
pub struct StarImportResult {
    pub stars: Vec<CatalogStar>,
    /// Rows read from the source.
    pub rows_read: usize,
    pub skipped_no_position: usize,
    pub skipped_no_magnitude: usize,
    pub skipped_too_faint: usize,
    /// Suggested header values for a catalog built from this source.
    pub info: StarCatalogInfo,
}

impl StarImportResult {
    fn new(info: StarCatalogInfo) -> StarImportResult {
        StarImportResult {
            stars: Vec::new(),
            rows_read: 0,
            skipped_no_position: 0,
            skipped_no_magnitude: 0,
            skipped_too_faint: 0,
            info,
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "{} rows read, {} kept, {} fainter than the limit, {} without a usable magnitude, {} without a position",
            self.rows_read,
            self.stars.len(),
            self.skipped_too_faint,
            self.skipped_no_magnitude,
            self.skipped_no_position
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StarImportError {
    MissingFile(String),
    MissingColumn(String),
    Io { path: String, message: String },
}

impl fmt::Display for StarImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StarImportError::MissingFile(name) => write!(f, "Input file not found: {name}"),
            StarImportError::MissingColumn(name) => {
                write!(f, "Column {name} not found in the CSV header")
            }
            StarImportError::Io { path, message } => write!(f, "Cannot read {path}: {message}"),
        }
    }
}

impl std::error::Error for StarImportError {}

fn io_error(path: &Path, error: &std::io::Error) -> StarImportError {
    StarImportError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarSource {
    /// `ra_deg,dec_deg,mag` with a header line; any source can be converted to this.
    NeutralCsv,
    /// Tycho-2 as distributed by CDS (I/259): a folder with `catalog.dat` and `suppl_1.dat`.
    Tycho2,
    /// A CSV from the Gaia archive with the columns `ra`, `dec`, `phot_g_mean_mag`.
    GaiaCsv,
}

impl StarSource {
    pub const ALL: [StarSource; 3] = [
        StarSource::NeutralCsv,
        StarSource::Tycho2,
        StarSource::GaiaCsv,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StarSource::NeutralCsv => "neutral-csv",
            StarSource::Tycho2 => "tycho2",
            StarSource::GaiaCsv => "gaia-csv",
        }
    }

    pub fn from_name(name: &str) -> Option<StarSource> {
        StarSource::ALL
            .into_iter()
            .find(|source| source.name() == name)
    }

    pub fn load(
        self,
        input: &Path,
        magnitude_limit: f64,
    ) -> Result<StarImportResult, StarImportError> {
        let read =
            |path: &Path| std::fs::read_to_string(path).map_err(|error| io_error(path, &error));
        match self {
            StarSource::NeutralCsv => NeutralCsvSource::parse(&read(input)?, magnitude_limit),
            StarSource::Tycho2 => Tycho2Source::load(input, magnitude_limit),
            StarSource::GaiaCsv => GaiaCsvSource::parse(&read(input)?, magnitude_limit),
        }
    }
}

// MARK: CSV sources

/// Index of the first of `names` found in the comma separated header line.
fn column(names: &[&str], header: &[&str]) -> Option<usize> {
    names.iter().find_map(|name| {
        header
            .iter()
            .position(|field| field.trim().to_lowercase() == *name)
    })
}

fn csv_columns(
    header: &[&str],
    ra: &[&str],
    dec: &[&str],
    mag: &[&str],
) -> Result<(usize, usize, usize), StarImportError> {
    let find = |names: &[&str]| {
        column(names, header).ok_or_else(|| StarImportError::MissingColumn(names[0].to_string()))
    };
    Ok((find(ra)?, find(dec)?, find(mag)?))
}

/// `ra_deg,dec_deg,mag`, `#` starts a comment line. Positions are taken as epoch J2000 unless the caller changes
/// `info.epoch`.
pub struct NeutralCsvSource;

impl NeutralCsvSource {
    pub fn parse(text: &str, magnitude_limit: f64) -> Result<StarImportResult, StarImportError> {
        let mut result = StarImportResult::new(StarCatalogInfo {
            source_name: "Neutral CSV".to_string(),
            source_url: String::new(),
            citation: String::new(),
            license: String::new(),
            epoch: 2000.0,
            magnitude_limit,
        });
        let mut columns: Option<(usize, usize, usize)> = None;
        for raw_line in text_lines(text) {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split(',').collect();
            let Some((ra_column, dec_column, mag_column)) = columns else {
                columns = Some(csv_columns(
                    &fields,
                    &["ra_deg", "ra"],
                    &["dec_deg", "dec"],
                    &["mag"],
                )?);
                continue;
            };
            result.rows_read += 1;
            if fields.len() <= ra_column.max(dec_column).max(mag_column) {
                result.skipped_no_position += 1;
                continue;
            }
            let (Ok(ra), Ok(dec)) = (
                fields[ra_column].trim().parse::<f64>(),
                fields[dec_column].trim().parse::<f64>(),
            ) else {
                result.skipped_no_position += 1;
                continue;
            };
            let Ok(mag) = fields[mag_column].trim().parse::<f64>() else {
                result.skipped_no_magnitude += 1;
                continue;
            };
            if mag > magnitude_limit {
                result.skipped_too_faint += 1;
                continue;
            }
            result.stars.push(CatalogStar {
                ra_degrees: ra,
                dec_degrees: dec,
                magnitude: mag,
            });
        }
        Ok(result)
    }
}

/// Gaia archive CSV (TAP `FORMAT=csv`): `ra`, `dec` and `phot_g_mean_mag` columns, positions at epoch 2016.0 (no proper
/// motion applied).
pub struct GaiaCsvSource;

impl GaiaCsvSource {
    pub fn parse(text: &str, magnitude_limit: f64) -> Result<StarImportResult, StarImportError> {
        let mut result = StarImportResult::new(StarCatalogInfo {
            source_name: "Gaia DR3".to_string(),
            source_url: "https://gea.esac.esa.int/archive/".to_string(),
            citation: "Gaia Collaboration, Vallenari et al. 2023, A&A 674, A1; Gaia Collaboration, Prusti et al. 2016, A&A 595, A1".to_string(),
            license: "ESA/Gaia/DPAC, free to use with the acknowledgement 'This work has made use of data from the European Space Agency (ESA) mission Gaia, processed by the Gaia Data Processing and Analysis Consortium (DPAC)'".to_string(),
            epoch: 2016.0,
            magnitude_limit,
        });
        let mut columns: Option<(usize, usize, usize)> = None;
        for raw_line in text_lines(text) {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split(',').collect();
            let Some((ra_column, dec_column, mag_column)) = columns else {
                columns = Some(csv_columns(
                    &fields,
                    &["ra"],
                    &["dec"],
                    &["phot_g_mean_mag"],
                )?);
                continue;
            };
            result.rows_read += 1;
            if fields.len() <= ra_column.max(dec_column).max(mag_column) {
                result.skipped_no_position += 1;
                continue;
            }
            let (Ok(ra), Ok(dec)) = (
                fields[ra_column].parse::<f64>(),
                fields[dec_column].parse::<f64>(),
            ) else {
                result.skipped_no_position += 1;
                continue;
            };
            let Ok(mag) = fields[mag_column].parse::<f64>() else {
                result.skipped_no_magnitude += 1;
                continue;
            };
            if mag > magnitude_limit {
                result.skipped_too_faint += 1;
                continue;
            }
            result.stars.push(CatalogStar {
                ra_degrees: ra,
                dec_degrees: dec,
                magnitude: mag,
            });
        }
        Ok(result)
    }
}

// MARK: Tycho-2

/// Which of the two Tycho-2 files a line comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tycho2Layout {
    Main,
    Supplement,
}

/// Epoch of the supplement's positions; the main catalog's mean positions are at J2000 already.
const SUPPLEMENT_EPOCH: f64 = 1991.25;

impl Tycho2Layout {
    const RA_FIELD: usize = 2;
    const DEC_FIELD: usize = 3;

    fn bt_field(self) -> usize {
        if self == Tycho2Layout::Main { 17 } else { 11 }
    }
    fn vt_field(self) -> usize {
        if self == Tycho2Layout::Main { 19 } else { 13 }
    }
    fn field_count(self) -> usize {
        if self == Tycho2Layout::Main { 26 } else { 14 }
    }
}

/// Outcome of one line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tycho2LineResult {
    Star(CatalogStar),
    NoPosition,
    NoMagnitude,
    Malformed,
}

/// What one line says, with the position at J2000: BT and VT as the catalog gives them (either may be missing).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tycho2Row {
    pub ra_degrees: f64,
    pub dec_degrees: f64,
    pub bt: Option<f64>,
    pub vt: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Tycho2RowResult {
    Row(Tycho2Row),
    NoPosition,
    Malformed,
}

/// Tycho-2 (Hog et al. 2000, A&A 355, L27), CDS catalog I/259, as the original fixed-format `|`-separated files.
///
/// Fields are cut at `|` (the ReadMe's byte columns line up with the separators), counted from 0:
///
/// `catalog.dat`: 0 TYC1 TYC2 TYC3, 1 pflag (`X` = no mean position), 2 mean RA (deg, ICRS, epoch J2000.0), 3 mean Dec,
/// 17 BT, 19 VT, 24 observed RA, 25 observed Dec.
///
/// `suppl_1.dat` (Hipparcos and Tycho-1 stars missing from the main catalog): 0 TYC, 1 flag (`H` Hipparcos, `T` Tycho-1),
/// 2 RA (deg), 3 Dec, 4 pmRA*cos(dec), 5 pmDE (mas/yr), 11 BT, 13 VT. Despite the ReadMe's "J2000" the positions of the `H`
/// rows are the Hipparcos positions at epoch J1991.25 (checked against the IAU star list: Sirius sits 11 arcseconds off at
/// J2000), so they are moved to J2000.0 with the proper motion of the row. Tycho-1 rows (`T`) have no proper motion and keep
/// their observed position (epoch about 1991); those stars are faint and their proper motions mostly small.
///
/// `suppl_2.dat` holds Tycho-1 detections that Tycho-2 rejected as probably spurious; it is not read.
///
/// Magnitude: V = VT - 0.090 (BT - VT) when both are given (ReadMe, "Johnson V"), VT alone when BT is missing. A star with
/// only BT has no usable magnitude and is skipped.
pub struct Tycho2Source;

impl Tycho2Source {
    /// V from VT and BT (ReadMe, "Johnson V"): V = VT - 0.090 (BT - VT); VT alone when BT is missing, `None` without VT.
    pub fn visual_magnitude(bt: Option<f64>, vt: Option<f64>) -> Option<f64> {
        let vt = vt?;
        let Some(bt) = bt else { return Some(vt) };
        Some(vt - 0.090 * (bt - vt))
    }

    pub fn parse_line(line: &str, layout: Tycho2Layout) -> Tycho2LineResult {
        let mut fields = Vec::new();
        Tycho2Source::parse(line.as_bytes(), layout, &mut fields)
    }

    pub(crate) fn parse(
        line: &[u8],
        layout: Tycho2Layout,
        fields: &mut Vec<Range<usize>>,
    ) -> Tycho2LineResult {
        match Tycho2Source::parse_row(line, layout, fields) {
            Tycho2RowResult::Malformed => Tycho2LineResult::Malformed,
            Tycho2RowResult::NoPosition => Tycho2LineResult::NoPosition,
            Tycho2RowResult::Row(row) => match Tycho2Source::visual_magnitude(row.bt, row.vt) {
                None => Tycho2LineResult::NoMagnitude,
                Some(magnitude) => Tycho2LineResult::Star(CatalogStar {
                    ra_degrees: row.ra_degrees,
                    dec_degrees: row.dec_degrees,
                    magnitude,
                }),
            },
        }
    }

    /// Cuts a line into position (moved to J2000) and BT, VT; the star adapter and the color adapter share it.
    pub(crate) fn parse_row(
        line: &[u8],
        layout: Tycho2Layout,
        fields: &mut Vec<Range<usize>>,
    ) -> Tycho2RowResult {
        ascii::split(line, b'|', fields);
        if fields.len() < layout.field_count() {
            return Tycho2RowResult::Malformed;
        }
        let mut ra = ascii::decimal(line, &fields[Tycho2Layout::RA_FIELD]);
        let mut dec = ascii::decimal(line, &fields[Tycho2Layout::DEC_FIELD]);
        if (ra.is_none() || dec.is_none()) && layout == Tycho2Layout::Main {
            // No mean position (flag X): the observed position is the best there is.
            ra = ascii::decimal(line, &fields[24]);
            dec = ascii::decimal(line, &fields[25]);
        }
        let (Some(mut ra), Some(mut dec)) = (ra, dec) else {
            return Tycho2RowResult::NoPosition;
        };
        if !((0.0..360.0).contains(&ra) && (-90.0..=90.0).contains(&dec)) {
            return Tycho2RowResult::NoPosition;
        }
        if layout == Tycho2Layout::Supplement
            && let (Some(pm_ra), Some(pm_de)) = (
                ascii::decimal(line, &fields[4]),
                ascii::decimal(line, &fields[5]),
            )
        {
            let years = 2000.0 - SUPPLEMENT_EPOCH;
            dec += pm_de * years / 3_600_000.0;
            ra += pm_ra * years / 3_600_000.0 / dec.to_radians().cos().max(0.01);
            if ra < 0.0 {
                ra += 360.0;
            } else if ra >= 360.0 {
                ra -= 360.0;
            }
        }
        Tycho2RowResult::Row(Tycho2Row {
            ra_degrees: ra,
            dec_degrees: dec,
            bt: ascii::decimal(line, &fields[layout.bt_field()]),
            vt: ascii::decimal(line, &fields[layout.vt_field()]),
        })
    }

    pub fn load(
        directory: &Path,
        magnitude_limit: f64,
    ) -> Result<StarImportResult, StarImportError> {
        let mut result = StarImportResult::new(StarCatalogInfo {
            source_name: "Tycho-2".to_string(),
            source_url: "https://cdsarc.cds.unistra.fr/viz-bin/cat/I/259".to_string(),
            citation: "Høg, Fabricius, Makarov, Urban, Corbin, Wycoff, Bastian, Schwekendiek, Wicenec 2000, A&A 355, L27".to_string(),
            license: "Tycho-2 data are provided by CDS and ESA/Hipparcos; free to use with the citation of Høg et al. (2000)".to_string(),
            epoch: 2000.0,
            magnitude_limit,
        });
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
                match Tycho2Source::parse(line, layout, &mut fields) {
                    Tycho2LineResult::Star(star) => {
                        if star.magnitude <= magnitude_limit {
                            result.stars.push(star);
                        } else {
                            result.skipped_too_faint += 1;
                        }
                    }
                    Tycho2LineResult::NoPosition | Tycho2LineResult::Malformed => {
                        result.skipped_no_position += 1;
                    }
                    Tycho2LineResult::NoMagnitude => result.skipped_no_magnitude += 1,
                }
            })
            .map_err(|error| io_error(&path, &error))?;
        }
        Ok(result)
    }
}
