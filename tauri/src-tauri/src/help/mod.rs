//! The help (SIDEREA-258): the user documentation (`docs/`, built with VitePress) shown in a window of its own, without internet.
//! `pages` says which page a topic (a module, a workflow step, the start page) lives on, `files` answers the requests of the web view
//! from the built site, `window` joins both to Tauri.

pub mod bridge;
pub mod files;
pub mod pages;
pub mod window;
