//! The mosaic section of the Stack step (SIDEREA-259; Swift: `MosaicModel`, `MosaicTilesSection`): which tile each light is in, how much
//! exposure each tile has, whether the tile references are solved, and the messages of the start checks. The text of a message is the
//! core's (`MosaicChecks`), so it reads like the Swift app's. The references of the tiles are solved in the background by
//! `tile_solver`; this section reads what it stored and what is still pending.

use std::collections::BTreeMap;

use serde::Serialize;
use stack_stacking::mosaic::checks::{Severity, TileSolveState};
use stack_stacking::mosaic::overview::MosaicOverview;
use stack_stacking::mosaic::settings::MosaicLimits;
use stack_stacking::plate_solve_store::PlateSolveStore;
use stack_stacking::{FrameAnalyzer, FrameProject, MosaicTile, ProjectFolder, ProjectStackRun};

use super::host::Current;

/// The overview of the mosaic for the project as it is now; the tiles it proposes are adopted into `project` (in memory) and the
/// overview is read again with them, as the Analyze step does (the same loop as `ProjectStackRun::prepare`, for a project the window
/// holds).
pub fn load_adopting(
    project: &mut FrameProject,
    folder: &ProjectFolder,
    limits: MosaicLimits,
) -> MosaicOverview {
    load_adopting_pending(project, folder, limits, &BTreeMap::new())
}

/// `load_adopting` with the tiles that wait for their solution or are being solved (`TileSolver::pending`).
pub fn load_adopting_pending(
    project: &mut FrameProject,
    folder: &ProjectFolder,
    limits: MosaicLimits,
    pending: &BTreeMap<String, TileSolveState>,
) -> MosaicOverview {
    let analysis = folder.analysis();
    let solves = PlateSolveStore::new(analysis.folder.clone());
    let mut rounds = 0;
    loop {
        let run = ProjectStackRun::settings(
            project,
            Some(folder),
            None,
            &BTreeMap::new(),
            Some(FrameAnalyzer::new(analysis.clone())),
            None,
            MosaicLimits::default(),
        );
        let overview = MosaicOverview::load(project, &run, &analysis, &solves, pending, limits);
        let mut adopted = project.clone();
        adopted.adopt_proposed_tiles(&overview.layout);
        if adopted.tiles == project.tiles {
            return overview;
        }
        project.tiles = adopted.tiles;
        rounds += 1;
        if rounds >= 3 {
            return overview;
        }
    }
}

