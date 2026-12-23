//! The image windows of the app (SIDEREA-248): every open image is a [`Workspace`] of its own, and the arrangement of the windows on
//! the dark surface (frames, stacking order, desktops) is the [`CanvasDesktops`] of `stack-session`. This module only joins the two
//! and answers the commands of `lib.rs`; it has no Tauri types, so the tests run it without a window. The rules of the arrangement
//! (placement, tile, cascade, keeping windows on the canvas, the session file) live in `stack-session`, the window only draws them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use stack_core::{
    CompanionImage, ImageBuffer, ImageReference, ParameterValue, ParameterValues, StepMask,
};
use stack_io::{ImageFormatRegistry, snapshot_file};
use stack_session::{
    BlinkSequence, CanvasDesktops, CanvasLayout, CanvasRect, CanvasSessionFile,
    CanvasSessionFileError, CanvasSessionWindow, CanvasWindow, CompareGroups, DropItem,
    EditProject, EditProjectFile, EditSource, ImageCandidate, ImageLookup, ImageMatch, LinkedView,
    ProjectWorkspaceSource, SessionRestoreNode, SessionSnapshot, ViewState, WindowDisposal,
    drop_items, match_reference, restore_order,
};
use uuid::Uuid;

use crate::l10n::{tr, trf};
use crate::settings::Settings;
use crate::snapshot;
use crate::workspace::{
    Clipboard, DEFAULT_PREVIEW_MAX_DIMENSION, DisplaySettings, DocumentDto, UsageDto, Workspace,
    WorkspaceError, WorkspaceResult, process_usage, raw_sensor_extensions,
};

/// The canvas size until the window reports its real one.
const DEFAULT_CANVAS: CanvasRect = CanvasRect {
    x: 0.0,
    y: 0.0,
    width: 1200.0,
    height: 800.0,
};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A window id as the window script knows it: the upper-case text the session file and `CanvasLayout` write.
pub fn id_text(id: Uuid) -> String {
    id.hyphenated().to_string().to_uppercase()
}

pub fn parse_id(text: &str) -> WorkspaceResult<Uuid> {
    Uuid::parse_str(text).map_err(|_| WorkspaceError(trf("“%@” is not a window id.", &[&text])))
}

/// Hears of every change of the session of a window: the id of the window and the new snapshot.
pub type SessionSink = Arc<dyn Fn(Uuid, &SessionSnapshot) + Send + Sync>;

/// What the window learns when an image opens in a window of its own.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedDto {
    pub id: String,
    pub document: DocumentDto,
    /// The arrangement after the window was placed (see [`Documents::canvas`]).
    pub canvas: Value,
}

/// The zoom and the visible part of one window, as the session file keeps them.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowViewDto {
    pub magnification: f64,
    pub is_fit: bool,
    pub center_x: f64,
    pub center_y: f64,
}

impl From<ViewState> for WindowViewDto {
    fn from(view: ViewState) -> Self {
        WindowViewDto {
            magnification: view.magnification,
            is_fit: view.is_fit,
            center_x: view.center_x,
            center_y: view.center_y,
        }
    }
}

impl From<WindowViewDto> for ViewState {
    fn from(view: WindowViewDto) -> Self {
        ViewState {
            magnification: view.magnification,
            is_fit: view.is_fit,
            center_x: view.center_x,
            center_y: view.center_y,
        }
    }
}

/// One window of the views the window script reports when the session is saved.
#[derive(Debug, Clone, Deserialize)]
pub struct SavedViewDto {
    pub id: String,
    #[serde(flatten)]
    pub view: WindowViewDto,
}

/// One window that a restored session opened again.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredWindowDto {
    pub id: String,
    pub document: DocumentDto,
    pub view: WindowViewDto,
}

/// What opening a session folder did: the windows that opened again, the arrangement, and the windows that could not (a file that is
/// gone, say; one window that cannot be restored does not stop the others).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoredDto {
    pub windows: Vec<RestoredWindowDto>,
    pub canvas: Value,
    pub failures: Vec<String>,
    /// The workflow step the session was saved in (a project's workspace); `null` for a plain session.
    pub active_step: Option<String>,
}

/// One dropped item for the window script: what it is and where it lives.
#[derive(Serialize)]
pub struct DropItemDto {
    pub kind: &'static str,
    pub path: String,
}

struct Entry {
    workspace: Arc<Workspace>,
    /// The file the image comes from; empty for an image without one (a finished stack, the result of another program).
    path: PathBuf,
    /// The name of an image without a file, for its window and for the session file.
    title: Option<String>,
}

struct State {
    entries: HashMap<Uuid, Entry>,
    desktops: CanvasDesktops,
    canvas: CanvasRect,
    /// The windows that are compared with each other (SIDEREA-248, `CompareGroups`) and the blink of the group of the active window.
    groups: CompareGroups,
    blink: Option<BlinkSequence>,
}

/// The settings that decide how a window starts.
#[derive(Debug, Clone, Copy)]
struct WindowDefaults {
    display: DisplaySettings,
    preview_max_dimension: usize,
}

impl Default for WindowDefaults {
    fn default() -> Self {
        WindowDefaults {
            display: DisplaySettings::default(),
            preview_max_dimension: DEFAULT_PREVIEW_MAX_DIMENSION,
        }
    }
}

pub struct Documents {
    clipboard: Clipboard,
    /// What a new window starts with, from the settings (SIDEREA-268): how it is displayed and the size of its live preview.
    defaults: Mutex<WindowDefaults>,
    formats: ImageFormatRegistry,
    sink: Arc<Mutex<Option<SessionSink>>>,
    last_usage: Mutex<Option<(f64, Instant)>>,
    state: Mutex<State>,
}

