//! Swift: `TileStackStep`. The integration of one tile of a mosaic (one tile x one filter), kept in the cache (SIDEREA-156,
//! SIDEREA-255).
//!
//! A plain stack is not cached: it is the last step and its result goes straight to the window. A tile's stack is an intermediate
//! result of the mosaic, and "a new frame only recomputes its own tile" needs it on disk. So this step runs an [`IntegrationStep`]
//! whose empty pixels are NaN (a tile's border is not black sky) and which also counts coverage, and writes both images into its own
//! folder: `stack.fits` and `coverage.fits`, in that order. What the integration reported (the rejections and the normalization) is
//! kept in the cache record and told again when the files are reused.

use std::path::PathBuf;
use std::sync::Arc;

use stack_io::{FitsWriter, ImageWriter};

use crate::error::StackingError;
use crate::integration_step::IntegrationStep;
use crate::l10n::{tr, tr_en};
use crate::sigma_clipping::SigmaClipping;
use crate::step::{DisplayOnly, StackingContext, StackingEvent, StackingStep, StepLabel, StepName};

#[derive(Debug, Clone)]
pub struct TileStackStep {
    /// The integration this step runs, with `empty_value` NaN and `makes_coverage` on. Part of the cache key, so clipping,
    /// normalization and the empty value all invalidate the saved result.
    pub integration: IntegrationStep,
    /// Tells this tile apart from the others (`tile-3`); part of the id, so every tile has a cache folder of its own.
    pub tile: String,
    /// The tile as the screen names it ("Tile 3" or the user's name); not part of the cache key.
    tile_title: DisplayOnly<Option<String>>,
}

impl TileStackStep {
    pub const STACK_FILE_NAME: &'static str = "stack.fits";
    pub const COVERAGE_FILE_NAME: &'static str = "coverage.fits";

    pub fn new(
        clipping: SigmaClipping,
        normalizes: bool,
        set: Option<String>,
        tile: &str,
        tile_title: Option<String>,
    ) -> TileStackStep {
        TileStackStep {
            integration: IntegrationStep {
                set,
                clipping,
                normalizes,
                empty_value: f32::NAN,
                makes_coverage: true,
                ..IntegrationStep::default()
            },
            tile: tile.to_string(),
            tile_title: DisplayOnly(tile_title),
        }
    }
}

impl StackingStep for TileStackStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        StepLabel::id_tiled(
            "integrate",
            self.integration.set.as_deref(),
            None,
            Some(&self.tile),
            None,
        )
    }

    fn name(&self) -> String {
        StepLabel::name_tiled(
            &tr("Integrate"),
            self.integration
                .set
                .as_deref()
                .map(StepLabel::display_set)
                .as_deref(),
            None,
            Some(self.tile_title.0.as_deref().unwrap_or(&self.tile)),
            None,
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name_tiled(
            &tr_en("Integrate"),
            self.integration.set.as_deref(),
            None,
            Some(&self.tile),
            None,
        )
    }

    /// Writes `[stack.fits, coverage.fits]` into the step's folder. Run it through `StackingContext::cached`, which removes the
    /// folder again when this fails.
    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        // The integration reports its progress under its own name; the progress list knows this step by its own.
        let integration_name = self.integration.log_name();
        let step_name = StepName::of(self);
        let forward = context.sink();
        let inner = context.rerouted(Arc::new(move |event| match event {
            StackingEvent::Progress {
                log_name,
                completed,
                total,
                ..
            } if log_name == integration_name => forward(step_name.progress(completed, total)),
            other => forward(other),
        }));
        let result = self.integration.run(frames, &inner)?;
        let coverage = result.coverage.ok_or(StackingError::NoFrames)?;

        let directory = context.step_directory(&self.id());
        std::fs::create_dir_all(&directory)
            .map_err(|error| stack_io::ImageFileError::writing(&directory, &error))?;
        let stack_file = directory.join(Self::STACK_FILE_NAME);
        let coverage_file = directory.join(Self::COVERAGE_FILE_NAME);
        FitsWriter.write(&result.image, &stack_file)?;
        FitsWriter.write(&coverage, &coverage_file)?;
        Ok(vec![stack_file, coverage_file])
    }
}
