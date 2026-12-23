//! Swift: `StarRemoval`, inpainting of the stars and the split of an image into starless and stars.
// `!(a > b)` is not `a <= b` for NaN: pixels without data (NaN) must fail every test the way they do in Swift.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::error::ImageError;
use crate::image_buffer::ImageBuffer;
use crate::parallel;
use crate::star_detection::Star;
use crate::star_mask::StarMask;
use crate::starlet::{StarletTransform, smoothed};
use crate::statistics::median;

/// Takes the stars out of an image by filling the places they cover from their surroundings (inpainting), and splits an
/// image into starless and stars. Classical, no training data: the stars are found by `StarDetector`, covered by the soft
/// mask of [`StarMask`], and every masked pixel is replaced by what its unmasked neighbours say, at the scale the hole
/// needs.
///
/// **Which stars.** [`StarRemoval::removable`] keeps the detections that look like stars: about as wide as the typical
/// star of the image and round, or a bright pair that merged into one elongated group. Knots and filaments of a nebula
/// pass the detector with a low signal and a large, elongated blob; without that filter they would be smoothed away with
/// the stars.
///
/// **Reach of a bright star.** A star's wings fall off more slowly than the Gaussian its FWHM suggests, and the brighter
/// the star the farther they stay above the noise. For a star with a signal-to-noise ratio of at least
/// [`StarRemoval::WING_SIGNAL_TO_NOISE`] the mask radius grows to the radius where the ring-by-ring median of the
/// surrounding pixels has fallen to a quarter of the sky noise above the sky.
///
/// **Fill** (per group of overlapping masks, per channel, on a crop around the group). Let `d` be the data and `c` the
/// certainty of every pixel: 1 for a pixel with data the mask does not (or hardly) reach, 0 for a pixel the mask covers and
/// for NaN. A weighted average that ignores the unknown pixels is the *normalized convolution* of data and certainty,
/// `N = (c d) * H / (c * H)` (H. Knutsson, C.-F. Westin, "Normalized and differential convolution", CVPR 1993). Here the
/// smoothing is the a trous B3-spline step of the starlet transform, applied again and again with the taps `2^k` pixels
/// apart (J.-L. Starck, F. Murtagh, "Astronomical Image and Data Analysis", Springer, 2nd ed. 2006), so level k averages
/// over a wider neighbourhood than level k - 1. Write `N_k = H_k * ... * H_0 * (c d)` and `D_k = H_k * ... * H_0 * c` for
/// the numerator and the certainty at level k (D lies in 0...1, 1 = fully known). The estimate is composed from the
/// coarsest level down,
///
/// ```text
/// v_K = N_K / D_K        v_k = N_k + (1 - D_k) v_(k+1)
/// ```
///
/// so a pixel with a known neighbourhood takes the fine level, a pixel in the middle of a hole takes the coarse one, and a
/// pixel in between mixes them smoothly (the same pull-and-push structure as the scattered-data interpolation of S. J.
/// Gortler et al., "The Lumigraph", SIGGRAPH 1996, which builds it from an image pyramid instead of the a trous cascade).
/// The number of levels follows the size of the group.
///
/// **Grain.** A smooth fill in a noisy sky shows up as a blotch, and the noise of a stack is not white (the frames were
/// resampled), so the fill gets back the grain of its surroundings from the surroundings themselves: the high-pass
/// residual `d - N_2/D_2` of a known pixel is copied to a hole pixel a fixed distance away, the same shift for every
/// channel, which keeps the spatial and the color correlation of the noise. Where no such pixel is in reach,
/// deterministic Gaussian noise takes its place, with the standard deviation of the unmasked pixels of the crop estimated
/// from the first starlet detail layer (white noise of deviation sigma leaves 0.8908 sigma there; the median absolute
/// deviation keeps stars and structure out of the estimate), a hash of the pixel's position and channel. The result does
/// not change from run to run.
///
/// **Blend.** `result = original + strength * mask * (fill - original)`: away from the stars (mask 0) the pixel is not
/// touched, bit for bit. Pixels without data stay without data.
pub struct StarRemoval;

