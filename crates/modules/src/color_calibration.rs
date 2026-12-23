//! Swift: `ColorCalibrationModule`.
// `!(a > b)` is not `a <= b` for NaN: pixels without data (NaN) must fail every test the way they do in Swift.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::l10n::{tr, trf};
use stack_core::{
    ApertureMeasurement, CatalogFitError, CatalogFitStar, CatalogStarColorProvider,
    CatalogStarColorRegistry, ChannelResponse, ImageBuffer, ModuleCategory, ModuleError,
    ParameterDescriptor, ParameterOption, ParameterValue, ParameterValues, ProcessingModule,
    SkyCoordinate, SpectralCurve, StarColorModel, StarColorRatios, StarDetector,
    fit_catalog_colors, median, wcs::PixelPoint,
};

use crate::spectral_curve_library::SpectralCurveLibrary;

const MODE: &str = "mode";
const CAMERA: &str = "camera";
const FILTER: &str = "filter";
const OWN_CURVE: &str = "ownCurve";
const RED: &str = "red";
const GREEN: &str = "green";
const BLUE: &str = "blue";

/// Option ids that are not entries of the spectral curve library.
const GENERIC_CAMERA: &str = "generic-rgb";
const NO_FILTER: &str = "none";

const AUTOMATIC: &str = "automatic";
const STARS: &str = "stars";
const MANUAL: &str = "manual";
const CATALOG: &str = "catalog";

/// A pixel at or above this value in any channel makes a star unusable: the sensor or the data format clips there.
pub const SATURATION_LEVEL: f32 = 0.95;
/// Fewest usable stars Stars mode accepts; fewer give an estimate that one odd star can decide.
pub const MINIMUM_USABLE_STARS: usize = 5;
/// Aperture radius in units of the FWHM of the star: a Gaussian holds all but 10^-5 of its light within 2 * FWHM.
const APERTURE_IN_FWHM: f64 = 2.0;
/// The background ring starts this far outside the aperture and is this wide, in pixels.
const RING_GAP: f64 = 2.0;
const RING_WIDTH: f64 = 4.0;

/// A catalog star counts as the same star when it lies within this many pixels of the measured one.
pub const CATALOG_MATCH_RADIUS: f64 = 2.0;

/// A star of the image that can be used for the color estimate, measured in all channels.
#[derive(Debug, Clone, PartialEq)]
pub struct UsableStar {
    /// 0-based pixel coordinates, the center of a pixel on integers.
    pub x: f64,
    pub y: f64,
    pub measurement: ApertureMeasurement,
}

/// Where the Catalog mode gets its stars.
enum ProviderSource {
    /// The provider in [`CatalogStarColorRegistry::shared`] at the time the module is applied.
    Registry,
    /// What the caller gave; `None` means no catalog colors, whatever the registry holds.
    Given(Option<CatalogStarColorProvider>),
}

impl ProviderSource {
    fn provider(&self) -> Option<CatalogStarColorProvider> {
        match self {
            ProviderSource::Registry => CatalogStarColorRegistry::shared().provider(),
            ProviderSource::Given(provider) => provider.clone(),
        }
    }
}

