//! ICC profiles: the part of one that decides how stored values become linear light (reading), and the four small profiles
//! Siderea writes into its files (sRGB and linear light, RGB and gray). Matrix and curve profiles only; a profile with
//! lookup tables (CMYK, scanners, Lab) is not understood and the file is read like an untagged one.

use super::color::{Curve, Decoding};

/// What the files embed. Gray and RGB, with the sRGB curve or with linear light, both with sRGB primaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Srgb,
    Linear,
}

/// The XYZ values (PCS, D50) of the sRGB primaries, the same as in Apple's sRGB profile.
const SRGB_PRIMARIES: [[f64; 3]; 3] = [
    [0.436_065_7, 0.222_489_7, 0.013_915_0],
    [0.385_149_6, 0.716_873_0, 0.097_077_0],
    [0.143_078_6, 0.060_607_5, 0.714_173_0],
];

/// Linear sRGB from XYZ relative to D50 (Bradford-adapted sRGB matrix, inverted).
const XYZ_D50_TO_SRGB: [[f64; 3]; 3] = [
    [3.1338561, -1.6168667, -0.4906146],
    [-0.9787684, 1.9161415, 0.0334540],
    [0.0719453, -0.2289914, 1.4052427],
];

// MARK: Reading

struct Profile<'a> {
    bytes: &'a [u8],
}

impl<'a> Profile<'a> {
    fn u32_at(&self, at: usize) -> Option<u32> {
        let slice = self.bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_be_bytes(slice.try_into().ok()?))
    }

    fn u16_at(&self, at: usize) -> Option<u16> {
        let slice = self.bytes.get(at..at.checked_add(2)?)?;
        Some(u16::from_be_bytes(slice.try_into().ok()?))
    }

    fn fixed_at(&self, at: usize) -> Option<f32> {
        Some(self.u32_at(at)? as i32 as f32 / 65536.0)
    }

    /// The offset and size of the tag called `signature`.
    fn tag(&self, signature: &[u8; 4]) -> Option<(usize, usize)> {
        let count = self.u32_at(128)? as usize;
        for index in 0..count.min(256) {
            let entry = 132 + 12 * index;
            if self.bytes.get(entry..entry + 4)? == signature {
                let offset = self.u32_at(entry + 4)? as usize;
                let size = self.u32_at(entry + 8)? as usize;
                self.bytes.get(offset..offset.checked_add(size)?)?;
                return Some((offset, size));
            }
        }
        None
    }

    fn curve(&self, signature: &[u8; 4]) -> Option<Curve> {
        let (offset, size) = self.tag(signature)?;
        match self.bytes.get(offset..offset + 4)? {
            b"curv" => {
                let count = self.u32_at(offset + 8)? as usize;
                match count {
                    0 => Some(Curve::Linear),
                    1 => Some(Curve::Power(f32::from(self.u16_at(offset + 12)?) / 256.0)),
                    _ => {
                        // The table must lie inside the tag.
                        if 12 + count.checked_mul(2)? > size {
                            return None;
                        }
                        let table = (0..count)
                            .map(|entry| {
                                self.u16_at(offset + 12 + 2 * entry)
                                    .map(|value| f32::from(value) / 65535.0)
                            })
                            .collect::<Option<Vec<f32>>>()?;
                        Some(Curve::Table(table))
                    }
                }
            }
            b"para" => {
                let function = self.u16_at(offset + 8)?;
                let count = match function {
                    0 => 1,
                    1 => 3,
                    2 => 4,
                    3 => 5,
                    4 => 7,
                    _ => return None,
                };
                let mut parameters = [0.0_f32; 7];
                for (index, slot) in parameters.iter_mut().enumerate().take(count) {
                    *slot = self.fixed_at(offset + 12 + 4 * index)?;
                }
                // A curve that divides by `a` needs it.
                if function >= 1 && parameters[1] == 0.0 {
                    return None;
                }
                Some(Curve::Parametric {
                    function,
                    parameters,
                })
            }
            _ => None,
        }
    }

    fn xyz(&self, signature: &[u8; 4]) -> Option<[f64; 3]> {
        let (offset, _) = self.tag(signature)?;
        if self.bytes.get(offset..offset + 4)? != b"XYZ " {
            return None;
        }
        Some([
            f64::from(self.fixed_at(offset + 8)?),
            f64::from(self.fixed_at(offset + 12)?),
            f64::from(self.fixed_at(offset + 16)?),
        ])
    }
}