impl Documents {
    pub fn new() -> WorkspaceResult<Documents> {
        // Fails early (and the same way for every window) when the built-in modules have a duplicate id.
        Workspace::new()?;
        Ok(Documents {
            clipboard: Clipboard::default(),
            defaults: Mutex::new(WindowDefaults::default()),
            formats: ImageFormatRegistry::app(),
            sink: Arc::new(Mutex::new(None)),
            last_usage: Mutex::new(None),
            state: Mutex::new(State {
                entries: HashMap::new(),
                desktops: CanvasDesktops::new(),
                canvas: DEFAULT_CANVAS,
                groups: CompareGroups::new(),
                blink: None,
            }),
        })
    }

    /// `sink` hears of every change of the session of every window, also of windows that open later.
    pub fn set_sink(&self, sink: impl Fn(Uuid, &SessionSnapshot) + Send + Sync + 'static) {
        *lock(&self.sink) = Some(Arc::new(sink));
    }

    /// Takes over the settings that reach the image windows (SIDEREA-268): "Auto-stretch new images" and "Link channels" decide how a
    /// window opened from now on starts; the window that is open keeps its own display state. "Preview size" reaches every window, as
    /// the Swift app reads it with each preview run.
    pub fn apply_settings(&self, settings: &Settings) {
        let defaults = WindowDefaults {
            display: DisplaySettings {
                auto_stretch: settings.auto_stretch_on_open,
                linked_channels: settings.link_channels_on_open,
            },
            preview_max_dimension: settings.live_preview_max_dimension as usize,
        };
        *lock(&self.defaults) = defaults;
        for (_, workspace) in self.all() {
            workspace.set_preview_max_dimension(defaults.preview_max_dimension);
        }
    }

    /// Switches the automatic stretch of the window `id`. The windows of a linked compare group follow, so the images stay on one scale
    /// (Swift: `propagateAutoStretch`). Answers the ids of the windows that were switched, `id` included.
    pub fn set_auto_stretch(&self, id: &str, auto_stretch: bool) -> WorkspaceResult<Vec<String>> {
        let id = parse_id(id)?;
        let mut targets = vec![id];
        {
            let state = lock(&self.state);
            if let Some(group) = state
                .groups
                .group_containing(id)
                .filter(|group| group.is_linked())
            {
                targets.extend(group.windows().iter().copied().filter(|other| *other != id));
            }
        }
        let mut changed = Vec::with_capacity(targets.len());
        for target in targets {
            self.workspace(target)?.set_auto_stretch(auto_stretch);
            changed.push(id_text(target));
        }
        Ok(changed)
    }

    /// Switches between one stretch curve for all channels and one per channel, in the window `id` only.
    pub fn set_linked_channels(&self, id: &str, linked_channels: bool) -> WorkspaceResult<()> {
        self.workspace(parse_id(id)?)?
            .set_linked_channels(linked_channels);
        Ok(())
    }

    fn new_workspace(&self, id: Uuid) -> WorkspaceResult<Arc<Workspace>> {
        let workspace = Arc::new(Workspace::with_clipboard(Arc::clone(&self.clipboard))?);
        let defaults = *lock(&self.defaults);
        workspace.set_display(defaults.display);
        workspace.set_preview_max_dimension(defaults.preview_max_dimension);
        let sink = Arc::clone(&self.sink);
        workspace.set_listener(move |snapshot| {
            let current = lock(&sink).clone();
            if let Some(sink) = current {
                sink(id, snapshot);
            }
        });
        Ok(workspace)
    }

    /// The workspace of a window.
    pub fn workspace(&self, id: Uuid) -> WorkspaceResult<Arc<Workspace>> {
        lock(&self.state)
            .entries
            .get(&id)
            .map(|entry| Arc::clone(&entry.workspace))
            .ok_or_else(|| WorkspaceError(tr("This image window is not open.")))
    }

    /// The window the tools work on: the active one of the shown desktop.
    pub fn active_id(&self) -> Option<Uuid> {
        lock(&self.state).desktops.active().active_id()
    }

    /// The workspace of the active window.
    pub fn active(&self) -> WorkspaceResult<Arc<Workspace>> {
        let state = lock(&self.state);
        state
            .desktops
            .active()
            .active_id()
            .and_then(|id| state.entries.get(&id))
            .map(|entry| Arc::clone(&entry.workspace))
            .ok_or_else(|| WorkspaceError(tr("No image open.")))
    }

    /// Every workspace that is open, minimized windows and other desktops included.
    pub fn all(&self) -> Vec<(Uuid, Arc<Workspace>)> {
        lock(&self.state)
            .entries
            .iter()
            .map(|(id, entry)| (*id, Arc::clone(&entry.workspace)))
            .collect()
    }

    /// CPU load and memory of the app: they do not depend on an image.
    pub fn usage(&self) -> UsageDto {
        process_usage(&self.last_usage)
    }

