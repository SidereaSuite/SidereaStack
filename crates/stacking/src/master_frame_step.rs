//! Swift: `MasterFrameStep`. Integrates calibration frames into a master frame and writes it as FITS to `<step id>/` in the working
//! directory. Calibration frames stay un-debayered (mono Bayer data), so the master keeps the `bayer_pattern`.
//!
//! The master is recognizable when read back (`is_master`), and takes the median `exposure_time` of its frames so a master dark can
//! be scaled to another exposure time later; its `CCD-TEMP` is the mean of the integrated frames'. Its header also holds `NCOMBINE`
//! (the number of frames integrated), `DATE` (when it was built) and the other cards of its first frame, such as `INSTRUME`; the
//! master library lists these. Its `DATE-OBS` is the earliest readable one among the integrated frames, not the first frame's: the
//! plan picks it together with `uses_camera_clock` (`StackingSession::earliest_date_obs`), so the text and the clock it is read in
//! belong to one frame. When that frame is camera RAW, the DATE-OBS is the camera's wall clock, which `TIMESYS = 'LOCAL'` says.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use stack_core::{FrameType, ImageBuffer};
use stack_io::{FitsReader, FitsWriter, ImageFileError, ImageWriter};

use crate::calibration_math::CalibrationMath;
use crate::error::StackingError;
use crate::integration_step::IntegrationStep;
use crate::l10n::{tr, tr_en};
use crate::sigma_clipping::SigmaClipping;
use crate::stacking_session::StackingSession;
use crate::step::{DisplayOnly, StackingContext, StackingStep, StepLabel, StepVariant};
use crate::time::CaptureTime;