/// How the values of a file with this profile become linear light, for an image of `channels` (1 or 3) channels. `None` for
/// a profile that is damaged, of another kind of colors than the image or of a kind this does not read.
pub(crate) fn decoding(profile: &[u8], channels: usize) -> Option<Decoding> {
    let profile = Profile { bytes: profile };
    if profile.bytes.get(36..40)? != b"acsp" || profile.bytes.get(20..24)? != b"XYZ " {
        return None;
    }
    match (profile.bytes.get(16..20)?, channels) {
        (b"GRAY", 1) => Some(Decoding {
            curves: vec![profile.curve(b"kTRC")?],
            matrix: None,
        }),
        (b"RGB ", 3) => {
            let curves = vec![
                profile.curve(b"rTRC")?,
                profile.curve(b"gTRC")?,
                profile.curve(b"bTRC")?,
            ];
            let columns = [
                profile.xyz(b"rXYZ")?,
                profile.xyz(b"gXYZ")?,
                profile.xyz(b"bXYZ")?,
            ];
            // linear sRGB = XYZ_D50_TO_SRGB x [rXYZ gXYZ bXYZ] x linear device RGB
            let mut matrix = [[0.0_f32; 3]; 3];
            let mut is_identity = true;
            for (row, line) in XYZ_D50_TO_SRGB.iter().enumerate() {
                for (column, xyz) in columns.iter().enumerate() {
                    let value: f64 = (0..3).map(|axis| line[axis] * xyz[axis]).sum();
                    matrix[row][column] = value as f32;
                    let expected = if row == column { 1.0 } else { 0.0 };
                    is_identity &= (value - expected).abs() < 2e-3;
                }
            }
            Some(Decoding {
                curves,
                matrix: (!is_identity).then_some(matrix),
            })
        }
        _ => None,
    }
}

// MARK: Writing

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn fixed(value: f64) -> u32 {
    ((value * 65536.0).round() as i32) as u32
}

/// A multi-localized string tag (`mluc`): one record, en-US.
fn text_tag(text: &str) -> Vec<u8> {
    let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut bytes = b"mluc".to_vec();
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 1); // one record
    push_u32(&mut bytes, 12); // record size
    bytes.extend_from_slice(b"enUS");
    push_u32(&mut bytes, utf16.len() as u32);
    push_u32(&mut bytes, 28); // offset of the string in the tag
    bytes.extend(utf16);
    bytes
}

fn xyz_tag(xyz: [f64; 3]) -> Vec<u8> {
    let mut bytes = b"XYZ ".to_vec();
    push_u32(&mut bytes, 0);
    for value in xyz {
        push_u32(&mut bytes, fixed(value));
    }
    bytes
}

/// The transfer curve as a parametric curve tag: the sRGB function (type 3) or a plain exponent of 1.
fn curve_tag(tone: Tone) -> Vec<u8> {
    let mut bytes = b"para".to_vec();
    push_u32(&mut bytes, 0);
    match tone {
        Tone::Linear => {
            bytes.extend_from_slice(&0_u16.to_be_bytes());
            bytes.extend_from_slice(&0_u16.to_be_bytes());
            push_u32(&mut bytes, fixed(1.0));
        }
        Tone::Srgb => {
            bytes.extend_from_slice(&3_u16.to_be_bytes());
            bytes.extend_from_slice(&0_u16.to_be_bytes());
            for parameter in [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045] {
                push_u32(&mut bytes, fixed(parameter));
            }
        }
    }
    bytes
}

/// The profile to embed in a file of `channels` (1 or 3) channels.
pub(crate) fn profile(channels: usize, tone: Tone) -> Vec<u8> {
    let rgb = channels != 1;
    let name = match (rgb, tone) {
        (true, Tone::Srgb) => "sRGB",
        (true, Tone::Linear) => "Linear sRGB",
        (false, Tone::Srgb) => "Gray sRGB",
        (false, Tone::Linear) => "Linear Gray",
    };
    let curve = curve_tag(tone);
    let mut tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"desc", text_tag(name)),
        (b"cprt", text_tag("Siderea Stack, public domain")),
        (b"wtpt", xyz_tag([0.9642, 1.0, 0.8249])),
    ];
    if rgb {
        for (signature, column) in [b"rXYZ", b"gXYZ", b"bXYZ"].into_iter().zip(SRGB_PRIMARIES) {
            tags.push((signature, xyz_tag(column)));
        }
        for signature in [b"rTRC", b"gTRC", b"bTRC"] {
            tags.push((signature, curve.clone()));
        }
    } else {
        tags.push((b"kTRC", curve));
    }

    let table_end = 128 + 4 + 12 * tags.len();
    let mut body = Vec::new();
    let mut table = Vec::new();
    for (signature, data) in &tags {
        table.extend_from_slice(*signature);
        push_u32(&mut table, (table_end + body.len()) as u32);
        push_u32(&mut table, data.len() as u32);
        body.extend_from_slice(data);
        // Every tag starts on a multiple of 4 bytes.
        body.resize(body.len().div_ceil(4) * 4, 0);
    }

    let mut bytes = Vec::with_capacity(table_end + body.len());
    push_u32(&mut bytes, (table_end + body.len()) as u32);
    bytes.extend_from_slice(&[0; 4]); // preferred CMM
    push_u32(&mut bytes, 0x0430_0000); // version 4.3
    bytes.extend_from_slice(b"mntr");
    bytes.extend_from_slice(if rgb { b"RGB " } else { b"GRAY" });
    bytes.extend_from_slice(b"XYZ ");
    for field in [2026_u16, 1, 1, 0, 0, 0] {
        bytes.extend_from_slice(&field.to_be_bytes());
    }
    bytes.extend_from_slice(b"acsp");
    bytes.resize(68, 0); // platform, flags, manufacturer, model, attributes, rendering intent
    for illuminant in [0.9642, 1.0, 0.8249] {
        push_u32(&mut bytes, fixed(illuminant));
    }
    bytes.resize(128, 0); // creator and profile ID
    push_u32(&mut bytes, tags.len() as u32);
    bytes.extend(table);
    bytes.extend(body);
    bytes
}

