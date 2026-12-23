import Foundation
import Testing
@testable import SidereaViewerKit

struct ChannelStatisticsTests {
    @Test func computesMedianAndMADPerChannel() {
        // Channel 0: median 3, |deviations| 2 1 0 1 97 → MAD 1. Channel 1 is constant → MAD 0.
        let image = ImageBuffer(
            width: 5, height: 1, channelCount: 3,
            pixels: [1, 2, 3, 4, 100] + [10, 10, 10, 10, 10] + [5, 4, 3, 2, 1]
        )
        let statistics = image.channelStatistics()
        #expect(statistics[0] == ChannelStatistics(median: 3, mad: 1))
        #expect(statistics[1] == ChannelStatistics(median: 10, mad: 0))
        #expect(statistics[2] == ChannelStatistics(median: 3, mad: 1))
    }

    @Test func evenCountMedianAveragesTheTwoMiddleValues() {
        // Sorted: 1 2 6 8 9 40 → median (6 + 8) / 2 = 7. |deviations| 6 5 1 1 2 33 → sorted 1 1 2 5 6 33 → MAD 3.5.
        let image = ImageBuffer(width: 6, height: 1, channelCount: 1, pixels: [9, 1, 40, 6, 2, 8])
        #expect(image.channelStatistics()[0] == ChannelStatistics(median: 7, mad: 3.5))
    }

    @Test func ignoresNaNPixels() {
        // Aligned frames carry NaN where they have no data. Finite values 1 2 3 4 100 → median 3, MAD 1.
        let image = ImageBuffer(
            width: 8, height: 1, channelCount: 1,
            pixels: [.nan, 1, 2, .nan, 3, 4, .nan, 100]
        )
        #expect(image.channelStatistics()[0] == ChannelStatistics(median: 3, mad: 1))
    }

    @Test func channelWithoutFiniteValuesHasZeroStatistics() {
        let image = ImageBuffer(width: 2, height: 1, channelCount: 3, pixels: [.nan, .nan] + [0.2, 0.4] + [0.1, 0.1])
        let statistics = image.channelStatistics()
        #expect(statistics[0] == ChannelStatistics(median: 0, mad: 0))
        #expect(abs(statistics[1].median - 0.3) < 1e-6)
    }

    @Test func singlePixelHasMedianAndZeroMAD() {
        let image = ImageBuffer(width: 1, height: 1, channelCount: 1, pixels: [0.42])
        #expect(image.channelStatistics()[0] == ChannelStatistics(median: 0.42, mad: 0))
    }

    @Test func matchesSortedReferenceOnLargePseudoRandomChannel() {
        // 10 001 values from an LCG, quantized to 200 levels so there are many duplicates.
        var state: UInt32 = 12345
        let values: [Float] = (0..<10_001).map { _ in
            state = state &* 1_664_525 &+ 1_013_904_223
            return Float((state >> 8) % 200) / 200
        }
        func referenceMedian(_ numbers: [Float]) -> Float {
            let sorted = numbers.sorted()
            let middle = sorted.count / 2
            return sorted.count.isMultiple(of: 2) ? (sorted[middle - 1] + sorted[middle]) / 2 : sorted[middle]
        }
        let median = referenceMedian(values)
        let mad = referenceMedian(values.map { abs($0 - median) })

        let image = ImageBuffer(width: 10_001, height: 1, channelCount: 1, pixels: values)
        #expect(image.channelStatistics()[0] == ChannelStatistics(median: median, mad: mad))

        // Even count: drop one value.
        let even = Array(values.dropLast())
        let evenMedian = referenceMedian(even)
        let evenMAD = referenceMedian(even.map { abs($0 - evenMedian) })
        let evenImage = ImageBuffer(width: 10_000, height: 1, channelCount: 1, pixels: even)
        #expect(evenImage.channelStatistics()[0] == ChannelStatistics(median: evenMedian, mad: evenMAD))
    }
}

struct DisplayStretchTests {
    private let statistics = [
        ChannelStatistics(median: 0.02, mad: 0.004),
        ChannelStatistics(median: 0.05, mad: 0.010),
    ]

    @Test func unlinkedStretchPutsEachChannelMedianAtTargetBackground() {
        let stretch = DisplayStretch.auto(statistics: statistics, linked: false)
        for (channel, stats) in zip(stretch.channels, statistics) {
            #expect(abs(channel.apply(stats.median) - 0.25) < 1e-4)
        }
    }

