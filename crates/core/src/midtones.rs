//! Swift: `MidtonesTransfer`.

/// A one-parameter curve on 0...1 that maps 0 to 0, `midtones` to 0.5 and 1 to 1. A midtones value below 0.5
/// brightens, above 0.5 darkens.
///
/// It is exactly Christophe Schlick's bias function, b(a, x) = x / ((1/a - 2)(1 - x) + 1), with a = 1 - m
/// ("Fast Alternatives to Perlin's Bias and Gain Functions", Graphics Gems IV, 1994).
/// Swapping the parameter and the argument inverts the curve: `midtones_transfer(m, x) = y` exactly when
/// `midtones_transfer(y, x) = m`.
///
/// f(m, x) = (m - 1) * x / ((2m - 1) * x - m). Inputs outside 0...1 are clipped.
pub fn midtones_transfer(midtones: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    ((midtones - 1.0) * x) / ((2.0 * midtones - 1.0) * x - midtones)
}
