//! TIFF, PNG and JPEG: what runs through ImageIO in the Swift app (`ImageIOReader`, `ImageIOWriter`, `ExportWriter`).
//!
//! Reading decodes into linear light like `ImageBuffer(cgImage:)`: gray stays mono, everything else becomes RGB, alpha is
//! dropped, and the file's color profile decides how the stored values become linear (see `color`). Writing follows
//! `ImageIOWriter` (linear, clamped, tagged linear) and `ExportWriter` (see the `export` module).

mod color;
mod decode;
mod encode;
mod icc;
mod reader;

pub use reader::{RasterReader, RasterWriter};

pub use color::{srgb_decode, srgb_encode};
pub(crate) use encode::{encode_jpeg, encode_png16, encode_tiff16, encode_tiff32_linear};
pub(crate) use icc::Tone;

/// The interleaved samples of a decoded file in their stored type.
pub(crate) enum Samples {
    U8(Vec<u8>),
    U16(Vec<u16>),
    F32(Vec<f32>),
}

/// What a file says about the meaning of its values.
pub(crate) enum ColorTag {
    Untagged,
    /// The PNG `sRGB` chunk.
    Srgb,
    /// The PNG `gAMA` chunk.
    Gamma(f64),
    /// An embedded ICC profile.
    Profile(Vec<u8>),
}

/// A decoded file: 1 (gray) or 3 (RGB) interleaved channels.
pub(crate) struct Raster {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub samples: Samples,
    pub color: ColorTag,
}
