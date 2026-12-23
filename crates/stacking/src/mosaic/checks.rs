//! Swift: `Mosaic/MosaicChecks.swift` (everything but `MosaicLimits`, which is in `settings.rs`) and `SolveFailureRecord` of
//! `PlateSolveStore.swift`. What the user should know about a mosaic before starting it, computed from headers and stored solutions
//! alone. All texts are English (the app translates what it shows). The Swift locale parameter is gone with that: numbers are
//! written like `en_US`.

use crate::l10n::{tr, trf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::wcs::PixelPoint;

use super::TileId;
use super::grid::{MosaicError, MosaicGrid, TileFootprint};
use super::settings::MosaicLimits;
use crate::stacking_session::StackingSession;

/// Why an image was not solved, in the form it is kept: the solver's stable reason code and the numbers that went with it (Swift:
/// `SolveFailureRecord`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolveFailure {
    pub reason: String,
    /// How many stars there were (`not-enough-stars`).
    pub stars: Option<usize>,
    /// How many star patterns were looked up (`no-match`).
    pub quads_tried: Option<usize>,
}

impl SolveFailure {
    pub fn new(reason: impl Into<String>) -> SolveFailure {
        SolveFailure {
            reason: reason.into(),
            stars: None,
            quads_tried: None,
        }
    }

    /// The reason in words: "Not enough stars found (3)", "No match in the catalog - ...", "Timed out", "Cancelled".
    pub fn message(&self) -> String {
        match self.reason.as_str() {
            "not-enough-stars" => trf("Not enough stars found (%lld)", &[&self.stars.unwrap_or(0)]),
            "no-match" => {
                tr("No match in the catalog — the field may be too small or the stars too few")
            }
            "timed-out" => tr("Timed out"),
            "cancelled" => tr("Cancelled"),
            _ => tr("Not solved"),
        }
    }

    /// What may help, for the reasons where more information could: `None` for too few stars and for a cancel.
    pub fn hint(&self) -> Option<String> {
        match self.reason.as_str() {
            "no-match" | "timed-out" => Some(tr("Enter focal length and pixel size to help")),
            _ => None,
        }
    }
}

/// How far the plate solve of a tile's reference frame has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TileSolveState {
    /// The reference frame's stars are not measured yet, so there is nothing to solve.
    NotMeasured,
    Waiting,
    Solving,
    Solved,
    Failed(SolveFailure),
}

/// A tile as the checks name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicCheckTile {
    pub id: TileId,
    /// "Tile 3" or the name the user gave it.
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The run cannot start.
    Error,
    /// The result will probably suffer.
    Warning,
    /// Worth knowing, nothing is wrong.
    Info,
}

/// Something about the mosaic the user should know before starting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MosaicCheck {
    pub severity: Severity,
    pub message: String,
    /// The tiles the check is about, so the tile list can mark them. Empty when it concerns the whole mosaic.
    pub tiles: Vec<TileId>,
    /// The frames the check is about.
    pub frames: Vec<PathBuf>,
}

impl MosaicCheck {
    pub fn new(severity: Severity, message: String) -> MosaicCheck {
        MosaicCheck {
            severity,
            message,
            tiles: Vec::new(),
            frames: Vec::new(),
        }
    }
}

pub struct MosaicChecks;

/// The side of a cell of the coverage raster, in canvas pixels. Overlaps and gaps are found on it, not pixel by pixel.
const CELL_SIZE: i64 = 32;
/// Two tiles are joined when they share at least this much area (20 boxes of 64 x 64 px).
const JOINING_AREA: i64 = 20 * 64 * 64;
/// Overlap below this share of the smaller tile is a warning.
const THIN_OVERLAP: f64 = 0.05;

