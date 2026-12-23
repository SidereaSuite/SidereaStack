//! Swift: `ImageMetadata`, `BayerPattern`, `FrameType`, `RightAngleTransform`, `PixelBinning`, `ImageMetadataField`.

use std::collections::BTreeMap;

use crate::sky::SkyCoordinate;
use crate::wcs::Wcs;

/// What Swift's `CharacterSet.whitespaces` trims: spaces and tabs, not line breaks.
fn is_inline_whitespace(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace()
            && !matches!(
                c,
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            ))
}

/// The color filter layout of a one-shot-color sensor, named by the 2x2 cell at the image's top-left pixel (first
/// row, then second row): RGGB means red at (0, 0), green at (1, 0) and (0, 1), blue at (1, 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BayerPattern {
    Rggb,
    Bggr,
    Grbg,
    Gbrg,
}

impl BayerPattern {
    pub const ALL: [BayerPattern; 4] = [
        BayerPattern::Rggb,
        BayerPattern::Bggr,
        BayerPattern::Grbg,
        BayerPattern::Gbrg,
    ];

    /// The lowercase name, e.g. "rggb" (Swift: `rawValue`).
    pub fn as_str(self) -> &'static str {
        match self {
            BayerPattern::Rggb => "rggb",
            BayerPattern::Bggr => "bggr",
            BayerPattern::Grbg => "grbg",
            BayerPattern::Gbrg => "gbrg",
        }
    }

    /// Accepts the spellings capture programs write, e.g. "RGGB" or "rggb".
    pub fn from_fits_value(value: &str) -> Option<BayerPattern> {
        let value = value.trim_matches(is_inline_whitespace).to_lowercase();
        BayerPattern::ALL
            .into_iter()
            .find(|pattern| pattern.as_str() == value)
    }

    fn cell(self) -> [u8; 4] {
        let mut cell = [0; 4];
        cell.copy_from_slice(self.as_str().as_bytes());
        cell
    }

    /// The pattern of a cell. Every cell built from a pattern by swapping columns and rows is one of the four.
    fn from_cell(cell: [u8; 4]) -> BayerPattern {
        match &cell {
            b"bggr" => BayerPattern::Bggr,
            b"grbg" => BayerPattern::Grbg,
            b"gbrg" => BayerPattern::Gbrg,
            _ => BayerPattern::Rggb,
        }
    }

    /// The pattern seen from a top-left corner moved by `x` columns and `y` rows. An odd shift swaps the columns or
    /// rows of the cell, which is what flipping an image with an even row count does.
    pub fn shifted(self, x: i64, y: i64) -> BayerPattern {
        let mut cell = self.cell();
        if x % 2 != 0 {
            cell = [cell[1], cell[0], cell[3], cell[2]];
        }
        if y % 2 != 0 {
            cell = [cell[2], cell[3], cell[0], cell[1]];
        }
        BayerPattern::from_cell(cell)
    }

    /// The pattern of an image of `source_width` x `source_height` pixels after `transform`, relative to the new
    /// top-left pixel. Only the parity of a source pixel's position matters, so this reads the colors of the four
    /// source pixels that land at (0, 0), (1, 0), (0, 1) and (1, 1): which ones they are depends on the image size.
    pub fn transformed(
        self,
        transform: RightAngleTransform,
        source_width: usize,
        source_height: usize,
    ) -> BayerPattern {
        let cell = self.cell();
        let mut result = [0; 4];
        for y in 0..2_i64 {
            for x in 0..2_i64 {
                let source = transform.source_pixel(x, y, source_width, source_height);
                // Positions can be negative for images only one pixel wide or high; take the parity, not the remainder.
                let index = ((source.1 & 1) * 2 + (source.0 & 1)) as usize;
                result[(y * 2 + x) as usize] = cell[index];
            }
        }
        BayerPattern::from_cell(result)
    }
}

