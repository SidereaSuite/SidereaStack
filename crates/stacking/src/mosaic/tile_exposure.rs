//! Swift: `Mosaic/TileExposure.swift` and `TileExposure.typicalSeconds` of `Mosaic/MosaicOverview.swift`.
//!
//! How much exposure each tile of the mosaic has in one filter (SIDEREA-156): the table that shows which tile is behind and by how
//! many frames, so the next night goes where it helps. The frames are the lights a stack takes (`StackSummary` counts the same:
//! excluded frames and frames of excluded sessions are not in it), so the hours are what the mosaic really gets. Header-only.
//!
//! Not subtracted: frames the run skips later because of their size, as in `StackSummary`. Lights without a tile are in no row.

use std::collections::BTreeMap;

use super::TileId;
use super::tile_layout::TileLayout;
use crate::frame_project::FrameProject;
use crate::session_manager::SessionManager;

/// One tile in one filter.
#[derive(Debug, Clone, PartialEq)]
pub struct TileExposureRow {
    pub tile: TileId,
    /// The tile's name, else "Tile 3".
    pub title: String,
    pub frames: usize,
    /// Summed over the lights that name an exposure time; those without one count as frames only.
    pub seconds: f64,
    /// `seconds` against the best tile's, 0...1: the length of the bar.
    pub share: f64,
    /// What the best tile has more, 0 for the best tile itself.
    pub behind_seconds: f64,
    /// How many frames of the tile's median exposure close the gap; `None` while the tile has no light with an exposure time.
    pub frames_to_catch_up: Option<i64>,
    /// The tile with the most exposure; of equal ones the lower number.
    pub is_best: bool,
}

impl TileExposureRow {
    /// "2 h", "9 h 18 min" (`SessionManager::duration_text`); `None` while no light names an exposure time.
    pub fn exposure_text(&self) -> Option<String> {
        (self.seconds > 0.0).then(|| SessionManager::duration_text(self.seconds))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TileExposure {
    /// The filter; `None` for lights without one.
    pub filter: Option<String>,
    /// Every tile of the layout, by number, also those without a light in this filter.
    pub rows: Vec<TileExposureRow>,
}

impl TileExposure {
    /// One table per filter of the stack's lights (lights without a filter first), none while the layout has no tile.
    pub fn of(project: &FrameProject, layout: &TileLayout) -> Vec<TileExposure> {
        if layout.tiles.is_empty() {
            return Vec::new();
        }
        project
            .stacked_session()
            .frame_sets()
            .lights
            .iter()
            .map(|set| {
                let mut frames: BTreeMap<&str, usize> = BTreeMap::new();
                let mut exposures: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
                for frame in set.frames() {
                    let Some(tile) = layout.tile_of.get(&frame.url) else {
                        continue;
                    };
                    *frames.entry(tile.as_str()).or_default() += 1;
                    if let Some(exposure) = usable_exposure(frame.info.metadata.exposure_time) {
                        exposures.entry(tile.as_str()).or_default().push(exposure);
                    }
                }
                let seconds: Vec<f64> = layout
                    .tiles
                    .iter()
                    .map(|tile| {
                        exposures
                            .get(tile.id.as_str())
                            .map_or(0.0, |list| list.iter().sum())
                    })
                    .collect();
                // The first of the equally long: the tiles are by number.
                let mut best_index = 0;
                for index in 0..seconds.len() {
                    if seconds[index] > seconds[best_index] {
                        best_index = index;
                    }
                }
                let best = seconds[best_index];
                let rows = layout
                    .tiles
                    .iter()
                    .enumerate()
                    .map(|(index, tile)| {
                        let behind = best - seconds[index];
                        let typical =
                            median(exposures.get(tile.id.as_str()).map_or(&[], |list| list));
                        TileExposureRow {
                            tile: tile.id.clone(),
                            title: tile.title(),
                            frames: frames.get(tile.id.as_str()).copied().unwrap_or(0),
                            seconds: seconds[index],
                            share: if best > 0.0 {
                                seconds[index] / best
                            } else {
                                0.0
                            },
                            behind_seconds: behind,
                            // The hair keeps rounding noise (0.3 / 0.1 is 3.0000000000000004) from asking for one frame too many.
                            frames_to_catch_up: typical
                                .map(|typical| ((behind / typical - 1e-9).ceil() as i64).max(0)),
                            is_best: index == best_index,
                        }
                    })
                    .collect();
                TileExposure {
                    filter: set.filter.clone(),
                    rows,
                }
            })
            .collect()
    }

    /// The median exposure time of the lights of each tile, per filter: the frame length "about 39 frames of 180 seconds" is told
    /// in. A tile without a light that names an exposure time has no entry. The filters are those of `of`.
    pub fn typical_seconds(
        project: &FrameProject,
        layout: &TileLayout,
    ) -> BTreeMap<Option<String>, BTreeMap<TileId, f64>> {
        let mut result = BTreeMap::new();
        for set in &project.stacked_session().frame_sets().lights {
            let mut exposures: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
            for frame in set.frames() {
                let (Some(tile), Some(exposure)) = (
                    layout.tile_of.get(&frame.url),
                    usable_exposure(frame.info.metadata.exposure_time),
                ) else {
                    continue;
                };
                exposures.entry(tile.as_str()).or_default().push(exposure);
            }
            result.insert(
                set.filter.clone(),
                exposures
                    .into_iter()
                    .filter_map(|(tile, list)| median(&list).map(|value| (tile.to_string(), value)))
                    .collect(),
            );
        }
        result
    }
}

fn usable_exposure(value: Option<f64>) -> Option<f64> {
    value.filter(|exposure| exposure.is_finite() && *exposure > 0.0)
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let half = sorted.len() / 2;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[half - 1] + sorted[half]) / 2.0
    } else {
        sorted[half]
    })
}
