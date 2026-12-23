//! Swift: `Mosaic/MosaicBackground.swift`. Matching the levels of the tiles of a mosaic (SIDEREA-156): every tile gets one scale and,
//! per channel, a level plane, so that the tiles agree wherever they overlap. The integration normalizes each tile to its own first
//! frame only, so tiles of different exposure time, transparency or sky glow sit at different levels.
//!
//! Dictionaries of the Swift code are `BTreeMap`s here, so the same data always gives the same sums (and the same fit).

use crate::l10n::tr_log;
use std::collections::{BTreeMap, BTreeSet};

use stack_core::ImageBuffer;

use super::TileId;
use super::grid::PixelRect;
use crate::log_text::LogText;

/// One cell of the 64 px grid laid over the mosaic canvas (the cell at canvas pixel (x, y) has column x / 64 and row y / 64).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BoxIndex {
    pub column: i64,
    pub row: i64,
}

impl BoxIndex {
    pub fn new(column: i64, row: i64) -> BoxIndex {
        BoxIndex { column, row }
    }
}

/// Two tiles, in a fixed order, so `PairKey::new(a, b) == PairKey::new(b, a)`. Whatever is kept per pair lists the values of `first`
/// before those of `second`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PairKey {
    pub first: TileId,
    pub second: TileId,
}

impl PairKey {
    pub fn new(a: &str, b: &str) -> PairKey {
        let (first, second) = if a <= b { (a, b) } else { (b, a) };
        PairKey {
            first: first.to_string(),
            second: second.to_string(),
        }
    }
}

/// What a tile shows in every box of the canvas grid it fills well enough: the robust background per channel and the box's noise.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStatistics {
    pub tile: TileId,
    /// Per channel, the background of the box (median with the stars rejected).
    pub medians: BTreeMap<BoxIndex, Vec<f32>>,
    /// The noise of the box, from the luminance (the mean of the channels).
    pub sigma: BTreeMap<BoxIndex, f32>,
}

impl BoxStatistics {
    pub fn new(tile: impl Into<TileId>) -> BoxStatistics {
        BoxStatistics {
            tile: tile.into(),
            medians: BTreeMap::new(),
            sigma: BTreeMap::new(),
        }
    }
}

/// A level plane `offset + slope_u * u + slope_v * v` over the canvas, `u` and `v` running from -1 (left, top) to 1 (right, bottom).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Plane {
    pub offset: f64,
    pub slope_u: f64,
    pub slope_v: f64,
}

/// What it takes to bring one tile to the level of the others: `scale * value + plane(x, y)` per channel, and the noise of the tile
/// after scaling (which is what its blend weight is made of).
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundModel {
    /// One factor for all channels: the brightness of the tile against the reference tile's.
    pub scale: f64,
    /// One plane per channel.
    pub planes: Vec<Plane>,
    /// The standard deviation of the tile's background after scaling.
    pub noise: f64,
    pub canvas_width: usize,
    pub canvas_height: usize,
}

impl BackgroundModel {
    pub fn new(
        scale: f64,
        planes: Vec<Plane>,
        noise: f64,
        canvas_width: usize,
        canvas_height: usize,
    ) -> BackgroundModel {
        BackgroundModel {
            scale,
            planes,
            noise,
            canvas_width,
            canvas_height,
        }
    }

    /// Scale 1, planes of 0 and noise 1 for `channels` channels: no change.
    pub fn identity(channels: usize, canvas_width: usize, canvas_height: usize) -> BackgroundModel {
        BackgroundModel::new(
            1.0,
            vec![Plane::default(); channels],
            1.0,
            canvas_width,
            canvas_height,
        )
    }

    /// `u` of the canvas column `x`: the middle of the pixel on a scale from -1 to 1.
    pub fn u(&self, x: i64) -> f64 {
        (2.0 * x as f64 + 1.0) / self.canvas_width as f64 - 1.0
    }

    /// `v` of the canvas row `y`.
    pub fn v(&self, y: i64) -> f64 {
        (2.0 * y as f64 + 1.0) / self.canvas_height as f64 - 1.0
    }