impl MosaicChecks {
    /// All checks for a mosaic start, errors first. `tiles` are in tile order; `footprints` hold the solved reference frame of each
    /// tile (a footprint of a tile that is not `Solved` is ignored). `reference_tile` is the tile whose raster the canvas takes;
    /// when it is `None` or has no footprint, the first solved tile stands in. `filter_tiles` names, per filter, the tiles that have
    /// lights of it; `channels` the channel counts of the lights per filter; `unplaced` the lights that belong to no tile;
    /// `unmatched` per tile the frames that share no stars with the tile's reference frame.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        tiles: &[MosaicCheckTile],
        reference_tile: Option<&str>,
        solves: &BTreeMap<TileId, TileSolveState>,
        footprints: &[TileFootprint],
        filter_tiles: &BTreeMap<Option<String>, BTreeSet<TileId>>,
        channels: &BTreeMap<Option<String>, BTreeSet<usize>>,
        unplaced: &[PathBuf],
        unmatched: &BTreeMap<TileId, Vec<PathBuf>>,
        limits: MosaicLimits,
    ) -> Vec<MosaicCheck> {
        let mut checks: Vec<MosaicCheck> = Vec::new();

        if tiles.len() < 2 {
            checks.push(MosaicCheck::new(
                Severity::Error,
                tr("A mosaic needs at least two tiles. Use Stack for one field."),
            ));
        }

        // Every tile needs a solved reference frame: without it nobody knows where the tile belongs.
        for tile in tiles {
            let state = solves
                .get(&tile.id)
                .cloned()
                .unwrap_or(TileSolveState::NotMeasured);
            if let Some(message) = unsolved_message(&tile.title, &state) {
                let mut check = MosaicCheck::new(Severity::Error, message);
                check.tiles = vec![tile.id.clone()];
                checks.push(check);
            }
        }

        let placed: Vec<TileFootprint> = footprints
            .iter()
            .filter(|footprint| {
                tiles.iter().any(|tile| tile.id == footprint.tile)
                    && solves.get(&footprint.tile) == Some(&TileSolveState::Solved)
            })
            .cloned()
            .collect();
        let reference = placed
            .iter()
            .find(|footprint| Some(footprint.tile.as_str()) == reference_tile)
            .or_else(|| placed.first())
            .map(|footprint| footprint.tile.clone());
        if let Some(reference) = reference {
            checks.extend(surface_checks(tiles, &placed, &reference, channels, limits));
        }

        // Filters. Swift sorts the keys by `filter ?? ""`, so `None` comes first, which is also the order of `Option`.
        let named = |filter: &Option<String>| {
            filter
                .clone()
                .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
        };
        for (filter, tiles_of_filter) in filter_tiles {
            let covered: Vec<&TileId> = tiles_of_filter
                .iter()
                .filter(|id| tiles.iter().any(|tile| &tile.id == *id))
                .collect();
            if covered.is_empty() || covered.len() >= tiles.len() {
                continue;
            }
            let name = named(filter);
            let mut check = MosaicCheck::new(
                Severity::Warning,
                trf(
                    "%1$@ covers %2$lld of %3$lld tiles; that area stays empty in the %1$@ mosaic.",
                    &[&name, &covered.len(), &tiles.len()],
                ),
            );
            check.tiles = tiles
                .iter()
                .map(|tile| tile.id.clone())
                .filter(|id| !covered.contains(&id))
                .collect();
            checks.push(check);
        }
        for (filter, counts) in channels {
            if counts.len() > 1 {
                checks.push(MosaicCheck::new(
                    Severity::Error,
                    trf("%@: the lights mix mono and color frames. All tiles of a filter need the same kind.", &[&named(filter)]),
                ));
            }
        }

        // Lights
        if !unplaced.is_empty() {
            let message = if unplaced.len() == 1 {
                tr(
                    "1 light is in no tile and stays out of the mosaic. Assign it in the Frames step (Tile ▸).",
                )
            } else {
                trf(
                    "%lld lights are in no tile and stay out of the mosaic. Assign them in the Frames step (Tile ▸).",
                    &[&unplaced.len()],
                )
            };
            let mut check = MosaicCheck::new(Severity::Info, message);
            check.frames = unplaced.to_vec();
            checks.push(check);
        }
        for tile in tiles {
            let Some(frames) = unmatched.get(&tile.id).filter(|frames| !frames.is_empty()) else {
                continue;
            };
            let message = if frames.len() == 1 {
                trf(
                    "1 frame of %@ shares no stars with its reference frame. It may belong to another tile.",
                    &[&tile.title],
                )
            } else {
                trf(
                    "%1$lld frames of %2$@ share no stars with its reference frame. They may belong to another tile.",
                    &[&frames.len(), &tile.title],
                )
            };
            let mut check = MosaicCheck::new(Severity::Warning, message);
            check.tiles = vec![tile.id.clone()];
            check.frames = frames.clone();
            checks.push(check);
        }

        // Errors first, then warnings, then info; each keeps its order.
        let mut sorted = Vec::with_capacity(checks.len());
        for severity in [Severity::Error, Severity::Warning, Severity::Info] {
            sorted.extend(
                checks
                    .iter()
                    .filter(|check| check.severity == severity)
                    .cloned(),
            );
        }
        sorted
    }

    /// The message of the first error, which the Start button shows as its reason; `None` when nothing blocks the start.
    pub fn blocking_message(checks: &[MosaicCheck]) -> Option<String> {
        checks
            .iter()
            .find(|check| check.severity == Severity::Error)
            .map(|check| check.message.clone())
    }
}

