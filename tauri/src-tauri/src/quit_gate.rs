//! Who may end the app (SIDEREA-250). The window question "Quit Without Saving?" must come before the app ends, whatever asked for it: the
//! close button of the window, Cmd+Q, or the Quit item. Those requests are held back and sent to the window as the event `quit-requested`;
//! the window answers with the command `quit_app`, which opens the gate and exits.

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct QuitGate {
    open: AtomicBool,
}

impl QuitGate {
    /// The window has decided: from now on the app may end.
    pub fn allow(&self) {
        self.open.store(true, Ordering::SeqCst);
    }

    /// Whether a request to end the app (one the user made, not the app's own `exit`) must go to the window first.
    pub fn holds_back(&self) -> bool {
        !self.open.load(Ordering::SeqCst)
    }
}

/// The app ends without the window's question (on the Mac Quit in the Dock and logging out end it at once, see `on_run_event`): the open
/// project's frame changes are saved without asking, so nothing is lost (SIDEREA-257). After the window decided (it asked, and the person
/// saved or discarded), nothing is written. Returns whether a save ran.
pub fn save_frames_on_unasked_exit(gate: &QuitGate, frames: &crate::frames::FramesState) -> bool {
    gate.holds_back() && frames.is_dirty() && frames.save().is_ok()
}
