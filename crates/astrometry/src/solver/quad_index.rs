//! Swift: `QuadIndex.swift`. One scale band of the quad index: quads whose longest side (AB) measures between
//! `min_diameter` and `max_diameter` degrees.
//!
//! The bands double in size, with a 5 % overlap so a quad at a boundary is in one of them whatever the measurement noise.
//! The smallest band starts at 0.35 degrees: the catalog (V <= 11, about 23 stars per square degree) has fewer than two stars
//! inside a circle of that diameter on average, so smaller quads cannot be built from it.

use super::context::SolveContext;
use super::quad::{CIRCLE_SLACK, Frame, QUANTIZED_LOW, QUANTIZED_SPAN, labellings, quantize_code};
use super::types::PlateSolveFailure;
use crate::coordinate::CatalogCoordinate;
use crate::star_catalog::{CatalogStar, StarCatalog};
use crate::vec3::{TangentFrame, Vec3};

pub const FIRST_DIAMETER: f64 = 0.35;
pub const BAND_COUNT: usize = 7;
pub const DIAMETER_RATIO: f64 = 2.1;
/// The index keeps at most this many of the brightest stars per cell of `cell_size` (a uniform star density, Lang et al.
/// 2010 section 4.1), a cell being half of the band's smallest quad diameter wide.
pub const STARS_PER_CELL: usize = 2;
pub const CELL_FRACTION: f64 = 0.5;

/// Every star A is the anchor of quads with its brightest partners B (further than itself in brightness order, at a distance
/// inside the band); each AB pair gets the pairs among its brightest stars inside the circle. A whole-sky index is thin
/// (2 partners x 3 inner stars = at most 6 quads per star) because it holds millions of quads; a patch around a hinted
/// pointing is dense (4 x 4 = at most 24), which matters in small or sparse fields where an image holds few quads.
#[derive(Debug, Clone, Copy)]
pub struct Thinning {
    pub partners: usize,
    pub inner_stars: usize,
}

impl Thinning {
    pub const WHOLE_SKY: Thinning = Thinning {
        partners: 2,
        inner_stars: 3,
    };
    pub const PATCH: Thinning = Thinning {
        partners: 4,
        inner_stars: 4,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QuadBandSpec {
    pub index: usize,
}

impl QuadBandSpec {
    pub fn min_diameter(&self) -> f64 {
        FIRST_DIAMETER * 2f64.powi(self.index as i32)
    }
    pub fn max_diameter(&self) -> f64 {
        self.min_diameter() * DIAMETER_RATIO
    }
    pub fn cell_size(&self) -> f64 {
        CELL_FRACTION * self.min_diameter()
    }
}

/// The part of the sky an index covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SkyRegion {
    WholeSky,
    Cone {
        center: CatalogCoordinate,
        radius_degrees: f64,
    },
}

/// A built index of one band: the selected stars and all their quads in a bucket grid over the 4-D code space.
#[derive(Debug)]
pub struct QuadBand {
    pub spec: QuadBandSpec,
    pub region: SkyRegion,
    /// The selected stars, brightest first.
    pub vectors: Vec<Vec3>,
    ids: Vec<[u32; 4]>,
    codes: Vec<[u16; 4]>,
    bucket_start: Vec<u32>,
    grid_size: usize,
}

impl QuadBand {
    pub fn quad_count(&self) -> usize {
        self.ids.len()
    }

