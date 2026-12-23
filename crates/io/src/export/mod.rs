//! Swift: `SidereaIO/Export` and `ExportWriter` (SidereaIOApple), `ExportPreparation` (SidereaCore). What the Export step
//! needs: the settings, the pixel preparation, the file writing, the size estimate and the file names. The overlay (text and
//! logos drawn into the picture, SIDEREA-254) is in `overlay`, with its own text rasterizer and a bundled font.

pub mod estimate;
pub mod file_name;
pub mod overlay;
pub mod pixels;
pub mod preparation;
pub mod settings;
pub mod writer;

pub use estimate::{ExportSizeEstimate, estimate as estimate_size};
pub use preparation::{displayed, fitted_size, prepared, resized};
pub use settings::{ExportFormat, ExportPreset, ExportSettings, ExportSize, ExportStretch};
pub use writer::ExportWriter;
