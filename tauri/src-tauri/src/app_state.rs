//! What the app keeps between windows and runs (SIDEREA-250): the settings, the list of recent projects, the project that is open and the
//! rules for saving its windows. No Tauri types and no fixed folders: the app hands over its config folder, so the tests run all of it on
//! a temp folder and never touch the Swift app's preferences, Application Support or iCloud Drive.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use stack_core::l10n::{Language, set_language};
use stack_session::{ProjectWorkspaceAction, ProjectWorkspacePolicy, SessionKind};
use stack_stacking::time::Zone;
use stack_stacking::{FrameProject, NoBookmarks, ProjectFolder, RecentProject, RecentProjects};

use crate::documents::{Documents, RestoredDto, SavedViewDto};
use crate::l10n::{tr, trf};
use crate::settings::{Language as SettingLanguage, Settings, SettingsStore};
use crate::swift_import;
use crate::workspace::{WorkspaceError, WorkspaceResult};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The project that is open: its folder and the name its manifest carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub path: String,
    pub name: String,
}

/// One line of the list of recent projects in the start dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentEntryDto {
    pub path: String,
    pub name: String,
    /// Unix seconds; `null` for an entry saved before the date was kept.
    pub last_opened: Option<i64>,
    /// False when the folder is gone or holds no manifest any more: the entry is shown dimmed and cannot be opened.
    pub available: bool,
}

/// What a save of the project's windows did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SavedWorkspace {
    Written,
    Removed,
    Skipped,
}

pub struct AppState {
    settings_store: SettingsStore,
    settings: Mutex<Settings>,
    recents_path: PathBuf,
    recents: Mutex<RecentProjects>,
    project: Mutex<Option<ProjectInfo>>,
    policy: Mutex<ProjectWorkspacePolicy>,
    /// The zone a project is read in when its manifest names none; the system's in the app.
    time_zone: Zone,
    /// The language of the system as the window reports it (what "System" in the settings means); English until it does.
    system_language: Mutex<Language>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0))
}

impl AppState {
    const RECENTS_FILE: &'static str = "recent-projects.json";
    /// Written once the Swift preferences were looked at, so a later start does not take them over again.
    const IMPORT_MARKER: &'static str = "swift-import.done";

    /// Opens the state in `config_folder`. On the first start (no settings file, no marker) the settings and recent projects of the
    /// Swift app are taken over from the first of `swift_preferences` that exists; the Swift files are only read.
    pub fn new(config_folder: &Path, swift_preferences: &[PathBuf]) -> AppState {
        let settings_store = SettingsStore::new(config_folder);
        let recents_path = config_folder.join(Self::RECENTS_FILE);
        let marker = config_folder.join(Self::IMPORT_MARKER);
        let mut settings = settings_store.load();
        let mut recents = fs::read(&recents_path)
            .map(|data| RecentProjects::decoding(&data))
            .unwrap_or_default();
        if !settings_store.exists() && !marker.exists() {
            if let Some(imported) = swift_import::import_first(swift_preferences) {
                settings = imported.settings;
                recents = imported.recents;
                let _ = settings_store.save(&settings);
                let _ = Self::write_recents(&recents_path, &recents);
            }
            let _ = fs::create_dir_all(config_folder);
            let _ = fs::write(&marker, b"");
        }
        AppState {
            settings_store,
            settings: Mutex::new(settings),
            recents_path,
            recents: Mutex::new(recents),
            project: Mutex::new(None),
            policy: Mutex::new(ProjectWorkspacePolicy::new()),
            time_zone: Zone::utc(),
            system_language: Mutex::new(Language::English),
        }
    }

    /// The zone a project is read in when its manifest names none, and the one a new project is made in.
    #[must_use]
    pub fn with_time_zone(mut self, zone: Zone) -> AppState {
        self.time_zone = zone;
        self
    }

