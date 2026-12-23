//! The painted mask laid over a tile (SIDEREA-249): the picture that shows what a step through the mask will leave alone
//! (Swift: `MaskOverlay` and `MaskOverlayStyle`; the pure maths there is `stack_core::MaskOverlay`, which builds a picture of
//! the whole image). A tile only needs the pixels it shows, so this samples the mask per output pixel instead and blends the tint
//! over the tile, nearest neighbour like the image from 100 % up.

use serde::Deserialize;
use stack_core::PaintedMask;

/// The tint of the overlay as the window sends it (the `maskTint` token and its opacity, sRGB 0...1), and which side of the
/// painted mask the step works on.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskTintDto {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub opacity: f32,
    /// The step works outside the painted part (`outsidePainted`): the painted part is what is protected then.
    #[serde(default)]
    pub outside: bool,
}

fn unit(value: f32) -> f32 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}

/// Blends the tint over `rgba` (`out_w * out_h * 4` bytes, straight alpha as the tile has it). A pixel is protected by
/// `1 - mask` (`mask` for the outside kind), the tint covers it with `protected * opacity`; a pixel of the tile that is
/// transparent (outside the image) stays so. `x0`, `y0` and `scale` are those of the tile request, in image pixels.
pub fn composite_mask(
    rgba: &mut [u8],
    out_w: u32,
    out_h: u32,
    (x0, y0, scale): (f64, f64, f64),
    mask: &PaintedMask,
    tint: MaskTintDto,
) {
    let (out_w, out_h) = (out_w as usize, out_h as usize);
    if rgba.len() != out_w * out_h * 4 || !(scale.is_finite() && scale > 0.0) {
        return;
    }
    let opacity = unit(tint.opacity);
    let colour = [unit(tint.red), unit(tint.green), unit(tint.blue)].map(|c| c * 255.0);
    let (width, height) = (mask.width() as i64, mask.height() as i64);
    let values = mask.values();
    let column_of = |i: usize| ((x0 + (i as f64 + 0.5) / scale).floor() as i64).clamp(-1, width);
    let columns: Vec<i64> = (0..out_w).map(column_of).collect();
    for j in 0..out_h {
        let row = ((y0 + (j as f64 + 0.5) / scale).floor() as i64).clamp(-1, height);
        if row < 0 || row >= height {
            continue;
        }
        for (i, &column) in columns.iter().enumerate() {
            if column < 0 || column >= width {
                continue;
            }
            let weight = unit(values[(row * width + column) as usize]);
            let protected = if tint.outside { weight } else { 1.0 - weight };
            let alpha = protected * opacity;
            if alpha <= 0.0 {
                continue;
            }
            let at = (j * out_w + i) * 4;
            if rgba[at + 3] == 0 {
                continue;
            }
            for (channel, tint_value) in colour.iter().enumerate() {
                let below = f32::from(rgba[at + channel]);
                rgba[at + channel] = (tint_value * alpha + below * (1.0 - alpha)).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tint(outside: bool) -> MaskTintDto {
        MaskTintDto {
            red: 1.0,
            green: 0.0,
            blue: 0.0,
            opacity: 0.5,
            outside,
        }
    }

    fn grey_tile(width: usize, height: usize) -> Vec<u8> {
        [100_u8, 100, 100, 255].repeat(width * height)
    }

    #[test]
    fn tints_what_the_mask_protects() {
        // Left pixel painted (1: the step works there), right pixel not (0: protected).
        let mask = PaintedMask::from_values(2, 1, vec![1.0, 0.0]).unwrap();
        let mut tile = grey_tile(2, 1);
        composite_mask(&mut tile, 2, 1, (0.0, 0.0, 1.0), &mask, tint(false));
        assert_eq!(
            &tile[0..4],
            &[100, 100, 100, 255],
            "the worked-on pixel is untouched"
        );
        // Half of the red tint over grey 100: 255 * 0.5 + 100 * 0.5 = 177.5, green and blue 50.
        assert_eq!(&tile[4..8], &[178, 50, 50, 255]);
    }

    #[test]
    fn the_outside_kind_protects_the_painted_part() {
        let mask = PaintedMask::from_values(2, 1, vec![1.0, 0.0]).unwrap();
        let mut tile = grey_tile(2, 1);
        composite_mask(&mut tile, 2, 1, (0.0, 0.0, 1.0), &mask, tint(true));
        assert_eq!(&tile[0..4], &[178, 50, 50, 255]);
        assert_eq!(&tile[4..8], &[100, 100, 100, 255]);
    }

    #[test]
    fn follows_the_zoom_and_leaves_transparent_pixels_alone() {
        // At 2x, output pixels 0 and 1 show image pixel 0, 2 and 3 show pixel 1; output pixel 3 lies outside the image.
        let mask = PaintedMask::from_values(2, 1, vec![1.0, 0.0]).unwrap();
        let mut tile = grey_tile(4, 1);
        tile[15] = 0;
        composite_mask(&mut tile, 4, 1, (0.0, 0.0, 2.0), &mask, tint(false));
        assert_eq!(&tile[0..4], &[100, 100, 100, 255]);
        assert_eq!(&tile[4..8], &[100, 100, 100, 255]);
        assert_eq!(&tile[8..12], &[178, 50, 50, 255]);
        assert_eq!(&tile[12..16], &[100, 100, 100, 0]);
    }
}
