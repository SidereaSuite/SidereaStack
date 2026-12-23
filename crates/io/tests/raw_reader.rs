//! Port of `LibRawReaderTests` (the cases that need a file) and the registry and development tests of SIDEREA-241.
//! The Nikon D40 fixture is CC0 and committed with the Swift tests, so these always run; the camera files of Philipp
//! are read only where `SIDEREA_RAW_TEST_DIR` names a folder (the test skips itself otherwise).

mod common;

use std::path::Path;

use common::TempDir;
use common::raw::{camera_files, find_raw_files, nikon_fixture};
use stack_core::BayerPattern;
use stack_io::{
    FitsReader, FitsWriter, ImageFileError, ImageFormatRegistry, ImageReader, ImageWriter,
    LibRawReader,
};

#[test]
fn reads_the_undebayered_visible_area_with_bayer_pattern_and_capture_data() {
    let image = LibRawReader.read(&nikon_fixture()).unwrap();
    assert_eq!(image.channel_count(), 1);
    assert_eq!((image.width(), image.height()), (3039, 2014));
    assert_eq!(image.metadata.bayer_pattern, Some(BayerPattern::Bggr));
    assert_eq!(image.metadata.frame_type, None);

    // Capture data of the fixture, cross-checked against the EXIF values macOS reports for the file. DATE-OBS is the
    // camera clock, 11:50:21, on every machine.
    assert_eq!(image.metadata.exposure_time, Some(0.0125));
    assert_eq!(image.metadata.iso, Some(200.0));
    assert!(!image.metadata.header_cards.contains_key("ISOSPEED"));
    assert_eq!(
        image.metadata.date_obs.as_deref(),
        Some("2019-12-25T11:50:21")
    );
    assert_eq!(
        image
            .metadata
            .header_cards
            .get("INSTRUME")
            .map(String::as_str),
        Some("'Nikon D40'")
    );
    assert_eq!(image.metadata.focal_length, Some(30.0));
}

#[test]
fn the_focal_length_of_a_file_survives_the_conversion_to_fits() {
    // The Stack step converts RAW frames to FITS first; FOCALLEN is what carries the lens on from there.
    let image = LibRawReader.read(&nikon_fixture()).unwrap();
    let folder = TempDir::new();
    let fits = folder.file("focal.fits");
    FitsWriter.write(&image, &fits).unwrap();
    let back = FitsReader.read(&fits).unwrap();
    assert_eq!(back.metadata.focal_length, Some(30.0));
}

#[test]
fn reads_a_file_under_a_non_ascii_path() {
    let folder = TempDir::new();
    let subfolder = folder.file("Jörg Σίδερα");
    std::fs::create_dir(&subfolder).unwrap();
    let copy = subfolder.join("Äpfel.nef");
    std::fs::copy(nikon_fixture(), &copy).unwrap();
    let image = LibRawReader.read(&copy).unwrap();
    assert!(image.width() > 0);
    assert!(image.metadata.bayer_pattern.is_some());
}

#[test]
fn normalizes_fixed_pixels_of_the_bayer_cell_against_black_and_white() {
    let image = LibRawReader.read(&nikon_fixture()).unwrap();
    let width = image.width();
    // The corner of the cell as raw numbers of the D40 (black 0, white 4095), found with LibRaw's own C API in the Swift
    // test; a wrong offset into the bitmap shows up here as another number.
    let raw = [1779.0_f32, 2152.0, 2185.0, 937.0];
    let corner = [
        image.pixels()[0],
        image.pixels()[1],
        image.pixels()[width],
        image.pixels()[width + 1],
    ];
    for (value, raw) in corner.iter().zip(raw) {
        assert_eq!(*value, raw / 4095.0);
    }
    let cards = &image.metadata.header_cards;
    assert_eq!(cards.get("BLACKLVL").map(String::as_str), Some("0"));
    assert_eq!(cards.get("WHITELVL").map(String::as_str), Some("4095"));
}

#[test]
fn info_matches_the_read_image_without_decoding_pixels() {
    let info = LibRawReader.read_info(&nikon_fixture()).unwrap();
    let image = LibRawReader.read(&nikon_fixture()).unwrap();
    assert_eq!((info.width, info.height), (image.width(), image.height()));
    assert_eq!(info.channel_count, 1);
    assert_eq!(info.metadata.bayer_pattern, image.metadata.bayer_pattern);
    assert_eq!(info.metadata.exposure_time, image.metadata.exposure_time);
    assert_eq!(info.metadata.date_obs, image.metadata.date_obs);
}

