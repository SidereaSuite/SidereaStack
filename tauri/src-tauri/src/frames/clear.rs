//! Clear Project (SIDEREA-147, SIDEREA-274; Swift: `ProjectStore.presentClearProjectAlert`): empties the open project for a fresh start.
//! Every frame and what was decided about them leaves the manifest, the project's masters are deleted and so is the cache but for the undo
//! history of the image windows. The frame files, the results, the exports, the name and the settings stay. Deleting files cannot be taken
//! back, so the project's own Undo history goes too, and the project is saved so that the manifest and the folder agree.

use serde::Serialize;
use stack_stacking::{FrameGroup, FrameProject, ProjectCache};

use super::store::ProjectStore;
use crate::workspace::{WorkspaceError, WorkspaceResult};

/// How many frames of one group Clear Project takes out (the missing ones count).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClearGroupDto {
    pub name: String,
    pub count: usize,
}

/// What Clear Project will take out, for the question before it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClearSummaryDto {
    /// The groups that have frames, in the order of the sidebar.
    pub frames: Vec<ClearGroupDto>,
    /// The master frames in the project's own folder.
    pub masters: usize,
    /// The bytes of the cache without the undo history of the image windows.
    pub cache_bytes: i64,
}

pub fn summary_of(store: &ProjectStore) -> ClearSummaryDto {
    let project = store.project();
    let frames = FrameGroup::ALL
        .into_iter()
        .map(|group| ClearGroupDto {
            name: group.title(),
            count: project.session[group].len() + project.missing_in(group).len(),
        })
        .filter(|entry| entry.count > 0)
        .collect();
    let sizes = ProjectCache::new(store.folder().cache_url()).sizes();
    ClearSummaryDto {
        frames,
        masters: store.folder().masters().masters().len(),
        cache_bytes: sizes.stacking + sizes.analysis,
    }
}

/// Empties the project. The edit clears Undo (files go with it) and the manifest is written. A master or the cache that could not be
/// deleted does not stop the rest: the project is cleared and saved, and the first failure is the error.
pub fn clear(store: &mut ProjectStore) -> WorkspaceResult<()> {
    store.update_clearing_history(FrameProject::remove_all_frames);
    let masters = store.folder().masters().remove_all();
    let cache = ProjectCache::new(store.folder().cache_url()).clear_all_but_history();
    store.save()?;
    masters
        .and(cache)
        .map_err(|error| WorkspaceError(error.to_string()))
}
