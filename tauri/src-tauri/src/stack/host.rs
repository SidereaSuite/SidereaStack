//! How the Stack step reaches the open project (SIDEREA-259). The project belongs to the Frames step's store; the Stack step only reads
//! a copy and makes the few edits that are its own (settings, master choices, variants, tiles). A trait keeps this module free of the
//! Frames step's internals, so every test here runs on a store of its own over a temp folder.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use stack_stacking::{FrameProject, ProjectFolder};

use crate::frames::store::ProjectStore;

/// The project as it is at this moment.
#[derive(Debug, Clone)]
pub struct Current {
    pub folder: ProjectFolder,
    pub project: FrameProject,
    /// Counts the changes of the project (`ProjectStore::revision`).
    pub revision: u64,
    pub is_dirty: bool,
    /// The edits Undo can take back, the latest first (`ProjectStore::undo_names`).
    pub undo_names: Vec<String>,
}

pub trait ProjectHost: Send + Sync {
    /// A copy of the open project; `None` while none is open.
    fn current(&self) -> Option<Current>;
    /// Changes the project in `folder`: another folder (the person switched projects meanwhile) changes nothing. `action` names an edit
    /// Undo can take back; `None` is a change Undo leaves alone (the settings column). `change` runs under the project's lock: it only
    /// applies a finished edit, never reads files. Returns whether the project changed.
    fn edit(
        &self,
        folder: &std::path::Path,
        action: Option<&str>,
        change: &mut dyn FnMut(&mut FrameProject),
    ) -> bool;
    /// Frames are being added: a run must wait for them.
    fn is_importing(&self) -> bool;
    /// The project folder, without copying the project.
    fn folder(&self) -> Option<PathBuf> {
        self.current().map(|current| current.folder.url)
    }
}

/// A host over a store of its own: what the tests use, and what a window without a Frames step would use.
#[derive(Default)]
pub struct StoreHost {
    store: Mutex<Option<ProjectStore>>,
    importing: AtomicBool,
}

impl StoreHost {
    pub fn new(folder: ProjectFolder, project: FrameProject) -> StoreHost {
        StoreHost {
            store: Mutex::new(Some(ProjectStore::new(folder, project))),
            importing: AtomicBool::new(false),
        }
    }

    pub fn set_importing(&self, importing: bool) {
        self.importing.store(importing, Ordering::SeqCst);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<ProjectStore>> {
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl ProjectHost for StoreHost {
    fn current(&self) -> Option<Current> {
        self.lock().as_ref().map(|store| Current {
            folder: store.folder().clone(),
            project: store.project().clone(),
            revision: store.revision(),
            is_dirty: store.is_dirty(),
            undo_names: store.undo_names().into_iter().map(str::to_string).collect(),
        })
    }

    fn edit(
        &self,
        folder: &std::path::Path,
        action: Option<&str>,
        change: &mut dyn FnMut(&mut FrameProject),
    ) -> bool {
        let mut guard = self.lock();
        let Some(store) = guard.as_mut().filter(|store| store.folder().url == folder) else {
            return false;
        };
        let before = store.revision();
        match action {
            Some(action) => {
                store.update(action, |project| change(project));
            }
            None => store.update_without_undo(|project| change(project)),
        }
        store.revision() != before
    }

    fn is_importing(&self) -> bool {
        self.importing.load(Ordering::SeqCst)
    }
}

/// The host over the Frames step's store as the Analyze step reaches it (`ProjectAccess`): the app's adapter, one for both steps.
pub struct AccessHost {
    access: std::sync::Arc<dyn crate::analyze::access::ProjectAccess>,
    importing: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
}

impl AccessHost {
    /// `importing` tells whether frames are being added to the project.
    pub fn new(
        access: std::sync::Arc<dyn crate::analyze::access::ProjectAccess>,
        importing: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> AccessHost {
        AccessHost { access, importing }
    }
}

impl ProjectHost for AccessHost {
    fn current(&self) -> Option<Current> {
        crate::analyze::access::read(&*self.access, |store| Current {
            folder: store.folder().clone(),
            project: store.project().clone(),
            revision: store.revision(),
            is_dirty: store.is_dirty(),
            undo_names: store.undo_names().into_iter().map(str::to_string).collect(),
        })
    }

    fn edit(
        &self,
        folder: &std::path::Path,
        action: Option<&str>,
        change: &mut dyn FnMut(&mut FrameProject),
    ) -> bool {
        let mut changed = false;
        crate::analyze::access::change(&*self.access, |store| {
            if store.folder().url != folder {
                return;
            }
            let before = store.revision();
            match action {
                Some(action) => {
                    store.update(action, |project| change(project));
                }
                None => store.update_without_undo(|project| change(project)),
            }
            changed = store.revision() != before;
        });
        changed
    }

    fn is_importing(&self) -> bool {
        (self.importing)()
    }
}
