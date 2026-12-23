//! Swift: `WCS`. The world coordinate system of an image: which sky position each pixel shows. A gnomonic (TAN)
//! projection with a 2x2 linear matrix and an optional SIP distortion polynomial.
//!
//! Method: the TAN projection and its spherical rotation follow Greisen & Calabretta 2002, A&A 395, 1061 (FITS WCS
//! Paper I) and Calabretta & Greisen 2002, A&A 395, 1077 (Paper II, section 5.1.3 and eq. 2 and 5); the SIP polynomial
//! follows Shupe et al. 2005, ASP Conf. Ser. 347, 491 (ADASS XIV).
//!
//! # Pixel space
//!
//! A [`Wcs`] in memory always refers to the pixels of an `ImageBuffer`: **0-based, rows top-down, the center of the
//! top-left pixel is (0, 0), and the center of every pixel lies on integer coordinates** (the pixel's area reaches
//! from -0.5 to +0.5 around it). So `crpix` is where the reference sky position sits in the buffer, in the same
//! coordinates a star centroid has.
//!
//! A FITS file counts differently: 1-based, the center of the first pixel is (1, 1), and the first row is the bottom
//! one. Reader and writer convert in exactly one place, [`Wcs::from_fits`] and [`Wcs::for_fits`], which is nothing
//! else than "the same WCS for the image flipped vertically, shifted by one": a file's `CRPIX2` becomes
//! `height - CRPIX2` and the second column of the CD matrix changes its sign (the same holds for the SIP
//! coefficients). Because the memory side is top-down, a standard picture (north up, east left) has a CD matrix with
//! both diagonal entries negative, whereas the same picture in a FITS file has `CD1_1 < 0` and `CD2_2 > 0`.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use crate::metadata::RightAngleTransform;
use crate::sky::SkyCoordinate;

/// A position in an image, in the coordinates described in the module's description. Not a vector type: the rest of
/// the code base writes pixel positions as separate `x` and `y` numbers, and so does this.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelPoint {
    pub x: f64,
    pub y: f64,
}

/// A 2x2 matrix, row by row: [[m11, m12], [m21, m22]].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub m11: f64,
    pub m12: f64,
    pub m21: f64,
    pub m22: f64,
}

impl Matrix {
    pub const IDENTITY: Matrix = Matrix {
        m11: 1.0,
        m12: 0.0,
        m21: 0.0,
        m22: 1.0,
    };

    pub fn determinant(&self) -> f64 {
        self.m11 * self.m22 - self.m12 * self.m21
    }

    /// `None` when the matrix is singular or not finite.
    pub fn inverse(&self) -> Option<Matrix> {
        let det = self.determinant();
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        Some(Matrix {
            m11: self.m22 / det,
            m12: -self.m12 / det,
            m21: -self.m21 / det,
            m22: self.m11 / det,
        })
    }
}

impl std::ops::Mul for Matrix {
    type Output = Matrix;

    fn mul(self, rhs: Matrix) -> Matrix {
        Matrix {
            m11: self.m11 * rhs.m11 + self.m12 * rhs.m21,
            m12: self.m11 * rhs.m12 + self.m12 * rhs.m22,
            m21: self.m21 * rhs.m11 + self.m22 * rhs.m21,
            m22: self.m21 * rhs.m12 + self.m22 * rhs.m22,
        }
    }
}

/// One term `coefficient * u^p * v^q` of a SIP polynomial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Term {
    pub p: u32,
    pub q: u32,
    pub coefficient: f64,
}

/// Sum of `coefficient * u^p * v^q`. `order` is the FITS `A_ORDER` and so on: the highest p + q the polynomial may
/// have. Terms are kept sorted without zero coefficients, so equal polynomials compare equal.
#[derive(Debug, Clone, PartialEq)]
pub struct Polynomial {
    order: u32,
    terms: Vec<Term>,
}

fn power(base: f64, exponent: u32) -> f64 {
    let mut result = 1.0;
    for _ in 0..exponent {
        result *= base;
    }
    result
}

type Exponents = (u32, u32);

