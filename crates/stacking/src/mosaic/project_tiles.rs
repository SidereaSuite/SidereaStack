//! Swift: `Mosaic/FrameProject+Tiles.swift`. The project's tiles (SIDEREA-156): the stored records and the user's overrides. Which
//! light is in which tile is [`TileLayout`], which reads both and the positions of the lights.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::TileId;
use super::tile_layout::{FramePosition, TileLayout};
use crate::frame_project::{FrameEntry, FrameProject};
use crate::stacking_session::FrameGroup;
use crate::time::Moment;

impl FrameProject {
    /// The tile of every light of the project (excluded ones too: they keep their tile in the table) from the stored tiles, the
    /// overrides and `positions` (`frame_positions::load`). `solved_field_short_side` is the short side of a stored solution's field
    /// in degrees; it sizes the tiles when no light's header gives the pixel scale (focal length and pixel size). Nothing is
    /// stored: call `adopt_proposed_tiles` with the result to keep the new tiles.
    pub fn tile_layout(
        &self,
        positions: &BTreeMap<PathBuf, FramePosition>,
        solved_field_short_side: Option<f64>,
    ) -> TileLayout {
        let lights = self.entries_in(FrameGroup::Lights);
        // The first light that names a pixel scale gives the field size; all lights of a project come from one camera and scope.
        let header_side = self.session[FrameGroup::Lights].iter().find_map(|light| {
            let scale = light.info.metadata.approximate_pixel_scale()?;
            Some(scale * light.info.width.min(light.info.height) as f64 / 3600.0)
        });
        let moments = self.sort_moments_of(&lights);
        TileLayout::make(
            &lights,
            &self.tiles,
            &self.tile_overrides,
            positions,
            header_side.or(solved_field_short_side),
            &moments,
        )
    }

    /// The capture moment of each light that has one (`sort_moment_of`), to order the lights by.
    pub(super) fn sort_moments_of(&self, lights: &[FrameEntry]) -> BTreeMap<PathBuf, Moment> {
        let mut moments = BTreeMap::new();
        for light in lights {
            if let Some(moment) = self.sort_moment_of(light) {
                moments.entry(light.url.clone()).or_insert(moment);
            }
        }
        moments
    }

    /// Forgets every tile and every light the user put in one, so the next look at the layout cuts the tiles from the sky positions
    /// of the lights again, numbered from 1 in capture order. Names the user gave and the references remembered per tile go with
    /// them.
    pub fn reset_tiles(&mut self) {
        self.tiles.clear();
        self.tile_overrides.clear();
    }

    /// Puts lights into the tile `id`, or back to automatic with `None`. Frames that are not lights and ids the project has no tile
    /// for are ignored (so a stale menu entry cannot store a tile that does not exist).
    pub fn set_tile(&mut self, id: Option<&str>, urls: &BTreeSet<PathBuf>) {
        if let Some(id) = id
            && !self.tiles.iter().any(|tile| tile.id == id)
        {
            return;
        }
        let mut lights: BTreeSet<&PathBuf> = self.session[FrameGroup::Lights]
            .iter()
            .map(|frame| &frame.url)
            .collect();
        lights.extend(
            self.missing_in(FrameGroup::Lights)
                .into_iter()
                .map(|frame| &frame.url),
        );
        let chosen: Vec<PathBuf> = urls
            .iter()
            .filter(|url| lights.contains(url))
            .cloned()
            .collect();
        for url in chosen {
            match id {
                Some(id) => {
                    self.tile_overrides.insert(url, id.to_string());
                }
                None => {
                    self.tile_overrides.remove(&url);
                }
            }
        }
    }

    /// Names a tile; `None` or only blanks go back to "Tile <number>".
    pub fn rename_tile(&mut self, id: &str, name: Option<&str>) {
        let Some(tile) = self.tiles.iter_mut().find(|tile| tile.id == id) else {
            return;
        };
        let trimmed = name.map_or("", str::trim);
        tile.name = (!trimmed.is_empty()).then(|| trimmed.to_string());
    }

    /// Stores the tiles `layout` proposes, as they are (the layout's assignments name them), after the stored ones by number. A tile
    /// the project has already is left alone, so adopting twice changes nothing and a stored centre never moves.
    pub fn adopt_proposed_tiles(&mut self, layout: &TileLayout) {
        let known: BTreeSet<TileId> = self.tiles.iter().map(|tile| tile.id.clone()).collect();
        self.tiles.extend(
            layout
                .proposed
                .iter()
                .filter(|tile| !known.contains(&tile.id))
                .cloned(),
        );
        self.tiles.sort_by_key(|tile| tile.number);
    }
}
