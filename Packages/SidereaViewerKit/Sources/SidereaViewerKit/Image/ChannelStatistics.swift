import Foundation

/// Robust location and spread of one channel: the median and the median absolute deviation (MAD).
/// Unlike mean and standard deviation they are not pulled around by stars and hot pixels,
/// which is why astro tools derive stretches and background levels from them.
/// The MAD is the robust scale estimator popularized by F. R. Hampel ("The influence curve and its role
/// in robust estimation", JASA 69, 1974); scaled by 1.4826 it equals σ for normally distributed data.
public struct ChannelStatistics: Sendable, Equatable {
    public let median: Float
    /// Median of |value − median|. Multiply by 1.4826 to compare with a normal distribution's σ.
    public let mad: Float

    public init(median: Float, mad: Float) {
        self.median = median
        self.mad = mad
    }
}

extension ImageBuffer {
    /// Exact median and MAD of every channel, by selection on a copy of the channel (O(n) on average) —
    /// still a full pass over the image, so compute it once per image, off the main thread, and keep the result.
    /// NaN pixels (the area an aligned frame does not cover) are ignored, as in `histogram()`. A channel without
    /// any non-NaN value yields median 0 and MAD 0, which keeps `DisplayStretch.auto` finite.
    public func channelStatistics() -> [ChannelStatistics] {
        // The channels are independent, so they run side by side.
        var statistics = [ChannelStatistics](repeating: ChannelStatistics(median: 0, mad: 0), count: channelCount)
        statistics.withUnsafeMutableBufferPointer { output in
            ParallelRows.perform(count: channelCount) { channels in
                for channel in channels {
                    var values = pixels[channelRange(channel)].filter { !$0.isNaN }
                    guard !values.isEmpty else { continue }
                    let median = Self.median(of: &values)
                    for index in values.indices { values[index] = abs(values[index] - median) }
                    output[channel] = ChannelStatistics(median: median, mad: Self.median(of: &values))
                }
            }
        }
        return statistics
    }

    /// Below this many values a plain quickselect is faster than two parallel passes.
    private static let parallelSelectionThreshold = 1 << 18

    /// Median of `values`; the mean of the two middle values for an even count. May reorder `values`.
    public static func median(of values: inout [Float]) -> Float {
        let middle = values.count / 2
        if values.count >= parallelSelectionThreshold, !values.contains(where: \.isNaN) {
            let upper = kthSmallest(middle, in: values)
            guard values.count.isMultiple(of: 2) else { return upper }
            return (kthSmallest(middle - 1, in: values) + upper) / 2
        }
        return values.withUnsafeMutableBufferPointer { buffer in
            let upper = select(middle, in: buffer)
            guard buffer.count.isMultiple(of: 2) else { return upper }
            // After selection everything left of `middle` is ≤ the selected value, so the lower middle is their maximum.
            let lower = buffer[0..<middle].max()!
            return (lower + upper) / 2
        }
    }

    /// Order-preserving integer key of a non-NaN float: a bigger float has a bigger key (−0 sorts just below +0).
    @inline(__always)
    private static func orderKey(_ value: Float) -> UInt32 {
        let bits = value.bitPattern
        return bits & 0x8000_0000 != 0 ? ~bits : bits | 0x8000_0000
    }

    /// The `k`-th smallest value (0-based) in two parallel passes: a histogram over the top 16 bits of the order key
    /// finds the bin that holds rank `k`, then only that bin's values are gathered and selected exactly. The result
    /// is the exact order statistic, like `select`, but memory-bound and spread across the cores instead of
    /// serial. Needs a non-NaN input.
    private static func kthSmallest(_ k: Int, in values: [Float]) -> Float {
        let binCount = 1 << 16
        var histogram = [Int](repeating: 0, count: binCount)
        let lock = NSLock()
        values.withUnsafeBufferPointer { input in
            ParallelRows.perform(count: input.count) { range in
                var local = [Int](repeating: 0, count: binCount)
                for index in range { local[Int(orderKey(input[index]) >> 16)] += 1 }
                lock.lock()
                for bin in 0..<binCount { histogram[bin] += local[bin] }
                lock.unlock()
            }
        }
        var below = 0, bin = 0
        while below + histogram[bin] <= k {
            below += histogram[bin]
            bin += 1
        }
        var gathered = [Float]()
        gathered.reserveCapacity(histogram[bin])
        values.withUnsafeBufferPointer { input in
            ParallelRows.perform(count: input.count) { range in
                var local = [Float]()
                for index in range where Int(orderKey(input[index]) >> 16) == bin { local.append(input[index]) }
                guard !local.isEmpty else { return }
                lock.lock()
                gathered.append(contentsOf: local)
                lock.unlock()
            }
        }
        return gathered.withUnsafeMutableBufferPointer { select(k - below, in: $0) }
    }

    /// Pivot for `select`: the median of a few elements at pseudo-random positions. Positions chosen by index (first,
    /// middle, last) degrade to quadratic time on smooth surfaces stored row by row, like a fitted background model.
    private static func samplePivot(in buffer: UnsafeMutableBufferPointer<Float>, low: Int, high: Int, seed: inout UInt64) -> Float {
        let count = high - low + 1
        guard count > 64 else {
            let a = buffer[low], b = buffer[(low + high) / 2], c = buffer[high]
            return max(min(a, b), min(max(a, b), c))
        }
        return withUnsafeTemporaryAllocation(of: Float.self, capacity: 9) { sample in
            for slot in sample.indices {
                seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
                sample[slot] = buffer[low + Int((seed >> 33) % UInt64(count))]
            }
            // Insertion sort of nine values; the middle one is the pivot.
            for i in 1..<sample.count {
                let value = sample[i]
                var j = i - 1
                while j >= 0 && sample[j] > value {
                    sample[j + 1] = sample[j]
                    j -= 1
                }
                sample[j + 1] = value
            }
            return sample[4]
        }
    }

    /// Quickselect with a three-way partition, so large runs of equal values (clipped background,
    /// saturated stars) cannot degrade it. Returns the `k`-th smallest value and leaves all smaller ones before it.
    private static func select(_ k: Int, in buffer: UnsafeMutableBufferPointer<Float>) -> Float {
        var low = 0
        var high = buffer.count - 1
        // Fixed seed: the selected value is exact whatever the pivots are, and a fixed sequence keeps runs repeatable.
        var seed: UInt64 = 0x9E37_79B9_7F4A_7C15
        while low < high {
            let pivot = Self.samplePivot(in: buffer, low: low, high: high, seed: &seed)
            var lessEnd = low, index = low, greaterStart = high
            while index <= greaterStart {
                if buffer[index] < pivot {
                    buffer.swapAt(lessEnd, index)
                    lessEnd += 1
                    index += 1
                } else if buffer[index] > pivot {
                    buffer.swapAt(index, greaterStart)
                    greaterStart -= 1
                } else {
                    index += 1
                }
            }
            if k < lessEnd {
                high = lessEnd - 1
            } else if k > greaterStart {
                low = greaterStart + 1
            } else {
                return buffer[k]
            }
        }
        return buffer[k]
    }
}
