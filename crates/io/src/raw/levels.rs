//! Swift: `BlackLevels` and `SensorSupport` in `LibRawSession.swift`. Pure numbers in and out, so they are tested without
//! a file.

use crate::l10n::tr_dual;
use std::collections::BTreeSet;

use crate::error::ImageFileError;

/// Black level of every pixel plus the range above it, in raw sensor units.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlackLevels {
    /// Common black plus the offset of each color index.
    by_color: [f32; 4],
    /// A further repeating pattern, `pattern_rows × pattern_columns` values; empty without one.
    pattern: Vec<f32>,
    pattern_rows: usize,
    pattern_columns: usize,
    pub(crate) white: f32,
    /// `white` minus the lowest black level that occurs anywhere.
    range: f32,
    /// Mean black level, for the header.
    pub(crate) average: f32,
}

impl BlackLevels {
    /// - `black`: the common level.
    /// - `color_offsets`: the offset of each color index on top of it.
    /// - `pattern`: the repeating pattern over the visible area, row by row; empty if the file has none.
    /// - `used_colors`: the color indices that occur in the visible area; the others do not count for range and average.
    ///
    /// An error if the white level is not above the lowest black level.
    pub(crate) fn new(
        black: f32,
        color_offsets: [f32; 4],
        pattern: Vec<f32>,
        pattern_rows: usize,
        pattern_columns: usize,
        white: f32,
        used_colors: &BTreeSet<usize>,
    ) -> Result<BlackLevels, ImageFileError> {
        let by_color = color_offsets.map(|offset| black + offset);
        let lowest = used_colors
            .iter()
            .map(|&color| by_color[color])
            .reduce(f32::min)
            .unwrap_or(black)
            + pattern.iter().copied().reduce(f32::min).unwrap_or(0.0);
        let range = white - lowest;
        if range <= 0.0 {
            return Err(ImageFileError::corrupt(tr_dual(
                "The white level is not above the black level",
                &[],
            )));
        }
        let mean_of_colors = used_colors
            .iter()
            .map(|&color| by_color[color])
            .sum::<f32>()
            / used_colors.len() as f32;
        let mean_of_pattern = if pattern.is_empty() {
            0.0
        } else {
            pattern.iter().sum::<f32>() / pattern.len() as f32
        };
        Ok(BlackLevels {
            by_color,
            pattern,
            pattern_rows,
            pattern_columns,
            white,
            range,
            average: mean_of_colors + mean_of_pattern,
        })
    }

    /// `(raw − black) / range` for the pixel at `row`, `column` of the visible area, which has color index `color`.
    pub(crate) fn normalized(&self, raw: f32, color: usize, row: usize, column: usize) -> f32 {
        let mut level = self.by_color[color];
        if self.pattern_columns > 0 {
            level += self.pattern
                [(row % self.pattern_rows) * self.pattern_columns + column % self.pattern_columns];
        }
        (raw - level) / self.range
    }
}

/// The English text of the error of a sensor that is no RGB Bayer sensor (the tests compare it).
#[cfg(test)]
const NOT_BAYER_RGB: &str = "Only Bayer sensors with red, green and blue filters are supported";

/// Which sensors the reader accepts, decided from what LibRaw reports right after opening a file.
///
/// - `filters`: LibRaw's filter word; 0 without a color filter array, 9 for X-Trans.
/// - `color_description`: the filter colors, "RGBG" for a Bayer sensor.
///
/// An error for Foveon, X-Trans, monochrome and four-color sensors.
pub(crate) fn validate_sensor(
    filters: u32,
    is_foveon: bool,
    color_description: &str,
) -> Result<(), ImageFileError> {
    if is_foveon {
        return Err(ImageFileError::unsupported(tr_dual(
            "Foveon sensors are not supported",
            &[],
        )));
    }
    if filters == 9 {
        return Err(ImageFileError::unsupported(tr_dual(
            "X-Trans sensors are not supported",
            &[],
        )));
    }
    // filters 0 is an image without a color filter array, 1 a Leaf-style sensor; real Bayer words are large.
    if filters > 1000 && color_description == "RGBG" {
        Ok(())
    } else {
        Err(not_bayer_rgb())
    }
}

