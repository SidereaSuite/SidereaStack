//! Swift: `RegionPreview.swift` (`PreviewRegion`, `RegionPreviewWork`). The zoom preview and the channel tiles of that file
//! follow with their own tickets.

use std::fmt;

use serde::Serialize;
use stack_core::{ImageBuffer, ImageError, ModuleError, ParameterValues, ProcessingModule};

use crate::cancel::CancelToken;

/// A rectangle of the open image, in whole pixels, that a live preview is run on at full resolution (SIDEREA-195). A module
/// whose result depends on the size of the pixels (Deconvolution: the PSF is measured in pixels) cannot be previewed on a
/// shrunk copy of the image; the front end reports what part of the image the user looks at, and the session processes just
/// that part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PreviewRegion {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl PreviewRegion {
    /// The most pixels a region holds (3 MP, a good deal more than a screen shows at 100 %): a larger visible area is cut
    /// down to its center.
    pub const MAXIMUM_PIXELS: usize = 3_000_000;
    /// Pixels of context on every side that are processed with a region and cut off again, so the border of the crop does
    /// not show.
    pub const CONTEXT_MARGIN: usize = 64;

    /// `None` unless the rectangle is non-empty.
    pub fn new(x: usize, y: usize, width: usize, height: usize) -> Option<PreviewRegion> {
        (width > 0 && height > 0).then_some(PreviewRegion {
            x,
            y,
            width,
            height,
        })
    }

    pub fn x(&self) -> usize {
        self.x
    }

    pub fn y(&self) -> usize {
        self.y
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// The region to preview for a visible area given in image pixels (it may reach beyond the image, as a zoomed-out view
    /// does): the part inside the image, cut down around its center to at most [`PreviewRegion::MAXIMUM_PIXELS`]. `None`
    /// when nothing of the image is visible or a number is not finite.
    pub fn visible_area(
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        image_width: usize,
        image_height: usize,
    ) -> Option<PreviewRegion> {
        if ![x, y, width, height].iter().all(|value| value.is_finite())
            || image_width == 0
            || image_height == 0
        {
            return None;
        }
        let mut min_x = x.max(0.0);
        let mut min_y = y.max(0.0);
        let mut max_x = (x + width).min(image_width as f64);
        let mut max_y = (y + height).min(image_height as f64);
        if max_x <= min_x || max_y <= min_y {
            return None;
        }
        let area = (max_x - min_x) * (max_y - min_y);
        if area > Self::MAXIMUM_PIXELS as f64 {
            let factor = (Self::MAXIMUM_PIXELS as f64 / area).sqrt();
            let center_x = (min_x + max_x) / 2.0;
            let center_y = (min_y + max_y) / 2.0;
            let half_width = (max_x - min_x) * factor / 2.0;
            let half_height = (max_y - min_y) * factor / 2.0;
            min_x = center_x - half_width;
            max_x = center_x + half_width;
            min_y = center_y - half_height;
            max_y = center_y + half_height;
        }
        let left = min_x.floor().max(0.0) as usize;
        let top = min_y.floor().max(0.0) as usize;
        let right = (max_x.ceil() as usize).min(image_width);
        let bottom = (max_y.ceil() as usize).min(image_height);
        if right <= left || bottom <= top {
            return None;
        }
        PreviewRegion::new(left, top, right - left, bottom - top)
    }

    /// The region grown by `margin` pixels on every side, kept inside an image of `image_width` x `image_height`.
    fn expanded(&self, margin: usize, image_width: usize, image_height: usize) -> PreviewRegion {
        let left = self.x.saturating_sub(margin);
        let top = self.y.saturating_sub(margin);
        let right = (self.x + self.width + margin).min(image_width);
        let bottom = (self.y + self.height + margin).min(image_height);
        PreviewRegion::new(
            left,
            top,
            right.saturating_sub(left),
            bottom.saturating_sub(top),
        )
        .unwrap_or(*self)
    }

    fn fits_in(&self, image: &ImageBuffer) -> bool {
        self.x + self.width <= image.width() && self.y + self.height <= image.height()
    }
}