    pub fn readable_extensions(&self) -> Vec<&'static str> {
        self.formats.readable_extensions()
    }

    /// The registry of the image windows.
    pub fn formats(&self) -> &ImageFormatRegistry {
        &self.formats
    }

    /// What Open Raw Sensor Data takes: the camera RAW files only.
    pub fn raw_sensor_extensions(&self) -> Vec<&'static str> {
        raw_sensor_extensions().to_vec()
    }

    pub fn len(&self) -> usize {
        lock(&self.state).entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The arrangement for the window script: `{desktops: [{windows, activeId}], activeIndex, names}`.
    pub fn canvas(&self) -> Value {
        let state = lock(&self.state);
        canvas_value(&state.desktops, state.canvas)
    }

    /// Reads the file into a window of its own on the shown desktop; the window gets the size and place the layout gives a new image
    /// and becomes the active one.
    pub fn open(&self, path: &Path) -> WorkspaceResult<OpenedDto> {
        let id = Uuid::new_v4();
        let workspace = self.new_workspace(id)?;
        let document = workspace.open(path)?;
        Ok(self.place(id, workspace, document, path.to_path_buf(), None))
    }

    /// [`Documents::open`] for a camera RAW file as the undeveloped Bayer mosaic (Open Raw Sensor Data); the window's edit project reads
    /// the file that way again.
    pub fn open_raw_sensor(&self, path: &Path) -> WorkspaceResult<OpenedDto> {
        let id = Uuid::new_v4();
        let workspace = self.new_workspace(id)?;
        let document = workspace.open_raw_sensor(path)?;
        Ok(self.place(id, workspace, document, path.to_path_buf(), None))
    }

    /// Opens an image that has no file of its own in a window: the result of another program (GraXpert), a finished stack. `title`
    /// names the window.
    pub fn open_image(&self, image: ImageBuffer, title: &str) -> WorkspaceResult<OpenedDto> {
        let id = Uuid::new_v4();
        let workspace = self.new_workspace(id)?;
        let (document, _) = workspace.open_image(image, None, Some(title), 0.0, &[], None)?;
        Ok(self.place(
            id,
            workspace,
            document,
            PathBuf::new(),
            Some(title.to_owned()),
        ))
    }

    /// Opens a finished stack that was saved to `path` (in the project's `results` folder) without reading it again: the window shows
    /// `image`, is named `title` and knows its file, so the project's workspace stores it relative to the project folder (SIDEREA-259).
    pub fn open_result(
        &self,
        image: ImageBuffer,
        path: &Path,
        title: &str,
    ) -> WorkspaceResult<OpenedDto> {
        let id = Uuid::new_v4();
        let workspace = self.new_workspace(id)?;
        let (document, _) = workspace.open_image(image, Some(path), Some(title), 0.0, &[], None)?;
        Ok(self.place(
            id,
            workspace,
            document,
            path.to_path_buf(),
            Some(title.to_owned()),
        ))
    }

    /// The open images another one can point at, each with the name and file it is found by; `except` (the window a step runs in)
    /// is left out, as an image cannot be combined with itself.
    fn other_images(&self, except: Uuid) -> Vec<(Uuid, Arc<Workspace>, ImageCandidate)> {
        lock(&self.state)
            .entries
            .iter()
            .filter(|(id, _)| **id != except)
            .map(|(id, entry)| {
                (
                    *id,
                    Arc::clone(&entry.workspace),
                    ImageCandidate {
                        title: entry.workspace.title(),
                        path: (!entry.path.as_os_str().is_empty())
                            .then(|| entry.path.to_string_lossy().into_owned()),
                    },
                )
            })
            .collect()
    }

    /// `parameters` carrying the current pixels of the open images their image parameters point at (Swift: `resolvingImages`).
    /// `chosen` names the window of an image parameter by its id, as the inspector's menu does (the identity decides first, as in
    /// the Swift app); a parameter without one, or whose window is closed, finds its image by file, then by name. An image that is
    /// not found stays unresolved and the module refuses with its own message.
    pub fn resolving_images(
        &self,
        window: Uuid,
        parameters: ParameterValues,
        chosen: &BTreeMap<String, String>,
    ) -> ParameterValues {
        let others = self.other_images(window);
        let candidates: Vec<ImageCandidate> = others.iter().map(|other| other.2.clone()).collect();
        let mut found = BTreeMap::new();
        for (id, value) in parameters.entries() {
            let ParameterValue::Image(Some(reference)) = value else {
                continue;
            };
            let by_identity = chosen
                .get(id)
                .and_then(|text| Uuid::parse_str(text).ok())
                .and_then(|window| others.iter().position(|other| other.0 == window));
            let index = by_identity.or_else(|| match match_reference(reference, &candidates) {
                ImageMatch::Found(index) => Some(index),
                ImageMatch::Ambiguous | ImageMatch::Missing => None,
            });
            if let Some(image) = index.and_then(|index| others[index].1.current_image()) {
                found.insert(id.clone(), image);
            }
        }
        parameters.resolving_shared_images(found)
    }

    /// Starts the live preview of a module in the window `id`; an image parameter is resolved first (see
    /// [`Documents::resolving_images`]).
    pub fn start_preview(
        &self,
        id: Uuid,
        module_id: &str,
        parameters: ParameterValues,
        mask: StepMask,
        chosen: &BTreeMap<String, String>,
    ) -> WorkspaceResult<()> {
        let parameters = self.resolving_images(id, parameters, chosen);
        self.workspace(id)?
            .start_preview(module_id, parameters, mask)
    }

    /// Applies a module to the image of the window `id` and waits for the step. When the module made a second image (the stars of
    /// Remove Stars) it opens in a window of its own and the answer is that window; the window of the step stays the active one.
    pub fn apply(
        &self,
        id: Uuid,
        module_id: &str,
        parameters: ParameterValues,
        mask: StepMask,
        chosen: &BTreeMap<String, String>,
    ) -> WorkspaceResult<Option<OpenedDto>> {
        let parameters = self.resolving_images(id, parameters, chosen);
        let companion = self.workspace(id)?.apply(module_id, parameters, mask)?;
        companion
            .map(|companion| self.open_companion(id, companion))
            .transpose()
    }

    /// Applies the copied steps to the window `id` (Paste Steps). Like applying the steps by hand, a second image a step made opens in a
    /// window of its own; the answer is the number of steps and those windows.
    pub fn paste_steps(&self, id: Uuid) -> WorkspaceResult<(usize, Vec<OpenedDto>)> {
        let (count, companions) = self.workspace(id)?.paste_steps()?;
        let opened = companions
            .into_iter()
            .map(|companion| self.open_companion(id, companion))
            .collect::<WorkspaceResult<Vec<_>>>()?;
        Ok((count, opened))
    }

    /// Opens the second image a step of the window `of` made as a window of its own, named "<name of the image> – <suffix>". It is a
    /// separate image with its own history; the window `of` stays the active one, so the work goes on with it (Swift:
    /// `Workspace.openCompanion`).
    pub fn open_companion(
        &self,
        of: Uuid,
        companion: CompanionImage,
    ) -> WorkspaceResult<OpenedDto> {
        let base = {
            let state = lock(&self.state);
            state.entries.get(&of).and_then(|entry| {
                entry.title.clone().or_else(|| {
                    entry
                        .path
                        .file_stem()
                        .map(|stem| stem.to_string_lossy().into_owned())
                })
            })
        }
        .unwrap_or_else(|| tr("Untitled"));
        let suffix = stack_modules::l10n::translate(&companion.title_suffix);
        let mut opened = self.open_image(companion.image, &format!("{base} – {suffix}"))?;
        let mut state = lock(&self.state);
        if state.entries.contains_key(&of) {
            self.change_active(&mut state, |state| {
                state.desktops.update_active(|layout| layout.activate(of));
            });
            opened.canvas = canvas_value(&state.desktops, state.canvas);
        }
        Ok(opened)
    }

    /// Opens an edit project package in a window of its own. The second value is why the steps did not all replay (the window opens
    /// with the steps before the failing one).
    pub fn open_edit_project(
        &self,
        package: &Path,
        project_folder: Option<&Path>,
    ) -> WorkspaceResult<(OpenedDto, Option<String>)> {
        let id = Uuid::new_v4();
        let workspace = self.new_workspace(id)?;
        // An edit project has no title of its own: an image without a file is named after the package.
        let title = package
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned());
        // A step that combines the image with another one finds it among the windows that are open.
        let others = self.other_images(id);
        let restored = restore_package(&workspace, package, project_folder, title, &|reference| {
            lookup_among(reference, &others)
        })?;
        let opened = self.place(
            id,
            workspace,
            restored.document,
            restored.path,
            restored.title,
        );
        Ok((opened, restored.failure))
    }

    /// Writes the window `id` as an edit project package (`EditProjectFile`): its original, the steps that were applied and the painted
    /// mask. `project_folder` makes a file inside a project's folder a relative path.
    pub fn save_edit_project(
        &self,
        id: Uuid,
        package: &Path,
        project_folder: Option<&Path>,
    ) -> WorkspaceResult<()> {
        let (workspace, path) = {
            let state = lock(&self.state);
            let entry = state
                .entries
                .get(&id)
                .ok_or_else(|| WorkspaceError(tr("This image window is not open.")))?;
            (Arc::clone(&entry.workspace), entry.path.clone())
        };
        let (project, original) = capture(&workspace, &path, project_folder)?;
        EditProjectFile::write(&project, original.as_deref(), package)
            .map_err(|error| WorkspaceError(error.to_string()))?;
        // The package holds what the window shows, so closing the window loses nothing.
        workspace.session().mark_saved();
        Ok(())
    }

    /// The windows whose image has edits that no export, edit project or session holds (`Session::has_unsaved_edits`), in no
    /// particular order. The window asks before it discards them: closing a window, removing a desktop, replacing the windows by a session
    /// or a project, and quitting.
    pub fn unsaved_windows(&self) -> Vec<Uuid> {
        lock(&self.state)
            .entries
            .iter()
            .filter(|(_, entry)| entry.workspace.session().has_unsaved_edits())
            .map(|(id, _)| *id)
            .collect()
    }

    /// What the snapshot dialog of window `id` starts with (see [`snapshot::plan`]).
    pub fn snapshot_plan(
        &self,
        id: Uuid,
        project_folder: Option<&Path>,
        fallback: &Path,
    ) -> WorkspaceResult<snapshot::SnapshotPlan> {
        let (workspace, path, title) = self.window_source(id)?;
        let _ = workspace;
        let results = project_folder.map(|folder| folder.join("results"));
        Ok(snapshot::plan(
            path.as_deref(),
            title.as_deref(),
            results.as_deref(),
            fallback,
        ))
    }

    /// Saves the image of window `id` as a copy `directory/<typed name>.<extension>` (linear, Float32) and, when `open_after`, opens
    /// the copy in a window of its own. Returns the file and the opened window.
    pub fn save_snapshot(
        &self,
        id: Uuid,
        directory: &Path,
        typed: &str,
        open_after: bool,
    ) -> WorkspaceResult<(PathBuf, Option<OpenedDto>)> {
        let (workspace, path, _) = self.window_source(id)?;
        let target = snapshot::target(
            directory,
            typed,
            &snapshot_file::file_extension(path.as_deref()),
        )?;
        let image = workspace
            .session()
            .current_image()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        snapshot::write(&image, &target, &self.formats)?;
        let opened = if open_after {
            Some(self.open(&target)?)
        } else {
            None
        };
        Ok((target, opened))
    }

    /// The workspace of a window with the file it comes from (none for an image without one) and the name of such an image.
    fn window_source(
        &self,
        id: Uuid,
    ) -> WorkspaceResult<(Arc<Workspace>, Option<PathBuf>, Option<String>)> {
        let state = lock(&self.state);
        let entry = state
            .entries
            .get(&id)
            .ok_or_else(|| WorkspaceError(tr("This image window is not open.")))?;
        let path = (!entry.path.as_os_str().is_empty()).then(|| entry.path.clone());
        Ok((Arc::clone(&entry.workspace), path, entry.title.clone()))
    }

    /// Puts a window that is read into the state: its place on the shown desktop and the active window.
    fn place(
        &self,
        id: Uuid,
        workspace: Arc<Workspace>,
        document: DocumentDto,
        path: PathBuf,
        title: Option<String>,
    ) -> OpenedDto {
        let mut state = lock(&self.state);
        let canvas = state.canvas;
        let existing = state.desktops.active().windows().len();
        let frame = CanvasLayout::placement(
            document.width as i64,
            document.height as i64,
            existing,
            canvas,
        );
        state.entries.insert(
            id,
            Entry {
                workspace,
                path,
                title,
            },
        );
        self.change_active(&mut state, |state| {
            state
                .desktops
                .update_active(|layout| layout.add(CanvasWindow::new(id, frame)));
        });
        OpenedDto {
            id: id_text(id),
            document,
            canvas: canvas_value(&state.desktops, state.canvas),
        }
    }

    /// Runs `change`; when it made another window the active one, the live preview of the window that was active stops, so a preview
    /// never keeps running behind a window the user left.
    fn change_active(&self, state: &mut State, change: impl FnOnce(&mut State)) {
        let before = state.desktops.active().active_id();
        change(state);
        let after = state.desktops.active().active_id();
        if before != after
            && let Some(entry) = before.and_then(|id| state.entries.get(&id))
        {
            entry.workspace.cancel_preview();
        }
    }

    /// Changes the arrangement and answers it. `change` gets the desktops and the canvas.
    pub fn edit(&self, change: impl FnOnce(&mut CanvasDesktops, CanvasRect)) -> Value {
        let mut state = lock(&self.state);
        self.change_active(&mut state, |state| {
            let canvas = state.canvas;
            change(&mut state.desktops, canvas);
        });
        canvas_value(&state.desktops, state.canvas)
    }

    /// The canvas got another size: every window of every desktop is pulled back onto it.
    pub fn set_canvas_size(&self, width: f64, height: f64) -> Value {
        let mut state = lock(&self.state);
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            state.canvas = CanvasRect::new(0.0, 0.0, width, height);
            let canvas = state.canvas;
            for index in 0..state.desktops.desktops().len() {
                state
                    .desktops
                    .update(index, |layout| layout.keep_inside(canvas));
            }
        }
        canvas_value(&state.desktops, state.canvas)
    }

    /// Closes a window; its image is gone with it.
    pub fn close(&self, id: Uuid) -> Value {
        let mut state = lock(&self.state);
        self.change_active(&mut state, |state| {
            if let Some(index) = state.desktops.desktop_index(id) {
                state.desktops.update(index, |layout| layout.close(id));
            }
        });
        state.entries.remove(&id);
        leave_comparison(&mut state, id);
        canvas_value(&state.desktops, state.canvas)
    }

    /// Removes a desktop; with `Discard` the images of its windows are closed.
    pub fn remove_desktop(&self, index: usize, disposal: WindowDisposal) -> Value {
        let mut state = lock(&self.state);
        let mut closed = Vec::new();
        self.change_active(&mut state, |state| {
            let canvas = state.canvas;
            closed = state.desktops.remove(index, disposal, canvas);
        });
        for id in closed {
            state.entries.remove(&id);
            leave_comparison(&mut state, id);
        }
        canvas_value(&state.desktops, state.canvas)
    }

    /// What dropped paths are: images this app reads, edit project packages, session packages. Everything else is left out.
    pub fn classify_drop(&self, paths: &[String]) -> Vec<DropItemDto> {
        drop_items(paths, &self.formats)
            .into_iter()
            .map(|item| match item {
                DropItem::Image(path) => DropItemDto {
                    kind: "image",
                    path: path.to_string_lossy().into_owned(),
                },
                DropItem::EditProject(path) => DropItemDto {
                    kind: "editProject",
                    path: path.to_string_lossy().into_owned(),
                },
                DropItem::Session(path) => DropItemDto {
                    kind: "session",
                    path: path.to_string_lossy().into_owned(),
                },
            })
            .collect()
    }

    // MARK: The session file

    /// Writes every window of every desktop into a session folder (`CanvasSessionFile`). `views` are the zoom and visible part the window
    /// script reports per window; a window without one is saved as fitted. The package of a window is its edit project (SIDEREA-250):
    /// the original (a file by path, an image without a file as a FITS copy), the steps and the painted mask, so a Swift session
    /// opens here with its history and the other way round. `active_step` is the workflow step shown; `project_folder` is the
    /// folder of the project the session belongs to, which makes a file inside it a relative path.
    pub fn save_session(
        &self,
        path: &Path,
        views: &[SavedViewDto],
        active_step: Option<&str>,
        project_folder: Option<&Path>,
    ) -> WorkspaceResult<()> {
        let state = lock(&self.state);
        let views: HashMap<Uuid, WindowViewDto> = views
            .iter()
            .filter_map(|saved| Some((parse_id(&saved.id).ok()?, saved.view)))
            .collect();
        let mut captured: HashMap<Uuid, (EditProject, Option<Arc<ImageBuffer>>)> = HashMap::new();
        let mut windows: Vec<CanvasSessionWindow> = Vec::new();
        for (desktop, window) in state.desktops.all_windows() {
            let Some(entry) = state.entries.get(&window.id) else {
                continue;
            };
            captured.insert(
                window.id,
                capture(&entry.workspace, &entry.path, project_folder)?,
            );
            windows.push(CanvasSessionWindow {
                window,
                view: views.get(&window.id).copied().map_or(
                    ViewState {
                        magnification: 1.0,
                        is_fit: true,
                        center_x: 0.5,
                        center_y: 0.5,
                    },
                    ViewState::from,
                ),
                title: entry.title.clone(),
                desktop: desktop as i64,
            });
        }
        let count = state.desktops.desktops().len() as i64;
        let written = CanvasSessionFile::write(
            &windows,
            state.desktops.active().active_id(),
            count,
            state.desktops.active_index() as i64,
            state.desktops.names(),
            active_step,
            path,
            |_, window, folder| {
                let (project, original) = captured
                    .get(&window.window.id)
                    .ok_or_else(|| std::io::Error::other("The window is gone."))?;
                EditProjectFile::write(project, original.as_deref(), folder)
                    .map_err(|error| std::io::Error::other(error.to_string()))
            },
        )
        .map_err(session_error);
        // A session (and so a project's workspace) holds every window as an edit project: nothing in them is unsaved any more.
        if written.is_ok() {
            for id in captured.keys() {
                if let Some(entry) = state.entries.get(id) {
                    entry.workspace.session().mark_saved();
                }
            }
        }
        written
    }

    /// Replaces everything that is open by the windows of a session folder: the images open again in the order the restore order gives
    /// (an image that another window's steps refer to first), each with its steps replayed, its painted mask and the frame, state,
    /// desktop and view it was saved with. A window that cannot open (a file that is gone, say) is named in `failures`; it does not
    /// stop the others, and neither does a replay that stops at one step.
    pub fn restore_session(
        &self,
        path: &Path,
        project_folder: Option<&Path>,
    ) -> WorkspaceResult<RestoredDto> {
        let contents = CanvasSessionFile::read(path).map_err(session_error)?;
        let projects: Vec<Option<EditProject>> = contents
            .placements
            .iter()
            .map(|placement| EditProjectFile::read(&placement.edit_project_path).ok())
            .collect();
        let nodes: Vec<SessionRestoreNode> = contents
            .placements
            .iter()
            .zip(&projects)
            .map(|(placement, project)| {
                restore_node(placement.title.clone(), project.as_ref(), project_folder)
            })
            .collect();

        let mut opened: HashMap<usize, (Uuid, Arc<Workspace>, Restored)> = HashMap::new();
        let mut failures = Vec::new();
        for index in restore_order(&nodes) {
            let placement = &contents.placements[index];
            let id = placement.window.id;
            // The windows opened so far: the restore order opens an image before the windows whose steps point at it.
            let open_so_far: Vec<(Uuid, Arc<Workspace>, ImageCandidate)> = opened
                .values()
                .map(|(id, workspace, restored)| {
                    (
                        *id,
                        Arc::clone(workspace),
                        ImageCandidate {
                            title: workspace.title(),
                            path: (!restored.path.as_os_str().is_empty())
                                .then(|| restored.path.to_string_lossy().into_owned()),
                        },
                    )
                })
                .collect();
            let result = self.new_workspace(id).and_then(|workspace| {
                restore_package(
                    &workspace,
                    &placement.edit_project_path,
                    project_folder,
                    placement.title.clone(),
                    &|reference| lookup_among(reference, &open_so_far),
                )
                .map(|restored| (workspace, restored))
            });
            match result {
                Ok((workspace, mut restored)) => {
                    if let Some(failure) = restored.failure.take() {
                        failures.push(format!("{}: {failure}", restored.document.name));
                    }
                    opened.insert(index, (id, workspace, restored));
                }
                Err(error) => failures.push(trf("Window %@: %@", &[&(index + 1), &error])),
            }
        }

        let mut desktops = CanvasDesktops::new();
        while desktops.desktops().len() < contents.desktop_count {
            desktops.add(false);
        }
        for (index, name) in contents.desktop_names.iter().enumerate() {
            desktops.rename(index, name);
        }
        let mut windows = Vec::new();
        let mut entries = HashMap::new();
        for (index, placement) in contents.placements.iter().enumerate() {
            let Some((id, workspace, restored)) = opened.remove(&index) else {
                continue;
            };
            desktops.update(placement.desktop, |layout| layout.add(placement.window));
            entries.insert(
                id,
                Entry {
                    workspace,
                    path: restored.path,
                    title: restored.title,
                },
            );
            windows.push(RestoredWindowDto {
                id: id_text(id),
                document: restored.document,
                view: placement.view.into(),
            });
        }
        desktops.select(contents.active_desktop);
        if let Some(active) = contents.active_id {
            desktops.update_active(|layout| layout.activate(active));
        }

        let mut state = lock(&self.state);
        state.entries = entries;
        state.desktops = desktops;
        state.groups = CompareGroups::new();
        state.blink = None;
        Ok(RestoredDto {
            windows,
            canvas: canvas_value(&state.desktops, state.canvas),
            failures,
            active_step: contents.active_step,
        })
    }
}