    fn write_recents(path: &Path, recents: &RecentProjects) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = recents.encoded().map_err(std::io::Error::other)?;
        fs::write(path, data)
    }

    // MARK: Settings

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    /// Keeps and saves the settings; what the window sent is read the way a file is, so a wrong value falls back on its default. The
    /// language of the core and the compute-thread limit follow before this answers.
    pub fn set_settings(&self, value: &serde_json::Value) -> WorkspaceResult<Settings> {
        // The window sends only what changed (`settingsSet` takes a part of the settings): the rest stays as it is.
        let mut merged = lock(&self.settings).to_json();
        if let (Some(merged), Some(changes)) = (merged.as_object_mut(), value.as_object()) {
            merged.extend(
                changes
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
        }
        let mut settings = Settings::from_json(&merged);
        // The Settings window does not know the Export step's options; they stay.
        settings.export_settings = lock(&self.settings).export_settings.clone();
        self.settings_store.save(&settings).map_err(|error| {
            WorkspaceError(trf("The settings could not be saved: %@", &[&error]))
        })?;
        *lock(&self.settings) = settings.clone();
        self.apply_language();
        self.apply_compute_threads();
        Ok(settings)
    }

    /// The Export step's options used last (JSON of the Swift `ExportSettings`).
    pub fn export_settings(&self) -> Option<serde_json::Value> {
        lock(&self.settings).export_settings.clone()
    }

    /// Remembers the Export step's options in the settings file.
    pub fn set_export_settings(&self, stored: serde_json::Value) {
        let mut settings = lock(&self.settings);
        settings.export_settings = Some(stored);
        let _ = self.settings_store.save(&settings);
    }

    // MARK: Language

    /// The language the interface is in: the one the settings name, or the system's for "System".
    pub fn language(&self) -> Language {
        match lock(&self.settings).language {
            SettingLanguage::En => Language::English,
            SettingLanguage::De => Language::German,
            SettingLanguage::System => *lock(&self.system_language),
        }
    }

    /// Sets the language of the core (module names, messages, the texts of this crate) to the one of the settings. Called when the
    /// app starts and before every answer that follows a change of the settings or of the system's language.
    pub fn apply_language(&self) -> Language {
        let language = self.language();
        set_language(language);
        language
    }

    /// Hands the "Compute threads" setting to `stack_core::threads`, which every parallel calculation asks. Called when the app starts
    /// (before any parallel work, so rayon's global pool takes the size) and after every change of the settings. Answers the number in
    /// force; what is computing already keeps its threads until it ends.
    pub fn apply_compute_threads(&self) -> usize {
        let threads = lock(&self.settings).compute_threads;
        stack_core::threads::set_limit(threads)
    }

    /// The window tells the language of the system (`navigator.languages`); the core follows when the setting is "System".
    pub fn set_system_language(&self, code: &str) -> Language {
        *lock(&self.system_language) = Language::from_code(code).unwrap_or(Language::English);
        self.apply_language()
    }

    // MARK: Recent projects

    /// The list as the start dialog shows it, newest first, each with whether its folder can still be opened.
    pub fn recent_projects(&self) -> Vec<RecentEntryDto> {
        lock(&self.recents)
            .entries()
            .iter()
            .map(|entry| RecentEntryDto {
                path: entry.path.clone(),
                name: entry.name.clone(),
                last_opened: entry.last_opened,
                available: ProjectFolder::new(&entry.path).has_manifest(),
            })
            .collect()
    }

    pub fn forget_recent(&self, path: &str) {
        let mut recents = lock(&self.recents);
        recents.remove(path);
        let _ = Self::write_recents(&self.recents_path, &recents);
    }

    fn remember(&self, info: &ProjectInfo) {
        let mut recents = lock(&self.recents);
        let mut entry = RecentProject::new(info.path.clone(), info.name.clone());
        entry.last_opened = Some(now());
        recents.opened(entry, None);
        let _ = Self::write_recents(&self.recents_path, &recents);
    }

    // MARK: The open project

    pub fn project(&self) -> Option<ProjectInfo> {
        lock(&self.project).clone()
    }

    /// Makes a project of the (new or empty) folder: the manifest and the subfolders. The folder is the project's own, the name is what
    /// the start dialog shows.
    pub fn new_project(&self, folder: &Path, name: &str) -> WorkspaceResult<ProjectInfo> {
        let name = name.trim();
        if name.is_empty() {
            return Err(WorkspaceError(tr("The project needs a name.")));
        }
        let project_folder = ProjectFolder::new(folder);
        let mut project = FrameProject::create(&project_folder, name, &NoBookmarks)
            .map_err(|error| WorkspaceError(error.to_string()))?;
        // A new project starts in the zone of this computer, like the Swift app's `TimeZone.current`.
        project.time_zone = self.time_zone.clone();
        project
            .write(&project_folder, &NoBookmarks)
            .map_err(|error| WorkspaceError(error.to_string()))?;
        Ok(self.attach(folder, name))
    }

    /// Opens a project folder; the name comes from its manifest.
    pub fn open_project(&self, folder: &Path) -> WorkspaceResult<ProjectInfo> {
        let project =
            FrameProject::open(&ProjectFolder::new(folder), &NoBookmarks, &self.time_zone)
                .map_err(|error| WorkspaceError(error.to_string()))?;
        Ok(self.attach(folder, &project.name))
    }

    /// Save Project As… (SIDEREA-273): copies the open project into `destination` (masters, results, logs, export and windows, not the
    /// cache) and makes the copy the open project. The copy takes the name of its folder, like a document its file's. The original stays
    /// as it is and keeps its place in the recent projects; a copy that fails changes nothing.
    pub fn save_project_as(&self, destination: &Path) -> WorkspaceResult<ProjectInfo> {
        let Some(source) = self.project_folder() else {
            return Err(WorkspaceError(tr("No project is open.")));
        };
        let name = destination
            .file_name()
            .map(|name| name.to_string_lossy().trim().to_owned())
            .filter(|name| !name.is_empty())
            .ok_or_else(|| WorkspaceError(tr("The project needs a name.")))?;
        ProjectFolder::new(source)
            .copy_project(
                &ProjectFolder::new(destination),
                &name,
                &NoBookmarks,
                &self.time_zone,
            )
            .map_err(|error| WorkspaceError(error.to_string()))?;
        Ok(self.attach(destination, &name))
    }

    fn attach(&self, folder: &Path, name: &str) -> ProjectInfo {
        let info = ProjectInfo {
            path: folder.to_string_lossy().into_owned(),
            name: name.to_owned(),
        };
        lock(&self.policy).attach(ProjectFolder::new(folder).workspace_url().exists());
        self.remember(&info);
        *lock(&self.project) = Some(info.clone());
        info
    }

    pub fn close_project(&self) {
        lock(&self.policy).attach(false);
        *lock(&self.project) = None;
    }

    pub fn project_folder(&self) -> Option<PathBuf> {
        self.project().map(|project| PathBuf::from(project.path))
    }

    /// Opens the windows the project had when it was last saved, if it saved any; `None` when there is no workspace file. The
    /// policy holds automatic saves back until the windows are there.
    pub fn restore_workspace(&self, documents: &Documents) -> WorkspaceResult<Option<RestoredDto>> {
        let Some(folder) = self.project_folder() else {
            return Err(WorkspaceError(tr("No project is open.")));
        };
        let file = ProjectFolder::new(&folder).workspace_url();
        if !file.exists() {
            lock(&self.policy).end_restore(SessionKind::ProjectWorkspace, false);
            return Ok(None);
        }
        lock(&self.policy).begin_restore(SessionKind::ProjectWorkspace);
        match documents.restore_session(&file, Some(&folder)) {
            Ok(restored) => {
                lock(&self.policy)
                    .end_restore(SessionKind::ProjectWorkspace, !restored.failures.is_empty());
                Ok(Some(restored))
            }
            Err(error) => {
                lock(&self.policy).read_failed(SessionKind::ProjectWorkspace);
                Err(error)
            }
        }
    }

    /// Saves the windows of the project (`workspace.sidereasession` in its folder), or removes the file when there is nothing to keep.
    /// `automatic` saves (a moment after a change, on leaving) obey the policy; the person's own save always goes through.
    pub fn save_workspace(
        &self,
        documents: &Documents,
        automatic: bool,
        views: &[SavedViewDto],
        active_step: &str,
    ) -> WorkspaceResult<SavedWorkspace> {
        let Some(folder) = self.project_folder() else {
            return Err(WorkspaceError(tr("No project is open.")));
        };
        let file = ProjectFolder::new(&folder).workspace_url();
        let action = lock(&self.policy).decide(automatic, !documents.is_empty(), active_step);
        match action {
            ProjectWorkspaceAction::Skip => Ok(SavedWorkspace::Skipped),
            ProjectWorkspaceAction::Delete => {
                if file.exists() {
                    fs::remove_dir_all(&file).map_err(|error| WorkspaceError(error.to_string()))?;
                }
                Ok(SavedWorkspace::Removed)
            }
            ProjectWorkspaceAction::Write => {
                documents.save_session(&file, views, Some(active_step), Some(&folder))?;
                Ok(SavedWorkspace::Written)
            }
        }
    }
}

/// The Export step keeps the options it was left with in the settings file.
impl crate::export_step::state::OptionsMemory for AppState {
    fn load(&self) -> Option<serde_json::Value> {
        self.export_settings()
    }

    fn save(&self, stored: serde_json::Value) {
        self.set_export_settings(stored);
    }
}
