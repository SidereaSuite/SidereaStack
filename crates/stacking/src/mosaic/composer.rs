//! Swift: `Mosaic/MosaicComposer.swift`. Puts the stacked tiles of one filter on the mosaic canvas (SIDEREA-156, SIDEREA-255): the
//! surface is the reference tile's raster ([`MosaicGrid`]), every other tile is resampled into it through its world coordinates,
//! leveled to the reference ([`MosaicBackground`]) and blended ([`MosaicBlend`]). Nothing is cached; a mosaic is made again from the
//! tile stacks on every run.
//!
//! Memory is bounded: only the result (`width x height x channels` floats), one band of it and one tile (stack, resampled box, mask)
//! are in memory at once. The resampled tiles wait on disk in a folder of their own that is removed again whatever happens. For RGB
//! at the 200 MP limit that is about 2.4 GB for the result, 50 MB for a band of 512 rows and 0.8 GB for a 24 MP tile.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use stack_core::{ImageBuffer, Interpolation, Star, StarDetector};
use stack_io::{FitsReader, FitsWriter, ImageReader, ImageWriter};

use super::TileId;
use super::background::{BackgroundModel, BoxStatistics, MosaicBackground, PairKey};
use super::blend::MosaicBlend;
use super::grid::{IntPoint, MosaicGrid, PixelRect, TileFootprint};
use super::placement::{MosaicPlacement, SeamCorrection};
use super::reference_world::ReferenceWorld;
use crate::error::StackingError;
use crate::l10n::{tr, tr_en};
use crate::step::{StackingContext, StackingEvent, StepLabel, StepName};

/// One tile of a mosaic as the composer takes it: its integrated stack and coverage on disk (`TileStackStep`), and the solved world
/// coordinates of the tile's reference frame, which are the stack's.
#[derive(Debug, Clone)]
pub struct MosaicTileInput {
    pub tile: TileId,
    /// "Tile 3" or the name the user gave it; only for [`TilePlacement`].
    pub title: String,
    /// `stack.fits`: the tile's integrated image, NaN where no frame had data.
    pub stack: PathBuf,
    /// `coverage.fits`: one channel, the share of the tile's frames that have data at each pixel.
    pub coverage: PathBuf,
    pub world: ReferenceWorld,
    /// Lights in the tile, for `NCOMBINE` if the stack's header does not say.
    pub frames: usize,
    /// Exposure of all its lights together, for [`TilePlacement`].
    pub seconds: f64,
}

/// How the composer placed and leveled one tile; what the log and the frame report say about it.
#[derive(Debug, Clone, PartialEq)]
pub struct TilePlacement {
    pub tile: TileId,
    pub title: String,
    /// The file the user added whose solution placed the tile.
    pub reference: PathBuf,
    pub frames: usize,
    pub seconds: f64,
    /// Where the tile lies on the canvas.
    pub box_: PixelRect,
    pub correction: SeamCorrection,
    /// Scale, level planes and noise; `1 / background.noise^2` is the tile's blend weight.
    pub background: BackgroundModel,
}

/// The composed mosaic of one filter and how each tile was placed.
#[derive(Debug, Clone)]
pub struct ComposedMosaic {
    pub image: ImageBuffer,
    pub placements: Vec<TilePlacement>,
}

#[derive(Debug, Clone, Copy)]
pub struct MosaicComposer {
    pub interpolation: Interpolation,
    /// Rows of the canvas blended at a time.
    pub band_rows: usize,
}

impl Default for MosaicComposer {
    fn default() -> MosaicComposer {
        MosaicComposer {
            interpolation: Interpolation::Lanczos3,
            band_rows: 512,
        }
    }
}

/// Stars the placement and the brightness scale are measured from, per tile.
const STARS_PER_TILE: usize = 2000;
/// A star counts for the brightness scale with this signal to noise, and below this share of the tile's bright level (not saturated).
const MINIMUM_SNR: f32 = 20.0;
const SATURATION_SHARE: f32 = 0.8;
/// The tile's bright level is this quantile of its luminance (a hot pixel or two must not lift it above saturation), read from at
/// most this many pixels spread over the image.
const BRIGHT_QUANTILE: f64 = 0.9999;
const BRIGHT_SAMPLES: usize = 2_000_000;

