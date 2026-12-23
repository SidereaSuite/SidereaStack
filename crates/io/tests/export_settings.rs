//! Port of `ExportFormatTests`, `ExportSettingsTests`, `ExportFileNameTests`, `ExportPixelsTests` and the estimate tests of
//! `ExportRoundTripTests`.

mod common;

use std::collections::HashSet;

use common::*;
use stack_core::{BayerPattern, DisplayStretch, ImageBuffer, ImageMetadata, StretchChannel};
use stack_io::ImageFormatRegistry;
use stack_io::export::file_name::{self, MAXIMUM_BYTES};
use stack_io::export::pixels::{samples8, samples16, srgb_encode};
use stack_io::export::{
    ExportFormat, ExportPreset, ExportSettings, ExportSize, ExportStretch, displayed,
    estimate_size, prepared, resized,
};
use stack_io::{FitsReader, FitsWriter, ImageReader, ImageWriter, XisfWriter};

// MARK: Formats and settings

#[test]
fn extensions_and_default_stretch() {
    use ExportFormat::*;
    use ExportStretch::*;
    let table = [
        (Fits32, "fits", Linear, true, false),
        (Xisf32, "xisf", Linear, true, false),
        (Tiff32, "tif", Linear, true, false),
        (Tiff16, "tif", AsDisplayed, false, false),
        (Png16, "png", AsDisplayed, false, false),
        (Jpeg8, "jpg", AsDisplayed, false, true),
    ];
    assert_eq!(table.len(), ExportFormat::ALL.len());
    for (format, extension, stretch, is_float, is_lossy) in table {
        assert_eq!(format.file_extension(), extension);
        assert_eq!(format.default_stretch(), stretch);
        assert_eq!(format.is_float(), is_float);
        assert_eq!(format.is_lossy(), is_lossy);
    }
}

#[test]
fn the_data_formats_are_written_by_a_registered_extension() {
    // The registry covers FITS, XISF, TIFF and PNG by their extension; JPEG is written by the export only, as in Swift.
    let registry = ImageFormatRegistry::standard();
    for format in ExportFormat::ALL {
        let name = format!("/x/a.{}", format.file_extension());
        let registered = registry.writer_for(std::path::Path::new(&name)).is_some();
        assert_eq!(registered, format != ExportFormat::Jpeg8, "{format:?}");
    }
}

#[test]
fn presets_hold_the_agreed_settings() {
    let share = ExportPreset::Share.settings();
    assert_eq!(share.format, ExportFormat::Jpeg8);
    assert_eq!(share.jpeg_quality(), 90);
    assert_eq!(share.size, ExportSize::LongEdge(2048));
    assert_eq!(share.stretch, ExportStretch::AsDisplayed);
    let archive = ExportPreset::Archive.settings();
    assert_eq!(archive.format, ExportFormat::Fits32);
    assert_eq!(archive.size, ExportSize::Original);
    assert_eq!(archive.stretch, ExportStretch::Linear);
    let print = ExportPreset::Print.settings();
    assert_eq!(print.format, ExportFormat::Tiff16);
    assert_eq!(print.size, ExportSize::Original);
    assert_eq!(print.stretch, ExportStretch::AsDisplayed);
}

#[test]
fn a_setting_matches_its_preset_until_something_changes() {
    for preset in ExportPreset::ALL {
        assert_eq!(preset.settings().preset(), Some(preset));
    }
    let mut share = ExportPreset::Share.settings();
    share.size = ExportSize::LongEdge(1024);
    assert_eq!(share.preset(), None);
    share = ExportPreset::Share.settings();
    share.set_jpeg_quality(80);
    assert_eq!(share.preset(), None);
    share = ExportPreset::Share.settings();
    share.stretch = ExportStretch::Linear;
    assert_eq!(share.preset(), None);
}

#[test]
fn the_jpeg_quality_is_ignored_by_formats_without_one() {
    let mut archive = ExportPreset::Archive.settings();
    archive.set_jpeg_quality(50);
    assert_eq!(archive.preset(), Some(ExportPreset::Archive));
}

