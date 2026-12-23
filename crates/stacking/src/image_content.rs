//! Swift: `ImageContent.swift` (`ImageContent`, `SolvedField`; SIDEREA-254). The texts of the Analyze step's "Image content" panel for
//! a solved frame: where it points, how big the field is, how it is turned, the pixel scale and the list of what is in it.
//!
//! The constellation of the centre comes from the IAU boundaries (`ConstellationCatalog`), not from the nearest catalog star, which is
//! wrong near a border.
//!
//! The texts are English with a dot as the decimal separator (localisation is SIDEREA-252); the `language_code` still picks the
//! common names of the catalogs and the constellation name ("de" gives the German ones), as in Swift.

use crate::l10n::{tr, trf};
use stack_astrometry::{
    AstrometryCatalogs, ConstellationCatalog, DeepSkyType, SkyOverlay, SkyOverlayOptions,
};
use stack_core::SkyCoordinate;
use stack_core::wcs::Wcs;

use crate::plate_solve_store::SolvedPlate;

/// One line of the panel's list: an object or a named star.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageContentRow {
    /// The overlay's id of the object (`OverlayObject::id`), or `star:` and the star's id (`OverlayStar`).
    pub id: String,
    /// "M 42 · Orionnebel", "NGC 1977", "Alnitak · ζ Ori".
    pub title: String,
    /// "Emission nebula", "Star".
    pub type_text: String,
    /// "mag 4.0"; `None` without a magnitude.
    pub magnitude_text: Option<String>,
    /// "90′ × 60′", "1.5° × 1.0°"; `None` without a size.
    pub size_text: Option<String>,
    pub is_star: bool,
}

impl ImageContentRow {
    /// The row as VoiceOver reads it.
    pub fn spoken_text(&self) -> String {
        let mut parts = vec![self.title.as_str(), self.type_text.as_str()];
        parts.extend(self.magnitude_text.as_deref());
        parts.extend(self.size_text.as_deref());
        parts.join(", ")
    }
}

/// Swift: `ImageContent`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageContent {
    /// "05h35m17.3s  −05°23′28″" (right ascension and declination of the image centre).
    pub center_text: String,
    /// "Orion (Ori)": the constellation the centre lies in, its name in the app's language and the IAU abbreviation. `None` only
    /// without boundaries.
    pub constellation_text: Option<String>,
    /// "2.1° × 1.4°".
    pub field_size_text: String,
    /// "North is up", "North is 12.4° clockwise from up".
    pub rotation_text: String,
    /// "Mirrored" for a mirror image of the sky, else `None`.
    pub mirrored_text: Option<String>,
    /// "3.2″/px".
    pub pixel_scale_text: String,
    /// What the image shows, deep-sky objects first (most prominent first), then the named stars (brightest first).
    pub rows: Vec<ImageContentRow>,
}

impl ImageContent {
    /// The image of `width` x `height` pixels with the solution `wcs` and its overlay. `language_code` names the constellation.
    pub fn new(
        wcs: &Wcs,
        width: usize,
        height: usize,
        overlay: &SkyOverlay,
        constellations: Option<&ConstellationCatalog>,
        language_code: &str,
    ) -> ImageContent {
        let center = wcs.center(width, height);
        let field = wcs.field_size(width, height);
        let mut rows: Vec<ImageContentRow> = overlay
            .objects
            .iter()
            .map(|object| ImageContentRow {
                id: object.id.clone(),
                title: object.label.clone(),
                type_text: Self::type_text(object.kind).to_string(),
                magnitude_text: object.magnitude.map(Self::magnitude_text),
                size_text: object
                    .major_axis_arcmin
                    .map(|major| Self::size_text(major, object.minor_axis_arcmin)),
                is_star: false,
            })
            .collect();
        rows.extend(overlay.stars.iter().map(|star| ImageContentRow {
            id: format!("star:{}", star.id),
            title: star.label.clone(),
            type_text: tr("Star"),
            magnitude_text: Some(Self::magnitude_text(star.magnitude)),
            size_text: None,
            is_star: true,
        }));
        ImageContent {
            center_text: Self::coordinate_text(&center),
            constellation_text: constellations
                .and_then(|catalog| catalog.constellation(center))
                .map(|constellation| {
                    format!(
                        "{} ({})",
                        constellation.name(language_code),
                        constellation.abbreviation
                    )
                }),
            field_size_text: format!("{} × {}", Self::degrees(field.0), Self::degrees(field.1)),
            rotation_text: Self::rotation_text(wcs.rotation_degrees()),
            mirrored_text: wcs.is_mirrored().then(|| tr("Mirrored")),
            pixel_scale_text: Self::pixel_scale_text(wcs.pixel_scale()),
            rows,
        }
    }

