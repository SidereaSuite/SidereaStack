/// Everything the app derives from an image once and keeps next to it: the robust statistics
/// (shared by the auto-stretch and the histogram readout) and the histogram.
public struct ImageAnalysis: Sendable, Equatable {
    public let statistics: [ChannelStatistics]
    public let histogram: Histogram

    public init(of image: ImageBuffer) {
        statistics = image.channelStatistics()
        histogram = image.histogram()
    }
}
