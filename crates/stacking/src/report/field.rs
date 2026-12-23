//! Swift: `FrameReportField` (SIDEREA-115). What the frame report says about the sky the stack shows: a summary of the plate solution
//! of the stack's reference frame, kept in the record so the report can be made long after the run. The names of the main objects are
//! stored in English and German; the report picks the one of its language (English only for now, SIDEREA-252).
//!
//! The catalogs are not bundled into this crate: the objects come from the [`AstrometryCatalogs`] the caller loaded (a run loads them
//! from `Configuration::catalog_directory`); without them the field is described without objects, as in Swift when the bundled files
//! cannot be loaded.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use stack_astrometry::{AstrometryCatalogs, DeepSkyType, SkyOverlay, SkyOverlayOptions};
use stack_core::SkyCoordinate;

use crate::mosaic::reference_world::ReferenceWorld;
use crate::stacking_pipeline::StackedResult;

/// An object the field shows: a deep-sky object or a named star.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameReportObject {
    /// The catalog designation ("NGC 1976"), or "star:" and the star's id.
    pub id: String,
    /// "M 42 · Orion Nebula", "Alnitak · ζ Ori".
    pub name_english: String,
    /// "M 42 · Orionnebel".
    pub name_german: String,
    /// The deep-sky type's raw value ("emissionNebula"), or "star".
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameReportField {
    /// The centre of the image in degrees (J2000).
    pub center_right_ascension: f64,
    pub center_declination: f64,
    /// The angular size along the middle row and the middle column, in degrees.
    pub width_degrees: f64,
    pub height_degrees: f64,
    /// Arcseconds per pixel.
    pub pixel_scale: f64,
    /// North against up in degrees, counterclockwise when positive.
    pub rotation_degrees: f64,
    pub is_mirrored: bool,
    /// The file name of the reference frame the solution comes from.
    pub solved_from: String,
    /// The most prominent objects, at most [`FrameReportField::MAXIMUM_OBJECTS`], deep-sky objects first.
    pub objects: Vec<FrameReportObject>,
}

impl FrameReportField {
    /// The summary of the solution `world` for a stack of `width` x `height` pixels. The objects come from `catalogs`; without them
    /// the field is described without objects (Swift: `init(world:width:height:catalogs:)`).
    pub fn new(
        world: &ReferenceWorld,
        width: usize,
        height: usize,
        catalogs: Option<&AstrometryCatalogs>,
    ) -> FrameReportField {
        let wcs = &world.wcs;
        let center = wcs.center(width, height);
        let size = wcs.field_size(width, height);
        let mut objects: Vec<FrameReportObject> = Vec::new();
        if let Some(catalogs) = catalogs {
            let overlay = |language: &str| {
                SkyOverlay::make(
                    wcs,
                    width,
                    height,
                    &catalogs.deep_sky,
                    &catalogs.named_stars,
                    language,
                    &SkyOverlayOptions::default(),
                )
            };
            let (english, german) = (overlay("en"), overlay("de"));
            // The first label of an id wins, as in Swift's `uniquingKeysWith`.
            let mut german_labels: BTreeMap<&str, &str> = BTreeMap::new();
            for object in &german.objects {
                german_labels
                    .entry(object.id.as_str())
                    .or_insert(object.label.as_str());
            }
            let mut german_stars: BTreeMap<&str, &str> = BTreeMap::new();
            for star in &german.stars {
                german_stars
                    .entry(star.id.as_str())
                    .or_insert(star.label.as_str());
            }
            // The overlay lists the most prominent first.
            for object in english.objects.iter().take(Self::MAXIMUM_OBJECTS) {
                objects.push(FrameReportObject {
                    id: object.id.clone(),
                    name_english: object.label.clone(),
                    name_german: german_labels
                        .get(object.id.as_str())
                        .map_or_else(|| object.label.clone(), |label| (*label).to_string()),
                    kind: deep_sky_type_text(object.kind).to_string(),
                    magnitude: object.magnitude,
                });
            }
            let room = Self::MAXIMUM_OBJECTS.saturating_sub(objects.len());
            for star in english.stars.iter().take(room) {
                objects.push(FrameReportObject {
                    id: format!("star:{}", star.id),
                    name_english: star.label.clone(),
                    name_german: german_stars
                        .get(star.id.as_str())
                        .map_or_else(|| star.label.clone(), |label| (*label).to_string()),
                    kind: Self::STAR_TYPE.to_string(),
                    magnitude: Some(star.magnitude),
                });
            }
        }
        FrameReportField {
            center_right_ascension: center.ra,
            center_declination: center.dec,
            width_degrees: size.0,
            height_degrees: size.1,
            pixel_scale: wcs.pixel_scale(),
            rotation_degrees: wcs.rotation_degrees(),
            is_mirrored: wcs.is_mirrored(),
            solved_from: world
                .frame
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            objects,
        }
    }