/// The connected groups of pixels the mask covers (8-connected): a label per pixel (0 = none) and each group's bounding
/// box. Overlapping stars form one group, so they are filled together and every masked pixel is written by exactly one
/// group.
struct MaskGroups {
    /// 1-based label of the group of each pixel, 0 where the mask is 0.
    labels: Vec<i32>,
    /// Box of group `i` at index `i` (label `i + 1`).
    boxes: Vec<GroupBox>,
}

#[derive(Clone, Copy)]
struct GroupBox {
    min_x: usize,
    max_x: usize,
    min_y: usize,
    max_y: usize,
}

impl GroupBox {
    fn width(&self) -> usize {
        self.max_x - self.min_x + 1
    }

    fn height(&self) -> usize {
        self.max_y - self.min_y + 1
    }
}

impl MaskGroups {
    fn new(mask: &[f32], width: usize, height: usize) -> MaskGroups {
        let mut labels = vec![0_i32; width * height];
        let mut boxes: Vec<GroupBox> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        for start in 0..mask.len() {
            if !(mask[start] > 0.0 && labels[start] == 0) {
                continue;
            }
            let label = boxes.len() as i32 + 1;
            let mut found = GroupBox {
                min_x: start % width,
                max_x: start % width,
                min_y: start / width,
                max_y: start / width,
            };
            labels[start] = label;
            stack.push(start);
            while let Some(current) = stack.pop() {
                let (x, y) = (current % width, current / width);
                found.min_x = found.min_x.min(x);
                found.max_x = found.max_x.max(x);
                found.min_y = found.min_y.min(y);
                found.max_y = found.max_y.max(y);
                for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                        let neighbor = ny * width + nx;
                        if mask[neighbor] > 0.0 && labels[neighbor] == 0 {
                            labels[neighbor] = label;
                            stack.push(neighbor);
                        }
                    }
                }
            }
            boxes.push(found);
        }
        MaskGroups { labels, boxes }
    }
}

impl StarRemoval {
    /// Largest number of smoothing levels of the fill (the coarsest has sigma of about 2^levels / sqrt(3) pixels).
    const MAX_LEVELS: usize = 9;
    /// A star is as wide as this many times the median star at most to count as a star ([`StarRemoval::removable`]).
    pub const MAX_WIDTH_FACTOR: f32 = 2.5;
    /// The same for a very bright group (`BRIGHT_SIGNAL_TO_NOISE`), whose measured width is larger: wings, or two stars that
    /// merged.
    pub const MAX_BRIGHT_WIDTH_FACTOR: f32 = 4.0;
    /// Roundness a star must have unless it is bright ([`StarRemoval::removable`]).
    pub const ROUND_ELONGATION: f32 = 1.6;
    /// Signal-to-noise ratio from which an elongated group counts as a bright pair of stars, and from which a star's wings
    /// are measured.
    pub const WING_SIGNAL_TO_NOISE: f32 = 50.0;
    const PAIR_SIGNAL_TO_NOISE: f32 = 20.0;
    const BRIGHT_SIGNAL_TO_NOISE: f32 = 100.0;
    /// Largest side of a window the fill works on at once; a group of overlapping masks that is larger is filled window by
    /// window.
    const MAX_WINDOW: usize = 1024;
    /// A residual is copied as grain if it is at most this many robust standard deviations of the residuals of the crop.
    const GRAIN_LIMIT_FACTOR: f32 = 3.0;
    /// Cap of the margin of known pixels around a group.
    const MAX_MARGIN: usize = 160;