    /// The plane of `channel` at the canvas pixel (`x`, `y`). Panics for a channel the model has no plane for.
    pub fn plane(&self, channel: usize, x: i64, y: i64) -> f64 {
        let plane = self.planes[channel];
        plane.offset + plane.slope_u * self.u(x) + plane.slope_v * self.v(y)
    }
}

/// The first element of `items` that is greatest by `less` (Swift's `max(by:)` keeps the first of equal elements, Rust's `max_by`
/// the last).
fn first_max_by<T: Copy>(items: &[T], less: impl Fn(T, T) -> bool) -> Option<T> {
    let mut best = *items.first()?;
    for &item in &items[1..] {
        if less(best, item) {
            best = item;
        }
    }
    Some(best)
}

pub struct MosaicBackground;

impl MosaicBackground {
    /// The edge of a box of the grid, in canvas pixels.
    pub const BOX_SIZE: i64 = 64;

    /// A box counts if this share of its pixels has data.
    const REQUIRED_SHARE: f64 = 0.8;
    /// A pixel of a tile counts as data if the coverage is at least this.
    const REQUIRED_COVERAGE: f32 = 0.5;

    // MARK: - Measuring

    /// The statistics of a tile that was resampled into its box on the canvas.
    ///
    /// `image` is the tile's box image (NaN where the tile has no data), `coverage` one value per pixel of it; a pixel with NaN in any
    /// channel or a coverage below 0.5 is no data. Only boxes of the grid with 80 % of their pixels (cut off at the canvas' edge) as
    /// data are measured.
    ///
    /// Panics when `image` does not have the size of `box_` or `coverage` has not one value per pixel: the caller made both from the
    /// same box, so that is a bug, never a property of the data.
    pub fn measure(
        tile: &str,
        image: &ImageBuffer,
        coverage: &[f32],
        box_: PixelRect,
        canvas_width: usize,
        canvas_height: usize,
    ) -> BoxStatistics {
        assert!(
            image.width() as i64 == box_.width && image.height() as i64 == box_.height,
            "The image does not fill the box"
        );
        assert_eq!(
            coverage.len(),
            image.pixels_per_channel(),
            "One coverage value per pixel"
        );
        let mut statistics = BoxStatistics::new(tile);
        if box_.width <= 0 || box_.height <= 0 {
            return statistics;
        }
        let size = Self::BOX_SIZE;
        let channels = image.channel_count();
        let plane = image.pixels_per_channel();
        let pixels = image.pixels();
        let mut values: Vec<Vec<f32>> = vec![Vec::new(); channels];
        let mut luminance: Vec<f32> = Vec::new();
        for row in (box_.y / size)..=((box_.y + box_.height - 1) / size) {
            for column in (box_.x / size)..=((box_.x + box_.width - 1) / size) {
                // The cell cut off at the canvas' edge, and the part of it the box covers.
                let (x0, x1) = (
                    column * size,
                    ((column + 1) * size).min(canvas_width as i64),
                );
                let (y0, y1) = (row * size, ((row + 1) * size).min(canvas_height as i64));
                let total = (x1 - x0) * (y1 - y0);
                if total <= 0 {
                    continue;
                }
                for list in &mut values {
                    list.clear();
                }
                luminance.clear();
                for y in y0.max(box_.y)..y1.min(box_.y + box_.height) {
                    for x in x0.max(box_.x)..x1.min(box_.x + box_.width) {
                        let index = ((y - box_.y) * box_.width + (x - box_.x)) as usize;
                        if coverage[index] < Self::REQUIRED_COVERAGE || coverage[index].is_nan() {
                            continue;
                        }
                        let mut sum = 0.0_f32;
                        let mut is_data = true;
                        for channel in 0..channels {
                            let value = pixels[channel * plane + index];
                            if value.is_nan() {
                                is_data = false;
                                break;
                            }
                            sum += value;
                        }
                        if !is_data {
                            continue;
                        }
                        for (channel, list) in values.iter_mut().enumerate() {
                            list.push(pixels[channel * plane + index]);
                        }
                        luminance.push(sum / channels as f32);
                    }
                }
                if (luminance.len() as f64) < Self::REQUIRED_SHARE * total as f64 {
                    continue;
                }
                let index = BoxIndex::new(column, row);
                statistics.medians.insert(
                    index,
                    values.iter().map(|list| Self::robust(list).0).collect(),
                );
                statistics.sigma.insert(index, Self::robust(&luminance).1);
            }
        }
        statistics
    }

