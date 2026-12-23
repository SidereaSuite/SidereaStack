import Foundation

/// Per-channel brightness distribution over the nominal range 0...1, in `binCount` equal-width bins.
/// A value `v` lands in bin `floor(v · binCount)`, so 1.0 belongs to the last bin.
/// Values outside 0...1 are clamped into the first or last bin, so their pixels stay visible as a
/// spike at the edge instead of vanishing. NaN is not meaningful pixel data and is not counted.
public struct Histogram: Sendable, Equatable {
    public static let binCount = 1024
    /// Resolution of the fine histogram the Stretch window uses to zoom into the shadows.
    public static let fineBinCount = 65_536

    /// `counts[channel][bin]`.
    public let counts: [[Int]]

    public init(counts: [[Int]]) {
        self.counts = counts
    }

    /// Sums the bins of every channel into `columnCount` columns (the plot's width in points) and applies
    /// the y-axis scale: `log1p` of the sum for a logarithmic axis, the plain sum for a linear one.
    public func columns(_ columnCount: Int, log: Bool) -> [[Double]] {
        counts.map { bins in
            (0..<columnCount).map { column in
                let start = column * bins.count / columnCount
                let end = max((column + 1) * bins.count / columnCount, start + 1)
                let sum = Double(bins[start..<min(end, bins.count)].reduce(0, +))
                return log ? Foundation.log1p(sum) : sum
            }
        }
    }
}

extension Histogram {
    /// Like `columns(_:log:)`, for the part `range` (a fraction of 0...1) of the bins of `channels` only. A column is the exact share of
    /// the bins under it, so an edge bin that is cut by the range counts in proportion; the plot, the markers and the curve drawn over
    /// it then share one x axis.
    public func columns(_ columnCount: Int, log: Bool, range: ClosedRange<Double>, channels: [Int]) -> [[Double]] {
        guard columnCount > 0 else { return [] }
        let span = range.upperBound - range.lowerBound
        return channels.filter { counts.indices.contains($0) }.map { channel in
            let bins = counts[channel]
            guard !bins.isEmpty else { return [Double](repeating: 0, count: columnCount) }
            // `prefix[i]` is the count of the first i bins; the count below a fractional bin position adds the part of the bin it cuts.
            var prefix = [Double](repeating: 0, count: bins.count + 1)
            for (index, count) in bins.enumerated() { prefix[index + 1] = prefix[index] + Double(count) }
            let binCount = Double(bins.count)
            func cumulative(at fraction: Double) -> Double {
                let position = min(max(fraction, 0), 1) * binCount
                let whole = min(Int(position), bins.count - 1)
                return prefix[whole] + (position - Double(whole)) * Double(bins[whole])
            }
            return (0..<columnCount).map { column in
                let from = range.lowerBound + span * Double(column) / Double(columnCount)
                let to = range.lowerBound + span * Double(column + 1) / Double(columnCount)
                let sum = max(cumulative(at: to) - cumulative(at: from), 0)
                return log ? Foundation.log1p(sum) : sum
            }
        }
    }
}

extension ImageBuffer {
    /// Bins every channel into a `Histogram`. Like `channelStatistics()`, compute it once per image,
    /// off the main thread, and keep the result.
    public func histogram() -> Histogram {
        histogram(binCount: Histogram.binCount)
    }

    /// Same as `histogram()` with `binCount` equal-width bins per channel (`Histogram.fineBinCount` for zooming).
    public func histogram(binCount: Int) -> Histogram {
        precondition(binCount > 0, "A histogram needs at least one bin")
        // The channels are independent, so they run side by side (like `channelExtremes()`).
        var counts = [[Int]](repeating: [], count: channelCount)
        counts.withUnsafeMutableBufferPointer { output in
            ParallelRows.perform(count: channelCount) { channels in
                for channel in channels { output[channel] = histogramBins(ofChannel: channel, binCount: binCount) }
            }
        }
        return Histogram(counts: counts)
    }
}

extension ImageBuffer {
    /// The counts of `binCount` equal-width bins over 0...1 for one channel; values outside are clamped into the first or last bin, NaN is skipped.
    func histogramBins(ofChannel channel: Int, binCount: Int) -> [Int] {
        let lastBin = binCount - 1
        let scale = Float(binCount)
        var bins = [Int](repeating: 0, count: binCount)
        for value in pixels[channelRange(channel)] where !value.isNaN {
            bins[min(Int(min(max(value, 0), 1) * scale), lastBin)] += 1
        }
        return bins
    }
}