#[test]
fn changing_the_format_follows_its_default_stretch_only_while_the_stretch_was_the_default() {
    // Share is JPEG as displayed, the default of JPEG: FITS then goes linear.
    assert_eq!(
        ExportPreset::Share
            .settings()
            .changing_format(ExportFormat::Fits32)
            .stretch,
        ExportStretch::Linear
    );
    assert_eq!(
        ExportPreset::Archive
            .settings()
            .changing_format(ExportFormat::Png16)
            .stretch,
        ExportStretch::AsDisplayed
    );
    // A stretch the user chose against the default stays.
    let chosen = ExportSettings::new(
        ExportFormat::Fits32,
        Some(ExportStretch::AsDisplayed),
        ExportSize::Original,
        90,
    );
    assert_eq!(
        chosen.changing_format(ExportFormat::Xisf32).stretch,
        ExportStretch::AsDisplayed
    );
    assert_eq!(
        chosen.changing_format(ExportFormat::Xisf32).format,
        ExportFormat::Xisf32
    );
}

#[test]
fn new_takes_the_formats_default_stretch() {
    assert_eq!(
        ExportSettings::of(ExportFormat::Png16).stretch,
        ExportStretch::AsDisplayed
    );
    assert_eq!(
        ExportSettings::of(ExportFormat::Xisf32).stretch,
        ExportStretch::Linear
    );
}

#[test]
fn the_jpeg_quality_stays_in_the_range_of_the_slider() {
    let range = ExportSettings::JPEG_QUALITY_RANGE;
    let quality = |value| {
        ExportSettings::new(ExportFormat::Jpeg8, None, ExportSize::Original, value).jpeg_quality()
    };
    assert_eq!(quality(10), *range.start());
    assert_eq!(quality(-5), *range.start());
    assert_eq!(quality(500), *range.end());
    for value in [*range.start(), 71, *range.end()] {
        assert_eq!(quality(value), value);
    }
}

#[test]
fn a_size_of_zero_keeps_the_original_dimensions() {
    let settings = ExportSettings::new(ExportFormat::Jpeg8, None, ExportSize::LongEdge(0), 90);
    assert_eq!(
        settings.output_dimensions(4000, 3000, 3, &ImageMetadata::default()),
        (4000, 3000)
    );
}

#[test]
fn output_dimensions_follow_the_size() {
    let metadata = ImageMetadata::default();
    let share = ExportPreset::Share.settings();
    assert_eq!(
        share.output_dimensions(4000, 3000, 3, &metadata),
        (2048, 1536)
    );
    let archive = ExportPreset::Archive.settings();
    assert_eq!(
        archive.output_dimensions(4000, 3000, 3, &metadata),
        (4000, 3000)
    );

    let mosaic = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Rggb),
        ..ImageMetadata::default()
    };
    assert_eq!(
        share.output_dimensions(4000, 3000, 1, &mosaic),
        (4000, 3000)
    );
}

// MARK: File names

fn bytes(text: &str) -> usize {
    text.len()
}

/// The part of a file name before the extension: 255 bytes minus ".fits" and " 2".
const STEM_LIMIT: usize = 248;

#[test]
fn the_stem_limit_is_what_the_names_leave_room_for() {
    assert_eq!(MAXIMUM_BYTES, STEM_LIMIT);
}

#[test]
fn sanitizing_replaces_path_separators_and_trims() {
    assert_eq!(file_name::sanitized("a/b:c\\d"), "a-b-c-d");
    assert_eq!(file_name::sanitized("  M31  "), "M31");
    assert_eq!(file_name::sanitized("..hidden"), "hidden");
    assert_eq!(file_name::sanitized("   "), "");
    assert_eq!(file_name::sanitized("///"), "---");
}

