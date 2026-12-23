//! The Stack step (SIDEREA-259, part B): settings, checks, the run on its own thread, the queue, variants, results, the mosaic section
//! and the system monitor's data. No Tauri types outside `commands.rs`.

pub mod activity;
pub mod attention;
pub mod commands;
pub mod host;
pub mod keep_awake;
pub mod mirror;
pub mod mosaic;
pub mod overview;
pub mod queue;
pub mod results;
pub mod run;
pub mod state;
pub mod tile_solver;
pub mod variants;
