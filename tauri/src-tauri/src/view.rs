//! Rendering of the visible part of an image to 8-bit RGBA: the model of Siderea Show (`crates/core/src/render.rs` there).
//!
//! The window never holds the image. It asks for the part it shows, in device pixels, and gets exactly that many RGBA bytes.
//! Below 100 % a pyramid of coarser levels (2x2 box means) keeps every step cheap; from 100 % up the image is sampled by nearest
//! neighbour. The stretch and the 8-bit conversion are the display code of stack-core (`ImageBuffer::display_rgba8`).

use std::fmt;
use std::sync::{Arc, OnceLock};

use rayon::prelude::*;
use stack_core::{DisplayStretch, ImageBuffer};

/// Largest accepted output in pixels (64 M pixels = 256 MB of RGBA).
pub const MAX_OUTPUT_PIXELS: u64 = 64_000_000;
/// Largest accepted output width or height.
pub const MAX_OUTPUT_EDGE: u32 = 32_768;
/// Coarser levels are built until the long edge is at most this many pixels.
const PYRAMID_MIN_EDGE: usize = 256;
/// Rows that one task converts at once: large enough to make `display_rgba8` worth a call, small enough to spread over the cores.
const BAND_ROWS: usize = 16;

/// Which part of the image to render. `(x0, y0)` is the image position shown at the top-left output pixel, `scale` the output pixels
/// per image pixel (1.0 = 100 %). Output pixel `(i, j)` samples the image point `(x0 + (i + 0.5) / scale, y0 + (j + 0.5) / scale)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewRequest {
    pub x0: f64,
    pub y0: f64,
    pub scale: f64,
    pub out_w: u32,
    pub out_h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewError {
    InvalidScale,
    InvalidOrigin,
    TooLarge,
}

impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ViewError::InvalidScale => "The zoom factor must be a positive, finite number.",
            ViewError::InvalidOrigin => "The view origin must be a finite number.",
            ViewError::TooLarge => {
                "The requested view is larger than 64 million pixels or wider than 32768 pixels."
            }
        })
    }
}

impl std::error::Error for ViewError {}

/// One coarser level: planar like an `ImageBuffer`, width and height rounded up.
struct Level {
    width: usize,
    height: usize,
    planes: Vec<f32>,
}

/// An image and its coarser levels. Level 0 is the image itself, shared and never copied; the other levels add about a third.
/// A level is made when a view first needs it (SIDEREA-263): [`Pyramid::new`] makes them all at once, [`Pyramid::lazy`] none, so a
/// picture that is shown at 100 % or more (the live preview at Fit) never pays for them.
pub struct Pyramid {
    base: Arc<ImageBuffer>,
    coarse: Vec<OnceLock<Level>>,
}

/// The mean of the finite values of one 2x2 block (NaN when there is none); a block at an odd edge has fewer values.
fn block_mean(values: [Option<f32>; 4]) -> f32 {
    let (mut sum, mut count) = (0.0_f32, 0_u32);
    for value in values.into_iter().flatten() {
        if value.is_finite() {
            sum += value;
            count += 1;
        }
    }
    if count == 0 {
        f32::NAN
    } else {
        sum / count as f32
    }
}

/// Halves every channel of a planar level by a 2x2 box mean, rows in parallel.
fn halve(planes: &[f32], width: usize, height: usize, channels: usize) -> Level {
    let (new_width, new_height) = (width.div_ceil(2), height.div_ceil(2));
    let mut out = vec![0.0_f32; new_width * new_height * channels];
    stack_core::threads::install(|| {
        out.par_chunks_mut(new_width)
            .enumerate()
            .for_each(|(row_index, row)| {
                let (channel, j) = (row_index / new_height, row_index % new_height);
                let plane = &planes[channel * width * height..(channel + 1) * width * height];
                let top = &plane[2 * j * width..(2 * j + 1) * width];
                let bottom =
                    (2 * j + 1 < height).then(|| &plane[(2 * j + 1) * width..(2 * j + 2) * width]);
                for (i, value) in row.iter_mut().enumerate() {
                    let x = 2 * i;
                    let has_right = x + 1 < width;
                    *value = block_mean([
                        Some(top[x]),
                        has_right.then(|| top[x + 1]),
                        bottom.map(|b| b[x]),
                        bottom.filter(|_| has_right).map(|b| b[x + 1]),
                    ]);
                }
            });
    });
    Level {
        width: new_width,
        height: new_height,
        planes: out,
    }
}

