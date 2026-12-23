//! Swift: `Mosaic/FramePositions.swift`. Reads where the lights of a project point (SIDEREA-156): the I/O half of
//! [`TileLayout`]. It only reads what the project already has through [`MosaicAnalysis`] (the Analyze step's measurements and plate
//! solutions) and never measures or solves anything.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stack_core::Star;

use super::reference_world::MosaicAnalysis;
use super::tile_layout::{FramePosition, TileLayout, TileSource};
use crate::alignment::StarMatcher;
use crate::frame_project::{FrameEntry, FrameProject};
use crate::stacking_session::FrameGroup;

pub struct FramePositions;

impl FramePositions {
    /// A light needs this many stars in common with a tile's anchor frame to join the tile by its stars.
    pub const MINIMUM_STAR_MATCHES: usize = 12;

    /// The position of every light that has one: the centre of its stored plate solution (valid by the same rule as
    /// `ReferenceWorld.stored`), else the pointing in its header. A light with neither is not in the result.
    pub fn load(
        lights: &[FrameEntry],
        analysis: &dyn MosaicAnalysis,
    ) -> BTreeMap<PathBuf, FramePosition> {
        let mut result = BTreeMap::new();
        for light in lights {
            if let Some(world) = analysis.world(&light.url, light.width, light.height) {
                result.insert(
                    light.url.clone(),
                    FramePosition::Solved(world.wcs.center(light.width, light.height)),
                );
            } else if let Some(pointing) = light.pointing {
                result.insert(light.url.clone(), FramePosition::Pointing(pointing));
            }
        }
        result
    }

    /// The short side of the field of the first light with a stored solution, in degrees; `None` without one. It sizes the tiles when
    /// no header names the pixel scale.
    pub fn solved_field_short_side(
        lights: &[FrameEntry],
        analysis: &dyn MosaicAnalysis,
    ) -> Option<f64> {
        lights.iter().find_map(|light| {
            let world = analysis.world(&light.url, light.width, light.height)?;
            let (width, height) = world.wcs.field_size(light.width, light.height);
            Some(width.min(height))
        })
    }

    /// The lights that share at least `MINIMUM_STAR_MATCHES` stars with one of the anchor frames (one per tile), as
    /// `FramePosition::Matched` that anchor. It compares the stored star lists of the Analyze step; a light that is not measured is
    /// skipped. A light takes the anchor with the most matches; of equal ones, the anchor captured closest in time.
    pub fn match_stars(
        lights: &[FrameEntry],
        anchors: &[FrameEntry],
        analysis: &dyn MosaicAnalysis,
        matcher: &StarMatcher,
    ) -> BTreeMap<PathBuf, FramePosition> {
        let anchor_stars: Vec<(&FrameEntry, Vec<Star>)> = anchors
            .iter()
            .filter_map(|anchor| Some((anchor, stars_of(&anchor.url, analysis)?)))
            .collect();
        let mut result = BTreeMap::new();
        for light in lights {
            let Some(own) = stars_of(&light.url, analysis) else {
                continue;
            };
            let mut by_distance: Vec<&(&FrameEntry, Vec<Star>)> = anchor_stars.iter().collect();
            by_distance.sort_by(|left, right| {
                time_distance(light, left.0)
                    .total_cmp(&time_distance(light, right.0))
                    .then_with(|| {
                        left.0
                            .url
                            .to_string_lossy()
                            .cmp(&right.0.url.to_string_lossy())
                    })
            });
            let mut best: Option<(&Path, usize)> = None;
            for (anchor, stars) in by_distance {
                let Some((_, matches)) = matcher.transform(stars, &own) else {
                    continue;
                };
                if matches < Self::MINIMUM_STAR_MATCHES {
                    continue;
                }
                if matches > best.map_or(0, |(_, count)| count) {
                    best = Some((&anchor.url, matches));
                }
            }
            if let Some((anchor, _)) = best {
                result.insert(
                    light.url.clone(),
                    FramePosition::Matched(anchor.to_path_buf()),
                );
            }
        }
        result
    }

    /// The tile layout of a project as far as its stored data tells: the positions of the lights (`load`), then the lights without
    /// one matched by their stars against one anchor frame per tile: the tile's last reference when it is one of its lights, else its
    /// first light with a measurement. Nothing is stored; adopt the proposed tiles with `FrameProject::adopt_proposed_tiles`.
    pub fn layout_of(project: &FrameProject, analysis: &dyn MosaicAnalysis) -> TileLayout {
        let lights = project.entries_in(FrameGroup::Lights);
        let mut positions = Self::load(&lights, analysis);
        let solved_side = Self::solved_field_short_side(&lights, analysis);
        let first = project.tile_layout(&positions, solved_side);
        if first.unplaced.is_empty() {
            return first;
        }

        let by_url: BTreeMap<&PathBuf, &FrameEntry> =
            lights.iter().map(|light| (&light.url, light)).collect();
        let ordered = TileLayout::capture_order(&lights, &project.sort_moments_of(&lights));
        let anchors: Vec<FrameEntry> = first
            .tiles
            .iter()
            .filter_map(|tile| {
                // Only lights placed by their own position are anchors; one the user put there or that was matched is not
                // necessarily on it.
                let members: Vec<&FrameEntry> = ordered
                    .iter()
                    .filter(|light| {
                        first.tile_of.get(&light.url) == Some(&tile.id)
                            && matches!(
                                first.source.get(&light.url),
                                Some(TileSource::Solved | TileSource::Pointing)
                            )
                    })
                    .collect();
                let preferred = tile
                    .last_reference
                    .as_ref()
                    .and_then(|url| members.iter().find(|light| &light.url == url));
                preferred
                    .into_iter()
                    .chain(members.iter())
                    .find(|light| stars_of(&light.url, analysis).is_some())
                    .map(|light| (*light).clone())
            })
            .collect();
        let unplaced: Vec<FrameEntry> = first
            .unplaced
            .iter()
            .filter_map(|url| by_url.get(url).map(|light| (*light).clone()))
            .collect();
        let matched = Self::match_stars(&unplaced, &anchors, analysis, &StarMatcher::default());
        if matched.is_empty() {
            return first;
        }
        for (url, position) in matched {
            positions.entry(url).or_insert(position);
        }
        project.tile_layout(&positions, solved_side)
    }
}

/// Seconds between the capture of two frames; infinite when one has no time.
fn time_distance(first: &FrameEntry, second: &FrameEntry) -> f64 {
    match (first.captured_at, second.captured_at) {
        (Some(a), Some(b)) => (a - b).abs() as f64,
        _ => f64::INFINITY,
    }
}

/// The stored stars of a measured frame as the matcher wants them: they come brightest first, so the flux falls with the position in
/// the list. `None` when the frame has no valid measurement or too few stars to match.
pub(super) fn stars_of(url: &Path, analysis: &dyn MosaicAnalysis) -> Option<Vec<Star>> {
    let marks = analysis.stars(url).filter(|marks| marks.len() >= 3)?;
    let count = marks.len();
    Some(
        marks
            .iter()
            .enumerate()
            .map(|(index, mark)| Star {
                x: mark.x,
                y: mark.y,
                flux: (count - index) as f32,
                peak: 0.0,
                fwhm: mark.fwhm,
                elongation: mark.elongation,
                snr: 0.0,
                angle: 0.0,
                is_large: false,
            })
            .collect(),
    )
}
