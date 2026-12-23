//! The Analyze step of the Tauri app (SIDEREA-259, part A): the table of measurements, the night chart, rating and leaving frames out,
//! the preview with its loupe and the objects of the reference frame. The decisions are `stack-stacking`'s (`FrameAnalyzer`,
//! `FrameTable`, `NightChart`, `ReferenceSolver`); this joins them to the window: `state` is everything the window asks for, `commands`
//! the thin Tauri layer.

pub mod access;
pub mod chart;
pub mod commands;
pub mod field;
pub mod frames_access;
pub mod preview;
pub mod state;
pub mod table;

pub use state::{AnalyzeEvent, AnalyzeState, RunNotes};