    /// The background level and noise of `values`: the median after three rounds of throwing out what is far above it (stars) or far
    /// below it. The thresholds are asymmetric, stars stand out upward only. The noise is 1.4826 times the median absolute deviation.
    pub fn robust(values: &[f32]) -> (f32, f32) {
        let mut kept = values.to_vec();
        for _ in 0..3 {
            let (median, sigma) = Self::spread(&kept);
            if sigma <= 0.0 || sigma.is_nan() {
                break;
            }
            let next: Vec<f32> = kept
                .iter()
                .copied()
                .filter(|&value| value <= median + 2.5 * sigma && value >= median - 4.0 * sigma)
                .collect();
            if next.len() >= kept.len() || next.is_empty() {
                break;
            }
            kept = next;
        }
        Self::spread(&kept)
    }

    fn spread(values: &[f32]) -> (f32, f32) {
        if values.is_empty() {
            return (0.0, 0.0);
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f32::total_cmp);
        let median = Self::median_of_sorted(&sorted);
        let mut deviations: Vec<f32> = values.iter().map(|value| (value - median).abs()).collect();
        deviations.sort_by(f32::total_cmp);
        (median, 1.4826 * Self::median_of_sorted(&deviations))
    }

    fn median_of_sorted(sorted: &[f32]) -> f32 {
        let middle = sorted.len() / 2;
        if sorted.len() % 2 == 1 {
            sorted[middle]
        } else {
            (sorted[middle - 1] + sorted[middle]) / 2.0
        }
    }

    /// The noise of a tile after scaling: the median of its boxes' noise times the scale. `None` if no box was measured.
    pub fn noise(statistics: &BoxStatistics, scale: f64) -> Option<f64> {
        if statistics.sigma.is_empty() {
            return None;
        }
        let mut sorted: Vec<f32> = statistics.sigma.values().copied().collect();
        sorted.sort_by(f32::total_cmp);
        Some(f64::from(Self::median_of_sorted(&sorted)) * scale)
    }

    // MARK: - Scale

    /// Rounds of Huber re-weighting after the plain fit, at most; the fit stops earlier when it no longer moves.
    const REWEIGHTING_ROUNDS: usize = 30;
    /// A scale is only believed with this many matched stars.
    pub const MINIMUM_STARS: usize = 10;
    /// The scales that are believed.
    pub const SCALE_RANGE: std::ops::RangeInclusive<f64> = 0.5..=2.0;
    /// A slope along one axis needs the overlap to reach over this many different box columns (rows): in one the slope cannot be
    /// told from the level.
    pub const MINIMUM_SLOPE_BOXES: usize = 2;

    /// The brightness of every tile against the reference's: the factor that makes a star as bright in a tile as in its neighbour.
    ///
    /// `matched_flux[pair]` lists the flux of the same star in the pair's `first` and `second` tile. A pair gives the median of the
    /// logs of the ratios, and all pairs together are fitted at once (least squares in the log, weighted by the number of stars, the
    /// reference's log fixed at 0), so a chain of tiles does not drift. A pair needs 10 stars. A scale outside 0.5...2 is not
    /// believed: the worst such tile keeps scale 1 and drops out of the fit with all its pairs, and the others are fitted again,
    /// because its neighbours were pulled along by it (and a tile that only it linked to the reference cannot be compared any more).
    /// A tile no believed pair reaches from the reference keeps scale 1 as well; both come with a note for the log.
    pub fn scales(
        matched_flux: &BTreeMap<PairKey, Vec<(f32, f32)>>,
        reference: &str,
    ) -> (BTreeMap<TileId, f64>, BTreeMap<TileId, LogText>) {
        let mut tiles: BTreeSet<&str> = BTreeSet::new();
        tiles.insert(reference);
        for key in matched_flux.keys() {
            tiles.insert(&key.first);
            tiles.insert(&key.second);
        }
        let others: Vec<TileId> = tiles
            .iter()
            .filter(|tile| **tile != reference)
            .map(|tile| tile.to_string())
            .collect();

        // The believed pairs: s_first f_first = s_second f_second, so x_first - x_second = d, in the log.
        struct Link<'a> {
            first: &'a str,
            second: &'a str,
            difference: f64,
            weight: f64,
        }
        let mut links: Vec<Link> = Vec::new();
        for (key, pairs) in matched_flux {
            let logs: Vec<f64> = pairs
                .iter()
                .filter(|(first, second)| *first > 0.0 && *second > 0.0)
                .map(|(first, second)| (f64::from(*second) / f64::from(*first)).ln())
                .collect();
            if logs.len() < Self::MINIMUM_STARS {
                continue;
            }
            links.push(Link {
                first: &key.first,
                second: &key.second,
                difference: median_of(&logs),
                weight: logs.len() as f64,
            });
        }