/// Removes the folder of the parked tiles whatever happens (Swift: `defer`).
struct ParkedTiles(PathBuf);

impl Drop for ParkedTiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The progress of the composition under the step's name, 100 steps, each reported once.
struct Progress<'a> {
    context: &'a StackingContext,
    step: StepName,
    last: i64,
}

impl Progress<'_> {
    fn report(&mut self, percent: f64) {
        let completed = (percent as i64).clamp(0, 100);
        if completed == self.last {
            return;
        }
        self.last = completed;
        self.context
            .report(self.step.progress(completed as usize, 100));
    }
}

impl MosaicComposer {
    /// The step's title on the screen ("Compose Mosaic CL").
    pub fn name(set: Option<&str>) -> String {
        StepLabel::name(
            &tr("Compose Mosaic"),
            set.map(StepLabel::display_set).as_deref(),
            None,
            None,
        )
    }

    /// The step's name in the log ("Compose Mosaic CL", English).
    pub fn log_name(set: Option<&str>) -> String {
        StepLabel::name(&tr_en("Compose Mosaic"), set, None, None)
    }

    /// Both names of the step; the progress is reported under them.
    pub fn names(set: Option<&str>) -> StepName {
        StepName::new(Self::name(set), Self::log_name(set))
    }

    /// Composes the mosaic of `tiles` (all of one filter, `set`) on `grid`.
    ///
    /// The tiles are blended in the order given. Progress goes out as [`StackingEvent::Progress`] under `name(set)`, 100 steps:
    /// placement 0-10, resampling 10-60, leveling 60-70, blending 70-100. An error if a tile has no box on the canvas, and
    /// `FrameSizeMismatch` if the tiles do not all have the reference tile's channel count.
    pub fn compose(
        &self,
        tiles: &[MosaicTileInput],
        grid: &MosaicGrid,
        set: Option<&str>,
        context: &StackingContext,
    ) -> Result<ComposedMosaic, StackingError> {
        let reference = tiles
            .iter()
            .find(|input| input.tile == grid.reference_tile)
            .ok_or_else(|| unknown_reference(&grid.reference_tile))?;
        let mut progress = Progress {
            context,
            step: Self::names(set),
            last: -1,
        };
        progress.report(0.0);

        // What the tiles are: size, channels, header.
        let reader = FitsReader;
        let mut infos = BTreeMap::new();
        let mut footprints: Vec<TileFootprint> = Vec::new();
        for input in tiles {
            if !grid.boxes.contains_key(&input.tile) {
                return Err(unknown_reference(&input.tile));
            }
            let info = reader.read_info(&input.stack)?;
            // The reference tile is copied onto the canvas pixel for pixel (a plain projection), so its stars stand where its
            // solution without the SIP puts them; the seam stars of the other tiles have to be compared with that, not with the
            // true sky.
            let mut wcs = input.world.wcs.clone();
            if input.tile == grid.reference_tile {
                wcs.sip = None;
            }
            footprints.push(TileFootprint {
                tile: input.tile.clone(),
                width: info.width,
                height: info.height,
                wcs,
            });
            infos.insert(input.tile.clone(), info);
        }
        let channels = infos[&reference.tile].channel_count;
        for input in tiles {
            if infos[&input.tile].channel_count != channels {
                let own = &infos[&reference.tile];
                return Err(StackingError::FrameSizeMismatch {
                    width: own.width,
                    height: own.height,
                    channel_count: channels,
                });
            }
        }

        // Placement (0-10 %): the stars of every tile, then the small corrections and the brightness scales they give.
        let mut stars: BTreeMap<TileId, Vec<Star>> = BTreeMap::new();
        let mut bright_levels: BTreeMap<TileId, f32> = BTreeMap::new();
        for (index, input) in tiles.iter().enumerate() {
            context.cancellation.check()?;
            let stack = reader.read(&input.stack)?;
            let detector = StarDetector {
                max_stars: STARS_PER_TILE,
                ..StarDetector::default()
            };
            stars.insert(input.tile.clone(), detector.detect(&stack));
            bright_levels.insert(input.tile.clone(), Self::bright_level(&stack));
            progress.report(10.0 * (index + 1) as f64 / tiles.len() as f64);
        }
        let rms: BTreeMap<TileId, f64> = tiles
            .iter()
            .map(|input| (input.tile.clone(), input.world.plate.rms_arcsec))
            .collect();
        let refinement = MosaicPlacement::refine(&stars, &footprints, grid, &rms);
        let mut matched_flux: BTreeMap<PairKey, Vec<(f32, f32)>> = BTreeMap::new();
        for (key, matches) in &refinement.matches {
            let peak_a = bright_levels.get(&key.first).copied().unwrap_or(0.0) * SATURATION_SHARE;
            let peak_b = bright_levels.get(&key.second).copied().unwrap_or(0.0) * SATURATION_SHARE;
            matched_flux.insert(
                key.clone(),
                matches
                    .iter()
                    .filter(|found| {
                        found.first.snr >= MINIMUM_SNR
                            && found.second.snr >= MINIMUM_SNR
                            && found.first.peak < peak_a
                            && found.second.peak < peak_b
                    })
                    .map(|found| (found.first.flux, found.second.flux))
                    .collect(),
            );
        }
        let (scales, notes) = MosaicBackground::scales(&matched_flux, &grid.reference_tile);
        for input in tiles {
            if let Some(note) = refinement.dropped.get(&input.tile) {
                context.report(StackingEvent::Message(note.clone()));
            }
            if let Some(note) = notes.get(&input.tile) {
                context.report(StackingEvent::Message(note.clone()));
            }
        }

        // Resampling (10-60 %): each tile into its box, measured and weighted, then parked on disk.
        let directory = context
            .working_directory
            .join(StepLabel::id("mosaic", set, None, None));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)
            .map_err(|error| stack_io::ImageFileError::writing(&directory, &error))?;
        let _parked = ParkedTiles(directory.clone());

