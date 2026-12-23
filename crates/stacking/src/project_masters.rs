//! The `masters` folder of a project (Swift: `ProjectMasters.swift`): the masters a stack built are copied here, named after the run's
//! master name ("2026-04-20 NGC281 – Dark 180 s.fits", replaced only by a build with the same name) or, without a name,
//! `master-bias.fits`, `master-dark.fits`, `master-flat.fits` (replaced by the next build), and any master frame the user puts there is
//! listed too. The files are the truth: there is no index. They take part in matching next to the library's masters; an entry's `id` is
//! `project:` plus the file name without extension, so it never equals the id of a library master.

use crate::l10n::{tr, trf};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use stack_io::FitsReader;

use crate::master_library::{MasterEntry, MasterKind, entry_from_header, is_master};
use crate::master_naming::MasterNaming;
use crate::master_validity::MasterValidity;
use crate::project_folder::ProjectFolder;
use crate::swift_json::{SwiftJsonStyle, to_swift_json};

/// Where a master frame lives: in the project's `masters` folder or in the app-wide master library (Swift: `MasterOrigin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MasterOrigin {
    Project,
    Library,
}

impl MasterOrigin {
    pub fn is_project(self) -> bool {
        self == MasterOrigin::Project
    }

    /// Swift: `rawValue`.
    pub fn raw_value(self) -> &'static str {
        match self {
            MasterOrigin::Project => "project",
            MasterOrigin::Library => "library",
        }
    }

    /// "Dark 180 s · Project": a master's name with the place it lives, since the project's masters folder and the library both offer
    /// masters (Swift: `named(_:)`).
    pub fn named(self, name: &str) -> String {
        let place = match self {
            MasterOrigin::Project => tr("Project"),
            MasterOrigin::Library => tr("Library"),
        };
        trf("%1$@ · %2$@", &[&name, &place])
    }
}

/// The `masters` folder of a project (Swift: `ProjectMasters`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMasters {
    pub url: PathBuf,
}

impl ProjectMasters {
    pub const ID_PREFIX: &'static str = "project:";

    /// The nights the masters of this folder are valid for, as the person set them (SIDEREA-217): file name without extension ->
    /// validity. The files are the truth for the masters, so this only holds what a file cannot: it is read leniently and a file
    /// without an entry has the standard of its kind.
    pub const VALIDITY_FILE_NAME: &'static str = "validity.json";

    pub fn new(url: impl Into<PathBuf>) -> ProjectMasters {
        ProjectMasters { url: url.into() }
    }

    fn validity_path(&self) -> PathBuf {
        self.url.join(Self::VALIDITY_FILE_NAME)
    }

    /// The validities by file name without extension; empty when the file is missing or cannot be read (Swift decodes the whole
    /// dictionary or nothing).
    fn read_validities(&self) -> BTreeMap<String, MasterValidity> {
        let Ok(data) = fs::read(self.validity_path()) else {
            return BTreeMap::new();
        };
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(&data) else {
            return BTreeMap::new();
        };
        let found: Option<BTreeMap<String, MasterValidity>> = object
            .iter()
            .map(|(key, value)| Some((key.clone(), MasterValidity::from_json(value)?)))
            .collect();
        found.unwrap_or_default()
    }

    fn write_validities(&self, all: &BTreeMap<String, MasterValidity>) -> io::Result<()> {
        let mut object = Map::new();
        for (key, validity) in all {
            object.insert(key.clone(), validity.to_json());
        }
        let text = to_swift_json(&Value::Object(object), SwiftJsonStyle::PRETTY);
        let temporary = self.url.join(format!(".{}.tmp", Self::VALIDITY_FILE_NAME));
        fs::write(&temporary, text)?;
        fs::rename(&temporary, self.validity_path()).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    }

    /// Sets the nights a master of this folder is valid for; `None` goes back to the standard of its kind.
    pub fn set_validity(
        &self,
        validity: Option<MasterValidity>,
        entry: &MasterEntry,
    ) -> io::Result<()> {
        if entry.origin != MasterOrigin::Project {
            return Ok(());
        }
        let mut all = self.read_validities();
        let base: String = entry
            .id
            .chars()
            .skip(Self::ID_PREFIX.chars().count())
            .collect();
        match validity {
            Some(validity) => {
                all.insert(base, validity.normalized());
            }
            None => {
                all.remove(&base);
            }
        }
        if all.is_empty() {
            let _ = fs::remove_file(self.validity_path());
            return Ok(());
        }
        fs::create_dir_all(&self.url)?;
        self.write_validities(&all)
    }