    // MARK: Texts

    /// "05h35m17.3s  −05°23′28″": the right ascension as the sky coordinate spells it, the declination with the degree, minute and
    /// second signs and a real minus.
    pub fn coordinate_text(sky: &SkyCoordinate) -> String {
        let mut declination = sky.declination_text(0).replace('-', "\u{2212}");
        declination = declination.replacen('d', "°", 1).replacen('m', "′", 1);
        if declination.ends_with('s') {
            declination.pop();
            declination.push('″');
        }
        format!("{}  {}", sky.right_ascension_text(1), declination)
    }

    /// Degrees with two decimals under 1° and one above ("0.35°", "2.1°").
    pub fn degrees(value: f64) -> String {
        if value < 1.0 {
            format!("{value:.2}°")
        } else {
            format!("{value:.1}°")
        }
    }

    pub fn rotation_text(degrees: f64) -> String {
        let rounded = (degrees.abs() * 10.0).round() / 10.0;
        if rounded <= 0.0 {
            return tr("North is up");
        }
        let number = format!("{rounded:.1}");
        // `rotation_degrees` is the turn of north against up, counterclockwise when positive.
        if degrees > 0.0 {
            trf("North is %@° counterclockwise from up", &[&number])
        } else {
            trf("North is %@° clockwise from up", &[&number])
        }
    }

    /// "3.2″/px"; two decimals under 1″, none from 10″.
    pub fn pixel_scale_text(arcseconds_per_pixel: f64) -> String {
        let text = if arcseconds_per_pixel < 1.0 {
            format!("{arcseconds_per_pixel:.2}")
        } else if arcseconds_per_pixel < 10.0 {
            format!("{arcseconds_per_pixel:.1}")
        } else {
            format!("{arcseconds_per_pixel:.0}")
        };
        format!("{text}″/px")
    }

    pub fn magnitude_text(magnitude: f64) -> String {
        trf("mag %@", &[&format!("{:.1}", magnitude)])
    }

    /// "90′ × 60′"; "1.5° × 1.0°" from an hour of arc up; one number when the object is round or only one axis is known.
    pub fn size_text(major: f64, minor: Option<f64>) -> String {
        fn angle(arcminutes: f64) -> String {
            if arcminutes >= 60.0 {
                return format!("{:.1}°", arcminutes / 60.0);
            }
            if arcminutes >= 10.0 {
                format!("{arcminutes:.0}′")
            } else {
                format!("{arcminutes:.1}′")
            }
        }
        let Some(minor) = minor.filter(|minor| (minor - major).abs() > 0.05 * major) else {
            return angle(major);
        };
        // Both axes in the unit of the bigger one, so "1.5° × 0.5°" does not read "1.5° × 30′".
        if major >= 60.0 {
            return format!("{} × {:.1}°", angle(major), minor / 60.0);
        }
        format!("{} × {}", angle(major), angle(minor))
    }

    pub fn type_text(kind: DeepSkyType) -> String {
        match kind {
            DeepSkyType::Galaxy => tr("Galaxy"),
            DeepSkyType::EmissionNebula => tr("Emission nebula"),
            DeepSkyType::ReflectionNebula => tr("Reflection nebula"),
            DeepSkyType::DarkNebula => tr("Dark nebula"),
            DeepSkyType::PlanetaryNebula => tr("Planetary nebula"),
            DeepSkyType::SupernovaRemnant => tr("Supernova remnant"),
            DeepSkyType::OpenCluster => tr("Open cluster"),
            DeepSkyType::GlobularCluster => tr("Globular cluster"),
            DeepSkyType::Other => tr("Deep-sky object"),
        }
    }
}

/// A solved frame ready to show: the solution, what is in it as overlay geometry and the panel's texts (Swift: `SolvedField`).
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedField {
    pub plate: SolvedPlate,
    pub width: usize,
    pub height: usize,
    pub overlay: SkyOverlay,
    pub content: ImageContent,
}

impl SolvedField {
    /// `language_code` decides the common names ("de" prefers the German ones).
    pub fn new(
        plate: SolvedPlate,
        width: usize,
        height: usize,
        catalogs: &AstrometryCatalogs,
        constellations: Option<&ConstellationCatalog>,
        language_code: &str,
    ) -> SolvedField {
        let overlay = SkyOverlay::make(
            &plate.wcs,
            width,
            height,
            &catalogs.deep_sky,
            &catalogs.named_stars,
            language_code,
            &SkyOverlayOptions::default(),
        );
        let content = ImageContent::new(
            &plate.wcs,
            width,
            height,
            &overlay,
            constellations,
            language_code,
        );
        SolvedField {
            plate,
            width,
            height,
            overlay,
            content,
        }
    }
}
