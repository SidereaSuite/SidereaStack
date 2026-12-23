//! Swift: `PaintedMaskCodec`.
//!
//! The bytes of a painted mask file (SIDEREA-167), `masks/mask-<n>.sdmask` in an edit project package: the magic `SDMK`, the
//! version (1), width and height as 32-bit little-endian integers, then the values as 8-bit levels (`round(value * 255)`) in
//! runs of `level, count` where the count is a LEB128 integer (7 bits per byte, low group first). A painted mask is mostly
//! long runs of 0 and 1 with a thin ramp, so this stays small without a compression library, which the Windows toolchain
//! would not share with the Mac. 8 bits are plenty for a mask that is painted with a mouse; the values that come back are the
//! levels divided by 255.

use std::fmt;

use stack_core::PaintedMask;

const MAGIC: [u8; 4] = *b"SDMK";
const VERSION: u8 = 1;
const HEADER_BYTES: usize = 13;
/// More pixels than this are refused before anything is allocated (a damaged size field must not take the memory of the
/// machine). The same limit applies to writing, so nothing is written that cannot be read back.
const MAX_PIXELS: usize = 1 << 28;

/// Swift: `PaintedMaskCodec.DecodingError.invalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintedMaskCodecError {
    /// Not a painted mask file, damaged, or written by a newer version; or a mask too large to write.
    Invalid,
}

impl fmt::Display for PaintedMaskCodecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "not a valid painted mask file")
    }
}

impl std::error::Error for PaintedMaskCodecError {}

pub struct PaintedMaskCodec;

impl PaintedMaskCodec {
    /// The file bytes of `mask`. An error for a mask with more than 2^28 pixels, which [`PaintedMaskCodec::decode`] would refuse.
    pub fn encode(mask: &PaintedMask) -> Result<Vec<u8>, PaintedMaskCodecError> {
        let (width, height) = (mask.width(), mask.height());
        if width > MAX_PIXELS / height.max(1) {
            return Err(PaintedMaskCodecError::Invalid);
        }
        let mut bytes = Vec::with_capacity(HEADER_BYTES + 16);
        bytes.extend_from_slice(&MAGIC);
        bytes.push(VERSION);
        // Both fit: width and height are at most 2^28 here.
        bytes.extend_from_slice(&(width as u32).to_le_bytes());
        bytes.extend_from_slice(&(height as u32).to_le_bytes());
        let mut run: Option<(u8, usize)> = None;
        for &value in mask.values() {
            let level = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            match &mut run {
                Some((current, count)) if *current == level => *count += 1,
                _ => {
                    Self::flush(&mut bytes, run);
                    run = Some((level, 1));
                }
            }
        }
        Self::flush(&mut bytes, run);
        Ok(bytes)
    }

    fn flush(bytes: &mut Vec<u8>, run: Option<(u8, usize)>) {
        let Some((level, mut count)) = run else {
            return;
        };
        bytes.push(level);
        while count >= 0x80 {
            bytes.push((count & 0x7F) as u8 | 0x80);
            count >>= 7;
        }
        bytes.push(count as u8);
    }

    /// The mask of a file written by [`PaintedMaskCodec::encode`] (or by the Swift codec).
    pub fn decode(bytes: &[u8]) -> Result<PaintedMask, PaintedMaskCodecError> {
        if bytes.len() < HEADER_BYTES || bytes[0..4] != MAGIC || bytes[4] != VERSION {
            return Err(PaintedMaskCodecError::Invalid);
        }
        let width = Self::read_u32(bytes, 5) as usize;
        let height = Self::read_u32(bytes, 9) as usize;
        if width == 0 || height == 0 || width > MAX_PIXELS / height {
            return Err(PaintedMaskCodecError::Invalid);
        }
        let total = width * height;
        let mut values: Vec<f32> = Vec::new();
        let mut offset = HEADER_BYTES;
        while values.len() < total {
            let level = *bytes.get(offset).ok_or(PaintedMaskCodecError::Invalid)?;
            offset += 1;
            let (mut count, mut shift) = (0_usize, 0_u32);
            loop {
                if shift > 28 {
                    return Err(PaintedMaskCodecError::Invalid);
                }
                let byte = *bytes.get(offset).ok_or(PaintedMaskCodecError::Invalid)?;
                offset += 1;
                count |= usize::from(byte & 0x7F) << shift;
                shift += 7;
                if byte & 0x80 == 0 {
                    break;
                }
            }
            if count == 0 || count > total - values.len() {
                return Err(PaintedMaskCodecError::Invalid);
            }
            values.resize(values.len() + count, f32::from(level) / 255.0);
        }
        if offset != bytes.len() {
            return Err(PaintedMaskCodecError::Invalid);
        }
        PaintedMask::from_values(width, height, values).map_err(|_| PaintedMaskCodecError::Invalid)
    }