/// What a window of an edit project package opened as.
struct Restored {
    document: DocumentDto,
    path: PathBuf,
    title: Option<String>,
    failure: Option<String>,
}

/// The edit project of a window and the pixels to embed (an image without a file has no other copy of its original).
fn capture(
    workspace: &Workspace,
    path: &Path,
    project_folder: Option<&Path>,
) -> WorkspaceResult<(EditProject, Option<Arc<ImageBuffer>>)> {
    let session = workspace.session();
    let original = session
        .original_image()
        .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
    let file = (!path.as_os_str().is_empty()).then_some(path);
    let chosen = ProjectWorkspaceSource::choose(file, None, project_folder);
    let embeds = chosen.embeds_pixels();
    let project = EditProject {
        source: EditProject::source_from(&chosen, workspace.raw_sensor_data()),
        steps: session.applied_steps(),
        painted_mask: session.painted_mask(),
    };
    Ok((project, embeds.then_some(original)))
}

/// Opens the package into `workspace`: reads the original (a file by path or the copy in the package), replays the steps and puts the
/// painted mask back.
fn restore_package(
    workspace: &Workspace,
    package: &Path,
    project_folder: Option<&Path>,
    title: Option<String>,
    images: &dyn Fn(&ImageReference) -> ImageLookup,
) -> WorkspaceResult<Restored> {
    let project =
        EditProjectFile::read(package).map_err(|error| WorkspaceError(error.to_string()))?;
    let original = EditProjectFile::original_path(&project, package, project_folder)
        .map_err(|error| WorkspaceError(error.to_string()))?;
    let raw_sensor_data = matches!(
        project.source,
        EditSource::File {
            raw_sensor_data: true,
            ..
        }
    );
    let image = workspace.read_file_as(&original, raw_sensor_data)?;
    let embedded = matches!(project.source, EditSource::Embedded);
    let file = (!embedded).then_some(original.as_path());
    let (document, failure) = workspace.open_image_with(
        image,
        file,
        title.as_deref(),
        0.0,
        &project.steps,
        project.painted_mask.clone(),
        images,
    )?;
    workspace.set_raw_sensor_data(raw_sensor_data);
    // The window now shows what the package on disk holds, so closing it loses nothing.
    workspace.session().mark_saved();
    Ok(Restored {
        document,
        path: file.map(Path::to_path_buf).unwrap_or_default(),
        title: embedded.then_some(title).flatten(),
        failure,
    })
}

