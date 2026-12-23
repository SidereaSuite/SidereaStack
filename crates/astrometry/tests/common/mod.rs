//! Shared helpers of the integration tests: the bundled catalogs, a deterministic random generator and the Swift
//! reference cases.

#![allow(dead_code)]

pub mod field;

use std::path::PathBuf;
use std::sync::OnceLock;

use stack_astrometry::{
    AstrometryCatalogs, ConstellationCatalog, StarColorCatalog, repository_resource_dir,
};

/// The folder with the bundled catalog files (they live in the Swift package and are read unchanged).
pub fn resource_dir() -> PathBuf {
    repository_resource_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// The bundled star, deep-sky and named-star catalogs, loaded once per test binary.
pub fn bundled() -> &'static AstrometryCatalogs {
    static CATALOGS: OnceLock<AstrometryCatalogs> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        AstrometryCatalogs::load_dir(resource_dir()).expect("the bundled catalogs load")
    })
}

pub fn bundled_colors() -> &'static StarColorCatalog {
    static COLORS: OnceLock<StarColorCatalog> = OnceLock::new();
    COLORS.get_or_init(|| {
        AstrometryCatalogs::load_star_colors(resource_dir()).expect("the bundled colors load")
    })
}

pub fn bundled_constellations() -> &'static ConstellationCatalog {
    static CATALOG: OnceLock<ConstellationCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        ConstellationCatalog::load_dir(resource_dir()).expect("the bundled constellations load")
    })
}

/// SplitMix64, as the Swift tests use it, with the draws the tests need.
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in 0..<1.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `low..<high`.
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    pub fn gaussian(&mut self) -> f64 {
        let u1 = self.unit().max(f64::MIN_POSITIVE);
        let u2 = self.unit();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    pub fn index(&mut self, count: usize) -> usize {
        (self.next_u64() % count as u64) as usize
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.index(i + 1));
        }
    }
}

use stack_core::SkyCoordinate;
use stack_core::wcs::{Matrix, PixelPoint, Sip, Wcs};

/// A WCS with the reference pixel at the image centre. `rotation_degrees` is the angle of north against up,
/// counterclockwise (Swift: `SyntheticField.wcs`).
pub fn synthetic_wcs(
    center: SkyCoordinate,
    scale_arcsec: f64,
    rotation_degrees: f64,
    mirrored: bool,
    width: usize,
    height: usize,
    sip: Option<Sip>,
) -> Wcs {
    let s = scale_arcsec / 3600.0;
    let t = rotation_degrees.to_radians();
    // Rows of cd are the standard-coordinate directions in pixels; a normal picture has east left and north up.
    let cd = if mirrored {
        Matrix {
            m11: s * t.cos(),
            m12: -s * t.sin(),
            m21: -s * t.sin(),
            m22: -s * t.cos(),
        }
    } else {
        Matrix {
            m11: -s * t.cos(),
            m12: s * t.sin(),
            m21: -s * t.sin(),
            m22: -s * t.cos(),
        }
    };
    Wcs {
        crval: center,
        crpix: PixelPoint {
            x: (width as f64 - 1.0) / 2.0,
            y: (height as f64 - 1.0) / 2.0,
        },
        cd,
        sip,
    }
}

/// Angle between two rotations in degrees, 0...180.
pub fn angle_difference(a: f64, b: f64) -> f64 {
    let mut d = (a - b) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d.abs()
}