// MARK: - Solutions

fn unsolved_message(title: &str, state: &TileSolveState) -> Option<String> {
    match state {
        TileSolveState::Solved => None,
        TileSolveState::NotMeasured => Some(trf(
            "%@: the reference frame is not analyzed yet, so its place on the sky is unknown.",
            &[&title],
        )),
        TileSolveState::Waiting | TileSolveState::Solving => Some(trf(
            "%@: the reference frame is not plate solved yet. Wait until it is.",
            &[&title],
        )),
        TileSolveState::Failed(failure) => {
            let mut message = trf(
                "%1$@: the reference frame could not be solved (%2$@).",
                &[&title, &failure.message()],
            );
            if failure.reason == "no-match" {
                message.push_str(" Fields under 0.7\u{b0} are often too small to match.");
            }
            Some(message)
        }
    }
}

// MARK: - Surface

/// The checks that need the canvas: its size, how the tiles hang together and where it stays empty.
fn surface_checks(
    tiles: &[MosaicCheckTile],
    footprints: &[TileFootprint],
    reference: &str,
    filter_channels: &BTreeMap<Option<String>, BTreeSet<usize>>,
    limits: MosaicLimits,
) -> Vec<MosaicCheck> {
    let grid = match MosaicGrid::make(footprints, reference) {
        Ok(grid) => grid,
        Err(MosaicError::TooFarApart(id)) => {
            let title = tiles
                .iter()
                .find(|tile| tile.id == id)
                .map_or_else(|| id.clone(), |tile| tile.title.clone());
            let mut check = MosaicCheck::new(
                Severity::Error,
                trf(
                    "%@ is too far from the other tiles to share one flat mosaic image.",
                    &[&title],
                ),
            );
            check.tiles = vec![id];
            return vec![check];
        }
        Err(MosaicError::UnknownReference(_)) => return Vec::new(),
    };

    let mut checks = Vec::new();
    let pixel_count = grid.pixel_count() as i64;
    let megapixels = |pixels: i64| grouped((pixels + 999_999) / 1_000_000);

    let within_pixel_limit = pixel_count <= limits.maximum_pixels;
    if !within_pixel_limit {
        checks.push(MosaicCheck::new(
            Severity::Error,
            trf(
                "The mosaic would be %1$@ × %2$@ px (%3$@ MP); the limit is %4$@ MP.",
                &[
                    &grouped(grid.width as i64),
                    &grouped(grid.height as i64),
                    &megapixels(pixel_count),
                    &megapixels(limits.maximum_pixels),
                ],
            ),
        ));
    }
    let result_bytes: i64 = filter_channels
        .values()
        .map(|counts| pixel_count * counts.iter().max().copied().unwrap_or(1) as i64 * 4)
        .sum();
    if result_bytes > limits.maximum_result_bytes {
        checks.push(MosaicCheck::new(
            Severity::Error,
            trf(
                "The mosaics of all filters would need %1$@ of memory; the limit is %2$@.",
                &[
                    &memory_byte_text(result_bytes),
                    &memory_byte_text(limits.maximum_result_bytes),
                ],
            ),
        ));
    }

    // How the tiles overlap, on the cell raster.
    let rasters = cells(footprints, &grid);
    let order: Vec<&TileId> = tiles
        .iter()
        .map(|tile| &tile.id)
        .filter(|id| rasters.contains_key(*id))
        .collect();
    let titles: BTreeMap<&TileId, &String> =
        tiles.iter().map(|tile| (&tile.id, &tile.title)).collect();
    let title_of = |id: &TileId| {
        titles
            .get(id)
            .map_or_else(|| id.clone(), |title| (*title).clone())
    };
    let count = order.len();
    let mut shared = vec![vec![0_i64; count]; count];
    for first in 0..count {
        for second in (first + 1)..count {
            let size = rasters[order[first]]
                .intersection(&rasters[order[second]])
                .count() as i64;
            shared[first][second] = size;
            shared[second][first] = size;
        }
    }
    let joined_cells = (JOINING_AREA + CELL_SIZE * CELL_SIZE - 1) / (CELL_SIZE * CELL_SIZE);
    let joins = |first: usize, second: usize| shared[first][second] >= joined_cells;

    // Tiles reachable from the reference through joins.
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    if let Some(start) = order.iter().position(|id| id.as_str() == reference) {
        let mut pending = vec![start];
        reached.insert(start);
        while let Some(current) = pending.pop() {
            for next in 0..count {
                if !reached.contains(&next) && joins(current, next) {
                    reached.insert(next);
                    pending.push(next);
                }
            }
        }
    }
    for (index, id) in order.iter().copied().enumerate().take(count) {
        if reached.contains(&index) {
            continue;
        }
        let alone = !(0..count).any(|other| other != index && joins(index, other));
        let name = title_of(id);
        let message = if alone {
            trf(
                "%@ does not overlap any other tile enough to be joined.",
                &[&name],
            )
        } else {
            trf(
                "%@ is not joined to the rest of the mosaic: no chain of overlapping tiles leads to it.",
                &[&name],
            )
        };
        let mut check = MosaicCheck::new(Severity::Error, message);
        check.tiles = vec![id.clone()];
        checks.push(check);
    }

    // Thin overlap: a joined tile whose best overlap is a sliver of the smaller tile.
    let mut warned: BTreeSet<(usize, usize)> = BTreeSet::new();
    for index in 0..count {
        if !(0..count).any(|other| other != index && joins(index, other)) {
            continue;
        }
        let mut best: Option<(usize, f64)> = None;
        for other in 0..count {
            if other == index {
                continue;
            }
            let smaller = rasters[order[index]].len().min(rasters[order[other]].len());
            if smaller == 0 {
                continue;
            }
            let share = shared[index][other] as f64 / smaller as f64;
            if share > best.map_or(-1.0, |(_, share)| share) {
                best = Some((other, share));
            }
        }
        let Some((partner, share)) = best else {
            continue;
        };
        if share >= THIN_OVERLAP || !warned.insert((index.min(partner), index.max(partner))) {
            continue;
        }
        let mut check = MosaicCheck::new(
            Severity::Warning,
            trf(
                "%1$@ and %2$@ overlap by only %3$lld %% of the smaller tile; the seam may show.",
                &[
                    &title_of(order[index]),
                    &title_of(order[partner]),
                    &((share * 100.0) as i64),
                ],
            ),
        );
        check.tiles = vec![order[index].clone(), order[partner].clone()];
        checks.push(check);
    }

    // Gaps need the whole canvas on the raster, so they are left out once it is beyond the limit anyway.
    if within_pixel_limit {
        checks.extend(gap_checks(&grid, &rasters, &order));
    }
    checks
}

