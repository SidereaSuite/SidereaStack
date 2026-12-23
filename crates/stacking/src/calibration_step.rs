//! Swift: `CalibrationStep`. Turns raw lights into calibrated lights: `(light - dark [- bias]) / flat`, then optionally hot and cold
//! pixels are replaced. Every master is optional and a missing one skips its part. Works on un-debayered Bayer data; the masters
//! come from `MasterFrameStep`.

use std::path::{Path, PathBuf};

use stack_core::ImageBuffer;

use crate::calibration_math::CalibrationMath;
use crate::error::StackingError;
use crate::l10n::{tr, tr_en};
use crate::master_library::is_bias_subtracted;
use crate::step::{DisplayOnly, StackingContext, StackingStep, StepLabel, StepTile, StepVariant};

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationStep {
    /// Tells this run apart from the calibration of other lights ("CL, 180 s"); `None` when all lights are calibrated together.
    pub set: Option<String>,
    /// The capture session whose lights these are (`CaptureSession::id`); `None` for one session. It is part of the step's folder.
    pub session: Option<String>,
    /// The title of the session for the name ("Calibrate Lights \u{b7} 20 Apr 2026"). No part of the cache key: renaming the
    /// session does not make the result stale.
    pub session_title: DisplayOnly<Option<String>>,
    /// The session as the run log writes it ("2026-04-20", the label of its file names), the same in every language. `None`: the
    /// title stands in. No part of the cache key.
    pub log_session: DisplayOnly<Option<String>>,
    /// The stack variant whose calibration this is (SIDEREA-159); `None` for the project's own.
    pub variant: Option<StepVariant>,
    /// The mosaic tile whose lights these are (SIDEREA-255); `None` for a plain stack.
    pub tile: Option<StepTile>,
    pub master_bias: Option<PathBuf>,
    pub master_dark: Option<PathBuf>,
    pub master_flat: Option<PathBuf>,
    /// Replace hot and cold pixels by the median of their same-color neighbours.
    pub corrects_cosmetics: bool,
    /// How many sigma a pixel must differ from its neighbours to count as hot or cold.
    pub cosmetic_sigma: f32,
}

impl Default for CalibrationStep {
    fn default() -> CalibrationStep {
        CalibrationStep {
            set: None,
            session: None,
            session_title: DisplayOnly(None),
            log_session: DisplayOnly(None),
            variant: None,
            tile: None,
            master_bias: None,
            master_dark: None,
            master_flat: None,
            corrects_cosmetics: true,
            cosmetic_sigma: 5.0,
        }
    }
}

impl CalibrationStep {
    /// `light` with the masters applied. Fails with `StackingError::CalibrationFrameMismatch` if a master differs from the light in
    /// size or channel count.
    ///
    /// A dark marked `BIASSUB` (see `MasterFrameStep`) holds only the dark signal: it is scaled by the ratio of the exposure times
    /// (1 if either is unknown) and the bias is subtracted separately. Any other dark already contains the bias, so it is subtracted
    /// as is and the bias is not subtracted again.
    pub fn calibrate(
        light: &ImageBuffer,
        bias: Option<&ImageBuffer>,
        dark: Option<&ImageBuffer>,
        flat: Option<&ImageBuffer>,
        corrects_cosmetics: bool,
        cosmetic_sigma: f32,
    ) -> Result<ImageBuffer, StackingError> {
        for master in [bias, dark, flat].into_iter().flatten() {
            if master.width() != light.width()
                || master.height() != light.height()
                || master.channel_count() != light.channel_count()
            {
                return Err(StackingError::CalibrationFrameMismatch);
            }
        }

        let mut result = light.clone();
        if let Some(dark) = dark {
            if is_bias_subtracted(&dark.metadata) {
                if let Some(bias) = bias {
                    result = result.subtracting(bias)?;
                }
                let mut factor = 1.0_f32;
                if let (Some(light_exposure), Some(dark_exposure)) =
                    (light.metadata.exposure_time, dark.metadata.exposure_time)
                    && dark_exposure > 0.0
                {
                    factor = (light_exposure / dark_exposure) as f32;
                }
                result = result.subtracting_scaled(dark, factor)?;
            } else {
                result = result.subtracting(dark)?;
            }
        } else if let Some(bias) = bias {
            result = result.subtracting(bias)?;
        }
        if let Some(flat) = flat {
            result = result.dividing_by_flat(flat)?;
        }
        if corrects_cosmetics {
            result = result.correcting_outliers(cosmetic_sigma);
        }
        Ok(result)
    }
}

impl StackingStep for CalibrationStep {
    type Output = Vec<PathBuf>;

    fn id(&self) -> String {
        StepLabel::id_tiled(
            "calibrate",
            self.set.as_deref(),
            self.session.as_deref(),
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        StepLabel::name_tiled(
            &tr("Calibrate Lights"),
            self.set.as_deref().map(StepLabel::display_set).as_deref(),
            self.session_title.0.as_deref(),
            self.tile.as_ref().map(|tile| tile.title.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name_tiled(
            &tr_en("Calibrate Lights"),
            self.set.as_deref(),
            self.log_session
                .0
                .as_deref()
                .or(self.session_title.0.as_deref()),
            self.tile.as_ref().map(|tile| tile.id.as_str()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn cache_inputs(&self) -> Vec<PathBuf> {
        [&self.master_bias, &self.master_dark, &self.master_flat]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }

    /// One line for the log: the masters this run of the step applies ("none" for a part it skips).
    fn log_details(&self) -> Vec<String> {
        fn file(master: &Option<PathBuf>) -> String {
            master.as_deref().and_then(Path::file_name).map_or_else(
                || "none".to_string(),
                |name| name.to_string_lossy().into_owned(),
            )
        }
        vec![format!(
            "{}: bias {}, dark {}, flat {}",
            self.log_name(),
            file(&self.master_bias),
            file(&self.master_dark),
            file(&self.master_flat)
        )]
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<Vec<PathBuf>, StackingError> {
        let read = |master: &Option<PathBuf>| -> Result<Option<ImageBuffer>, StackingError> {
            master.as_deref().map(|file| context.read(file)).transpose()
        };
        let bias = read(&self.master_bias)?;
        let dark = read(&self.master_dark)?;
        let flat = read(&self.master_flat)?;
        context.process_frames(frames, self, |_, light| {
            Self::calibrate(
                &light,
                bias.as_ref(),
                dark.as_ref(),
                flat.as_ref(),
                self.corrects_cosmetics,
                self.cosmetic_sigma,
            )
        })
    }
}
