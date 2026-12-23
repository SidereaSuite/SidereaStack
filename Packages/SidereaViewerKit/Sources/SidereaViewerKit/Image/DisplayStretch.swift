/// A display-only stretch: per channel, clip at `shadows` and `highlights`, rescale to 0...1 and bend
/// with the midtones transfer curve (`MidtonesTransfer`). It never touches pixel data; it is applied
/// while rendering the preview.
public struct DisplayStretch: Sendable, Equatable {
    public struct Channel: Sendable, Equatable {
        public var shadows: Float
        public var midtones: Float
        public var highlights: Float

        public init(shadows: Float, midtones: Float, highlights: Float) {
            self.shadows = shadows
            self.midtones = midtones
            self.highlights = highlights
        }

        /// Maps a linear value to its displayed value, clamped to 0...1.
        public func apply(_ value: Float) -> Float {
            MidtonesTransfer.apply(midtones: midtones, to: (value - shadows) / (highlights - shadows))
        }
    }

    /// One entry per image channel.
    public let channels: [Channel]

    public init(channels: [Channel]) {
        self.channels = channels
    }

    /// Scales a MAD to the standard deviation of a normal distribution.
    private static let madNormalization: Float = 1.4826

    /// Automatic stretch from robust statistics. The black point sits `shadowsClipping` standard
    /// deviations from the median (a negative value is below it), where σ is estimated from the MAD
    /// (`ChannelStatistics`). The midtones are chosen so the median lands on `targetBackground`.
    /// With `linked`, the median and MAD are averaged over all channels first so every channel
    /// gets the same curve — this keeps the color balance instead of neutralizing each background.
    public static func auto(
        statistics: [ChannelStatistics],
        linked: Bool,
        shadowsClipping: Float = -3.0,
        targetBackground: Float = 0.25
    ) -> DisplayStretch {
        guard !statistics.isEmpty else { return DisplayStretch(channels: []) }
        let effective: [ChannelStatistics]
        if linked {
            let count = Float(statistics.count)
            let shared = ChannelStatistics(
                median: statistics.map(\.median).reduce(0, +) / count,
                mad: statistics.map(\.mad).reduce(0, +) / count
            )
            effective = Array(repeating: shared, count: statistics.count)
        } else {
            effective = statistics
        }
        return DisplayStretch(channels: effective.map {
            channel(for: $0, shadowsClipping: shadowsClipping, targetBackground: targetBackground)
        })
    }

    private static func channel(for statistics: ChannelStatistics, shadowsClipping: Float, targetBackground: Float) -> Channel {
        // Keep the shadows strictly below the highlights (1) so the rescale never divides by zero.
        let shadows = min(max(statistics.median + shadowsClipping * madNormalization * statistics.mad, 0), 0.999)
        // The median after rescaling. The curve is self-inverse in its parameter: swapping the parameter
        // and the result keeps the relation (see `MidtonesTransfer`): m = apply(midtones: target, to: x) solves apply(midtones: m, to: x) = target,
        // i.e. the median lands on target.
        let normalizedMedian = (statistics.median - shadows) / (1 - shadows)
        // A median at or below the shadows (flat image) has nothing to bend; fall back to the identity curve.
        let midtones = normalizedMedian > 0
            ? MidtonesTransfer.apply(midtones: targetBackground, to: normalizedMedian)
            : 0.5
        return Channel(shadows: shadows, midtones: midtones, highlights: 1)
    }
}