#[test]
fn sanitizing_replaces_the_characters_windows_refuses() {
    assert_eq!(file_name::sanitized("a*b?c\"d<e>f|g"), "a-b-c-d-e-f-g");
    // NUL, bell, tab and DEL are control characters; a line break stays a space, and several in a row are one.
    assert_eq!(file_name::sanitized("a\u{0}b\u{7}c\td\u{7F}e"), "a-b-c-d-e");
    assert_eq!(
        file_name::sanitized("two\nlines\r\nand\n\nmore"),
        "two lines and more"
    );
    // Letters of any script and the dots and dashes inside the name stay.
    assert_eq!(
        file_name::sanitized("Größe 1.5 – Äpfel (neu)"),
        "Größe 1.5 – Äpfel (neu)"
    );
}

#[test]
fn blanks_the_user_typed_stay_as_they_are() {
    assert_eq!(file_name::sanitized("M31  Ha   stack"), "M31  Ha   stack");
    assert_eq!(file_name::sanitized("a \n b"), "a   b");
}

#[test]
fn the_name_is_cut_in_bytes_and_never_inside_a_character() {
    let ascii = file_name::sanitized(&"x".repeat(500));
    assert_eq!(bytes(&ascii), STEM_LIMIT);

    // "ä" takes two bytes, an emoji four: 124 and 62 of them fill the limit, one more does not fit.
    let umlauts = file_name::sanitized(&"ä".repeat(300));
    assert_eq!(
        (bytes(&umlauts), umlauts.chars().count()),
        (STEM_LIMIT, 124)
    );
    let emoji = file_name::sanitized(&"😀".repeat(100));
    assert_eq!((bytes(&emoji), emoji.chars().count()), (STEM_LIMIT, 62));
    // A character that would cross the limit is left out whole.
    let crossing = file_name::sanitized(&format!("{}ä", "x".repeat(STEM_LIMIT - 1)));
    assert_eq!(crossing, "x".repeat(STEM_LIMIT - 1));
    // A blank at the cut does not stay behind.
    assert_eq!(
        file_name::sanitized(&format!("{} yyyy", "x".repeat(STEM_LIMIT - 1))),
        "x".repeat(STEM_LIMIT - 1)
    );
}

#[test]
fn a_file_name_with_its_number_and_extension_stays_within_255_bytes() {
    for format in ExportFormat::ALL {
        for letter in ["x", "ä", "😀"] {
            let base = letter.repeat(300);
            assert!(bytes(&file_name::file_name(&base, format)) <= 255);
            // The first clash adds " 2"; a dozen more push the number to two digits, the name gives way.
            let bases = vec![base.as_str(); 14];
            let names = file_name::resolve(&bases, format, &HashSet::new());
            let distinct: HashSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
            assert_eq!(distinct.len(), 14);
            for name in &names {
                assert!(bytes(name) <= 255, "{letter}: {} bytes", bytes(name));
                assert!(name.ends_with(&format!(".{}", format.file_extension())));
            }
        }
    }
}

#[test]
fn the_default_name_comes_from_the_title_without_an_image_extension() {
    assert_eq!(file_name::default_name(Some("M31 stack.fits")), "M31 stack");
    assert_eq!(file_name::default_name(Some("Orion.TIFF")), "Orion");
    assert_eq!(
        file_name::default_name(Some("Project – L – 14:03")),
        "Project – L – 14-03"
    );
    assert_eq!(file_name::default_name(Some("v1.2 final")), "v1.2 final");
    assert_eq!(file_name::default_name(Some("///")), "---");
}

#[test]
fn a_title_that_leaves_nothing_gets_the_fallback_name() {
    let fallback = file_name::default_name(None);
    assert!(!fallback.is_empty());
    for title in ["  ..  ", "\n\r\n", "   ", ".", ". .", "..fits", ""] {
        assert_eq!(
            file_name::default_name(Some(title)),
            fallback,
            "title {title:?}"
        );
    }
    assert_eq!(
        file_name::file_name("  ", ExportFormat::Png16),
        format!("{fallback}.png")
    );
}

