//! Swift: `Constellation` and `ConstellationCatalog`. Which constellation a position lies in, from the IAU boundaries.
//!
//! The boundaries are Delporte's (1930, *Delimitation scientifique des constellations*), which the IAU adopted, as Roman
//! (1987, PASP 99, 695, "Identification of a constellation from a position", CDS VI/42) arranged them for a quick lookup:
//! 357 rows of *lower right ascension, upper right ascension, lower declination, constellation* in equinox B1875, sorted by
//! declination from the north pole down and, within one declination, by right ascension. A point is in the constellation
//! of the first row whose declination limit it has reached and whose right ascension range holds it (lower limit
//! included, upper excluded). A position at another equinox is precessed to B1875 first.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;
use stack_core::SkyCoordinate;

use crate::catalogs::{read_file, resource_name};
use crate::error::CatalogError;
use crate::precession::{B1875_JULIAN_DAY, J2000_JULIAN_DAY, precess};

/// One of the 88 IAU constellations.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Constellation {
    /// The IAU three-letter abbreviation: "Ori", "UMa".
    pub abbreviation: String,
    pub english_name: String,
    pub german_name: String,
}

impl Constellation {
    /// The name in the app's language: "de" gives the German one, every other language the English one.
    pub fn name(&self, language_code: &str) -> &str {
        if language_code == "de" {
            &self.german_name
        } else {
            &self.english_name
        }
    }
}

#[derive(Deserialize)]
struct NameEntry {
    abbreviation: String,
    en: String,
    de: String,
}

#[derive(Deserialize)]
struct NameFile {
    constellations: Vec<NameEntry>,
}

struct Row {
    ra_low: f64,
    ra_up: f64,
    dec_low: f64,
    constellation: usize,
}

pub struct ConstellationCatalog {
    rows: Vec<Row>,
    constellations: Vec<Constellation>,
}

impl ConstellationCatalog {
    /// - `boundaries`: Roman's table, one row per line: right ascension limits in hours, declination limit in degrees,
    ///   abbreviation.
    /// - `names`: JSON `{"constellations": [{"abbreviation", "en", "de"}]}`.
    ///
    /// Fails with `CatalogError::Malformed` for a row that is not four fields, a constellation without a name, or a table
    /// that does not reach the south pole.
    pub fn new(boundaries: &str, names: &[u8]) -> Result<ConstellationCatalog, CatalogError> {
        let file: NameFile = serde_json::from_slice(names)
            .map_err(|_| CatalogError::Malformed("unreadable constellation names".to_string()))?;
        let constellations: Vec<Constellation> = file
            .constellations
            .into_iter()
            .map(|entry| Constellation {
                abbreviation: entry.abbreviation,
                english_name: entry.en,
                german_name: entry.de,
            })
            .collect();
        let index_by_abbreviation: HashMap<&str, usize> = constellations
            .iter()
            .enumerate()
            .map(|(index, constellation)| (constellation.abbreviation.as_str(), index))
            .collect();

        let mut rows = Vec::new();
        for line in boundaries.lines() {
            let fields: Vec<&str> = line.split([' ', '\t']).filter(|f| !f.is_empty()).collect();
            if fields.is_empty() {
                continue;
            }
            let numbers = (fields.len() == 4)
                .then(|| {
                    Some((
                        fields[0].parse::<f64>().ok()?,
                        fields[1].parse::<f64>().ok()?,
                        fields[2].parse::<f64>().ok()?,
                    ))
                })
                .flatten();
            let Some((ra_low, ra_up, dec_low)) = numbers else {
                return Err(CatalogError::Malformed(format!(
                    "constellation boundary row \"{line}\""
                )));
            };
            let Some(&constellation) = index_by_abbreviation.get(fields[3]) else {
                return Err(CatalogError::Malformed(format!(
                    "constellation \"{}\" has no name",
                    fields[3]
                )));
            };
            rows.push(Row {
                ra_low,
                ra_up,
                dec_low,
                constellation,
            });
        }
        // The last row of the table is the one that catches everything south of the other limits.
        if !rows
            .iter()
            .any(|row| row.ra_low == 0.0 && row.ra_up == 24.0 && row.dec_low <= -90.0)
        {
            return Err(CatalogError::Malformed(
                "the constellation boundaries do not reach the south pole".to_string(),
            ));
        }
        Ok(ConstellationCatalog {
            rows,
            constellations,
        })
    }

    /// Reads the bundled boundary table and the names from `directory` (the catalog resource folder).
    pub fn load_dir(directory: impl AsRef<Path>) -> Result<ConstellationCatalog, CatalogError> {
        let directory = directory.as_ref();
        let boundaries = read_file(&directory.join(resource_name::CONSTELLATION_BOUNDARIES))?;
        let names = read_file(&directory.join(resource_name::CONSTELLATION_NAMES))?;
        ConstellationCatalog::new(&String::from_utf8_lossy(&boundaries), &names)
    }

    /// The constellation `sky` lies in, J2000 coordinates.
    pub fn constellation(&self, sky: SkyCoordinate) -> Option<&Constellation> {
        self.constellation_at_equinox(sky, J2000_JULIAN_DAY)
    }

    /// The constellation `sky` lies in. `equinox_julian_day` is the equinox of the coordinates.
    pub fn constellation_at_equinox(
        &self,
        sky: SkyCoordinate,
        equinox_julian_day: f64,
    ) -> Option<&Constellation> {
        let point = precess(sky, equinox_julian_day, B1875_JULIAN_DAY);
        let hours = point.ra / 15.0;
        self.rows
            .iter()
            .find(|row| point.dec >= row.dec_low && hours >= row.ra_low && hours < row.ra_up)
            .map(|row| &self.constellations[row.constellation])
    }
}
