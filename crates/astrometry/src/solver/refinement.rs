//! Swift: `Refinement.swift`. The linear TAN model the search needs thousands of times per second, matching of detected
//! stars with reference stars, and the least-squares fits (linear and second-order SIP).

use stack_core::SkyCoordinate;
use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, Term, Wcs};

use crate::vec3::{TangentFrame, Vec3};

pub type P2 = [f64; 2];

fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

/// A TAN solution without distortion: reference sky position (a tangent frame), reference pixel and the 2x2 matrix in degrees
/// per pixel (the `Wcs` convention: pixel offsets times `cd` give the standard coordinates, xi towards increasing right
/// ascension, eta towards north).
#[derive(Debug, Clone, Copy)]
pub struct LinearTan {
    pub frame: TangentFrame,
    pub crpix: P2,
    pub cd: Matrix,
    inverse: Matrix,
}

impl LinearTan {
    pub fn new(frame: TangentFrame, crpix: P2, cd: Matrix) -> Option<LinearTan> {
        let inverse = cd.inverse()?;
        Some(LinearTan {
            frame,
            crpix,
            cd,
            inverse,
        })
    }

    /// The sky position of a pixel.
    pub fn sky_vector(&self, p: P2) -> Vec3 {
        let u = p[0] - self.crpix[0];
        let v = p[1] - self.crpix[1];
        let xi = self.cd.m11 * u + self.cd.m12 * v;
        let eta = self.cd.m21 * u + self.cd.m22 * v;
        self.frame.unproject(xi.to_radians(), eta.to_radians())
    }

    /// The pixel showing a sky position; `None` on the far hemisphere.
    pub fn pixel(&self, v: Vec3) -> Option<P2> {
        let (xi, eta) = self.frame.project(v)?;
        let (xi, eta) = (xi.to_degrees(), eta.to_degrees());
        Some([
            self.crpix[0] + self.inverse.m11 * xi + self.inverse.m12 * eta,
            self.crpix[1] + self.inverse.m21 * xi + self.inverse.m22 * eta,
        ])
    }

    pub fn pixel_scale_arcsec(&self) -> f64 {
        self.cd.determinant().abs().sqrt() * 3600.0
    }

    pub fn wcs(&self) -> Wcs {
        Wcs {
            crval: self.frame.center.sky_coordinate(),
            crpix: PixelPoint {
                x: self.crpix[0],
                y: self.crpix[1],
            },
            cd: self.cd,
            sip: None,
        }
    }

    /// The solution a quad match implies: the similarity transform (scale, rotation, mirroring, shift) that takes the four
    /// pixel positions to the four sky positions in the least-squares sense, with the reference pixel at `center`.
    ///
    /// The fit is done twice: the first one finds the sky position of `center`, the second one repeats it in the tangent
    /// plane there, so the matrix has the orientation that plane has (near a pole the plane at the quad and the plane at the
    /// image centre are rotated against each other by tens of degrees).
    pub fn from_quad(image: &[P2], sky: &[Vec3], mirrored: bool, center: P2) -> Option<LinearTan> {
        if image.len() != 4 || sky.len() != 4 {
            return None;
        }
        let mut centroid = [0.0, 0.0];
        for p in image {
            centroid[0] += p[0] / 4.0;
            centroid[1] += p[1] / 4.0;
        }
        let fit = |plane: &TangentFrame| -> Option<Matrix> {
            // Complex least squares z = a * w, with w the pixel offsets (mirrored: x negated) and z the standard
            // coordinates in degrees.
            let mut numerator = [0.0, 0.0];
            let mut denominator = 0.0;
            let mut mean_z = [0.0, 0.0];
            let mut zs: Vec<P2> = Vec::with_capacity(4);
            for v in sky {
                let (xi, eta) = plane.project(*v)?;
                let z = [xi.to_degrees(), eta.to_degrees()];
                zs.push(z);
                mean_z[0] += z[0] / 4.0;
                mean_z[1] += z[1] / 4.0;
            }
            for i in 0..4 {
                let z = sub(zs[i], mean_z);
                let offset = sub(image[i], centroid);
                let w = [if mirrored { -offset[0] } else { offset[0] }, offset[1]];
                // conj(w) * z
                numerator[0] += w[0] * z[0] + w[1] * z[1];
                numerator[1] += w[0] * z[1] - w[1] * z[0];
                denominator += w[0] * w[0] + w[1] * w[1];
            }
            if denominator <= 0.0 {
                return None;
            }
            let a = [numerator[0] / denominator, numerator[1] / denominator];
            Some(if mirrored {
                Matrix {
                    m11: -a[0],
                    m12: -a[1],
                    m21: -a[1],
                    m22: a[0],
                }
            } else {
                Matrix {
                    m11: a[0],
                    m12: -a[1],
                    m21: a[1],
                    m22: a[0],
                }
            })
        };
        let quad_plane = TangentFrame::new((sky[0] + sky[1] + sky[2] + sky[3]).normalized());
        let first = fit(&quad_plane)?;
        let at_centroid = LinearTan::new(quad_plane, centroid, first)?;
        let centre_plane = TangentFrame::new(at_centroid.sky_vector(center));
        let second = fit(&centre_plane)?;
        LinearTan::new(centre_plane, center, second)
    }
}

