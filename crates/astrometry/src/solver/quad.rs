//! Swift: `Quad.swift` and `ImageQuads.swift`. The geometric hash code of four points, after Lang, Hogg, Mierle, Blanton &
//! Roweis 2010 (AJ 139, 1782, section 3.1).
//!
//! Four points A, B, C, D are named so that A and B are the most widely separated pair and C and D lie inside the circle with
//! diameter AB. In the frame where A = (0, 0) and B = (1, 1) (a similarity transform, so it does not depend on the position,
//! orientation or scale of the points) C and D have coordinates (xC, yC) and (xD, yD): the four numbers are the code.
//! Swapping A and B or C and D describes the same four points, so the labelling is fixed by the paper's rule xC <= xD and
//! xC + xD <= 1, which makes the code unique. A mirrored copy of the points has a different code, so a matcher tries the
//! image both as it is and mirrored.

pub type P2 = [f64; 2];

/// How far outside the circle a point may lie and still count as inside. A catalog quad is built with a negative slack
/// (strictly inside), an image quad with a positive one, so the centroid noise of a point near the circle cannot turn a
/// match into a miss.
pub const CIRCLE_SLACK: f64 = 0.03;

/// The code range after the ordering rules: coordinates lie in [-0.21, 1.21], quantised into 16 bits.
pub const QUANTIZED_LOW: f64 = -0.25;
pub const QUANTIZED_SPAN: f64 = 1.5;

#[derive(Debug, Clone, Copy)]
pub struct Labelled {
    /// xC, yC, xD, yD.
    pub code: [f64; 4],
    /// For positions A, B, C, D of the code: which of the four input points plays that part.
    pub order: [u8; 4],
}

/// The similarity transform that sends A to (0, 0) and B to (1, 1).
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    origin: P2,
    kr: f64,
    ki: f64,
}

impl Frame {
    /// `None` when A and B coincide.
    pub fn new(a: P2, b: P2) -> Option<Frame> {
        let ab = [b[0] - a[0], b[1] - a[1]];
        let length2 = ab[0] * ab[0] + ab[1] * ab[1];
        if length2 <= 0.0 {
            return None;
        }
        // z -> (z - A) * (1 + i) / (B - A), as complex numbers.
        Some(Frame {
            origin: a,
            kr: (ab[0] + ab[1]) / length2,
            ki: (ab[0] - ab[1]) / length2,
        })
    }

    #[inline]
    pub fn map(&self, p: P2) -> P2 {
        let r = [p[0] - self.origin[0], p[1] - self.origin[1]];
        [
            r[0] * self.kr - r[1] * self.ki,
            r[0] * self.ki + r[1] * self.kr,
        ]
    }

    /// Whether a mapped point lies inside the circle with diameter AB made `slack` bigger (positive) or smaller (negative).
    #[inline]
    pub fn is_inside(p: P2, slack: f64) -> bool {
        (p[0] - 0.5) * (p[0] - 0.5) + (p[1] - 0.5) * (p[1] - 0.5)
            <= 0.5 * (1.0 + slack) * (1.0 + slack)
    }
}

/// The frame coordinates of C and D, or `None` when A and B coincide or C or D lies outside the circle.
pub fn frame_coordinates(a: P2, b: P2, c: P2, d: P2, slack: f64) -> Option<(P2, P2)> {
    let frame = Frame::new(a, b)?;
    let (mc, md) = (frame.map(c), frame.map(d));
    (Frame::is_inside(mc, slack) && Frame::is_inside(md, slack)).then_some((mc, md))
}

