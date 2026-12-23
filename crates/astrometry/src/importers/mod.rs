//! Swift: the folder `SidereaAstrometry/Import` of the Swift package. Build-time source adapters of the catalog build tool
//! (`src/bin/build-catalog.rs`): they turn the text files of the sources into stars, deep-sky objects and named stars. The
//! app never imports catalogs; it reads the finished files.

pub mod ascii;
pub mod iau_names;
pub mod openngc;
pub mod star_sources;
pub mod tycho2_colors;

pub use iau_names::{IauImportResult, IauStarNamesImport};
pub use openngc::{OpenNgcImport, OpenNgcResult};
pub use star_sources::{
    GaiaCsvSource, NeutralCsvSource, StarImportError, StarImportResult, StarSource, Tycho2Layout,
    Tycho2LineResult, Tycho2Source,
};
pub use tycho2_colors::{StarColorImportResult, Tycho2ColorLineResult, Tycho2ColorSource};

/// The lines of a text the way Swift's `split(whereSeparator: \.isNewline)` cuts it: at every line break, empty pieces
/// dropped.
pub(crate) fn text_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| {
        matches!(
            c,
            '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    })
    .filter(|line| !line.is_empty())
}