/// White balance on linear data: multiplies the red, green and blue channel by one factor each so that stars come out
/// neutral. In the **Stars** mode the factors are measured on the image, in the **Catalog** mode they come from the known
/// colors of catalog stars, in the **Manual** mode they are set by hand; **Automatic** uses the catalog when it can and
/// the stars otherwise.
///
/// **Stars.** The average star of a star field is close to white: the light of many stars of all spectral types adds up
/// to a spectrum without a dominant color. Any color cast of the optics, the filter, the sensor or the sky therefore
/// shows up as the color of the average star. The stars are found with `StarDetector` on the mean of the channels,
/// measured in every channel with aperture photometry (the sum within a circle of 2 FWHM around the star minus the median
/// of a ring around it, so the sky level and any tint of it drop out per channel), stars with a pixel at or above
/// [`SATURATION_LEVEL`], too close to the border or to pixels without data, or without positive flux in some channel are
/// left out, and the per-star ratios R/G and B/G are combined by their **median**. The factors are `1 / median(R/G)`, 1
/// and `1 / median(B/G)`: green stays as it is. At least [`MINIMUM_USABLE_STARS`] usable stars are required.
///
/// **Catalog.** Instead of assuming that the average star is white, this mode asks what color each star really has. It
/// needs a plate solution and a provider of catalog stars with a temperature. The stars are measured as in the Stars
/// mode and matched to the catalog stars put on the image through the WCS (exactly one catalog star within 2 pixels; two
/// are a blend and left out); `StarColorModel` integrates a black body of the catalog temperature through the camera
/// curves (`ChannelResponse`) and gives the expected ratios; `fit_catalog_colors` takes the median correction after sigma
/// clipping. The Catalog mode never falls back to the Stars mode silently. A module made with
/// [`ColorCalibrationModule::new`] asks the shared registry for its provider each time it is applied.
///
/// **Camera and filter.** The Camera and Filter parameters choose entries of the spectral curve library (nominal,
/// constructed curves, not measured ones); the response is the camera's channel curves times the filter. The **Own curve**
/// parameter (an imported curve) and `extra_filters` add curves of the caller's own. A step saved without these keys
/// reads as Generic RGB without a filter.
pub struct ColorCalibrationModule {
    parameters: Vec<ParameterDescriptor>,
    catalog_star_colors: ProviderSource,
    /// The camera response used while the Camera parameter is "Generic RGB"; a bundled camera replaces it.
    generic_response: ChannelResponse,
    /// Filters on top of the chosen one.
    extra_filters: Vec<SpectralCurve>,
}

impl ColorCalibrationModule {
    pub const ID: &'static str = "builtin.color-calibration";

    /// A module whose Catalog mode uses the provider installed in the shared [`CatalogStarColorRegistry`], and reports
    /// that nothing is installed while there is none. Stars and Manual work either way.
    pub fn new() -> ColorCalibrationModule {
        ColorCalibrationModule::make(ProviderSource::Registry)
    }

    /// A module whose Catalog mode asks `catalog_star_colors` for the stars of the image's field (`None`: no catalog
    /// colors, whatever the registry holds). Chain [`ColorCalibrationModule::with_response`] and
    /// [`ColorCalibrationModule::with_extra_filters`] for the camera.
    pub fn with_catalog_star_colors(
        catalog_star_colors: Option<CatalogStarColorProvider>,
    ) -> ColorCalibrationModule {
        ColorCalibrationModule::make(ProviderSource::Given(catalog_star_colors))
    }

    /// The camera response used while the Camera parameter is "Generic RGB".
    pub fn with_response(mut self, response: ChannelResponse) -> ColorCalibrationModule {
        self.generic_response = response;
        self
    }

    /// Filters on top of the chosen one, e.g. a curve imported from a CSV file.
    pub fn with_extra_filters(mut self, filters: Vec<SpectralCurve>) -> ColorCalibrationModule {
        self.extra_filters = filters;
        self
    }

    fn make(catalog_star_colors: ProviderSource) -> ColorCalibrationModule {
        let mut cameras = vec![ParameterOption::new(GENERIC_CAMERA, "Generic RGB")];
        cameras.extend(
            SpectralCurveLibrary::cameras()
                .map(|entry| ParameterOption::new(&entry.id, &entry.name)),
        );
        let mut filters = vec![ParameterOption::new(NO_FILTER, "None")];
        filters.extend(
            SpectralCurveLibrary::filters()
                .map(|entry| ParameterOption::new(&entry.id, &entry.name)),
        );
        let factor = |id: &str, label: &str| {
            ParameterDescriptor::number(id, label, 0.1, 10.0, 1.0).logarithmic()
        };
        ColorCalibrationModule {
            parameters: vec![
                ParameterDescriptor::choice(
                    MODE,
                    "Mode",
                    vec![
                        ParameterOption::new(AUTOMATIC, "Automatic"),
                        ParameterOption::new(STARS, "Stars"),
                        ParameterOption::new(MANUAL, "Manual"),
                        ParameterOption::new(CATALOG, "Catalog"),
                    ],
                    AUTOMATIC,
                ),
                ParameterDescriptor::choice(
                    CAMERA,
                    "Camera (Catalog and Automatic)",
                    cameras,
                    GENERIC_CAMERA,
                ),
                ParameterDescriptor::choice(
                    FILTER,
                    "Filter (Catalog and Automatic)",
                    filters,
                    NO_FILTER,
                ),
                ParameterDescriptor::spectral_curve(OWN_CURVE, "Own curve (Catalog and Automatic)"),
                factor(RED, "Red factor (Manual only)"),
                factor(GREEN, "Green factor (Manual only)"),
                factor(BLUE, "Blue factor (Manual only)"),
            ],
            catalog_star_colors,
            generic_response: ChannelResponse::generic_rgb(),
            extra_filters: Vec::new(),
        }
    }

