//! The random numbers of `SidereaBenchmark`: SplitMix64, and the way Swift's standard library turns its output into
//! `Double.random(in:)` and `Float.random(in:)`, so that both programs time the same pixels.

/// SplitMix64 (the Swift program's `SeededGenerator`): deterministic.
#[derive(Debug, Clone)]
pub struct SeededGenerator {
    state: u64,
}

impl SeededGenerator {
    pub fn new(state: u64) -> SeededGenerator {
        SeededGenerator { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Swift's `RandomNumberGenerator.next(upperBound:)` for `UInt64`: Lemire's multiplication with rejection.
    fn next_below(&mut self, upper_bound: u64) -> u64 {
        let mut product = u128::from(self.next_u64()) * u128::from(upper_bound);
        if (product as u64) < upper_bound {
            let threshold = upper_bound.wrapping_neg() % upper_bound;
            while (product as u64) < threshold {
                product = u128::from(self.next_u64()) * u128::from(upper_bound);
            }
        }
        (product >> 64) as u64
    }

    /// `Double.random(in: lower..<upper)`: 53 random bits scaled to [0, 1).
    pub fn double_half_open(&mut self, lower: f64, upper: f64) -> f64 {
        let bits = self.next_u64() & ((1 << 53) - 1);
        let unit = bits as f64 * (f64::EPSILON / 2.0);
        let value = (upper - lower) * unit + lower;
        if value == upper { lower } else { value }
    }

    /// The same for `UInt32` (a `Float`'s significand): Swift takes the low 32 bits of `next()` and multiplies in 32 bits.
    fn next_below_u32(&mut self, upper_bound: u32) -> u32 {
        let mut product = u64::from(self.next_u64() as u32) * u64::from(upper_bound);
        if (product as u32) < upper_bound {
            let threshold = upper_bound.wrapping_neg() % upper_bound;
            while (product as u32) < threshold {
                product = u64::from(self.next_u64() as u32) * u64::from(upper_bound);
            }
        }
        (product >> 32) as u32
    }

    /// `Double.random(in: lower...upper)`.
    pub fn double_closed(&mut self, lower: f64, upper: f64) -> f64 {
        const MAX: u64 = 1 << 53;
        let bits = self.next_below(MAX + 1);
        if bits == MAX {
            return upper;
        }
        (upper - lower) * (bits as f64 * (f64::EPSILON / 2.0)) + lower
    }

    /// `Float.random(in: lower...upper)`.
    pub fn float_closed(&mut self, lower: f32, upper: f32) -> f32 {
        const MAX: u32 = 1 << 24;
        let bits = self.next_below_u32(MAX + 1);
        if bits == MAX {
            return upper;
        }
        (upper - lower) * (bits as f32 * (f32::EPSILON / 2.0)) + lower
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_gives_the_published_sequence_for_seed_zero() {
        // The reference values of the SplitMix64 algorithm (Vigna) for state 0.
        let mut generator = SeededGenerator::new(0);
        assert_eq!(generator.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(generator.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    }

    #[test]
    fn closed_and_half_open_ranges_stay_inside() {
        let mut generator = SeededGenerator::new(42);
        for _ in 0..2000 {
            let half_open = generator.double_half_open(20.0, 30.0);
            assert!((20.0..30.0).contains(&half_open));
            let closed = generator.double_closed(-6.0, 6.0);
            assert!((-6.0..=6.0).contains(&closed));
            let float = generator.float_closed(0.05, 0.8);
            assert!((0.05..=0.8).contains(&float));
        }
    }

    #[test]
    fn the_numbers_are_those_of_the_swift_program() {
        // Bit patterns printed by the Swift `SeededGenerator` with `Double.random(in:)` and `Float.random(in:)` (swiftc 6,
        // macOS 26): the star field's first source with seed 42, the noise with seed 100 and the frame offsets with seed 7.
        let mut stars = SeededGenerator::new(42);
        assert_eq!(
            stars.double_half_open(20.0, 5980.0).to_bits(),
            0x40b0_f43c_485d_0934
        );
        assert_eq!(
            stars.double_half_open(20.0, 3980.0).to_bits(),
            0x409f_0850_f5f5_0c05
        );
        assert_eq!(stars.float_closed(0.05, 0.8).to_bits(), 0x3dd8_c420);
        let mut noise = SeededGenerator::new(100);
        let noise: Vec<u32> = (0..3)
            .map(|_| noise.float_closed(-0.01, 0.01).to_bits())
            .collect();
        assert_eq!(noise, [0x3c10_f1de, 0x3bb5_0bd6, 0x3c1e_7e96]);
        let mut offsets = SeededGenerator::new(7);
        let offsets: Vec<u64> = (0..3)
            .map(|_| offsets.double_closed(-6.0, 6.0).to_bits())
            .collect();
        assert_eq!(
            offsets,
            [
                0xbff5_2716_94bd_1a74,
                0xc017_31b4_9782_34ae,
                0x4013_3c8c_1823_0138
            ]
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let mut first = SeededGenerator::new(7);
        let mut second = SeededGenerator::new(7);
        for _ in 0..10 {
            assert_eq!(
                first.double_closed(-6.0, 6.0),
                second.double_closed(-6.0, 6.0)
            );
        }
    }
}
