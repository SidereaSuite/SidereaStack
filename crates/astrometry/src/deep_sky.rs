//! Swift: `DeepSkyType`, `DeepSkyObject` and `DeepSkyCatalog`. Deep-sky objects (Messier / NGC / IC and a few well-known
//! extras) with a cone query. About 14 000 entries, so a linear scan is fast enough.

use serde::{Deserialize, Serialize};

use crate::coordinate::CatalogCoordinate;
use crate::error::CatalogError;
use crate::json_catalog::{self, CatalogSourceInfo};

/// What kind of object a deep-sky entry is. Coarse on purpose: the overlay needs a symbol, not an astronomer's taxonomy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeepSkyType {
    Galaxy,
    EmissionNebula,
    ReflectionNebula,
    DarkNebula,
    PlanetaryNebula,
    SupernovaRemnant,
    OpenCluster,
    GlobularCluster,
    Other,
}

/// A deep-sky object. The fields are declared in alphabetical order of their JSON keys: that is the order the file is
/// written in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeepSkyObject {
    /// Three-letter IAU constellation abbreviation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constellation: Option<String>,
    #[serde(rename = "decDegrees")]
    pub dec_degrees: f64,
    /// Primary catalog designation, e.g. "NGC 1976", "IC 434", "Mel 22". Unique within the catalog.
    pub designation: String,
    #[serde(
        rename = "englishName",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub english_name: Option<String>,
    #[serde(
        rename = "germanName",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub german_name: Option<String>,
    /// Visual magnitude, B magnitude if no visual one is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
    /// Major axis in arcminutes.
    #[serde(
        rename = "majorAxisArcmin",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub major_axis_arcmin: Option<f64>,
    /// Messier number when the object has one (M 42 is NGC 1976).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub messier: Option<u32>,
    /// Minor axis in arcminutes.
    #[serde(
        rename = "minorAxisArcmin",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub minor_axis_arcmin: Option<f64>,
    /// Position angle of the major axis in degrees, from north through east.
    #[serde(
        rename = "positionAngleDegrees",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub position_angle_degrees: Option<f64>,
    #[serde(rename = "raDegrees")]
    pub ra_degrees: f64,
    #[serde(rename = "type")]
    pub kind: DeepSkyType,
}

impl DeepSkyObject {
    /// An object with only the required fields; the others are set by the caller.
    pub fn new(
        designation: &str,
        kind: DeepSkyType,
        ra_degrees: f64,
        dec_degrees: f64,
    ) -> DeepSkyObject {
        DeepSkyObject {
            constellation: None,
            dec_degrees,
            designation: designation.to_string(),
            english_name: None,
            german_name: None,
            magnitude: None,
            major_axis_arcmin: None,
            messier: None,
            minor_axis_arcmin: None,
            position_angle_degrees: None,
            ra_degrees,
            kind,
        }
    }

    pub fn coordinate(&self) -> CatalogCoordinate {
        CatalogCoordinate::new(self.ra_degrees, self.dec_degrees)
    }

    /// "M 42" for Messier objects, else the primary designation.
    pub fn short_designation(&self) -> String {
        self.messier
            .map_or_else(|| self.designation.clone(), |number| format!("M {number}"))
    }

    /// The name for a UI language ("de" gets the German name where there is one); falls back to the English name and then
    /// to `short_designation`.
    pub fn display_name(&self, language_code: &str) -> String {
        if language_code == "de"
            && let Some(name) = &self.german_name
        {
            return name.clone();
        }
        self.english_name
            .clone()
            .unwrap_or_else(|| self.short_designation())
    }
}

/// Deep-sky objects with a cone query.
#[derive(Debug, Clone)]
pub struct DeepSkyCatalog {
    pub info: CatalogSourceInfo,
    pub objects: Vec<DeepSkyObject>,
}

impl DeepSkyCatalog {
    pub const SUPPORTED_FORMAT_VERSION: u32 = 1;

    pub fn new(objects: Vec<DeepSkyObject>, info: CatalogSourceInfo) -> DeepSkyCatalog {
        DeepSkyCatalog { info, objects }
    }

    pub fn from_bytes(data: &[u8]) -> Result<DeepSkyCatalog, CatalogError> {
        let (objects, info) = json_catalog::decode(data, Self::SUPPORTED_FORMAT_VERSION)?;
        Ok(DeepSkyCatalog::new(objects, info))
    }

    /// The JSON file image (compact, sorted keys, objects sorted by designation).
    pub fn encoded(&self) -> Vec<u8> {
        let mut objects = self.objects.clone();
        objects.sort_by(|a, b| a.designation.cmp(&b.designation));
        json_catalog::encode(objects, &self.info, Self::SUPPORTED_FORMAT_VERSION)
    }

    /// Objects whose centre lies within `radius_degrees` of `center`.
    pub fn objects_in_cone(
        &self,
        center: CatalogCoordinate,
        radius_degrees: f64,
    ) -> Vec<&DeepSkyObject> {
        self.objects
            .iter()
            .filter(|object| object.coordinate().separation(&center) <= radius_degrees)
            .collect()
    }

    /// The object with this designation ("NGC 1976", "M 42", "m42", "NGC1976"), if any.
    pub fn object_named(&self, name: &str) -> Option<&DeepSkyObject> {
        let key = normalized(name);
        self.objects.iter().find(|object| {
            normalized(&object.designation) == key || normalized(&object.short_designation()) == key
        })
    }
}

fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect()
}