impl Polynomial {
    pub fn new(order: u32, mut terms: Vec<Term>) -> Polynomial {
        terms.retain(|term| term.coefficient != 0.0);
        terms.sort_by_key(|term| (term.p, term.q));
        Polynomial { order, terms }
    }

    pub fn order(&self) -> u32 {
        self.order
    }

    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    pub fn value(&self, u: f64, v: f64) -> f64 {
        self.terms.iter().fold(0.0, |sum, term| {
            sum + term.coefficient * power(u, term.p) * power(v, term.q)
        })
    }

    fn derivative_u(&self, u: f64, v: f64) -> f64 {
        self.terms.iter().fold(0.0, |sum, term| {
            sum + if term.p == 0 {
                0.0
            } else {
                term.coefficient * f64::from(term.p) * power(u, term.p - 1) * power(v, term.q)
            }
        })
    }

    fn derivative_v(&self, u: f64, v: f64) -> f64 {
        self.terms.iter().fold(0.0, |sum, term| {
            sum + if term.q == 0 {
                0.0
            } else {
                term.coefficient * f64::from(term.q) * power(u, term.p) * power(v, term.q - 1)
            }
        })
    }

    /// The polynomial in x, y after substituting u = m11*x + m12*y and v = m21*x + m22*y.
    fn substituted(&self, matrix: Matrix) -> BTreeMap<Exponents, f64> {
        let u = BTreeMap::from([((1, 0), matrix.m11), ((0, 1), matrix.m12)]);
        let v = BTreeMap::from([((1, 0), matrix.m21), ((0, 1), matrix.m22)]);
        let mut result = BTreeMap::new();
        for term in &self.terms {
            let mut product = BTreeMap::from([((0, 0), term.coefficient)]);
            for _ in 0..term.p {
                product = multiply(&product, &u);
            }
            for _ in 0..term.q {
                product = multiply(&product, &v);
            }
            for (key, value) in product {
                *result.entry(key).or_insert(0.0) += value;
            }
        }
        result
    }
}

fn multiply(
    lhs: &BTreeMap<Exponents, f64>,
    rhs: &BTreeMap<Exponents, f64>,
) -> BTreeMap<Exponents, f64> {
    let mut result = BTreeMap::new();
    for (left, left_value) in lhs {
        for (right, right_value) in rhs {
            *result
                .entry((left.0 + right.0, left.1 + right.1))
                .or_insert(0.0) += left_value * right_value;
        }
    }
    result
}

/// The polynomials AP and BP: (u, v) = (U + AP(U, V), V + BP(U, V)) for the corrected offsets U, V.
#[derive(Debug, Clone, PartialEq)]
pub struct SipInverse {
    pub ap: Polynomial,
    pub bp: Polynomial,
}

/// The Simple Imaging Polynomial: with u, v the pixel offsets from `crpix`, the intermediate world coordinates come
/// from `cd` * (u + f(u, v), v + g(u, v)), where f is `a` and g is `b`. `inverse` (AP and BP) is optional: it is a
/// convenience for other programs, the pixel position of a sky position is solved iteratively either way.
#[derive(Debug, Clone, PartialEq)]
pub struct Sip {
    pub a: Polynomial,
    pub b: Polynomial,
    pub inverse: Option<SipInverse>,
}