/// A detected star paired with a reference star.
#[derive(Debug, Clone, Copy)]
pub struct StarMatch {
    pub star: usize,
    pub reference: usize,
}

pub struct MatchResult {
    pub matches: Vec<StarMatch>,
    /// The number of reference stars inside the frame.
    pub in_frame: usize,
}

/// Pairs every reference star that falls into the frame with the nearest detected star inside its radius, each detected star
/// at most once (the closest pairs win).
pub fn match_stars(
    project: impl Fn(Vec3) -> Option<P2>,
    references: &[Vec3],
    stars: &[P2],
    width: usize,
    height: usize,
    radius: impl Fn(P2) -> f64,
) -> MatchResult {
    struct Candidate {
        distance: f64,
        star: usize,
        reference: usize,
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut in_frame = 0;
    let max_x = width as f64 - 0.5;
    let max_y = height as f64 - 0.5;
    for (r, vector) in references.iter().enumerate() {
        let Some(p) = project(*vector) else { continue };
        if !(p[0] >= -0.5 && p[1] >= -0.5 && p[0] <= max_x && p[1] <= max_y) {
            continue;
        }
        in_frame += 1;
        for (s, star) in stars.iter().enumerate() {
            let d = sub(*star, p);
            let distance = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if distance <= radius(*star) {
                candidates.push(Candidate {
                    distance,
                    star: s,
                    reference: r,
                });
            }
        }
    }
    candidates.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let mut used_stars = vec![false; stars.len()];
    let mut used_references = vec![false; references.len()];
    let mut matches = Vec::new();
    for c in candidates {
        if !used_stars[c.star] && !used_references[c.reference] {
            used_stars[c.star] = true;
            used_references[c.reference] = true;
            matches.push(StarMatch {
                star: c.star,
                reference: c.reference,
            });
        }
    }
    MatchResult { matches, in_frame }
}

/// Root mean square of the distances between the matched stars and the pixels the model puts their references at.
pub fn root_mean_square_linear(
    model: &LinearTan,
    matches: &[StarMatch],
    references: &[Vec3],
    stars: &[P2],
) -> f64 {
    let mut sum = 0.0;
    let mut count = 0;
    for m in matches {
        let Some(p) = model.pixel(references[m.reference]) else {
            continue;
        };
        let d = sub(stars[m.star], p);
        sum += d[0] * d[0] + d[1] * d[1];
        count += 1;
    }
    if count > 0 {
        (sum / f64::from(count)).sqrt()
    } else {
        f64::INFINITY
    }
}

/// Solves the normal equations of `rows` (each row: the basis values) against `values`. `None` when singular.
pub fn least_squares(rows: &[Vec<f64>], values: &[f64]) -> Option<Vec<f64>> {
    let first = rows.first()?;
    let n = first.len();
    if rows.len() < n {
        return None;
    }
    let mut a = vec![0.0; n * n];
    let mut b = vec![0.0; n];
    for (row, value) in rows.iter().zip(values) {
        for i in 0..n {
            b[i] += row[i] * value;
            for j in 0..n {
                a[i * n + j] += row[i] * row[j];
            }
        }
    }
    // Gaussian elimination with partial pivoting.
    for column in 0..n {
        let mut pivot = column;
        for r in column..n {
            if a[r * n + column].abs() > a[pivot * n + column].abs() {
                pivot = r;
            }
        }
        if a[pivot * n + column].abs() <= 1e-12 {
            return None;
        }
        if pivot != column {
            for j in 0..n {
                a.swap(column * n + j, pivot * n + j);
            }
            b.swap(column, pivot);
        }
        for r in (column + 1)..n {
            let factor = a[r * n + column] / a[column * n + column];
            if factor == 0.0 {
                continue;
            }
            for j in column..n {
                a[r * n + j] -= factor * a[column * n + j];
            }
            b[r] -= factor * b[column];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = b[i];
        for j in (i + 1)..n {
            sum -= a[i * n + j] * x[j];
        }
        x[i] = sum / a[i * n + i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

pub struct RefinementResult {
    pub model: LinearTan,
    pub matches: Vec<StarMatch>,
    pub in_frame: usize,
    pub rms_pixels: f64,
    /// The match radius of the last matching round.
    pub radius: f64,
}

/// Least-squares fit of a linear model (reference sky position and 2x2 matrix, reference pixel kept) to the matches. The
/// reference position moves by the constant term of the fit, so the tangent plane follows the stars.
pub fn fit_linear(
    model: &LinearTan,
    matches: &[StarMatch],
    references: &[Vec3],
    stars: &[P2],
) -> Option<LinearTan> {
    if matches.len() < 4 {
        return None;
    }
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut xi: Vec<f64> = Vec::new();
    let mut eta: Vec<f64> = Vec::new();
    for m in matches {
        let Some((px, py)) = model.frame.project(references[m.reference]) else {
            continue;
        };
        let offset = sub(stars[m.star], model.crpix);
        rows.push(vec![1.0, offset[0], offset[1]]);
        xi.push(px.to_degrees());
        eta.push(py.to_degrees());
    }
    let fx = least_squares(&rows, &xi)?;
    let fy = least_squares(&rows, &eta)?;
    let frame = TangentFrame::new(
        model
            .frame
            .unproject(fx[0].to_radians(), fy[0].to_radians()),
    );
    LinearTan::new(
        frame,
        model.crpix,
        Matrix {
            m11: fx[1],
            m12: fx[2],
            m21: fy[1],
            m22: fy[2],
        },
    )
}

/// Matches, fits, narrows the radius and repeats. The first round uses `initial_radius` per star (generous when the model
/// came from four stars only); later rounds use three times the residual, never below `floor` and never above `ceiling` (a
/// wrong model must not widen the radius until everything matches). The last round's matches belong to the returned model.
#[allow(clippy::too_many_arguments)]
pub fn iterate(
    start: &LinearTan,
    references: &[Vec3],
    stars: &[P2],
    width: usize,
    height: usize,
    rounds: usize,
    initial_radius: impl Fn(P2) -> f64,
    floor: f64,
    ceiling: f64,
) -> Option<RefinementResult> {
    let mut model = *start;
    let mut current_radius = floor;
    let mut fixed: Option<f64> = None;
    for _ in 0..rounds {
        let found = match_stars(
            |v| model.pixel(v),
            references,
            stars,
            width,
            height,
            |p| fixed.unwrap_or_else(|| initial_radius(p)),
        );
        model = fit_linear(&model, &found.matches, references, stars)?;
        let rms = root_mean_square_linear(&model, &found.matches, references, stars);
        // The radius only shrinks: a wrong model must not widen it until everything matches.
        current_radius = ceiling.min(floor.max(3.0 * rms));
        fixed = Some(current_radius);
    }
    let last = match_stars(
        |v| model.pixel(v),
        references,
        stars,
        width,
        height,
        |p| fixed.unwrap_or_else(|| initial_radius(p)),
    );
    if last.matches.len() < 4 {
        return None;
    }
    let rms = root_mean_square_linear(&model, &last.matches, references, stars);
    Some(RefinementResult {
        model,
        matches: last.matches,
        in_frame: last.in_frame,
        rms_pixels: rms,
        radius: current_radius,
    })
}

// MARK: SIP

/// Fits a second-order SIP distortion to `matches` and returns the WCS, or `None` when the fit is not stable. The standard
/// coordinates of the matched references are modelled as constant + linear + quadratic terms of the pixel offset (separately
/// for xi and eta); the quadratic terms, multiplied by the inverse of the linear matrix, are the SIP polynomials A and B
/// (`xi = cd * (u + A(u, v), v + B(u, v))`).
pub fn fit_distortion(
    model: &LinearTan,
    matches: &[StarMatch],
    references: &[Vec3],
    stars: &[P2],
    width: usize,
    height: usize,
) -> Option<Wcs> {
    let scale = 0.5 * ((width * width + height * height) as f64).sqrt();
    let mut current = *model;
    let mut quadratic: ([f64; 3], [f64; 3]) = ([0.0; 3], [0.0; 3]);
    for _ in 0..3 {
        let mut rows: Vec<Vec<f64>> = Vec::new();
        let mut xi: Vec<f64> = Vec::new();
        let mut eta: Vec<f64> = Vec::new();
        for m in matches {
            let (px, py) = current.frame.project(references[m.reference])?;
            let offset = sub(stars[m.star], current.crpix);
            let (ox, oy) = (offset[0] / scale, offset[1] / scale);
            rows.push(vec![1.0, ox, oy, ox * ox, ox * oy, oy * oy]);
            xi.push(px.to_degrees());
            eta.push(py.to_degrees());
        }
        let fx = least_squares(&rows, &xi)?;
        let fy = least_squares(&rows, &eta)?;
        let frame = TangentFrame::new(
            current
                .frame
                .unproject(fx[0].to_radians(), fy[0].to_radians()),
        );
        let cd = Matrix {
            m11: fx[1] / scale,
            m12: fx[2] / scale,
            m21: fy[1] / scale,
            m22: fy[2] / scale,
        };
        current = LinearTan::new(frame, current.crpix, cd)?;
        quadratic = ([fx[3], fx[4], fx[5]], [fy[3], fy[4], fy[5]]);
    }
    let inverse = current.cd.inverse()?;
    // Quadratic coefficients per pixel squared, then through the inverse matrix.
    let pixels_squared = scale * scale;
    let p1 = quadratic.0.map(|q| q / pixels_squared);
    let p2 = quadratic.1.map(|q| q / pixels_squared);
    let exponents = [(2u32, 0u32), (1, 1), (0, 2)];
    let mut a_terms: Vec<Term> = Vec::new();
    let mut b_terms: Vec<Term> = Vec::new();
    for (k, e) in exponents.iter().enumerate() {
        a_terms.push(Term {
            p: e.0,
            q: e.1,
            coefficient: inverse.m11 * p1[k] + inverse.m12 * p2[k],
        });
        b_terms.push(Term {
            p: e.0,
            q: e.1,
            coefficient: inverse.m21 * p1[k] + inverse.m22 * p2[k],
        });
    }
    let sip = Sip {
        a: Polynomial::new(2, a_terms),
        b: Polynomial::new(2, b_terms),
        inverse: None,
    };
    // A distortion that moves the corners by more than 4 % of the half diagonal is no lens: refuse it.
    let corner = scale;
    let displacement = [
        sip.a.value(corner, corner),
        sip.b.value(corner, corner),
        sip.a.value(corner, -corner),
        sip.b.value(corner, -corner),
    ]
    .iter()
    .fold(0.0f64, |acc, v| acc.max(v.abs()));
    if displacement > 0.04 * scale {
        return None;
    }
    let mut wcs = current.wcs();
    wcs.sip = Some(sip);
    Some(wcs)
}

/// Root mean square in pixels of the matched stars against a full `Wcs` (with distortion).
pub fn root_mean_square_wcs(
    wcs: &Wcs,
    matches: &[StarMatch],
    references: &[Vec3],
    stars: &[P2],
) -> f64 {
    let mut sum = 0.0;
    let mut count = 0;
    for m in matches {
        let sky: SkyCoordinate = references[m.reference].sky_coordinate();
        let Some(p) = wcs.pixel(sky) else { continue };
        let d = sub(stars[m.star], [p.x, p.y]);
        sum += d[0] * d[0] + d[1] * d[1];
        count += 1;
    }
    if count > 0 {
        (sum / f64::from(count)).sqrt()
    } else {
        f64::INFINITY
    }
}