impl Pyramid {
    /// All coarser levels made at once.
    pub fn new(image: Arc<ImageBuffer>) -> Pyramid {
        let pyramid = Pyramid::lazy(image);
        for index in 0..pyramid.coarse.len() {
            pyramid.coarse_level(index);
        }
        pyramid
    }

    /// No coarser level made yet; each is made the first time a view samples it (and the ones above it, which it is made from).
    pub fn lazy(image: Arc<ImageBuffer>) -> Pyramid {
        let (mut width, mut height) = (image.width(), image.height());
        let mut levels = 0;
        while width.max(height) > PYRAMID_MIN_EDGE {
            (width, height) = (width.div_ceil(2), height.div_ceil(2));
            levels += 1;
        }
        Pyramid {
            base: image,
            coarse: (0..levels).map(|_| OnceLock::new()).collect(),
        }
    }

    #[cfg(test)]
    fn image(&self) -> &Arc<ImageBuffer> {
        &self.base
    }

    /// How many coarser levels exist in memory now.
    #[cfg(test)]
    fn built_levels(&self) -> usize {
        self.coarse
            .iter()
            .filter(|level| level.get().is_some())
            .count()
    }

    /// Coarse level `index` (0 is half the size of the image), made from the one above it on first use.
    fn coarse_level(&self, index: usize) -> &Level {
        self.coarse[index].get_or_init(|| {
            let channels = self.base.channel_count();
            match index {
                0 => halve(
                    self.base.pixels(),
                    self.base.width(),
                    self.base.height(),
                    channels,
                ),
                _ => {
                    let above = self.coarse_level(index - 1);
                    halve(&above.planes, above.width, above.height, channels)
                }
            }
        })
    }

    /// The planes and size of a level; level 0 is the image.
    fn level(&self, level: usize) -> (&[f32], usize, usize) {
        match level {
            0 => (self.base.pixels(), self.base.width(), self.base.height()),
            l => {
                let coarse = self.coarse_level(l - 1);
                (&coarse.planes, coarse.width, coarse.height)
            }
        }
    }
}

/// The source pixels of one output pixel along one axis. No entries: the output pixel lies outside the image.
#[derive(Clone, Copy)]
struct AxisTap {
    first: usize,
    len: usize,
}

struct Axis {
    taps: Vec<AxisTap>,
    /// (index in the sampled level, weight); the weights of one tap sum to 1.
    entries: Vec<(usize, f32)>,
}

impl Axis {
    fn entries(&self, tap: AxisTap) -> &[(usize, f32)] {
        &self.entries[tap.first..tap.first + tap.len]
    }
}

/// Overlaps shorter than this (in level-0 pixels) are floating point noise at the edge of a footprint.
const MIN_OVERLAP: f64 = 1e-9;

/// The taps for `count` output pixels along one axis. `dim` is the level-0 size, `level_dim` the size of the sampled level, `factor` the
/// level-0 pixels per level pixel. With `area`, an output pixel averages the level pixels under its footprint
/// `[p - 0.5 / scale, p + 0.5 / scale]`, each weighted by the length of its overlap, so no image pixel is skipped whatever the phase.
/// Without, it is the one level pixel that contains the point `p` (nearest neighbour).
fn build_axis(
    origin: f64,
    scale: f64,
    count: u32,
    dim: usize,
    level_dim: usize,
    factor: f64,
    area: bool,
) -> Axis {
    let mut taps = Vec::with_capacity(count as usize);
    let mut entries: Vec<(usize, f32)> = Vec::new();
    let (extent, half, last) = (dim as f64, 0.5 / scale, level_dim - 1);
    for k in 0..count {
        let p = origin + (f64::from(k) + 0.5) / scale;
        let first = entries.len();
        if !(p >= 0.0 && p < extent) {
            taps.push(AxisTap { first, len: 0 });
            continue;
        }
        if area {
            let (lo, hi) = ((p - half).max(0.0), (p + half).min(extent));
            let from = ((lo / factor) as usize).min(last);
            let to = ((hi / factor).ceil() as usize).clamp(from + 1, level_dim);
            let mut total = 0.0_f64;
            for j in from..to {
                let overlap = hi.min((j + 1) as f64 * factor) - lo.max(j as f64 * factor);
                if overlap > MIN_OVERLAP {
                    entries.push((j, overlap as f32));
                    total += overlap;
                }
            }
            if entries.len() == first {
                entries.push((from, 1.0));
            } else {
                let inverse = (1.0 / total) as f32;
                entries[first..]
                    .iter_mut()
                    .for_each(|entry| entry.1 *= inverse);
            }
        } else {
            entries.push(((p as usize).min(last), 1.0));
        }
        taps.push(AxisTap {
            first,
            len: entries.len() - first,
        });
    }
    Axis { taps, entries }
}