impl Sip {
    /// The distortion of the same sky in an image whose pixel offsets d' relate to the old ones by d = M*d': the
    /// correction function F becomes M^-1 * F(M * d'). Applies to the forward (A, B) and the inverse (AP, BP) pair
    /// alike.
    fn transformed(&self, matrix: Matrix, matrix_inverse: Matrix) -> Sip {
        let pair = |first: &Polynomial, second: &Polynomial| {
            let substituted_first = first.substituted(matrix);
            let substituted_second = second.substituted(matrix);
            let combine = |weight_first: f64, weight_second: f64| {
                let keys: BTreeSet<Exponents> = substituted_first
                    .keys()
                    .chain(substituted_second.keys())
                    .copied()
                    .collect();
                let terms = keys
                    .into_iter()
                    .map(|key| Term {
                        p: key.0,
                        q: key.1,
                        coefficient: weight_first * substituted_first.get(&key).unwrap_or(&0.0)
                            + weight_second * substituted_second.get(&key).unwrap_or(&0.0),
                    })
                    .collect();
                // A polynomial keeps its own order unless the other one is mixed into it.
                let order = (if weight_first != 0.0 { first.order } else { 0 }).max(
                    if weight_second != 0.0 {
                        second.order
                    } else {
                        0
                    },
                );
                Polynomial::new(order, terms)
            };
            (
                combine(matrix_inverse.m11, matrix_inverse.m12),
                combine(matrix_inverse.m21, matrix_inverse.m22),
            )
        };
        let (a, b) = pair(&self.a, &self.b);
        let inverse = self.inverse.as_ref().map(|inverse| {
            let (ap, bp) = pair(&inverse.ap, &inverse.bp);
            SipInverse { ap, bp }
        });
        Sip { a, b, inverse }
    }
}

/// The world coordinate system of an image (see the module's description).
#[derive(Debug, Clone, PartialEq)]
pub struct Wcs {
    /// The sky position of the reference pixel `crpix`, in degrees.
    pub crval: SkyCoordinate,
    /// The reference pixel in buffer coordinates (see the module's description).
    pub crpix: PixelPoint,
    /// Degrees per pixel: (x, y) intermediate world coordinates = `cd` * (pixel - `crpix`), with x towards increasing
    /// right ascension at the reference position and y towards the celestial north pole.
    pub cd: Matrix,
    pub sip: Option<Sip>,
}

const RADIANS: f64 = PI / 180.0;
/// 180 / pi: degrees per radian, the scale of the gnomonic projection.
const K: f64 = 180.0 / PI;

// MARK: Projection

impl Wcs {
    /// The sky position shown by `pixel`. A TAN projection is defined everywhere on the plane.
    pub fn sky_coordinate(&self, pixel: PixelPoint) -> SkyCoordinate {
        let mut u = pixel.x - self.crpix.x;
        let mut v = pixel.y - self.crpix.y;
        if let Some(sip) = &self.sip {
            let (distorted_u, distorted_v) = (u + sip.a.value(u, v), v + sip.b.value(u, v));
            u = distorted_u;
            v = distorted_v;
        }
        let x = self.cd.m11 * u + self.cd.m12 * v;
        let y = self.cd.m21 * u + self.cd.m22 * v;

        // Paper II, section 5.1.3: native longitude/latitude of the gnomonic projection, then eq. 2 to the celestial
        // sphere.
        let radius = x.hypot(y);
        let sin_theta = K / K.hypot(radius);
        let cos_theta = radius / K.hypot(radius);
        let sign = self.native_longitude_sign();
        let sin_delta_phi = if radius == 0.0 {
            0.0
        } else {
            sign * x / radius
        };
        let cos_delta_phi = if radius == 0.0 {
            0.0
        } else {
            -sign * y / radius
        };
        let (sin_pole, cos_pole) = (
            (self.crval.dec * RADIANS).sin(),
            (self.crval.dec * RADIANS).cos(),
        );
        let sin_dec = sin_theta * sin_pole + cos_theta * cos_pole * cos_delta_phi;
        let east = -cos_theta * sin_delta_phi;
        let north = sin_theta * cos_pole - cos_theta * sin_pole * cos_delta_phi;
        SkyCoordinate::new(
            self.crval.ra + east.atan2(north) / RADIANS,
            sin_dec.atan2(east.hypot(north)) / RADIANS,
        )
    }

