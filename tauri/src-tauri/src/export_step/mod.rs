//! The Export step of the Tauri app (SIDEREA-259, part A): formats and options, the size estimate, the name and the destination,
//! writing with the question before a file is replaced, the overlay with its presets and a preview of what the file will look like, and
//! the frame report as PDF and CSV. The pixels and the file formats are `stack-io`'s (`ExportWriter`, `prepared`, the overlay);
//! `state` joins them to the window and `commands` is the thin Tauri layer.

pub mod commands;
pub mod report;
pub mod state;