    fn read_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stack_reference::{Array, ReferenceSet};

    fn mask(width: usize, height: usize, values: Vec<f32>) -> PaintedMask {
        PaintedMask::from_values(width, height, values).unwrap()
    }

    /// Port of `aMaskRoundTripsToEightBitLevels`.
    #[test]
    fn a_mask_round_trips_to_eight_bit_levels() {
        let source = mask(4, 2, vec![0.0, 1.0, 0.5, 0.25, 0.25, 0.25, 1.0, 0.0]);
        let decoded =
            PaintedMaskCodec::decode(&PaintedMaskCodec::encode(&source).unwrap()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (4, 2));
        for (a, b) in decoded.values().iter().zip(source.values()) {
            assert!((a - b).abs() <= 0.5 / 255.0 + 1e-6, "{a} is not {b}");
        }
    }

    #[test]
    fn long_runs_stay_small() {
        let bytes = PaintedMaskCodec::encode(&PaintedMask::new(4000, 3000, 0.0).unwrap()).unwrap();
        assert!(
            bytes.len() < 40,
            "12 million zeros are one run, got {} bytes",
            bytes.len()
        );
    }

    #[test]
    fn runs_longer_than_one_byte_of_count_round_trip() {
        let mut values = vec![0.0_f32; 1000];
        values[999] = 1.0;
        let source = mask(1000, 1, values.clone());
        let decoded =
            PaintedMaskCodec::decode(&PaintedMaskCodec::encode(&source).unwrap()).unwrap();
        assert_eq!(decoded.values(), values.as_slice());
    }

    // The expected bytes below are written out by hand from the format description above: "SDMK", version 1, width and height
    // as little-endian u32, then runs of (level, LEB128 count) with level = round(value * 255).

    #[test]
    fn a_small_mask_is_written_as_the_format_describes_it() {
        let source = mask(3, 1, vec![0.0, 0.0, 1.0]);
        let bytes: [u8; 17] = [
            0x53, 0x44, 0x4D, 0x4B, // "SDMK"
            0x01, // version
            0x03, 0x00, 0x00, 0x00, // width 3
            0x01, 0x00, 0x00, 0x00, // height 1
            0x00, 0x02, // level 0, two pixels
            0xFF, 0x01, // level 255, one pixel
        ];
        assert_eq!(PaintedMaskCodec::encode(&source).unwrap(), bytes);
        assert_eq!(PaintedMaskCodec::decode(&bytes).unwrap(), source);
    }

    #[test]
    fn a_run_of_three_hundred_takes_two_bytes_of_count() {
        let mut values = vec![0.0_f32; 301];
        values[300] = 1.0;
        let source = mask(301, 1, values);
        // 300 = 0b10_0101100: the low seven bits 0101100 = 0x2C with the continuation bit set = 0xAC, then 300 >> 7 = 2.
        // Width 301 = 0x012D, little-endian 2D 01 00 00.
        let bytes: [u8; 18] = [
            0x53, 0x44, 0x4D, 0x4B, 0x01, 0x2D, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
            0xAC, 0x02, // level 0, 300 pixels
            0xFF, 0x01, // level 255, one pixel
        ];
        assert_eq!(PaintedMaskCodec::encode(&source).unwrap(), bytes);
        assert_eq!(PaintedMaskCodec::decode(&bytes).unwrap(), source);
    }

