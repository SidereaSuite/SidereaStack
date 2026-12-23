use std::fmt;

/// Why an operation on an image refused its input. The Swift core stopped the program with a precondition at these
/// places; here the caller gets an error and decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// Width or height is 0.
    EmptyImage { width: usize, height: usize },
    /// Only mono (1) and RGB (3) images exist.
    UnsupportedChannelCount(usize),
    /// The pixel data does not have `width * height * channel_count` values.
    SizeMismatch { expected: usize, actual: usize },
    /// `width * height * channel_count` does not fit into `usize`.
    TooLarge {
        width: usize,
        height: usize,
        channel_count: usize,
    },
    /// A stretch must have one entry per image channel.
    StretchChannelCount { expected: usize, actual: usize },
    /// A parameter that must be positive (`bin_count`, `factor`, `max_dimension`) was 0.
    ZeroParameter(&'static str),
    /// Two images that an operation combines differ in width, height or channel count.
    LayoutMismatch,
    /// The operation works on red, green and blue and got another number of channels.
    NeedsColorImage,
    /// One curve per channel is needed.
    CurveCount { expected: usize, actual: usize },
    /// One shift per channel is needed.
    ShiftCount { expected: usize, actual: usize },
    /// A crop rectangle that is empty or does not lie inside the image.
    CropOutsideImage,
    /// The operation works on a single-channel mosaic and got an image with more channels.
    NeedsMonoImage,
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::EmptyImage { width, height } => {
                write!(
                    f,
                    "image dimensions must be positive, got {width} x {height}"
                )
            }
            ImageError::UnsupportedChannelCount(count) => {
                write!(
                    f,
                    "only mono and RGB images are supported, got {count} channels"
                )
            }
            ImageError::SizeMismatch { expected, actual } => {
                write!(
                    f,
                    "pixel count does not match the dimensions: expected {expected}, got {actual}"
                )
            }
            ImageError::TooLarge {
                width,
                height,
                channel_count,
            } => write!(
                f,
                "an image of {width} x {height} x {channel_count} values is too large"
            ),
            ImageError::StretchChannelCount { expected, actual } => {
                write!(
                    f,
                    "the stretch must have one entry per channel: expected {expected}, got {actual}"
                )
            }
            ImageError::ZeroParameter(name) => write!(f, "{name} must be positive"),
            ImageError::LayoutMismatch => {
                write!(f, "the images must have the same size and channel count")
            }
            ImageError::NeedsColorImage => write!(f, "the operation needs a color image"),
            ImageError::CurveCount { expected, actual } => {
                write!(
                    f,
                    "one curve per channel is needed: expected {expected}, got {actual}"
                )
            }
            ImageError::ShiftCount { expected, actual } => {
                write!(
                    f,
                    "one shift per channel is needed: expected {expected}, got {actual}"
                )
            }
            ImageError::CropOutsideImage => {
                write!(f, "the crop rectangle must lie inside the image")
            }
            ImageError::NeedsMonoImage => write!(f, "the operation needs a single-channel mosaic"),
        }
    }
}

impl std::error::Error for ImageError {}
