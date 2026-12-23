//! Port of `FITSRegionReaderTests`: a downsampled picture, a region and a sample of a FITS file read band by band.

mod common;

use common::*;
use stack_core::ImageBuffer;
use stack_io::{FitsReader, FitsWriter, ImageReader, ImageWriter};

/// A 53 x 301 image (taller than two bands) with a different value at every pixel of every channel.
fn write_fixture(dir: &TempDir, channels: usize) -> (std::path::PathBuf, ImageBuffer) {
    let (width, height) = (53, 301);
    let mut pixels = vec![0.0_f32; width * height * channels];
    for channel in 0..channels {
        for y in 0..height {
            for x in 0..width {
                pixels[channel * width * height + y * width + x] =
                    ((x * 7 + y * 13 + channel * 29) % 251) as f32 / 251.0;
            }
        }
    }
    let image = ImageBuffer::new(width, height, channels, pixels).unwrap();
    let path = dir.file("region.fits");
    FitsWriter.write(&image, &path).unwrap();
    (path, image)
}

/// The `width` x `height` pixels whose top-left corner is at (`x`, `y`), in every channel (Swift: `cropped`).
fn crop(image: &ImageBuffer, x: usize, y: usize, width: usize, height: usize) -> ImageBuffer {
    let mut pixels = Vec::new();
    for channel in 0..image.channel_count() {
        let plane = image.channel(channel).unwrap();
        for row in y..y + height {
            let start = row * image.width() + x;
            pixels.extend_from_slice(&plane[start..start + width]);
        }
    }
    ImageBuffer::new(width, height, image.channel_count(), pixels).unwrap()
}

#[test]
fn a_downsampled_read_equals_downsampling_the_whole_image() {
    let dir = TempDir::new();
    let (path, _) = write_fixture(&dir, 3);
    // (max dimension, expected width, expected height): the factor is the smallest whole one that fits.
    for (max_dimension, width, height) in
        [(301, 53, 301), (150, 18, 101), (100, 14, 76), (64, 11, 61)]
    {
        let streamed = FitsReader.read_downsampled(max_dimension, &path).unwrap();
        let whole = FitsReader
            .read(&path)
            .unwrap()
            .downsampled(max_dimension)
            .unwrap();
        assert_eq!(
            (whole.width(), whole.height()),
            (width, height),
            "max dimension {max_dimension}"
        );
        assert_eq!(
            (streamed.width(), streamed.height()),
            (width, height),
            "max dimension {max_dimension}"
        );
        assert_eq!(
            streamed.pixels(),
            whole.pixels(),
            "max dimension {max_dimension}"
        );
    }
}

#[test]
fn mono_images_work() {
    let dir = TempDir::new();
    let (path, _) = write_fixture(&dir, 1);
    let streamed = FitsReader.read_downsampled(100, &path).unwrap();
    let whole = FitsReader.read(&path).unwrap().downsampled(100).unwrap();
    assert_eq!(streamed.channel_count(), 1);
    assert_eq!((streamed.width(), streamed.height()), (14, 76));
    assert_eq!(streamed.pixels(), whole.pixels());
}

#[test]
fn a_region_is_the_matching_part_of_the_downsampled_image() {
    let dir = TempDir::new();
    let (path, _) = write_fixture(&dir, 3);
    let region = FitsReader.read_region(10, 130, 30, 140, 3, &path).unwrap();
    // Widened to multiples of 3 from the corner: x 9..<42, y 129..<270.
    assert_eq!((region.x, region.y, region.factor), (9, 129, 3));
    assert_eq!((region.image.width(), region.image.height()), (11, 47));
    let whole = FitsReader.read(&path).unwrap().downsampled_by(3).unwrap();
    let expected = crop(&whole, 3, 43, 11, 47);
    assert_eq!(region.image.pixels(), expected.pixels());
    assert_eq!(region.covered_width(), 33);
}

