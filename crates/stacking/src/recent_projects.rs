//! The list of recently opened projects (Swift: `RecentProjects.swift`). Pure data: the app keeps it wherever the platform keeps
//! preferences, so the directory is never read here.

use std::collections::BTreeSet;
use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

use crate::frame_project_file::FileBookmarking;
use crate::project_folder::ProjectFolder;
use crate::time::Moment;

/// Seconds between the Unix epoch and Swift's reference date (2001-01-01): `Date` is encoded relative to the latter.
const REFERENCE_DATE_OFFSET: i64 = 978_307_200;

/// One project folder in the list of recently opened projects. The bookmark lets a sandboxed app open the folder again without
/// asking; where the platform has none, the path alone is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentProject {
    pub path: String,
    pub name: String,
    pub bookmark: Option<Vec<u8>>,
    /// When the project was last opened, for the date in the start dialog (Unix seconds). `None` in a list written before the
    /// date was kept: such an entry shows no date.
    pub last_opened: Option<Moment>,
}

impl RecentProject {
    pub fn new(path: impl Into<String>, name: impl Into<String>) -> RecentProject {
        RecentProject {
            path: path.into(),
            name: name.into(),
            bookmark: None,
            last_opened: None,
        }
    }

    /// Swift: `id` (the path).
    pub fn id(&self) -> &str {
        &self.path
    }

    /// The project folder if it can still be found and holds a manifest: the bookmark is resolved first (it knows where a moved
    /// folder is now and opens the sandbox scope), then the path. `None` marks the entry as gone.
    pub fn folder(&self, bookmarks: &dyn FileBookmarking) -> Option<ProjectFolder> {
        let url = self
            .bookmark
            .as_deref()
            .and_then(|bookmark| bookmarks.resolve(bookmark))
            .unwrap_or_else(|| PathBuf::from(&self.path));
        let folder = ProjectFolder::new(url);
        folder.has_manifest().then_some(folder)
    }
}

/// The most recently opened projects, newest first, as the start dialog lists them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecentProjects {
    entries: Vec<RecentProject>,
}

impl RecentProjects {
    pub const LIMIT: usize = 10;

    pub fn new(mut entries: Vec<RecentProject>) -> RecentProjects {
        entries.truncate(Self::LIMIT);
        RecentProjects { entries }
    }

    pub fn entries(&self) -> &[RecentProject] {
        &self.entries
    }

    /// The project "Continue last project" opens: the newest entry whose path is not in `unavailable`, the paths of the folders
    /// that are gone.
    pub fn last_available(&self, unavailable: &BTreeSet<String>) -> Option<&RecentProject> {
        self.entries
            .iter()
            .find(|entry| !unavailable.contains(&entry.path))
    }

    /// Puts a project at the top. The same folder is listed once, with the newest name and bookmark; the oldest entry beyond
    /// `LIMIT` drops out. A folder that was moved and found through its bookmark has a new path: pass the old one as `replacing`
    /// so the entry it was opened from does not stay in the list as a second one.
    pub fn opened(&mut self, project: RecentProject, replacing: Option<&str>) {
        self.entries
            .retain(|entry| entry.path != project.path && Some(entry.path.as_str()) != replacing);
        self.entries.insert(0, project);
        self.entries.truncate(Self::LIMIT);
    }

    /// How a menu names an entry: its name, and where two entries share it, the folder it lies in ("M31 — ~/Astro/2026"), with
    /// `home` written as "~".
    pub fn menu_title(&self, entry: &RecentProject, home: &str) -> String {
        if !self
            .entries
            .iter()
            .any(|other| other.name == entry.name && other.path != entry.path)
        {
            return entry.name.clone();
        }
        let mut parent = parent_path(&entry.path);
        while parent.len() > 1 && parent.ends_with('/') {
            parent.pop();
        }
        if parent == home || parent.starts_with(&format!("{home}/")) {
            parent = format!("~{}", &parent[home.len()..]);
        }
        format!("{} — {parent}", entry.name)
    }

    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|entry| entry.path != path);
    }

    /// The list as JSON, readable by the Swift `RecentProjects(decoding:)` (dates in seconds since 2001-01-01, bookmarks as base64).
    pub fn encoded(&self) -> Result<Vec<u8>, serde_json::Error> {
        let entries: Vec<EntryJson> = self.entries.iter().map(EntryJson::from).collect();
        serde_json::to_vec(&entries)
    }

    /// An unreadable list is an empty one: losing the history is better than not starting.
    pub fn decoding(data: &[u8]) -> RecentProjects {
        let entries = serde_json::from_slice::<Vec<EntryJson>>(data)
            .ok()
            .and_then(|list| {
                list.into_iter()
                    .map(RecentProject::try_from)
                    .collect::<Result<Vec<_>, _>>()
                    .ok()
            })
            .unwrap_or_default();
        RecentProjects::new(entries)
    }
}

/// The folder an entry lies in, as `URL.deletingLastPathComponent().path` writes it.
fn parent_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(index) => trimmed[..index].to_string(),
        None if path.starts_with('/') => "/".to_string(),
        None => ".".to_string(),
    }
}

#[derive(Serialize, Deserialize)]
struct EntryJson {
    path: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bookmark: Option<String>,
    #[serde(
        rename = "lastOpened",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    last_opened: Option<f64>,
}

impl From<&RecentProject> for EntryJson {
    fn from(project: &RecentProject) -> EntryJson {
        EntryJson {
            path: project.path.clone(),
            name: project.name.clone(),
            bookmark: project
                .bookmark
                .as_deref()
                .map(|bytes| STANDARD.encode(bytes)),
            last_opened: project
                .last_opened
                .map(|moment| (moment - REFERENCE_DATE_OFFSET) as f64),
        }
    }
}

impl TryFrom<EntryJson> for RecentProject {
    type Error = base64::DecodeError;

    fn try_from(entry: EntryJson) -> Result<RecentProject, Self::Error> {
        Ok(RecentProject {
            path: entry.path,
            name: entry.name,
            bookmark: entry
                .bookmark
                .map(|text| STANDARD.decode(text))
                .transpose()?,
            last_opened: entry
                .last_opened
                .map(|seconds| seconds.round() as Moment + REFERENCE_DATE_OFFSET),
        })
    }
}
