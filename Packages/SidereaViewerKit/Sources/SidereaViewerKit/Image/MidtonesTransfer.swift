/// A one-parameter curve on 0...1 that maps 0 → 0, `midtones` → 0.5 and 1 → 1. A midtones value below
/// 0.5 brightens, above 0.5 darkens.
///
/// It is exactly Christophe Schlick's bias function, b(a, x) = x / ((1/a − 2)(1 − x) + 1), with a = 1 − m
/// ("Fast Alternatives to Perlin's Bias and Gain Functions", Graphics Gems IV, 1994).
/// Swapping the parameter and the argument inverts the curve: apply(midtones: m, to: x) = y
/// exactly when apply(midtones: y, to: x) = m.
public enum MidtonesTransfer {
    /// f(m, x) = (m − 1)·x / ((2m − 1)·x − m). Inputs outside 0...1 are clipped.
    public static func apply(midtones: Float, to x: Float) -> Float {
        if x <= 0 { return 0 }
        if x >= 1 { return 1 }
        return ((midtones - 1) * x) / ((2 * midtones - 1) * x - midtones)
    }
}
