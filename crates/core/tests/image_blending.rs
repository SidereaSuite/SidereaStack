//! Port of `ImageBlendingTests` (SidereaCoreTests/ImageBlendingTests.swift).

use stack_core::{ImageBuffer, ImageError, ImageMetadata};

fn mono(pixels: &[f32]) -> ImageBuffer {
    ImageBuffer::new(pixels.len(), 1, 1, pixels.to_vec()).unwrap()
}

fn rgb(pixels: &[(f32, f32, f32)]) -> ImageBuffer {
    let count = pixels.len();
    let mut values = vec![0.0; count * 3];
    for (index, pixel) in pixels.iter().enumerate() {
        values[index] = pixel.0;
        values[count + index] = pixel.1;
        values[2 * count + index] = pixel.2;
    }
    ImageBuffer::new(count, 1, 3, values).unwrap()
}

fn luminance(image: &ImageBuffer, index: usize) -> f32 {
    let count = image.pixels_per_channel();
    let weights = ImageBuffer::LUMINANCE_WEIGHTS;
    weights.0 * image.pixels()[index]
        + weights.1 * image.pixels()[count + index]
        + weights.2 * image.pixels()[2 * count + index]
}

// Mix

#[test]
fn mix_blends_linearly() {
    let result = mono(&[0.2, 0.8]).mixed(&mono(&[0.6, 0.0]), 0.25).unwrap();
    assert!((result.pixels()[0] - 0.3).abs() < 1e-6);
    assert!((result.pixels()[1] - 0.6).abs() < 1e-6);
}

#[test]
fn mix_with_amount_zero_is_the_image_itself_and_one_is_the_other() {
    let a = mono(&[0.2, f32::NAN]);
    let b = mono(&[0.6, 0.5]);
    assert_eq!(a.mixed(&b, 0.0).unwrap().pixels()[0], 0.2);
    assert!(a.mixed(&b, 0.0).unwrap().pixels()[1].is_nan());
    assert_eq!(a.mixed(&b, 1.0).unwrap().pixels()[0], 0.6);
}

#[test]
fn mix_leaves_a_sample_that_is_nan_in_either_image_as_it_is_in_the_first() {
    let a = mono(&[f32::NAN, 0.4, 0.4]);
    let b = mono(&[0.8, f32::NAN, 0.8]);
    let result = a.mixed(&b, 0.5).unwrap();
    assert!(result.pixels()[0].is_nan());
    assert_eq!(result.pixels()[1], 0.4);
    assert!((result.pixels()[2] - 0.6).abs() < 1e-6);
}

#[test]
fn mix_keeps_the_metadata_of_the_first_image() {
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        filter: Some("DB".into()),
        ..ImageMetadata::default()
    };
    let a = mono(&[0.1]).with_metadata(metadata.clone());
    let b = mono(&[0.9]).with_metadata(ImageMetadata {
        filter: Some("CL".into()),
        ..ImageMetadata::default()
    });
    assert_eq!(a.mixed(&b, 0.5).unwrap().metadata, metadata);
}

#[test]
fn mix_refuses_images_of_another_layout() {
    assert_eq!(
        mono(&[0.1, 0.2]).mixed(&mono(&[0.1]), 0.5),
        Err(ImageError::LayoutMismatch)
    );
}

// Luminance replacement

#[test]
fn full_strength_gives_the_luminance_of_the_other_image_and_keeps_the_color_ratios() {
    let color = rgb(&[(0.4, 0.2, 0.1), (0.1, 0.3, 0.6)]);
    let source = rgb(&[(0.5, 0.5, 0.5), (0.2, 0.2, 0.2)]);
    let result = color.replacing_luminance(&source, 1.0).unwrap();
    for index in 0..2 {
        assert!((luminance(&result, index) - luminance(&source, index)).abs() < 1e-5);
    }
    let count = color.pixels_per_channel();
    for index in 0..2 {
        // R/G and G/B are the pixel's chromaticity: unchanged by scaling all channels together.
        let ratios = |image: &ImageBuffer| {
            let p = image.pixels();
            (
                p[index] / p[count + index],
                p[count + index] / p[2 * count + index],
            )
        };
        let (before, after) = (ratios(&color), ratios(&result));
        assert!((before.0 - after.0).abs() < 1e-4);
        assert!((before.1 - after.1).abs() < 1e-4);
    }
}

