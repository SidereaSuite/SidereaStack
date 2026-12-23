//! Swift: `LibRawReader` and `LibRawSession` (`SidereaIOLibRaw`). Reads the undeveloped sensor data of DSLR and mirrorless
//! RAW files through LibRaw: a mono [`ImageBuffer`] that still holds the Bayer mosaic, so darks, flats and bias frames can
//! be applied before debayering. [`LibRawReader::read_developed`] delivers a developed RGB image for viewing instead.
//!
//! Values are `(raw - black) / (white - black)` with the camera's black level per color filter, so a frame without signal
//! sits around 0 and noise can push single pixels slightly below it; nothing is clamped. Only the visible area is
//! returned, without the masked border. Rows stay in the order the sensor delivers them: the camera's orientation flag is
//! ignored, which does not matter for stacking.
//!
//! Bayer sensors with red/green/blue filters only: X-Trans, Foveon, monochrome, four-color filters and files that store
//! no raw mosaic (linear DNG) are refused with `ImageFileError::UnsupportedFormat`. LibRaw is built without zlib and JPEG,
//! so lossy and deflate-compressed DNG fail the same way.
//!
//! LibRaw is the vendored C++ library shared with the Swift package, wrapped by the `stack-libraw` crate (the only one with
//! `unsafe` code). The decision for it and against `rawler` is in `crates/io/RAW-SPIKE.md`.

mod clock;
mod develop;
mod levels;

use crate::l10n::tr_dual;
use std::collections::BTreeSet;
use std::path::Path;

use stack_core::l10n::DualText;
use stack_core::{BayerPattern, ImageBuffer, ImageMetadata};
use stack_libraw::{LibRawError, RawFile, RawInfo};

use crate::error::ImageFileError;
use crate::fits::FitsImageInfo;
use crate::format::ImageReader;
use develop::Development;
use levels::{BlackLevels, not_bayer_rgb, validate_sensor};

/// The extensions of the cameras LibRaw reads.
const EXTENSIONS: [&str; 16] = [
    "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "dng", "raf", "orf", "rw2", "pef",
    "srw", "3fr", "iiq",
];

pub struct LibRawReader;

/// Geometry of the visible area and the color filter layout of an opened file, already checked for support.
struct VisibleLayout {
    width: usize,
    height: usize,
    top: usize,
    left: usize,
    pitch: usize,
    pattern: BayerPattern,
    colors: [i32; 16],
}

impl ImageReader for LibRawReader {
    fn file_extensions(&self) -> &'static [&'static str] {
        &EXTENSIONS
    }

    fn read(&self, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        Ok(self.decode(path)?.mosaic)
    }
}

/// Camera RAW as a developed RGB image, for the image windows (Swift: the RAW reader of `ImageFormatRegistry.apple`, which develops
/// the file). It reads what [`LibRawReader::read_developed`] reads; [`LibRawReader`] itself stays the reader of the sensor data.
pub struct DevelopedRawReader;

impl ImageReader for DevelopedRawReader {
    fn file_extensions(&self) -> &'static [&'static str] {
        &EXTENSIONS
    }

    fn read(&self, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        LibRawReader.read_developed(path)
    }
}

/// The mosaic of a file and what developing it needs.
struct Decoded {
    mosaic: ImageBuffer,
    development: Development,
    colors: [i32; 16],
}

impl LibRawReader {
    fn decode(&self, path: &Path) -> Result<Decoded, ImageFileError> {
        let mut file = RawFile::open(path).map_err(libraw_error)?;
        let layout = visible_layout(&file.info())?;
        file.unpack().map_err(libraw_error)?;
        let info = file.info();
        let bitmap = file.raw_bitmap().ok_or_else(|| {
            ImageFileError::unsupported(tr_dual("The file stores no undeveloped sensor data", &[]))
        })?;
        let black = black_levels(&file, &info, &layout)?;

        let mut pixels = vec![0.0_f32; layout.width * layout.height];
        for (row, line) in pixels.chunks_mut(layout.width).enumerate() {
            let start = (layout.top + row) * layout.pitch + layout.left;
            let source = bitmap
                .samples
                .get(start..start + layout.width)
                .ok_or_else(|| {
                    ImageFileError::corrupt(tr_dual(
                        "The image area is outside the sensor data",
                        &[],
                    ))
                })?;
            let color_row = (row & 7) * 2;
            for (column, (value, &raw)) in line.iter_mut().zip(source).enumerate() {
                let color = layout.colors[color_row + (column & 1)] as usize;
                *value = black.normalized(f32::from(raw), color, row, column);
            }
        }

        let mut metadata = metadata(&info, &layout);
        metadata
            .header_cards
            .insert("BLACKLVL".into(), clock::number(f64::from(black.average)));
        metadata
            .header_cards
            .insert("WHITELVL".into(), clock::number(f64::from(black.white)));
        let mosaic =
            ImageBuffer::new(layout.width, layout.height, 1, pixels)?.with_metadata(metadata);
        Ok(Decoded {
            mosaic,
            development: Development::new(info.camera_multipliers, info.camera_to_srgb),
            colors: layout.colors,
        })
    }