/// A lossless reordering of pixels: rotations by multiples of 90 degrees and mirror flips. Each target pixel copies
/// exactly one source pixel, so nothing is interpolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RightAngleTransform {
    RotateClockwise,
    Rotate180,
    RotateCounterclockwise,
    FlipHorizontal,
    FlipVertical,
}

impl RightAngleTransform {
    pub const ALL: [RightAngleTransform; 5] = [
        RightAngleTransform::RotateClockwise,
        RightAngleTransform::Rotate180,
        RightAngleTransform::RotateCounterclockwise,
        RightAngleTransform::FlipHorizontal,
        RightAngleTransform::FlipVertical,
    ];

    /// Whether width and height trade places.
    pub fn swaps_axes(self) -> bool {
        matches!(
            self,
            RightAngleTransform::RotateClockwise | RightAngleTransform::RotateCounterclockwise
        )
    }

    /// The source pixel that lands at (`x`, `y`) in the result, for a source of `width` x `height` pixels.
    pub fn source_pixel(self, x: i64, y: i64, width: usize, height: usize) -> (i64, i64) {
        let (width, height) = (width as i64, height as i64);
        match self {
            RightAngleTransform::RotateClockwise => (y, height - 1 - x),
            RightAngleTransform::RotateCounterclockwise => (width - 1 - y, x),
            RightAngleTransform::Rotate180 => (width - 1 - x, height - 1 - y),
            RightAngleTransform::FlipHorizontal => (width - 1 - x, y),
            RightAngleTransform::FlipVertical => (x, height - 1 - y),
        }
    }
}

/// What a frame was taken for: decides where it goes in a stacking session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameType {
    Light,
    Dark,
    Flat,
    Bias,
    DarkFlat,
}

impl FrameType {
    /// Normalizes the IMAGETYP spellings of common capture programs ("LIGHT", "Light", "Light Frame"),
    /// "Flat Field", "Offset" for bias, "Dark Flat"/"FlatDark" and so on.
    pub fn from_fits_value(value: &str) -> Option<FrameType> {
        let value = value.to_lowercase();
        let has = |word: &str| value.contains(word);
        if has("dark") && has("flat") {
            Some(FrameType::DarkFlat)
        } else if has("light") || has("science") {
            Some(FrameType::Light)
        } else if has("dark") {
            Some(FrameType::Dark)
        } else if has("flat") {
            Some(FrameType::Flat)
        } else if has("bias") || has("offset") || has("zero") {
            Some(FrameType::Bias)
        } else {
            None
        }
    }
}

/// How many sensor pixels were combined into one image pixel along each axis (`XBINNING`, `YBINNING`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelBinning {
    pub x: u32,
    pub y: u32,
}

/// Capture information that travels with an image: what the stacking chain needs as typed fields, everything else
/// from the file header as raw cards so it can be written back unchanged.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImageMetadata {
    /// Layout relative to the buffer's top-left pixel (after any row flip by the reader). `None` once debayered.
    pub bayer_pattern: Option<BayerPattern>,
    /// Seconds.
    pub exposure_time: Option<f64>,
    pub frame_type: Option<FrameType>,
    /// The camera's gain setting (FITS `GAIN`, e.g. 120 on a ZWO or N.I.N.A. capture). Not the XISF property
    /// `Instrument:Camera:Gain`, which is electrons per ADU and lands in `electron_gain`.
    pub gain: Option<f64>,
    /// Conversion gain in electrons per ADU (FITS `EGAIN`, XISF `Instrument:Camera:Gain`, e.g. 0.25). A physical
    /// value of one camera, not a setting: carried along, never compared between frames.
    pub electron_gain: Option<f64>,
    /// The ISO setting of a DSLR (`ISOSPEED`). Stands in for `gain` in the fit checks and master matching, where a
    /// camera names no gain.
    pub iso: Option<f64>,
    /// Degrees Celsius. The sensor's own reading only (`CCD-TEMP`, `SensorTemperature`), never the housing's.
    pub sensor_temperature: Option<f64>,
    pub filter: Option<String>,
    /// ISO 8601 as written by the capture program, e.g. "2026-10-24T21:13:05.123".
    pub date_obs: Option<String>,
    /// Where the telescope pointed, from the capture program (FITS `RA`/`DEC` or `OBJCTRA`/`OBJCTDEC`, XISF
    /// `Observation:Center:RA/Dec`). A hint that narrows a plate solve, not the image's own solution (that is `wcs`).
    pub pointing: Option<SkyCoordinate>,
    /// The target the capture program was told to image (`OBJECT`), e.g. "M 42". A hint for the plate solver.
    pub object_name: Option<String>,
    /// Focal length of the telescope in millimeters (`FOCALLEN`). A hint.
    pub focal_length: Option<f64>,
    /// Pixel size of the sensor in micrometers (`XPIXSZ`, else `PIXSIZE1`/`PIXSIZE`), as the file states it. A hint.
    pub pixel_size: Option<f64>,
    /// The binning the frame was captured with (`XBINNING`, `YBINNING`). A hint.
    pub binning: Option<PixelBinning>,
    /// The solved world coordinates of the image, in the pixel space of the buffer (see [`Wcs`]). Geometry operations
    /// and resampling keep it in step with the pixels.
    pub wcs: Option<Wcs>,
    /// Remaining header keywords with their raw values as they appear in the file (strings keep their quotes).
    pub header_cards: BTreeMap<String, String>,
}

