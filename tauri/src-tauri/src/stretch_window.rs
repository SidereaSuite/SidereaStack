//! What the Stretch panel reads from the open image (SIDEREA-272; Swift: `StretchWindow` and `StretchMeasurements`): the extremes of
//! every channel for Autozero, how many values the levels clip, the histograms (the image, its fine version for zooming into the
//! shadows, the live preview's result) and the transfer curve of the open module. The slider math itself is front-end code
//! (`tauri/src/logic/stretchControls.ts`); the pixels are only touched here.

use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use serde::{Deserialize, Serialize};
use stack_core::{Histogram, ImageBuffer, ModuleRegistry, ParameterValues};

use crate::workspace::{HistogramDto, Workspace};

/// Smallest and largest value of one channel.
#[derive(Debug, Serialize, PartialEq)]
pub struct ExtremesDto {
    pub minimum: f32,
    pub maximum: f32,
}

/// The levels below and above which a channel's values count as clipped; no `high` means there is no highlights point.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct ClipLevelDto {
    pub low: f32,
    pub high: Option<f32>,
}

/// How many values of one channel lie outside its levels.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ClippingDto {
    pub below: u64,
    pub above: u64,
    pub total: u64,
}

/// Which histogram a plot of the Stretch panel shows.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum StretchSource {
    /// The analysis of the current image (1024 bins).
    Input,
    /// The current image in 65 536 bins: zoomed in, 1024 bins cannot place a shadows point.
    Fine,
    /// The result of the live preview, `None` while there is none.
    Output,
}

/// The columns of a plot: the part `start`...`end` (a fraction of 0...1) of the value range, for the channels asked for.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StretchHistogramRequest {
    pub source: StretchSource,
    pub columns: usize,
    pub log: bool,
    pub start: f64,
    pub end: f64,
    pub channels: Vec<usize>,
}

/// The size of the image the steps have made so far, in pixels.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ImageSizeDto {
    pub width: usize,
    pub height: usize,
}

/// The fine histogram of one image, kept while it is the open one so zooming and panning do not count 24 million values again.
struct FineHistogram {
    image: Weak<ImageBuffer>,
    histogram: Arc<Histogram>,
}

static FINE: Mutex<Option<FineHistogram>> = Mutex::new(None);

/// The modules, for their transfer curves; the same list the windows' sessions run with.
fn registry() -> &'static ModuleRegistry {
    static REGISTRY: OnceLock<ModuleRegistry> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        stack_modules::builtin_registry().expect("the built-in modules have unique ids")
    })
}

impl Workspace {
    /// The size of the current image. The size the window was opened with (`DocumentDto`) is that of the file: a step that changes the
    /// geometry (Crop, Resample, Rotate) makes it another one, and the crop rectangle is drawn on the image as it is now.
    pub fn current_image_size(&self) -> Option<ImageSizeDto> {
        let image = self.session().current_image()?;
        Some(ImageSizeDto {
            width: image.width(),
            height: image.height(),
        })
    }

    /// Minimum and maximum of every channel of the current image, for Autozero; `None` without an image.
    pub fn stretch_extremes(&self) -> Option<Vec<ExtremesDto>> {
        let image = self.session().current_image()?;
        Some(
            image
                .channel_extremes()
                .into_iter()
                .map(|extremes| ExtremesDto {
                    minimum: extremes.minimum,
                    maximum: extremes.maximum,
                })
                .collect(),
        )
    }

    /// How many values of every channel of the current image the levels clip (one pair per channel); empty without an image or
    /// with the wrong number of pairs.
    pub fn stretch_clipping(&self, levels: &[ClipLevelDto]) -> Vec<ClippingDto> {
        let Some(image) = self.session().current_image() else {
            return Vec::new();
        };
        let levels: Vec<(f32, Option<f32>)> =
            levels.iter().map(|level| (level.low, level.high)).collect();
        image
            .clipping_counts(&levels)
            .into_iter()
            .map(|count| ClippingDto {
                below: count.below,
                above: count.above,
                total: count.total,
            })
            .collect()
    }

    /// The columns of one plot of the Stretch panel; `None` while its histogram does not exist (no image, no live preview).
    pub fn stretch_histogram(&self, request: &StretchHistogramRequest) -> Option<HistogramDto> {
        if request.columns == 0
            || !(request.start.is_finite() && request.end.is_finite())
            || request.end <= request.start
        {
            return None;
        }
        let histogram = match request.source {
            StretchSource::Input => Arc::new(self.session().current_analysis()?.histogram.clone()),
            StretchSource::Fine => self.fine_histogram()?,
            StretchSource::Output => Arc::new(self.session().preview_after_image()?.histogram()),
        };
        Some(HistogramDto {
            channels: histogram.columns_in_range(
                request.columns,
                request.log,
                request.start..=request.end,
                &request.channels,
            ),
        })
    }

    fn fine_histogram(&self) -> Option<Arc<Histogram>> {
        let image = self.session().current_image()?;
        let mut cache = FINE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(fine) = cache
            .as_ref()
            .filter(|fine| fine.image.ptr_eq(&Arc::downgrade(&image)))
        {
            return Some(fine.histogram.clone());
        }
        let histogram = Arc::new(image.histogram_with_bins(Histogram::FINE_BIN_COUNT).ok()?);
        *cache = Some(FineHistogram {
            image: Arc::downgrade(&image),
            histogram: histogram.clone(),
        });
        Some(histogram)
    }

    /// The module's transfer curve over `start`...`end` of the value range in `points` samples (the output for each input level, as
    /// the module would apply it to `channel` of the current image); `None` for a module that has no curve or refuses the values.
    pub fn stretch_curve(
        &self,
        module_id: &str,
        parameters: &ParameterValues,
        channel: usize,
        points: usize,
        start: f64,
        end: f64,
    ) -> Option<Vec<f32>> {
        if points < 2 || !(start.is_finite() && end.is_finite()) {
            return None;
        }
        let curve = registry().module(module_id)?.transfer_curve()?;
        let channel_count = self.session().current_image()?.channel_count().max(1);
        (0..points)
            .map(|index| {
                let level = start + (end - start) * index as f64 / (points - 1) as f64;
                curve
                    .transfer(level as f32, channel, channel_count, parameters)
                    .ok()
            })
            .collect()
    }
}