#[test]
fn the_file_name_gets_the_formats_extension_once() {
    assert_eq!(file_name::file_name("M31", ExportFormat::Jpeg8), "M31.jpg");
    assert_eq!(
        file_name::file_name("M31.JPG", ExportFormat::Jpeg8),
        "M31.jpg"
    );
    assert_eq!(
        file_name::file_name("M31.fits", ExportFormat::Tiff16),
        "M31.fits.tif"
    );
}

#[test]
fn clashes_are_numbered_among_the_names_and_against_existing_files_ignoring_case() {
    let existing = HashSet::from(["b.TIF".to_string()]);
    let names = file_name::resolve(&["A", "A", "a", "B", "C"], ExportFormat::Tiff16, &existing);
    assert_eq!(names, ["A.tif", "A 2.tif", "a 3.tif", "B 2.tif", "C.tif"]);
}

#[test]
fn the_files_of_a_report_keep_one_stem_and_one_number() {
    let none = HashSet::new();
    assert_eq!(
        file_name::resolve_together("M31 – Frames", &["pdf", "csv"], &none),
        ["M31 – Frames.pdf", "M31 – Frames.csv"]
    );
    // Only the PDF is there: the pair moves on together.
    let pdf = HashSet::from(["m31 – frames.PDF".to_string()]);
    assert_eq!(
        file_name::resolve_together("M31 – Frames", &["pdf", "csv"], &pdf),
        ["M31 – Frames 2.pdf", "M31 – Frames 2.csv"]
    );
    let two = HashSet::from(["A.csv".to_string(), "A 2.pdf".to_string()]);
    assert_eq!(
        file_name::resolve_together("A", &["pdf", "csv"], &two),
        ["A 3.pdf", "A 3.csv"]
    );

    let long = "é".repeat(200);
    let taken = HashSet::from([file_name::resolve_together(&long, &["pdf"], &none)[0].clone()]);
    let names = file_name::resolve_together(&long, &["pdf", "csv"], &taken);
    assert!(names.iter().all(|name| name.len() <= 255));
    assert!(names[0].ends_with(" 2.pdf") && names[1].ends_with(" 2.csv"));
}

#[test]
fn numbering_skips_names_that_are_taken_already() {
    let existing = HashSet::from(["A.png".to_string(), "A 2.png".to_string()]);
    assert_eq!(
        file_name::resolve(&["A"], ExportFormat::Png16, &existing),
        ["A 3.png"]
    );
}

#[test]
fn windows_device_names_and_trailing_dots_are_dealt_with() {
    assert_eq!(file_name::windows_safe("CON"), "CON-");
    assert_eq!(file_name::windows_safe("nul.fits"), "nul-.fits");
    assert_eq!(file_name::windows_safe("COM1"), "COM1-");
    assert_eq!(file_name::windows_safe("name. "), "name");
    assert_eq!(file_name::windows_safe("CONSOLE"), "CONSOLE");
}

// MARK: Pixels

fn mono(width: usize, height: usize, pixels: Vec<f32>) -> ImageBuffer {
    ImageBuffer::new(width, height, 1, pixels).unwrap()
}

fn stretch(channels: &[(f32, f32, f32)]) -> DisplayStretch {
    DisplayStretch {
        channels: channels
            .iter()
            .map(|&(shadows, midtones, highlights)| StretchChannel {
                shadows,
                midtones,
                highlights,
            })
            .collect(),
    }
}

#[test]
fn linear_full_size_leaves_the_image_untouched() {
    let mut image = mono(3, 2, vec![-1.0, 0.0, 0.5, 2.0, 7.0, 0.1]);
    image.metadata.exposure_time = Some(60.0);
    let settings = ExportSettings::new(
        ExportFormat::Fits32,
        Some(ExportStretch::Linear),
        ExportSize::Original,
        90,
    );
    let display = stretch(&[(0.0, 0.2, 1.0)]);
    assert_eq!(prepared(&image, &settings, Some(&display)).unwrap(), image);
}

