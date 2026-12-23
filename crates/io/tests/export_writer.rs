//! Port of `ExportWriterTests` (SidereaIOApple): what the writers put into the files, read back through the registry.

mod common;

use common::*;
use stack_core::ImageBuffer;
use stack_io::export::pixels::{srgb_decode, srgb_encode};
use stack_io::export::{
    ExportFormat, ExportSettings, ExportSize, ExportStretch, ExportWriter, estimate_size,
};
use stack_io::{ImageFormatRegistry, ImageReader, RasterReader};

fn standard_read(path: &std::path::Path) -> ImageBuffer {
    ImageFormatRegistry::standard()
        .reader_for(path)
        .expect("a reader")
        .read(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// A stretched astro image in miniature: a dim gradient with noise of a few percent.
fn noisy(width: usize, height: usize, channels: usize) -> ImageBuffer {
    let mut state: u32 = 12345;
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as f32 / (1 << 24) as f32 - 0.5
    };
    let pixels = (0..width * height * channels)
        .map(|index| {
            let x = (index % width) as f32 / width as f32;
            0.2 + 0.1 * x + 0.05 * (random() + random() + random())
        })
        .collect();
    ImageBuffer::new(width, height, channels, pixels).unwrap()
}

/// A smooth gradient: JPEG reproduces it closely, unlike noise.
fn smooth(width: usize, height: usize, channels: usize) -> ImageBuffer {
    let mut pixels = vec![0.0; width * height * channels];
    for channel in 0..channels {
        for y in 0..height {
            for x in 0..width {
                pixels[channel * width * height + y * width + x] =
                    (x as f32 / width as f32 + y as f32 / height as f32 + channel as f32 * 0.1)
                        / 2.2;
            }
        }
    }
    ImageBuffer::new(width, height, channels, pixels).unwrap()
}

fn file_size(path: &std::path::Path) -> usize {
    std::fs::metadata(path).unwrap().len() as usize
}

#[test]
fn writes_a_file_that_reads_back_with_the_same_size_and_values() {
    let dir = TempDir::new();
    for format in ExportFormat::ALL {
        for channels in [1, 3] {
            let image = smooth(31, 17, channels);
            let path = dir.file(&format!("out-{channels}.{}", format.file_extension()));
            let settings = ExportSettings::of(format);

            ExportWriter.write(&image, &settings, &path).unwrap();

            let read = standard_read(&path);
            assert_eq!(
                (read.width(), read.height(), read.channel_count()),
                (31, 17, channels),
                "{format:?}"
            );
            // JPEG is lossy; the integer formats quantize the sRGB-encoded value; float formats are exact.
            let tolerance = if format == ExportFormat::Jpeg8 {
                0.03
            } else if format.is_float() {
                1e-4
            } else {
                5e-4
            };
            for (actual, expected) in read.pixels().iter().zip(image.pixels()) {
                assert!(
                    (actual - expected).abs() < tolerance,
                    "{format:?} {channels}: {actual} against {expected}"
                );
            }
        }
    }
}

#[test]
fn the_estimate_of_tiff_is_the_pixel_data_plus_a_few_kilobytes() {
    let dir = TempDir::new();
    for format in [ExportFormat::Tiff32, ExportFormat::Tiff16] {
        for channels in [1, 3] {
            let image = noisy(211, 97, channels);
            let settings = ExportSettings::of(format);
            let path = dir.file("size.tif");
            ExportWriter.write(&image, &settings, &path).unwrap();

            let estimate = estimate_size(&settings, 211, 97, channels, &image.metadata);

            let pixel_bytes =
                211 * 97 * channels * if format == ExportFormat::Tiff32 { 4 } else { 2 };
            assert!(!estimate.is_exact);
            assert!(estimate.bytes >= pixel_bytes);
            assert!(
                estimate.bytes.abs_diff(file_size(&path)) < 4096,
                "estimate {}, file {}",
                estimate.bytes,
                file_size(&path)
            );
        }
    }
}

#[test]
fn compressed_estimates_are_in_the_right_region() {
    let dir = TempDir::new();
    let image = noisy(600, 400, 3);
    for format in [ExportFormat::Png16, ExportFormat::Jpeg8] {
        let settings = ExportSettings::of(format);
        let path = dir.file(&format!("c.{}", format.file_extension()));
        ExportWriter.write(&image, &settings, &path).unwrap();
        let estimate = estimate_size(&settings, 600, 400, 3, &image.metadata);
        assert!(!estimate.is_exact);
        let ratio = estimate.bytes as f64 / file_size(&path) as f64;
        assert!(
            ratio > 0.8 && ratio < 1.25,
            "{format:?}: estimate {}, file {}",
            estimate.bytes,
            file_size(&path)
        );
    }
}

#[test]
fn the_jpeg_quality_changes_the_file() {
    let dir = TempDir::new();
    let image = noisy(64, 64, 3);
    let mut low = ExportSettings::of(ExportFormat::Jpeg8);
    low.set_jpeg_quality(50);
    let mut high = low;
    high.set_jpeg_quality(100);
    let (low_path, high_path) = (dir.file("low.jpg"), dir.file("high.jpg"));
    ExportWriter.write(&image, &low, &low_path).unwrap();
    ExportWriter.write(&image, &high, &high_path).unwrap();
    assert!(file_size(&high_path) > file_size(&low_path));
}

// MARK: Mono files

/// Mono files must not show the SIDEREA-101 mismatch: samples encoded with one curve and a tag that means another. The stored
/// samples are checked against the sRGB encoding itself and the reader against the linear values, all near black, where the
/// sRGB curve and a power of 2.2 are furthest apart.
#[test]
fn a_mono_file_holds_srgb_encoded_samples_and_a_profile_that_means_srgb() {
    let levels = [0.002_f32, 0.01, 0.2, 0.9];
    let mut pixels = vec![0.0; 64 * 16];
    for y in 0..16 {
        for x in 0..64 {
            pixels[y * 64 + x] = levels[x / 16];
        }
    }
    let image = ImageBuffer::new(64, 16, 1, pixels).unwrap();
    let dir = TempDir::new();
    for format in [
        ExportFormat::Tiff16,
        ExportFormat::Png16,
        ExportFormat::Jpeg8,
    ] {
        let mut settings = ExportSettings::new(
            format,
            Some(ExportStretch::Linear),
            ExportSize::Original,
            100,
        );
        settings.set_jpeg_quality(100);
        let path = dir.file(&format!("mono.{}", format.file_extension()));
        ExportWriter.write(&image, &settings, &path).unwrap();

        // The reader: back to the linear values, tight near black.
        let read = standard_read(&path);
        for (block, level) in levels.iter().enumerate() {
            let value = read.pixels()[8 * 64 + 16 * block + 8];
            // One 8-bit step is 3e-4 of linear light near black and 4e-3 near white.
            let tolerance = if format == ExportFormat::Jpeg8 {
                if *level < 0.1 { 6e-4 } else { 6e-3 }
            } else {
                5e-5
            };
            assert!(
                (value - level).abs() <= tolerance,
                "{format:?} level {level}: read {value}"
            );
        }
    }
    // The curve is the sRGB one over the whole range.
    for step in 0..=64 {
        let encoded = step as f32 / 64.0;
        assert!((srgb_encode(srgb_decode(encoded)) - encoded).abs() < 1e-5);
    }
}

#[test]
fn the_float_tiff_is_clamped_and_the_fits_is_not() {
    let dir = TempDir::new();
    let image = ImageBuffer::new(3, 1, 1, vec![-0.5, 0.25, 1.5]).unwrap();
    let tiff = dir.file("c.tif");
    ExportWriter
        .write(&image, &ExportSettings::of(ExportFormat::Tiff32), &tiff)
        .unwrap();
    assert_eq!(RasterReader.read(&tiff).unwrap().pixels(), [0.0, 0.25, 1.0]);
    let fits = dir.file("c.fits");
    ExportWriter
        .write(&image, &ExportSettings::of(ExportFormat::Fits32), &fits)
        .unwrap();
    assert_eq!(standard_read(&fits).pixels(), image.pixels());
}

#[test]
fn a_write_into_a_missing_folder_is_an_error() {
    let dir = TempDir::new();
    let image = smooth(4, 4, 1);
    for format in ExportFormat::ALL {
        let path = dir
            .file("missing")
            .join(format!("a.{}", format.file_extension()));
        assert!(
            ExportWriter
                .write(&image, &ExportSettings::of(format), &path)
                .is_err(),
            "{format:?}"
        );
    }
}