/// The open image a saved reference points at, by file, then by name; ambiguous when several fit (Swift: `Workspace.document(matching:)`).
fn lookup_among(
    reference: &ImageReference,
    windows: &[(Uuid, Arc<Workspace>, ImageCandidate)],
) -> ImageLookup {
    let candidates: Vec<ImageCandidate> = windows.iter().map(|window| window.2.clone()).collect();
    match match_reference(reference, &candidates) {
        ImageMatch::Found(index) => windows[index]
            .1
            .current_image()
            .map_or(ImageLookup::Missing, ImageLookup::Found),
        ImageMatch::Ambiguous => ImageLookup::Ambiguous,
        ImageMatch::Missing => ImageLookup::Missing,
    }
}

/// What the restore order needs to know of a window: how it is named, which file it comes from and which images its steps combine with.
fn restore_node(
    title: Option<String>,
    project: Option<&EditProject>,
    project_folder: Option<&Path>,
) -> SessionRestoreNode {
    let Some(project) = project else {
        return SessionRestoreNode {
            title,
            path: None,
            references: Vec::new(),
        };
    };
    let path = match &project.source {
        EditSource::File { path, .. } => {
            ProjectWorkspaceSource::absolute_path(path, project_folder)
        }
        EditSource::Embedded => None,
    };
    let mut references: Vec<ImageReference> = Vec::new();
    for step in &project.steps {
        // `entries` is sorted by key, as the Swift restore order reads the references.
        references.extend(
            step.parameters
                .entries()
                .values()
                .filter_map(|value| match value {
                    ParameterValue::Image(Some(reference)) => Some(reference.clone()),
                    _ => None,
                }),
        );
    }
    SessionRestoreNode {
        title,
        path,
        references,
    }
}

