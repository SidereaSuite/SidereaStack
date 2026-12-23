//! The Frames step of the Tauri app (SIDEREA-257): the open project's frames, sessions, calibration and masters. The decisions are
//! `stack-stacking`'s (`FrameProject`, `FrameTable`, `CalibrationMatrix`, `SessionManager`, `MasterLibrary`); this joins them to the window:
//! `store` keeps the project with its undo history, `state` everything the window asks for, `commands` is the thin Tauri layer.

pub mod clear;
pub mod commands;
pub mod masters;
pub mod preview;
pub mod reveal;
pub mod state;
pub mod store;
pub mod table;
pub mod views;
pub mod zone;

pub use state::{FramesEvent, FramesSnapshot, FramesState};