#[test]
fn rejects_files_libraw_does_not_know_as_unsupported_format() {
    // Long enough for LibRaw to look at it and find no camera format in it.
    let folder = TempDir::new();
    let path = folder.write(
        "not-a-raw.nef",
        "this is not a camera file. ".repeat(200).as_bytes(),
    );
    let read = LibRawReader.read(&path);
    let info = LibRawReader.read_info(&path);
    let expected = ImageFileError::unsupported("Not a RAW file, or a camera LibRaw does not know");
    assert_eq!(read.unwrap_err(), expected);
    assert_eq!(info.unwrap_err(), expected);
}

#[test]
fn reports_a_truncated_file_as_corrupt() {
    let folder = TempDir::new();
    let path = folder.write("truncated.nef", b"abc");
    let result = LibRawReader.read(&path);
    assert_eq!(
        result.unwrap_err(),
        ImageFileError::corrupt("The file ends too early or cannot be read")
    );
}

#[test]
fn a_file_that_does_not_exist_is_an_error_not_a_panic() {
    assert!(
        LibRawReader
            .read(Path::new("/nonexistent/folder/frame.cr2"))
            .is_err()
    );
}

#[test]
fn the_raw_sensor_registry_reads_fits_xisf_and_camera_raw() {
    let registry = ImageFormatRegistry::raw_sensor();
    for name in ["/a.CR2", "/a.nef", "/a.arw", "/a.dng", "/a.fits", "/a.xisf"] {
        assert!(registry.reader_for(Path::new(name)).is_some(), "{name}");
    }
    assert!(registry.reader_for(Path::new("/a.tif")).is_none());
    // RAW is only read; the writers are those of the portable registry.
    assert_eq!(
        registry.writable_extensions(),
        ImageFormatRegistry::portable().writable_extensions()
    );
    let image = registry
        .reader_for(&nikon_fixture())
        .expect("a reader for the NEF")
        .read(&nikon_fixture())
        .unwrap();
    assert_eq!(image.channel_count(), 1);
}

#[test]
fn the_developed_image_is_rgb_of_the_same_size_and_white_balanced() {
    let mosaic = LibRawReader.read(&nikon_fixture()).unwrap();
    let developed = LibRawReader.read_developed(&nikon_fixture()).unwrap();
    assert_eq!(developed.channel_count(), 3);
    assert_eq!(
        (developed.width(), developed.height()),
        (mosaic.width(), mosaic.height())
    );
    // No mosaic any more, the capture data stays.
    assert_eq!(developed.metadata.bayer_pattern, None);
    assert_eq!(developed.metadata.iso, Some(200.0));
    assert!(developed.pixels().iter().all(|value| value.is_finite()));

    // The mean of each channel of a daylight scene is of the same order after white balance and color matrix; without
    // them red and blue sit far below green on a DSLR.
    let per_channel = developed.pixels_per_channel();
    let means: Vec<f64> = developed
        .pixels()
        .chunks(per_channel)
        .map(|plane| plane.iter().map(|&v| f64::from(v)).sum::<f64>() / per_channel as f64)
        .collect();
    let (lowest, highest) = means.iter().fold((f64::MAX, f64::MIN), |(low, high), &m| {
        (low.min(m), high.max(m))
    });
    assert!(
        lowest > 0.0 && highest / lowest < 3.0,
        "channel means {means:?}"
    );
}

/// Philipp's camera files: the first few Canon CR2 frames decode to Bayer mosaics with capture data.
#[test]
fn reads_real_camera_files_where_they_are_available() {
    let Some(folder) = camera_files() else {
        eprintln!("SIDEREA_RAW_TEST_DIR is not set: skipped");
        return;
    };
    let files = find_raw_files(&folder, 3);
    assert!(!files.is_empty(), "no RAW files below {}", folder.display());
    for file in files {
        let image = LibRawReader
            .read(&file)
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        assert_eq!(image.channel_count(), 1, "{}", file.display());
        assert!(image.metadata.bayer_pattern.is_some(), "{}", file.display());
        assert!(image.metadata.iso.is_some(), "{}", file.display());
        assert!(image.metadata.exposure_time.is_some(), "{}", file.display());
        assert!(image.metadata.date_obs.is_some(), "{}", file.display());
        // Normalized to (raw - black) / (white - black): the bulk of a frame lies between 0 and 1.
        let inside = image
            .pixels()
            .iter()
            .filter(|&&v| (-0.1..=1.1).contains(&v))
            .count();
        assert!(
            inside * 100 > image.pixels().len() * 99,
            "{}",
            file.display()
        );
        let developed = LibRawReader.read_developed(&file).unwrap();
        assert_eq!(developed.channel_count(), 3);
    }
}