    @Test func linkedStretchSharesOneCurveAcrossChannels() {
        let stretch = DisplayStretch.auto(statistics: statistics, linked: true)
        #expect(stretch.channels[0] == stretch.channels[1])
        // The curve is built from the averaged median, so that median lands on the target.
        #expect(abs(stretch.channels[0].apply(0.035) - 0.25) < 1e-4)
    }

    @Test func flatImageStaysFinite() {
        let stretch = DisplayStretch.auto(statistics: [ChannelStatistics(median: 0.3, mad: 0)], linked: false)
        let values = [0, 0.3, 0.31, 1].map { stretch.channels[0].apply($0) }
        #expect(values.allSatisfy { $0.isFinite && (0...1).contains($0) })
    }

    @Test func blackPointSitsThreeScaledMADsBelowTheMedian() {
        // median 0.1, MAD 0.01 → σ ≈ 0.014826 → black point 0.1 − 3·0.014826 = 0.055522.
        let stretch = DisplayStretch.auto(statistics: [ChannelStatistics(median: 0.1, mad: 0.01)], linked: false)
        let channel = stretch.channels[0]
        #expect(abs(channel.shadows - (0.1 - 3 * 1.4826 * 0.01)) < 1e-6)
        #expect(channel.apply(channel.shadows) == 0)
    }

    @Test func blackPointIsClampedToZeroForMediansNearZero() {
        // median 0.01, MAD 0.01 → 0.01 − 0.044478 would be negative.
        let stretch = DisplayStretch.auto(statistics: [ChannelStatistics(median: 0.01, mad: 0.01)], linked: false)
        let channel = stretch.channels[0]
        #expect(channel.shadows == 0)
        #expect(abs(channel.apply(0.01) - 0.25) < 1e-4)
    }

    @Test func blackPointStaysBelowTheHighlightsForMediansNearOne() {
        // Without the upper clamp the black point would reach 1 and the rescale would divide by zero.
        for median: Float in [0.9995, 1] {
            let stretch = DisplayStretch.auto(statistics: [ChannelStatistics(median: median, mad: 0)], linked: false)
            let channel = stretch.channels[0]
            #expect(channel.shadows <= 0.999)
            #expect(channel.apply(median).isFinite)
            #expect(channel.apply(1).isFinite)
        }
    }

    @Test func emptyStatisticsGiveNoChannels() {
        #expect(DisplayStretch.auto(statistics: [], linked: false).channels.isEmpty)
        #expect(DisplayStretch.auto(statistics: [], linked: true).channels.isEmpty)
    }
}

struct HistogramTests {
    private func counts(of values: [Float], channels: Int = 1) -> [[Int]] {
        let image = ImageBuffer(width: values.count / channels, height: 1, channelCount: channels, pixels: values)
        return image.histogram().counts
    }

    @Test func placesValuesInTheirBins() {
        // 0 → first bin, 0.5 → bin 512, 1.0 → last bin (not one past it), two values in one bin add up.
        let counts = counts(of: [0, 0.5, 0.5, 1])[0]
        #expect(counts.count == Histogram.binCount)
        #expect(counts[0] == 1)
        #expect(counts[512] == 2)
        #expect(counts[Histogram.binCount - 1] == 1)
        #expect(counts.reduce(0, +) == 4)
    }

    @Test func clampsOutOfRangeValues() {
        let counts = counts(of: [-0.5, 1.5, 0.25])[0]
        #expect(counts[0] == 1)
        #expect(counts[Histogram.binCount - 1] == 1)
        #expect(counts[256] == 1)
        #expect(counts.reduce(0, +) == 3)
    }

    @Test func binsEachChannelSeparately() {
        let counts = counts(of: [0, 0, 1, 1, 0.5, 0.5], channels: 3)
        #expect(counts.count == 3)
        #expect(counts[0][0] == 2)
        #expect(counts[1][Histogram.binCount - 1] == 2)
        #expect(counts[2][512] == 2)
    }

    @Test func skipsNaN() {
        let counts = counts(of: [.nan, 0.5])[0]
        #expect(counts[512] == 1)
        #expect(counts.reduce(0, +) == 1)
    }

