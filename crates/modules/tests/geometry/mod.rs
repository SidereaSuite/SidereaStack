//! Helpers of the geometry module tests (Crop, Rotate, Resample): small images and the world coordinates the Swift tests
//! (GeometryWCSTests.swift) put on them.
#![allow(dead_code)]

use std::collections::BTreeMap;

use stack_core::wcs::{Matrix, PixelPoint, Polynomial, Sip, Term, Wcs};
use stack_core::{ImageBuffer, ImageMetadata, SkyCoordinate};

/// A mono image whose pixel (x, y) holds `y * 10 + x`.
pub fn ramp(width: usize, height: usize, metadata: ImageMetadata) -> ImageBuffer {
    let pixels: Vec<f32> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (y * 10 + x) as f32))
        .collect();
    ImageBuffer::new(width, height, 1, pixels)
        .unwrap()
        .with_metadata(metadata)
}

/// A mono image from literal pixels.
pub fn mono(width: usize, height: usize, pixels: &[f32]) -> ImageBuffer {
    ImageBuffer::new(width, height, 1, pixels.to_vec()).unwrap()
}

/// An all-ones mono image with NaN at the given (x, y) pixels.
pub fn ones_with_nan(width: usize, height: usize, nan: &[(usize, usize)]) -> ImageBuffer {
    let mut image = ImageBuffer::filled(width, height, 1, 1.0).unwrap();
    for (x, y) in nan {
        image.pixels_mut()[y * width + x] = f32::NAN;
    }
    image
}

/// A solution with a distortion, so a geometry module that forgets the SIP terms is caught as well.
pub fn test_wcs() -> Wcs {
    Wcs {
        crval: SkyCoordinate::new(83.82, -5.39),
        crpix: PixelPoint { x: 3.5, y: 2.25 },
        cd: Matrix {
            m11: -0.0008,
            m12: 0.00005,
            m21: -0.00004,
            m22: -0.0009,
        },
        sip: Some(Sip {
            a: Polynomial::new(
                2,
                vec![
                    Term {
                        p: 2,
                        q: 0,
                        coefficient: 1e-4,
                    },
                    Term {
                        p: 1,
                        q: 1,
                        coefficient: -2e-4,
                    },
                ],
            ),
            b: Polynomial::new(
                2,
                vec![Term {
                    p: 0,
                    q: 2,
                    coefficient: 3e-4,
                }],
            ),
            inverse: None,
        }),
    }
}

pub fn cards(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

/// A mono image carrying `wcs` and the raw header cards `raw`; the pixel values count up from 0.
pub fn image_with_wcs(
    width: usize,
    height: usize,
    wcs: Option<Wcs>,
    raw: &[(&str, &str)],
) -> ImageBuffer {
    let pixels: Vec<f32> = (0..width * height).map(|index| index as f32).collect();
    ImageBuffer::new(width, height, 1, pixels)
        .unwrap()
        .with_metadata(ImageMetadata {
            wcs,
            header_cards: cards(raw),
            ..ImageMetadata::default()
        })
}

/// The test image with `test_wcs` and a harmless card.
pub fn solved(width: usize, height: usize) -> ImageBuffer {
    image_with_wcs(width, height, Some(test_wcs()), &[("TELESCOP", "'RC8'")])
}

/// The cards of a solution that cannot be read (another projection): they are stale after any geometry change.
pub const STALE_CARDS: &[(&str, &str)] = &[
    ("CTYPE1", "'RA---ARC'"),
    ("CRVAL1", "1.0"),
    ("A_ORDER", "2"),
    ("TELESCOP", "'RC8'"),
];

/// The sky position the pixel (x, y) of `image` shows.
pub fn sky(image: &ImageBuffer, x: f64, y: f64) -> SkyCoordinate {
    image
        .metadata
        .wcs
        .as_ref()
        .expect("the image has a world coordinate system")
        .sky_coordinate(PixelPoint { x, y })
}

/// The angular distance in degrees between two sky positions.
pub fn separation(first: SkyCoordinate, second: SkyCoordinate) -> f64 {
    first.angular_separation(&second)
}