/// The finest level that is not finer than needed: the largest `L` with `2^L <= 1 / scale`, at most `max_level`.
fn level_for_scale(scale: f64, max_level: usize) -> usize {
    if scale >= 1.0 {
        return 0;
    }
    let inverse = 1.0 / scale * (1.0 + 1e-9);
    let mut level = 0;
    while level < max_level && 2.0_f64.powi(level as i32 + 1) <= inverse {
        level += 1;
    }
    level
}

/// The weighted mean of the source pixels under one output pixel; non-finite pixels are left out (NaN when none is finite).
#[inline(always)]
fn sample(plane: &[f32], width: usize, columns: &[(usize, f32)], rows: &[(usize, f32)]) -> f32 {
    if let ([(x, _)], [(y, _)]) = (columns, rows) {
        return plane[y * width + x];
    }
    let (mut sum, mut total) = (0.0_f32, 0.0_f32);
    for &(y, row_weight) in rows {
        let row = &plane[y * width..(y + 1) * width];
        for &(x, column_weight) in columns {
            let value = row[x];
            if value.is_finite() {
                let weight = column_weight * row_weight;
                sum += value * weight;
                total += weight;
            }
        }
    }
    if total > 0.0 { sum / total } else { f32::NAN }
}

fn check_request(request: &ViewRequest) -> Result<(), ViewError> {
    if !request.scale.is_finite() || request.scale <= 0.0 {
        return Err(ViewError::InvalidScale);
    }
    if !request.x0.is_finite() || !request.y0.is_finite() {
        return Err(ViewError::InvalidOrigin);
    }
    if request.out_w > MAX_OUTPUT_EDGE
        || request.out_h > MAX_OUTPUT_EDGE
        || u64::from(request.out_w) * u64::from(request.out_h) > MAX_OUTPUT_PIXELS
    {
        return Err(ViewError::TooLarge);
    }
    Ok(())
}

