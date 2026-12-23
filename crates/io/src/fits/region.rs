//! Swift: `FITSRegionReader` (SIDEREA-138). Reads a downsampled picture or a part of a FITS file band by band, so a
//! phone never holds the full-size image. A 6000 x 4000 RGB Float32 stack is about 290 MB; reading it whole costs a few
//! times that. Here only one band of rows and the (small) result are in memory at a time.

use std::path::Path;

use stack_core::{ImageBuffer, ImageError};

use super::FitsReader;
use crate::error::ImageFileError;

/// Rows read at a time (rounded to a multiple of the factor).
const BAND_ROWS: usize = 128;

/// A part of an image read with [`FitsReader::read_region`].
#[derive(Debug, Clone, PartialEq)]
pub struct FitsRegion {
    /// The pixels, each averaged from a `factor` x `factor` box of the file.
    pub image: ImageBuffer,
    /// The position of the region's top-left pixel in the file's image, in image pixels (a multiple of `factor`).
    pub x: usize,
    pub y: usize,
    pub factor: usize,
}

impl FitsRegion {
    /// The area of the file's image the region covers, in image pixels.
    pub fn covered_width(&self) -> usize {
        self.image.width() * self.factor
    }

    pub fn covered_height(&self) -> usize {
        self.image.height() * self.factor
    }
}

fn positive(value: usize, name: &'static str) -> Result<(), ImageFileError> {
    if value == 0 {
        Err(ImageError::ZeroParameter(name).into())
    } else {
        Ok(())
    }
}

impl FitsReader {
    /// The whole image shrunk by the smallest whole factor that brings its longer side to `max_dimension` or below; the
    /// same pixels as `read(path)?.downsampled(max_dimension)`, without the full-size copy.
    pub fn read_downsampled(
        &self,
        max_dimension: usize,
        path: &Path,
    ) -> Result<ImageBuffer, ImageFileError> {
        positive(max_dimension, "max_dimension")?;
        let info = self.read_info(path)?;
        let longest = info.width.max(info.height);
        let factor = if longest > max_dimension {
            longest.div_ceil(max_dimension)
        } else {
            1
        };
        Ok(self
            .read_region(0, 0, info.width as i64, info.height as i64, factor, path)?
            .image)
    }

    /// The pixels of the rectangle (`x`, `y`, `width`, `height`, in image pixels) shrunk by `factor`. The rectangle is
    /// clipped to the image and widened to whole multiples of `factor` counted from the image's top-left corner, so the
    /// boxes are the same ones a downsampled copy of the whole image has. WCS cards follow only when the region is the
    /// whole image.
    pub fn read_region(
        &self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        factor: usize,
        path: &Path,
    ) -> Result<FitsRegion, ImageFileError> {
        positive(factor, "factor")?;
        let info = self.read_info(path)?;
        let (image_width, image_height) = (info.width as i64, info.height as i64);
        let step = factor as i64;
        let left = x.clamp(0, image_width - 1);
        let top = y.clamp(0, image_height - 1);
        let right = (x.saturating_add(width)).max(left + 1).min(image_width);
        let bottom = (y.saturating_add(height)).max(top + 1).min(image_height);
        let x0 = left / step * step;
        let y0 = top / step * step;
        let x1 = ((right + step - 1) / step * step).min(image_width);
        let y1 = ((bottom + step - 1) / step * step).min(image_height);
        let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
        let out_width = (x1 - x0).div_ceil(factor);
        let out_height = (y1 - y0).div_ceil(factor);

        let mut metadata = info.metadata.clone();
        let is_whole = x0 == 0 && y0 == 0 && x1 == info.width && y1 == info.height;
        if is_whole && info.metadata.wcs.is_some() && factor > 1 {
            match info
                .metadata
                .wcs
                .as_ref()
                .and_then(|wcs| wcs.binned(factor))
            {
                Some(wcs) => metadata.wcs = Some(wcs),
                None => metadata.remove_world_coordinates(),
            }
        } else if !is_whole || info.metadata.wcs.is_none() {
            metadata.remove_world_coordinates();
        }

        let channels = info.channel_count;
        let mut pixels = vec![0.0_f32; out_width * out_height * channels];
        let rows_per_band = factor * (BAND_ROWS / factor).max(1);
        let mut row_start = y0;
        while row_start < y1 {
            let rows = row_start..(row_start + rows_per_band).min(y1);
            let mut band = self.read_rows(rows.clone(), path)?;
            if x0 != 0 || x1 != info.width {
                band = crop_columns(&band, x0, x1 - x0);
            }
            let shrunk = band.downsampled_by(factor)?;
            let target_row = (row_start - y0) / factor;
            for channel in 0..channels {
                for row in 0..shrunk.height() {
                    let source = channel * shrunk.pixels_per_channel() + row * shrunk.width();
                    let target = channel * out_width * out_height + (target_row + row) * out_width;
                    pixels[target..target + out_width]
                        .copy_from_slice(&shrunk.pixels()[source..source + shrunk.width()]);
                }
            }
            row_start = rows.end;
        }
        let image =
            ImageBuffer::new(out_width, out_height, channels, pixels)?.with_metadata(metadata);
        Ok(FitsRegion {
            image,
            x: x0,
            y: y0,
            factor,
        })
    }

    /// Every `stride`-th pixel in both directions, with the values exactly as in the file. Averaging boxes (as
    /// `read_downsampled` does) lowers the noise, so statistics for a stretch have to come from untouched pixels; a
    /// sample of about a million of them is plenty for a median and a MAD.
    pub fn read_sample(&self, stride: usize, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        positive(stride, "stride")?;
        let info = self.read_info(path)?;
        let out_width = info.width.div_ceil(stride);
        let out_height = info.height.div_ceil(stride);
        let channels = info.channel_count;
        let mut pixels = vec![0.0_f32; out_width * out_height * channels];
        let rows_per_band = stride * (BAND_ROWS / stride).max(1);
        let mut row_start = 0;
        while row_start < info.height {
            let rows = row_start..(row_start + rows_per_band).min(info.height);
            let band = self.read_rows(rows.clone(), path)?;
            for channel in 0..channels {
                for row in (0..band.height()).step_by(stride) {
                    let source = channel * band.pixels_per_channel() + row * band.width();
                    let target =
                        channel * out_width * out_height + (row_start + row) / stride * out_width;
                    for column in 0..out_width {
                        pixels[target + column] = band.pixels()[source + column * stride];
                    }
                }
            }
            row_start = rows.end;
        }
        Ok(ImageBuffer::new(out_width, out_height, channels, pixels)?)
    }
}

/// The columns `x..x + width` of every row of a band; the band's metadata rides along (it only matters that a Bayer
/// pattern is present, which makes the downsampling pick whole cells instead of averaging).
fn crop_columns(band: &ImageBuffer, x: usize, width: usize) -> ImageBuffer {
    let mut pixels = Vec::with_capacity(width * band.height() * band.channel_count());
    for channel in 0..band.channel_count() {
        let plane = &band.pixels()[band.channel_range(channel)];
        for row in 0..band.height() {
            let start = row * band.width() + x;
            pixels.extend_from_slice(&plane[start..start + width]);
        }
    }
    ImageBuffer::new(width, band.height(), band.channel_count(), pixels)
        .expect("a crop of an image is an image")
        .with_metadata(band.metadata.clone())
}