pub(crate) fn not_bayer_rgb() -> ImageFileError {
    ImageFileError::unsupported(tr_dual(
        "Only Bayer sensors with red, green and blue filters are supported",
        &[],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> BTreeSet<usize> {
        BTreeSet::from([0, 1, 2, 3])
    }

    fn levels(black: f32, offsets: [f32; 4], white: f32) -> Result<BlackLevels, ImageFileError> {
        BlackLevels::new(black, offsets, Vec::new(), 0, 0, white, &all())
    }

    fn with_pattern(
        black: f32,
        offsets: [f32; 4],
        pattern: Vec<f32>,
        rows: usize,
        columns: usize,
        white: f32,
    ) -> Result<BlackLevels, ImageFileError> {
        BlackLevels::new(black, offsets, pattern, rows, columns, white, &all())
    }

    #[test]
    fn subtracts_the_common_black_and_the_offset_of_the_color() {
        let levels = levels(100.0, [0.0, 10.0, 20.0, 10.0], 4095.0).unwrap();
        // The range starts at the lowest black level: 4095 - 100.
        assert_eq!(levels.range, 3995.0);
        assert_eq!(levels.white, 4095.0);
        assert_eq!(levels.average, 110.0);
        assert_eq!(levels.normalized(1100.0, 0, 0, 0), 1000.0_f32 / 3995.0);
        assert_eq!(levels.normalized(1100.0, 1, 0, 0), 990.0_f32 / 3995.0);
        assert_eq!(levels.normalized(1100.0, 2, 7, 9), 980.0_f32 / 3995.0);
        // Noise below black stays negative, nothing is clamped.
        assert_eq!(levels.normalized(90.0, 2, 0, 0), -30.0_f32 / 3995.0);
    }

    #[test]
    fn colors_outside_the_visible_area_do_not_count_for_range_and_average() {
        let used = BTreeSet::from([0, 1]);
        let levels = BlackLevels::new(
            100.0,
            [20.0, 10.0, 0.0, 500.0],
            Vec::new(),
            0,
            0,
            1100.0,
            &used,
        )
        .unwrap();
        assert_eq!(levels.range, 990.0);
        assert_eq!(levels.average, 115.0);
    }

    #[test]
    fn a_repeating_pattern_is_indexed_by_row_and_column_of_the_visible_area() {
        // 2 rows x 3 columns, so swapped dimensions would read different entries.
        let levels = with_pattern(
            100.0,
            [0.0; 4],
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
            2,
            3,
            1000.0,
        )
        .unwrap();
        assert_eq!(levels.range, 900.0);
        assert_eq!(levels.average, 102.5);
        assert_eq!(levels.normalized(200.0, 1, 0, 0), 100.0_f32 / 900.0);
        assert_eq!(levels.normalized(200.0, 1, 0, 2), 98.0_f32 / 900.0);
        assert_eq!(levels.normalized(200.0, 1, 1, 4), 96.0_f32 / 900.0);
        // The pattern repeats: row 3 is row 1, column 6 is column 0.
        assert_eq!(levels.normalized(200.0, 1, 3, 6), 97.0_f32 / 900.0);
    }

    #[test]
    fn pattern_and_color_offset_add() {
        let levels = with_pattern(
            50.0,
            [0.0, 8.0, 0.0, 0.0],
            vec![0.0, 4.0, 8.0, 12.0],
            2,
            2,
            1000.0,
        )
        .unwrap();
        assert_eq!(levels.normalized(100.0, 1, 1, 1), 30.0_f32 / 950.0);
    }

    #[test]
    fn rejects_a_white_point_not_above_black() {
        for white in [100.0, 90.0] {
            let error = levels(100.0, [0.0, 10.0, 0.0, 0.0], white).unwrap_err();
            assert_eq!(
                error,
                ImageFileError::corrupt(tr_dual(
                    "The white level is not above the black level",
                    &[]
                ))
            );
        }
        // Above the lowest black but below another color's black: still readable.
        assert!(levels(100.0, [0.0, 50.0, 0.0, 0.0], 120.0).is_ok());
        // The pattern raises the lowest level: 100 + 15 is not below a white of 110.
        assert!(with_pattern(100.0, [0.0; 4], vec![15.0, 20.0, 25.0, 30.0], 2, 2, 110.0).is_err());
    }

    fn detail(result: Result<(), ImageFileError>) -> String {
        match result.unwrap_err() {
            ImageFileError::UnsupportedFormat(detail) => detail.english,
            other => panic!("expected UnsupportedFormat, got {other:?}"),
        }
    }

    #[test]
    fn accepts_red_green_blue_bayer_sensors() {
        assert!(validate_sensor(0x9494_9494, false, "RGBG").is_ok());
        assert!(validate_sensor(0x1616_1616, false, "RGBG").is_ok());
    }

    #[test]
    fn rejects_x_trans_and_foveon() {
        assert_eq!(
            detail(validate_sensor(9, false, "RGBG")),
            "X-Trans sensors are not supported"
        );
        assert_eq!(
            detail(validate_sensor(0, true, "RGBG")),
            "Foveon sensors are not supported"
        );
    }

    #[test]
    fn rejects_monochrome_leaf_style_and_four_color_sensors() {
        // No filter array at all (filters 0, one color), and filters 0 or 1 even if the description claims RGBG.
        for (filters, colors) in [(0, "G"), (0, "RGBG"), (1, "RGBG")] {
            assert_eq!(
                detail(validate_sensor(filters, false, colors)),
                NOT_BAYER_RGB
            );
        }
        // A real filter word does not help if the description names one color.
        assert_eq!(
            detail(validate_sensor(0x9494_9494, false, "G")),
            NOT_BAYER_RGB
        );
        assert_eq!(
            detail(validate_sensor(0xb4b4_b4b4, false, "CMYG")),
            NOT_BAYER_RGB
        );
    }
}
