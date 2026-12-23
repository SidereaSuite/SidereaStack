//! Swift: `ExportSettings.swift` (`ExportStretch`, `ExportSize`, `ExportFormat`, `ExportSettings`, `ExportPreset`).
//! Pure description of an export; the pixels are `pixels`, the file `writer`. Titles of formats and presets are texts for
//! the user interface and live there.

use stack_core::ImageMetadata;

use super::preparation::fitted_size;

/// Whether an export carries the display stretch in its pixels or the linear data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportStretch {
    /// The display stretch (auto stretch, linked channels) baked in, clamped to 0...1: the file looks like the screen.
    AsDisplayed,
    /// The data as it is.
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportSize {
    Original,
    /// The longer side in pixels; an image that is not longer keeps its size.
    LongEdge(usize),
}

/// What the Export step can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    Fits32,
    Xisf32,
    Tiff32,
    Tiff16,
    Png16,
    Jpeg8,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 6] = [
        ExportFormat::Fits32,
        ExportFormat::Xisf32,
        ExportFormat::Tiff32,
        ExportFormat::Tiff16,
        ExportFormat::Png16,
        ExportFormat::Jpeg8,
    ];

    pub fn file_extension(self) -> &'static str {
        match self {
            ExportFormat::Fits32 => "fits",
            ExportFormat::Xisf32 => "xisf",
            ExportFormat::Tiff32 | ExportFormat::Tiff16 => "tif",
            ExportFormat::Png16 => "png",
            ExportFormat::Jpeg8 => "jpg",
        }
    }

    /// Every spelling of this format's extension, so a name that ends in one of them is not given a second one.
    pub(crate) fn known_extensions(self) -> &'static [&'static str] {
        match self {
            ExportFormat::Fits32 => &["fits", "fit", "fts"],
            ExportFormat::Xisf32 => &["xisf"],
            ExportFormat::Tiff32 | ExportFormat::Tiff16 => &["tif", "tiff"],
            ExportFormat::Png16 => &["png"],
            ExportFormat::Jpeg8 => &["jpg", "jpeg"],
        }
    }

    /// 32-bit float: values outside 0...1 and NaN survive in FITS and XISF (when the stretch is linear).
    pub fn is_float(self) -> bool {
        matches!(
            self,
            ExportFormat::Fits32 | ExportFormat::Xisf32 | ExportFormat::Tiff32
        )
    }

    /// Takes a quality setting and loses information with it.
    pub fn is_lossy(self) -> bool {
        self == ExportFormat::Jpeg8
    }

    /// Astro data formats keep the linear data; the formats made for viewing carry the stretched picture.
    pub fn default_stretch(self) -> ExportStretch {
        if self.is_float() {
            ExportStretch::Linear
        } else {
            ExportStretch::AsDisplayed
        }
    }
}

/// Everything the user sets on the Export step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportSettings {
    pub format: ExportFormat,
    pub stretch: ExportStretch,
    pub size: ExportSize,
    /// Percent; only JPEG uses it. Always inside [`ExportSettings::JPEG_QUALITY_RANGE`].
    jpeg_quality: i32,
}

impl ExportSettings {
    pub const JPEG_QUALITY_RANGE: std::ops::RangeInclusive<i32> = 50..=100;

    /// Without a `stretch` the format's own default applies. A quality outside the slider's range is brought into it.
    pub fn new(
        format: ExportFormat,
        stretch: Option<ExportStretch>,
        size: ExportSize,
        jpeg_quality: i32,
    ) -> ExportSettings {
        ExportSettings {
            format,
            stretch: stretch.unwrap_or_else(|| format.default_stretch()),
            size,
            jpeg_quality: Self::clamped(jpeg_quality),
        }
    }

    /// The defaults of a format: its own stretch, the original size, quality 90.
    pub fn of(format: ExportFormat) -> ExportSettings {
        ExportSettings::new(format, None, ExportSize::Original, 90)
    }

    pub fn jpeg_quality(&self) -> i32 {
        self.jpeg_quality
    }

    pub fn set_jpeg_quality(&mut self, quality: i32) {
        self.jpeg_quality = Self::clamped(quality);
    }

    fn clamped(quality: i32) -> i32 {
        quality.clamp(
            *Self::JPEG_QUALITY_RANGE.start(),
            *Self::JPEG_QUALITY_RANGE.end(),
        )
    }

    /// The same settings in another format. The stretch follows the new format's default only while it was the old
    /// format's default; one the user chose against the default stays.
    pub fn changing_format(&self, format: ExportFormat) -> ExportSettings {
        let mut result = *self;
        result.format = format;
        if self.stretch == self.format.default_stretch() {
            result.stretch = format.default_stretch();
        }
        result
    }

    /// The preset these settings are exactly, `None` for "Custom". The quality only counts for a format that has one.
    pub fn preset(&self) -> Option<ExportPreset> {
        ExportPreset::ALL.into_iter().find(|preset| {
            let other = preset.settings();
            self.format == other.format
                && self.stretch == other.stretch
                && self.size == other.size
                && (!self.format.is_lossy() || self.jpeg_quality == other.jpeg_quality)
        })
    }

    /// Width and height of the file an image of this geometry becomes. A Bayer mosaic is never resized.
    pub fn output_dimensions(
        &self,
        width: usize,
        height: usize,
        channel_count: usize,
        metadata: &ImageMetadata,
    ) -> (usize, usize) {
        match self.size {
            ExportSize::LongEdge(long_edge)
                if long_edge > 0 && !(metadata.bayer_pattern.is_some() && channel_count == 1) =>
            {
                fitted_size(width, height, long_edge)
            }
            _ => (width, height),
        }
    }
}

/// One-click settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPreset {
    Share,
    Archive,
    Print,
}

impl ExportPreset {
    pub const ALL: [ExportPreset; 3] = [
        ExportPreset::Share,
        ExportPreset::Archive,
        ExportPreset::Print,
    ];

    pub fn settings(self) -> ExportSettings {
        match self {
            ExportPreset::Share => ExportSettings::new(
                ExportFormat::Jpeg8,
                Some(ExportStretch::AsDisplayed),
                ExportSize::LongEdge(2048),
                90,
            ),
            ExportPreset::Archive => ExportSettings::new(
                ExportFormat::Fits32,
                Some(ExportStretch::Linear),
                ExportSize::Original,
                90,
            ),
            ExportPreset::Print => ExportSettings::new(
                ExportFormat::Tiff16,
                Some(ExportStretch::AsDisplayed),
                ExportSize::Original,
                90,
            ),
        }
    }
}
