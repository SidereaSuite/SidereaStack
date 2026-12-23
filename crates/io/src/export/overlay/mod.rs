//! Swift: `SidereaIO/Export/Overlay*.swift` and the text and logo drawing of `SidereaIOApple` (SIDEREA-254). What an export puts
//! on top of the picture: a border, text blocks with placeholders and logos. The model is JSON compatible with the Swift app; the
//! layout, the placeholders, the presets and the blending are ports of the Swift code; the text is rasterized in pure Rust with the
//! bundled IBM Plex Sans (SIL OFL 1.1, `fonts/IBMPlexSans-OFL.txt`) instead of Core Text, so it looks the same on every platform.

pub mod compositor;
pub mod export;
pub mod layout;
pub mod logo;
pub mod model;
pub mod placeholder;
pub mod preset;
pub mod rasterizer;

pub use compositor::{OverlayBitmap, OverlayTextRasterizer, OverlayTextRequest, apply, bordered};
pub use export::estimate_with_overlay;
pub use layout::{OverlayBlockFrame, OverlayLayout, OverlayRect};
pub use logo::{OverlayLogoDecoder, RasterLogoDecoder};
pub use model::{
    BUNDLED_FONT_FAMILY, BorderPixels, Overlay, OverlayAnchor, OverlayBlock, OverlayBorder,
    OverlayColor, OverlayContent, OverlayError, OverlayLogo, OverlayLogoError, OverlayOutline,
    OverlayPlacement, OverlayReference, OverlayShadow, OverlayText, OverlayTextAlignment,
};
pub use placeholder::{OverlayContext, OverlayDay, OverlayLanguage, OverlayPlaceholder};
pub use preset::{
    OverlayPreset, OverlayPresetError, OverlayPresetFile, OverlayPresetImport,
    OverlayPresetLibrary, OverlayPresetListing, OverlayPresets,
};
pub use rasterizer::{BundledFontRasterizer, PLEX_SANS_BOLD, PLEX_SANS_REGULAR};
