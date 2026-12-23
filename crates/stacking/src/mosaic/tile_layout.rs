//! Swift: `Mosaic/TileLayout.swift`. Which tile each light of a project belongs to (SIDEREA-156). Pure: positions come in
//! ([`FramePositions`](super::frame_positions) reads them), the tiles go out.
//!
//! 1. A manual override wins.
//! 2. Else the position ([`FramePosition`]): the light goes to the nearest tile whose centre is within `radius_degrees`, else it
//!    starts a proposed tile at its own position. Lights are taken in the order they were captured, so the same lights always give
//!    the same tiles. The centres of proposed tiles are then moved to the median of their lights and all lights are assigned once
//!    more; the centres of stored tiles never move.
//! 3. A light matched by its stars ([`FramePosition::Matched`]) takes the tile of the frame it matched, which must have a tile of
//!    its own from 1 or 2.
//! 4. Else it is unplaced.

use crate::l10n::trf;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::SkyCoordinate;

use super::TileId;
use crate::frame_project::FrameEntry;
use crate::time::Moment;

/// A tile of the mosaic: its sky position and number are fixed once it is written, so lights added later find the same tile again.
#[derive(Debug, Clone, PartialEq)]
pub struct MosaicTile {
    /// Swift: `TileID` (a string such as "tile-3").
    pub id: String,
    /// Creation order; gives the title "Tile 3".
    pub number: i64,
    pub center: SkyCoordinate,
    /// The user's name for the tile; `None` shows the title.
    pub name: Option<String>,
    /// The light the tile's stack was last aligned onto. The next run prefers it as long as it is in the stack and not marked.
    pub last_reference: Option<PathBuf>,
}

impl MosaicTile {
    pub fn new(id: impl Into<String>, number: i64, center: SkyCoordinate) -> MosaicTile {
        MosaicTile {
            id: id.into(),
            number,
            center,
            name: None,
            last_reference: None,
        }
    }

    /// The id a tile of this number gets.
    pub fn id_for_number(number: i64) -> TileId {
        format!("tile-{number}")
    }

    /// The user's name, else "Tile 3".
    pub fn title(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| trf("Tile %lld", &[&self.number]))
    }
}

/// Where the sky position of a light came from, best first.
#[derive(Debug, Clone, PartialEq)]
pub enum FramePosition {
    /// The centre of the light's stored plate solution.
    Solved(SkyCoordinate),
    /// The pointing in the light's header.
    Pointing(SkyCoordinate),
    /// The light shares its stars with the other frame (`FramePositions::match_stars`), so it belongs to that frame's tile.
    Matched(PathBuf),
    /// Nothing is known.
    None,
}

/// How a light came to its tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSource {
    /// The user put it there.
    Manual,
    Solved,
    Pointing,
    StarMatch,
}

/// Which tile each light of a project belongs to (see the module's description).
#[derive(Debug, Clone, PartialEq)]
pub struct TileLayout {
    /// The stored tiles and the proposed ones, by number.
    pub tiles: Vec<MosaicTile>,
    /// The tile of every placed light.
    pub tile_of: BTreeMap<PathBuf, TileId>,
    pub source: BTreeMap<PathBuf, TileSource>,
    /// The lights without an override, a position or a match, in capture order.
    pub unplaced: Vec<PathBuf>,
    /// The tiles of `tiles` that are not stored yet; `FrameProject::adopt_proposed_tiles` stores them.
    pub proposed: Vec<MosaicTile>,
    /// The distance within which a light joins a tile, in degrees.
    pub radius_degrees: f64,
}

/// One tile while the layout is made.
struct Cluster {
    id: TileId,
    number: i64,
    center: SkyCoordinate,
    is_stored: bool,
    name: Option<String>,
    last_reference: Option<PathBuf>,
}

impl TileLayout {
    /// The radius when neither a pixel scale nor a solution tells the field size: 6 arcminutes.
    pub const FALLBACK_RADIUS_DEGREES: f64 = 6.0 / 60.0;
    /// The radius never falls below 3 arcminutes (dither and centring errors are a few), unless the cap of a very small field is
    /// lower.
    pub const MINIMUM_RADIUS_DEGREES: f64 = 3.0 / 60.0;

