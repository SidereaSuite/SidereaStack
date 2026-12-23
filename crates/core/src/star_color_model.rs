//! Swift: `StarColorModel`.

use crate::channel_response::ChannelResponse;

/// Signal of the red and of the blue channel divided by the signal of the green channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarColorRatios {
    pub red_over_green: f64,
    pub blue_over_green: f64,
}

/// What color a star of a given temperature has in a camera: the ratios of its signal in the red and the blue channel to
/// the signal in the green channel.
pub struct StarColorModel;

/// Shortest and longest wavelength of the integration, in nm. A sensor sees nothing beyond ~1100 nm (silicon's band gap)
/// and the atmosphere is opaque below ~300 nm.
const SHORTEST_WAVELENGTH_NM: f64 = 300.0;
const LONGEST_WAVELENGTH_NM: f64 = 1100.0;
/// The widest panel of the integration, in nm; see [`StarColorModel::expected_ratios`].
const MAX_PANEL_NM: f64 = 1.0;
/// hc / k_B in nm · K (CODATA 2018: 1.438 776 877 × 10⁻² m · K).
const SECOND_RADIATION_CONSTANT: f64 = 1.438776877e7;

impl StarColorModel {
    /// The signal each channel gets from a black body of `temperature_kelvin`, as ratios to the green channel.
    ///
    /// The star is a black body (Planck's law); each channel collects `∫ response(λ) · N(λ) dλ` over 300...1100 nm. `N` is
    /// the **photon flux**, which is what the quantum efficiency in a response refers to: Planck's spectral radiance times
    /// the wavelength. All constants cancel in a ratio, so `N(λ) = λ⁻⁴ / (e^(hc/λkT) − 1)` is computed with λ in
    /// micrometres to keep the numbers small.
    ///
    /// **The integration runs over the curves' own sample wavelengths**, not over a fixed grid: the union of the samples of
    /// the three curves (plus the two limits) cuts the range into segments in which every curve is exactly linear (or
    /// zero, outside its sampled range), so a 3 nm passband such as H-alpha at 656.3 nm is integrated over its real width
    /// wherever it lies. Each segment is integrated with Simpson's rule on panels of at most 1 nm (an even number of them,
    /// at least 2).
    ///
    /// `None` if the temperature is not a positive finite number or if the green channel collects no light, so there is no
    /// ratio.
    pub fn expected_ratios(
        temperature_kelvin: f64,
        response: &ChannelResponse,
    ) -> Option<StarColorRatios> {
        if !(temperature_kelvin.is_finite() && temperature_kelvin > 0.0) {
            return None;
        }
        let curves = [&response.red, &response.green, &response.blue];

        let mut nodes = vec![SHORTEST_WAVELENGTH_NM, LONGEST_WAVELENGTH_NM];
        for curve in curves {
            for &(wavelength, _) in curve.samples() {
                if wavelength > SHORTEST_WAVELENGTH_NM && wavelength < LONGEST_WAVELENGTH_NM {
                    nodes.push(wavelength);
                }
            }
        }
        nodes.sort_by(f64::total_cmp);

        let mut sums = [0.0_f64; 3];
        for index in 1..nodes.len() {
            let (start, end) = (nodes[index - 1], nodes[index]);
            if end <= start {
                continue;
            }
            // The value of each curve at both ends of the segment, taken from inside it: a curve is zero outside its
            // range, also at the first or last sample, which a jump can leave non-zero.
            let ends: Vec<(f64, f64)> = curves
                .iter()
                .map(|curve| {
                    let samples = curve.samples();
                    match (samples.first(), samples.last()) {
                        (Some(first), Some(last)) if first.0 <= start && end <= last.0 => {
                            (curve.value_at_nm(start), curve.value_at_nm(end))
                        }
                        _ => (0.0, 0.0),
                    }
                })
                .collect();
            if !ends.iter().any(|&(a, b)| a != 0.0 || b != 0.0) {
                continue;
            }

            let mut panels = 2.max(((end - start) / MAX_PANEL_NM).ceil() as usize);
            if panels % 2 == 1 {
                panels += 1;
            }
            let width = (end - start) / panels as f64;
            for panel in 0..=panels {
                let wavelength = if panel == panels {
                    end
                } else {
                    start + panel as f64 * width
                };
                let simpson = if panel == 0 || panel == panels {
                    1.0
                } else if panel % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                let micrometres = wavelength / 1000.0;
                let photons = simpson * width / 3.0 * micrometres.powf(-4.0)
                    / (SECOND_RADIATION_CONSTANT / (wavelength * temperature_kelvin)).exp_m1();
                let fraction = panel as f64 / panels as f64;
                for (sum, &(from, to)) in sums.iter_mut().zip(&ends) {
                    *sum += photons * (from + fraction * (to - from));
                }
            }
        }
        let [red, green, blue] = sums;
        if !(green.is_finite() && green > 0.0 && red.is_finite() && blue.is_finite()) {
            return None;
        }
        Some(StarColorRatios {
            red_over_green: red / green,
            blue_over_green: blue / green,
        })
    }
}
