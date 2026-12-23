//! File formats of Siderea Stack: readers and writers (Swift: SidereaIO). Depends on stack-core only.

mod error;
pub mod export;
mod file_header;
pub mod fits;
mod format;
pub mod l10n;
mod painted_mask_codec;
mod raster;
mod raw;
pub mod snapshot_file;
mod spool;
pub mod xisf;

pub use error::ImageFileError;
pub use file_header::{FileHeader, MAXIMUM_XISF_HEADER_BYTES};
pub use fits::{FitsImageInfo, FitsReader, FitsRegion, FitsWriter};
pub use format::{ImageFormatRegistry, ImageReader, ImageWriter};
pub use painted_mask_codec::{PaintedMaskCodec, PaintedMaskCodecError};
pub use raster::{RasterReader, RasterWriter};
pub use raw::{DevelopedRawReader, LibRawReader};
pub use spool::{ImageSpool, SpoolTicket};
pub use xisf::{HeaderCard, XisfReader, XisfWriter};