    /// Size and metadata of a file without decoding the sensor data: only LibRaw's metadata parsing runs. `BLACKLVL` and
    /// `WHITELVL` are missing here because some cameras only settle them while unpacking.
    pub fn read_info(&self, path: &Path) -> Result<FitsImageInfo, ImageFileError> {
        let file = RawFile::open(path).map_err(libraw_error)?;
        let info = file.info();
        let layout = visible_layout(&info)?;
        Ok(FitsImageInfo {
            width: layout.width,
            height: layout.height,
            channel_count: 1,
            metadata: metadata(&info, &layout),
        })
    }

    /// The developed image for viewing: white-balanced, debayered RGB in linear sRGB primaries, from the same sensor
    /// reading as [`read`](ImageReader::read). See `develop.rs` for what it does and does not do.
    pub fn read_developed(&self, path: &Path) -> Result<ImageBuffer, ImageFileError> {
        let decoded = self.decode(path)?;
        let pattern = decoded
            .mosaic
            .metadata
            .bayer_pattern
            .ok_or_else(not_bayer_rgb)?;
        decoded
            .development
            .develop(&decoded.mosaic, pattern, &decoded.colors)
    }
}

/// The error for a status LibRaw reported, in words for the user; a status without words keeps LibRaw's own English text.
fn libraw_error(error: LibRawError) -> ImageFileError {
    let detail = match error.code {
        stack_libraw::FILE_UNSUPPORTED => {
            tr_dual("Not a RAW file, or a camera LibRaw does not know", &[])
        }
        stack_libraw::UNSUFFICIENT_MEMORY => tr_dual("Not enough memory to read the file", &[]),
        stack_libraw::DATA_ERROR => tr_dual("The file data is damaged", &[]),
        stack_libraw::IO_ERROR => tr_dual("The file ends too early or cannot be read", &[]),
        stack_libraw::TOO_BIG => tr_dual("The image is too large to process", &[]),
        // The code `stack_libraw` gives its own message for a handle that could not be made.
        i32::MIN => tr_dual("LibRaw could not be initialized", &[]),
        _ => DualText::plain(error.message.as_str()),
    };
    if error.code == stack_libraw::FILE_UNSUPPORTED {
        ImageFileError::unsupported(detail)
    } else {
        ImageFileError::corrupt(detail)
    }
}

/// Validates the sensor type and reads the visible area. Works right after opening, before the data is unpacked.
fn visible_layout(info: &RawInfo) -> Result<VisibleLayout, ImageFileError> {
    validate_sensor(info.filters, info.is_foveon, &info.color_description)?;
    let (width, height) = (info.width, info.height);
    if width == 0
        || height == 0
        || info.top_margin + height > info.raw_height
        || info.left_margin + width > info.raw_width
        || info.left_margin + width > info.pitch
    {
        return Err(ImageFileError::corrupt(tr_dual(
            "The image area is outside the sensor data",
            &[],
        )));
    }
    let letters = *b"rgbg";
    let cell: Option<Vec<u8>> = [0, 1, 2, 3]
        .iter()
        .map(|&index| {
            usize::try_from(info.colors[index])
                .ok()
                .and_then(|color| letters.get(color).copied())
        })
        .collect();
    let pattern = cell
        .and_then(|letters| String::from_utf8(letters).ok())
        .and_then(|name| BayerPattern::from_fits_value(&name))
        .ok_or_else(not_bayer_rgb)?;
    Ok(VisibleLayout {
        width,
        height,
        top: info.top_margin,
        left: info.left_margin,
        pitch: info.pitch,
        pattern,
        colors: info.colors,
    })
}

/// Valid after unpacking. Mirrors how LibRaw itself subtracts black: a common level, an offset per color index and an
/// optional repeating pattern over the visible area.
fn black_levels(
    file: &RawFile,
    info: &RawInfo,
    layout: &VisibleLayout,
) -> Result<BlackLevels, ImageFileError> {
    let pattern: Vec<f32> = file.black_pattern().into_iter().map(|v| v as f32).collect();
    let (rows, columns) = if pattern.is_empty() {
        (0, 0)
    } else {
        (info.pattern_rows, info.pattern_columns)
    };
    // `colors` holds LibRaw's color indices 0...3 only for a validated sensor; anything else was refused before.
    let used: BTreeSet<usize> = layout
        .colors
        .iter()
        .filter_map(|&color| usize::try_from(color).ok().filter(|&color| color < 4))
        .collect();
    BlackLevels::new(
        info.black as f32,
        info.color_black.map(|offset| offset as f32),
        pattern,
        rows,
        columns,
        info.maximum as f32,
        &used,
    )
}