/// The labellings of the frame coordinates that obey xC <= xD and xC + xD <= 1, each with `tolerance` of slack. With a
/// tolerance of 0 exactly one comes back (the first when a tie makes two of them valid); with a positive tolerance every
/// labelling that a noisy measurement could have landed in comes back, at most four.
pub fn labellings(c: P2, d: P2, tolerance: f64) -> Vec<Labelled> {
    let mut result = Vec::new();
    // Index 0 = A, 1 = B, 2 = C, 3 = D of the input.
    for swap_ab in [false, true] {
        let c1 = if swap_ab { [1.0 - c[0], 1.0 - c[1]] } else { c };
        let d1 = if swap_ab { [1.0 - d[0], 1.0 - d[1]] } else { d };
        for swap_cd in [false, true] {
            let (first, second) = if swap_cd { (d1, c1) } else { (c1, d1) };
            if !(first[0] <= second[0] + tolerance && first[0] + second[0] <= 1.0 + tolerance) {
                continue;
            }
            let order = [
                if swap_ab { 1 } else { 0 },
                if swap_ab { 0 } else { 1 },
                if swap_cd { 3 } else { 2 },
                if swap_cd { 2 } else { 3 },
            ];
            result.push(Labelled {
                code: [first[0], first[1], second[0], second[1]],
                order,
            });
            if tolerance == 0.0 {
                return result;
            }
        }
    }
    result
}

#[inline]
pub fn quantize(value: f64) -> u16 {
    ((value - QUANTIZED_LOW) / QUANTIZED_SPAN * 65535.0)
        .round()
        .clamp(0.0, 65535.0) as u16
}

pub fn quantize_code(code: [f64; 4]) -> [u16; 4] {
    [
        quantize(code[0]),
        quantize(code[1]),
        quantize(code[2]),
        quantize(code[3]),
    ]
}

// MARK: Quads of the detected stars

/// A quad of detected stars: indices into the star list (brightest first), A and B the farthest pair.
#[derive(Debug, Clone, Copy)]
pub struct ImageQuad {
    pub stars: [usize; 4],
    /// Length of AB in pixels.
    pub diameter: f64,
    /// The highest star index, i.e. how faint the faintest member is: quads of low rank are tried first.
    pub rank: usize,
}

/// All quads of `points` (brightest first) whose AB is between `min_diameter` and `max_diameter` pixels long, ordered by
/// rank, so quads of the brightest stars come first and quads grow with the star list (the progressive order of Lang et al.
/// 2010, section 3.1 and 4.2). At most `limit` quads are returned, `max_inside` bounds the brightest stars of the circle
/// that form pairs (Swift default 10).
pub fn generate_image_quads(
    points: &[P2],
    min_diameter: f64,
    max_diameter: f64,
    max_inside: usize,
    limit: usize,
) -> Vec<ImageQuad> {
    let mut buckets: Vec<Vec<ImageQuad>> = vec![Vec::new(); points.len()];
    let minimum2 = min_diameter * min_diameter;
    let maximum2 = max_diameter * max_diameter;
    let mut inside: Vec<usize> = Vec::new();
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            let d = [points[j][0] - points[i][0], points[j][1] - points[i][1]];
            let length2 = d[0] * d[0] + d[1] * d[1];
            if !(length2 >= minimum2 && length2 <= maximum2) {
                continue;
            }
            let Some(frame) = Frame::new(points[i], points[j]) else {
                continue;
            };
            inside.clear();
            for (k, point) in points.iter().enumerate() {
                if k != i && k != j && Frame::is_inside(frame.map(*point), CIRCLE_SLACK) {
                    inside.push(k);
                    if inside.len() == max_inside {
                        break;
                    }
                }
            }
            if inside.len() < 2 {
                continue;
            }
            let diameter = length2.sqrt();
            for p in 0..inside.len() - 1 {
                for q in (p + 1)..inside.len() {
                    let rank = j.max(inside[q]);
                    buckets[rank].push(ImageQuad {
                        stars: [i, j, inside[p], inside[q]],
                        diameter,
                        rank,
                    });
                }
            }
        }
    }
    let mut result: Vec<ImageQuad> = Vec::new();
    for bucket in buckets {
        result.extend(bucket);
        if result.len() >= limit {
            result.truncate(limit);
            return result;
        }
    }
    result
}