/// Renders the view to `out_w * out_h * 4` bytes of sRGB RGBA, top row first. Pixels outside the image are transparent (all four
/// bytes 0), the rest is opaque. `stretch` has one entry per channel of the image.
pub fn render_rgba(
    pyramid: &Pyramid,
    stretch: &DisplayStretch,
    request: &ViewRequest,
) -> Result<Vec<u8>, ViewError> {
    check_request(request)?;
    let (out_w, out_h) = (request.out_w as usize, request.out_h as usize);
    if out_w == 0 || out_h == 0 {
        return Ok(Vec::new());
    }
    let channels = pyramid.base.channel_count();
    let area = request.scale < 1.0;
    let level = level_for_scale(request.scale, pyramid.coarse.len());
    let (planes, level_w, level_h) = pyramid.level(level);
    let factor = (1_u64 << level) as f64;
    let xs = build_axis(
        request.x0,
        request.scale,
        request.out_w,
        pyramid.base.width(),
        level_w,
        factor,
        area,
    );
    let ys = build_axis(
        request.y0,
        request.scale,
        request.out_h,
        pyramid.base.height(),
        level_h,
        factor,
        area,
    );

    let mut out = vec![0_u8; out_w * out_h * 4];
    stack_core::threads::install(|| {
        out.par_chunks_mut(out_w * 4 * BAND_ROWS)
            .enumerate()
            .for_each(|(band, bytes)| {
                let first_row = band * BAND_ROWS;
                let rows = bytes.len() / (out_w * 4);
                // The band as a small planar image, so the stretch and the sRGB conversion are those of stack-core.
                let mut values = vec![f32::NAN; out_w * rows * channels];
                for channel in 0..channels {
                    let plane =
                        &planes[channel * level_w * level_h..(channel + 1) * level_w * level_h];
                    for row in 0..rows {
                        let tap_y = ys.taps[first_row + row];
                        if tap_y.len == 0 {
                            continue;
                        }
                        let source_rows = ys.entries(tap_y);
                        let target = &mut values
                            [(channel * rows + row) * out_w..(channel * rows + row + 1) * out_w];
                        for (value, &tap_x) in target.iter_mut().zip(&xs.taps) {
                            if tap_x.len > 0 {
                                *value = sample(plane, level_w, xs.entries(tap_x), source_rows);
                            }
                        }
                    }
                }
                let Ok(band_image) = ImageBuffer::new(out_w, rows, channels, values) else {
                    return;
                };
                let Ok(converted) = band_image.display_rgba8(Some(stretch)) else {
                    return;
                };
                bytes.copy_from_slice(&converted);
                // Outside the image: transparent, so the window shows its canvas.
                for row in 0..rows {
                    let line = &mut bytes[row * out_w * 4..(row + 1) * out_w * 4];
                    if ys.taps[first_row + row].len == 0 {
                        line.fill(0);
                        continue;
                    }
                    for (pixel, &tap_x) in line.as_chunks_mut::<4>().0.iter_mut().zip(&xs.taps) {
                        if tap_x.len == 0 {
                            pixel.fill(0);
                        }
                    }
                }
            });
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stack_core::StretchChannel;

    /// A stretch that maps linear 0...1 to 0...1 unchanged (midtones 0.5 is the identity of the transfer curve).
    fn identity(channels: usize) -> DisplayStretch {
        DisplayStretch {
            channels: vec![
                StretchChannel {
                    shadows: 0.0,
                    midtones: 0.5,
                    highlights: 1.0
                };
                channels
            ],
        }
    }

    fn mono(width: usize, height: usize, value: impl Fn(usize, usize) -> f32) -> Arc<ImageBuffer> {
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| value(x, y))
            .collect();
        Arc::new(ImageBuffer::new(width, height, 1, pixels).expect("a valid image"))
    }

    fn request(x0: f64, y0: f64, scale: f64, out_w: u32, out_h: u32) -> ViewRequest {
        ViewRequest {
            x0,
            y0,
            scale,
            out_w,
            out_h,
        }
    }

    #[test]
    fn a_pyramid_halves_until_the_long_edge_fits() {
        let pyramid = Pyramid::new(mono(1000, 600, |_, _| 0.5));
        let sizes: Vec<_> = (0..pyramid.coarse.len())
            .map(|index| {
                let level = pyramid.coarse_level(index);
                (level.width, level.height)
            })
            .collect();
        assert_eq!(sizes, vec![(500, 300), (250, 150)]);
    }

    #[test]
    fn a_lazy_pyramid_makes_a_level_when_a_view_first_needs_it() {
        let image = mono(2000, 1000, |x, y| ((x * 3 + y * 5) % 17) as f32 / 17.0);
        let eager = Pyramid::new(image.clone());
        assert_eq!(eager.built_levels(), eager.coarse.len());
        assert_eq!(eager.coarse.len(), 3);
        let lazy = Pyramid::lazy(image);
        assert_eq!(lazy.built_levels(), 0);
        // At 100 % and above only the image is sampled.
        render_rgba(&lazy, &identity(1), &request(0.0, 0.0, 1.0, 64, 64)).unwrap();
        assert_eq!(lazy.built_levels(), 0);
        // At 30 % level 1 (half the size) is sampled: one coarse level, made from the image.
        let view = request(10.0, 10.0, 0.3, 64, 64);
        let rgba = render_rgba(&lazy, &identity(1), &view).unwrap();
        assert_eq!(lazy.built_levels(), 1);
        assert_eq!(rgba, render_rgba(&eager, &identity(1), &view).unwrap());
        // At 12 % level 3 is sampled: the two levels between are made on the way.
        let view = request(0.0, 0.0, 0.12, 64, 64);
        let rgba = render_rgba(&lazy, &identity(1), &view).unwrap();
        assert_eq!(lazy.built_levels(), 3);
        assert_eq!(rgba, render_rgba(&eager, &identity(1), &view).unwrap());
    }

    #[test]
    fn a_coarse_level_is_the_mean_of_two_by_two_blocks_and_odd_edges_use_what_exists() {
        let image = mono(300, 300, |x, y| if x < 150 && y < 150 { 1.0 } else { 0.0 });
        let level = halve(image.pixels(), 300, 300, 1);
        assert_eq!((level.width, level.height), (150, 150));
        assert_eq!(level.planes[0], 1.0);
        assert_eq!(level.planes[149], 0.0);
        let odd = halve(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0], 3, 3, 1);
        assert_eq!(odd.planes, vec![3.0, 4.5, 7.5, 9.0]);
    }

    #[test]
    fn at_100_percent_every_output_pixel_is_its_image_pixel() {
        let pyramid = Pyramid::new(mono(4, 2, |x, y| (x + 4 * y) as f32 / 10.0));
        let rgba =
            render_rgba(&pyramid, &identity(1), &request(0.0, 0.0, 1.0, 4, 2)).expect("renders");
        for (index, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
            let expected = pyramid.image().pixels()[index];
            // sRGB of the linear value, as stack-core encodes it.
            let encoded = ImageBuffer::new(1, 1, 1, vec![expected])
                .unwrap()
                .display_rgba8(Some(&identity(1)))
                .unwrap();
            assert_eq!(pixel, &encoded[..4], "pixel {index}");
        }
    }

    #[test]
    fn zoomed_in_pixels_repeat_by_nearest_neighbour() {
        let pyramid = Pyramid::new(mono(2, 1, |x, _| x as f32));
        let rgba =
            render_rgba(&pyramid, &identity(1), &request(0.0, 0.0, 3.0, 6, 1)).expect("renders");
        let reds: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
        assert_eq!(reds, vec![0, 0, 0, 255, 255, 255]);
    }

    #[test]
    fn pixels_outside_the_image_are_transparent_and_inside_opaque() {
        let pyramid = Pyramid::new(mono(2, 2, |_, _| 1.0));
        let rgba =
            render_rgba(&pyramid, &identity(1), &request(-1.0, -1.0, 1.0, 4, 4)).expect("renders");
        let alpha = |x: usize, y: usize| rgba[(y * 4 + x) * 4 + 3];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(1, 1), 255);
        assert_eq!(alpha(2, 2), 255);
        assert_eq!(alpha(3, 3), 0);
        // Inside the rows of the image but left or right of it.
        assert_eq!(alpha(0, 1), 0);
        assert_eq!(alpha(3, 2), 0);
        assert_eq!(&rgba[0..4], &[0, 0, 0, 0]);
        assert_eq!(&rgba[(4 + 3) * 4..(4 + 3) * 4 + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn the_level_is_the_coarsest_that_is_not_coarser_than_needed() {
        assert_eq!(level_for_scale(1.0, 5), 0);
        assert_eq!(level_for_scale(2.0, 5), 0);
        assert_eq!(level_for_scale(0.7, 5), 0);
        assert_eq!(level_for_scale(0.5, 5), 1);
        assert_eq!(level_for_scale(0.3, 5), 1);
        assert_eq!(level_for_scale(0.25, 5), 2);
        assert_eq!(level_for_scale(0.001, 3), 3);
    }

    #[test]
    fn zoomed_out_averages_instead_of_skipping_pixels() {
        // Alternating columns of 0 and 1 at 50 %: every output pixel is the mean, 0.5, in either phase.
        let pyramid = Pyramid::new(mono(8, 8, |x, _| (x % 2) as f32));
        for phase in [0.0, 1.0] {
            let rgba = render_rgba(&pyramid, &identity(1), &request(phase, 0.0, 0.5, 3, 3))
                .expect("renders");
            let values: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
            assert!(
                values.iter().all(|&v| v == values[0] && v > 100 && v < 200),
                "{values:?} at phase {phase}"
            );
        }
    }

    #[test]
    fn a_color_image_keeps_its_channels() {
        let mut pixels = vec![0.0_f32; 3];
        pixels[0] = 1.0;
        let image = Arc::new(ImageBuffer::new(1, 1, 3, pixels).unwrap());
        let rgba = render_rgba(
            &Pyramid::new(image),
            &identity(3),
            &request(0.0, 0.0, 1.0, 1, 1),
        )
        .expect("renders");
        assert_eq!(rgba, vec![255, 0, 0, 255]);
    }

    #[test]
    fn a_large_image_renders_the_same_through_its_pyramid_as_a_box_mean_of_the_image() {
        // 1024 x 1024 at 25 %: level 2 holds the mean of 4 x 4 blocks, which is what the output pixel is.
        let image = mono(
            1024,
            1024,
            |x, y| if (x / 4 + y / 4) % 2 == 0 { 1.0 } else { 0.0 },
        );
        let pyramid = Pyramid::new(image);
        let rgba =
            render_rgba(&pyramid, &identity(1), &request(0.0, 0.0, 0.25, 8, 1)).expect("renders");
        let reds: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
        assert_eq!(reds, vec![255, 0, 255, 0, 255, 0, 255, 0]);
    }

    #[test]
    fn an_invalid_request_is_an_error() {
        let pyramid = Pyramid::new(mono(2, 2, |_, _| 0.0));
        let stretch = identity(1);
        assert_eq!(
            render_rgba(&pyramid, &stretch, &request(0.0, 0.0, 0.0, 1, 1)),
            Err(ViewError::InvalidScale)
        );
        assert_eq!(
            render_rgba(&pyramid, &stretch, &request(f64::NAN, 0.0, 1.0, 1, 1)),
            Err(ViewError::InvalidOrigin)
        );
        assert_eq!(
            render_rgba(&pyramid, &stretch, &request(0.0, 0.0, 1.0, 40_000, 1)),
            Err(ViewError::TooLarge)
        );
        assert_eq!(
            render_rgba(&pyramid, &stretch, &request(0.0, 0.0, 1.0, 0, 5)),
            Ok(Vec::new())
        );
    }
}
