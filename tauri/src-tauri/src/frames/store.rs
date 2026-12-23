//! The open project of the Frames step (SIDEREA-257; Swift: `ProjectStore`): the `FrameProject` with everything the person decided about
//! it, the edits that Undo takes back, whether it differs from what the last save wrote, and the saving. No Tauri types and no fixed
//! folders: every test runs on a temp folder.
//!
//! Every edit goes through `update` (or `update_if_changed`), which records the project as it was for Undo, marks it as unsaved and
//! counts a revision, so the table and the windows over it know when to ask again.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use stack_stacking::{
    FrameGroup, FrameImport, FrameProject, MissingFrame, NoBookmarks, ProjectFolder, RelinkFound,
    UndoHistory,
};

use crate::l10n::{tr, trf};
use crate::workspace::{WorkspaceError, WorkspaceResult};

/// The project folder, the project as the person has it, and the project as the last save wrote it.
pub struct ProjectStore {
    folder: ProjectFolder,
    project: FrameProject,
    saved: FrameProject,
    history: UndoHistory<FrameProject>,
    revision: u64,
    /// What the last Locate found, for the bar of the step; cleared with the next edit of another kind.
    relink_note: Option<String>,
}

fn failed(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

impl ProjectStore {
    /// The store of a project that was opened or created in `folder`.
    pub fn new(folder: ProjectFolder, project: FrameProject) -> ProjectStore {
        ProjectStore {
            folder,
            saved: project.clone(),
            project,
            history: UndoHistory::new(),
            revision: 0,
            relink_note: None,
        }
    }

    pub fn folder(&self) -> &ProjectFolder {
        &self.folder
    }

    pub fn project(&self) -> &FrameProject {
        &self.project
    }

    /// Counts the changes of the project; the table and the windows over it ask again when it moved.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the project changed since it was opened or saved (Undo back to the saved state counts as saved).
    pub fn is_dirty(&self) -> bool {
        self.project != self.saved
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// The name of the edit Undo takes back, for the menu item ("Exclude Frames").
    pub fn undo_name(&self) -> Option<&str> {
        self.history.undo_name()
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.history.redo_name()
    }

    /// The edits Undo can take back, oldest first.
    pub fn undo_names(&self) -> Vec<&str> {
        self.history.undo_names()
    }

    pub fn relink_note(&self) -> Option<&str> {
        self.relink_note.as_deref()
    }

    // MARK: Edits

    /// Changes the project and counts it as an edit named `action` for Undo; a change that changes nothing is not recorded. Returns
    /// whether the project changed.
    pub fn update(&mut self, action: &str, change: impl FnOnce(&mut FrameProject)) -> bool {
        let mut changed = self.project.clone();
        change(&mut changed);
        if changed == self.project {
            return false;
        }
        let before = std::mem::replace(&mut self.project, changed);
        self.history.record(action, before);
        self.revision += 1;
        true
    }

    /// An edit Undo cannot follow (it deletes something on disk): the earlier edits can no longer be undone, because a snapshot from
    /// before would bring back what the edit removed.
    pub fn update_clearing_history(&mut self, change: impl FnOnce(&mut FrameProject)) {
        self.history.clear();
        change(&mut self.project);
        self.revision += 1;
    }

    /// A change that is saved with the project but is not an edit of the frames, so Undo must not take it back along with one (the
    /// Stack step's settings: every drag of a slider would fill the history).
    pub fn update_without_undo(&mut self, change: impl FnOnce(&mut FrameProject)) {
        change(&mut self.project);
        self.revision += 1;
    }

    /// Takes back the newest edit; the name of the project and the settings of the Stack step stay, as they are not an edit of the frames.
    pub fn undo(&mut self) -> bool {
        match self.history.undo(self.project.clone()) {
            Some(before) => {
                self.restore(before);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.history.redo(self.project.clone()) {
            Some(after) => {
                self.restore(after);
                true
            }
            None => false,
        }
    }

    fn restore(&mut self, snapshot: FrameProject) {
        let mut restored = snapshot;
        restored.name = self.project.name.clone();
        restored.stack_settings = self.project.stack_settings.clone();
        restored.export_overlay = self.project.export_overlay.clone();
        self.project = restored;
        self.revision += 1;
    }

    // MARK: Frames

    pub fn move_frames(&mut self, urls: &BTreeSet<PathBuf>, group: FrameGroup) {
        if !urls.is_empty() {
            self.update(&tr("Move Frames"), |project| {
                project.move_frames(urls, group)
            });
        }
    }

    /// Takes frames out of the project; the files on disk stay.
    pub fn remove(&mut self, urls: &BTreeSet<PathBuf>) {
        if !urls.is_empty() {
            self.update(&tr("Remove Frames"), |project| project.remove(urls));
        }
    }

    pub fn set_excluded(&mut self, urls: &BTreeSet<PathBuf>, is_excluded: bool) {
        if urls.is_empty()
            || !urls
                .iter()
                .any(|url| self.project.is_excluded(url) != is_excluded)
        {
            return;
        }
        let action = if is_excluded {
            tr("Exclude Frames")
        } else {
            tr("Include Frames")
        };
        self.update(&action, |project| project.set_excluded(urls, is_excluded));
    }

    pub fn set_kept(&mut self, urls: &BTreeSet<PathBuf>, is_kept: bool) {
        let action = if is_kept {
            tr("Keep Frames Anyway")
        } else {
            tr("Remove Keep")
        };
        self.update(&action, |project| project.set_kept(urls, is_kept));
    }

    /// Adds the frames of a scan (headers read off to the side) and puts a frame that is back where it was.
    pub fn merge(&mut self, result: &FrameImport) {
        if !result.added.is_empty() {
            self.update(&tr("Add Frames"), |project| project.merge(result));
        }
    }

    /// The files of the project that a scan skips as known.
    pub fn known_urls(&self) -> BTreeSet<PathBuf> {
        self.project.known_urls()
    }

    /// The frames that are missing now: what Locate looks for.
    pub fn missing(&self) -> Vec<MissingFrame> {
        self.project.missing.clone()
    }

    /// Links the frames Locate found below `folder` again (one undo step) and keeps what it did for the bar of the step. `missing` is how
    /// many frames were missing when it looked. Returns how many were linked again; none is an error that names the folder.
    pub fn link_found(
        &mut self,
        found: &[RelinkFound],
        folder: &Path,
        missing: usize,
    ) -> WorkspaceResult<usize> {
        let mut linked = 0;
        self.update(&tr("Locate Missing Frames"), |project| {
            linked = project.relink(found);
        });
        if linked == 0 {
            self.relink_note = None;
            let name = folder
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Err(WorkspaceError(trf(
                "None of the %lld missing frames was found in “%@”. Choose the folder that holds the frames, or one above it. The file names must be the same.",
                &[&missing, &name],
            )));
        }
        let remaining = self.project.missing.len();
        self.relink_note = Some(if remaining == 0 {
            tr("All missing frames were found again.")
        } else {
            trf(
                "Found again: %lld. Still missing: %lld.",
                &[&linked, &remaining],
            )
        });
        Ok(linked)
    }

    // MARK: Saving

    /// Writes the manifest into the project folder. The project takes the name of its folder, like a document does. An edit made while
    /// the file was written is not in it, so the project stays unsaved then; here the write is one step under the lock.
    pub fn save(&mut self) -> WorkspaceResult<()> {
        let mut saving = self.project.clone();
        saving.name = self.folder.url.file_name().map_or_else(
            || saving.name.clone(),
            |name| name.to_string_lossy().into_owned(),
        );
        saving.write(&self.folder, &NoBookmarks).map_err(failed)?;
        self.project.name = saving.name.clone();
        self.saved = saving;
        Ok(())
    }
}