/// Which master a `MasterFrameStep` builds (Swift: `MasterFrameStep.Kind`).
#[derive(Debug, Clone, PartialEq)]
pub enum MasterFrameKind {
    Bias,
    /// With `bias`, the master bias is subtracted from every dark first: the master dark then holds only the dark signal and can be
    /// scaled to other exposure times.
    Dark {
        bias: Option<PathBuf>,
    },
    /// `bias` is subtracted from every flat before normalizing; it can equally be a master dark-flat.
    Flat {
        bias: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterFrameStep {
    pub kind: MasterFrameKind,
    /// Tells this master apart from the others of its kind when a run builds several: the filter of a flat, the exposure time of a
    /// dark ("CL", "180 s"). It is part of the step's name, its folder in the working directory and the master's file name
    /// (`master-flat-CL.fits`), so two sets never share a cache. `None` when the run builds one master of the kind.
    pub set: Option<String>,
    /// The capture session this master is made for (`CaptureSession::id`), when a run builds masters per session (SIDEREA-97). The
    /// id is part of the step's folder and file name ("master-flat-CL-night-2026-04-20.fits"). `None` for a master of All Sessions
    /// and for a project with one session.
    pub session: Option<String>,
    /// The title of the session for the step's name ("Master Flat CL \u{b7} 20 Apr 2026"). No part of the cache key: renaming the
    /// session does not make the master stale.
    pub session_title: DisplayOnly<Option<String>>,
    /// The session as the run log writes it ("2026-04-20", the label of its file names), the same in every language. `None`: the
    /// title stands in. No part of the cache key.
    pub log_session: DisplayOnly<Option<String>>,
    /// The frames' DATE-OBS is the camera's wall clock (the earliest frame is camera RAW), not UTC. The master then carries
    /// `TIMESYS = 'LOCAL'` beside the DATE-OBS text, so readers know not to apply a zone to it. Part of the cache key.
    pub uses_camera_clock: bool,
    /// The DATE-OBS text the master gets: that of the frame captured first, which the plan picks with the project's zone (a camera RAW
    /// frame's wall clock and a FITS frame's UTC are compared on one scale), so it describes the same frame as `uses_camera_clock`.
    /// The integrated files cannot say which of them was RAW. `None`: the earliest readable DATE-OBS of the integrated files,
    /// compared as UTC, which is right for FITS frames alone. Part of the cache key.
    pub earliest_date_obs: Option<String>,
    pub clipping: SigmaClipping,
    /// Bytes the frame blocks of the integration may occupy.
    pub memory_budget: usize,
    /// The stack variant this master is built for (SIDEREA-159), only where the variant builds a master of its own under an id the
    /// project's run uses for other frames; a master both build from the same frames is one step with one folder.
    pub variant: Option<StepVariant>,
}

impl MasterFrameStep {
    /// The header card that says the DATE-OBS is the camera's wall clock (`TIMESYS = 'LOCAL'`); a master without it has a UTC DATE-OBS,
    /// like every FITS file. `DATE-OBS` itself keeps the text the frames wrote.
    pub const TIME_SYSTEM_CARD: &'static str = "TIMESYS";
    pub const CAMERA_CLOCK_VALUE: &'static str = "LOCAL";

    /// A step with the defaults of Swift's initializer: no set, no session, UTC clock, the default clipping and memory budget.
    pub fn new(kind: MasterFrameKind) -> MasterFrameStep {
        MasterFrameStep {
            kind,
            set: None,
            session: None,
            session_title: DisplayOnly(None),
            log_session: DisplayOnly(None),
            uses_camera_clock: false,
            earliest_date_obs: None,
            clipping: SigmaClipping::default(),
            memory_budget: IntegrationStep::default_memory_budget(),
            variant: None,
        }
    }

    /// Whether a frame read from disk is a master frame built by this step.
    pub fn is_master(metadata: &stack_core::ImageMetadata) -> bool {
        crate::master_library::is_master(metadata)
    }

    /// Whether a master's DATE-OBS is the camera's wall clock (`TIMESYS = 'LOCAL'`, any letter case) and not UTC.
    pub fn master_uses_camera_clock(metadata: &stack_core::ImageMetadata) -> bool {
        crate::master_library::master_uses_camera_clock(metadata)
    }

    /// Whether a dark has the bias removed (`BIASSUB`), so it can be scaled to another exposure time.
    pub fn is_bias_subtracted(metadata: &stack_core::ImageMetadata) -> bool {
        crate::master_library::is_bias_subtracted(metadata)
    }

    fn file_kind(&self) -> &'static str {
        match self.kind {
            MasterFrameKind::Bias => "bias",
            MasterFrameKind::Dark { .. } => "dark",
            MasterFrameKind::Flat { .. } => "flat",
        }
    }

    fn frame_type(&self) -> FrameType {
        match self.kind {
            MasterFrameKind::Bias => FrameType::Bias,
            MasterFrameKind::Dark { .. } => FrameType::Dark,
            MasterFrameKind::Flat { .. } => FrameType::Flat,
        }
    }

    /// The DATE-OBS, as the frame wrote it, of the frame captured first, among the frames whose value `CaptureTime` can read, all
    /// compared as UTC (FITS frames; a mixed set goes through the plan, `StackingSession::earliest_date_obs`). `None` if none can be
    /// read. Of equal moments the first frame wins.
    pub fn earliest_date_obs_of(frames: &[PathBuf]) -> Option<String> {
        let mut earliest: Option<(i64, String)> = None;
        for frame in frames {
            let Some(text) = FitsReader
                .read_info(frame)
                .ok()
                .and_then(|info| info.metadata.date_obs)
            else {
                continue;
            };
            let Some(moment) = CaptureTime::parse(&text) else {
                continue;
            };
            if earliest
                .as_ref()
                .is_none_or(|(earliest_moment, _)| moment < *earliest_moment)
            {
                earliest = Some((moment, text));
            }
        }
        earliest.map(|(_, text)| text)
    }

    /// The mean `CCD-TEMP` of the frames that name one; `None` if none does.
    pub fn mean_sensor_temperature_of(frames: &[PathBuf]) -> Option<f64> {
        let values: Vec<f64> = frames
            .iter()
            .filter_map(|frame| {
                FitsReader
                    .read_info(frame)
                    .ok()?
                    .metadata
                    .sensor_temperature
            })
            .collect();
        (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
    }

    /// Writes the frames with `bias` subtracted and `finish` applied; with neither to do, the originals are used. A frame whose size
    /// differs from the bias is skipped like any other unusable frame.
    fn subtracting_bias(
        &self,
        bias: Option<&Path>,
        frames: &[PathBuf],
        context: &StackingContext,
        finish: impl Fn(ImageBuffer) -> ImageBuffer + Sync,
    ) -> Result<Vec<PathBuf>, StackingError> {
        let master = bias.map(|file| context.read(file)).transpose()?;
        if master.is_none() && matches!(self.kind, MasterFrameKind::Dark { .. }) {
            return Ok(frames.to_vec());
        }
        context.process_frames(frames, self, |_, image| {
            let Some(master) = &master else {
                return Ok(finish(image));
            };
            if image.width() != master.width()
                || image.height() != master.height()
                || image.channel_count() != master.channel_count()
            {
                return Err(StackingError::CalibrationFrameMismatch);
            }
            Ok(finish(image.subtracting(master)?))
        })
    }
}

impl StackingStep for MasterFrameStep {
    type Output = PathBuf;

    fn id(&self) -> String {
        StepLabel::id(
            &format!("master-{}", self.file_kind()),
            self.set.as_deref(),
            self.session.as_deref(),
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        let base = match self.kind {
            MasterFrameKind::Bias => tr("Master Bias"),
            MasterFrameKind::Dark { .. } => tr("Master Dark"),
            MasterFrameKind::Flat { .. } => tr("Master Flat"),
        };
        StepLabel::name(
            &base,
            self.set.as_deref().map(StepLabel::display_set).as_deref(),
            self.session_title.0.as_deref(),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        let base = match self.kind {
            MasterFrameKind::Bias => tr_en("Master Bias"),
            MasterFrameKind::Dark { .. } => tr_en("Master Dark"),
            MasterFrameKind::Flat { .. } => tr_en("Master Flat"),
        };
        StepLabel::name(
            &base,
            self.set.as_deref(),
            self.log_session
                .0
                .as_deref()
                .or(self.session_title.0.as_deref()),
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn cache_inputs(&self) -> Vec<PathBuf> {
        match &self.kind {
            MasterFrameKind::Bias => Vec::new(),
            MasterFrameKind::Dark { bias } | MasterFrameKind::Flat { bias } => {
                bias.iter().cloned().collect()
            }
        }
    }

    fn run(&self, frames: &[PathBuf], context: &StackingContext) -> Result<PathBuf, StackingError> {
        let prepared = match &self.kind {
            MasterFrameKind::Bias => frames.to_vec(),
            MasterFrameKind::Dark { bias } => {
                self.subtracting_bias(bias.as_deref(), frames, context, |image| image)?
            }
            MasterFrameKind::Flat { bias } => {
                self.subtracting_bias(bias.as_deref(), frames, context, |image| {
                    image.normalized_to_median()
                })?
            }
        };

        let integration = IntegrationStep {
            clipping: self.clipping,
            normalizes: false,
            memory_budget: self.memory_budget,
            ..IntegrationStep::default()
        };
        let integrated = integration.run(&prepared, context)?;
        let mut master = integrated.image;
        let integrated_frames: Vec<PathBuf> = integrated
            .rejections
            .iter()
            .map(|rejection| rejection.frame.clone())
            .collect();
        // The integration hands on the first frame's header; the capture date is that of the frame captured first, the same one the
        // master's name takes (`StackingSession::master_capture_date`), whatever order the files sort in. The plan picked it with
        // the same rule as `uses_camera_clock`; without one (a step made by hand) the earliest readable DATE-OBS of the files is
        // taken as UTC.
        if let Some(earliest) = self
            .earliest_date_obs
            .clone()
            .or_else(|| Self::earliest_date_obs_of(&integrated_frames))
        {
            master.metadata.date_obs = Some(earliest);
        }
        // The integration also hands on the first frame's temperature, where a cooling sensor only started; the mean is what the
        // checks compare with the lights (`StackingSession::mean_sensor_temperature`).
        if let Some(mean) = Self::mean_sensor_temperature_of(&integrated_frames) {
            master.metadata.sensor_temperature = Some(mean);
        }
        // The same goes for the exposure time: the frames of a set can differ a little, and the master's time scales a dark, so it
        // is the median of the frames' (as `FrameSet::exposure`), not the first file's.
        let exposures: Vec<Option<f64>> = integrated_frames
            .iter()
            .map(|frame| {
                FitsReader
                    .read_info(frame)
                    .ok()
                    .and_then(|info| info.metadata.exposure_time)
            })
            .collect();
        if let Some(median) = StackingSession::median_exposure(&exposures) {
            master.metadata.exposure_time = Some(median);
        }
        master.metadata.frame_type = Some(self.frame_type());
        master
            .metadata
            .header_cards
            .insert("MASTER".to_string(), "T".to_string());
        // The DATE-OBS of camera RAW frames is the camera's wall clock; a FITS reader would take it for UTC, so say what it is.
        if self.uses_camera_clock {
            master.metadata.header_cards.insert(
                Self::TIME_SYSTEM_CARD.to_string(),
                format!("'{}'", Self::CAMERA_CLOCK_VALUE),
            );
        }
        // The creation date (FITS `DATE`), so the master library can tell when this master was built.
        master
            .metadata
            .header_cards
            .insert("DATE".to_string(), format!("'{}'", fits_date_now()));
        if matches!(self.kind, MasterFrameKind::Dark { bias: Some(_) }) {
            master
                .metadata
                .header_cards
                .insert("BIASSUB".to_string(), "T".to_string());
        }

        // In the step's own folder, which the cache deletes with the step when it fails or is cancelled.
        let id = self.id();
        let directory = context.working_directory.join(&id);
        std::fs::create_dir_all(&directory)
            .map_err(|error| ImageFileError::writing(&directory, &error))?;
        let file = directory.join(format!("{id}.fits"));
        FitsWriter.write(&master, &file)?;
        // The bias-subtracted or normalized copies are only needed for the integration. They take as much disk space as the frames
        // themselves, and the cache reuses the master alone, so they go now. Frames outside the step's folder are the user's own
        // and stay.
        let directory = directory.canonicalize().unwrap_or(directory);
        for prepared_file in &prepared {
            let parent = prepared_file.parent().map(|parent| {
                parent
                    .canonicalize()
                    .unwrap_or_else(|_| parent.to_path_buf())
            });
            if parent.as_deref() == Some(directory.as_path()) {
                let _ = std::fs::remove_file(prepared_file);
            }
        }
        Ok(file)
    }
}

/// A FITS `DATE` value of now: UTC, no zone suffix, whole seconds ("2026-04-20T22:15:03"; Swift: `FITSDate.string(from:)`).
fn fits_date_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs() as i64);
    fits_date(seconds)
}

fn fits_date(unix_seconds: i64) -> String {
    let (year, month, day) = CaptureTime::civil_from_days(unix_seconds.div_euclid(86_400));
    let second_of_day = unix_seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        second_of_day / 3600,
        second_of_day % 3600 / 60,
        second_of_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::fits_date;

    #[test]
    fn writes_a_date_as_utc_without_a_zone() {
        assert_eq!(fits_date(0), "1970-01-01T00:00:00");
        assert_eq!(fits_date(1_776_723_303), "2026-04-20T22:15:03");
    }
}