impl ImageMetadata {
    /// Removes the world coordinate system, and with it the raw WCS cards of a header Siderea could not interpret
    /// (another projection, say): after a change of geometry none of them is true any more.
    pub fn remove_world_coordinates(&mut self) {
        self.wcs = None;
        self.header_cards
            .retain(|keyword, _| !Wcs::is_world_coordinate_keyword(keyword));
    }

    /// The pixel scale in arcseconds per pixel that pixel size, binning and focal length promise: 206.265 * pixel
    /// size * binning / focal length. `None` without a pixel size and a focal length; a missing binning counts as 1. A
    /// rough start value only: capture programs differ in whether `XPIXSZ` already includes the binning.
    pub fn approximate_pixel_scale(&self) -> Option<f64> {
        let (pixel_size, focal_length) = (self.pixel_size?, self.focal_length?);
        if !(pixel_size > 0.0 && focal_length > 0.0) {
            return None;
        }
        let binning = self.binning.map_or(1, |binning| binning.x);
        Some(206.265 * pixel_size * f64::from(binning) / focal_length)
    }

    /// The typed fields that have a value, in the order a metadata list shows them. Empty or blank text counts as no
    /// value.
    pub fn present_fields(&self) -> Vec<ImageMetadataField> {
        fn text(value: &Option<String>) -> Option<String> {
            let trimmed = value.as_deref()?.trim_matches(is_inline_whitespace);
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        }
        let mut fields = Vec::new();
        if let Some(pattern) = self.bayer_pattern {
            fields.push(ImageMetadataField::BayerPattern(pattern));
        }
        if let Some(exposure) = self.exposure_time {
            fields.push(ImageMetadataField::ExposureTime(exposure));
        }
        if let Some(gain) = self.gain {
            fields.push(ImageMetadataField::Gain(gain));
        }
        if let Some(temperature) = self.sensor_temperature {
            fields.push(ImageMetadataField::SensorTemperature(temperature));
        }
        if let Some(filter) = text(&self.filter) {
            fields.push(ImageMetadataField::Filter(filter));
        }
        if let Some(date) = text(&self.date_obs) {
            fields.push(ImageMetadataField::DateObs(date));
        }
        if let Some(frame_type) = self.frame_type {
            fields.push(ImageMetadataField::FrameType(frame_type));
        }
        fields
    }
}

/// One piece of capture information an image actually has a value for, so a panel lists only rows with content.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageMetadataField {
    BayerPattern(BayerPattern),
    /// Seconds.
    ExposureTime(f64),
    Gain(f64),
    /// Degrees Celsius.
    SensorTemperature(f64),
    Filter(String),
    DateObs(String),
    FrameType(FrameType),
}