        let mut rejected: BTreeMap<&str, f64> = BTreeMap::new(); // the scale that was found, by tile
        let mut log_scales: BTreeMap<&str, f64>;
        loop {
            let active: Vec<&Link> = links
                .iter()
                .filter(|link| {
                    !rejected.contains_key(link.first) && !rejected.contains_key(link.second)
                })
                .collect();
            // Tiles that a chain of believed pairs reaches from the reference.
            let mut linked: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for link in &active {
                linked.entry(link.first).or_default().push(link.second);
                linked.entry(link.second).or_default().push(link.first);
            }
            let mut reached: BTreeSet<&str> = BTreeSet::new();
            reached.insert(reference);
            let mut queue = vec![reference];
            while let Some(tile) = queue.pop() {
                for &next in linked.get(tile).into_iter().flatten() {
                    if reached.insert(next) {
                        queue.push(next);
                    }
                }
            }

            let free: Vec<&str> = others
                .iter()
                .map(String::as_str)
                .filter(|tile| reached.contains(tile))
                .collect();
            let column: BTreeMap<&str, usize> = free
                .iter()
                .enumerate()
                .map(|(index, &tile)| (tile, index))
                .collect();
            let n = free.len();
            let mut normal = vec![0.0_f64; n * n];
            let mut right = vec![0.0_f64; n];
            for link in &active {
                let i = column.get(link.first).copied();
                let j = column.get(link.second).copied();
                if let Some(i) = i {
                    normal[i * n + i] += link.weight;
                    right[i] += link.weight * link.difference;
                }
                if let Some(j) = j {
                    normal[j * n + j] += link.weight;
                    right[j] -= link.weight * link.difference;
                }
                if let (Some(i), Some(j)) = (i, j) {
                    normal[i * n + j] -= link.weight;
                    normal[j * n + i] -= link.weight;
                }
            }
            for i in 0..n {
                normal[i * n + i] += 1e-9;
            }
            let solution = LeastSquares::solve(&normal, &right, n).unwrap_or_else(|| vec![0.0; n]);
            log_scales = free
                .iter()
                .map(|&tile| (tile, solution[column[tile]]))
                .collect();

            let outside: Vec<&str> = free
                .iter()
                .copied()
                .filter(|tile| !Self::SCALE_RANGE.contains(&log_scales[tile].exp()))
                .collect();
            let Some(worst) =
                first_max_by(&outside, |a, b| log_scales[a].abs() < log_scales[b].abs())
            else {
                break;
            };
            rejected.insert(worst, log_scales[worst].exp());
        }

