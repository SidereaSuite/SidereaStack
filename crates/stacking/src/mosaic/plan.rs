//! Swift: the mosaic half of `StackingPipeline.Plan` (`splitIntoTiles`, `makeUnits`, `RunUnit` and the tile helpers, SIDEREA-156) and
//! `StackingPipeline+Mosaic.swift`'s `extension Plan`.
//!
//! A unit is one run of the per-light steps: a light set (a filter), and in a mosaic one tile of it. A mosaic calibrates its lights
//! with the masters of the whole project (built once, shared by all tiles) but stacks each tile on its own: every light group falls
//! into one group per tile, in tile order. A light without a tile is left out of the run.

use crate::l10n::{tr_log, trf};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::TileId;
use crate::alignment::AlignmentStep;
use crate::debayer_step::DebayerStep;
use crate::pipeline_plan::{LightGroup, Plan};
use crate::session_calibration::SessionMap;
use crate::stacking_session::{SessionFrame, StackingSession};
use crate::stacking_settings::{StackingSettings, TrailRemoval};
use crate::step::{StepName, StepTile};
use crate::tile_stack_step::TileStackStep;
use crate::trail_removal_step::TrailRemovalStep;

/// One run of the per-light steps (Swift: `StackingPipeline.RunUnit`): the lights of a filter, and in a mosaic of one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunUnit {
    /// Index into `Plan::light_sets`.
    pub set_index: usize,
    pub tile: Option<TileId>,
}

impl Plan {
    /// A mosaic's groups, split by tile; the lights that have no tile are skipped with a reason.
    pub(crate) fn split_into_tiles(&mut self) {
        let Some(mosaic) = &self.mosaic else {
            return;
        };
        let numbers = Self::tile_numbers(
            mosaic
                .layout
                .tiles
                .iter()
                .map(|tile| (&tile.id, tile.number)),
        );
        let mut split: Vec<LightGroup> = Vec::new();
        let mut untiled: Vec<PathBuf> = Vec::new();
        let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
        for group in &self.groups {
            let mut by_tile: BTreeMap<&str, Vec<SessionFrame>> = BTreeMap::new();
            for frame in &group.frames {
                match mosaic.layout.tile_of.get(&frame.url) {
                    Some(tile) if numbers.contains_key(tile.as_str()) => {
                        by_tile.entry(tile).or_default().push(frame.clone());
                    }
                    _ => {
                        if seen.insert(frame.url.clone()) {
                            untiled.push(frame.url.clone());
                        }
                    }
                }
            }
            let mut tiles: Vec<&str> = by_tile.keys().copied().collect();
            tiles.sort_by_key(|tile| (numbers[tile], *tile));
            for tile in tiles {
                let mut part = group.clone();
                part.frames = by_tile.remove(tile).unwrap_or_default();
                part.tile = Some(tile.to_string());
                split.push(part);
            }
        }
        self.groups = split;
        let reason = tr_log("No tile: position unknown", &[]);
        self.skipped
            .extend(untiled.into_iter().map(|url| (url, reason.clone())));
    }

