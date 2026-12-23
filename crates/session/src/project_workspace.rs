//! Swift: `ProjectWorkspace.swift` (SIDEREA-214). The rules of saving a project's open windows (`workspace.sidereasession` in the project
//! folder) and of where the image of a window comes from when it is restored. Plain state and path arithmetic: the app keeps the
//! timers and the windows around it.

use std::path::{Component, Path, PathBuf};

/// What to do with the project's workspace file when a save is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectWorkspaceAction {
    Write,
    Delete,
    Skip,
}

/// What a session package is opened as. Only the workspace of a project is bound to the project: it is restored under
/// [`ProjectWorkspacePolicy`] and its relative result paths start from the project folder. A session the person opens or saves by hand is
/// neither, whatever its file is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Ordinary,
    ProjectWorkspace,
}

impl SessionKind {
    /// The folder a relative result path in the session at `session` starts from: the project folder, which holds the workspace package
    /// directly. `None` for an ordinary session.
    pub fn project_folder_of(self, session: &Path) -> Option<PathBuf> {
        match self {
            SessionKind::ProjectWorkspace => session.parent().map(Path::to_path_buf),
            SessionKind::Ordinary => None,
        }
    }
}

/// The rules of saving a project's open windows, as a state machine the front end feeds with what happens. It knows nothing of timers,
/// windows or files.
///
/// An automatic save (a moment after a change, on leaving, on quit) never replaces windows that are still coming back or that a failed
/// restore left out; a save the person asked for always goes through and lifts that hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProjectWorkspacePolicy {
    is_restoring: bool,
    is_autosave_suspended: bool,
}

impl ProjectWorkspacePolicy {
    /// The workflow step every project starts in; a workspace with no window and only this step is not worth a file.
    pub const DEFAULT_STEP: &'static str = "frames";

    pub fn new() -> ProjectWorkspacePolicy {
        ProjectWorkspacePolicy::default()
    }

    /// True from attaching a project that has a workspace file until the restore has ended: the windows are not there yet, so an
    /// automatic save would find nothing to write and remove the file.
    pub fn is_restoring(&self) -> bool {
        self.is_restoring
    }

    /// True after a restore that could not bring everything back (or not be read), until the person saves the project themselves.
    pub fn is_autosave_suspended(&self) -> bool {
        self.is_autosave_suspended
    }

    /// A project was opened (or the workspace left it): earlier suspensions end. Call it synchronously with the change, before the
    /// restore runs.
    pub fn attach(&mut self, has_saved_workspace: bool) {
        self.is_restoring = has_saved_workspace;
        self.is_autosave_suspended = false;
    }

    /// Windows of a saved session start coming back. Only the project's own workspace counts.
    pub fn begin_restore(&mut self, kind: SessionKind) {
        if kind == SessionKind::ProjectWorkspace {
            self.is_restoring = true;
        }
    }

    /// The windows are back; `had_problems` when some could not be restored, so the file still holds more than the workspace shows.
    pub fn end_restore(&mut self, kind: SessionKind, had_problems: bool) {
        if kind == SessionKind::ProjectWorkspace {
            self.is_restoring = false;
            if had_problems {
                self.is_autosave_suspended = true;
            }
        }
    }

    /// The workspace file could not be read: it stays as it is until the person saves the project.
    pub fn read_failed(&mut self, kind: SessionKind) {
        if kind == SessionKind::ProjectWorkspace {
            self.is_restoring = false;
            self.is_autosave_suspended = true;
        }
    }

    /// What a save does now. `has_windows`: some image window is open. `active_step`: the shown workflow step, which is kept even
    /// with no window, except the default one. With neither, the file is removed, so the project opens empty again.
    pub fn decide(
        &mut self,
        automatic: bool,
        has_windows: bool,
        active_step: &str,
    ) -> ProjectWorkspaceAction {
        if automatic && (self.is_restoring || self.is_autosave_suspended) {
            return ProjectWorkspaceAction::Skip;
        }
        self.is_autosave_suspended = false;
        if has_windows || active_step != Self::DEFAULT_STEP {
            ProjectWorkspaceAction::Write
        } else {
            ProjectWorkspaceAction::Delete
        }
    }
}

