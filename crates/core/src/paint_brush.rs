//! Swift: `PaintBrush` and `PaintStroke`, the brush of the painted mask.

use crate::painted_mask::{MaskRegion, PaintedMask};

/// What a brush does to the mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintMode {
    /// Raises the mask towards 1.
    Paint,
    /// Lowers the mask towards 0.
    Erase,
}

/// The brush of the painted mask: a tool and its three settings. Pure values; the front end only supplies points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintBrush {
    mode: PaintMode,
    size: f64,
    softness: f64,
    opacity: f64,
}

impl PaintBrush {
    /// Diameter of the brush in image pixels, lowest and highest.
    pub const SIZE_RANGE: (f64, f64) = (1.0, 1000.0);
    /// 0 is a hard edge (one pixel of smoothing), 1 lets the whole radius fade out from the centre.
    pub const SOFTNESS_RANGE: (f64, f64) = (0.0, 1.0);
    /// How far one stroke can take a pixel towards 1 (paint) or 0 (erase): 1 reaches it, 0.3 gets 30 % of the way.
    pub const OPACITY_RANGE: (f64, f64) = (0.01, 1.0);
    pub const DEFAULT_SIZE: f64 = 80.0;
    pub const DEFAULT_SOFTNESS: f64 = 0.5;
    pub const DEFAULT_OPACITY: f64 = 1.0;

    /// Values outside the ranges (and NaN) are brought back into them.
    pub fn new(mode: PaintMode, size: f64, softness: f64, opacity: f64) -> PaintBrush {
        PaintBrush {
            mode,
            size: clamped(size, Self::SIZE_RANGE, Self::DEFAULT_SIZE),
            softness: clamped(softness, Self::SOFTNESS_RANGE, Self::DEFAULT_SOFTNESS),
            opacity: clamped(opacity, Self::OPACITY_RANGE, Self::DEFAULT_OPACITY),
        }
    }

    pub fn mode(&self) -> PaintMode {
        self.mode
    }

    pub fn size(&self) -> f64 {
        self.size
    }

    pub fn softness(&self) -> f64 {
        self.softness
    }

    pub fn opacity(&self) -> f64 {
        self.opacity
    }

    pub fn setting_mode(&self, mode: PaintMode) -> PaintBrush {
        PaintBrush::new(mode, self.size, self.softness, self.opacity)
    }

    pub fn setting_size(&self, size: f64) -> PaintBrush {
        PaintBrush::new(self.mode, size, self.softness, self.opacity)
    }

    pub fn setting_softness(&self, softness: f64) -> PaintBrush {
        PaintBrush::new(self.mode, self.size, softness, self.opacity)
    }

    pub fn setting_opacity(&self, opacity: f64) -> PaintBrush {
        PaintBrush::new(self.mode, self.size, self.softness, opacity)
    }