        let mut statistics: Vec<BoxStatistics> = Vec::new();
        let mut native_noise: BTreeMap<TileId, f64> = BTreeMap::new();
        let mut files: BTreeMap<TileId, (PathBuf, PathBuf)> = BTreeMap::new();
        for (index, input) in tiles.iter().enumerate() {
            context.cancellation.check()?;
            let box_ = grid.boxes[&input.tile];
            let footprint = &footprints[index];
            if box_.width <= 0 || box_.height <= 0 {
                continue;
            }
            let scale = scales.get(&input.tile).copied().unwrap_or(1.0);

            let stack = reader.read(&input.stack)?;
            let coverage_image = reader.read(&input.coverage)?;
            let (image, mut coverage) = if input.tile == grid.reference_tile {
                // The canvas is the reference tile's own raster, shifted by whole pixels: a copy, no resampling.
                (
                    Self::copied(&stack, box_, grid.reference_origin)?,
                    Self::copied(&coverage_image, box_, grid.reference_origin)?.into_pixels(),
                )
            } else {
                let correction = refinement
                    .corrections
                    .get(&input.tile)
                    .copied()
                    .unwrap_or(SeamCorrection::NONE);
                let placement = MosaicPlacement::grid(footprint, grid, correction)
                    .ok_or_else(|| unknown_reference(&input.tile))?;
                (
                    stack.warped(
                        &placement,
                        box_.width as usize,
                        box_.height as usize,
                        self.interpolation,
                        true,
                    )?,
                    coverage_image
                        .warped(
                            &placement,
                            box_.width as usize,
                            box_.height as usize,
                            Interpolation::Bilinear,
                            false,
                        )?
                        .into_pixels(),
                )
            };
            // Where the image has a gap in any channel the tile has no data, whatever the coverage says.
            let plane = image.pixels_per_channel();
            for (pixel, value) in coverage.iter_mut().enumerate().take(plane) {
                if (0..channels).any(|channel| image.pixels()[channel * plane + pixel].is_nan()) {
                    *value = f32::NAN;
                }
            }

            let measured = MosaicBackground::measure(
                &input.tile,
                &image,
                &coverage,
                box_,
                grid.width,
                grid.height,
            );
            statistics.push(measured);
            // The noise is the stack's own, in its own pixels: resampling smooths a turned tile and would make it look quieter than
            // it is.
            let own = MosaicBackground::measure(
                &input.tile,
                &stack,
                coverage_image.pixels(),
                PixelRect {
                    x: 0,
                    y: 0,
                    width: stack.width() as i64,
                    height: stack.height() as i64,
                },
                stack.width(),
                stack.height(),
            );
            if let Some(native) = MosaicBackground::noise(&own, 1.0) {
                native_noise.insert(input.tile.clone(), native);
            }
            let tile_noise = native_noise
                .get(&input.tile)
                .map(|native| native * scale)
                .filter(|noise| *noise > 0.0)
                .unwrap_or(1.0);
            let weights = MosaicBlend::weights(
                &coverage,
                box_.width as usize,
                box_.height as usize,
                MosaicBlend::feather_width(footprint.width, footprint.height),
                tile_noise,
            )?;
            let image_file = directory.join(format!("tile-{index}.fits"));
            let weights_file = directory.join(format!("tile-{index}-weight.fits"));
            FitsWriter.write(&image, &image_file)?;
            FitsWriter.write(
                &ImageBuffer::new(box_.width as usize, box_.height as usize, 1, weights)?,
                &weights_file,
            )?;
            files.insert(input.tile.clone(), (image_file, weights_file));
            progress.report(10.0 + 50.0 * (index + 1) as f64 / tiles.len() as f64);
        }

