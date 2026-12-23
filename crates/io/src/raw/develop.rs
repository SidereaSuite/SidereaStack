//! The developed image of a RAW file for viewing: camera white balance on the mosaic, the bilinear debayer of
//! `stack_core` and LibRaw's matrix from camera RGB to sRGB. Linear and unclamped like every `ImageBuffer`.
//!
//! The Mac app develops through Core Image (`RAWReader`); this is the one development that runs on every platform and
//! shares the stacking path's sensor reading, so no second decoder is needed. It does not try to match a camera
//! manufacturer's look (no tone curve, no lens corrections, no noise reduction).

use stack_core::{BayerPattern, ImageBuffer};

use crate::error::ImageFileError;

/// What the development needs from the file, besides the normalized mosaic.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Development {
    /// Multiplier of each LibRaw color index (red, green, blue, second green), green = 1.
    pub(crate) white_balance: [f32; 4],
    /// Matrix from white-balanced camera RGB to sRGB; `None` if LibRaw has none for this camera.
    pub(crate) camera_to_srgb: Option<[[f32; 3]; 3]>,
}

impl Development {
    /// From LibRaw's `cam_mul` and `rgb_cam`. A camera without white balance data (all multipliers 0) is developed
    /// with neutral ones; a matrix of zeros counts as no matrix.
    pub(crate) fn new(camera_multipliers: [f32; 4], camera_to_srgb: [[f32; 3]; 3]) -> Development {
        let green = camera_multipliers[1];
        let usable = |value: f32| value.is_finite() && value > 0.0;
        let white_balance =
            if usable(green) && usable(camera_multipliers[0]) && usable(camera_multipliers[2]) {
                [
                    camera_multipliers[0] / green,
                    1.0,
                    camera_multipliers[2] / green,
                    if usable(camera_multipliers[3]) {
                        camera_multipliers[3] / green
                    } else {
                        1.0
                    },
                ]
            } else {
                [1.0; 4]
            };
        let has_matrix = camera_to_srgb
            .iter()
            .flatten()
            .all(|value| value.is_finite())
            && camera_to_srgb.iter().flatten().any(|&value| value != 0.0);
        Development {
            white_balance,
            camera_to_srgb: has_matrix.then_some(camera_to_srgb),
        }
    }

    /// The RGB image of a normalized mosaic. `colors` is LibRaw's color index at `(row % 8) * 2 + column % 2` of the
    /// mosaic, as in the reader.
    pub(crate) fn develop(
        &self,
        mosaic: &ImageBuffer,
        pattern: BayerPattern,
        colors: &[i32; 16],
    ) -> Result<ImageBuffer, ImageFileError> {
        let width = mosaic.width();
        let mut balanced = mosaic.clone();
        for (row, line) in balanced.pixels_mut().chunks_mut(width).enumerate() {
            let cell = (row & 7) * 2;
            let multipliers = [
                self.white_balance[color_index(colors[cell])],
                self.white_balance[color_index(colors[cell + 1])],
            ];
            for (column, value) in line.iter_mut().enumerate() {
                *value *= multipliers[column & 1];
            }
        }
        let mut image = balanced.debayered(pattern)?;
        if let Some(matrix) = self.camera_to_srgb {
            let count = image.pixels_per_channel();
            let planes = image.pixels_mut();
            for index in 0..count {
                let camera = [
                    planes[index],
                    planes[count + index],
                    planes[2 * count + index],
                ];
                for (channel, row) in matrix.iter().enumerate() {
                    planes[channel * count + index] =
                        row[0] * camera[0] + row[1] * camera[1] + row[2] * camera[2];
                }
            }
        }
        Ok(image)
    }
}

fn color_index(color: i32) -> usize {
    usize::try_from(color).unwrap_or(1).min(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An RGGB sensor, as LibRaw numbers its colors.
    const RGGB: [i32; 16] = [0, 1, 1, 2, 0, 1, 1, 2, 0, 1, 1, 2, 0, 1, 1, 2];
    const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn white_balance_is_relative_to_green() {
        let development = Development::new([2.0, 1.0, 1.5, 1.0], IDENTITY);
        assert_eq!(development.white_balance, [2.0, 1.0, 1.5, 1.0]);
        let doubled = Development::new([4.0, 2.0, 3.0, 2.0], IDENTITY);
        assert_eq!(doubled.white_balance, [2.0, 1.0, 1.5, 1.0]);
    }

    #[test]
    fn a_camera_without_white_balance_data_is_developed_neutral() {
        for multipliers in [[0.0; 4], [1.0, 0.0, 1.0, 0.0], [f32::NAN, 1.0, 1.0, 1.0]] {
            assert_eq!(
                Development::new(multipliers, IDENTITY).white_balance,
                [1.0; 4]
            );
        }
    }

    #[test]
    fn a_zero_matrix_counts_as_no_matrix() {
        assert!(
            Development::new([1.0; 4], [[0.0; 3]; 3])
                .camera_to_srgb
                .is_none()
        );
        assert!(
            Development::new([1.0; 4], IDENTITY)
                .camera_to_srgb
                .is_some()
        );
    }

    #[test]
    fn a_neutral_gray_scene_develops_to_equal_channels() {
        // A gray card: the sensor sees red and blue at half and two thirds of green, the white balance undoes it.
        let (width, height) = (8, 8);
        let mut pixels = vec![0.0_f32; width * height];
        for y in 0..height {
            for x in 0..width {
                pixels[y * width + x] = match (y & 1, x & 1) {
                    (0, 0) => 0.25,
                    (1, 1) => 1.0 / 3.0,
                    _ => 0.5,
                };
            }
        }
        let mosaic = ImageBuffer::new(width, height, 1, pixels).unwrap();
        let development = Development::new([2.0, 1.0, 1.5, 1.0], IDENTITY);
        let image = development
            .develop(&mosaic, BayerPattern::Rggb, &RGGB)
            .unwrap();
        assert_eq!(image.channel_count(), 3);
        for value in image.pixels() {
            assert!((value - 0.5).abs() < 1e-6, "{value}");
        }
    }

    #[test]
    fn the_matrix_mixes_the_channels_of_every_pixel() {
        let mosaic = ImageBuffer::filled(4, 4, 1, 0.5).unwrap();
        // Red out = 2 x red, green out = green, blue out = blue - green.
        let matrix = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 1.0]];
        let development = Development::new([1.0; 4], matrix);
        let image = development
            .develop(&mosaic, BayerPattern::Rggb, &RGGB)
            .unwrap();
        let count = image.pixels_per_channel();
        assert!(
            image.pixels()[..count]
                .iter()
                .all(|&v| (v - 1.0).abs() < 1e-6)
        );
        assert!(
            image.pixels()[count..2 * count]
                .iter()
                .all(|&v| (v - 0.5).abs() < 1e-6)
        );
        assert!(image.pixels()[2 * count..].iter().all(|&v| v.abs() < 1e-6));
    }
}