    pub fn build(
        spec: QuadBandSpec,
        region: SkyRegion,
        catalog: &StarCatalog,
        context: &SolveContext,
    ) -> Result<QuadBand, PlateSolveFailure> {
        let thinning = match region {
            SkyRegion::WholeSky => Thinning::WHOLE_SKY,
            SkyRegion::Cone { .. } => Thinning::PATCH,
        };
        let selected = select_stars(spec, region, catalog, context)?;
        let vectors: Vec<Vec3> = selected.iter().map(|s| s.vector).collect();
        let neighbours = VoxelGrid::new(
            &vectors,
            2.0 * (spec.max_diameter().to_radians() / 2.0).sin(),
        );

        let mut quad_ids: Vec<[u32; 4]> = Vec::new();
        let mut quad_codes: Vec<[u16; 4]> = Vec::new();
        let cos_min = spec.min_diameter().to_radians().cos();
        let cos_max = spec.max_diameter().to_radians().cos();
        let mut local: Vec<(usize, f64)> = Vec::new();
        let mut partners: Vec<usize> = Vec::new();
        let mut inside: Vec<usize> = Vec::new();

        for a in 0..vectors.len() {
            if a & 255 == 0 {
                context.checkpoint()?;
            }
            let va = vectors[a];
            local.clear();
            neighbours.for_each_neighbour(va, |j| {
                if j != a {
                    let d = va.dot(vectors[j]);
                    if d >= cos_max {
                        local.push((j, d));
                    }
                }
            });
            // The brightest partners further down the brightness order.
            partners.clear();
            for &(index, dot) in &local {
                if index > a && dot <= cos_min {
                    if partners.len() < thinning.partners {
                        partners.push(index);
                        partners.sort_unstable();
                    } else if index < partners[partners.len() - 1] {
                        let last = partners.len() - 1;
                        partners[last] = index;
                        partners.sort_unstable();
                    }
                }
            }
            for &b in &partners {
                let vb = vectors[b];
                let middle = (va + vb).normalized();
                let half_separation = va.dot(vb).clamp(-1.0, 1.0).acos() / 2.0;
                let cap_cos = (half_separation * (1.0 + CIRCLE_SLACK)).cos();
                inside.clear();
                for &(index, _) in &local {
                    if index != b && vectors[index].dot(middle) >= cap_cos {
                        inside.push(index);
                    }
                }
                if inside.len() < 2 {
                    continue;
                }
                inside.sort_unstable();

                // Plane coordinates around the middle of AB; keep the first inner stars strictly inside the circle.
                let plane = TangentFrame::new(middle);
                let planar = |v: Vec3| plane.project(v).map(|(xi, eta)| [xi, eta]);
                let (Some(pa), Some(pb)) = (planar(va), planar(vb)) else {
                    continue;
                };
                let Some(frame) = Frame::new(pa, pb) else {
                    continue;
                };
                let mut chosen: Vec<(usize, [f64; 2])> = Vec::new();
                for &j in &inside {
                    let Some(pj) = planar(vectors[j]) else {
                        continue;
                    };
                    let mapped = frame.map(pj);
                    if Frame::is_inside(mapped, -CIRCLE_SLACK) {
                        chosen.push((j, mapped));
                    }
                    if chosen.len() == thinning.inner_stars {
                        break;
                    }
                }
                if chosen.len() < 2 {
                    continue;
                }
                for i in 0..chosen.len() - 1 {
                    for k in (i + 1)..chosen.len() {
                        let Some(labelled) =
                            labellings(chosen[i].1, chosen[k].1, 0.0).first().copied()
                        else {
                            continue;
                        };
                        let members = [a as u32, b as u32, chosen[i].0 as u32, chosen[k].0 as u32];
                        let o = labelled.order;
                        quad_ids.push([
                            members[o[0] as usize],
                            members[o[1] as usize],
                            members[o[2] as usize],
                            members[o[3] as usize],
                        ]);
                        quad_codes.push(quantize_code(labelled.code));
                    }
                }
            }
        }
        context.checkpoint()?;
        Ok(QuadBand::assemble(
            spec, region, vectors, quad_ids, quad_codes,
        ))
    }

    fn assemble(
        spec: QuadBandSpec,
        region: SkyRegion,
        vectors: Vec<Vec3>,
        quad_ids: Vec<[u32; 4]>,
        quad_codes: Vec<[u16; 4]>,
    ) -> QuadBand {
        let n = quad_ids.len();
        // The code space cells: about two quads per cell of the whole cube, which the ordering rules fill to about one eighth.
        let grid = ((((n.max(1) * 2) as f64).sqrt().sqrt()) as usize).clamp(4, 40);
        let mut counts = vec![0u32; grid * grid * grid * grid + 1];
        let mut keys = vec![0i32; n];
        for i in 0..n {
            let key = cell_key(quad_codes[i], grid);
            keys[i] = key as i32;
            counts[key + 1] += 1;
        }
        for i in 1..counts.len() {
            counts[i] += counts[i - 1];
        }
        let mut fill = counts.clone();
        let mut sorted_ids = vec![[0u32; 4]; n];
        let mut sorted_codes = vec![[0u16; 4]; n];
        for i in 0..n {
            let key = keys[i] as usize;
            let slot = fill[key] as usize;
            fill[key] += 1;
            sorted_ids[slot] = quad_ids[i];
            sorted_codes[slot] = quad_codes[i];
        }
        QuadBand {
            spec,
            region,
            vectors,
            ids: sorted_ids,
            codes: sorted_codes,
            bucket_start: counts,
            grid_size: grid,
        }
    }