    /// The camera response behind the filters that the Camera and Filter parameters (and the extra filters) describe. A
    /// step saved before these parameters existed has neither key and reads as Generic RGB without a filter, so it gives
    /// the same pixels. An error for an id this version does not know and for a filter that blocks a whole channel.
    pub fn response_for(
        &self,
        parameters: &ParameterValues,
    ) -> Result<ChannelResponse, ModuleError> {
        let chosen = |id: &str, fallback: &'static str| -> String {
            match parameters.get(id) {
                Some(ParameterValue::Choice(option)) => option.clone(),
                _ => fallback.to_string(),
            }
        };
        let unknown = |id: &str| ModuleError::InvalidParameter {
            id: id.to_string(),
            reason: tr(
                "This camera or filter is not known to this version of Siderea Stack. Choose another one.",
            ),
        };
        let mut sensor = self.generic_response.clone();
        let camera = chosen(CAMERA, GENERIC_CAMERA);
        if camera != GENERIC_CAMERA {
            sensor = SpectralCurveLibrary::camera(&camera)
                .ok_or_else(|| unknown(CAMERA))?
                .clone();
        }
        let mut filters: Vec<SpectralCurve> = Vec::new();
        let filter = chosen(FILTER, NO_FILTER);
        if filter != NO_FILTER {
            filters.push(
                SpectralCurveLibrary::filter(&filter)
                    .ok_or_else(|| unknown(FILTER))?
                    .clone(),
            );
        }
        // A step saved before the Own curve existed has no such key and reads as none imported.
        if let Some(ParameterValue::SpectralCurve(Some(imported))) = parameters.get(OWN_CURVE) {
            filters.push(imported.curve().clone());
        }
        filters.extend(self.extra_filters.iter().cloned());
        ChannelResponse::with_filters(&sensor, &filters).map_err(|_| ModuleError::InvalidParameter {
            id: FILTER.to_string(),
            reason: tr("The filter does not let light through anywhere the camera sees any. Choose another filter or camera."),
        })
    }

    /// The stars of `image` that can be used for the color estimate, measured in all channels.
    pub fn usable_stars(image: &ImageBuffer) -> Vec<UsableStar> {
        let detector = StarDetector {
            max_stars: 500,
            ..StarDetector::default()
        };
        let mut usable = Vec::new();
        for star in detector.detect(image) {
            let radius = (APERTURE_IN_FWHM * f64::from(star.fwhm)).max(3.0);
            let Some(measurement) = image.aperture_photometry(
                star.x,
                star.y,
                radius,
                radius + RING_GAP,
                radius + RING_GAP + RING_WIDTH,
            ) else {
                continue;
            };
            if measurement
                .peak
                .iter()
                .any(|&peak| peak >= SATURATION_LEVEL)
            {
                continue;
            }
            if measurement.flux.iter().any(|&flux| !(flux > 0.0)) {
                continue;
            }
            usable.push(UsableStar {
                x: star.x,
                y: star.y,
                measurement,
            });
        }
        usable
    }

    /// The channel factors (red, green, blue) that make the average star of `image` neutral, green fixed at 1.
    pub fn estimate_factors(image: &ImageBuffer) -> Result<[f32; 3], ModuleError> {
        let stars = Self::usable_stars(image);
        if stars.len() < MINIMUM_USABLE_STARS {
            let reason = if stars.len() == 1 {
                trf(
                    "Only 1 usable star found, at least %d are needed. Use the Manual mode, or run Color Calibration on an image with more unsaturated stars.",
                    &[&MINIMUM_USABLE_STARS],
                )
            } else {
                trf(
                    "Only %d usable stars found, at least %d are needed. Use the Manual mode, or run Color Calibration on an image with more unsaturated stars.",
                    &[&stars.len(), &MINIMUM_USABLE_STARS],
                )
            };
            return Err(ModuleError::InvalidParameter {
                id: MODE.to_string(),
                reason,
            });
        }
        let mut red_to_green: Vec<f32> = stars
            .iter()
            .map(|star| star.measurement.flux[0] / star.measurement.flux[1])
            .collect();
        let mut blue_to_green: Vec<f32> = stars
            .iter()
            .map(|star| star.measurement.flux[2] / star.measurement.flux[1])
            .collect();
        // The ratios are finite (positive fluxes), and there are stars, so the medians exist.
        let red = median(&mut red_to_green).unwrap_or(1.0);
        let blue = median(&mut blue_to_green).unwrap_or(1.0);
        Ok([1.0 / red, 1.0, 1.0 / blue])
    }

    /// The channel factors (red, green, blue) from the catalog colors of the stars in `image`, green fixed at 1. An
    /// error when the image has no WCS, there is no provider or no catalog star in the field, or fewer than
    /// `MINIMUM_STARS` measured stars match one. `parameters` choose the camera and filter (`None`: the defaults).
    pub fn catalog_factors(
        &self,
        image: &ImageBuffer,
        parameters: Option<&ParameterValues>,
    ) -> Result<[f32; 3], ModuleError> {
        let response = match parameters {
            Some(parameters) => self.response_for(parameters)?,
            None => self.response_for(&ParameterValues::new())?,
        };
        Ok(self.catalog_fit(image, &response)?.0)
    }

    fn catalog_error(reason: impl Into<String>) -> ModuleError {
        ModuleError::InvalidParameter {
            id: MODE.to_string(),
            reason: reason.into(),
        }
    }

    /// `catalog_factors` for the camera `response`, with the number of matched stars the fit used.
    fn catalog_fit(
        &self,
        image: &ImageBuffer,
        response: &ChannelResponse,
    ) -> Result<([f32; 3], usize), ModuleError> {
        let Some(wcs) = &image.metadata.wcs else {
            return Err(Self::catalog_error(
                "Catalog mode needs the sky position of the image, and this image has no plate solution. Use the Stars mode instead, or use an image that has been plate-solved.",
            ));
        };
        let Some(provider) = self.catalog_star_colors.provider() else {
            return Err(Self::catalog_error(
                "No catalog star colors are installed, so the Catalog mode cannot be used yet. Use the Stars mode instead.",
            ));
        };
        let (width, height) = (image.width() as f64, image.height() as f64);
        let center = wcs.center(image.width(), image.height());
        let corners = [
            (-0.5, -0.5),
            (width - 0.5, -0.5),
            (-0.5, height - 0.5),
            (width - 0.5, height - 0.5),
        ];
        let radius = corners
            .iter()
            .map(|&(x, y)| center.angular_separation(&wcs.sky_coordinate(PixelPoint { x, y })))
            .fold(0.0_f64, f64::max);
        let catalog = provider(center.ra, center.dec, radius);
        if catalog.is_empty() {
            return Err(Self::catalog_error(
                "The catalog has no star colors for this part of the sky. Use the Stars mode instead.",
            ));
        }

        // The catalog stars on the image, with the colors their temperature gives in this camera.
        let mut catalog_stars: Vec<(f64, f64, StarColorRatios)> = Vec::new();
        for star in &catalog {
            let Some(pixel) = wcs.pixel(SkyCoordinate::new(
                star.right_ascension_degrees,
                star.declination_degrees,
            )) else {
                continue;
            };
            let Some(expected) = StarColorModel::expected_ratios(star.temperature_kelvin, response)
            else {
                continue;
            };
            catalog_stars.push((pixel.x, pixel.y, expected));
        }

        let mut matched: Vec<CatalogFitStar> = Vec::new();
        for star in Self::usable_stars(image) {
            let mut candidates = catalog_stars.iter().filter(|candidate| {
                (candidate.0 - star.x).hypot(candidate.1 - star.y) <= CATALOG_MATCH_RADIUS
            });
            // Two catalog stars this close are a blend: the measured color belongs to neither.
            let (Some(candidate), None) = (candidates.next(), candidates.next()) else {
                continue;
            };
            matched.push(CatalogFitStar {
                measured_red: f64::from(star.measurement.flux[0]),
                measured_green: f64::from(star.measurement.flux[1]),
                measured_blue: f64::from(star.measurement.flux[2]),
                expected: candidate.2,
            });
        }

        match fit_catalog_colors(&matched) {
            Ok(fit) => Ok((
                [fit.red_factor as f32, 1.0, fit.blue_factor as f32],
                matched.len(),
            )),
            Err(CatalogFitError::TooFewStars { count, needed }) => {
                Err(Self::catalog_error(if count == 1 {
                    trf(
                        "Only 1 star of the image matched a catalog star with a known color, at least %d are needed. Use the Stars mode instead.",
                        &[&needed],
                    )
                } else {
                    trf(
                        "Only %d stars of the image matched catalog stars with known colors, at least %d are needed. Use the Stars mode instead.",
                        &[&count, &needed],
                    )
                }))
            }
        }
    }

    /// The Automatic mode: the Catalog result when the image has a plate solution, a provider is installed and at least
    /// `MINIMUM_STARS` stars match, else the Stars result. The note says which one ran and, for Stars, why.
    fn automatic_factors(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<([f32; 3], String), ModuleError> {
        let reason = if image.metadata.wcs.is_none() {
            tr("Automatic \u{2192} Stars (no plate solution)")
        } else if self.catalog_star_colors.provider().is_none() {
            tr("Automatic \u{2192} Stars (no catalog star colors installed)")
        } else {
            // A camera or filter that cannot be used is the user's to fix, not a reason to fall back to the stars.
            let response = self.response_for(parameters)?;
            if let Ok((factors, stars)) = self.catalog_fit(image, &response) {
                return Ok((
                    factors,
                    trf("Automatic \u{2192} Catalog, %d stars", &[&stars]),
                ));
            }
            // No catalog star in the field, or fewer matches than the fit needs.
            tr("Automatic \u{2192} Stars (too few catalog stars)")
        };
        Ok((Self::estimate_factors(image)?, reason))
    }
}

