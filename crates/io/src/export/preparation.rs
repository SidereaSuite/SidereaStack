//! Swift: `ExportPreparation.swift` (in SidereaCore) and `ExportPixels.prepared`: the image as an export will hold it, before
//! the format's own quantization. Lives here until core has a home for it.

use stack_core::{DisplayStretch, ImageBuffer, ImageError, Interpolation, SimilarityTransform};

use super::settings::{ExportSettings, ExportSize, ExportStretch};

/// The size an image of `width` x `height` gets when its longer side is brought to `long_edge`: the aspect ratio is kept,
/// a side is never below 1 and an image that is not longer than `long_edge` keeps its size (no upscaling). A `long_edge`
/// of 0 leaves the size alone.
pub fn fitted_size(width: usize, height: usize, long_edge: usize) -> (usize, usize) {
    let longest = width.max(height);
    if long_edge == 0 || longest <= long_edge {
        return (width, height);
    }
    let scale = long_edge as f64 / longest as f64;
    let scaled = |side: usize| ((side as f64 * scale).round() as usize).max(1);
    if width >= height {
        (long_edge, scaled(height))
    } else {
        (scaled(width), long_edge)
    }
}

/// The image as the screen shows it: the display stretch baked into the values, clamped to 0...1, NaN as 0. With no
/// stretch this is the clamped linear data. Same channel layout, size and metadata.
pub fn displayed(
    image: &ImageBuffer,
    stretch: Option<&DisplayStretch>,
) -> Result<ImageBuffer, ImageError> {
    let components = image.display_components(stretch)?;
    let mut result = image.clone();
    let plane = image.pixels_per_channel();
    let per_pixel = components.components_per_pixel;
    let pixels = result.pixels_mut();
    for channel in 0..image.channel_count() {
        for index in 0..plane {
            pixels[channel * plane + index] = components.components[index * per_pixel + channel];
        }
    }
    Ok(result)
}

/// A copy whose longer side is `long_edge` pixels: first averaged down by the largest whole factor that stays at or above
/// the target (no aliasing), then resampled bilinearly to the exact size. An image that is not longer than `long_edge` is
/// returned unchanged, and so is a Bayer mosaic, which would mix its colors.
pub fn resized(image: &ImageBuffer, long_edge: usize) -> Result<ImageBuffer, ImageError> {
    let (target_width, target_height) = fitted_size(image.width(), image.height(), long_edge);
    if (target_width, target_height) == (image.width(), image.height())
        || (image.metadata.bayer_pattern.is_some() && image.channel_count() == 1)
    {
        return Ok(image.clone());
    }
    let averaged = image.downsampled_by((image.width().max(image.height()) / long_edge).max(1))?;
    if (averaged.width(), averaged.height()) == (target_width, target_height) {
        return Ok(averaged);
    }
    // Pixel centers stay aligned: output pixel x covers source position (x + 0.5) * scale - 0.5.
    let scale = averaged.width().max(averaged.height()) as f64 / long_edge as f64;
    let transform = SimilarityTransform {
        scale,
        rotation: 0.0,
        tx: 0.5 * scale - 0.5,
        ty: 0.5 * scale - 0.5,
    };
    averaged.resampled(
        transform,
        Interpolation::Bilinear,
        Some((target_width, target_height)),
        true,
    )
}

/// The image as the file will hold it before the format's own quantization: resized to the chosen size first (cheaper than
/// stretching a large image), then, for `AsDisplayed`, with the display stretch baked in. `display_stretch` is what the
/// canvas uses for this image, `None` when its auto stretch is off.
pub fn prepared(
    image: &ImageBuffer,
    settings: &ExportSettings,
    display_stretch: Option<&DisplayStretch>,
) -> Result<ImageBuffer, ImageError> {
    let mut result = image.clone();
    if let ExportSize::LongEdge(long_edge) = settings.size
        && long_edge > 0
    {
        result = resized(&result, long_edge)?;
    }
    if settings.stretch == ExportStretch::AsDisplayed {
        result = displayed(&result, display_stretch)?;
    }
    Ok(result)
}