#[test]
fn a_region_at_the_edge_keeps_the_last_partial_box() {
    let dir = TempDir::new();
    let (path, _) = write_fixture(&dir, 3);
    let region = FitsReader.read_region(40, 250, 500, 500, 4, &path).unwrap();
    let full = FitsReader.read(&path).unwrap().downsampled_by(4).unwrap();
    let expected = crop(&full, 10, 62, full.width() - 10, full.height() - 62);
    assert_eq!(
        (region.image.width(), region.image.height()),
        (expected.width(), expected.height())
    );
    assert_eq!(region.image.pixels(), expected.pixels());
}

#[test]
fn a_factor_of_one_returns_the_region_unchanged() {
    let dir = TempDir::new();
    let (path, image) = write_fixture(&dir, 3);
    let region = FitsReader.read_region(5, 120, 20, 100, 1, &path).unwrap();
    let expected = crop(&image, 5, 120, 20, 100);
    assert_eq!(region.image.pixels(), expected.pixels());
}

#[test]
fn a_sample_holds_every_stride_th_pixel_unchanged() {
    let dir = TempDir::new();
    let (path, image) = write_fixture(&dir, 3);
    let sample = FitsReader.read_sample(4, &path).unwrap();
    assert_eq!((sample.width(), sample.height()), (14, 76));
    for channel in 0..3 {
        for (sy, y) in (0..image.height()).step_by(4).enumerate() {
            for (sx, x) in (0..image.width()).step_by(4).enumerate() {
                assert_eq!(
                    sample.pixels()
                        [channel * sample.pixels_per_channel() + sy * sample.width() + sx],
                    image.pixels()[channel * image.pixels_per_channel() + y * image.width() + x],
                    "channel {channel} sample ({sx}, {sy})"
                );
            }
        }
    }
}

#[test]
fn the_region_keeps_the_metadata_and_follows_the_world_coordinates_only_for_the_whole_image() {
    use stack_core::wcs::{Matrix, PixelPoint, Wcs};
    use stack_core::{ImageMetadata, SkyCoordinate};
    let dir = TempDir::new();
    let metadata = ImageMetadata {
        exposure_time: Some(30.0),
        wcs: Some(Wcs {
            crval: SkyCoordinate::new(10.0, 20.0),
            crpix: PixelPoint { x: 20.0, y: 30.0 },
            cd: Matrix {
                m11: -0.001,
                m12: 0.0,
                m21: 0.0,
                m22: -0.001,
            },
            sip: None,
        }),
        ..ImageMetadata::default()
    };
    let image = ImageBuffer::filled(40, 60, 1, 0.25)
        .unwrap()
        .with_metadata(metadata.clone());
    let path = dir.file("wcs.fits");
    FitsWriter.write(&image, &path).unwrap();
    let full = FitsReader.read(&path).unwrap();

    let whole = FitsReader.read_region(0, 0, 40, 60, 2, &path).unwrap();
    assert_eq!(whole.image.metadata.exposure_time, Some(30.0));
    assert_eq!(
        whole.image.metadata.wcs,
        full.metadata.wcs.as_ref().unwrap().binned(2)
    );
    assert!(whole.image.metadata.wcs.is_some());

    let part = FitsReader.read_region(4, 4, 20, 20, 2, &path).unwrap();
    assert_eq!(part.image.metadata.exposure_time, Some(30.0));
    assert!(part.image.metadata.wcs.is_none());

    // A factor of 1 over the whole image is the image itself.
    let same = FitsReader.read_region(0, 0, 40, 60, 1, &path).unwrap();
    assert_eq!(same.image.metadata.wcs, full.metadata.wcs);
}

#[test]
fn refuses_a_zero_factor_a_zero_dimension_and_a_zero_stride() {
    let dir = TempDir::new();
    let (path, _) = write_fixture(&dir, 1);
    assert!(FitsReader.read_region(0, 0, 10, 10, 0, &path).is_err());
    assert!(FitsReader.read_downsampled(0, &path).is_err());
    assert!(FitsReader.read_sample(0, &path).is_err());
}