    /// The summary of the world coordinates a stack carries; `None` for a stack without them (Swift: `init?(result:)`).
    pub fn of_result(
        result: &StackedResult,
        catalogs: Option<&AstrometryCatalogs>,
    ) -> Option<FrameReportField> {
        let world = result.world.as_ref()?;
        Some(FrameReportField::new(
            world,
            result.image().width(),
            result.image().height(),
            catalogs,
        ))
    }

    /// How many objects the report names.
    pub const MAXIMUM_OBJECTS: usize = 5;
    pub const STAR_TYPE: &'static str = "star";

    /// "05h35m17.3s  −05°23′28″": the right ascension as the sky coordinate spells it, the declination with the degree, minute and second
    /// signs and a real minus (Swift: `ImageContent.coordinateText`).
    pub fn center_text(&self) -> String {
        let sky = SkyCoordinate::new(self.center_right_ascension, self.center_declination);
        let mut declination = sky.declination_text(0).replace('-', "\u{2212}");
        declination = declination.replacen('d', "°", 1).replacen('m', "′", 1);
        if declination.ends_with('s') {
            declination.pop();
            declination.push('″');
        }
        format!("{}  {declination}", sky.right_ascension_text(1))
    }

    /// The name of an object in the report's language: the German one for "de", else the English one.
    pub fn name_of<'a>(&self, object: &'a FrameReportObject, language_code: &str) -> &'a str {
        if language_code == "de" {
            &object.name_german
        } else {
            &object.name_english
        }
    }
}

/// Degrees with two decimals under 1° and one above ("0.35°", "2.1°") (Swift: `ImageContent.degrees`).
pub fn degrees_text(value: f64) -> String {
    if value < 1.0 {
        format!("{value:.2}°")
    } else {
        format!("{value:.1}°")
    }
}

/// "3.2″/px"; two decimals under 1″, none from 10″ (Swift: `ImageContent.pixelScaleText`).
pub fn pixel_scale_text(arcseconds_per_pixel: f64) -> String {
    let digits = if arcseconds_per_pixel < 1.0 {
        2
    } else if arcseconds_per_pixel < 10.0 {
        1
    } else {
        0
    };
    format!("{arcseconds_per_pixel:.digits$}″/px")
}

/// `DeepSkyType.rawValue`, as the record stores it.
fn deep_sky_type_text(kind: DeepSkyType) -> &'static str {
    match kind {
        DeepSkyType::Galaxy => "galaxy",
        DeepSkyType::EmissionNebula => "emissionNebula",
        DeepSkyType::ReflectionNebula => "reflectionNebula",
        DeepSkyType::DarkNebula => "darkNebula",
        DeepSkyType::PlanetaryNebula => "planetaryNebula",
        DeepSkyType::SupernovaRemnant => "supernovaRemnant",
        DeepSkyType::OpenCluster => "openCluster",
        DeepSkyType::GlobularCluster => "globularCluster",
        DeepSkyType::Other => "other",
    }
}
