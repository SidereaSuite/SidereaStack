//! FITS: the primary HDU as a 32-bit float image with its header (Swift: `FITSReader`, `FITSWriter`,
//! `FITSRegionReader`, `FITSHeader`, `FITSWorldCoordinates`).

pub(crate) mod header;
pub(crate) mod reader;
mod region;
mod world;
mod writer;

pub use reader::{FitsImageInfo, FitsReader};
pub use region::FitsRegion;
pub use writer::FitsWriter;

/// Bytes of a FITS block: headers and data sections are padded to a multiple of it.
pub(crate) const BLOCK_SIZE: usize = 2880;
/// Bytes of one header card.
pub(crate) const CARD_SIZE: usize = 80;
/// The extensions of FITS files, lowercase.
pub(crate) const FILE_EXTENSIONS: &[&str] = &["fit", "fits", "fts"];