        // Leveling (60-70 %).
        context.cancellation.check()?;
        let models = MosaicBackground::solve(
            &statistics,
            &scales,
            &native_noise,
            &grid.reference_tile,
            channels,
            grid.width,
            grid.height,
        );
        progress.report(70.0);

        // Blending (70-100 %): band after band, every tile that reaches into it adds its rows.
        let mut metadata = infos[&reference.tile].metadata.clone();
        metadata.wcs = Some(grid.wcs.clone());
        metadata.bayer_pattern = None;
        let combined: usize = tiles
            .iter()
            .map(|input| Self::combined_frames(&infos, input))
            .sum();
        metadata
            .header_cards
            .insert("NCOMBINE".to_string(), combined.to_string());
        metadata
            .header_cards
            .insert("MOSAIC".to_string(), "T".to_string());
        metadata
            .header_cards
            .insert("MOSTILES".to_string(), tiles.len().to_string());
        let mut mosaic =
            ImageBuffer::filled(grid.width, grid.height, channels, 0.0)?.with_metadata(metadata);
        let band_rows = self.band_rows.max(1);
        let mut start = 0;
        while start < grid.height {
            context.cancellation.check()?;
            let end = (start + band_rows).min(grid.height);
            let mut weight_sum = vec![0.0_f32; grid.width * (end - start)];
            for input in tiles {
                let (Some(box_), Some((image_file, weights_file)), Some(model)) = (
                    grid.boxes.get(&input.tile),
                    files.get(&input.tile),
                    models.get(&input.tile),
                ) else {
                    continue;
                };
                let first = (start as i64).max(box_.y);
                let last = (end as i64).min(box_.y + box_.height);
                if first >= last {
                    continue;
                }
                let local = (first - box_.y) as usize..(last - box_.y) as usize;
                let band = reader.read_rows(local.clone(), image_file)?;
                let weights = reader.read_rows(local, weights_file)?.into_pixels();
                MosaicBlend::accumulate(
                    &band,
                    &weights,
                    model,
                    *box_,
                    start..end,
                    &mut mosaic,
                    &mut weight_sum,
                );
            }
            progress.report(70.0 + 30.0 * end as f64 / grid.height as f64);
            start = end;
        }