/// Why a region could not be previewed.
#[derive(Debug, Clone, PartialEq)]
pub enum RegionPreviewError {
    /// The module refused its values (also while settling them on the whole image).
    Module(ModuleError),
    /// The module changed the size or the channels of the crop, so it does not fit back into the picture.
    NotRenderable,
    /// The region does not lie inside the image.
    OutsideImage,
    Image(ImageError),
    /// The job was cancelled before it finished.
    Cancelled,
}

impl fmt::Display for RegionPreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegionPreviewError::Module(error) => write!(f, "{error}"),
            RegionPreviewError::NotRenderable => f.write_str(
                "The module changed the size of the image, so its preview cannot be shown.",
            ),
            RegionPreviewError::OutsideImage => {
                f.write_str("The preview region lies outside the image.")
            }
            RegionPreviewError::Image(error) => write!(f, "{error}"),
            RegionPreviewError::Cancelled => f.write_str("The preview was cancelled."),
        }
    }
}

impl std::error::Error for RegionPreviewError {}

impl From<ModuleError> for RegionPreviewError {
    fn from(error: ModuleError) -> RegionPreviewError {
        RegionPreviewError::Module(error)
    }
}

impl From<ImageError> for RegionPreviewError {
    fn from(error: ImageError) -> RegionPreviewError {
        RegionPreviewError::Image(error)
    }
}

/// `module` run on `region` of `image` at full resolution: the module's parameters are settled on the whole image first
/// (`parameters_for_region_preview`), then it runs on the region plus [`PreviewRegion::CONTEXT_MARGIN`] of context, and the
/// context is cut off again. Checks `cancel` between the stages (the module itself cannot be interrupted).
pub fn preview_region(
    module: &dyn ProcessingModule,
    parameters: &ParameterValues,
    image: &ImageBuffer,
    region: PreviewRegion,
    cancel: &CancelToken,
) -> Result<ImageBuffer, RegionPreviewError> {
    if !region.fits_in(image) {
        return Err(RegionPreviewError::OutsideImage);
    }
    let settled = module.parameters_for_region_preview(image, parameters)?;
    check(cancel)?;
    let context = region.expanded(PreviewRegion::CONTEXT_MARGIN, image.width(), image.height());
    let crop = cropped(image, context.x, context.y, context.width, context.height)?;
    let processed = module.apply(&crop, &settled)?;
    check(cancel)?;
    if processed.width() != crop.width()
        || processed.height() != crop.height()
        || processed.channel_count() != crop.channel_count()
    {
        return Err(RegionPreviewError::NotRenderable);
    }
    Ok(cropped(
        &processed,
        region.x - context.x,
        region.y - context.y,
        region.width,
        region.height,
    )?)
}

fn check(cancel: &CancelToken) -> Result<(), RegionPreviewError> {
    if cancel.is_cancelled() {
        Err(RegionPreviewError::Cancelled)
    } else {
        Ok(())
    }
}

/// The rectangle `x`, `y`, `width` x `height` of `image` (Swift: `ImageBuffer.cropped`). The Bayer pattern follows the shift of the
/// corner and the world coordinates move with the crop, or go when they cannot follow.
fn cropped(
    image: &ImageBuffer,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> Result<ImageBuffer, ImageError> {
    let mut pixels = Vec::with_capacity(width * height * image.channel_count());
    for channel in 0..image.channel_count() {
        let plane = &image.pixels()[image.channel_range(channel)];
        for row in 0..height {
            let start = (y + row) * image.width() + x;
            pixels.extend_from_slice(&plane[start..start + width]);
        }
    }
    let mut result = ImageBuffer::new(width, height, image.channel_count(), pixels)?;
    result.metadata = image.metadata.clone();
    if let Some(pattern) = image.metadata.bayer_pattern {
        result.metadata.bayer_pattern = Some(pattern.shifted(x as i64, y as i64));
    }
    match &image.metadata.wcs {
        Some(wcs) => result.metadata.wcs = Some(wcs.cropped(x, y)),
        None => result.metadata.remove_world_coordinates(),
    }
    Ok(result)
}