        let mut scales: BTreeMap<TileId, f64> = BTreeMap::new();
        scales.insert(reference.to_string(), 1.0);
        let mut notes: BTreeMap<TileId, LogText> = BTreeMap::new();
        for tile in &others {
            if let Some(found) = rejected.get(tile.as_str()) {
                scales.insert(tile.clone(), 1.0);
                notes.insert(
                    tile.clone(),
                    tr_log("%@: brightness scale %.2f is out of the usable range, brightness scale 1 used", &[&tile, &format!("{:.2}", found)]),
                );
            } else if let Some(log_scale) = log_scales.get(tile.as_str()) {
                scales.insert(tile.clone(), log_scale.exp());
            } else {
                scales.insert(tile.clone(), 1.0);
                notes.insert(
                    tile.clone(),
                    tr_log("%@: too few matched stars to compare its brightness, brightness scale 1 used", &[&tile]),
                );
            }
        }
        (scales, notes)
    }

    // MARK: - Level planes

    /// Solves the level planes of all tiles at once, one set of equations per channel, and returns each tile's model.
    ///
    /// In every box two tiles share, `scale_i * m_i + P_i - scale_j * m_j - P_j` should be 0. The planes of all tiles are fitted
    /// together (the reference's fixed at 0), robustly: rounds of Huber weights (threshold 1.5 sigma of the residuals; boxes beyond 5
    /// sigma drop out; until the fit settles) keep boxes with a nebula or a galaxy in them from pulling the fit. A tile gets a slope
    /// along u (or v) only if the boxes it shares with others span a quarter of its width (or height) and at least two box columns
    /// (rows); a narrow strip cannot tell a slope across it. `canvas_width` and `canvas_height` give `u` and `v` their scale.
    /// `native_noise` is the noise of a tile before scaling, measured on its stack in its own pixels (resampling would smooth it); a
    /// tile without an entry gets the noise of its boxes in `statistics`.
    pub fn solve(
        statistics: &[BoxStatistics],
        scales: &BTreeMap<TileId, f64>,
        native_noise: &BTreeMap<TileId, f64>,
        reference: &str,
        channels: usize,
        canvas_width: usize,
        canvas_height: usize,
    ) -> BTreeMap<TileId, BackgroundModel> {
        let mut tiles: Vec<&str> = statistics
            .iter()
            .map(|statistics| statistics.tile.as_str())
            .filter(|tile| *tile != reference)
            .collect();
        tiles.sort_unstable();
        tiles.dedup();
        let by_tile: BTreeMap<&str, &BoxStatistics> = statistics
            .iter()
            .map(|statistics| (statistics.tile.as_str(), statistics))
            .collect();
        let scale = |tile: &str| scales.get(tile).copied().unwrap_or(1.0);

        let model = |tile: &str, planes: Vec<Plane>| -> BackgroundModel {
            let noise = native_noise
                .get(tile)
                .map(|native| native * scale(tile))
                .or_else(|| {
                    by_tile
                        .get(tile)
                        .and_then(|own| MosaicBackground::noise(own, scale(tile)))
                })
                .unwrap_or(1.0);
            BackgroundModel {
                scale: scale(tile),
                planes,
                noise: if noise > 0.0 { noise } else { 1.0 },
                canvas_width,
                canvas_height,
            }
        };

        // The boxes two tiles have in common.
        struct Pair<'a> {
            first: &'a str,
            second: &'a str,
            index: BoxIndex,
        }
        let mut owners: BTreeMap<BoxIndex, Vec<&str>> = BTreeMap::new();
        for tile in statistics {
            for index in tile.medians.keys() {
                owners.entry(*index).or_default().push(&tile.tile);
            }
        }
        let mut pairs: Vec<Pair> = Vec::new();
        for (index, list) in &owners {
            if list.len() <= 1 {
                continue;
            }
            let mut sorted = list.clone();
            sorted.sort_unstable();
            for a in 0..sorted.len() {
                for b in (a + 1)..sorted.len() {
                    pairs.push(Pair {
                        first: sorted[a],
                        second: sorted[b],
                        index: *index,
                    });
                }
            }
        }
        // A fixed order, so the same data gives the same fit.
        pairs.sort_by(|a, b| {
            (a.first, a.second, a.index.row, a.index.column).cmp(&(
                b.first,
                b.second,
                b.index.row,
                b.index.column,
            ))
        });

        // Which slopes a tile may have.
        let span = |values: &[i64]| -> usize {
            match (values.iter().min(), values.iter().max()) {
                (Some(low), Some(high)) => (high - low + 1) as usize,
                _ => 0,
            }
        };
        let mut allows_slope: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
        for &tile in &tiles {
            let Some(own) = by_tile.get(tile) else {
                continue;
            };
            if own.medians.is_empty() {
                continue;
            }
            let shared: Vec<BoxIndex> = pairs
                .iter()
                .filter(|pair| pair.first == tile || pair.second == tile)
                .map(|pair| pair.index)
                .collect();
            let own_columns = span(&own.medians.keys().map(|k| k.column).collect::<Vec<_>>());
            let own_rows = span(&own.medians.keys().map(|k| k.row).collect::<Vec<_>>());
            // A quarter of the tile, and at least two different columns (rows): on a short tile a quarter is a single one, and the
            // level and the slope cannot be told apart in a single column.
            let tells_slope = |values: Vec<i64>, own: usize| -> bool {
                span(&values) as f64 >= 0.25 * own as f64
                    && values.iter().collect::<BTreeSet<_>>().len() >= Self::MINIMUM_SLOPE_BOXES
            };
            allows_slope.insert(
                tile,
                (
                    tells_slope(shared.iter().map(|k| k.column).collect(), own_columns),
                    tells_slope(shared.iter().map(|k| k.row).collect(), own_rows),
                ),
            );
        }

        let mut models: BTreeMap<TileId, BackgroundModel> = BTreeMap::new();
        let identity = vec![Plane::default(); channels];
        models.insert(reference.to_string(), model(reference, identity.clone()));
        let mut planes: BTreeMap<&str, Vec<Plane>> =
            tiles.iter().map(|&tile| (tile, identity.clone())).collect();

        // Unknowns: offset, then slope u and v where allowed, per tile.
        struct Position {
            offset: usize,
            u: Option<usize>,
            v: Option<usize>,
        }
        let mut layout: BTreeMap<&str, Position> = BTreeMap::new();
        let mut unknowns = 0usize;
        for &tile in &tiles {
            let slopes = allows_slope.get(tile).copied().unwrap_or((false, false));
            let offset = unknowns;
            unknowns += 1;
            let mut u = None;
            let mut v = None;
            if slopes.0 {
                u = Some(unknowns);
                unknowns += 1;
            }
            if slopes.1 {
                v = Some(unknowns);
                unknowns += 1;
            }
            layout.insert(tile, Position { offset, u, v });
        }

        if unknowns > 0 && !pairs.is_empty() {
            for channel in 0..channels {
                // One equation per shared box: sum of coefficients * unknowns = difference of the scaled levels.
                struct Equation {
                    terms: Vec<(usize, f64)>,
                    target: f64,
                }
                let mut equations: Vec<Equation> = Vec::with_capacity(pairs.len());
                for pair in &pairs {
                    let medians = |tile: &str| -> Option<f64> {
                        by_tile
                            .get(tile)?
                            .medians
                            .get(&pair.index)?
                            .get(channel)
                            .map(|&value| f64::from(value))
                    };
                    let (Some(a), Some(b)) = (medians(pair.first), medians(pair.second)) else {
                        continue;
                    };
                    let size = Self::BOX_SIZE as f64;
                    let u =
                        2.0 * (pair.index.column as f64 + 0.5) * size / canvas_width as f64 - 1.0;
                    let v = 2.0 * (pair.index.row as f64 + 0.5) * size / canvas_height as f64 - 1.0;
                    let mut terms: Vec<(usize, f64)> = Vec::new();
                    for (tile, sign) in [(pair.first, 1.0), (pair.second, -1.0)] {
                        let Some(position) = layout.get(tile) else {
                            continue;
                        };
                        terms.push((position.offset, sign));
                        if let Some(column) = position.u {
                            terms.push((column, sign * u));
                        }
                        if let Some(column) = position.v {
                            terms.push((column, sign * v));
                        }
                    }
                    // P_first - P_second = scale_second * m_second - scale_first * m_first
                    let target = scale(pair.second) * b - scale(pair.first) * a;
                    equations.push(Equation { terms, target });
                }
                if equations.is_empty() {
                    continue;
                }

                let mut weights = vec![1.0_f64; equations.len()];
                let mut solution = vec![0.0_f64; unknowns];
                for round in 0..=Self::REWEIGHTING_ROUNDS {
                    let mut normal = vec![0.0_f64; unknowns * unknowns];
                    let mut right = vec![0.0_f64; unknowns];
                    for (equation, &weight) in equations.iter().zip(&weights) {
                        for &(i, ci) in &equation.terms {
                            right[i] += weight * ci * equation.target;
                            for &(j, cj) in &equation.terms {
                                normal[i * unknowns + j] += weight * ci * cj;
                            }
                        }
                    }
                    let ridge = 1e-6 * equations.len() as f64;
                    for i in 0..unknowns {
                        normal[i * unknowns + i] += ridge;
                    }
                    let previous = solution.clone();
                    solution = LeastSquares::solve(&normal, &right, unknowns).unwrap_or(solution);
                    let change = previous
                        .iter()
                        .zip(&solution)
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0_f64, f64::max);
                    if round >= Self::REWEIGHTING_ROUNDS || change <= 1e-9 {
                        break;
                    }
                    let residuals: Vec<f64> = equations
                        .iter()
                        .map(|equation| {
                            equation
                                .terms
                                .iter()
                                .fold(equation.target, |sum, &(i, c)| sum - c * solution[i])
                        })
                        .collect();
                    let center = median_of(&residuals);
                    let deviations: Vec<f64> =
                        residuals.iter().map(|r| (r - center).abs()).collect();
                    let sigma = 1.4826 * median_of(&deviations);
                    // Huber weights; a box further than 5 sigma off is out altogether, or a few bright objects would still tilt
                    // the plane.
                    let spread = sigma.max(1e-5);
                    let threshold = 1.5 * spread;
                    weights = residuals
                        .iter()
                        .map(|r| {
                            if r.abs() <= threshold {
                                1.0
                            } else if r.abs() > 5.0 * spread {
                                0.0
                            } else {
                                threshold / r.abs()
                            }
                        })
                        .collect();
                }
                for &tile in &tiles {
                    let Some(position) = layout.get(tile) else {
                        continue;
                    };
                    if let Some(own) = planes.get_mut(tile) {
                        own[channel] = Plane {
                            offset: solution[position.offset],
                            slope_u: position.u.map_or(0.0, |index| solution[index]),
                            slope_v: position.v.map_or(0.0, |index| solution[index]),
                        };
                    }
                }
            }
        }
        for &tile in &tiles {
            let own = planes.remove(tile).unwrap_or_else(|| identity.clone());
            models.insert(tile.to_string(), model(tile, own));
        }
        models
    }
}