/// The compare group and the blink a window leaves when it closes.
fn leave_comparison(state: &mut State, id: Uuid) {
    state.groups.remove(id);
    state.blink = state.blink.as_ref().and_then(|blink| blink.removing(id));
}

/// The arrangement for the window script: the desktops as `stack-session` serializes them, plus what the script would otherwise have to
/// work out itself: the frame each window is drawn at (`display`: maximized and rolled-up windows), the titles and labels of the
/// desktops and the limits a window obeys.
fn canvas_value(desktops: &CanvasDesktops, canvas: CanvasRect) -> Value {
    let mut value = serde_json::to_value(desktops).unwrap_or(Value::Null);
    if let Some(layouts) = value.get_mut("desktops").and_then(Value::as_array_mut) {
        for (layout, source) in layouts.iter_mut().zip(desktops.desktops()) {
            let Some(windows) = layout.get_mut("windows").and_then(Value::as_array_mut) else {
                continue;
            };
            for (window, source) in windows.iter_mut().zip(source.windows()) {
                let display = CanvasLayout::display_frame(source, canvas);
                window["display"] = serde_json::to_value(display).unwrap_or(Value::Null);
            }
        }
    }
    let count = desktops.desktops().len();
    value["titles"] = json!(
        (0..count)
            .map(|index| desktops.title(index))
            .collect::<Vec<_>>()
    );
    value["labels"] = json!(
        (0..count)
            .map(|index| desktops.label(index))
            .collect::<Vec<_>>()
    );
    value["removalTargets"] = json!(
        (0..count)
            .map(|index| desktops.default_removal_target(index))
            .collect::<Vec<_>>()
    );
    // The width each desktop name gets: all names share one budget (design: 300, at most 180 each).
    value["nameWidth"] = json!(desktops.name_width(300.0, 180.0));
    value["canAdd"] = json!(desktops.can_add());
    value["canRemove"] = json!(desktops.can_remove());
    value["limits"] = json!({
        "titleBarHeight": CanvasLayout::TITLE_BAR_HEIGHT,
        "minimumWidth": CanvasLayout::MINIMUM_WIDTH,
        "minimumHeight": CanvasLayout::MINIMUM_HEIGHT,
    });
    value["surface"] = json!({"width": canvas.width, "height": canvas.height});
    value
}