    /// The pixel that shows `sky`, or `None` when the position is on the far hemisphere (90 degrees or more from the
    /// center of the projection) or the matrix cannot be inverted.
    pub fn pixel(&self, sky: SkyCoordinate) -> Option<PixelPoint> {
        let delta_ra = (sky.ra - self.crval.ra) * RADIANS;
        let (sin_dec, cos_dec) = ((sky.dec * RADIANS).sin(), (sky.dec * RADIANS).cos());
        let (sin_pole, cos_pole) = (
            (self.crval.dec * RADIANS).sin(),
            (self.crval.dec * RADIANS).cos(),
        );
        // Paper II eq. 5: sin theta, and cos theta * (sin, cos) of the native longitude measured from the pole's.
        let sin_theta = sin_dec * sin_pole + cos_dec * cos_pole * delta_ra.cos();
        if sin_theta.is_nan() || sin_theta <= 1e-12 {
            return None;
        }
        let s = -cos_dec * delta_ra.sin();
        let c = sin_dec * cos_pole - cos_dec * sin_pole * delta_ra.cos();
        let sign = self.native_longitude_sign();
        let x = K * sign * s / sin_theta;
        let y = -K * sign * c / sin_theta;
        let inverse = self.cd.inverse()?;
        let target = (
            inverse.m11 * x + inverse.m12 * y,
            inverse.m21 * x + inverse.m22 * y,
        );
        let offset = self.undistorted(target)?;
        Some(PixelPoint {
            x: self.crpix.x + offset.0,
            y: self.crpix.y + offset.1,
        })
    }

    /// +1 when the native longitude of the celestial pole is 0 degrees, -1 when it is 180 (Paper II: LONPOLE defaults
    /// to 180 unless the reference point is the north pole, dec0 >= theta0 = 90).
    fn native_longitude_sign(&self) -> f64 {
        if self.crval.dec >= 90.0 { 1.0 } else { -1.0 }
    }

    /// The pixel offsets (u, v) that SIP maps onto `target`, by Newton's method from the AP/BP guess when there is one.
    fn undistorted(&self, target: (f64, f64)) -> Option<(f64, f64)> {
        let Some(sip) = &self.sip else {
            return Some(target);
        };
        let (mut u, mut v) = target;
        if let Some(inverse) = &sip.inverse {
            (u, v) = (
                target.0 + inverse.ap.value(target.0, target.1),
                target.1 + inverse.bp.value(target.0, target.1),
            );
        }
        for _ in 0..50 {
            let residual_u = u + sip.a.value(u, v) - target.0;
            let residual_v = v + sip.b.value(u, v) - target.1;
            let jacobian = Matrix {
                m11: 1.0 + sip.a.derivative_u(u, v),
                m12: sip.a.derivative_v(u, v),
                m21: sip.b.derivative_u(u, v),
                m22: 1.0 + sip.b.derivative_v(u, v),
            };
            let inverse = jacobian.inverse()?;
            let step_u = inverse.m11 * residual_u + inverse.m12 * residual_v;
            let step_v = inverse.m21 * residual_u + inverse.m22 * residual_v;
            u -= step_u;
            v -= step_v;
            if step_u.abs() < 1e-13 * 1.0_f64.max(u.abs())
                && step_v.abs() < 1e-13 * 1.0_f64.max(v.abs())
            {
                break;
            }
        }
        (u.is_finite() && v.is_finite()).then_some((u, v))
    }
}

// MARK: Derived values

impl Wcs {
    /// Arcseconds per pixel: the square root of the area one pixel covers.
    pub fn pixel_scale(&self) -> f64 {
        self.cd.determinant().abs().sqrt() * 3600.0
    }

    /// Whether the picture is a mirror image of the sky: with north up, east is to the right instead of to the left.
    /// (In the top-down pixel space of `ImageBuffer` the CD matrix of a normal picture has a positive determinant.)
    pub fn is_mirrored(&self) -> bool {
        self.cd.determinant() < 0.0
    }

    /// The angle of celestial north against the image's up direction in degrees, counterclockwise on screen (towards
    /// the left edge for a normal picture), in -180...180. 0 means north is up.
    pub fn rotation_degrees(&self) -> f64 {
        // North is the pixel direction d with cd * d = (0, +1)*k; with y running down, up is -y.
        let Some(inverse) = self.cd.inverse() else {
            return 0.0;
        };
        let (dx, dy) = (inverse.m12, inverse.m22);
        let mut angle = (-dy).atan2(dx) * 180.0 / PI - 90.0;
        if angle <= -180.0 {
            angle += 360.0;
        }
        if angle > 180.0 {
            angle -= 360.0;
        }
        angle
    }

