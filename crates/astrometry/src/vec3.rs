//! Swift: `SIMD3<Double>` with the sphere helpers of `SphereGeometry.swift` and `CatalogCoordinate`.

use std::ops::{Add, Div, Mul, Sub};

use stack_core::SkyCoordinate;

/// A direction on the celestial sphere (x towards RA 0, z towards the north celestial pole) or a plain 3-D vector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    /// The unit vector of an equatorial position in degrees.
    pub fn from_degrees(ra_degrees: f64, dec_degrees: f64) -> Vec3 {
        let ra = ra_degrees.to_radians();
        let dec = dec_degrees.to_radians();
        let c = dec.cos();
        Vec3::new(c * ra.cos(), c * ra.sin(), dec.sin())
    }

    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn normalized(self) -> Vec3 {
        let length = self.dot(self).sqrt();
        if length > 0.0 { self / length } else { self }
    }

    /// The (RA, Dec) in degrees the vector points to (RA is not normalized by [`SkyCoordinate::new`] beyond 0..<360).
    pub fn sky_coordinate(self) -> SkyCoordinate {
        SkyCoordinate::new(
            self.y.atan2(self.x).to_degrees(),
            self.z
                .atan2((self.x * self.x + self.y * self.y).sqrt())
                .to_degrees(),
        )
    }

    /// Angular distance to `other` (unit vectors) in degrees.
    pub fn separation_degrees(self, other: Vec3) -> f64 {
        let cross = self.cross(other);
        cross.dot(cross).sqrt().atan2(self.dot(other)).to_degrees()
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, rhs: f64) -> Vec3 {
        Vec3::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Div<f64> for Vec3 {
    type Output = Vec3;
    fn div(self, rhs: f64) -> Vec3 {
        Vec3::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

/// The gnomonic plane touching the sphere at `center`: standard coordinates (xi towards increasing right ascension,
/// eta towards the north pole), in radians. The same convention as `Wcs`.
#[derive(Debug, Clone, Copy)]
pub struct TangentFrame {
    pub center: Vec3,
    pub east: Vec3,
    pub north: Vec3,
}

impl TangentFrame {
    pub fn new(center: Vec3) -> TangentFrame {
        let c = center.normalized();
        let mut e = Vec3::new(-c.y, c.x, 0.0);
        if e.dot(e) < 1e-24 {
            e = Vec3::new(0.0, 1.0, 0.0);
        }
        e = e.normalized();
        TangentFrame {
            center: c,
            east: e,
            north: c.cross(e),
        }
    }

    /// `None` for a point on the far hemisphere.
    pub fn project(&self, v: Vec3) -> Option<(f64, f64)> {
        let d = v.dot(self.center);
        (d > 1e-9).then(|| (v.dot(self.east) / d, v.dot(self.north) / d))
    }

    pub fn unproject(&self, xi: f64, eta: f64) -> Vec3 {
        (self.center + self.east * xi + self.north * eta).normalized()
    }
}