    /// The detections in `stars` that are stars: not wider than `MAX_WIDTH_FACTOR` times the median width of the round ones
    /// (a very bright one, `BRIGHT_SIGNAL_TO_NOISE`, `MAX_BRIGHT_WIDTH_FACTOR` times), and either round
    /// (`ROUND_ELONGATION`) or elongated but bright (`PAIR_SIGNAL_TO_NOISE`, a pair of stars the detector took for one).
    /// Large stars (`Star::is_large`) are kept as they are.
    pub fn removable(stars: &[Star]) -> Vec<Star> {
        let mut widths: Vec<f32> = stars
            .iter()
            .filter(|star| !star.is_large)
            .map(|star| star.fwhm)
            .collect();
        if widths.is_empty() {
            return stars.to_vec();
        }
        widths.sort_by(f32::total_cmp);
        let middle = widths[widths.len() / 2];
        stars
            .iter()
            .filter(|star| {
                if star.is_large {
                    return true;
                }
                let factor = if star.snr >= Self::BRIGHT_SIGNAL_TO_NOISE {
                    Self::MAX_BRIGHT_WIDTH_FACTOR
                } else {
                    Self::MAX_WIDTH_FACTOR
                };
                if !(star.fwhm <= factor * middle) {
                    return false;
                }
                star.elongation <= Self::ROUND_ELONGATION || star.snr >= Self::PAIR_SIGNAL_TO_NOISE
            })
            .copied()
            .collect()
    }

    /// The image without the stars in `stars`. `growth` adds pixels to the radius of every star's mask ([`StarMask`]),
    /// `strength` (0...1) removes that share of each star. Without stars, or at a strength of 0, the image is returned as it
    /// is.
    pub fn starless(
        image: &ImageBuffer,
        stars: &[Star],
        growth: f64,
        strength: f32,
    ) -> ImageBuffer {
        if stars.is_empty() || !(strength > 0.0) {
            return image.clone();
        }
        let (width, height) = (image.width(), image.height());
        let reaching = Self::widened(stars, image);
        let mask = StarMask::build(&reaching, width, height, growth, StarMask::DEFAULT_SOFTNESS);
        let groups = MaskGroups::new(&mask, width, height);

        // Every masked pixel belongs to exactly one group, so the groups' writes never meet.
        let writes = parallel::map_ranges(groups.boxes.len(), |range| {
            let mut writes: Vec<(usize, f32)> = Vec::new();
            for group in range {
                Self::fill_group(group, &groups, image, &mask, strength, &mut writes);
            }
            writes
        });
        let mut result = image.clone();
        let pixels = result.pixels_mut();
        for (index, value) in writes.into_iter().flatten() {
            pixels[index] = value;
        }
        result
    }

    /// The stars of `original`: what `starless` took away, `max(original - starless, 0)`, with the size and metadata of
    /// `original`. A pixel without data in `original` is without data here too. Starless plus stars gives `original` back
    /// wherever the clamp at 0 did not act, which is every pixel a star's light lifted above the fill; a pixel the grain of
    /// the fill lifted above the original (a hair of noise, never a star) comes back as the fill. An error when `starless`
    /// does not have the layout of `original`.
    pub fn stars(
        original: &ImageBuffer,
        starless: &ImageBuffer,
    ) -> Result<ImageBuffer, ImageError> {
        if original.width() != starless.width()
            || original.height() != starless.height()
            || original.channel_count() != starless.channel_count()
        {
            return Err(ImageError::LayoutMismatch);
        }
        let mut result = original.clone();
        for (index, value) in result.pixels_mut().iter_mut().enumerate() {
            let before = original.pixels()[index];
            if before.is_nan() {
                continue;
            }
            *value = (before - starless.pixels()[index]).max(0.0);
        }
        Ok(result)
    }

    // MARK: Reach of bright stars

    /// `stars` with the width of the bright ones raised so that their mask reaches out to where the wings are gone.
    fn widened(stars: &[Star], image: &ImageBuffer) -> Vec<Star> {
        parallel::map_ranges(stars.len(), |range| {
            range
                .map(|index| {
                    let mut star = stars[index];
                    star.fwhm = Self::extended_width(&star, image);
                    star
                })
                .collect::<Vec<Star>>()
        })
        .into_iter()
        .flatten()
        .collect()
    }