/// Where the image of a window in the project's workspace comes from when it is restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectWorkspaceSource {
    /// No file of its own: the pixels go into the window's edit project.
    Embedded,
    /// A file. `path` is what the edit project stores: relative to the project folder when `is_project_relative` (a stack result inside
    /// the project), so a copy of the project or a moved folder finds its own results; else the absolute path.
    File {
        file: PathBuf,
        path: String,
        is_project_relative: bool,
    },
}

impl ProjectWorkspaceSource {
    /// True when the window's pixels have to go into its edit project, because no file holds them.
    pub fn embeds_pixels(&self) -> bool {
        matches!(self, ProjectWorkspaceSource::Embedded)
    }

    /// The source of a window: its own file, else its stack result file, else the pixels themselves. Either file is recorded relative to
    /// the project folder when it lies below it, so the path stays relative across saves.
    pub fn choose(
        file: Option<&Path>,
        result: Option<&Path>,
        project_folder: Option<&Path>,
    ) -> ProjectWorkspaceSource {
        let Some(url) = file.or(result) else {
            return ProjectWorkspaceSource::Embedded;
        };
        if let Some(folder) = project_folder
            && let Some(relative) = relative_path(url, folder)
        {
            return ProjectWorkspaceSource::File {
                file: url.to_path_buf(),
                path: relative,
                is_project_relative: true,
            };
        }
        ProjectWorkspaceSource::File {
            file: url.to_path_buf(),
            path: url.to_string_lossy().into_owned(),
            is_project_relative: false,
        }
    }

    /// The absolute path a stored `path` stands for: an absolute one stays, a relative one is below `project_folder`. `None` for a
    /// relative path without a project folder or one that would leave it (`..`): the path comes from a file anyone may have written.
    pub fn absolute_path(path: &str, project_folder: Option<&Path>) -> Option<String> {
        if is_absolute(path) {
            return Some(path.to_owned());
        }
        // A colon is an ordinary character of a name below the project folder (the project "M42/43" is the folder "M42:43"); on Windows
        // it is a drive or a stream and stays out.
        if !is_plain_relative_path(path, !cfg!(windows)) {
            return None;
        }
        project_folder.map(|folder| folder.join(path).to_string_lossy().into_owned())
    }
}

/// A leading `/`, a Windows drive (`C:\…`, `C:/…`) or a UNC path (`\\server\share`). A Windows path is only used where it was written.
fn is_absolute(path: &str) -> bool {
    if path.starts_with('/') || path.starts_with("\\\\") {
        return true;
    }
    let characters: Vec<char> = path.chars().take(3).collect();
    characters.len() == 3
        && characters[1] == ':'
        && (characters[2] == '/' || characters[2] == '\\')
        && characters[0].is_ascii_alphabetic()
}

/// Whether `path` stays below the folder it is joined to: names separated by `/`, none of them empty, `.` or `..`, no backslash or
/// NUL, and a colon only where `allows_colon` (Swift: `UntrustedPath.isPlainRelativePath`).
pub fn is_plain_relative_path(path: &str, allows_colon: bool) -> bool {
    path.split('/').all(|name| {
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.contains(['\\', '\0'])
            && (allows_colon || !name.contains(':'))
    })
}

/// `path` with the symbolic links of its existing part resolved and `.` and `..` folded: the longest existing ancestor is
/// canonicalized, the rest is appended as written.
fn resolved(path: &Path) -> PathBuf {
    let mut missing: Vec<Component> = Vec::new();
    let mut existing = path;
    loop {
        if let Ok(real) = existing.canonicalize() {
            let mut result = real;
            for component in missing.iter().rev() {
                match component {
                    Component::ParentDir => {
                        result.pop();
                    }
                    Component::CurDir => {}
                    other => result.push(other.as_os_str()),
                }
            }
            return result;
        }
        match (existing.parent(), existing.components().next_back()) {
            (Some(parent), Some(last)) => {
                missing.push(last);
                existing = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// The path of `file` below `folder` with `/` between the names, or `None` when it does not lie inside (compared by whole names, so
/// `M31x` is not inside `M31`).
fn relative_path(file: &Path, folder: &Path) -> Option<String> {
    let base = resolved(folder);
    let target = resolved(file);
    let relative = target.strip_prefix(&base).ok()?;
    let names: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!names.is_empty()).then(|| names.join("/"))
}