    #[test]
    fn damaged_data_is_refused() {
        let good = PaintedMaskCodec::encode(&PaintedMask::new(4, 2, 0.5).unwrap()).unwrap();
        let mut trailing = good.clone();
        trailing.push(1);
        let mut other_version = good.clone();
        other_version[4] = 9;
        let cases: [Vec<u8>; 5] = [
            Vec::new(),
            b"not a mask".to_vec(),
            good[..good.len() - 1].to_vec(),
            trailing,
            other_version,
        ];
        for data in cases {
            assert_eq!(
                PaintedMaskCodec::decode(&data),
                Err(PaintedMaskCodecError::Invalid)
            );
        }
    }

    #[test]
    fn a_size_of_zero_is_refused() {
        let mut good = PaintedMaskCodec::encode(&PaintedMask::new(4, 2, 0.5).unwrap()).unwrap();
        good[5] = 0;
        assert_eq!(
            PaintedMaskCodec::decode(&good),
            Err(PaintedMaskCodecError::Invalid)
        );
    }

    #[test]
    fn a_run_longer_than_the_mask_a_run_of_zero_and_an_endless_count_are_refused() {
        let header = |width: u8, height: u8| -> Vec<u8> {
            let mut bytes = b"SDMK".to_vec();
            bytes.push(1);
            bytes.extend_from_slice(&[width, 0, 0, 0, height, 0, 0, 0]);
            bytes
        };
        let with = |tail: &[u8]| -> Vec<u8> {
            let mut bytes = header(2, 1);
            bytes.extend_from_slice(tail);
            bytes
        };
        // Three pixels in a mask of two, a count of zero, and a count of six continuation bytes.
        for tail in [
            &[0x00, 0x03][..],
            &[0x00, 0x00][..],
            &[0x00, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01][..],
        ] {
            assert_eq!(
                PaintedMaskCodec::decode(&with(tail)),
                Err(PaintedMaskCodecError::Invalid),
                "{tail:?}"
            );
        }
        // A size past the limit is refused before anything is allocated.
        let mut huge = b"SDMK".to_vec();
        huge.push(1);
        huge.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF, 0x7F]);
        huge.extend_from_slice(&[0, 1]);
        assert_eq!(
            PaintedMaskCodec::decode(&huge),
            Err(PaintedMaskCodecError::Invalid)
        );
    }

    #[test]
    fn values_outside_zero_to_one_are_clamped_by_the_levels() {
        // A painted mask holds 0...1, so this only matters for the clamp of the level; the mask constructor clamps first.
        let source = mask(2, 1, vec![-3.0, 7.0]);
        let decoded =
            PaintedMaskCodec::decode(&PaintedMaskCodec::encode(&source).unwrap()).unwrap();
        assert_eq!(decoded.values(), [0.0, 1.0]);
    }

    /// The Swift reference (`io.painted-mask.*`): the Rust codec writes the very bytes the Swift codec wrote, and reads them
    /// back to the very values Swift read from them. The bytes written by one are therefore read by the other the same way.
    #[test]
    fn the_codec_writes_and_reads_the_bytes_of_the_swift_codec() {
        let set = ReferenceSet::small().expect("small reference set");
        for name in ["painted", "blank", "long-runs"] {
            let case = set.case(&format!("io.painted-mask.{name}")).unwrap();
            let input = case.input(&format!("mask-{name}"));
            let source =
                PaintedMask::from_values(input.width, input.height, input.data.clone()).unwrap();
            let expected: Vec<u8> = case.output("bytes").data.iter().map(|&v| v as u8).collect();

            assert_eq!(
                PaintedMaskCodec::encode(&source).unwrap(),
                expected,
                "{name}: bytes"
            );

            let decoded = PaintedMaskCodec::decode(&expected).unwrap();
            let actual = Array::planar(
                decoded.width(),
                decoded.height(),
                1,
                decoded.values().to_vec(),
            );
            case.assert_output("decoded", &actual);
        }
    }
}
