//! Port of `ImageSpoolTests`.

mod common;

use common::*;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::ImageSpool;

#[test]
fn load_returns_the_stored_image_unclamped() {
    let dir = TempDir::new();
    let spool = ImageSpool::new(dir.file("spool"));
    let image = ImageBuffer::new(2, 2, 1, vec![-0.5, 0.25, 1.5, 0.75]).unwrap();

    let loaded = spool.load(&spool.store(&image).unwrap()).unwrap();

    assert_eq!(loaded.pixels(), image.pixels());
}

/// Undo makes the loaded image the current one again, so planes, NaN and metadata have to survive the trip.
#[test]
fn load_keeps_rgb_planes_nan_and_metadata() {
    let dir = TempDir::new();
    let spool = ImageSpool::new(dir.file("spool"));
    let mut metadata = ImageMetadata {
        bayer_pattern: Some(BayerPattern::Gbrg),
        exposure_time: Some(180.0),
        frame_type: Some(FrameType::Light),
        gain: Some(120.0),
        sensor_temperature: Some(-10.0),
        filter: Some("Ha".to_string()),
        date_obs: Some("2026-10-24T21:13:05.123".to_string()),
        ..ImageMetadata::default()
    };
    metadata
        .header_cards
        .insert("TELESCOP".to_string(), "'M31     '".to_string());
    // Three planes with different values, one pixel NaN (no data after alignment).
    let pixels = vec![
        0.1,
        f32::NAN,
        0.3,
        0.4,
        1.5,
        0.6,
        0.7,
        0.8,
        -0.2,
        0.9,
        1.0,
        0.0,
    ];
    let image = ImageBuffer::new(2, 2, 3, pixels.clone())
        .unwrap()
        .with_metadata(metadata.clone());

    let loaded = spool.load(&spool.store(&image).unwrap()).unwrap();

    assert_eq!(
        (loaded.width(), loaded.height(), loaded.channel_count()),
        (2, 2, 3)
    );
    assert!(loaded.pixels()[1].is_nan());
    assert!(
        loaded
            .pixels()
            .iter()
            .zip(&pixels)
            .all(|(a, b)| if a.is_nan() { b.is_nan() } else { a == b })
    );
    assert_eq!(loaded.metadata, metadata);
}

#[test]
fn discard_removes_only_that_image() {
    let dir = TempDir::new();
    let spool = ImageSpool::new(dir.file("spool"));
    let image = ImageBuffer::new(1, 1, 1, vec![0.5]).unwrap();
    let first = spool.store(&image).unwrap();
    let second = spool.store(&image).unwrap();

    spool.discard(&first);

    assert!(spool.load(&first).is_err());
    assert_eq!(spool.load(&second).unwrap().pixels(), [0.5]);
}

#[test]
fn remove_all_deletes_the_directory() {
    let dir = TempDir::new();
    let spool = ImageSpool::new(dir.file("spool"));
    spool
        .store(&ImageBuffer::new(1, 1, 1, vec![0.5]).unwrap())
        .unwrap();

    spool.remove_all();

    assert!(!spool.directory().exists());
}

#[test]
fn tickets_are_distinct_even_for_the_same_image() {
    let dir = TempDir::new();
    let spool = ImageSpool::new(dir.file("spool"));
    let image = ImageBuffer::new(1, 1, 1, vec![0.5]).unwrap();
    let tickets: Vec<_> = (0..20).map(|_| spool.store(&image).unwrap()).collect();
    let distinct: std::collections::HashSet<_> = tickets.iter().collect();
    assert_eq!(distinct.len(), 20);
}
