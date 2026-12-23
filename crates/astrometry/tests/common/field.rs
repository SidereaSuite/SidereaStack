//! Swift: `SyntheticField`. An image of the real catalog sky as a camera would record it: the catalog's own stars projected
//! through a known `Wcs`, centroid noise, missing stars, false detections and flux scatter.

use stack_astrometry::{CatalogCoordinate, DetectedStar, StarCatalog};
use stack_core::SkyCoordinate;
use stack_core::wcs::{Sip, Wcs};

use super::{Random, synthetic_wcs};

pub const WIDTH: usize = 3000;
pub const HEIGHT: usize = 2000;

pub struct SyntheticField {
    pub truth: Wcs,
    pub stars: Vec<DetectedStar>,
}

pub struct FieldOptions {
    pub count: usize,
    pub seed: u64,
    pub noise: f64,
    pub drop_fraction: f64,
    pub false_fraction: f64,
    pub magnitude_limit: f64,
}

impl Default for FieldOptions {
    fn default() -> FieldOptions {
        FieldOptions {
            count: 120,
            seed: 1,
            noise: 0.4,
            drop_fraction: 0.3,
            false_fraction: 0.2,
            magnitude_limit: 11.0,
        }
    }
}

/// A WCS of the standard test image (3000 x 2000) with the reference pixel at its centre.
pub fn field_wcs(
    center: SkyCoordinate,
    scale_arcsec: f64,
    rotation_degrees: f64,
    mirrored: bool,
    sip: Option<Sip>,
) -> Wcs {
    synthetic_wcs(
        center,
        scale_arcsec,
        rotation_degrees,
        mirrored,
        WIDTH,
        HEIGHT,
        sip,
    )
}

impl SyntheticField {
    pub fn make(catalog: &StarCatalog, wcs: Wcs, options: &FieldOptions) -> SyntheticField {
        let mut random = Random::new(options.seed);
        let center = wcs.center(WIDTH, HEIGHT);
        let radius = 0.5 * ((WIDTH * WIDTH + HEIGHT * HEIGHT) as f64).sqrt() * wcs.pixel_scale()
            / 3600.0
            * 1.05;
        let mut visible: Vec<(f64, f64, f64)> = Vec::new();
        for star in catalog.stars_in_cone(
            CatalogCoordinate::new(center.ra, center.dec),
            radius,
            options.magnitude_limit,
        ) {
            let Some(p) = wcs.pixel(SkyCoordinate::new(star.ra_degrees, star.dec_degrees)) else {
                continue;
            };
            if p.x < 0.0 || p.y < 0.0 || p.x > (WIDTH - 1) as f64 || p.y > (HEIGHT - 1) as f64 {
                continue;
            }
            visible.push((star.magnitude, p.x, p.y));
        }
        visible.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut stars: Vec<DetectedStar> = Vec::new();
        for star in visible.iter().take(options.count) {
            if random.unit() < options.drop_fraction {
                continue;
            }
            let flux = 10f64.powf(-0.4 * star.0) * (1.0 + 0.15 * random.gaussian());
            stars.push(DetectedStar {
                x: star.1 + options.noise * random.gaussian(),
                y: star.2 + options.noise * random.gaussian(),
                flux: flux.abs(),
            });
        }
        let faintest = stars.iter().map(|s| s.flux).fold(f64::INFINITY, f64::min);
        let faintest = if faintest.is_finite() { faintest } else { 1e-4 };
        for _ in 0..(stars.len() as f64 * options.false_fraction) as usize {
            stars.push(DetectedStar {
                x: random.range(0.0, WIDTH as f64),
                y: random.range(0.0, HEIGHT as f64),
                flux: faintest * random.range(0.3, 1.5),
            });
        }
        random.shuffle(&mut stars);
        SyntheticField { truth: wcs, stars }
    }
}

/// Uniformly random stars, nothing to do with the sky.
pub fn noise_stars(count: usize, seed: u64) -> Vec<DetectedStar> {
    let mut random = Random::new(seed);
    (0..count)
        .map(|_| DetectedStar {
            x: random.range(0.0, WIDTH as f64),
            y: random.range(0.0, HEIGHT as f64),
            flux: random.range(1.0, 100.0),
        })
        .collect()
}