    /// A quarter of the field's short side, at least 3 arcminutes and at most 0.35 of the side: neighbouring tiles overlap by at most
    /// 65 %, so their centres are at least 0.35 sides apart.
    pub fn radius_degrees(field_short_side: Option<f64>) -> f64 {
        match field_short_side {
            Some(side) if side > 0.0 && side.is_finite() => (0.25 * side)
                .max(Self::MINIMUM_RADIUS_DEGREES)
                .min(0.35 * side),
            _ => Self::FALLBACK_RADIUS_DEGREES,
        }
    }

    /// The lights in capture order: by `moments` (the project's `sort_moment_of`), else the header time, lights without a time last;
    /// ties by path.
    pub fn capture_order(
        lights: &[FrameEntry],
        moments: &BTreeMap<PathBuf, Moment>,
    ) -> Vec<FrameEntry> {
        let moment = |light: &FrameEntry| -> Moment {
            moments
                .get(&light.url)
                .copied()
                .or(light.captured_at)
                .unwrap_or(Moment::MAX)
        };
        let mut ordered = lights.to_vec();
        // Swift compares the path text, not the path components.
        ordered.sort_by(|left, right| {
            moment(left)
                .cmp(&moment(right))
                .then_with(|| left.url.to_string_lossy().cmp(&right.url.to_string_lossy()))
        });
        ordered
    }