    /// How much of the brush reaches a pixel `distance` away from its centre line, 0...1: 1 in the core, 0 from the radius
    /// on, a smooth ramp between, as wide as `softness` of the radius (at least one pixel, so a hard edge is not jagged).
    pub fn falloff(&self, distance: f64) -> f64 {
        let radius = self.size / 2.0;
        let ramp = (radius * self.softness).max(1.0_f64.min(radius));
        let t = ((radius - distance) / ramp).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

impl Default for PaintBrush {
    fn default() -> PaintBrush {
        PaintBrush::new(
            PaintMode::Paint,
            Self::DEFAULT_SIZE,
            Self::DEFAULT_SOFTNESS,
            Self::DEFAULT_OPACITY,
        )
    }
}

fn clamped(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(range.0, range.1)
    } else {
        fallback
    }
}

/// One brush stroke on a [`PaintedMask`], from the mouse going down to it coming up. Points are image positions in pixels,
/// with the centre of pixel (i, j) at (i + 0.5, j + 0.5), so they are the view's coordinates divided by nothing but the
/// zoom.
///
/// A stroke does not build up where it crosses itself: every pixel takes the strongest reach any part of the stroke had,
/// then the opacity, and that is blended into the mask as it was before the stroke
/// (`value = before + (target - before) * reach`). Dragging slowly therefore paints the same as dragging fast, and an
/// opacity of 0.3 stays at 0.3 however often the brush passes.
#[derive(Debug, Clone)]
pub struct PaintStroke {
    brush: PaintBrush,
    /// The mask when the stroke began.
    before: PaintedMask,
    /// The mask with the stroke so far.
    mask: PaintedMask,
    /// The pixels the stroke may have changed so far; `None` until the first point.
    dirty: Option<MaskRegion>,
    /// The strongest reach per pixel in 1/255 steps (the brush's falloff, before the opacity).
    reach: Vec<u8>,
    last: Option<(f64, f64)>,
}

/// `value` rounded down and brought into a range an `i64` pixel coordinate can hold.
fn pixel_floor(value: f64) -> i64 {
    value.floor().clamp(-1.0e12, 1.0e12) as i64
}

impl PaintStroke {
    pub fn new(brush: PaintBrush, mask: &PaintedMask) -> PaintStroke {
        PaintStroke {
            brush,
            before: mask.clone(),
            mask: mask.clone(),
            dirty: None,
            reach: vec![0; mask.width() * mask.height()],
            last: None,
        }
    }

    pub fn brush(&self) -> &PaintBrush {
        &self.brush
    }

    pub fn before(&self) -> &PaintedMask {
        &self.before
    }

    pub fn mask(&self) -> &PaintedMask {
        &self.mask
    }

    pub fn dirty(&self) -> Option<MaskRegion> {
        self.dirty
    }

    /// Adds the next point: the first one is a dab, every later one paints the line from the previous point. Non-finite
    /// points are ignored.
    pub fn add(&mut self, x: f64, y: f64) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let from = self.last.unwrap_or((x, y));
        self.last = Some((x, y));
        let radius = self.brush.size / 2.0;
        let wanted = MaskRegion {
            x: pixel_floor(from.0.min(x) - radius - 1.0),
            y: pixel_floor(from.1.min(y) - radius - 1.0),
            width: pixel_ceil((x - from.0).abs() + self.brush.size + 3.0),
            height: pixel_ceil((y - from.1).abs() + self.brush.size + 3.0),
        };
        let area = self.mask.clip(&wanted);
        if area.area() <= 0 {
            return;
        }
        self.dirty = Some(match self.dirty {
            Some(dirty) => dirty.union(&area),
            None => area,
        });
        let target: f32 = match self.brush.mode {
            PaintMode::Paint => 1.0,
            PaintMode::Erase => 0.0,
        };
        let opacity = self.brush.opacity as f32;
        let (dx, dy) = (x - from.0, y - from.1);
        let length_squared = dx * dx + dy * dy;
        let width = self.mask.width();
        let before = self.before.values();
        let values = self.mask.values_mut();
        for row in area.y..area.max_y() {
            let py = row as f64 + 0.5;
            for column in area.x..area.max_x() {
                let px = column as f64 + 0.5;
                let mut along = 0.0;
                if length_squared > 0.0 {
                    along = (((px - from.0) * dx + (py - from.1) * dy) / length_squared)
                        .clamp(0.0, 1.0);
                }
                let distance = (px - (from.0 + along * dx)).hypot(py - (from.1 + along * dy));
                let strength = (self.brush.falloff(distance) * 255.0).round() as u8;
                let index = row as usize * width + column as usize;
                if strength <= self.reach[index] {
                    continue;
                }
                self.reach[index] = strength;
                let weight = f32::from(strength) / 255.0 * opacity;
                let original = before[index];
                values[index] = original * (1.0 - weight) + target * weight;
            }
        }
        self.mask.touch();
    }
}

/// `value` rounded up and brought into a range an `i64` pixel count can hold.
fn pixel_ceil(value: f64) -> i64 {
    value.ceil().clamp(-1.0e12, 1.0e12) as i64
}
