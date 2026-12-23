//! Which files an image window opens (SIDEREA-265): FITS and XISF, TIFF, PNG, JPEG and camera RAW, the last developed or as
//! undeveloped sensor data (Swift: `ImageFormatRegistry.apple` and Open Raw Sensor Data). The decoders are tested in `stack-io`;
//! these tests check that the windows, the drop, the edit projects and the GraXpert hand-off use the registry that holds them.

use std::path::{Path, PathBuf};

use stack_app_lib::documents::Documents;
use stack_core::ImageBuffer;
use stack_io::ImageFormatRegistry;
use stack_session::ExternalToolHandoff;

/// The CC0 Nikon D40 file the Swift tests and the `stack-io` tests use: 3039 × 2014 visible pixels.
fn nikon_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/raw/nikon-d40.nef")
}

/// A file of the image formats the `stack-io` tests committed (TIFF, PNG and JPEG written by ImageIO).
fn raster_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/io/tests/data/imageio")
        .join(name)
}

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-formats-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn tiff_png_and_jpeg_files_open_in_a_window() {
    let documents = Documents::new().unwrap();
    for (name, channels) in [
        ("mono-f32.tif", 1),
        ("rgb-f32.tif", 3),
        ("mono-f32.png", 1),
        ("rgb-f32.png", 3),
        ("e-rgb8.jpg", 3),
    ] {
        let opened = documents
            .open(&raster_fixture(name))
            .unwrap_or_else(|error| panic!("{name} does not open: {error}"));
        assert_eq!(opened.document.channels, channels, "{name}");
        assert!(opened.document.width > 0 && opened.document.height > 0);
    }
    assert_eq!(documents.len(), 5);
}

#[test]
fn the_open_dialog_and_the_drop_know_every_format() {
    let documents = Documents::new().unwrap();
    let extensions = documents.readable_extensions();
    for extension in [
        "fits", "fit", "xisf", "tif", "tiff", "png", "jpg", "jpeg", "nef", "cr2", "dng",
    ] {
        assert!(extensions.contains(&extension), "{extension} is missing");
    }
    let dropped = documents.classify_drop(&[
        nikon_fixture().to_string_lossy().into_owned(),
        raster_fixture("rgb-f32.tif").to_string_lossy().into_owned(),
    ]);
    assert_eq!(dropped.len(), 2);
    assert!(dropped.iter().all(|item| item.kind == "image"));
}

#[test]
fn a_camera_raw_file_opens_developed_as_rgb() {
    let documents = Documents::new().unwrap();
    let opened = documents.open(&nikon_fixture()).unwrap();
    assert_eq!(opened.document.channels, 3);
    assert_eq!(
        (opened.document.width, opened.document.height),
        (3039, 2014)
    );
}

#[test]
fn a_camera_raw_file_opens_as_the_undeveloped_sensor_mosaic() {
    let documents = Documents::new().unwrap();
    let opened = documents.open_raw_sensor(&nikon_fixture()).unwrap();
    assert_eq!(opened.document.channels, 1);
    assert_eq!(
        (opened.document.width, opened.document.height),
        (3039, 2014)
    );
}

#[test]
fn only_camera_raw_files_open_as_sensor_data() {
    let documents = Documents::new().unwrap();
    let error = documents
        .open_raw_sensor(&raster_fixture("rgb-f32.tif"))
        .err()
        .expect("a TIFF file is not sensor data");
    assert!(!error.to_string().is_empty());
    assert_eq!(documents.len(), 0);
    let extensions = documents.raw_sensor_extensions();
    assert!(extensions.contains(&"nef") && extensions.contains(&"dng"));
    assert!(!extensions.contains(&"fits") && !extensions.contains(&"tif"));
}

#[test]
fn an_edit_project_of_sensor_data_reads_the_file_as_sensor_data_again() {
    let documents = Documents::new().unwrap();
    let opened = documents.open_raw_sensor(&nikon_fixture()).unwrap();
    let package = folder("project").join("raw.sidereaedit");
    let id = opened.id.parse().unwrap();
    documents.save_edit_project(id, &package, None).unwrap();

    let (restored, failure) = documents.open_edit_project(&package, None).unwrap();
    assert_eq!(failure, None);
    assert_eq!(restored.document.channels, 1);
}

#[test]
fn an_edit_project_of_a_developed_raw_file_reads_it_developed_again() {
    let documents = Documents::new().unwrap();
    let opened = documents.open(&nikon_fixture()).unwrap();
    let package = folder("developed").join("raw.sidereaedit");
    documents
        .save_edit_project(opened.id.parse().unwrap(), &package, None)
        .unwrap();

    let (restored, _) = documents.open_edit_project(&package, None).unwrap();
    assert_eq!(restored.document.channels, 3);
}

#[test]
fn a_graxpert_result_as_tiff_is_adopted() {
    let directory = folder("graxpert");
    let original = ImageBuffer::new(8, 6, 1, vec![0.25; 48]).unwrap();
    let result = ImageBuffer::new(8, 6, 1, vec![0.5; 48]).unwrap();
    let file = directory.join("M31_GraXpert.tif");
    ImageFormatRegistry::standard()
        .writer_for(&file)
        .unwrap()
        .write(&result, &file)
        .unwrap();

    let documents = Documents::new().unwrap();
    let adopted = ExternalToolHandoff::graxpert(&directory)
        .adopt(&file, &original, documents.formats())
        .unwrap_or_else(|error| panic!("the TIFF is not adopted: {error}"));
    assert_eq!((adopted.width(), adopted.height()), (8, 6));
}
