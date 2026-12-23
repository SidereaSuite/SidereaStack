//! Swift: `Mosaic/MosaicPlacement.swift`. Where the tiles go on the mosaic canvas (SIDEREA-156): the plate solution places them, and
//! the stars in the overlaps only refine that.

use crate::l10n::tr_log;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use stack_core::Star;
use stack_core::WarpGrid;
use stack_core::wcs::PixelPoint;

use super::TileId;
use super::background::{LeastSquares, PairKey};
use super::grid::{MosaicGrid, PixelRect, TileFootprint};
use crate::log_text::LogText;

/// The small shift a tile gets on top of its plate solution so that its stars meet the neighbours' at the seams: a shift, a
/// rotation and a scale change about the center of the tile's box on the canvas, all small (see [`MosaicPlacement::refine`] for the
/// bounds).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SeamCorrection {
    /// Canvas pixels, at the center of the tile.
    pub dx: f64,
    pub dy: f64,
    /// Radians.
    pub rotation: f64,
    /// Relative: 0.001 grows the tile by 0.1 %.
    pub scale: f64,
}

impl SeamCorrection {
    pub const NONE: SeamCorrection = SeamCorrection {
        dx: 0.0,
        dy: 0.0,
        rotation: 0.0,
        scale: 0.0,
    };

    /// How far the correction moves what is at the canvas position (`x`, `y`), for a tile whose box is centered at `center`.
    pub fn displacement(&self, x: f64, y: f64, center: (f64, f64)) -> (f64, f64) {
        let (rx, ry) = (x - center.0, y - center.1);
        (
            self.dx - self.rotation * ry + self.scale * rx,
            self.dy + self.rotation * rx + self.scale * ry,
        )
    }
}

/// A star found in two tiles of a mosaic, as the two tiles measured it (each in its own pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarMatch {
    /// In the tile that is `first` in the `PairKey`.
    pub first: Star,
    /// In the tile that is `second`.
    pub second: Star,
}

/// What [`MosaicPlacement::refine`] found out.
#[derive(Debug, Clone)]
pub struct Refinement {
    pub corrections: BTreeMap<TileId, SeamCorrection>,
    /// The stars the tiles share, outliers left out, for every pair of overlapping tiles with enough of them.
    pub matches: BTreeMap<PairKey, Vec<StarMatch>>,
    /// Tiles whose stars disagreed with their plate solution by more than a correction may take: they keep their solution as it is.
    pub dropped: BTreeMap<TileId, LogText>,
}

pub struct MosaicPlacement;

#[derive(Clone, Copy)]
struct CanvasStar {
    star: Star,
    x: f64,
    y: f64,
}

#[derive(Clone)]
struct Observation {
    first: TileId,
    second: TileId,
    a: CanvasStar,
    b: CanvasStar,
}

impl MosaicPlacement {
    /// A correction beyond these bounds is not trusted: stars are not allowed to override the plate solution, only to polish it.
    pub const MAXIMUM_SHIFT: f64 = 4.0;
    pub const MAXIMUM_ROTATION: f64 = 0.05 * std::f64::consts::PI / 180.0;
    pub const MAXIMUM_SCALE: f64 = 0.002;
    /// A pair of tiles needs this many stars in common.
    pub const MINIMUM_MATCHES: usize = 8;

    /// The center of a tile's box on the canvas, the point its correction turns and scales about.
    pub fn center_of(box_: &PixelRect) -> (f64, f64) {
        (
            box_.x as f64 + (box_.width - 1) as f64 / 2.0,
            box_.y as f64 + (box_.height - 1) as f64 / 2.0,
        )
    }

    // MARK: - Resampling grid