/// The raster cells (index `row * columns + column`, `CELL_SIZE` canvas pixels each) whose center lies inside each tile.
fn cells(footprints: &[TileFootprint], grid: &MosaicGrid) -> BTreeMap<TileId, BTreeSet<usize>> {
    let (grid_width, grid_height) = (grid.width as i64, grid.height as i64);
    let columns = (grid_width + CELL_SIZE - 1) / CELL_SIZE;
    let mut result = BTreeMap::new();
    for footprint in footprints {
        let Some(rect) = grid.boxes.get(&footprint.tile) else {
            continue;
        };
        if rect.width <= 0 || rect.height <= 0 {
            continue;
        }
        let mut inside = BTreeSet::new();
        for row in (rect.y / CELL_SIZE)..=((rect.y + rect.height - 1) / CELL_SIZE) {
            let top = row * CELL_SIZE;
            let bottom = grid_height.min(top + CELL_SIZE);
            for column in (rect.x / CELL_SIZE)..=((rect.x + rect.width - 1) / CELL_SIZE) {
                let left = column * CELL_SIZE;
                let right = grid_width.min(left + CELL_SIZE);
                // The center of the pixels the cell holds; pixel centers lie on integers.
                let center = PixelPoint {
                    x: (left + right - 1) as f64 / 2.0,
                    y: (top + bottom - 1) as f64 / 2.0,
                };
                let Some(pixel) = footprint.wcs.pixel(grid.wcs.sky_coordinate(center)) else {
                    continue;
                };
                if pixel.x >= -0.5
                    && pixel.x <= footprint.width as f64 - 0.5
                    && pixel.y >= -0.5
                    && pixel.y <= footprint.height as f64 - 0.5
                {
                    inside.insert((row * columns + column) as usize);
                }
            }
        }
        result.insert(footprint.tile.clone(), inside);
    }
    result
}