    /// The star's FWHM, or for a bright star the width whose mask radius (`1.5 * FWHM`) reaches the first radius at which
    /// the median of the one-pixel ring around the star, and of the two rings after it, is within a quarter of the sky noise
    /// of the sky. The sky and its noise are the median and 1.4826 * MAD of the pixels in the outer quarter of the search
    /// window, which is `1 + 1.5 * log10(S/N)` times the nominal radius wide (at most 150 pixels). The brightness of a
    /// pixel is the mean of its channels.
    fn extended_width(star: &Star, image: &ImageBuffer) -> f32 {
        if star.is_large || !(star.snr >= Self::WING_SIGNAL_TO_NOISE) {
            return star.fwhm;
        }
        let nominal = StarMask::FWHM_MULTIPLE * f64::from(star.fwhm);
        let reach = (nominal * (1.0 + 1.5 * f64::from(star.snr).log10())).min(150.0);
        let limit = reach.ceil() as i64;
        let (width, height) = (image.width() as i64, image.height() as i64);
        let center_x = star.x.round() as i64;
        let center_y = star.y.round() as i64;
        let min_y = (center_y - limit).max(0);
        let max_y = (center_y + limit).min(height - 1);
        let min_x = (center_x - limit).max(0);
        let max_x = (center_x + limit).min(width - 1);
        if min_y > max_y || min_x > max_x {
            return star.fwhm;
        }

        let channels = image.channel_count();
        let plane = image.pixels_per_channel();
        let limit = limit as usize;
        let mut rings: Vec<Vec<f32>> = vec![Vec::new(); limit + 1];
        let mut outer: Vec<f32> = Vec::new();
        let outer_start = 0.75 * limit as f64;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dx = x as f64 - star.x;
                let dy = y as f64 - star.y;
                let distance = (dx * dx + dy * dy).sqrt();
                if !(distance <= limit as f64) {
                    continue;
                }
                let mut sum = 0.0_f32;
                for channel in 0..channels {
                    sum +=
                        image.pixels()[channel * plane + y as usize * width as usize + x as usize];
                }
                let value = sum / channels as f32;
                if value.is_nan() {
                    continue;
                }
                rings[distance as usize].push(value);
                if distance >= outer_start {
                    outer.push(value);
                }
            }
        }
        if outer.len() < 32 {
            return star.fwhm;
        }
        let sky = median(&mut outer).unwrap_or(0.0);
        for value in &mut outer {
            *value = (*value - sky).abs();
        }
        let noise = 1.4826 * median(&mut outer).unwrap_or(0.0);
        let threshold = sky + 0.25 * noise;

        let mut ring_median = |radius: usize| -> Option<f32> {
            if radius >= rings.len() || rings[radius].len() < 4 {
                return None;
            }
            median(&mut rings[radius])
        };
        let mut found = limit;
        let first = nominal as usize;
        for radius in first..(limit.saturating_sub(2)).max(first + 1) {
            let (Some(a), Some(b), Some(c)) = (
                ring_median(radius),
                ring_median(radius + 1),
                ring_median(radius + 2),
            ) else {
                continue;
            };
            if a < threshold && b < threshold && c < threshold {
                found = radius;
                break;
            }
        }
        star.fwhm
            .max((found as f64 / StarMask::FWHM_MULTIPLE) as f32)
    }

    // MARK: Fill

    /// Fills the pixels of one group into `writes` (all channels), window by window if the group is larger than
    /// `MAX_WINDOW`.
    fn fill_group(
        group: usize,
        groups: &MaskGroups,
        image: &ImageBuffer,
        mask: &[f32],
        strength: f32,
        writes: &mut Vec<(usize, f32)>,
    ) {
        let group_box = groups.boxes[group];
        let label = group as i32 + 1;
        let (width, height) = (image.width(), image.height());
        let side = group_box.width().max(group_box.height()) + 2;
        let margin = Self::MAX_MARGIN.min(side.max(8));
        let largest = group_box.width().max(group_box.height()).max(2);
        let levels = Self::MAX_LEVELS
            .min(3_usize.max((((largest as f64) / 2.0).log2().ceil() as i64 + 2).max(0) as usize));
        let mut window_y = group_box.min_y;
        while window_y <= group_box.max_y {
            let window_height = Self::MAX_WINDOW.min(group_box.max_y - window_y + 1);
            let mut window_x = group_box.min_x;
            while window_x <= group_box.max_x {
                let window_width = Self::MAX_WINDOW.min(group_box.max_x - window_x + 1);
                let write = GroupBox {
                    min_x: window_x,
                    max_x: window_x + window_width - 1,
                    min_y: window_y,
                    max_y: window_y + window_height - 1,
                };
                let crop = GroupBox {
                    min_x: write.min_x.saturating_sub(margin),
                    max_x: (write.max_x + margin).min(width - 1),
                    min_y: write.min_y.saturating_sub(margin),
                    max_y: (write.max_y + margin).min(height - 1),
                };
                Self::fill_window(
                    &write, &crop, label, levels, side, groups, image, mask, strength, writes,
                );
                window_x += window_width;
            }
            window_y += window_height;
        }
    }

    /// Fills the pixels of `write` that belong to the group `label`, from the data of `crop`.
    #[allow(clippy::too_many_arguments)]
    fn fill_window(
        write: &GroupBox,
        crop: &GroupBox,
        label: i32,
        levels: usize,
        side: usize,
        groups: &MaskGroups,
        image: &ImageBuffer,
        mask: &[f32],
        strength: f32,
        writes: &mut Vec<(usize, f32)>,
    ) {
        let width = image.width();
        let (crop_width, crop_height) = (crop.width(), crop.height());
        let count = crop_width * crop_height;
        let plane = image.pixels_per_channel();
        let pixels = image.pixels();

        // Certainty is shared by the channels: a pixel without data in any channel is unknown in all.
        let mut certainty = vec![0.0_f32; count];
        let mut known = 0_usize;
        for y in 0..crop_height {
            for x in 0..crop_width {
                let source = (crop.min_y + y) * width + crop.min_x + x;
                let has_data = (0..image.channel_count())
                    .all(|channel| !pixels[channel * plane + source].is_nan());
                if !has_data {
                    continue;
                }
                // Known only where the mask is (almost) 0: the light of a bright star in the ramp of the mask must not leak
                // into the fill.
                if !(mask[source] <= 0.01) {
                    continue;
                }
                certainty[y * crop_width + x] = 1.0;
                known += 1;
            }
        }
        // Nothing to learn from: leave the stars as they are.
        if known < 8 {
            return;
        }

        let mut certainties: Vec<Vec<f32>> = Vec::with_capacity(levels);
        let mut weights = certainty.clone();
        for level in 0..levels {
            weights = smoothed(&weights, crop_width, crop_height, 1 << level);
            certainties.push(weights.clone());
        }
        let top = levels - 1;
        // Pixels whose residual can be copied into a hole: known, with a mostly known neighbourhood at the grain level.
        let grain_level = 2;
        let is_grain_source: Vec<bool> = (0..count)
            .map(|index| certainty[index] > 0.999 && certainties[grain_level][index] > 0.95)
            .collect();
        let side = side as i64;
        let shifts: [(i64, i64); 8] = [
            (side, 0),
            (-side, 0),
            (0, side),
            (0, -side),
            (side, side),
            (-side, -side),
            (side, -side),
            (-side, side),
        ];

        for channel in 0..image.channel_count() {
            let start = channel * plane;
            let mut data = vec![0.0_f32; count];
            for y in 0..crop_height {
                for x in 0..crop_width {
                    if certainty[y * crop_width + x] > 0.0 {
                        data[y * crop_width + x] =
                            pixels[start + (crop.min_y + y) * width + crop.min_x + x];
                    }
                }
            }
            let mut numerators: Vec<Vec<f32>> = Vec::with_capacity(levels);
            let mut numerator: Vec<f32> = data.iter().zip(&certainty).map(|(d, c)| d * c).collect();
            for level in 0..levels {
                numerator = smoothed(&numerator, crop_width, crop_height, 1 << level);
                numerators.push(numerator.clone());
            }

            // Coarsest level: the average of what is known; where even that reaches nothing (a hole wider than the cascade),
            // the mean of the crop.
            let (mut mean_sum, mut mean_weight) = (0.0_f64, 0.0_f64);
            for index in 0..count {
                mean_sum += f64::from(data[index] * certainty[index]);
                mean_weight += f64::from(certainty[index]);
            }
            let crop_mean = (mean_sum / mean_weight) as f32;
            let mut estimate = vec![0.0_f32; count];
            for index in 0..count {
                let reached = certainties[top][index];
                estimate[index] = if reached > 1e-4 {
                    numerators[top][index] / reached
                } else {
                    crop_mean
                };
            }
            for level in (0..top).rev() {
                for index in 0..count {
                    estimate[index] = numerators[level][index]
                        + (1.0 - certainties[level][index].min(1.0)) * estimate[index];
                }
            }

            let sigma = Self::noise_sigma(&data, &certainty, &numerators[0], &certainties[0]);
            // High-pass residual at the grain level, where it can be trusted.
            let mut residual = vec![0.0_f32; count];
            let mut sample: Vec<f32> = Vec::new();
            for index in 0..count {
                if is_grain_source[index] {
                    residual[index] = data[index]
                        - numerators[grain_level][index] / certainties[grain_level][index];
                    sample.push(residual[index]);
                }
            }
            // Only residuals that look like grain are copied: a faint star or a defect nearby would be copied with it.
            let mut grain_limit = 0.0_f32;
            if sample.len() >= 32 {
                let middle = median(&mut sample).unwrap_or(0.0);
                for value in &mut sample {
                    *value = (*value - middle).abs();
                }
                grain_limit =
                    Self::GRAIN_LIMIT_FACTOR * 1.4826 * median(&mut sample).unwrap_or(0.0);
            }

            for y in write.min_y..=write.max_y {
                for x in write.min_x..=write.max_x {
                    let source = y * width + x;
                    if groups.labels[source] != label {
                        continue;
                    }
                    let weight = strength * mask[source].min(1.0);
                    if !(weight > 0.0) {
                        continue;
                    }
                    let before = pixels[start + source];
                    if before.is_nan() {
                        continue;
                    }
                    let local_x = (x - crop.min_x) as i64;
                    let local_y = (y - crop.min_y) as i64;
                    let local = local_y as usize * crop_width + local_x as usize;
                    let mut grain: f32 = if sigma > 0.0 {
                        sigma * Self::gaussian(x, y, width, channel)
                    } else {
                        0.0
                    };
                    for &(shift_x, shift_y) in &shifts {
                        let (source_x, source_y) = (local_x + shift_x, local_y + shift_y);
                        if source_x < 0
                            || source_y < 0
                            || source_x >= crop_width as i64
                            || source_y >= crop_height as i64
                        {
                            continue;
                        }
                        let candidate = source_y as usize * crop_width + source_x as usize;
                        if is_grain_source[candidate] && residual[candidate].abs() <= grain_limit {
                            grain = residual[candidate];
                            break;
                        }
                    }
                    writes.push((
                        start + source,
                        before + weight * (estimate[local] + grain - before),
                    ));
                }
            }
        }
    }

    /// Sigma of the noise of the unmasked pixels of a crop: 1.4826 * MAD of the first detail layer over the pixels whose
    /// 5 x 5 neighbourhood is fully known, divided by the layer's response to white noise. 0 when too few such pixels
    /// exist.
    fn noise_sigma(data: &[f32], certainty: &[f32], numerator: &[f32], weights: &[f32]) -> f32 {
        let mut detail: Vec<f32> = Vec::with_capacity(data.len());
        for index in 0..data.len() {
            if certainty[index] > 0.999 && weights[index] > 0.999 {
                detail.push(data[index] - numerator[index] / weights[index]);
            }
        }
        if detail.len() < 32 {
            return 0.0;
        }
        let middle = median(&mut detail).unwrap_or(0.0);
        for value in &mut detail {
            *value = (*value - middle).abs();
        }
        1.4826 * median(&mut detail).unwrap_or(0.0) / StarletTransform::NOISE_RATIOS[0]
    }

    /// A standard normal number that depends only on the position and the channel (Box-Muller on a hash), limited to +-3.
    fn gaussian(x: usize, y: usize, width: usize, channel: usize) -> f32 {
        let mut state = ((y * width + x) as u64)
            .wrapping_add((channel as u64) << 40)
            .wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut next = || -> u64 {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let first = ((next() >> 11) + 1) as f64 / (1_u64 << 53) as f64;
        let second = (next() >> 11) as f64 / (1_u64 << 53) as f64;
        let value = (-2.0 * first.ln()).sqrt() * (2.0 * std::f64::consts::PI * second).cos();
        value.clamp(-3.0, 3.0) as f32
    }
}