    /// Where each pixel of the tile's box on the canvas looks into the tile: the canvas pixel, moved back by the correction, is a sky
    /// position, and the tile's own WCS (SIP included) says which of its pixels shows that. Exact at every 16th pixel, bilinear in
    /// between (the error of a 2nd-order SIP stays under 0.01 px). The grid has the size of the tile's box (`mosaic.boxes`), not of
    /// the canvas. `None` when the tile has no box on the canvas.
    pub fn grid(
        tile: &TileFootprint,
        mosaic: &MosaicGrid,
        correction: SeamCorrection,
    ) -> Option<WarpGrid> {
        let box_ = mosaic.boxes.get(&tile.tile)?;
        if box_.width <= 0 || box_.height <= 0 {
            return None;
        }
        let middle = Self::center_of(box_);
        WarpGrid::new(
            box_.width as usize,
            box_.height as usize,
            WarpGrid::DEFAULT_SPACING,
            |x, y| {
                let canvas_x = x + box_.x as f64;
                let canvas_y = y + box_.y as f64;
                let moved = correction.displacement(canvas_x, canvas_y, middle);
                let sky = mosaic.wcs.sky_coordinate(PixelPoint {
                    x: canvas_x - moved.0,
                    y: canvas_y - moved.1,
                });
                let pixel = tile.wcs.pixel(sky)?;
                Some((pixel.x, pixel.y))
            },
        )
        .ok()
    }

    // MARK: - Refinement