/// The tile of each light as the Frames table shows it, with the tiles the overview proposes taken in.
pub fn frame_tiles(
    project: &FrameProject,
    folder: &ProjectFolder,
    limits: MosaicLimits,
) -> BTreeMap<std::path::PathBuf, stack_stacking::frame_table::FrameTile> {
    let mut project = project.clone();
    load_adopting(&mut project, folder, limits)
        .layout
        .frame_tiles()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TileRowDto {
    pub id: String,
    pub title: String,
    pub name: Option<String>,
    pub frames: usize,
    pub exposure: Option<String>,
    /// Share of the filter's exposure that is in this tile, 0...1.
    pub share: f64,
    pub is_best: bool,
    /// "2 h" behind the tile with the most exposure; `None` for the best one.
    pub behind: Option<String>,
    pub frames_to_catch_up: Option<i64>,
    /// "notMeasured", "waiting", "solving", "solved" or "failed".
    pub solve: &'static str,
    pub solve_message: Option<String>,
    /// The checks (by severity) that name this tile.
    pub marked: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TileTableDto {
    pub filter: Option<String>,
    pub rows: Vec<TileRowDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MosaicCheckDto {
    /// "error", "warning" or "info".
    pub severity: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineDto {
    pub tile: String,
    pub title: String,
    /// x, y pairs in canvas pixels.
    pub corners: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapDto {
    pub width: usize,
    pub height: usize,
    pub outlines: Vec<OutlineDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MosaicDto {
    pub tables: Vec<TileTableDto>,
    pub tile_count: usize,
    /// Lights in no tile, which stay out of the mosaic.
    pub unplaced: usize,
    pub checks: Vec<MosaicCheckDto>,
    /// The first error: the text that stops Start.
    pub blocking: Option<String>,
    pub map: Option<MapDto>,
    pub reference_tile: Option<String>,
    /// The lights that are not analyzed yet: tiles are solved from their measured stars.
    pub tiles_unsolved: usize,
}

fn solve_name(state: &TileSolveState) -> (&'static str, Option<String>) {
    match state {
        TileSolveState::NotMeasured => ("notMeasured", None),
        TileSolveState::Waiting => ("waiting", None),
        TileSolveState::Solving => ("solving", None),
        TileSolveState::Solved => ("solved", None),
        TileSolveState::Failed(failure) => ("failed", Some(failure.message())),
    }
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

/// What the section is made of.
pub struct Section {
    pub dto: MosaicDto,
    /// The tile list the overview adopted, when it differs from the project's: the caller stores it (the tiles are saved with the
    /// project, so they do not move on the next read).
    pub adopted: Option<Vec<MosaicTile>>,
    /// The tiles whose reference is measured but has no stored answer: they are solved next.
    pub unsolved: BTreeMap<String, std::path::PathBuf>,
    /// The light each tile is solved by.
    pub references: BTreeMap<String, std::path::PathBuf>,
}

/// The section for the project as it is.
pub fn section(
    current: &Current,
    limits: MosaicLimits,
    pending: &BTreeMap<String, TileSolveState>,
) -> Section {
    let mut project = current.project.clone();
    let overview = load_adopting_pending(&mut project, &current.folder, limits, pending);
    let adopted = (project.tiles != current.project.tiles).then(|| project.tiles.clone());
    let titles: BTreeMap<&String, String> = overview
        .layout
        .tiles
        .iter()
        .map(|tile| (&tile.id, tile.title()))
        .collect();
    let names: BTreeMap<&String, Option<String>> = overview
        .layout
        .tiles
        .iter()
        .map(|tile| (&tile.id, tile.name.clone()))
        .collect();
    let marked = |tile: &String| {
        overview
            .checks
            .iter()
            .filter(|check| check.tiles.contains(tile))
            .map(|check| check.severity)
            .min_by_key(|severity| match severity {
                Severity::Error => 0,
                Severity::Warning => 1,
                Severity::Info => 2,
            })
            .map(severity_name)
    };
    let tables = overview
        .exposures
        .iter()
        .map(|table| TileTableDto {
            filter: table.filter.clone(),
            rows: table
                .rows
                .iter()
                .map(|row| {
                    // A tile solved again still has its stored failure until the new answer is stored.
                    let state = match pending.get(&row.tile) {
                        Some(state @ (TileSolveState::Solving | TileSolveState::Waiting)) => {
                            Some(state)
                        }
                        _ => overview.solves.get(&row.tile),
                    };
                    let (solve, solve_message) = state.map_or(("notMeasured", None), solve_name);
                    TileRowDto {
                        id: row.tile.clone(),
                        title: titles
                            .get(&row.tile)
                            .cloned()
                            .unwrap_or_else(|| row.title.clone()),
                        name: names.get(&row.tile).cloned().flatten(),
                        frames: row.frames,
                        exposure: row.exposure_text(),
                        share: row.share,
                        is_best: row.is_best,
                        behind: (row.behind_seconds > 0.0).then(|| {
                            stack_stacking::session_manager::SessionManager::duration_text(
                                row.behind_seconds,
                            )
                        }),
                        frames_to_catch_up: row.frames_to_catch_up,
                        solve,
                        solve_message,
                        marked: marked(&row.tile),
                    }
                })
                .collect(),
        })
        .collect();
    let map = overview.map.as_ref().map(|map| MapDto {
        width: map.width,
        height: map.height,
        outlines: map
            .outlines
            .iter()
            .map(|outline| OutlineDto {
                tile: outline.tile.clone(),
                title: titles.get(&outline.tile).cloned().unwrap_or_default(),
                corners: outline
                    .corners
                    .iter()
                    .map(|corner| [corner.x, corner.y])
                    .collect(),
            })
            .collect(),
    });
    let dto = MosaicDto {
        tables,
        tile_count: overview.layout.tiles.len(),
        unplaced: overview.unplaced.len(),
        checks: overview
            .checks
            .iter()
            .map(|check| MosaicCheckDto {
                severity: severity_name(check.severity),
                message: check.message.clone(),
            })
            .collect(),
        blocking: overview.blocking_message(),
        map,
        reference_tile: overview.reference_tile.clone(),
        tiles_unsolved: overview.unsolved.len(),
    };
    Section {
        dto,
        adopted,
        unsolved: overview.unsolved.clone(),
        references: overview.references.clone(),
    }
}