    @Test func allNaNImageHasFullBinCountAndNoCounts() {
        let counts = counts(of: [.nan, .nan, .nan])[0]
        #expect(counts.count == Histogram.binCount)
        #expect(counts.allSatisfy { $0 == 0 })
    }

    @Test func largestValueBelowOneStaysInTheLastBin() {
        let counts = counts(of: [Float(1).nextDown])[0]
        #expect(counts[Histogram.binCount - 1] == 1)
        #expect(counts.reduce(0, +) == 1)
    }

    @Test func analysisHasOneStatisticPerHistogramChannel() {
        let image = ImageBuffer(width: 2, height: 1, channelCount: 3, pixels: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6])
        let analysis = ImageAnalysis(of: image)
        #expect(analysis.statistics.count == 3)
        #expect(analysis.statistics.count == analysis.histogram.counts.count)
        #expect(analysis.histogram == image.histogram())
    }
}

struct HistogramColumnsTests {
    @Test func sumsNeighbouringBinsIntoColumns() {
        let histogram = Histogram(counts: [[1, 2, 3, 4, 5, 6, 7, 8]])
        #expect(histogram.columns(4, log: false) == [[3, 7, 11, 15]])
    }

    @Test func logScaleIsLog1pOfTheColumnSum() {
        let histogram = Histogram(counts: [[1, 2, 3, 4, 5, 6, 7, 8]])
        let columns = histogram.columns(4, log: true)[0]
        for (actual, sum) in zip(columns, [3.0, 7, 11, 15]) {
            #expect(abs(actual - Foundation.log1p(sum)) < 1e-12)
        }
    }

    @Test func moreColumnsThanBinsRepeatTheBin() {
        let histogram = Histogram(counts: [[5, 9]])
        #expect(histogram.columns(4, log: false) == [[5, 5, 9, 9]])
    }

    @Test func keepsEveryChannelAndEveryCount() {
        var red = [Int](repeating: 0, count: Histogram.binCount)
        var green = red
        red[0] = 3
        red[Histogram.binCount - 1] = 4
        green[500] = 7
        let columns = Histogram(counts: [red, green]).columns(100, log: false)
        #expect(columns.count == 2)
        #expect(columns.allSatisfy { $0.count == 100 })
        #expect(columns[0].reduce(0, +) == 7)
        #expect(columns[1].reduce(0, +) == 7)
        #expect(columns[0][0] == 3)
        #expect(columns[0][99] == 4)
    }
}

struct DisplayComponentsTests {
    @Test func monoClampsWithoutStretch() {
        let image = ImageBuffer(width: 3, height: 1, channelCount: 1, pixels: [-0.5, 0.25, 2])
        let display = image.displayComponents()
        #expect(display.componentsPerPixel == 1)
        #expect(display.components == [0, 0.25, 1])
    }

    @Test func rgbInterleavesIntoFourComponentsWithPaddingOne() {
        let image = ImageBuffer(width: 2, height: 1, channelCount: 3, pixels: [0.1, 0.2] + [0.3, 0.4] + [0.5, 0.6])
        let display = image.displayComponents()
        #expect(display.componentsPerPixel == 4)
        #expect(display.components == [0.1, 0.3, 0.5, 1, 0.2, 0.4, 0.6, 1])
    }

    @Test func appliesTheStretchPerChannel() {
        let image = ImageBuffer(width: 1, height: 1, channelCount: 1, pixels: [0.2])
        let stretch = DisplayStretch(channels: [.init(shadows: 0, midtones: 0.2, highlights: 1)])
        // The midtones curve maps the midtones value to 0.5.
        #expect(abs(image.displayComponents(stretch: stretch).components[0] - 0.5) < 1e-6)
    }

    @Test func showsNaNPixelsAsBlackWithAndWithoutStretch() {
        // Aligned stacks carry NaN where no frame had data; the display must stay within 0...1.
        let image = ImageBuffer(width: 2, height: 1, channelCount: 1, pixels: [.nan, 0.5])
        let stretch = DisplayStretch(channels: [.init(shadows: 0.1, midtones: 0.3, highlights: 1)])
        #expect(image.displayComponents().components[0] == 0)
        #expect(image.displayComponents(stretch: stretch).components[0] == 0)
        #expect(image.displayComponents(stretch: stretch).components[1] > 0)
    }
}
