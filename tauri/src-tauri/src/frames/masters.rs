//! The master library and the project's masters in the Frames step (SIDEREA-257; Swift: `MasterLibraryStore`, `ProjectMastersStore`).
//! `MasterLibrary` and `ProjectMasters` of `stack-stacking` decide what is in a library and what may be deleted: a file is only ever
//! removed through them, so nothing outside the library's own masters (and the index) or the project's masters folder can be touched.
//! This only runs them, lists their masters for the window and keeps the project's choices in step with what was deleted or moved.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stack_stacking::time::{TextStyle, Zone};
use stack_stacking::{
    FrameProject, MasterEntry, MasterKind, MasterLibrary, MasterListSection, MasterListing,
    MasterValidity, ProjectFolder,
};

use super::store::ProjectStore;
use crate::l10n::{tr, trf};
use crate::workspace::{WorkspaceError, WorkspaceResult};

fn failed(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

/// Where the library lives: the folder chosen in the settings, else the default one.
pub fn library_folder(chosen: Option<&str>, default: &Path) -> PathBuf {
    chosen
        .filter(|folder| !folder.is_empty())
        .map_or_else(|| default.to_path_buf(), PathBuf::from)
}

/// Whether the folder holds a master library (an index and masters of a library that was there before).
pub fn holds_library(folder: &Path) -> bool {
    MasterLibrary::holds_library(folder)
}

/// What happens to the masters of the library when its folder changes (SIDEREA-219).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Transfer {
    Move,
    Copy,
    None,
}