    /// Matches the stars the tiles have in common and solves a small shift, rotation and scale per tile that brings them together.
    ///
    /// `stars[tile]` are the stars of the tile's stack in its own pixels, `rms` the plate solution's residual per tile in arcseconds
    /// (which widens the search radius). The reference tile does not move; the corrections are fitted to all pairs at once, so there
    /// is no drift along a chain of tiles. Two rounds of 3 sigma rejection leave out false matches. A tile whose correction exceeds
    /// the bounds (4 px, 0.05 degrees, 0.2 %) gets none and a note for the log; the others are then fitted again with it fixed.
    pub fn refine(
        stars: &BTreeMap<TileId, Vec<Star>>,
        footprints: &[TileFootprint],
        mosaic: &MosaicGrid,
        rms: &BTreeMap<TileId, f64>,
    ) -> Refinement {
        let tiles: Vec<TileId> = footprints
            .iter()
            .map(|footprint| footprint.tile.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let footprint_of: BTreeMap<&str, &TileFootprint> = footprints
            .iter()
            .map(|footprint| (footprint.tile.as_str(), footprint))
            .collect();

        // The stars on the canvas, by tile.
        let mut on_canvas: BTreeMap<&str, Vec<CanvasStar>> = BTreeMap::new();
        for tile in &tiles {
            let Some(footprint) = footprint_of.get(tile.as_str()) else {
                continue;
            };
            let list = stars
                .get(tile)
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(|star| {
                    let sky = footprint.wcs.sky_coordinate(PixelPoint {
                        x: star.x,
                        y: star.y,
                    });
                    let point = mosaic.wcs.pixel(sky)?;
                    Some(CanvasStar {
                        star: *star,
                        x: point.x,
                        y: point.y,
                    })
                })
                .collect();
            on_canvas.insert(tile.as_str(), list);
        }

        // Stars both tiles of an overlapping pair see, as mutual nearest neighbours within the search radius.
        let mut observations: BTreeMap<PairKey, Vec<Observation>> = BTreeMap::new();
        let arcseconds_per_pixel = mosaic.wcs.pixel_scale();
        for i in 0..tiles.len() {
            for j in (i + 1)..tiles.len() {
                let (first, second) = (&tiles[i], &tiles[j]);
                let (Some(box_a), Some(box_b)) =
                    (mosaic.boxes.get(first), mosaic.boxes.get(second))
                else {
                    continue;
                };
                let left = box_a.x.max(box_b.x);
                let top = box_a.y.max(box_b.y);
                let right = (box_a.x + box_a.width).min(box_b.x + box_b.width);
                let bottom = (box_a.y + box_a.height).min(box_b.y + box_b.height);
                if left >= right || top >= bottom {
                    continue;
                }
                let inside = |star: &&CanvasStar| {
                    star.x >= left as f64 - 0.5
                        && star.x < right as f64 - 0.5
                        && star.y >= top as f64 - 0.5
                        && star.y < bottom as f64 - 0.5
                };
                let a: Vec<CanvasStar> = on_canvas
                    .get(first.as_str())
                    .map(|list| list.iter().filter(inside).copied().collect())
                    .unwrap_or_default();
                let b: Vec<CanvasStar> = on_canvas
                    .get(second.as_str())
                    .map(|list| list.iter().filter(inside).copied().collect())
                    .unwrap_or_default();
                let radius = 3.0_f64.max(
                    3.0 * (rms.get(first).copied().unwrap_or(0.0)
                        + rms.get(second).copied().unwrap_or(0.0))
                        / arcseconds_per_pixel,
                );
                let a_points: Vec<(f64, f64)> = a.iter().map(|star| (star.x, star.y)).collect();
                let b_points: Vec<(f64, f64)> = b.iter().map(|star| (star.x, star.y)).collect();
                let pairs = Self::mutual_neighbours(&a_points, &b_points, radius);
                if pairs.len() < Self::MINIMUM_MATCHES {
                    continue;
                }
                observations.insert(
                    PairKey::new(first, second),
                    pairs
                        .iter()
                        .map(|&(index_a, index_b)| Observation {
                            first: first.clone(),
                            second: second.clone(),
                            a: a[index_a],
                            b: b[index_b],
                        })
                        .collect(),
                );
            }
        }

        // Fit, throw out what disagrees, and fix the tiles whose correction is not believed.
        let mut fixed: BTreeSet<TileId> = BTreeSet::from([mosaic.reference_tile.clone()]);
        let mut dropped: BTreeMap<TileId, LogText> = BTreeMap::new();
        let mut corrections: BTreeMap<TileId, SeamCorrection>;
        let mut inliers: BTreeMap<PairKey, Vec<Observation>>;
        loop {
            let free: Vec<&TileId> = tiles.iter().filter(|tile| !fixed.contains(*tile)).collect();
            let column: BTreeMap<&str, usize> = free
                .iter()
                .enumerate()
                .map(|(index, tile)| (tile.as_str(), index))
                .collect();
            let unknowns = 4 * free.len();
            corrections = BTreeMap::new();
            // The stars of a tile that is not used do not pull its neighbours either.
            let usable: BTreeMap<PairKey, Vec<Observation>> = observations
                .iter()
                .filter(|(key, _)| {
                    !dropped.contains_key(&key.first) && !dropped.contains_key(&key.second)
                })
                .map(|(key, list)| (key.clone(), list.clone()))
                .collect();
            inliers = usable.clone();
            if unknowns == 0 {
                break;
            }

            // Unknowns per tile: dx, dy, and the rotation and scale in pixels at a distance of `reach` from the center.
            let reach: BTreeMap<&str, f64> = free
                .iter()
                .map(|tile| {
                    let box_ = mosaic.boxes.get(*tile).copied().unwrap_or(PixelRect {
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 1,
                    });
                    (
                        tile.as_str(),
                        (box_.width.max(box_.height) as f64 / 2.0).max(1.0),
                    )
                })
                .collect();
            // (unknown, coefficient for x, coefficient for y)
            let terms = |tile: &str, star: &CanvasStar, sign: f64| -> Vec<(usize, f64, f64)> {
                let (Some(&k), Some(box_), Some(&r)) =
                    (column.get(tile), mosaic.boxes.get(tile), reach.get(tile))
                else {
                    return Vec::new();
                };
                let middle = Self::center_of(box_);
                let (rx, ry) = ((star.x - middle.0) / r, (star.y - middle.1) / r);
                vec![
                    (4 * k, sign, 0.0),
                    (4 * k + 1, 0.0, sign),
                    (4 * k + 2, -sign * ry, sign * rx),
                    (4 * k + 3, sign * rx, sign * ry),
                ]
            };

            let mut solution = vec![0.0_f64; unknowns];
            for round in 0..3 {
                let mut normal = vec![0.0_f64; unknowns * unknowns];
                let mut right = vec![0.0_f64; unknowns];
                let mut count = 0usize;
                for observation in inliers.values().flatten() {
                    // delta_first(a) - delta_second(b) = b - a, one equation per axis.
                    let mut rows = terms(&observation.first, &observation.a, 1.0);
                    rows.extend(terms(&observation.second, &observation.b, -1.0));
                    for axis in 0..2 {
                        let target = if axis == 0 {
                            observation.b.x - observation.a.x
                        } else {
                            observation.b.y - observation.a.y
                        };
                        let entries: Vec<(usize, f64)> = rows
                            .iter()
                            .map(|row| (row.0, if axis == 0 { row.1 } else { row.2 }))
                            .collect();
                        for &(i, ci) in &entries {
                            right[i] += ci * target;
                            for &(j, cj) in &entries {
                                normal[i * unknowns + j] += ci * cj;
                            }
                        }
                    }
                    count += 1;
                }
                if count == 0 {
                    break;
                }
                for i in 0..unknowns {
                    normal[i * unknowns + i] += 1e-3 * count as f64;
                }
                if let Some(solved) = LeastSquares::solve(&normal, &right, unknowns) {
                    solution = solved;
                }
                if round >= 2 {
                    break;
                }

                // Leave out the matches that stay further from agreeing than 3 sigma (and at least a quarter pixel).
                let misfit = |observation: &Observation| -> f64 {
                    let mut shift = (0.0_f64, 0.0_f64);
                    for (tile, star, sign) in [
                        (&observation.first, &observation.a, 1.0),
                        (&observation.second, &observation.b, -1.0),
                    ] {
                        let (Some(&k), Some(box_), Some(&r)) = (
                            column.get(tile.as_str()),
                            mosaic.boxes.get(tile),
                            reach.get(tile.as_str()),
                        ) else {
                            continue;
                        };
                        let moved = Self::correction_from(&solution, k, r).displacement(
                            star.x,
                            star.y,
                            Self::center_of(box_),
                        );
                        shift.0 += sign * moved.0;
                        shift.1 += sign * moved.1;
                    }
                    (shift.0 - (observation.b.x - observation.a.x))
                        .hypot(shift.1 - (observation.b.y - observation.a.y))
                };
                let mut deviations: Vec<f64> = usable.values().flatten().map(&misfit).collect();
                deviations.sort_by(f64::total_cmp);
                let sigma = 1.4826
                    * if deviations.is_empty() {
                        0.0
                    } else {
                        deviations[deviations.len() / 2]
                    };
                let limit = (3.0 * sigma).max(0.25);
                inliers = usable
                    .iter()
                    .map(|(key, list)| {
                        (
                            key.clone(),
                            list.iter()
                                .filter(|item| misfit(item) <= limit)
                                .cloned()
                                .collect(),
                        )
                    })
                    .collect();
            }

            for tile in &free {
                let k = column[tile.as_str()];
                corrections.insert(
                    (*tile).clone(),
                    Self::correction_from(&solution, k, reach[tile.as_str()]),
                );
            }
            // A tile whose stars ask for more than a correction may do keeps its plate solution. Only the worst one at a time: its
            // neighbours were pulled along by its stars, and may be fine once it is fixed.
            let excess = |tile: &TileId| -> f64 {
                let c = corrections[tile];
                (c.dx.hypot(c.dy) / Self::MAXIMUM_SHIFT)
                    .max(c.rotation.abs() / Self::MAXIMUM_ROTATION)
                    .max(c.scale.abs() / Self::MAXIMUM_SCALE)
            };
            // The first of equally bad ones, like Swift's `max(by:)`.
            let mut worst: Option<&TileId> = None;
            for tile in &free {
                if worst.is_none_or(|current| excess(current) < excess(tile)) {
                    worst = Some(tile);
                }
            }
            let Some(worst) = worst.filter(|tile| excess(tile) > 1.0) else {
                break;
            };
            fixed.insert(worst.clone());
            dropped.insert(
                worst.clone(),
                tr_log(
                    "%@: seam stars disagree with the plate solution, not used",
                    &[&worst],
                ),
            );
        }

        let mut all: BTreeMap<TileId, SeamCorrection> = tiles
            .iter()
            .map(|tile| (tile.clone(), SeamCorrection::NONE))
            .collect();
        for (tile, correction) in corrections {
            all.insert(tile, correction);
        }
        let mut matches: BTreeMap<PairKey, Vec<StarMatch>> = BTreeMap::new();
        for (key, list) in &observations {
            // The stars of a tile that is not used could not be checked against the fit; the brightness scale takes the median of
            // them anyway.
            let kept: &[Observation] =
                if !dropped.contains_key(&key.first) && !dropped.contains_key(&key.second) {
                    inliers.get(key).map(Vec::as_slice).unwrap_or_default()
                } else {
                    list
                };
            if kept.len() >= Self::MINIMUM_MATCHES {
                matches.insert(
                    key.clone(),
                    kept.iter()
                        .map(|item| StarMatch {
                            first: item.a.star,
                            second: item.b.star,
                        })
                        .collect(),
                );
            }
        }
        Refinement {
            corrections: all,
            matches,
            dropped,
        }
    }

    fn correction_from(solution: &[f64], k: usize, reach: f64) -> SeamCorrection {
        SeamCorrection {
            dx: solution[4 * k],
            dy: solution[4 * k + 1],
            rotation: solution[4 * k + 2] / reach,
            scale: solution[4 * k + 3] / reach,
        }
    }

    /// Pairs (index in `a`, index in `b`) of points that are each other's nearest neighbour and closer than `radius`.
    pub fn mutual_neighbours(
        a: &[(f64, f64)],
        b: &[(f64, f64)],
        radius: f64,
    ) -> Vec<(usize, usize)> {
        if a.is_empty() || b.is_empty() {
            return Vec::new();
        }
        // A hash grid with cells of the radius: the nearest neighbour within the radius is in the 3 x 3 cells around.
        type Cell = (i64, i64);
        let cell_of = |point: (f64, f64)| -> Cell {
            (
                (point.0 / radius).floor() as i64,
                (point.1 / radius).floor() as i64,
            )
        };
        let nearest = |point: (f64, f64),
                       points: &[(f64, f64)],
                       grid: &HashMap<Cell, Vec<usize>>|
         -> Option<usize> {
            let home = cell_of(point);
            let mut best: Option<(usize, f64)> = None;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    for &index in grid.get(&(home.0 + dx, home.1 + dy)).into_iter().flatten() {
                        let distance = (points[index].0 - point.0).hypot(points[index].1 - point.1);
                        if distance <= radius && best.is_none_or(|(_, current)| distance < current)
                        {
                            best = Some((index, distance));
                        }
                    }
                }
            }
            best.map(|(index, _)| index)
        };
        let mut grid_a: HashMap<Cell, Vec<usize>> = HashMap::new();
        let mut grid_b: HashMap<Cell, Vec<usize>> = HashMap::new();
        for (index, point) in a.iter().enumerate() {
            grid_a.entry(cell_of(*point)).or_default().push(index);
        }
        for (index, point) in b.iter().enumerate() {
            grid_b.entry(cell_of(*point)).or_default().push(index);
        }
        let mut pairs = Vec::new();
        for (i, point) in a.iter().enumerate() {
            let Some(j) = nearest(*point, b, &grid_b) else {
                continue;
            };
            if nearest(b[j], a, &grid_a) == Some(i) {
                pairs.push((i, j));
            }
        }
        pairs
    }
}