fn metadata(info: &RawInfo, layout: &VisibleLayout) -> ImageMetadata {
    let mut metadata = ImageMetadata {
        bayer_pattern: Some(layout.pattern),
        ..ImageMetadata::default()
    };
    // Via the shortest decimal form, so 1/80 s stays 0.0125 and does not turn into 0.012500000186264515.
    if info.shutter > 0.0 {
        metadata.exposure_time = Some(shortest(info.shutter));
    }
    if info.timestamp > 0 {
        let exif = (!info.exif_clock.is_empty()).then_some(info.exif_clock.as_str());
        metadata.date_obs = Some(clock::camera_clock(
            info.timestamp,
            exif,
            clock::host_offset,
        ));
    }
    if info.iso_speed > 0.0 {
        metadata.iso = Some(f64::from(info.iso_speed));
    }
    apply_focal_length(info.focal_length, &mut metadata);
    apply_temperatures(
        info.sensor_temperature,
        info.camera_temperature,
        &mut metadata,
    );
    let camera = [info.make.as_str(), info.model.as_str()]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    if !camera.is_empty() {
        metadata
            .header_cards
            .insert("INSTRUME".into(), clock::fits_string(&camera));
    }
    metadata
}

/// A Float as the Double of its shortest decimal form: 18.3 stays 18.3 and does not turn into 18.299999237060547.
fn shortest(value: f32) -> f64 {
    value.to_string().parse().unwrap_or(f64::from(value))
}

/// The temperature readings of a file. LibRaw reports -1000 for one the file does not carry. Only the sensor's reading is
/// `sensor_temperature` (what the 2 degree dark check compares); the camera housing's, which follows the ambient air,
/// stays a card of its own and is no stand-in for a missing sensor reading.
fn apply_temperatures(sensor: f32, housing: f32, metadata: &mut ImageMetadata) {
    if sensor > -273.0 {
        metadata.sensor_temperature = Some(f64::from(sensor));
    }
    if housing > -273.0 {
        metadata
            .header_cards
            .insert("CAMTEMP".into(), clock::number(f64::from(housing)));
    }
}

/// The lens focal length the file's EXIF holds, in millimeters; LibRaw reports 0 for a file without the tag. A value that
/// is no length leaves the metadata as it is.
fn apply_focal_length(millimeters: f32, metadata: &mut ImageMetadata) {
    if millimeters.is_finite() && millimeters > 0.0 {
        metadata.focal_length = Some(shortest(millimeters));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_positive_finite_focal_length_counts() {
        let mut lens = ImageMetadata::default();
        apply_focal_length(85.0, &mut lens);
        assert_eq!(lens.focal_length, Some(85.0));
        apply_focal_length(10.5, &mut lens);
        assert_eq!(lens.focal_length, Some(10.5));
        // A float cannot hold 18.3; the header value is what the lens says, not 18.299999237060547.
        apply_focal_length(18.3, &mut lens);
        assert_eq!(lens.focal_length, Some(18.3));
        for bad in [0.0, -50.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut untouched = ImageMetadata::default();
            apply_focal_length(bad, &mut untouched);
            assert_eq!(untouched.focal_length, None, "{bad}");
        }
        // A reading that does not count leaves what is there.
        let mut known = ImageMetadata {
            focal_length: Some(200.0),
            ..ImageMetadata::default()
        };
        apply_focal_length(0.0, &mut known);
        assert_eq!(known.focal_length, Some(200.0));
    }

    #[test]
    fn the_housing_temperature_stays_apart_from_the_sensor_temperature() {
        // LibRaw reports -1000 for a reading the file does not carry.
        let mut both = ImageMetadata::default();
        apply_temperatures(-10.5, 20.0, &mut both);
        assert_eq!(both.sensor_temperature, Some(-10.5));
        assert_eq!(
            both.header_cards.get("CAMTEMP").map(String::as_str),
            Some("20")
        );

        // Without a sensor reading the housing's is no stand-in: the dark check would compare the wrong thing.
        let mut housing_only = ImageMetadata::default();
        apply_temperatures(-1000.0, 20.0, &mut housing_only);
        assert_eq!(housing_only.sensor_temperature, None);
        assert_eq!(
            housing_only.header_cards.get("CAMTEMP").map(String::as_str),
            Some("20")
        );

        let mut none = ImageMetadata::default();
        apply_temperatures(-1000.0, -1000.0, &mut none);
        assert!(none.sensor_temperature.is_none() && !none.header_cards.contains_key("CAMTEMP"));
    }

    #[test]
    fn libraw_statuses_are_worded_for_the_user() {
        let error = |code| LibRawError {
            code,
            message: "LibRaw's text".into(),
        };
        assert_eq!(
            libraw_error(error(stack_libraw::FILE_UNSUPPORTED)),
            ImageFileError::unsupported(tr_dual(
                "Not a RAW file, or a camera LibRaw does not know",
                &[]
            ))
        );
        assert_eq!(
            libraw_error(error(stack_libraw::IO_ERROR)),
            ImageFileError::corrupt(tr_dual("The file ends too early or cannot be read", &[]))
        );
        assert_eq!(
            libraw_error(error(-1)),
            ImageFileError::corrupt(DualText::plain("LibRaw's text"))
        );
    }
}
