//! Swift: `AperturePhotometry`.

use crate::image_buffer::ImageBuffer;
use crate::statistics::median;

/// The light of one object inside a circular aperture, measured separately in every channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ApertureMeasurement {
    /// Per channel: the sum of the aperture pixels minus the local background times the number of aperture pixels.
    pub flux: Vec<f32>,
    /// Per channel: the local background level (median of the ring around the aperture).
    pub background: Vec<f32>,
    /// Per channel: the brightest raw pixel inside the aperture, background not subtracted. Compare it with a saturation
    /// level to tell whether the object is clipped.
    pub peak: Vec<f32>,
}

/// Fewest ring pixels with data that still make a background estimate.
pub const MINIMUM_BACKGROUND_PIXELS: usize = 8;

impl ImageBuffer {
    /// Aperture photometry with a background annulus (S. B. Howell, *Handbook of CCD Astronomy*, 2nd ed., Cambridge
    /// University Press, 2006, chapter on photometry): the flux is the sum over the pixels within `radius` of (x, y) minus
    /// the median of the ring pixels with `inner_radius < d <= outer_radius` for every pixel of the aperture. The median
    /// keeps stars and noise spikes in the ring from biasing the background. Pixel (i, j) has its center at (i, j), as in
    /// `Star`. The edge of the aperture is hard: a pixel counts completely if its center lies inside.
    ///
    /// `None` if the ring does not fit inside the image, if an aperture pixel has no data (NaN) or if fewer than
    /// [`MINIMUM_BACKGROUND_PIXELS`] ring pixels have data: the measurement would be biased, so it is not made. Also `None`
    /// for radii that do not satisfy `0 < radius <= inner_radius < outer_radius` (Swift stops there).
    pub fn aperture_photometry(
        &self,
        x: f64,
        y: f64,
        radius: f64,
        inner_radius: f64,
        outer_radius: f64,
    ) -> Option<ApertureMeasurement> {
        if !(radius > 0.0 && inner_radius >= radius && outer_radius > inner_radius) {
            return None;
        }
        let left = (x - outer_radius).floor() as i64;
        let right = (x + outer_radius).ceil() as i64;
        let top = (y - outer_radius).floor() as i64;
        let bottom = (y + outer_radius).ceil() as i64;
        let (width, height) = (self.width() as i64, self.height() as i64);
        if !(left >= 0 && top >= 0 && right < width && bottom < height) {
            return None;
        }

        let mut aperture_indices: Vec<usize> = Vec::new();
        let mut ring_indices: Vec<usize> = Vec::new();
        for row in top..=bottom {
            for column in left..=right {
                let dx = column as f64 - x;
                let dy = row as f64 - y;
                let squared = dx * dx + dy * dy;
                let index = (row * width + column) as usize;
                if squared <= radius * radius {
                    aperture_indices.push(index);
                } else if squared > inner_radius * inner_radius
                    && squared <= outer_radius * outer_radius
                {
                    ring_indices.push(index);
                }
            }
        }

        let mut flux = Vec::new();
        let mut background = Vec::new();
        let mut peak = Vec::new();
        for channel in 0..self.channel_count() {
            let start = channel * self.pixels_per_channel();
            let mut ring: Vec<f32> = ring_indices
                .iter()
                .map(|&index| self.pixels()[start + index])
                .filter(|value| !value.is_nan())
                .collect();
            if ring.len() < MINIMUM_BACKGROUND_PIXELS {
                return None;
            }
            let level = median(&mut ring)?;

            let mut sum = 0.0_f32;
            let mut brightest = f32::NEG_INFINITY;
            for &index in &aperture_indices {
                let value = self.pixels()[start + index];
                if value.is_nan() {
                    return None;
                }
                sum += value;
                if value > brightest {
                    brightest = value;
                }
            }
            flux.push(sum - level * aperture_indices.len() as f32);
            background.push(level);
            peak.push(brightest);
        }
        Some(ApertureMeasurement {
            flux,
            background,
            peak,
        })
    }
}