#[test]
fn as_displayed_bakes_the_stretch() {
    let display = stretch(&[(0.1, 0.25, 1.0)]);
    let image = mono(4, 1, vec![0.05, 0.1, 0.3, 0.9]);
    let settings = ExportSettings::new(
        ExportFormat::Png16,
        Some(ExportStretch::AsDisplayed),
        ExportSize::Original,
        90,
    );
    let result = prepared(&image, &settings, Some(&display)).unwrap();
    assert_eq!(result, displayed(&image, Some(&display)).unwrap());
    assert_ne!(result.pixels(), image.pixels());
}

#[test]
fn the_size_is_applied_before_anything_else() {
    let image = ImageBuffer::filled(100, 50, 3, 0.4).unwrap();
    let settings = ExportSettings::new(
        ExportFormat::Fits32,
        Some(ExportStretch::Linear),
        ExportSize::LongEdge(50),
        90,
    );
    let result = prepared(&image, &settings, None).unwrap();
    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (50, 25, 3)
    );
}

#[test]
fn a_size_of_zero_leaves_the_pixels_alone() {
    let image = ImageBuffer::filled(100, 50, 3, 0.4).unwrap();
    let settings = ExportSettings::new(
        ExportFormat::Fits32,
        Some(ExportStretch::Linear),
        ExportSize::LongEdge(0),
        90,
    );
    assert_eq!(prepared(&image, &settings, None).unwrap(), image);
}

/// A checkerboard of a dark and a bright level, which a resize averages and a stretch bends: the order shows.
fn checkerboard(channels: usize) -> ImageBuffer {
    let mut pixels = vec![0.0; 40 * 20 * channels];
    for channel in 0..channels {
        for y in 0..20 {
            for x in 0..40 {
                pixels[channel * 800 + y * 40 + x] = if (x + y) % 2 == 0 {
                    0.02 + 0.01 * channel as f32
                } else {
                    0.4
                };
            }
        }
    }
    ImageBuffer::new(40, 20, channels, pixels).unwrap()
}

#[test]
fn as_displayed_resizes_an_rgb_image_first_and_stretches_the_result() {
    let image = checkerboard(3);
    let display = stretch(&[(0.01, 0.2, 1.0), (0.01, 0.25, 1.0), (0.02, 0.3, 0.9)]);
    let settings = ExportSettings::new(
        ExportFormat::Png16,
        Some(ExportStretch::AsDisplayed),
        ExportSize::LongEdge(10),
        90,
    );

    let result = prepared(&image, &settings, Some(&display)).unwrap();

    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (10, 5, 3)
    );
    let resized_first = displayed(&resized(&image, 10).unwrap(), Some(&display)).unwrap();
    assert_eq!(result, resized_first);
    // Stretching first would average the bent values instead.
    let stretched_first = resized(&displayed(&image, Some(&display)).unwrap(), 10).unwrap();
    assert_ne!(result, stretched_first);
    assert!(
        result
            .pixels()
            .iter()
            .all(|value| (0.0..=1.0).contains(value))
    );
}

#[test]
fn a_bayer_mosaic_is_not_resized_but_is_still_stretched() {
    let mut mosaic = checkerboard(1);
    mosaic.metadata.bayer_pattern = Some(BayerPattern::Rggb);
    let display = stretch(&[(0.01, 0.2, 1.0)]);
    let settings = ExportSettings::new(
        ExportFormat::Png16,
        Some(ExportStretch::AsDisplayed),
        ExportSize::LongEdge(10),
        90,
    );

    let result = prepared(&mosaic, &settings, Some(&display)).unwrap();

    assert_eq!(
        (result.width(), result.height(), result.channel_count()),
        (40, 20, 1)
    );
    assert_eq!(result, displayed(&mosaic, Some(&display)).unwrap());
    assert_eq!(result.metadata.bayer_pattern, Some(BayerPattern::Rggb));
}