fn session_error(error: CanvasSessionFileError) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

// MARK: Comparing windows

/// The zoom and visible part windows of a compare group share (the display stretch of `LinkedView` is not shared yet: the app has
/// one automatic stretch per image).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedViewDto {
    #[serde(flatten)]
    pub view: WindowViewDto,
}

impl From<LinkedViewDto> for LinkedView {
    fn from(linked: LinkedViewDto) -> Self {
        LinkedView::new(linked.view.into())
    }
}

impl From<&LinkedView> for LinkedViewDto {
    fn from(linked: &LinkedView) -> Self {
        LinkedViewDto {
            view: linked.view.into(),
        }
    }
}

/// What a window of the window script needs to know of a view somebody else set: the window and the view it takes.
#[derive(Serialize)]
pub struct FollowDto {
    pub id: String,
    #[serde(flatten)]
    pub view: LinkedViewDto,
}

/// A compare group for the window script.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupDto {
    pub windows: Vec<String>,
    pub is_linked: bool,
}

/// The blink: which image of the group shows, how long, and whether it runs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlinkDto {
    pub order: Vec<String>,
    pub current: String,
    pub interval: f64,
    pub is_running: bool,
}

fn blink_dto(blink: &BlinkSequence) -> BlinkDto {
    BlinkDto {
        order: blink.order().iter().map(|id| id_text(*id)).collect(),
        current: id_text(blink.current()),
        interval: blink.interval(),
        is_running: blink.is_running(),
    }
}