        let placements = tiles
            .iter()
            .map(|input| TilePlacement {
                tile: input.tile.clone(),
                title: input.title.clone(),
                reference: input.world.frame.clone(),
                frames: Self::combined_frames(&infos, input),
                seconds: input.seconds,
                box_: grid.boxes[&input.tile],
                correction: refinement
                    .corrections
                    .get(&input.tile)
                    .copied()
                    .unwrap_or(SeamCorrection::NONE),
                background: models.get(&input.tile).cloned().unwrap_or_else(|| {
                    BackgroundModel::identity(channels, grid.width, grid.height)
                }),
            })
            .collect();
        progress.report(100.0);
        Ok(ComposedMosaic {
            image: mosaic,
            placements,
        })
    }

    /// The frames a tile's stack holds: `NCOMBINE` of its header, else the tile's light count.
    fn combined_frames(
        infos: &BTreeMap<TileId, stack_io::FitsImageInfo>,
        input: &MosaicTileInput,
    ) -> usize {
        infos
            .get(&input.tile)
            .and_then(|info| info.metadata.header_cards.get("NCOMBINE"))
            .and_then(|text| text.trim().parse::<usize>().ok())
            .unwrap_or(input.frames)
    }

    /// The level of the brightest stars of a tile: the 99.99 % quantile of its luminance (the mean of the channels, like
    /// `Star::peak`) over the pixels that have data. A star counts as not saturated below `SATURATION_SHARE` of it.
    pub fn bright_level(image: &ImageBuffer) -> f32 {
        let plane = image.pixels_per_channel();
        let channels = image.channel_count();
        let step = (plane / BRIGHT_SAMPLES).max(1);
        let mut samples: Vec<f32> = Vec::with_capacity(plane / step + 1);
        for pixel in (0..plane).step_by(step) {
            let mut sum = 0.0_f32;
            let mut is_data = true;
            for channel in 0..channels {
                let value = image.pixels()[channel * plane + pixel];
                if value.is_nan() {
                    is_data = false;
                    break;
                }
                sum += value;
            }
            if is_data {
                samples.push(sum / channels as f32);
            }
        }
        if samples.is_empty() {
            return 0.0;
        }
        samples.sort_by(f32::total_cmp);
        samples[((samples.len() - 1) as f64 * BRIGHT_QUANTILE) as usize]
    }

    /// A NaN-filled image the size of `box_` with `source` placed so that its pixel (0, 0) lies at the canvas pixel `origin`; what
    /// leaves the box is cut off.
    pub fn copied(
        source: &ImageBuffer,
        box_: PixelRect,
        origin: IntPoint,
    ) -> Result<ImageBuffer, StackingError> {
        let mut result = ImageBuffer::filled(
            box_.width as usize,
            box_.height as usize,
            source.channel_count(),
            f32::NAN,
        )?;
        let shift_x = origin.x - box_.x;
        let shift_y = origin.y - box_.y;
        // A source that lies wholly outside the box would make these bounds cross.
        let left = shift_x.max(0);
        let right = box_.width.min(shift_x + source.width() as i64);
        let top = shift_y.max(0);
        let bottom = box_.height.min(shift_y + source.height() as i64);
        if left >= right || top >= bottom {
            return Ok(result);
        }
        let count = (right - left) as usize;
        let source_plane = source.pixels_per_channel();
        let result_plane = result.pixels_per_channel();
        for channel in 0..source.channel_count() {
            for y in top..bottom {
                let from = channel * source_plane
                    + (y - shift_y) as usize * source.width()
                    + (left - shift_x) as usize;
                let to = channel * result_plane + y as usize * box_.width as usize + left as usize;
                result.pixels_mut()[to..to + count]
                    .copy_from_slice(&source.pixels()[from..from + count]);
            }
        }
        Ok(result)
    }
}

fn unknown_reference(tile: &str) -> StackingError {
    StackingError::Other(super::grid::MosaicError::UnknownReference(tile.to_string()).to_string())
}

/// The directory a composition parks its tiles in, for a test that checks it is removed again.
pub fn parked_directory(working_directory: &Path, set: Option<&str>) -> PathBuf {
    working_directory.join(StepLabel::id("mosaic", set, None, None))
}