    /// Forgets the validity of the master file with this name: a later run that writes a master under the same name replaces the file,
    /// and the new master must not inherit the period of the one it replaced. Names are compared without regard to letter case, as the
    /// disk may be (a master renamed by hand to "Master-Dark" is the file a run writes as "master-dark").
    pub fn clear_validity(&self, file_name: &str) -> io::Result<()> {
        let base = Path::new(file_name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let mut all = self.read_validities();
        let stale: Vec<String> = all
            .keys()
            .filter(|key| key.to_lowercase() == base)
            .cloned()
            .collect();
        if stale.is_empty() {
            return Ok(());
        }
        for key in stale {
            all.remove(&key);
        }
        if all.is_empty() {
            let _ = fs::remove_file(self.validity_path());
            return Ok(());
        }
        self.write_validities(&all)
    }

    /// The master bias, dark and flat files in the folder, read from their headers (never pixels), bias first. A fixed-name master is
    /// listed by what it is ("Dark 0.05 s"; the numbers are the ones of a key, a point: the Rust core writes English only).
    pub fn masters(&self) -> Vec<MasterEntry> {
        let validities = self.read_validities();
        let entries: Vec<MasterEntry> = self
            .fits_file_names()
            .into_iter()
            .filter_map(|file_name| {
                let file = self.url.join(&file_name);
                let info = FitsReader.read_info(&file).ok()?;
                if !is_master(&info.metadata) {
                    return None;
                }
                let base = Path::new(&file_name)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default();
                // A fixed `master-<kind>` file is listed by what it is ("Dark 180 s"); one the user named keeps its name, which already
                // ends in the kind and is what tells several sets apart.
                let name = if Self::is_fixed_name(&base) {
                    MasterNaming::library_name(&file, None, None).unwrap_or_else(|| base.clone())
                } else {
                    base.clone()
                };
                let mut entry =
                    entry_from_header(&format!("{}{base}", Self::ID_PREFIX), &name, &info, &file)?;
                entry.origin = MasterOrigin::Project;
                entry.validity = validities.get(&base).cloned();
                Some(entry)
            })
            .collect();
        MasterKind::ALL
            .into_iter()
            .flat_map(|kind| {
                entries
                    .iter()
                    .filter(move |entry| entry.kind == kind)
                    .cloned()
            })
            .collect()
    }

    /// Whether a file name (without extension) is one the pipeline gave an unnamed master: `master-bias`, `master-dark` or
    /// `master-flat`, followed by the set and session when the run had several ("master-flat-CL"). A name the user typed is not, even
    /// if it starts like one ("master-april – Dark 60 s", "master-dark-april – Dark 60 s"): it always carries the kind behind " – ",
    /// which a fixed name never has (the label parts of a fixed name have their spaces dropped).
    fn is_fixed_name(base: &str) -> bool {
        !base.contains(MasterNaming::SEPARATOR)
            && ["master-bias", "master-dark", "master-flat"]
                .iter()
                .any(|fixed| base == *fixed || base.starts_with(&format!("{fixed}-")))
    }

    /// The file of a master of this folder, named as it is on disk (the extension may be `.FITS`).
    pub fn url_for(&self, entry: &MasterEntry) -> PathBuf {
        let base: String = entry
            .id
            .chars()
            .skip(Self::ID_PREFIX.chars().count())
            .collect();
        let name = self
            .fits_file_names()
            .into_iter()
            .find(|name| {
                name.get(..name.len().saturating_sub(".fits".len())) == Some(base.as_str())
            })
            .unwrap_or_else(|| format!("{base}.fits"));
        self.url.join(name)
    }

    /// The names of the files with a FITS extension in any letter case, sorted.
    fn fits_file_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.url)
            .map(|listing| {
                listing
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
            .into_iter()
            .filter(|name| name.to_lowercase().ends_with(".fits"))
            .collect()
    }

    /// Deletes every master of this folder; other files the user put there stay.
    pub fn remove_all(&self) -> io::Result<()> {
        for entry in self.masters() {
            self.remove(&entry)?;
        }
        Ok(())
    }

    /// Deletes the master's file. Only masters of this folder can be deleted.
    pub fn remove(&self, entry: &MasterEntry) -> io::Result<()> {
        if entry.origin != MasterOrigin::Project {
            return Ok(());
        }
        fs::remove_file(self.url_for(entry))?;
        let _ = self.set_validity(None, entry);
        Ok(())
    }
}

impl ProjectFolder {
    /// The masters built for this project (Swift: `masters`).
    pub fn masters(&self) -> ProjectMasters {
        ProjectMasters::new(self.masters_url())
    }
}