/// Holes: cells no tile covers and the canvas' edge cannot reach through other uncovered cells.
fn gap_checks(
    grid: &MosaicGrid,
    rasters: &BTreeMap<TileId, BTreeSet<usize>>,
    order: &[&TileId],
) -> Vec<MosaicCheck> {
    let cell = CELL_SIZE as usize;
    let columns = grid.width.div_ceil(cell);
    let rows = grid.height.div_ceil(cell);
    let mut covered = vec![false; columns * rows];
    for set in rasters.values() {
        for &index in set {
            covered[index] = true;
        }
    }

    // Visits every uncovered cell connected to `seeds` (four neighbors), calling `visit` once for each.
    let mut seen = vec![false; columns * rows];
    let flood = |seen: &mut Vec<bool>, seeds: Vec<usize>, visit: &mut dyn FnMut(usize)| {
        let mut pending: Vec<usize> = seeds
            .into_iter()
            .filter(|&index| !covered[index] && !seen[index])
            .collect();
        for &index in &pending {
            seen[index] = true;
        }
        while let Some(index) = pending.pop() {
            visit(index);
            let (row, column) = (index / columns, index % columns);
            let mut neighbors = Vec::with_capacity(4);
            if row > 0 {
                neighbors.push(index - columns);
            }
            if row + 1 < rows {
                neighbors.push(index + columns);
            }
            if column > 0 {
                neighbors.push(index - 1);
            }
            if column + 1 < columns {
                neighbors.push(index + 1);
            }
            for next in neighbors {
                if !covered[next] && !seen[next] {
                    seen[next] = true;
                    pending.push(next);
                }
            }
        }
    };

    let mut edge = Vec::new();
    for column in 0..columns {
        edge.push(column);
        edge.push((rows - 1) * columns + column);
    }
    for row in 0..rows {
        edge.push(row * columns);
        edge.push(row * columns + columns - 1);
    }
    flood(&mut seen, edge, &mut |_| {});

    let mut checks = Vec::new();
    let arcminutes_per_cell = CELL_SIZE as f64 * grid.wcs.pixel_scale() / 60.0;
    for start in 0..columns * rows {
        if covered[start] || seen[start] {
            continue;
        }
        let (mut min_column, mut max_column, mut min_row, mut max_row) = (columns, 0, rows, 0);
        let mut hole: Vec<usize> = Vec::new();
        flood(&mut seen, vec![start], &mut |index| {
            hole.push(index);
            min_column = min_column.min(index % columns);
            max_column = max_column.max(index % columns);
            min_row = min_row.min(index / columns);
            max_row = max_row.max(index / columns);
        });
        // The tiles that touch the hole.
        let mut around: BTreeSet<usize> = BTreeSet::new();
        for &index in &hole {
            let (row, column) = (index / columns, index % columns);
            if row > 0 {
                around.insert(index - columns);
            }
            if row + 1 < rows {
                around.insert(index + columns);
            }
            if column > 0 {
                around.insert(index - 1);
            }
            if column + 1 < columns {
                around.insert(index + 1);
            }
        }
        let neighbors: Vec<TileId> = order
            .iter()
            .filter(|id| {
                rasters
                    .get(**id)
                    .is_some_and(|set| set.iter().any(|index| around.contains(index)))
            })
            .map(|id| (*id).clone())
            .collect();
        let wide =
            (((max_column - min_column + 1) as f64 * arcminutes_per_cell).round() as i64).max(1);
        let high = (((max_row - min_row + 1) as f64 * arcminutes_per_cell).round() as i64).max(1);
        let mut check = MosaicCheck::new(
            Severity::Warning,
            trf(
                "The mosaic has a gap of about %1$lld′ × %2$lld′ that no tile covers.",
                &[&wide, &high],
            ),
        );
        check.tiles = neighbors;
        checks.push(check);
    }
    checks
}

