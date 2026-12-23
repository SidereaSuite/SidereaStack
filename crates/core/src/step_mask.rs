//! Swift: `StepMask` (and `ImageBuffer.blended(withProcessed:mask:)`, `ProcessingModule.apply(to:parameters:mask:scale:)`).

use serde::{Deserialize, Serialize};

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::module::{ModuleError, ProcessingModule};
use crate::painted_mask::PaintedMask;
use crate::parameters::ParameterValues;
use crate::star_detection::{Star, StarDetector};
use crate::star_mask::StarMask;

/// What a [`StepMask`] is made from. The names are the raw values of the Swift enum, which edit projects store, so a later
/// kind is a new string and saved projects keep their meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepMaskKind {
    /// No mask: the step changes the whole image.
    None,
    /// Stars: 1 on a detected star, 0 away from it, a ramp in between ([`StarMask`]).
    Stars,
    /// Everything but the stars: `1 - stars`.
    OutsideStars,
    /// What was painted by hand: the step works where the painted mask is high ([`PaintedMask`]).
    Painted,
    /// Everything but what was painted: `1 - painted`.
    OutsidePainted,
}

/// The mask a workflow step is applied through: the step changes the image only where the mask is not 0, and by the mask's
/// weight. `result = original + mask * (processed - original)`, per channel ([`ImageBuffer::blended`]).
///
/// The mask belongs to the step, not to a module: it is computed from the image **before** the step, so it is part of what
/// a history entry and an edit project record, and [`ProcessingModule::apply_with_mask`] wraps any module's `apply`
/// without the module knowing. The kinds are the star mask, the painted mask and the complement of each.
///
/// JSON, as the Swift edit project writes it: `{"kind": "stars", "growth": 2, "softness": 0.5}`; growth and softness are
/// left out for a kind without star settings. The painted layer is not part of it: a project stores it as a file of its
/// own (`PaintedMaskCodec`), so a deserialized painted kind has none until [`StepMask::attaching`] gives it one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "StepMaskRecord", into = "StepMaskRecord")]
pub struct StepMask {
    kind: StepMaskKind,
    /// Extra pixels on the radius of every star disc (star kinds only), in the pixels of the image the step runs on.
    growth: f64,
    /// Softness of the mask edge (star kinds only): 0 is a hard edge, 1 a wide ramp.
    softness: f64,
    /// The painted mask a painted kind is made from, as it was when the step was applied; `None` while none is attached.
    /// A painted kind without a layer means nothing was painted: the mask is 0 everywhere (1 for the complement).
    painted: Option<PaintedMask>,
}

#[derive(Serialize, Deserialize)]
struct StepMaskRecord {
    kind: StepMaskKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    growth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    softness: Option<f64>,
}

impl From<StepMaskRecord> for StepMask {
    fn from(record: StepMaskRecord) -> StepMask {
        StepMask::new(
            record.kind,
            record.growth.unwrap_or(StepMask::DEFAULT_GROWTH),
            record.softness.unwrap_or(StarMask::DEFAULT_SOFTNESS),
            None,
        )
    }
}

impl From<StepMask> for StepMaskRecord {
    fn from(mask: StepMask) -> StepMaskRecord {
        let star_settings = mask.uses_star_settings();
        StepMaskRecord {
            kind: mask.kind,
            growth: star_settings.then_some(mask.growth),
            softness: star_settings.then_some(mask.softness),
        }
    }
}

impl Default for StepMask {
    fn default() -> StepMask {
        StepMask::none()
    }
}

fn clamped(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(range.0, range.1)
    } else {
        fallback
    }
}

impl StepMask {
    /// Range of `growth` in image pixels.
    pub const GROWTH_RANGE: (f64, f64) = (0.0, 20.0);
    /// Range of `softness`, see [`StarMask`].
    pub const SOFTNESS_RANGE: (f64, f64) = (0.0, 1.0);
    pub const DEFAULT_GROWTH: f64 = 2.0;

    /// No mask.
    pub fn none() -> StepMask {
        StepMask::new(
            StepMaskKind::None,
            Self::DEFAULT_GROWTH,
            StarMask::DEFAULT_SOFTNESS,
            None,
        )
    }

