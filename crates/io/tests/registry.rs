//! Port of `ImageFormatRegistryTests`: the portable registry picks the FITS reader and writer by the lowercase extension.

mod common;

use std::path::Path;

use common::*;
use stack_core::ImageBuffer;
use stack_io::{ImageFileError, ImageFormatRegistry};

#[test]
fn the_portable_registry_reads_fits_ignoring_case() {
    let registry = ImageFormatRegistry::portable();
    for name in ["/m42.FITS", "/m42.fits", "/m42.fit", "/m42.FTS", "/m42.Fit"] {
        assert!(registry.reader_for(Path::new(name)).is_some(), "{name}");
    }
    assert!(registry.reader_for(Path::new("/m42.xyz")).is_none());
    assert!(registry.reader_for(Path::new("/m42")).is_none());
}

#[test]
fn the_portable_registry_writes_fits_ignoring_case() {
    let registry = ImageFormatRegistry::portable();
    for name in ["/out.fits", "/out.fit", "/out.fts", "/out.FIT", "/out.FITS"] {
        assert!(registry.writer_for(Path::new(name)).is_some(), "{name}");
    }
    assert!(registry.writer_for(Path::new("/out.xyz")).is_none());
    // The portable registry holds FITS and XISF (the Swift one does, too).
    assert_eq!(
        registry.writable_extensions(),
        ["fit", "fits", "fts", "xisf"]
    );
    assert_eq!(
        registry.readable_extensions(),
        ["fit", "fits", "fts", "xisf"]
    );
}

#[test]
fn a_file_goes_through_the_registry_and_comes_back() {
    let registry = ImageFormatRegistry::portable();
    let dir = TempDir::new();
    let path = dir.file("frame.FITS");
    let image = ImageBuffer::new(2, 2, 1, vec![0.1, 0.2, 0.3, 0.4]).unwrap();

    registry
        .writer_for(&path)
        .unwrap()
        .write(&image, &path)
        .unwrap();
    let loaded = registry.reader_for(&path).unwrap().read(&path).unwrap();

    assert_eq!(loaded, image);
}

#[test]
fn a_missing_file_is_a_read_error_naming_the_file() {
    let dir = TempDir::new();
    let path = dir.file("missing.fits");
    let registry = ImageFormatRegistry::portable();

    match registry.reader_for(&path).unwrap().read(&path) {
        Err(ImageFileError::ReadFailed { file, reason }) => {
            assert_eq!(file, "missing.fits");
            assert!(!reason.is_empty());
        }
        other => panic!("expected ReadFailed, got {other:?}"),
    }
}