// MARK: - Text

/// A whole number with `,` between the thousands (`NumberFormatter` decimal style, `en_US`).
fn grouped(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut text = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    if value < 0 {
        text.insert(0, '-');
    }
    text
}

/// "2.2 GB" in binary units (Swift: `ProcessUsage.byteText(_:style: .memory)`, English): one decimal, none from 100 on.
fn memory_byte_text(bytes: i64) -> String {
    const BASE: f64 = 1024.0;
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes.max(0) as f64;
    let mut unit = 0;
    while value >= BASE && unit < UNITS.len() - 1 {
        value /= BASE;
        unit += 1;
    }
    if unit == 0 {
        return format!("{} B", value as i64);
    }
    // Round to one decimal first; rounding can reach the next unit (1023.96 KB reads 1024.0), then show 1.0 of it.
    let tenths = |value: f64| (value * 10.0).round() / 10.0;
    if tenths(value) >= BASE && unit < UNITS.len() - 1 {
        value = tenths(value) / BASE;
        unit += 1;
    }
    let decimals = if tenths(value) >= 100.0 { 0 } else { 1 };
    format!("{value:.decimals$} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped_like_en_us() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(1_750), "1,750");
        assert_eq!(grouped(200_000_000), "200,000,000");
    }

    #[test]
    fn memory_bytes_use_binary_units() {
        assert_eq!(memory_byte_text(2_400_000_000), "2.2 GB");
        assert_eq!(memory_byte_text(1_024), "1.0 KB");
        assert_eq!(memory_byte_text(500), "500 B");
        assert_eq!(memory_byte_text(150 * 1024 * 1024), "150 MB");
    }
}