    /// Values outside the ranges (and NaN) are brought back into them, so a saved project cannot hand the mask math
    /// nonsense. `painted` is kept for the painted kinds only.
    pub fn new(
        kind: StepMaskKind,
        growth: f64,
        softness: f64,
        painted: Option<PaintedMask>,
    ) -> StepMask {
        let is_painted = matches!(kind, StepMaskKind::Painted | StepMaskKind::OutsidePainted);
        StepMask {
            kind,
            growth: clamped(growth, Self::GROWTH_RANGE, Self::DEFAULT_GROWTH),
            softness: clamped(softness, Self::SOFTNESS_RANGE, StarMask::DEFAULT_SOFTNESS),
            painted: if is_painted { painted } else { None },
        }
    }

    /// A mask of `kind` with the default growth and softness.
    pub fn of_kind(kind: StepMaskKind) -> StepMask {
        StepMask::new(kind, Self::DEFAULT_GROWTH, StarMask::DEFAULT_SOFTNESS, None)
    }

    pub fn kind(&self) -> StepMaskKind {
        self.kind
    }

    pub fn growth(&self) -> f64 {
        self.growth
    }

    pub fn softness(&self) -> f64 {
        self.softness
    }

    pub fn painted(&self) -> Option<&PaintedMask> {
        self.painted.as_ref()
    }

    pub fn is_active(&self) -> bool {
        self.kind != StepMaskKind::None
    }

    /// True when the settings of the star mask (growth, softness) mean something for this kind.
    pub fn uses_star_settings(&self) -> bool {
        matches!(self.kind, StepMaskKind::Stars | StepMaskKind::OutsideStars)
    }

    /// True for the painted kinds, which need the layer of the image.
    pub fn is_painted(&self) -> bool {
        matches!(
            self.kind,
            StepMaskKind::Painted | StepMaskKind::OutsidePainted
        )
    }

    pub fn setting_growth(&self, growth: f64) -> StepMask {
        StepMask::new(self.kind, growth, self.softness, self.painted.clone())
    }

    pub fn setting_softness(&self, softness: f64) -> StepMask {
        StepMask::new(self.kind, self.growth, softness, self.painted.clone())
    }

    /// The same choice with `layer` attached; a kind that is not painted ignores it.
    pub fn attaching(&self, layer: Option<PaintedMask>) -> StepMask {
        StepMask::new(self.kind, self.growth, self.softness, layer)
    }

    /// The same mask for a copy of the image shrunk by `factor` (width ratio): the growth is a length in pixels. A painted
    /// layer is fitted to the size of the image when the plane is made, so it needs no scaling here.
    pub fn scaling_pixels(&self, factor: f64) -> StepMask {
        if !factor.is_finite() || factor <= 0.0 {
            return self.clone();
        }
        StepMask::new(
            self.kind,
            self.growth * factor,
            self.softness,
            self.painted.clone(),
        )
    }

    /// The stars a star mask is made from, found in `image` as it is. The same detection [`StepMask::plane_for`] runs; a
    /// front end that redraws the mask while a slider moves finds the stars once and calls [`StepMask::plane`] for every
    /// change.
    pub fn detect_stars(image: &ImageBuffer) -> Vec<Star> {
        StarDetector {
            max_stars: 1000,
            ..StarDetector::default()
        }
        .detect(image)
    }

    /// The mask plane (`width x height`, row by row, 0...1) for `image`, `None` without a mask. Computed from `image` as it
    /// is.
    pub fn plane_for(&self, image: &ImageBuffer) -> Option<Vec<f32>> {
        let stars = if self.uses_star_settings() {
            Self::detect_stars(image)
        } else {
            Vec::new()
        };
        self.plane(image.width(), image.height(), &stars)
    }

    /// The mask plane for an image of `width x height` whose `stars` ([`StepMask::detect_stars`]) are known; `None` without
    /// a mask. The stars are ignored by a kind that does not use them.
    pub fn plane(&self, width: usize, height: usize, stars: &[Star]) -> Option<Vec<f32>> {
        let mut plane = match self.kind {
            StepMaskKind::None => return None,
            StepMaskKind::Stars | StepMaskKind::OutsideStars => {
                if width == 0 || height == 0 {
                    return Some(Vec::new());
                }
                StarMask::build(stars, width, height, self.growth, self.softness)
            }
            // A layer of another size than the image (a step that changed the size without carrying it) is resampled,
            // never trapped on.
            StepMaskKind::Painted | StepMaskKind::OutsidePainted => self
                .painted
                .as_ref()
                .and_then(|layer| layer.resampled(width, height).ok())
                .map(|layer| layer.values().to_vec())
                .unwrap_or_else(|| vec![0.0; width * height]),
        };
        if matches!(
            self.kind,
            StepMaskKind::OutsideStars | StepMaskKind::OutsidePainted
        ) {
            for value in &mut plane {
                *value = 1.0 - *value;
            }
        }
        Some(plane)
    }
}

