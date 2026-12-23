//! Swift: `NamedStar` and `NamedStarCatalog`. The IAU-named stars (a few hundred), positions J2000.

use serde::{Deserialize, Serialize};

use crate::coordinate::CatalogCoordinate;
use crate::error::CatalogError;
use crate::json_catalog::{self, CatalogSourceInfo};

/// A star with an official IAU name (WGSN), for labels in the sky overlay. The fields are declared in alphabetical order
/// of their JSON keys: that is the order the file is written in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedStar {
    /// Another catalog identifier as the IAU list gives it, e.g. "HR 2491" or "HD 168746".
    #[serde(rename = "catalogID", default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    /// Three-letter IAU constellation abbreviation.
    pub constellation: String,
    #[serde(rename = "decDegrees")]
    pub dec_degrees: f64,
    /// Bayer or Flamsteed designation with the constellation, e.g. "α CMa" or "80 UMa"; `None` when the star has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub designation: Option<String>,
    /// Common German name where one exists and differs ("Polarstern").
    #[serde(
        rename = "germanName",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub german_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hipparcos: Option<u32>,
    /// Visual magnitude as listed by the IAU (some exoplanet hosts have a G or other band value).
    pub magnitude: f64,
    /// The IAU proper name, e.g. "Sirius", with diacritics.
    pub name: String,
    #[serde(rename = "raDegrees")]
    pub ra_degrees: f64,
}

impl NamedStar {
    pub fn coordinate(&self) -> CatalogCoordinate {
        CatalogCoordinate::new(self.ra_degrees, self.dec_degrees)
    }

    pub fn display_name(&self, language_code: &str) -> String {
        if language_code == "de" {
            self.german_name
                .clone()
                .unwrap_or_else(|| self.name.clone())
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug, Clone)]
pub struct NamedStarCatalog {
    pub info: CatalogSourceInfo,
    pub stars: Vec<NamedStar>,
}

impl NamedStarCatalog {
    pub const SUPPORTED_FORMAT_VERSION: u32 = 1;

    pub fn new(stars: Vec<NamedStar>, info: CatalogSourceInfo) -> NamedStarCatalog {
        NamedStarCatalog { info, stars }
    }

    pub fn from_bytes(data: &[u8]) -> Result<NamedStarCatalog, CatalogError> {
        let (stars, info) = json_catalog::decode(data, Self::SUPPORTED_FORMAT_VERSION)?;
        Ok(NamedStarCatalog::new(stars, info))
    }

    /// The JSON file image (compact, sorted keys, stars sorted by name).
    pub fn encoded(&self) -> Vec<u8> {
        let mut stars = self.stars.clone();
        stars.sort_by(|a, b| a.name.cmp(&b.name));
        json_catalog::encode(stars, &self.info, Self::SUPPORTED_FORMAT_VERSION)
    }

    pub fn stars_in_cone(&self, center: CatalogCoordinate, radius_degrees: f64) -> Vec<&NamedStar> {
        self.stars
            .iter()
            .filter(|star| star.coordinate().separation(&center) <= radius_degrees)
            .collect()
    }

    /// The star with this IAU name, ignoring case ("sirius").
    pub fn star_named(&self, name: &str) -> Option<&NamedStar> {
        let key = name.to_lowercase();
        self.stars
            .iter()
            .find(|star| star.name.to_lowercase() == key)
    }
}