    /// Calls `body` with the four star indices (in A, B, C, D order) of every quad whose code lies within `tolerance` (a
    /// Euclidean distance in code space) of `code`. Stops at the first error `body` returns.
    pub fn for_each_candidate<E>(
        &self,
        code: [f64; 4],
        tolerance: f64,
        body: &mut dyn FnMut([u32; 4]) -> Result<(), E>,
    ) -> Result<(), E> {
        let grid = self.grid_size;
        let tolerance_q = tolerance / QUANTIZED_SPAN * 65535.0;
        let center = code.map(|c| (c - QUANTIZED_LOW) / QUANTIZED_SPAN * 65535.0);
        let range = |value: f64| {
            let lo = ((value - tolerance_q) / 65536.0 * grid as f64).floor();
            let hi = ((value + tolerance_q) / 65536.0 * grid as f64).floor();
            let lo = lo.clamp(0.0, (grid - 1) as f64) as usize;
            let hi = hi.clamp(0.0, (grid - 1) as f64) as usize;
            lo..=hi.max(lo)
        };
        let limit = tolerance_q * tolerance_q;
        for c0 in range(center[0]) {
            for c1 in range(center[1]) {
                for c2 in range(center[2]) {
                    for c3 in range(center[3]) {
                        let key = ((c0 * grid + c1) * grid + c2) * grid + c3;
                        let end = self.bucket_start[key + 1] as usize;
                        let mut i = self.bucket_start[key] as usize;
                        while i < end {
                            let q = self.codes[i];
                            let dx = f64::from(q[0]) - center[0];
                            let dy = f64::from(q[1]) - center[1];
                            let dz = f64::from(q[2]) - center[2];
                            let dw = f64::from(q[3]) - center[3];
                            if dx * dx + dy * dy + dz * dz + dw * dw <= limit {
                                body(self.ids[i])?;
                            }
                            i += 1;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

fn cell(quantized: u16, grid: usize) -> usize {
    (grid - 1).min(usize::from(quantized) * grid / 65536)
}

fn cell_key(c: [u16; 4], grid: usize) -> usize {
    ((cell(c[0], grid) * grid + cell(c[1], grid)) * grid + cell(c[2], grid)) * grid
        + cell(c[3], grid)
}

// MARK: Star selection

struct SelectedStar {
    vector: Vec3,
}

/// The brightest `STARS_PER_CELL` stars of every cell of the band's grid (rows of equal height, as many columns per row as the
/// row's circumference allows), brightest first.
fn select_stars(
    spec: QuadBandSpec,
    region: SkyRegion,
    catalog: &StarCatalog,
    context: &SolveContext,
) -> Result<Vec<SelectedStar>, PlateSolveFailure> {
    let cell_size = spec.cell_size();
    let rows = ((180.0 / cell_size).ceil() as usize).max(1);
    let row_height = 180.0 / rows as f64;
    let mut columns: Vec<usize> = Vec::with_capacity(rows);
    let mut row_offset: Vec<usize> = Vec::with_capacity(rows);
    let mut total = 0;
    for row in 0..rows {
        let middle = (-90.0 + (row as f64 + 0.5) * row_height).to_radians();
        let count = ((360.0 * middle.cos() / cell_size).round() as i64).max(1) as usize;
        row_offset.push(total);
        columns.push(count);
        total += count;
    }
    let per_cell = STARS_PER_CELL;
    let mut magnitude = vec![f32::INFINITY; total * per_cell];
    let mut ra = vec![0.0f64; total * per_cell];
    let mut dec = vec![0.0f64; total * per_cell];

    let mut seen: usize = 0;
    let mut failure: Option<PlateSolveFailure> = None;
    let mut insert = |star: CatalogStar| {
        seen += 1;
        if seen & 0x3FFFF == 0
            && failure.is_none()
            && let Err(error) = context.checkpoint()
        {
            failure = Some(error);
        }
        let row = (((star.dec_degrees + 90.0) / row_height) as usize).min(rows - 1);
        let column =
            ((star.ra_degrees / 360.0 * columns[row] as f64) as usize).min(columns[row] - 1);
        let base = (row_offset[row] + column) * per_cell;
        let m = star.magnitude as f32;
        if m >= magnitude[base + per_cell - 1] {
            return;
        }
        let mut slot = per_cell - 1;
        while slot > 0 && magnitude[base + slot - 1] > m {
            magnitude[base + slot] = magnitude[base + slot - 1];
            ra[base + slot] = ra[base + slot - 1];
            dec[base + slot] = dec[base + slot - 1];
            slot -= 1;
        }
        magnitude[base + slot] = m;
        ra[base + slot] = star.ra_degrees;
        dec[base + slot] = star.dec_degrees;
    };
    match region {
        SkyRegion::WholeSky => catalog.for_each_star(&mut insert),
        SkyRegion::Cone {
            center,
            radius_degrees,
        } => catalog.for_each_star_in_cone(center, radius_degrees, f64::INFINITY, &mut insert),
    }
    if let Some(error) = failure {
        return Err(error);
    }

    let mut order: Vec<usize> = (0..magnitude.len())
        .filter(|&i| magnitude[i].is_finite())
        .collect();
    // Brightest first; the position breaks ties so the same sky always gives the same index.
    order.sort_by(|&a, &b| {
        magnitude[a]
            .partial_cmp(&magnitude[b])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                ra[a]
                    .partial_cmp(&ra[b])
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(
                dec[a]
                    .partial_cmp(&dec[b])
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    Ok(order
        .into_iter()
        .map(|i| SelectedStar {
            vector: Vec3::from_degrees(ra[i], dec[i]),
        })
        .collect())
}

/// Unit vectors in a 3-D grid of voxels at least as wide as the search distance, so all neighbours of a point are in its own
/// voxel or the 26 around it.
struct VoxelGrid {
    edge: f64,
    dimension: usize,
    start: Vec<u32>,
    items: Vec<u32>,
}

impl VoxelGrid {
    fn new(vectors: &[Vec3], edge: f64) -> VoxelGrid {
        let edge = edge.max(1e-3);
        let dimension = (2.0 / edge).ceil() as usize + 1;
        let mut counts = vec![0u32; dimension * dimension * dimension + 1];
        let mut keys = vec![0i32; vectors.len()];
        for (i, v) in vectors.iter().enumerate() {
            let key = Self::key(*v, edge, dimension);
            keys[i] = key as i32;
            counts[key + 1] += 1;
        }
        for i in 1..counts.len() {
            counts[i] += counts[i - 1];
        }
        let mut fill = counts.clone();
        let mut items = vec![0u32; vectors.len()];
        for (i, key) in keys.iter().enumerate() {
            let key = *key as usize;
            items[fill[key] as usize] = i as u32;
            fill[key] += 1;
        }
        VoxelGrid {
            edge,
            dimension,
            start: counts,
            items,
        }
    }

    fn coordinate(value: f64, edge: f64, dimension: usize) -> usize {
        (((value + 1.0) / edge) as i64).clamp(0, dimension as i64 - 1) as usize
    }

    fn key(v: Vec3, edge: f64, dimension: usize) -> usize {
        (Self::coordinate(v.x, edge, dimension) * dimension
            + Self::coordinate(v.y, edge, dimension))
            * dimension
            + Self::coordinate(v.z, edge, dimension)
    }

    fn for_each_neighbour(&self, v: Vec3, mut body: impl FnMut(usize)) {
        let d = self.dimension;
        let cx = Self::coordinate(v.x, self.edge, d);
        let cy = Self::coordinate(v.y, self.edge, d);
        let cz = Self::coordinate(v.z, self.edge, d);
        for x in cx.saturating_sub(1)..=(d - 1).min(cx + 1) {
            for y in cy.saturating_sub(1)..=(d - 1).min(cy + 1) {
                for z in cz.saturating_sub(1)..=(d - 1).min(cz + 1) {
                    let key = (x * d + y) * d + z;
                    let range = self.start[key] as usize..self.start[key + 1] as usize;
                    for item in &self.items[range] {
                        body(*item as usize);
                    }
                }
            }
        }
    }
}