impl ImageBuffer {
    /// `self + mask * (processed - self)` per channel, with the same `mask` plane (`width x height`) for every channel.
    /// Where the mask is 0 the pixel is `self`'s, bit for bit; where it is 1 (or more) it is `processed`'s. A sample that
    /// is NaN in either image stays as it is in `self`, so pixels without data stay without data. Metadata is
    /// `processed`'s. An error when `processed` does not have `self`'s size and channel count or the mask does not cover
    /// the image once.
    pub fn blended(
        &self,
        processed: &ImageBuffer,
        mask: &[f32],
    ) -> Result<ImageBuffer, ImageError> {
        if self.width() != processed.width()
            || self.height() != processed.height()
            || self.channel_count() != processed.channel_count()
        {
            return Err(ImageError::LayoutMismatch);
        }
        if mask.len() != self.pixels_per_channel() {
            return Err(ImageError::SizeMismatch {
                expected: self.pixels_per_channel(),
                actual: mask.len(),
            });
        }
        let mut result = processed.clone();
        let plane = self.pixels_per_channel();
        for channel in 0..self.channel_count() {
            let start = channel * plane;
            #[allow(clippy::needless_range_loop)]
            for index in 0..plane {
                let weight = mask[index];
                let before = self.pixels()[start + index];
                let after = processed.pixels()[start + index];
                // `!(weight > 0)` is also true for NaN: no effect there.
                if before.is_nan() || after.is_nan() || weight.is_nan() || weight <= 0.0 {
                    result.pixels_mut()[start + index] = before;
                } else if weight < 1.0 {
                    result.pixels_mut()[start + index] = before + weight * (after - before);
                }
                // weight >= 1: the processed pixel, already in `result`.
            }
        }
        Ok(result)
    }
}

/// A module's result together with the mask that really shaped it.
#[derive(Debug, Clone)]
pub struct MaskedResult {
    pub image: ImageBuffer,
    /// `mask` when it was blended in, [`StepMask::none`] when the plain result came back (no mask, a module that takes
    /// none, a result of another size or channel count). A history entry or an edit project records this one, so it never
    /// claims a mask that did not run.
    pub applied_mask: StepMask,
    /// The module's `apply_noting` note, with or without a mask.
    pub note: Option<String>,
}

/// Runs `module` through `mask`: the mask is computed from `image` (before the step), `apply` runs as usual, and the result
/// is blended into the original by the mask. `scale` is the width ratio when `image` is a shrunk preview copy: pixel
/// lengths of the mask follow it, like a module's own `pixels` parameters. Without a mask, for a module that does not take
/// one (`supports_mask`) and for a result that does not have the image's size and channel count the plain result is
/// returned.
pub(crate) fn apply_reporting_mask(
    module: &(impl ProcessingModule + ?Sized),
    image: &ImageBuffer,
    parameters: &ParameterValues,
    mask: &StepMask,
    scale: f64,
) -> Result<MaskedResult, ModuleError> {
    if !mask.is_active() || !module.supports_mask() {
        let (processed, note) = module.apply_noting(image, parameters)?;
        return Ok(MaskedResult {
            image: processed,
            applied_mask: StepMask::none(),
            note,
        });
    }
    let plane = mask.scaling_pixels(scale).plane_for(image);
    let (processed, note) = module.apply_noting(image, parameters)?;
    let blended = plane.and_then(|plane| {
        if processed.width() == image.width()
            && processed.height() == image.height()
            && processed.channel_count() == image.channel_count()
        {
            image.blended(&processed, &plane).ok()
        } else {
            None
        }
    });
    Ok(match blended {
        Some(image) => MaskedResult {
            image,
            applied_mask: mask.clone(),
            note,
        },
        None => MaskedResult {
            image: processed,
            applied_mask: StepMask::none(),
            note,
        },
    })
}
