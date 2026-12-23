//! Swift: `CatalogCoordinate`. A point on the celestial sphere in the equatorial J2000 / ICRS frame, in degrees, with the
//! great-circle helpers every cone query needs.

use stack_core::SkyCoordinate;

use crate::vec3::Vec3;

/// Right ascension is kept in `[0, 360)` and declination in `[-90, 90]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogCoordinate {
    pub ra_degrees: f64,
    pub dec_degrees: f64,
}

impl CatalogCoordinate {
    /// Wraps `ra_degrees` into `[0, 360)` and clamps `dec_degrees` into `[-90, 90]`.
    pub fn new(ra_degrees: f64, dec_degrees: f64) -> CatalogCoordinate {
        CatalogCoordinate {
            ra_degrees: SkyCoordinate::normalized_right_ascension(ra_degrees),
            dec_degrees: dec_degrees.clamp(-90.0, 90.0),
        }
    }

    /// The point a (not necessarily normalized) direction vector points to.
    pub fn from_unit_vector(v: Vec3) -> CatalogCoordinate {
        let ra = v.y.atan2(v.x).to_degrees();
        let horizontal = (v.x * v.x + v.y * v.y).sqrt();
        let dec = v.z.atan2(horizontal).to_degrees();
        CatalogCoordinate::new(ra, dec)
    }

    /// The point as a unit vector (x towards RA 0, z towards the north celestial pole).
    pub fn unit_vector(&self) -> Vec3 {
        Vec3::from_degrees(self.ra_degrees, self.dec_degrees)
    }

    /// Angular distance to `other` in degrees (haversine formula, accurate for tiny and for antipodal distances).
    pub fn separation(&self, other: &CatalogCoordinate) -> f64 {
        let dec1 = self.dec_degrees.to_radians();
        let dec2 = other.dec_degrees.to_radians();
        let delta_dec = dec2 - dec1;
        let delta_ra = (other.ra_degrees - self.ra_degrees).to_radians();
        let a = (delta_dec / 2.0).sin().powi(2)
            + dec1.cos() * dec2.cos() * (delta_ra / 2.0).sin().powi(2);
        2.0 * a.sqrt().min(1.0).asin().to_degrees()
    }
}

impl From<SkyCoordinate> for CatalogCoordinate {
    fn from(sky: SkyCoordinate) -> CatalogCoordinate {
        CatalogCoordinate::new(sky.ra, sky.dec)
    }
}

impl From<CatalogCoordinate> for SkyCoordinate {
    fn from(coordinate: CatalogCoordinate) -> SkyCoordinate {
        SkyCoordinate::new(coordinate.ra_degrees, coordinate.dec_degrees)
    }
}