/// One master as a row of a list.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MasterRowDto {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub kind_name: String,
    pub values: String,
    pub details: String,
    pub is_used_by_project: bool,
    pub validity_text: String,
    pub validity_from: Option<String>,
    pub validity_until: Option<String>,
    pub validity_is_unlimited: bool,
    /// A master of the project that the library holds a copy of.
    pub in_library: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MasterSectionDto {
    pub kind: &'static str,
    pub title: String,
    pub rows: Vec<MasterRowDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MastersDto {
    pub count: usize,
    pub sections: Vec<MasterSectionDto>,
}

fn sections_dto(
    sections: Vec<MasterListSection>,
    in_library: impl Fn(&MasterEntry) -> bool,
) -> MastersDto {
    MastersDto {
        count: sections.iter().map(MasterListSection::count).sum(),
        sections: sections
            .into_iter()
            .map(|section| MasterSectionDto {
                kind: section.kind.raw_value(),
                title: section.title(),
                rows: section
                    .rows
                    .into_iter()
                    .map(|row| MasterRowDto {
                        in_library: in_library(&row.entry),
                        kind: row.entry.kind.raw_value(),
                        kind_name: row.entry.kind.title(),
                        validity_from: row.validity.from.clone(),
                        validity_until: row.validity.until.clone(),
                        validity_is_unlimited: row.validity.is_unlimited(),
                        id: row.entry.id.clone(),
                        name: row.entry.name.clone(),
                        values: row.values,
                        details: row.details,
                        is_used_by_project: row.is_used_by_project,
                        validity_text: row.validity_text,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The library as the page shows it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDto {
    pub folder: String,
    pub is_default: bool,
    /// Where the library lives while the settings name no folder ("Default" in the settings goes there).
    pub default_folder: String,
    /// The person chose a folder for the library and it is not there (a drive that is not connected).
    pub folder_is_missing: bool,
    /// The folder holds an `index.json`, so there is something to delete even when no master is listed.
    pub holds_library: bool,
    pub masters: MastersDto,
}

/// The library at `folder`, its masters grouped by kind with what the project makes of them.
pub fn library_view(
    folder: &Path,
    default: &Path,
    project: Option<&FrameProject>,
    default_zone: &Zone,
) -> WorkspaceResult<LibraryDto> {
    let library = MasterLibrary::new(folder);
    let is_default = folder == default;
    let masters = if folder.exists() {
        library.masters().map_err(failed)?
    } else {
        Vec::new()
    };
    Ok(LibraryDto {
        folder: folder.to_string_lossy().into_owned(),
        is_default,
        default_folder: default.to_string_lossy().into_owned(),
        folder_is_missing: !is_default && !folder.exists(),
        holds_library: MasterLibrary::holds_library(folder),
        masters: sections_dto(listing_of(&masters, project, default_zone), |_| false),
    })
}

fn listing_of(
    masters: &[MasterEntry],
    project: Option<&FrameProject>,
    default_zone: &Zone,
) -> Vec<MasterListSection> {
    let empty = Default::default();
    let (choices, zone) = project.map_or((&empty, default_zone.clone()), |project| {
        (&project.master_choices, project.time_zone.clone())
    });
    MasterListing::sections(masters, choices, &zone, TextStyle::current())
}

/// The masters in the project's own `masters` folder.
pub fn project_masters_view(
    folder: &ProjectFolder,
    project: &FrameProject,
    library: &[MasterEntry],
) -> MastersDto {
    let masters = folder.masters().masters();
    sections_dto(
        listing_of(&masters, Some(project), &project.time_zone),
        |entry| library.iter().any(|held| held.is_same_master(entry)),
    )
}

/// The masters of the library, newest first; none while the folder is not there.
pub fn library_masters(folder: &Path) -> Vec<MasterEntry> {
    if !folder.exists() {
        return Vec::new();
    }
    MasterLibrary::new(folder).masters().unwrap_or_default()
}

/// The project's masters, then the library's: the candidates a project can use.
pub fn candidates(folder: Option<&ProjectFolder>, library: &Path) -> Vec<MasterEntry> {
    let mut all = folder
        .map(|folder| folder.masters().masters())
        .unwrap_or_default();
    all.extend(library_masters(library));
    all
}

/// The validity a master gets from the window: `None` goes back to the standard of its kind.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValidityDto {
    pub from: Option<String>,
    pub until: Option<String>,
}

impl ValidityDto {
    /// `None` when a night is no `yyyy-MM-dd` text or the start lies after the end.
    fn validity(&self) -> WorkspaceResult<MasterValidity> {
        for night in [&self.from, &self.until].into_iter().flatten() {
            if !MasterValidity::is_night(night) {
                return Err(WorkspaceError(trf(
                    "“%@” is not a night (yyyy-MM-dd).",
                    &[night],
                )));
            }
        }
        if let (Some(from), Some(until)) = (&self.from, &self.until)
            && from > until
        {
            return Err(WorkspaceError(tr("The start is after the end.")));
        }
        Ok(MasterValidity::new(
            self.from.as_deref(),
            self.until.as_deref(),
        ))
    }
}

// MARK: Library

pub fn rename(folder: &Path, id: &str, name: &str) -> WorkspaceResult<()> {
    MasterLibrary::new(folder).rename(id, name).map_err(failed)
}

pub fn set_library_validity(
    folder: &Path,
    id: &str,
    validity: Option<&ValidityDto>,
) -> WorkspaceResult<()> {
    let validity = validity.map(ValidityDto::validity).transpose()?;
    MasterLibrary::new(folder)
        .set_validity(id, validity)
        .map_err(failed)
}

/// Copies finished masters into the library; the files that are no masters are named in the answer.
pub fn import(folder: &Path, files: &[PathBuf]) -> Vec<String> {
    let library = MasterLibrary::new(folder);
    files
        .iter()
        .filter_map(|file| {
            library.add(file, None).err().map(|error| {
                let name = file
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                trf("Not imported: %@. %@", &[&name, &error])
            })
        })
        .collect()
}

/// Deletes a master of the library and takes it out of the slots of the project that used it (only once the file is gone, so a failed
/// delete keeps the assignment).
pub fn remove_library_master(
    folder: &Path,
    id: &str,
    store: Option<&mut ProjectStore>,
) -> WorkspaceResult<()> {
    let library = MasterLibrary::new(folder);
    let master = library.master(id).map_err(failed)?;
    library.remove(id).map_err(failed)?;
    if let (Some(master), Some(store)) = (master, store) {
        forget(store, &master);
    }
    Ok(())
}

/// Deletes every master of the library and its index, nothing else in the folder (SIDEREA-221); the window asks first. Returns how many
/// masters were removed.
pub fn remove_library(folder: &Path, store: Option<&mut ProjectStore>) -> WorkspaceResult<usize> {
    let library = MasterLibrary::new(folder);
    let masters = library.masters().unwrap_or_default();
    let removed = library.remove_all().map_err(failed)?;
    if let Some(store) = store {
        for master in &masters {
            forget(store, master);
        }
    }
    Ok(removed)
}

fn forget(store: &mut ProjectStore, master: &MasterEntry) {
    if master.is_accepted_in(&store.project().master_choices) {
        store.update_clearing_history(|project| project.reset_master_choices_using(master));
    }
}

/// Moves the masters of the library at `old` to `new`, or copies them, as the person chose (not into a folder that already holds a
/// library, which is taken over as it is).
pub fn change_folder(old: &Path, new: &Path, transfer: Transfer) -> WorkspaceResult<()> {
    if transfer == Transfer::None || new == old || MasterLibrary::holds_library(new) {
        return Ok(());
    }
    MasterLibrary::transfer(old, new, transfer == Transfer::Move).map_err(failed)?;
    Ok(())
}

// MARK: Project masters

fn project_master(folder: &ProjectFolder, id: &str) -> WorkspaceResult<MasterEntry> {
    folder
        .masters()
        .masters()
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| WorkspaceError(tr("This master is not in the project any more.")))
}

pub fn set_project_validity(
    folder: &ProjectFolder,
    id: &str,
    validity: Option<&ValidityDto>,
) -> WorkspaceResult<()> {
    let entry = project_master(folder, id)?;
    let validity = validity.map(ValidityDto::validity).transpose()?;
    folder
        .masters()
        .set_validity(validity, &entry)
        .map_err(failed)
}

/// Deletes a master of the project's masters folder and takes it out of the slots that used it.
pub fn remove_project_master(store: &mut ProjectStore, id: &str) -> WorkspaceResult<()> {
    let folder = store.folder().clone();
    let entry = project_master(&folder, id)?;
    folder.masters().remove(&entry).map_err(failed)?;
    forget(store, &entry);
    Ok(())
}

/// Copies a master of the project into the library with its name and validity; returns the library's entry (the copy it held already,
/// else the new one).
pub fn copy_to_library(
    library: &Path,
    folder: &ProjectFolder,
    id: &str,
) -> WorkspaceResult<MasterEntry> {
    let master = project_master(folder, id)?;
    let held = MasterLibrary::new(library).masters().unwrap_or_default();
    if let Some(copy) = held
        .into_iter()
        .find(|candidate| candidate.is_same_master(&master))
    {
        return Ok(copy);
    }
    let file = folder.masters().url_for(&master);
    MasterLibrary::new(library)
        .adopt(&master, &file)
        .map_err(failed)
}

/// Moves a master of the project into the library (SIDEREA-224): copied first, and only when that worked is the file in the project's
/// masters folder deleted. The slots that used it use the library's master.
pub fn move_to_library(library: &Path, store: &mut ProjectStore, id: &str) -> WorkspaceResult<()> {
    let folder = store.folder().clone();
    let master = project_master(&folder, id)?;
    let moved = copy_to_library(library, &folder, id)?;
    folder.masters().remove(&master).map_err(failed)?;
    if master.is_accepted_in(&store.project().master_choices) {
        store.update_clearing_history(|project| project.replace_master_choices(&master, &moved));
    }
    Ok(())
}

/// The kinds of master, in the order the lists show them.
pub fn kinds() -> [MasterKind; 3] {
    MasterKind::ALL
}
