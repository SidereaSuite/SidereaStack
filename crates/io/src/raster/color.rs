//! Transfer curves and the conversion of stored values to linear light (Swift: what ImageIO and CoreGraphics do when
//! `ImageBuffer(cgImage:)` draws a file into a linear float context).
//!
//! Integer files are read as sRGB unless they say otherwise (an embedded profile, a PNG `gAMA` of 1.0): that is what every
//! viewer does, and what ImageIO does with an untagged file, for gray as well. Float data is linear unless a profile says
//! otherwise.

/// The sRGB transfer curve (IEC 61966-2-1) applied to a linear value in 0...1.
pub fn srgb_encode(linear: f32) -> f32 {
    if linear >= 1.0 {
        1.0
    } else if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

/// The inverse of [`srgb_encode`]: an sRGB-encoded value in 0...1 back to linear.
pub fn srgb_decode(encoded: f32) -> f32 {
    if encoded >= 1.0 {
        1.0
    } else if encoded <= 0.040_45 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// A transfer curve from an encoded value in 0...1 to linear light.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Curve {
    Linear,
    Srgb,
    /// `encoded ^ exponent`.
    Power(f32),
    /// Evenly spaced values of the curve over 0...1 (an ICC `curv` table), interpolated linearly.
    Table(Vec<f32>),
    /// An ICC parametric curve: the function type (0...4) and its parameters g, a, b, c, d, e, f.
    Parametric {
        function: u16,
        parameters: [f32; 7],
    },
}

impl Curve {
    pub(crate) fn apply(&self, encoded: f32) -> f32 {
        let x = encoded.clamp(0.0, 1.0);
        match self {
            Curve::Linear => x,
            Curve::Srgb => srgb_decode(x),
            Curve::Power(exponent) => x.powf(*exponent),
            Curve::Table(table) => {
                let position = x * (table.len() - 1) as f32;
                let low = position as usize;
                let high = (low + 1).min(table.len() - 1);
                table[low] + (table[high] - table[low]) * (position - low as f32)
            }
            Curve::Parametric {
                function,
                parameters: [g, a, b, c, d, e, f],
            } => {
                let power = |base: f32| base.max(0.0).powf(*g);
                let result = match function {
                    0 => power(x),
                    1 => {
                        if a * x + b >= 0.0 && x >= -b / a {
                            power(a * x + b)
                        } else {
                            0.0
                        }
                    }
                    2 => {
                        if x >= -b / a {
                            power(a * x + b) + c
                        } else {
                            *c
                        }
                    }
                    3 => {
                        if x >= *d {
                            power(a * x + b)
                        } else {
                            c * x
                        }
                    }
                    _ => {
                        if x >= *d {
                            power(a * x + b) + e
                        } else {
                            c * x + f
                        }
                    }
                };
                if result.is_finite() { result } else { 0.0 }
            }
        }
    }
}

/// How the values of a file become linear light: one curve per channel (all equal for a plain tag) and, for a profile
/// whose primaries are not sRGB's, a matrix from the profile's linear RGB to linear sRGB.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Decoding {
    pub curves: Vec<Curve>,
    pub matrix: Option<[[f32; 3]; 3]>,
}

impl Decoding {
    pub(crate) fn srgb(channels: usize) -> Decoding {
        Decoding::uniform(Curve::Srgb, channels)
    }

    pub(crate) fn linear(channels: usize) -> Decoding {
        Decoding::uniform(Curve::Linear, channels)
    }

    fn uniform(curve: Curve, channels: usize) -> Decoding {
        Decoding {
            curves: vec![curve; channels],
            matrix: None,
        }
    }

    /// For a PNG `gAMA` chunk: the file gamma is the exponent that turns linear light into the stored value, 1.0 for
    /// linear data and about 0.4545 for what ImageIO (and everybody else) reads as the sRGB curve. Another value is a pure
    /// power curve.
    pub(crate) fn from_file_gamma(gamma: f64, channels: usize) -> Decoding {
        if (gamma - 1.0).abs() < 0.01 {
            Decoding::linear(channels)
        } else if (gamma - 1.0 / 2.2).abs() < 0.01 || !(gamma.is_finite() && gamma > 0.0) {
            Decoding::srgb(channels)
        } else {
            Decoding::uniform(Curve::Power((1.0 / gamma) as f32), channels)
        }
    }

    /// The linear values of a file's samples as planar floats. `samples` are the interleaved stored values: for an
    /// integer type the level itself (0 to `levels - 1`, so a table of the curve is used instead of evaluating it per
    /// sample), for floats (`levels` is 0) the value as it is.
    pub(crate) fn to_planar(
        &self,
        channels: usize,
        samples: impl ExactSizeIterator<Item = f32>,
        levels: usize,
    ) -> Vec<f32> {
        let count = samples.len();
        let pixels = count / channels;
        let tables: Vec<Vec<f32>> = if levels > 0 {
            self.curves
                .iter()
                .map(|curve| {
                    (0..levels)
                        .map(|level| curve.apply(level as f32 / (levels - 1) as f32))
                        .collect()
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut planar = vec![0.0_f32; count];
        for (index, value) in samples.enumerate() {
            let channel = index % channels;
            let curve = &self.curves[channel.min(self.curves.len() - 1)];
            planar[channel * pixels + index / channels] = if levels > 0 {
                tables[channel.min(tables.len() - 1)][value as usize]
            } else if *curve == Curve::Linear {
                // Float data under a linear tag is passed through unchanged, values outside 0...1 included.
                value
            } else {
                curve.apply(value)
            };
        }
        if let Some(matrix) = &self.matrix
            && channels == 3
        {
            for pixel in 0..pixels {
                let rgb = [
                    planar[pixel],
                    planar[pixels + pixel],
                    planar[2 * pixels + pixel],
                ];
                for (row, line) in matrix.iter().enumerate() {
                    planar[row * pixels + pixel] =
                        line[0] * rgb[0] + line[1] * rgb[1] + line[2] * rgb[2];
                }
            }
        }
        planar
    }
}