    /// Tile number by id; the first of two tiles with the same id wins (Swift: `uniquingKeysWith: { first, _ in first }`).
    fn tile_numbers<'a>(tiles: impl Iterator<Item = (&'a String, i64)>) -> BTreeMap<&'a str, i64> {
        let mut numbers = BTreeMap::new();
        for (id, number) in tiles {
            numbers.entry(id.as_str()).or_insert(number);
        }
        numbers
    }

    /// The runs of the per-light steps in order: one per light set, in a mosaic one per tile that has lights of it, in tile order.
    pub fn units(&self) -> Vec<RunUnit> {
        if self.mosaic.is_none() {
            return (0..self.light_sets.len())
                .map(|set_index| RunUnit {
                    set_index,
                    tile: None,
                })
                .collect();
        }
        let mut units = Vec::new();
        for set_index in 0..self.light_sets.len() {
            let mut tiles: Vec<&str> = self
                .groups
                .iter()
                .filter(|group| group.set_index == set_index)
                .filter_map(|group| group.tile.as_deref())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            tiles.sort_by_key(|tile| (self.tile_number(tile), *tile));
            units.extend(tiles.into_iter().map(|tile| RunUnit {
                set_index,
                tile: Some(tile.to_string()),
            }));
        }
        units
    }

    /// The position of the unit a group's lights are stacked in, in [`units`](Self::units).
    pub fn unit_position(&self, group: &LightGroup) -> usize {
        self.units()
            .iter()
            .position(|unit| unit.set_index == group.set_index && unit.tile == group.tile)
            .unwrap_or(group.set_index)
    }

    /// The light sets that have lights in some tile, in order.
    pub fn mosaic_set_indexes(&self) -> Vec<usize> {
        let mut seen = BTreeSet::new();
        self.units()
            .iter()
            .map(|unit| unit.set_index)
            .filter(|index| seen.insert(*index))
            .collect()
    }

    /// The lights of a unit, as the plan hands them to the steps.
    pub fn lights_of_unit(&self, unit: &RunUnit) -> Vec<SessionFrame> {
        if unit.tile.is_none() {
            return self.lights_of(unit.set_index);
        }
        self.groups
            .iter()
            .filter(|group| group.set_index == unit.set_index && group.tile == unit.tile)
            .flat_map(|group| group.frames.iter().cloned())
            .collect()
    }

    /// Whether the run removes trails from the lights of this unit: the rule of a filter, counted on the lights of the unit, of the
    /// tile in a mosaic, where a tile is stacked on its own.
    pub fn removes_trails_of(&self, unit: &RunUnit, settings: &StackingSettings) -> bool {
        if unit.tile.is_none() {
            return self.removes_trails(unit.set_index, settings);
        }
        settings.trail_removal == TrailRemoval::Automatic
            && TrailRemovalStep::runs_automatically(self.lights_of_unit(unit).len())
    }

    // MARK: Tiles

    /// The tiles of the units, by number.
    pub fn tiles(&self) -> Vec<TileId> {
        let mut seen = BTreeSet::new();
        let mut tiles: Vec<TileId> = self
            .units()
            .into_iter()
            .filter_map(|unit| unit.tile)
            .filter(|tile| seen.insert(tile.clone()))
            .collect();
        tiles.sort_by_key(|tile| (self.tile_number(tile), tile.clone()));
        tiles
    }

    pub fn tile_number(&self, tile: &str) -> i64 {
        self.mosaic
            .as_ref()
            .and_then(|mosaic| mosaic.layout.tiles.iter().find(|found| found.id == tile))
            .map_or(0, |found| found.number)
    }

    /// "Tile 3" or the user's name.
    pub fn tile_title(&self, tile: &str) -> String {
        self.mosaic
            .as_ref()
            .and_then(|mosaic| mosaic.layout.tiles.iter().find(|found| found.id == tile))
            .map_or_else(|| tile.to_string(), |found| found.title())
    }

    /// "Tile 3", or "Tile 3 (Nordwest)" for a tile the user named.
    pub fn tile_log_label(&self, tile: &str) -> String {
        let Some(found) = self
            .mosaic
            .as_ref()
            .and_then(|mosaic| mosaic.layout.tiles.iter().find(|found| found.id == tile))
        else {
            return tile.to_string();
        };
        match &found.name {
            Some(name) => format!("Tile {} ({name})", found.number),
            None => trf("Tile %lld", &[&found.number]),
        }
    }

    /// The light the tile was aligned onto in an earlier run.
    pub fn last_reference(&self, tile: &str) -> Option<&Path> {
        self.mosaic
            .as_ref()?
            .layout
            .tiles
            .iter()
            .find(|found| found.id == tile)?
            .last_reference
            .as_deref()
    }

    /// The exposure of all lights of a tile together, in seconds (lights without an exposure time count 0).
    pub fn seconds_of_tile(&self, tile: &str) -> f64 {
        self.groups
            .iter()
            .filter(|group| group.tile.as_deref() == Some(tile))
            .flat_map(|group| &group.frames)
            .map(|frame| frame.info.metadata.exposure_time.unwrap_or(0.0))
            .sum()
    }

    /// What the log calls a unit: the filter, then the tile ("CL · Tile 3").
    pub fn unit_label(&self, unit: &RunUnit) -> String {
        [
            self.set_label(unit.set_index),
            unit.tile.as_deref().map(|tile| self.tile_title(tile)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(SessionMap::SEPARATOR)
    }

    /// The names of the step that finds the reference of a tile when nothing else does: the title on the screen, and the log name
    /// with the tile's id.
    pub fn find_reference_step_name(&self, tile: &str) -> crate::step::StepName {
        use crate::step::StepLabel;
        crate::step::StepName::new(
            StepLabel::name_tiled(
                &crate::l10n::tr("Find Reference"),
                None,
                None,
                Some(&self.tile_title(tile)),
                None,
            ),
            StepLabel::name_tiled(
                crate::stacking_pipeline::REFERENCE_STEP_NAME,
                None,
                None,
                Some(tile),
                None,
            ),
        )
    }

    // MARK: Steps

    pub fn step_tile(&self, tile: &str) -> StepTile {
        StepTile {
            id: tile.to_string(),
            title: self.tile_title(tile),
        }
    }

    /// The session that tells the calibration of a group apart from the others. In a mosaic a tile is stacked on its own, so only a
    /// tile with lights of several sessions is told by them: lights caught up in a new night for one tile must not rename (and so
    /// recalculate) the steps of the tiles that did not get any. The masters a group is calibrated with do not depend on this; the
    /// cache sees them as files.
    pub fn step_session(&self, group: &LightGroup) -> Option<String> {
        let Some(tile) = &group.tile else {
            return group.session.clone();
        };
        let sessions: BTreeSet<&Option<String>> = self
            .groups
            .iter()
            .filter(|other| other.tile.as_ref() == Some(tile))
            .map(|other| &other.session)
            .collect();
        (sessions.len() > 1)
            .then(|| group.session.clone())
            .flatten()
    }

    pub fn debayer_step_of(&self, unit: &RunUnit) -> DebayerStep {
        let mut step = self.debayer_step(unit.set_index);
        step.tile = unit.tile.as_deref().map(|tile| self.step_tile(tile));
        step
    }

    pub fn alignment_step_of(&self, unit: &RunUnit) -> AlignmentStep {
        let mut step = self.alignment_step(unit.set_index);
        step.tile = unit.tile.as_deref().map(|tile| self.step_tile(tile));
        step
    }

    pub fn trail_removal_step_of(&self, unit: &RunUnit) -> TrailRemovalStep {
        let mut step = self.trail_removal_step(unit.set_index);
        step.tile = unit.tile.as_deref().map(|tile| self.step_tile(tile));
        step
    }

    /// The integration of a unit's tile (cached, `TileStackStep`).
    pub fn tile_stack_step(&self, unit: &RunUnit, settings: &StackingSettings) -> TileStackStep {
        let tile = unit.tile.clone().unwrap_or_default();
        TileStackStep::new(
            settings.clipping,
            settings.normalizes,
            self.set_label(unit.set_index),
            &tile,
            Some(self.tile_title(&tile)),
        )
    }

    /// The names of the steps of a mosaic run from the debayer on: the per-light steps of every unit, the tile stacks and the
    /// composition of each filter's mosaic.
    pub fn mosaic_step_names(&self, settings: &StackingSettings) -> Vec<StepName> {
        let units = self.units();
        let mut names: Vec<StepName> = Vec::new();
        if self.debayers {
            names.extend(
                units
                    .iter()
                    .map(|unit| StepName::of(&self.debayer_step_of(unit))),
            );
        }
        names.extend(
            units
                .iter()
                .map(|unit| StepName::of(&self.alignment_step_of(unit))),
        );
        for unit in &units {
            if self.removes_trails_of(unit, settings) {
                names.push(StepName::of(&self.trail_removal_step_of(unit)));
            }
        }
        names.extend(
            units
                .iter()
                .map(|unit| StepName::of(&self.tile_stack_step(unit, settings))),
        );
        for index in self.mosaic_set_indexes() {
            names.push(super::composer::MosaicComposer::names(
                self.set_label(index).as_deref(),
            ));
        }
        names
    }

    /// The basis of the stack of a unit: the lights of its groups and how each is calibrated.
    pub fn basis_of_unit(&self, unit: &RunUnit) -> crate::stack_basis::StackBasis {
        let set = &self.light_sets[unit.set_index];
        crate::stack_basis::StackBasis {
            filter: set.filter.clone(),
            is_only_filter: !self.multiple_filters(),
            groups: self
                .groups
                .iter()
                .filter(|group| group.set_index == unit.set_index && group.tile == unit.tile)
                .map(|group| self.calibration_of(group))
                .collect(),
        }
    }

    /// The name a set's frames carry in the plan's frames, for the log of a filter without lights in the reference tile.
    pub fn filter_name(&self, set_index: usize) -> String {
        self.set_label(set_index)
            .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
    }
}
