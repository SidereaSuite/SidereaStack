//! Swift: `ImageAnalysis`.

use crate::histogram::Histogram;
use crate::image_buffer::ImageBuffer;
use crate::statistics::ChannelStatistics;

/// Everything the app derives from an image once and keeps next to it: the robust statistics (shared by the
/// auto-stretch and the histogram readout) and the histogram.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageAnalysis {
    pub statistics: Vec<ChannelStatistics>,
    pub histogram: Histogram,
}

impl ImageAnalysis {
    pub fn of(image: &ImageBuffer) -> ImageAnalysis {
        ImageAnalysis {
            statistics: image.channel_statistics(),
            histogram: image.histogram(),
        }
    }
}