#[cfg(test)]
mod tests {
    use super::super::color::srgb_decode;
    use super::*;

    fn apply(decoding: &Decoding, channel: usize, encoded: f32) -> f32 {
        decoding.curves[channel].apply(encoded)
    }

    #[test]
    fn the_srgb_profiles_decode_with_the_srgb_curve_and_without_a_matrix() {
        for channels in [1, 3] {
            let decoding = decoding(&profile(channels, Tone::Srgb), channels).expect("readable");
            assert_eq!(decoding.curves.len(), channels);
            assert!(decoding.matrix.is_none(), "the primaries are sRGB's");
            for step in 0..=32 {
                let encoded = step as f32 / 32.0;
                assert!(
                    (apply(&decoding, 0, encoded) - srgb_decode(encoded)).abs() < 2e-4,
                    "{encoded}"
                );
            }
        }
    }

    #[test]
    fn the_linear_profiles_decode_as_they_are() {
        for channels in [1, 3] {
            let decoding = decoding(&profile(channels, Tone::Linear), channels).expect("readable");
            for encoded in [0.0, 0.1, 0.5, 1.0] {
                assert!((apply(&decoding, 0, encoded) - encoded).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn a_profile_of_the_other_kind_of_colors_is_not_used() {
        assert!(decoding(&profile(1, Tone::Srgb), 3).is_none());
        assert!(decoding(&profile(3, Tone::Srgb), 1).is_none());
    }

    #[test]
    fn a_damaged_or_cut_profile_is_not_used_and_never_panics() {
        let good = profile(3, Tone::Srgb);
        for length in 0..good.len() {
            let _ = decoding(&good[..length], 3);
        }
        for position in 0..good.len() {
            let mut damaged = good.clone();
            damaged[position] ^= 0xFF;
            let _ = decoding(&damaged, 3);
        }
        assert!(decoding(b"", 3).is_none());
        assert!(decoding(&[0; 200], 3).is_none());
    }

    /// Replaces the primaries of an RGB profile (same tag layout as `profile`) by those of Display P3, the matrix has to
    /// map white to white.
    #[test]
    fn primaries_other_than_srgbs_give_a_matrix_that_keeps_white() {
        let mut bytes = profile(3, Tone::Linear);
        let p3: [[f64; 3]; 3] = [
            [0.5151, 0.2412, -0.0011],
            [0.2920, 0.6922, 0.0419],
            [0.1571, 0.0666, 0.7841],
        ];
        for (signature, column) in [b"rXYZ", b"gXYZ", b"bXYZ"].into_iter().zip(p3) {
            let tag = (0..bytes.len() - 4)
                .find(|&at| &bytes[at..at + 4] == signature && at > 128)
                .expect("the tag table entry");
            let offset = u32::from_be_bytes(bytes[tag + 4..tag + 8].try_into().unwrap()) as usize;
            for (axis, value) in column.into_iter().enumerate() {
                let fixed = ((value * 65536.0).round() as i32).to_be_bytes();
                bytes[offset + 8 + 4 * axis..offset + 12 + 4 * axis].copy_from_slice(&fixed);
            }
        }
        let decoding = decoding(&bytes, 3).expect("readable");
        let matrix = decoding.matrix.expect("not sRGB's primaries");
        for row in matrix {
            assert!((row.iter().sum::<f32>() - 1.0).abs() < 2e-3, "{row:?}");
        }
        // Pure P3 green is outside sRGB: a negative red component.
        assert!(matrix[0][1] < 0.0);
    }
}