#[test]
fn strength_zero_leaves_the_image_untouched() {
    let color = rgb(&[(0.4, 0.2, 0.1), (f32::NAN, 0.3, 0.6)]);
    let source = rgb(&[(0.9, 0.9, 0.9), (0.9, 0.9, 0.9)]);
    let result = color.replacing_luminance(&source, 0.0).unwrap();
    assert_eq!(result.pixels()[0], 0.4);
    assert!(result.pixels()[1].is_nan());
    assert_eq!(result.pixels().len(), color.pixels().len());
}

#[test]
fn half_strength_lands_halfway_between_the_two_luminances() {
    let color = rgb(&[(0.4, 0.2, 0.1)]);
    let source = rgb(&[(0.8, 0.8, 0.8)]);
    let result = color.replacing_luminance(&source, 0.5).unwrap();
    let expected = (luminance(&color, 0) + luminance(&source, 0)) / 2.0;
    assert!((luminance(&result, 0) - expected).abs() < 1e-5);
}

#[test]
fn a_pixel_without_color_turns_into_the_gray_of_the_scaled_luminance() {
    // The color image is black here, so there is no color to scale; the source's luminance shows up as gray.
    let result = rgb(&[(0.0, 0.0, 0.0)])
        .replacing_luminance(&rgb(&[(0.5, 0.5, 0.5)]), 0.5)
        .unwrap();
    for channel in 0..3 {
        assert!((result.pixels()[channel] - 0.25).abs() < 1e-5);
    }
}

#[test]
fn a_nan_in_either_image_leaves_the_pixel_as_it_is() {
    let color = rgb(&[(0.4, 0.2, 0.1), (0.4, 0.2, 0.1)]);
    let source = rgb(&[(f32::NAN, 0.5, 0.5), (0.5, 0.5, 0.5)]);
    let mut with_hole = color.clone();
    with_hole.pixels_mut()[1] = f32::NAN; // pixel 1, red
    let result = with_hole.replacing_luminance(&source, 1.0).unwrap();
    let count = color.pixels_per_channel();
    let p = result.pixels();
    assert!(p[0] == 0.4 && p[count] == 0.2 && p[2 * count] == 0.1);
    assert!(p[1].is_nan());
    assert_eq!(p[count + 1], 0.2);
}

#[test]
fn luminance_replacement_keeps_the_metadata_of_the_color_image() {
    let metadata = ImageMetadata {
        exposure_time: Some(60.0),
        filter: Some("DB".into()),
        ..ImageMetadata::default()
    };
    let color = rgb(&[(0.4, 0.2, 0.1)]).with_metadata(metadata.clone());
    let source = rgb(&[(0.8, 0.8, 0.8)]).with_metadata(ImageMetadata {
        filter: Some("CL".into()),
        ..ImageMetadata::default()
    });
    assert_eq!(
        color.replacing_luminance(&source, 1.0).unwrap().metadata,
        metadata
    );
}

#[test]
fn luminance_replacement_needs_two_color_images_of_one_size() {
    let color = rgb(&[(0.4, 0.2, 0.1)]);
    assert_eq!(
        mono(&[0.1]).replacing_luminance(&mono(&[0.1]), 1.0),
        Err(ImageError::NeedsColorImage)
    );
    assert_eq!(
        color.replacing_luminance(&rgb(&[(0.1, 0.1, 0.1), (0.1, 0.1, 0.1)]), 1.0),
        Err(ImageError::LayoutMismatch)
    );
}