#[test]
fn srgb_encoding_matches_the_standard() {
    assert_eq!(srgb_encode(0.0), 0.0);
    assert_eq!(srgb_encode(1.0), 1.0);
    assert!((srgb_encode(0.5) - 0.735357).abs() < 1e-4);
    assert!((srgb_encode(0.002) - 0.02584).abs() < 1e-5);
}

#[test]
fn sixteen_bit_samples_are_encoded_clamped_and_interleaved() {
    let image = mono(5, 1, vec![0.0, 0.5, 1.0, 4.0, -2.0]);
    let samples = samples16(&image);
    assert_eq!(samples.len(), 5);
    assert_eq!(
        (samples[0], samples[2], samples[3], samples[4]),
        (0, 65535, 65535, 0)
    );
    assert!((i32::from(samples[1]) - 48191).abs() <= 1);

    assert_eq!(samples16(&mono(1, 1, vec![f32::NAN])), [0]);

    // Planar in, interleaved out: pixel 0 is (R0, G0, B0), pixel 1 is (R1, G1, B1).
    let rgb = ImageBuffer::new(2, 1, 3, vec![0.0, 1.0, 1.0, 0.0, 1.0, 1.0]).unwrap();
    assert_eq!(samples16(&rgb), [0, 65535, 65535, 65535, 0, 65535]);
}

#[test]
fn eight_bit_samples_are_encoded_and_rounded() {
    let samples = samples8(&mono(4, 1, vec![0.0, 0.5, 1.0, 0.002]));
    assert_eq!(samples.len(), 4);
    assert_eq!((samples[0], samples[2]), (0, 255));
    assert!((i32::from(samples[1]) - 188).abs() <= 1);
    assert_eq!(samples[3], 7);
}

#[test]
fn fitted_size_keeps_the_aspect_ratio_and_never_upscales() {
    use stack_io::export::fitted_size;
    assert_eq!(fitted_size(4000, 3000, 2048), (2048, 1536));
    assert_eq!(fitted_size(3000, 4000, 2048), (1536, 2048));
    assert_eq!(fitted_size(1000, 500, 2048), (1000, 500));
    assert_eq!(fitted_size(10000, 3, 100), (100, 1));
    assert_eq!(fitted_size(100, 100, 0), (100, 100));
}

// MARK: Round trips and estimates

fn sample_image(width: usize, height: usize, channels: usize) -> ImageBuffer {
    let pixels = (0..width * height * channels)
        .map(|index| (index % 97) as f32 / 50.0 - 0.2)
        .collect();
    let mut image = ImageBuffer::new(width, height, channels, pixels).unwrap();
    image.metadata.exposure_time = Some(180.0);
    image.metadata.filter = Some("Ha".to_string());
    image.metadata.date_obs = Some("2026-10-24T21:13:05".to_string());
    image
}

#[test]
fn a_linear_fits_export_reads_back_as_the_input() {
    let image = sample_image(17, 11, 3);
    let settings = ExportSettings::new(
        ExportFormat::Fits32,
        Some(ExportStretch::Linear),
        ExportSize::Original,
        90,
    );
    let result = prepared(&image, &settings, None).unwrap();
    let dir = TempDir::new();
    let path = dir.file("a.fits");

    FitsWriter.write(&result, &path).unwrap();
    let read = FitsReader.read(&path).unwrap();

    assert_eq!(read.pixels(), image.pixels());
    assert_eq!(
        (read.width(), read.height(), read.channel_count()),
        (17, 11, 3)
    );
}

#[test]
fn the_estimate_of_fits_and_xisf_is_exact() {
    let dir = TempDir::new();
    for (format, channels, size) in [
        (ExportFormat::Fits32, 1, ExportSize::Original),
        (ExportFormat::Fits32, 3, ExportSize::LongEdge(10)),
        (ExportFormat::Xisf32, 1, ExportSize::Original),
        (ExportFormat::Xisf32, 3, ExportSize::LongEdge(10)),
    ] {
        let image = sample_image(37, 23, channels);
        let settings = ExportSettings::new(format, Some(ExportStretch::Linear), size, 90);
        let result = prepared(&image, &settings, None).unwrap();
        let path = dir.file(&format!("e.{}", format.file_extension()));
        if format == ExportFormat::Fits32 {
            FitsWriter.write(&result, &path).unwrap();
        } else {
            XisfWriter.write(&result, &path).unwrap();
        }
        let written = std::fs::metadata(&path).unwrap().len() as usize;

        let estimate = estimate_size(&settings, 37, 23, channels, &image.metadata);

        assert!(estimate.is_exact);
        assert_eq!(estimate.bytes, written, "{format:?}");
    }
}

