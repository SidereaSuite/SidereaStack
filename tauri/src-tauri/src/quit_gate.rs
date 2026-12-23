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
