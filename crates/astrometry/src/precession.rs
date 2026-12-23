//! Swift: `Precession`. Precession of equatorial coordinates from one equinox to another.
//!
//! Uses the IAU 1976 precession angles zeta, z and theta for an arbitrary pair of epochs (Lieske, Lederle, Fricke &
//! Morando 1977, A&A 58, 1; Lieske 1979, A&A 73, 282) and the rotation they describe: the position is turned about the
//! pole by zeta, tilted by theta and turned back by z. Only the precession is applied, no nutation, aberration or proper
//! motion. That is the accuracy the boundaries of a constellation deserve: the IAU defined them as arcs of right
//! ascension and declination of 1875.0, and a position that close to a border is ambiguous by more than the difference
//! between precession models (a few arcseconds) anyway.

use stack_core::SkyCoordinate;

/// Julian date of the equinox J2000.0 (the epoch of the sky catalogs and of the plate solutions).
pub const J2000_JULIAN_DAY: f64 = 2_451_545.0;
/// Julian date of the Besselian epoch B1875.0, the equinox of the IAU constellation boundaries:
/// 2415020.31352 + (1875 - 1900) x 365.242198781.
pub const B1875_JULIAN_DAY: f64 = 2_405_889.258_55;

/// `sky` given for the equinox of Julian date `from_julian_day`, for the equinox of `to_julian_day`. Right ascension comes
/// out in 0..<360.
pub fn precess(sky: SkyCoordinate, from_julian_day: f64, to_julian_day: f64) -> SkyCoordinate {
    if from_julian_day == to_julian_day {
        return sky;
    }
    // T: the starting epoch, t: the interval, both in Julian centuries of 36525 days; J2000 is T = 0.
    let big_t = (from_julian_day - J2000_JULIAN_DAY) / 36525.0;
    let t = (to_julian_day - from_julian_day) / 36525.0;
    let arcseconds = std::f64::consts::PI / (180.0 * 3600.0);
    let base = 2306.2181 + 1.39656 * big_t - 0.000139 * big_t * big_t;
    let zeta =
        (base * t + (0.30188 - 0.000344 * big_t) * t * t + 0.017998 * t * t * t) * arcseconds;
    let z = (base * t + (1.09468 + 0.000066 * big_t) * t * t + 0.018203 * t * t * t) * arcseconds;
    let theta = ((2004.3109 - 0.85330 * big_t - 0.000217 * big_t * big_t) * t
        - (0.42665 + 0.000217 * big_t) * t * t
        - 0.041833 * t * t * t)
        * arcseconds;

    let ra = sky.ra.to_radians();
    let dec = sky.dec.to_radians();
    let a = dec.cos() * (ra + zeta).sin();
    let b = theta.cos() * dec.cos() * (ra + zeta).cos() - theta.sin() * dec.sin();
    let c = theta.sin() * dec.cos() * (ra + zeta).cos() + theta.cos() * dec.sin();
    // atan2 rather than asin for the declination: it stays exact next to the poles.
    SkyCoordinate::new(
        (a.atan2(b) + z).to_degrees(),
        c.atan2(a.hypot(b)).to_degrees(),
    )
}