    /// The sky position of the image center, between the middle pixels for an even size.
    pub fn center(&self, width: usize, height: usize) -> SkyCoordinate {
        self.sky_coordinate(PixelPoint {
            x: (width as f64 - 1.0) / 2.0,
            y: (height as f64 - 1.0) / 2.0,
        })
    }

    /// The angular size (width, height) of the image in degrees, measured along the middle row and the middle column
    /// from edge to edge.
    pub fn field_size(&self, width: usize, height: usize) -> (f64, f64) {
        let (width, height) = (width as f64, height as f64);
        let middle = PixelPoint {
            x: (width - 1.0) / 2.0,
            y: (height - 1.0) / 2.0,
        };
        let separation = |first: PixelPoint, second: PixelPoint| {
            self.sky_coordinate(first)
                .angular_separation(&self.sky_coordinate(second))
        };
        (
            separation(
                PixelPoint {
                    x: -0.5,
                    y: middle.y,
                },
                PixelPoint {
                    x: width - 0.5,
                    y: middle.y,
                },
            ),
            separation(
                PixelPoint {
                    x: middle.x,
                    y: -0.5,
                },
                PixelPoint {
                    x: middle.x,
                    y: height - 0.5,
                },
            ),
        )
    }
}

// MARK: Following the pixels

impl Wcs {
    /// The WCS of an image whose pixel p' shows what pixel p = `matrix` * p' + `offset` of this image showed: the
    /// description of every crop, flip, rotation, bin and resample. `None` when `matrix` cannot be inverted.
    pub fn remapped(&self, matrix: Matrix, offset: PixelPoint) -> Option<Wcs> {
        let inverse = matrix.inverse()?;
        Some(self.remapped_with_inverse(matrix, inverse, offset))
    }

    fn remapped_with_inverse(&self, matrix: Matrix, inverse: Matrix, offset: PixelPoint) -> Wcs {
        let moved = (self.crpix.x - offset.x, self.crpix.y - offset.y);
        Wcs {
            crval: self.crval,
            crpix: PixelPoint {
                x: inverse.m11 * moved.0 + inverse.m12 * moved.1,
                y: inverse.m21 * moved.0 + inverse.m22 * moved.1,
            },
            cd: self.cd * matrix,
            sip: self
                .sip
                .as_ref()
                .map(|sip| sip.transformed(matrix, inverse)),
        }
    }

    /// The WCS after cutting the image down to the rectangle starting at (`x`, `y`).
    pub fn cropped(&self, x: usize, y: usize) -> Wcs {
        let offset = PixelPoint {
            x: x as f64,
            y: y as f64,
        };
        self.remapped_with_inverse(Matrix::IDENTITY, Matrix::IDENTITY, offset)
    }

    /// The WCS after reordering the pixels with `transform`, for a source of `width` x `height` pixels.
    pub fn transformed(&self, transform: RightAngleTransform, width: usize, height: usize) -> Wcs {
        let origin = transform.source_pixel(0, 0, width, height);
        let step_x = transform.source_pixel(1, 0, width, height);
        let step_y = transform.source_pixel(0, 1, width, height);
        let matrix = Matrix {
            m11: (step_x.0 - origin.0) as f64,
            m12: (step_y.0 - origin.0) as f64,
            m21: (step_x.1 - origin.1) as f64,
            m22: (step_y.1 - origin.1) as f64,
        };
        // A rotation or a flip is an orthogonal matrix, whose inverse is its transpose.
        let inverse = Matrix {
            m11: matrix.m11,
            m12: matrix.m21,
            m21: matrix.m12,
            m22: matrix.m22,
        };
        let offset = PixelPoint {
            x: origin.0 as f64,
            y: origin.1 as f64,
        };
        self.remapped_with_inverse(matrix, inverse, offset)
    }

    /// The WCS of the image with its rows in reverse order.
    pub fn flipped_vertically(&self, height: usize) -> Wcs {
        let flip = Matrix {
            m11: 1.0,
            m12: 0.0,
            m21: 0.0,
            m22: -1.0,
        };
        let offset = PixelPoint {
            x: 0.0,
            y: height as f64 - 1.0,
        };
        // The flip is its own inverse.
        self.remapped_with_inverse(flip, flip, offset)
    }

