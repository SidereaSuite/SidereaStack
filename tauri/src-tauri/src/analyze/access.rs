//! How the Analyze step reaches the open project (SIDEREA-259). The project belongs to the Frames step's store (the one place that holds
//! the edits, Undo and the unsaved state), so Analyze neither copies it nor keeps its own: every read and every change goes through
//! `with_store`, which hands the store over for the length of the call. Excluding and keeping frames and choosing the reference are edits
//! of that store, so the Frames and Stack steps see them at once.
//!
//! The tests use a bare store in a mutex; the app's adapter is over `FramesState` (see `frames_access` in `mod.rs`).

use std::sync::{Mutex, PoisonError};

use crate::frames::store::ProjectStore;

/// The open project's store, on loan.
pub trait ProjectAccess: Send + Sync {
    /// Runs `work` with the store of the open project; false (and `work` not run) when no project is open.
    fn with_store(&self, work: &mut dyn FnMut(&mut ProjectStore)) -> bool;
}

impl ProjectAccess for Mutex<Option<ProjectStore>> {
    fn with_store(&self, work: &mut dyn FnMut(&mut ProjectStore)) -> bool {
        let mut guard = self.lock().unwrap_or_else(PoisonError::into_inner);
        match guard.as_mut() {
            Some(store) => {
                work(store);
                true
            }
            None => false,
        }
    }
}

/// Reads one answer out of the store; `None` without a project.
pub fn read<T>(access: &dyn ProjectAccess, work: impl FnOnce(&ProjectStore) -> T) -> Option<T> {
    let mut work = Some(work);
    let mut answer = None;
    access.with_store(&mut |store| {
        if let Some(work) = work.take() {
            answer = Some(work(store));
        }
    });
    answer
}

/// Changes the store; `None` without a project.
pub fn change<T>(
    access: &dyn ProjectAccess,
    work: impl FnOnce(&mut ProjectStore) -> T,
) -> Option<T> {
    let mut work = Some(work);
    let mut answer = None;
    access.with_store(&mut |store| {
        if let Some(work) = work.take() {
            answer = Some(work(store));
        }
    });
    answer
}