    /// `stored` are the project's tiles, `overrides` the user's choices (an id that is not stored is ignored), `positions` what is
    /// known of each light (a light missing there has no position). `field_short_side` is the short side of a light's field in
    /// degrees, `None` when unknown. `moments` are the capture moments to order the lights by; a light without one is ordered by its
    /// `captured_at`.
    pub fn make(
        lights: &[FrameEntry],
        stored: &[MosaicTile],
        overrides: &BTreeMap<PathBuf, TileId>,
        positions: &BTreeMap<PathBuf, FramePosition>,
        field_short_side: Option<f64>,
        moments: &BTreeMap<PathBuf, Moment>,
    ) -> TileLayout {
        let radius = Self::radius_degrees(field_short_side);
        let ordered = Self::capture_order(lights, moments);
        let mut stored_tiles: Vec<&MosaicTile> = stored.iter().collect();
        stored_tiles.sort_by_key(|tile| tile.number);
        // By number: the stored tiles, then the proposed ones, so the first of two equally near centres is the lower number.
        let mut clusters: Vec<Cluster> = stored_tiles
            .iter()
            .map(|tile| Cluster {
                id: tile.id.clone(),
                number: tile.number,
                center: tile.center,
                is_stored: true,
                name: tile.name.clone(),
                last_reference: tile.last_reference.clone(),
            })
            .collect();
        let first_proposed_number = stored_tiles
            .iter()
            .map(|tile| tile.number)
            .max()
            .unwrap_or(0)
            + 1;

        let mut cluster_of: BTreeMap<PathBuf, usize> = BTreeMap::new();
        let mut source: BTreeMap<PathBuf, TileSource> = BTreeMap::new();
        let mut position_of: BTreeMap<PathBuf, SkyCoordinate> = BTreeMap::new();
        let mut matches: Vec<(PathBuf, PathBuf)> = Vec::new();

        fn nearest(clusters: &[Cluster], position: &SkyCoordinate, radius: f64) -> Option<usize> {
            let mut best: Option<(usize, f64)> = None;
            for (index, cluster) in clusters.iter().enumerate() {
                let distance = cluster.center.angular_separation(position);
                // The first of equally near centres wins.
                if distance <= radius && distance < best.map_or(f64::INFINITY, |(_, d)| d) {
                    best = Some((index, distance));
                }
            }
            best.map(|(index, _)| index)
        }

        for light in &ordered {
            if let Some(id) = overrides.get(&light.url)
                && let Some(index) = clusters
                    .iter()
                    .position(|cluster| cluster.is_stored && &cluster.id == id)
            {
                cluster_of.insert(light.url.clone(), index);
                source.insert(light.url.clone(), TileSource::Manual);
                continue;
            }
            let position = match positions.get(&light.url).unwrap_or(&FramePosition::None) {
                FramePosition::Solved(coordinate) => {
                    source.insert(light.url.clone(), TileSource::Solved);
                    *coordinate
                }
                FramePosition::Pointing(coordinate) => {
                    source.insert(light.url.clone(), TileSource::Pointing);
                    *coordinate
                }
                FramePosition::Matched(anchor) => {
                    matches.push((light.url.clone(), anchor.clone()));
                    continue;
                }
                FramePosition::None => continue,
            };
            position_of.insert(light.url.clone(), position);
            if let Some(index) = nearest(&clusters, &position, radius) {
                cluster_of.insert(light.url.clone(), index);
            } else {
                let number =
                    first_proposed_number + clusters.len() as i64 - stored_tiles.len() as i64;
                clusters.push(Cluster {
                    id: MosaicTile::id_for_number(number),
                    number,
                    center: position,
                    is_stored: false,
                    name: None,
                    last_reference: None,
                });
                cluster_of.insert(light.url.clone(), clusters.len() - 1);
            }
        }

        // The centre of a proposed tile is the median of its lights; then every light with a position is assigned once more.
        // A light that is out of reach of every centre stays where it was.
        for (index, cluster) in clusters.iter_mut().enumerate() {
            if cluster.is_stored {
                continue;
            }
            let members: Vec<SkyCoordinate> = ordered
                .iter()
                .filter(|light| cluster_of.get(&light.url) == Some(&index))
                .filter_map(|light| position_of.get(&light.url).copied())
                .collect();
            if let Some(center) = median_position(&members) {
                cluster.center = center;
            }
        }
        for light in &ordered {
            let Some(position) = position_of.get(&light.url) else {
                continue;
            };
            if let Some(index) = nearest(&clusters, position, radius) {
                cluster_of.insert(light.url.clone(), index);
            }
        }

        for (light, anchor) in matches {
            let Some(&index) = cluster_of.get(&anchor) else {
                continue;
            };
            cluster_of.insert(light.clone(), index);
            source.insert(light, TileSource::StarMatch);
        }

        // A proposed tile that lost all its lights goes; the others are numbered without gaps after the stored ones.
        let used: BTreeSet<usize> = cluster_of.values().copied().collect();
        let mut final_id: BTreeMap<usize, TileId> = BTreeMap::new();
        let mut tiles: Vec<MosaicTile> = Vec::new();
        let mut next_number = first_proposed_number;
        for (index, cluster) in clusters.iter().enumerate() {
            if cluster.is_stored {
                final_id.insert(index, cluster.id.clone());
                tiles.push(MosaicTile {
                    id: cluster.id.clone(),
                    number: cluster.number,
                    center: cluster.center,
                    name: cluster.name.clone(),
                    last_reference: cluster.last_reference.clone(),
                });
            } else if used.contains(&index) {
                let id = MosaicTile::id_for_number(next_number);
                final_id.insert(index, id.clone());
                tiles.push(MosaicTile::new(id, next_number, cluster.center));
                next_number += 1;
            }
        }
        let stored_ids: BTreeSet<&str> = stored_tiles.iter().map(|tile| tile.id.as_str()).collect();
        TileLayout {
            proposed: tiles
                .iter()
                .filter(|tile| !stored_ids.contains(tile.id.as_str()))
                .cloned()
                .collect(),
            tile_of: cluster_of
                .iter()
                .filter_map(|(url, index)| final_id.get(index).map(|id| (url.clone(), id.clone())))
                .collect(),
            source: source
                .into_iter()
                .filter(|(url, _)| cluster_of.contains_key(url))
                .collect(),
            unplaced: ordered
                .iter()
                .map(|light| light.url.clone())
                .filter(|url| !cluster_of.contains_key(url))
                .collect(),
            tiles,
            radius_degrees: radius,
        }
    }
}

/// The median of the positions, per axis; the right ascension is taken around the first position so a group across 0 degrees works.
fn median_position(positions: &[SkyCoordinate]) -> Option<SkyCoordinate> {
    let first = positions.first()?;
    fn middle(mut values: Vec<f64>) -> f64 {
        values.sort_by(f64::total_cmp);
        let half = values.len() / 2;
        if values.len().is_multiple_of(2) {
            (values[half - 1] + values[half]) / 2.0
        } else {
            values[half]
        }
    }
    let offsets: Vec<f64> = positions
        .iter()
        .map(|position| ((position.ra - first.ra + 540.0) % 360.0) - 180.0)
        .collect();
    Some(SkyCoordinate::new(
        first.ra + middle(offsets),
        middle(positions.iter().map(|position| position.dec).collect()),
    ))
}