/// The median of a non-empty list.
fn median_of(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    }
}

/// Small dense least-squares systems, as the mosaic's fits make them (a handful of unknowns per tile).
pub struct LeastSquares;

impl LeastSquares {
    /// Solves `normal * x = right` for the symmetric `count` x `count` matrix `normal` (row-major) by Gaussian elimination with
    /// pivoting. `None` if the matrix is singular.
    pub fn solve(normal: &[f64], right: &[f64], count: usize) -> Option<Vec<f64>> {
        let n = count;
        if n == 0 {
            return Some(Vec::new());
        }
        let mut a = normal.to_vec();
        let mut b = right.to_vec();
        for column in 0..n {
            let mut pivot = column;
            for row in (column + 1)..n {
                if a[row * n + column].abs() > a[pivot * n + column].abs() {
                    pivot = row;
                }
            }
            if a[pivot * n + column].abs() <= 1e-300 || a[pivot * n + column].is_nan() {
                return None;
            }
            if pivot != column {
                for k in 0..n {
                    a.swap(column * n + k, pivot * n + k);
                }
                b.swap(column, pivot);
            }
            for row in (column + 1)..n {
                let factor = a[row * n + column] / a[column * n + column];
                if factor == 0.0 {
                    continue;
                }
                for k in column..n {
                    a[row * n + k] -= factor * a[column * n + k];
                }
                b[row] -= factor * b[column];
            }
        }
        let mut x = vec![0.0_f64; n];
        for row in (0..n).rev() {
            let mut sum = b[row];
            for k in (row + 1)..n {
                sum -= a[row * n + k] * x[k];
            }
            x[row] = sum / a[row * n + row];
        }
        Some(x)
    }
}
