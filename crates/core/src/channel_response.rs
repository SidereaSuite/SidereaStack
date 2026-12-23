//! Swift: `ChannelResponse`.

use std::fmt;

use crate::spectral_curve::SpectralCurve;

/// How a color camera sees light: for each of the red, green and blue channel one curve over the wavelength, the sensor's
/// quantum efficiency times the transmission of the color filter (the Bayer filter, and any other filter in the light
/// path). Quantum efficiency counts photons, so a response is applied to the photon flux of a star, not to its energy flux.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelResponse {
    pub red: SpectralCurve,
    pub green: SpectralCurve,
    pub blue: SpectralCurve,
}

/// A filter lets light through only where a channel of the sensor sees nothing, so that channel would collect none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterDoesNotOverlap;

impl fmt::Display for FilterDoesNotOverlap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "A filter and a channel of the sensor have no wavelength range in common."
        )
    }
}

impl std::error::Error for FilterDoesNotOverlap {}

impl ChannelResponse {
    pub fn new(red: SpectralCurve, green: SpectralCurve, blue: SpectralCurve) -> ChannelResponse {
        ChannelResponse { red, green, blue }
    }

    /// The response of `sensor` behind `filters`: every channel curve times every filter curve
    /// ([`SpectralCurve::multiplied_by`]). Without filters it is `sensor`. An error when a filter and a channel have no
    /// wavelength range in common.
    pub fn with_filters(
        sensor: &ChannelResponse,
        filters: &[SpectralCurve],
    ) -> Result<ChannelResponse, FilterDoesNotOverlap> {
        let filtered = |channel: &SpectralCurve| -> Result<SpectralCurve, FilterDoesNotOverlap> {
            let mut curve = channel.clone();
            for filter in filters {
                curve = curve.multiplied_by(filter).ok_or(FilterDoesNotOverlap)?;
            }
            Ok(curve)
        };
        Ok(ChannelResponse {
            red: filtered(&sensor.red)?,
            green: filtered(&sensor.green)?,
            blue: filtered(&sensor.blue)?,
        })
    }

    /// **A nominal fallback, not manufacturer data.** Three smooth Gaussian bands, 300...1100 nm in 5 nm steps, centred at
    /// 600 nm (red, σ 40 nm), 540 nm (green, σ 40 nm) and 460 nm (blue, σ 35 nm), roughly where the bands of a typical
    /// color sensor with an infrared-cut filter lie. They overlap as real bands do and carry no infrared leak. A
    /// calibration with them is only as good as the camera resembles this; the curves of the actual sensor and filters
    /// replace them as soon as they are known.
    pub fn generic_rgb() -> ChannelResponse {
        ChannelResponse {
            red: gaussian_band(600.0, 40.0),
            green: gaussian_band(540.0, 40.0),
            blue: gaussian_band(460.0, 35.0),
        }
    }
}

fn gaussian_band(center: f64, sigma: f64) -> SpectralCurve {
    let samples: Vec<(f64, f64)> = (0..=160)
        .map(|step| {
            let wavelength = 300.0 + 5.0 * f64::from(step);
            let offset = (wavelength - center) / sigma;
            (wavelength, (-0.5 * offset * offset).exp())
        })
        .collect();
    // The samples are sorted, finite and not negative by construction.
    SpectralCurve::new(samples).expect("the Gaussian band is a valid curve")
}