    /// The WCS after shrinking by `factor` per axis with block averaging (the new pixel (0, 0) is the mean of the old
    /// pixels 0..<factor, so it sits at old coordinate (factor - 1) / 2). `None` for a factor of 0.
    pub fn binned(&self, factor: usize) -> Option<Wcs> {
        let size = factor as f64;
        let matrix = Matrix {
            m11: size,
            m12: 0.0,
            m21: 0.0,
            m22: size,
        };
        let center = (size - 1.0) / 2.0;
        self.remapped(
            matrix,
            PixelPoint {
                x: center,
                y: center,
            },
        )
    }

    // MARK: FITS pixel space

    /// A WCS read from a FITS header, with the values as the file spells them (`crpix` 1-based), into the pixel space
    /// of an `ImageBuffer`. `rows_run_up` is true when the file's first row is the bottom row of the buffer (every
    /// bottom-up FITS file and XISF files, whose keywords follow the FITS convention), false when its rows already
    /// run top-down (`ROWORDER = 'TOP-DOWN'`).
    pub fn from_fits(file: &Wcs, image_height: usize, rows_run_up: bool) -> Wcs {
        let mut zero_based = file.clone();
        zero_based.crpix = PixelPoint {
            x: file.crpix.x - 1.0,
            y: file.crpix.y - 1.0,
        };
        if rows_run_up {
            zero_based.flipped_vertically(image_height)
        } else {
            zero_based
        }
    }

    /// The inverse of [`Wcs::from_fits`]: the values to write as `CRPIX`, `CD` and the SIP cards for an image of this
    /// height.
    pub fn for_fits(&self, image_height: usize, rows_run_up: bool) -> Wcs {
        let mut file = if rows_run_up {
            self.flipped_vertically(image_height)
        } else {
            self.clone()
        };
        file.crpix = PixelPoint {
            x: file.crpix.x + 1.0,
            y: file.crpix.y + 1.0,
        };
        file
    }
}

// MARK: Keywords

impl Wcs {
    /// Whether a FITS keyword belongs to a world coordinate system: `CTYPEn`, `CRVALn`, `CRPIXn`, `CUNITn`, `CDELTn`,
    /// `CROTAn`, `CDi_j`, `PCi_j`, `PVi_m`, `LONPOLE`, `LATPOLE`, `RADESYS`, `EQUINOX`, `WCSAXES` and the SIP keywords
    /// `A_ORDER`, `A_p_q`, `B_...`, `AP_...`, `BP_...`. A geometry operation that cannot follow a world coordinate
    /// system removes all of these, so no stale one is left behind.
    pub fn is_world_coordinate_keyword(keyword: &str) -> bool {
        for prefix in ["CTYPE", "CRVAL", "CRPIX", "CUNIT", "CDELT", "CROTA", "PV"] {
            if let Some(rest) = keyword.strip_prefix(prefix) {
                return !rest.is_empty() && rest.chars().all(|c| c.is_numeric() || c == '_');
            }
        }
        if [
            "LONPOLE", "LATPOLE", "RADESYS", "RADECSYS", "EQUINOX", "WCSAXES",
        ]
        .contains(&keyword)
        {
            return true;
        }
        // `i_j` with one digit each, as in CD1_1 or the SIP coefficient 2_0.
        let is_index_pair = |rest: &str| {
            let chars: Vec<char> = rest.chars().collect();
            chars.len() == 3 && chars[0].is_numeric() && chars[1] == '_' && chars[2].is_numeric()
        };
        for prefix in ["CD", "PC"] {
            if let Some(rest) = keyword.strip_prefix(prefix) {
                return is_index_pair(rest);
            }
        }
        for prefix in ["AP_", "BP_", "A_", "B_"] {
            if let Some(rest) = keyword.strip_prefix(prefix) {
                return rest == "ORDER" || is_index_pair(rest);
            }
        }
        false
    }
}