fn follows(map: HashMap<Uuid, LinkedView>) -> Vec<FollowDto> {
    let mut list: Vec<FollowDto> = map
        .iter()
        .map(|(id, linked)| FollowDto {
            id: id_text(*id),
            view: LinkedViewDto::from(linked),
        })
        .collect();
    list.sort_by(|a, b| a.id.cmp(&b.id));
    list
}

/// The views the windows show now, by window: what `CompareGroup::set` compares with.
fn current_views(views: &[(String, LinkedViewDto)]) -> HashMap<Uuid, LinkedView> {
    views
        .iter()
        .filter_map(|(id, linked)| Some((parse_id(id).ok()?, LinkedView::from(*linked))))
        .collect()
}

impl Documents {
    /// Makes the given windows (in this order, the first one is the lead) a compare group that starts with the view of the first;
    /// answers what the others take. Fewer than two different windows change nothing.
    pub fn compare_form(
        &self,
        ids: &[String],
        lead: LinkedViewDto,
    ) -> WorkspaceResult<Vec<FollowDto>> {
        let ids = ids
            .iter()
            .map(|id| parse_id(id))
            .collect::<WorkspaceResult<Vec<Uuid>>>()?;
        let mut state = lock(&self.state);
        state.blink = None;
        let lead = LinkedView::from(lead);
        let Some(group) = state.groups.form_with_lead(&ids, &lead) else {
            return Ok(Vec::new());
        };
        let first = group.windows()[0];
        Ok(follows(
            group
                .windows()
                .iter()
                .filter(|id| **id != first)
                .map(|id| (*id, lead.clone()))
                .collect(),
        ))
    }

    /// One window changed its view: what the others of its group take, empty for a window in no group and while unlinked.
    pub fn compare_set(
        &self,
        from: &str,
        view: LinkedViewDto,
        current: &[(String, LinkedViewDto)],
    ) -> WorkspaceResult<Vec<FollowDto>> {
        let from = parse_id(from)?;
        let mut state = lock(&self.state);
        Ok(follows(state.groups.set(
            &LinkedView::from(view),
            from,
            &current_views(current),
        )))
    }

    /// Stops the windows of the group of `id` following each other.
    pub fn compare_unlink(&self, id: &str) -> WorkspaceResult<()> {
        lock(&self.state).groups.unlink(parse_id(id)?);
        Ok(())
    }

    /// Links them again, all taking the view of `id`; answers what the others take.
    pub fn compare_link(
        &self,
        id: &str,
        view: LinkedViewDto,
        current: &[(String, LinkedViewDto)],
    ) -> WorkspaceResult<Vec<FollowDto>> {
        let id = parse_id(id)?;
        let mut state = lock(&self.state);
        Ok(follows(state.groups.link(
            id,
            &LinkedView::from(view),
            &current_views(current),
        )))
    }

    /// A window leaves its group (its image changed, say).
    pub fn compare_leave(&self, id: &str) -> WorkspaceResult<()> {
        let id = parse_id(id)?;
        leave_comparison(&mut lock(&self.state), id);
        Ok(())
    }

    /// The compare groups that exist.
    pub fn compare_groups(&self) -> Vec<GroupDto> {
        lock(&self.state)
            .groups
            .groups()
            .iter()
            .map(|group| GroupDto {
                windows: group.windows().iter().map(|id| id_text(*id)).collect(),
                is_linked: group.is_linked(),
            })
            .collect()
    }

    /// Starts the blink through the group of `id`, beginning with the image of `id`; `None` for a window in no group.
    pub fn blink_start(&self, id: &str, interval: f64) -> WorkspaceResult<Option<BlinkDto>> {
        let id = parse_id(id)?;
        let mut state = lock(&self.state);
        let order = state
            .groups
            .group_containing(id)
            .map(|group| group.windows().to_vec());
        state.blink = order.and_then(|order| BlinkSequence::new(&order, Some(id), interval, true));
        Ok(state.blink.as_ref().map(blink_dto))
    }

    /// A tick of the blink timer: the image that shows now.
    pub fn blink_tick(&self) -> Option<BlinkDto> {
        let mut state = lock(&self.state);
        let blink = state.blink.as_mut()?;
        blink.advance();
        Some(blink_dto(blink))
    }

    /// Space: stops the blink on the image shown, or runs it again.
    pub fn blink_toggle(&self) -> Option<BlinkDto> {
        let mut state = lock(&self.state);
        let blink = state.blink.as_mut()?;
        blink.toggle_running();
        Some(blink_dto(blink))
    }

    pub fn blink_set_interval(&self, seconds: f64) -> Option<BlinkDto> {
        let mut state = lock(&self.state);
        let blink = state.blink.as_mut()?;
        blink.set_interval(seconds);
        Some(blink_dto(blink))
    }

    /// The arrow keys: the previous or the next image of the blink, which stays where it is.
    pub fn blink_step(&self, forward: bool) -> Option<BlinkDto> {
        let mut state = lock(&self.state);
        let blink = state.blink.as_mut()?;
        if forward {
            blink.next();
        } else {
            blink.previous();
        }
        Some(blink_dto(blink))
    }

    pub fn blink_stop(&self) {
        lock(&self.state).blink = None;
    }

    pub fn blink(&self) -> Option<BlinkDto> {
        lock(&self.state).blink.as_ref().map(blink_dto)
    }
}