#[test]
fn compressed_formats_are_estimated_roughly_and_grow_with_quality() {
    let metadata = ImageMetadata::default();
    let mut low = ExportSettings::new(ExportFormat::Jpeg8, None, ExportSize::Original, 90);
    low.set_jpeg_quality(50);
    let mut high = low;
    high.set_jpeg_quality(95);
    let low_estimate = estimate_size(&low, 2000, 1000, 3, &metadata);
    let high_estimate = estimate_size(&high, 2000, 1000, 3, &metadata);
    assert!(!low_estimate.is_exact && !high_estimate.is_exact);
    assert!(low_estimate.bytes > 0 && high_estimate.bytes > low_estimate.bytes);
    // Never more than the uncompressed 8-bit data.
    assert!(high_estimate.bytes < 2000 * 1000 * 3);

    let png = estimate_size(
        &ExportSettings::of(ExportFormat::Png16),
        2000,
        1000,
        3,
        &metadata,
    );
    assert!(!png.is_exact && png.bytes > 0 && png.bytes <= 2000 * 1000 * 6);
}

#[test]
fn a_size_of_zero_estimates_the_original_size() {
    let metadata = ImageMetadata::default();
    for format in [
        ExportFormat::Fits32,
        ExportFormat::Tiff16,
        ExportFormat::Jpeg8,
    ] {
        let original = estimate_size(
            &ExportSettings::new(format, None, ExportSize::Original, 90),
            4000,
            3000,
            3,
            &metadata,
        );
        let zero = estimate_size(
            &ExportSettings::new(format, None, ExportSize::LongEdge(0), 90),
            4000,
            3000,
            3,
            &metadata,
        );
        assert_eq!(zero, original, "{format:?}");
    }
}

#[test]
fn the_estimate_follows_the_output_size() {
    let metadata = ImageMetadata::default();
    let full = estimate_size(
        &ExportSettings::of(ExportFormat::Fits32),
        4000,
        3000,
        1,
        &metadata,
    );
    let half = estimate_size(
        &ExportSettings::new(ExportFormat::Fits32, None, ExportSize::LongEdge(2000), 90),
        4000,
        3000,
        1,
        &metadata,
    );
    assert!(full.bytes > 3 * half.bytes && full.bytes < 5 * half.bytes);
}

#[test]
fn a_resize_averages_before_it_resamples() {
    // One bright pixel in every box of 4 x 4: the average of a box is 1/16, a plain bilinear pick would miss the pixel.
    let mut pixels = vec![0.0; 40 * 20];
    for y in 0..20 {
        for x in 0..40 {
            pixels[y * 40 + x] = if x % 4 == 0 && y % 4 == 0 { 1.0 } else { 0.0 };
        }
    }
    let image = mono(40, 20, pixels);
    let result = resized(&image, 10).unwrap();
    assert_eq!((result.width(), result.height()), (10, 5));
    assert!(
        result
            .pixels()
            .iter()
            .all(|value| (value - 0.0625).abs() < 1e-6)
    );

    // 300 x 200 to 128: a factor of 2 first (150 x 100), then the exact size by interpolation.
    let gradient = mono(
        300,
        200,
        (0..300 * 200).map(|i| (i % 300) as f32 / 300.0).collect(),
    );
    let result = resized(&gradient, 128).unwrap();
    assert_eq!((result.width(), result.height()), (128, 85));
    assert!(result.pixels()[0] < 0.01 && result.pixels()[127] > 0.98);
}