impl Default for ColorCalibrationModule {
    fn default() -> ColorCalibrationModule {
        ColorCalibrationModule::new()
    }
}

impl ProcessingModule for ColorCalibrationModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Color Calibration"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Color
    }

    fn icon(&self) -> &str {
        "color"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        Ok(self.apply_noting(image, parameters)?.0)
    }

    fn apply_noting(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<(ImageBuffer, Option<String>), ModuleError> {
        if image.channel_count() != 3 {
            return Err(ModuleError::InvalidParameter {
                id: MODE.to_string(),
                reason: tr(
                    "Color calibration needs a color image. If this is an undebayered mosaic, debayer it first.",
                ),
            });
        }
        let mut note: Option<String> = None;
        let factors: [f32; 3] = match parameters.choice(MODE)? {
            MANUAL => [
                parameters.number(RED)? as f32,
                parameters.number(GREEN)? as f32,
                parameters.number(BLUE)? as f32,
            ],
            CATALOG => self.catalog_factors(image, Some(parameters))?,
            AUTOMATIC => {
                let (factors, text) = self.automatic_factors(image, parameters)?;
                note = Some(text);
                factors
            }
            _ => Self::estimate_factors(image)?,
        };
        if factors == [1.0, 1.0, 1.0] {
            return Ok((image.clone(), note));
        }

        // Multiplying keeps NaN as NaN.
        let mut result = image.clone();
        for (channel, factor) in factors.into_iter().enumerate() {
            let range = image.channel_range(channel);
            for (value, original) in result.pixels_mut()[range.clone()]
                .iter_mut()
                .zip(&image.pixels()[range])
            {
                *value = original * factor;
            }
        }
        Ok((result, note))
    }
}
