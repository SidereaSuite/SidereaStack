//! XISF: a monolithic file with one uncompressed planar image (Swift: `XISFReader`, `XISFWriter`, `XISFHeader`).

mod header;
mod reader;
mod writer;

pub use reader::XisfReader;
pub use writer::XisfWriter;

pub use header::HeaderCard;
pub(crate) use header::{PREAMBLE_SIZE, SIGNATURE, cards_of_first_image};

/// The extensions of XISF files, lowercase.
pub(crate) const FILE_EXTENSIONS: &[&str] = &["xisf"];
