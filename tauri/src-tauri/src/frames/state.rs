//! What the Frames step needs of the app, in one place (SIDEREA-257): the open project's store, the answers the window asked for last
//! (the table, the matrix with its changes), the import that reads headers off to the side, the preview and the master lists. No Tauri
//! types: the commands call these functions, the tests call them on temp folders.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use stack_io::ImageFormatRegistry;
use stack_stacking::calibration_matrix::{Action, built_master_slots};
use stack_stacking::time::Zone;
use stack_stacking::{
    FrameAnalysisOutcome, FrameGroup, FrameMetrics, FrameProject, FrameRelink, FrameTableInputs,
    NoBookmarks, ProjectFolder, SessionAction, StackingSession, StackingWarning,
    UnrecognizedFrames,
};

use super::clear::{self, ClearSummaryDto};
use super::masters::{self, LibraryDto, MastersDto, Transfer, ValidityDto};
use super::preview::{LoupeRequest, Picture, Previews};
use super::store::ProjectStore;
use super::table::{RowDto, TableCache, TableDto, TableRequest, scope_of_key};
use super::views::{self, ActionList, MatrixDto, MenuDto, SessionsDto, SidebarDto};
use crate::analyze::RunNotes;
use crate::l10n::{tr, trf};
use crate::workspace::{WorkspaceError, WorkspaceResult};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn urls_of(urls: &[String]) -> BTreeSet<PathBuf> {
    urls.iter().map(PathBuf::from).collect()
}

fn no_project() -> WorkspaceError {
    WorkspaceError(tr("No project is open."))
}

// MARK: Events and answers

/// What the window hears while the state works on its own (the import runs off the window's thread).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FramesEvent {
    /// Frames are being read: how many of how many; `running` false is the end of it.
    Import {
        done: usize,
        total: usize,
        running: bool,
    },
    /// The project changed (an import added frames): the window asks again.
    Changed,
    /// The import has ended; a text lists the files that were not added.
    ImportFinished { message: Option<String> },
}

pub type Sink = Arc<dyn Fn(FramesEvent) + Send + Sync>;

/// What the window shows of the project besides the table: the name and the counts, Undo and Redo, the sidebar.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FramesSnapshot {
    pub open: bool,
    pub name: String,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_name: Option<String>,
    pub redo_name: Option<String>,
    pub undo_names: Vec<String>,
    pub revision: u64,
    pub summary: String,
    pub total: usize,
    pub missing_count: usize,
    pub has_lights: bool,
    pub relink_note: Option<String>,
    pub importing: Option<(usize, usize)>,
    pub sidebar: SidebarDto,
    pub time_zone: String,
    /// The project stacks as a mosaic: the table shows the Tile column and the menu offers the tiles (SIDEREA-259).
    pub mosaic: bool,
}

impl FramesSnapshot {
    fn closed() -> FramesSnapshot {
        FramesSnapshot {
            open: false,
            name: String::new(),
            dirty: false,
            can_undo: false,
            can_redo: false,
            undo_name: None,
            redo_name: None,
            undo_names: Vec::new(),
            revision: 0,
            summary: String::new(),
            total: 0,
            missing_count: 0,
            has_lights: false,
            relink_note: None,
            importing: None,
            sidebar: SidebarDto {
                sessions: Vec::new(),
                groups: Vec::new(),
                total: 0,
            },
            time_zone: "UTC".to_owned(),
            mosaic: false,
        }
    }
}

/// A change of the project the window asks for. Each is the edit of the Swift app's store of the same name.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditAction {
    Move {
        urls: Vec<String>,
        group: String,
    },
    Remove {
        urls: Vec<String>,
    },
    SetExcluded {
        urls: Vec<String>,
        excluded: bool,
    },
    SetKept {
        urls: Vec<String>,
        kept: bool,
    },
    /// Flats, darks and bias into All Sessions (`scope` "all") or a set of sessions; lights into one session.
    AssignSession {
        urls: Vec<String>,
        scope: String,
    },
    ChooseSession {
        urls: Vec<String>,
        session: String,
    },
    UseNightOfCapture {
        urls: Vec<String>,
    },
    /// A session made by hand with these frames in it ("New Session…" of the context menu).
    CreateSession {
        name: String,
        urls: Vec<String>,
    },
    NewSession {
        name: String,
    },
    RenameSession {
        id: String,
        name: String,
    },
    SetSessionNotes {
        id: String,
        text: String,
    },
    SetSessionExcluded {
        id: String,
        excluded: bool,
    },
    MergeSession {
        id: String,
        into: String,
    },
    DeleteSession {
        id: String,
    },
    SetTimeZone {
        identifier: String,
    },
    /// Lights into a mosaic tile (`tile` an id of the project's tiles) or back to automatic (`None`); frames that are no lights are ignored.
    SetTile {
        urls: Vec<String>,
        tile: Option<String>,
    },
    /// A change the matrix offered, by the index of its answer.
    Matrix {
        action: usize,
    },
}

/// What a change answers: the project as the window shows it now, and the id of a session that was made.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Edited {
    pub snapshot: FramesSnapshot,
    pub created: Option<String>,
}

// MARK: The state

#[derive(Default)]
struct Inner {
    store: Option<ProjectStore>,
    table: Option<TableCache>,
    matrix_actions: ActionList,
    session_actions: ActionList,
    outcomes: Option<Outcomes>,
    /// What the last stack run left in the table's columns (`set_run_notes`); forgotten with the project.
    run_notes: RunNotes,
    run_notes_revision: u64,
}

/// The measurements the Analyze step stored for the lights, read once for as long as the lights stay the same.
struct Outcomes {
    lights: Vec<PathBuf>,
    metrics: BTreeMap<PathBuf, FrameMetrics>,
    failures: BTreeMap<PathBuf, String>,
}

pub struct FramesState {
    inner: Mutex<Inner>,
    previews: Previews,
    pending: Mutex<VecDeque<Vec<PathBuf>>>,
    running: AtomicBool,
    cancelled: AtomicBool,
    progress: Mutex<Option<(usize, usize)>>,
    /// Counts the projects the state has held, so an import that outlives its project drops its result.
    generation: AtomicU64,
    default_library: PathBuf,
    /// The zone of a project whose manifest names none (the system's in the app).
    default_zone: Zone,
}

impl FramesState {
    /// `default_library` is where the master library lives while the settings name no folder; `default_zone` is the zone a project
    /// is read in when its manifest names none.
    pub fn new(default_library: PathBuf, default_zone: Zone) -> FramesState {
        FramesState {
            inner: Mutex::new(Inner::default()),
            previews: Previews::default(),
            pending: Mutex::new(VecDeque::new()),
            running: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            progress: Mutex::new(None),
            generation: AtomicU64::new(0),
            default_library,
            default_zone,
        }
    }

    pub fn default_library(&self) -> &Path {
        &self.default_library
    }

    pub fn previews(&self) -> &Previews {
        &self.previews
    }

    /// Makes an opened or created project the one of the Frames step: what the old one had is gone.
    pub fn attach(&self, folder: ProjectFolder, project: FrameProject) {
        self.reset_work();
        *lock(&self.inner) = Inner {
            store: Some(ProjectStore::new(folder, project)),
            ..Inner::default()
        };
    }

    pub fn close(&self) {
        self.reset_work();
        *lock(&self.inner) = Inner::default();
    }

    /// Makes the state follow the app's open project: another folder is opened from its manifest (what was open before is gone, the window
    /// saved it first), none closes the state. The same folder keeps what is open.
    pub fn follow(&self, folder: Option<&Path>) -> WorkspaceResult<()> {
        let attached = lock(&self.inner)
            .store
            .as_ref()
            .map(|store| store.folder().url.clone());
        match (folder, attached) {
            (None, None) => Ok(()),
            (None, Some(_)) => {
                self.close();
                Ok(())
            }
            (Some(folder), Some(attached)) if attached == folder => Ok(()),
            (Some(folder), _) => {
                let project_folder = ProjectFolder::new(folder);
                let project = FrameProject::open(&project_folder, &NoBookmarks, &self.default_zone)
                    .map_err(|error| WorkspaceError(error.to_string()))?;
                self.attach(project_folder, project);
                Ok(())
            }
        }
    }

    fn reset_work(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        lock(&self.pending).clear();
        self.cancelled.store(true, Ordering::SeqCst);
        self.previews.clear();
    }

    pub fn is_open(&self) -> bool {
        lock(&self.inner).store.is_some()
    }

    /// Runs `work` on the open project's store and tells whether a project was open (`work` did not run otherwise). The Analyze, Export and
    /// Stack steps read and edit the project through it. `work` runs under the lock of the Frames step: copy data out or apply a finished
    /// edit, never analyse, solve, read files or emit events in it. An edit goes through `ProjectStore::update` or `update_without_undo`, so
    /// Undo, the revision and the unsaved state stay right.
    pub fn with_project_store(&self, work: &mut dyn FnMut(&mut ProjectStore)) -> bool {
        match lock(&self.inner).store.as_mut() {
            Some(store) => {
                work(store);
                true
            }
            None => false,
        }
    }

    /// What the last stack run left in the table: the frames it skipped and the stars its alignment counted. The table is made again.
    pub fn set_run_notes(&self, notes: RunNotes) {
        let mut inner = lock(&self.inner);
        inner.run_notes = notes;
        inner.run_notes_revision += 1;
    }

    /// Whether the open project has changes that no save wrote: what the questions before leaving and quitting ask.
    pub fn is_dirty(&self) -> bool {
        lock(&self.inner)
            .store
            .as_ref()
            .is_some_and(ProjectStore::is_dirty)
    }

    pub fn project_name(&self) -> Option<String> {
        lock(&self.inner)
            .store
            .as_ref()
            .map(|store| store.project().name.clone())
    }

    /// Frames are being added right now.
    pub fn is_importing(&self) -> bool {
        lock(&self.progress).is_some()
    }

    fn with_store<T>(
        &self,
        work: impl FnOnce(&mut Inner) -> WorkspaceResult<T>,
    ) -> WorkspaceResult<T> {
        let mut inner = lock(&self.inner);
        if inner.store.is_none() {
            return Err(no_project());
        }
        work(&mut inner)
    }

    // MARK: Snapshot

    pub fn snapshot(&self) -> FramesSnapshot {
        let inner = lock(&self.inner);
        self.snapshot_of(&inner)
    }

    fn snapshot_of(&self, inner: &Inner) -> FramesSnapshot {
        let Some(store) = inner.store.as_ref() else {
            return FramesSnapshot::closed();
        };
        let project = store.project();
        let sidebar = views::sidebar_of(project);
        FramesSnapshot {
            open: true,
            name: project.name.clone(),
            dirty: store.is_dirty(),
            can_undo: store.can_undo(),
            can_redo: store.can_redo(),
            undo_name: store.undo_name().map(str::to_string),
            redo_name: store.redo_name().map(str::to_string),
            undo_names: store.undo_names().into_iter().map(str::to_string).collect(),
            revision: store.revision(),
            summary: views::summary_of(project),
            total: sidebar.total,
            missing_count: project.missing.len(),
            has_lights: project.has_calibration_matrix(),
            relink_note: store.relink_note().map(str::to_string),
            importing: *lock(&self.progress),
            sidebar,
            time_zone: project.time_zone.identifier().to_string(),
            mosaic: project.stack_settings.mosaic,
        }
    }

    // MARK: Table

    /// What the table knows besides the project: the stored measurements of the lights and the checks' messages by frame. Reading the
    /// measurements is as cheap as the lights are many, so they are read once for as long as the lights stay the same.
    fn table_inputs(inner: &mut Inner) -> FrameTableInputs {
        let Some(store) = inner.store.as_ref() else {
            return FrameTableInputs::default();
        };
        let project = store.project();
        // The folder is a project's, so the run keeps what it builds (`keeps_built_masters`).
        let warnings = project.warnings_with(project.stack_settings.bayer_override, true);
        let lights: Vec<PathBuf> = project.session[FrameGroup::Lights]
            .iter()
            .map(|frame| frame.url.clone())
            .collect();
        let current = inner
            .outcomes
            .as_ref()
            .is_some_and(|outcomes| outcomes.lights == lights);
        if !current {
            let mut metrics = BTreeMap::new();
            let mut failures = BTreeMap::new();
            let analysis = store.folder().analysis();
            for (url, outcome) in analysis.outcomes(&lights, project.stack_settings.bayer_override)
            {
                match outcome {
                    FrameAnalysisOutcome::Measured(measurement) => {
                        metrics.insert(url, measurement.metrics);
                    }
                    FrameAnalysisOutcome::Failed(reason) => {
                        failures.insert(url, reason);
                    }
                }
            }
            inner.outcomes = Some(Outcomes {
                lights,
                metrics,
                failures,
            });
        }
        let outcomes = inner
            .outcomes
            .as_ref()
            .expect("the outcomes were just read");
        let mut inputs = FrameTableInputs::with_warnings(&warnings);
        inputs.failures = outcomes.failures.clone();
        let mut inputs = inputs.with_analysis(project, &outcomes.metrics);
        inputs.skipped = inner.run_notes.skipped.clone();
        inputs.aligned_stars = inner.run_notes.aligned_stars.clone();
        if project.stack_settings.mosaic {
            inputs.tiles = crate::stack::mosaic::frame_tiles(
                project,
                store.folder(),
                stack_stacking::mosaic::settings::MosaicLimits::default(),
            );
        }
        inputs
    }

    fn ensure_table<'a>(inner: &'a mut Inner, request: &TableRequest) -> &'a TableCache {
        let revision = inner.store.as_ref().map_or(0, ProjectStore::revision);
        let notes = inner.run_notes_revision;
        if !inner
            .table
            .as_ref()
            .is_some_and(|table| table.is_for(revision, notes, request))
        {
            let inputs = Self::table_inputs(inner);
            let store = inner.store.as_ref().expect("a project is open");
            inner.table = Some(TableCache::build(
                store.project(),
                &inputs,
                revision,
                notes,
                request,
            ));
        }
        inner.table.as_ref().expect("the table was just built")
    }

    /// How many rows the table has for this filter and sort, and the counts above it.
    pub fn table(&self, request: &TableRequest) -> WorkspaceResult<TableDto> {
        self.with_store(|inner| Ok(Self::ensure_table(inner, request).dto()))
    }

    /// The rows `start..end` of the table.
    pub fn rows(
        &self,
        request: &TableRequest,
        start: usize,
        end: usize,
    ) -> WorkspaceResult<Vec<RowDto>> {
        self.with_store(|inner| Ok(Self::ensure_table(inner, request).slice(start, end)))
    }

    /// Every url of the table in its order, for select all and for stepping through the frames.
    pub fn urls(&self, request: &TableRequest) -> WorkspaceResult<Vec<String>> {
        self.with_store(|inner| Ok(Self::ensure_table(inner, request).urls()))
    }

    /// The menu of the selected frames.
    pub fn menu(&self, urls: &[String], request: &TableRequest) -> WorkspaceResult<MenuDto> {
        self.with_store(|inner| {
            let (marked, kept) = {
                let table = Self::ensure_table(inner, request);
                let mut marked = BTreeSet::new();
                let mut kept = BTreeSet::new();
                for row in table
                    .rows()
                    .iter()
                    .filter(|row| row.group == FrameGroup::Lights)
                {
                    if row.is_marked() {
                        marked.insert(row.url.clone());
                    }
                    if row.is_kept {
                        kept.insert(row.url.clone());
                    }
                }
                (marked, kept)
            };
            let store = inner.store.as_ref().expect("a project is open");
            // A mosaic offers the tiles the overview proposes, as the Stack step's section adopts them.
            let mut project = store.project().clone();
            if project.stack_settings.mosaic {
                let _ = crate::stack::mosaic::load_adopting(
                    &mut project,
                    store.folder(),
                    stack_stacking::mosaic::settings::MosaicLimits::default(),
                );
            }
            Ok(views::menu_of(&project, &urls_of(urls), &marked, &kept))
        })
    }

    /// The context menu of a session of the sidebar; `None` for All Sessions or a session that is gone.
    pub fn session_menu(&self, key: &str) -> WorkspaceResult<Option<views::SessionNodeMenuDto>> {
        self.with_store(|inner| {
            let store = inner.store.as_ref().expect("a project is open");
            Ok(views::session_node_menu_of(
                store.project(),
                &scope_of_key(key),
            ))
        })
    }

    // MARK: Edits

    pub fn edit(&self, action: &EditAction) -> WorkspaceResult<Edited> {
        let mut inner = lock(&self.inner);
        let created = Self::apply(&mut inner, action)?;
        Ok(Edited {
            snapshot: self.snapshot_of(&inner),
            created,
        })
    }

    fn apply(inner: &mut Inner, action: &EditAction) -> WorkspaceResult<Option<String>> {
        let matrix_action = match action {
            EditAction::Matrix { action } => {
                Some(inner.matrix_actions.get(*action).cloned().ok_or_else(|| {
                    WorkspaceError(tr("The calibration changed meanwhile. Look at it again."))
                })?)
            }
            _ => None,
        };
        let store = inner.store.as_mut().ok_or_else(no_project)?;
        let mut created = None;
        match action {
            EditAction::Move { urls, group } => {
                let group = FrameGroup::from_raw_value(group)
                    .ok_or_else(|| WorkspaceError(format!("“{group}” is no group of frames.")))?;
                store.move_frames(&urls_of(urls), group);
            }
            EditAction::Remove { urls } => store.remove(&urls_of(urls)),
            EditAction::SetExcluded { urls, excluded } => {
                store.set_excluded(&urls_of(urls), *excluded)
            }
            EditAction::SetKept { urls, kept } => {
                let urls = urls_of(urls);
                let changes = if *kept {
                    !store.project().kept.is_superset(&urls)
                } else {
                    !store.project().kept.is_disjoint(&urls)
                };
                if !urls.is_empty() && changes {
                    store.set_kept(&urls, *kept);
                }
            }
            EditAction::SetTile { urls, tile } => {
                let urls = urls_of(urls);
                if !urls.is_empty() {
                    // The tiles the menu offered are stored first, so the id is one the project has.
                    let mut adopted = store.project().clone();
                    crate::stack::mosaic::load_adopting(
                        &mut adopted,
                        store.folder(),
                        stack_stacking::mosaic::settings::MosaicLimits::default(),
                    );
                    store.update(&tr("Set Tile"), |project| {
                        project.tiles = adopted.tiles.clone();
                        project.set_tile(tile.as_deref(), &urls)
                    });
                }
            }
            EditAction::AssignSession { urls, scope } => {
                let urls = urls_of(urls);
                if !urls.is_empty() {
                    let scope = scope_of_key(scope);
                    store.update(&tr("Assign to Session"), |project| {
                        project.assign(&urls, &scope)
                    });
                }
            }
            EditAction::ChooseSession { urls, session } => {
                let urls = urls_of(urls);
                if !urls.is_empty() {
                    store.update(&tr("Assign to Session"), |project| {
                        project.choose(session, &urls)
                    });
                }
            }
            EditAction::UseNightOfCapture { urls } => {
                let urls = urls_of(urls);
                if urls
                    .iter()
                    .any(|url| store.project().capture_scopes.contains_key(url))
                {
                    store.update(&tr("Back to Automatic Session"), |project| {
                        project.use_night_of_capture(&urls)
                    });
                }
            }
            EditAction::CreateSession { name, urls } => {
                if !name.trim().is_empty() {
                    let urls = urls_of(urls);
                    store.update(&tr("New Session"), |project| {
                        let session = project.add_session(name, None);
                        project.assign(&urls, &stack_stacking::CaptureScope::session(session.id));
                    });
                }
            }
            EditAction::NewSession { name } => {
                store.update(&tr("New Session"), |project| {
                    created = project.new_session(name)
                });
            }
            EditAction::RenameSession { id, name } => {
                store.update(&tr("Rename Session"), |project| {
                    project.apply_session_action(&SessionAction::Rename {
                        id: id.clone(),
                        to: name.clone(),
                    })
                });
            }
            EditAction::SetSessionNotes { id, text } => {
                store.update(&tr("Change Session Notes"), |project| {
                    project.apply_session_action(&SessionAction::SetNotes {
                        id: id.clone(),
                        text: text.clone(),
                    });
                });
            }
            EditAction::SetSessionExcluded { id, excluded } => {
                if store.project().is_session_excluded(id) != *excluded {
                    let name = if *excluded {
                        tr("Exclude Session")
                    } else {
                        tr("Include Session")
                    };
                    store.update(&name, |project| project.set_session_excluded(id, *excluded));
                }
            }
            EditAction::MergeSession { id, into } => {
                store.update(&tr("Merge Sessions"), |project| {
                    project.merge_session(id, into)
                });
            }
            EditAction::DeleteSession { id } => {
                if store.project().can_delete_session(id) {
                    store.update(&tr("Delete Session"), |project| project.delete_session(id));
                }
            }
            EditAction::SetTimeZone { identifier } => {
                if let Some(zone) = Zone::stored(identifier) {
                    store.update(&tr("Change Time Zone"), |project| project.time_zone = zone);
                }
            }
            EditAction::Matrix { .. } => {
                let action = matrix_action.expect("read above");
                let name = match &action {
                    Action::ChooseSession { .. } => tr("Assign to Session"),
                    Action::RunWithoutFlat { on: true, .. } => tr("Run Without Flat"),
                    Action::RunWithoutFlat { on: false, .. } => tr("Use Automatic Flat"),
                    Action::AcceptMaster { .. } => tr("Use Master"),
                    Action::DeclineMaster(_) => tr("Decline Master"),
                    Action::ResetMaster(_) => tr("Reset Master Choice"),
                };
                store.update(&name, |project| project.apply(&action));
            }
        }
        Ok(created)
    }

    pub fn undo(&self) -> FramesSnapshot {
        let mut inner = lock(&self.inner);
        if let Some(store) = inner.store.as_mut() {
            store.undo();
        }
        self.snapshot_of(&inner)
    }

    pub fn redo(&self) -> FramesSnapshot {
        let mut inner = lock(&self.inner);
        if let Some(store) = inner.store.as_mut() {
            store.redo();
        }
        self.snapshot_of(&inner)
    }

    /// Writes the manifest; a project that did not change is left as it is.
    pub fn save(&self) -> WorkspaceResult<FramesSnapshot> {
        let mut inner = lock(&self.inner);
        let store = inner.store.as_mut().ok_or_else(no_project)?;
        if store.is_dirty() {
            store.save()?;
        }
        Ok(self.snapshot_of(&inner))
    }

    // MARK: Clear Project

    /// What Clear Project will take out, for the question before it.
    pub fn clear_summary(&self) -> WorkspaceResult<ClearSummaryDto> {
        self.with_store(|inner| {
            let store = inner.store.as_ref().expect("a project is open");
            Ok(clear::summary_of(store))
        })
    }

    /// Clear Project: empties the open project for a fresh start (see `clear`). An import that still runs is dropped first. The project
    /// is cleared and saved even when a file could not be deleted; that is the error then.
    pub fn clear_project(&self) -> WorkspaceResult<FramesSnapshot> {
        self.reset_work();
        let mut inner = lock(&self.inner);
        let store = inner.store.as_mut().ok_or_else(no_project)?;
        let outcome = clear::clear(store);
        inner.table = None;
        inner.outcomes = None;
        inner.matrix_actions = ActionList::default();
        inner.session_actions = ActionList::default();
        inner.run_notes = RunNotes::default();
        inner.run_notes_revision += 1;
        outcome?;
        Ok(self.snapshot_of(&inner))
    }

    // MARK: Adding frames

    /// Adds files and folders: folders are searched recursively and every frame goes to the group its `IMAGETYP` or folder name says;
    /// frames that say nothing land in Unsorted. The headers are read off to the side with `Import` events counting along; calls made
    /// while an import runs queue up behind it.
    pub fn add_frames(self: &Arc<Self>, urls: Vec<PathBuf>, sink: Sink) -> WorkspaceResult<()> {
        if urls.is_empty() {
            return Ok(());
        }
        if !self.is_open() {
            return Err(no_project());
        }
        lock(&self.pending).push_back(urls);
        self.spawn_worker(sink);
        Ok(())
    }

    fn spawn_worker(self: &Arc<Self>, sink: Sink) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        self.cancelled.store(false, Ordering::SeqCst);
        let state = Arc::clone(self);
        std::thread::spawn(move || state.run_imports(&sink));
    }

    /// Stops the running import and drops the ones waiting; the frames read so far are kept.
    pub fn cancel_import(&self) {
        lock(&self.pending).clear();
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Waits until no import runs (for the tests).
    pub fn wait_for_import(&self) {
        while self.running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn run_imports(self: &Arc<Self>, sink: &Sink) {
        let generation = self.generation.load(Ordering::SeqCst);
        let mut rejected: Vec<(PathBuf, String)> = Vec::new();
        *lock(&self.progress) = Some((0, 0));
        loop {
            let batch = lock(&self.pending).pop_front();
            let Some(urls) = batch else { break };
            if generation != self.generation.load(Ordering::SeqCst) {
                break;
            }
            let known = {
                let inner = lock(&self.inner);
                match inner.store.as_ref() {
                    Some(store) => store.known_urls(),
                    None => break,
                }
            };
            let mut last_sent: Option<std::time::Instant> = None;
            let result = StackingSession::scan_with(
                &urls,
                &known,
                UnrecognizedFrames::Unsorted,
                &ImageFormatRegistry::raw_sensor(),
                &|| {
                    self.cancelled.load(Ordering::SeqCst)
                        || generation != self.generation.load(Ordering::SeqCst)
                },
                &mut |done, total| {
                    *lock(&self.progress) = Some((done, total));
                    // A progress event for every file of a big folder would drown the window.
                    if done == total
                        || last_sent.is_none_or(|sent| sent.elapsed() >= Duration::from_millis(80))
                    {
                        last_sent = Some(std::time::Instant::now());
                        sink(FramesEvent::Import {
                            done,
                            total,
                            running: true,
                        });
                    }
                },
            );
            // The project was replaced while the files were read: the frames belong to the old one.
            if generation != self.generation.load(Ordering::SeqCst) {
                break;
            }
            {
                let mut inner = lock(&self.inner);
                if let Some(store) = inner.store.as_mut() {
                    store.merge(&result);
                }
            }
            sink(FramesEvent::Changed);
            rejected.extend(result.rejected.iter().cloned());
            if result.was_cancelled {
                break;
            }
        }
        let current = generation == self.generation.load(Ordering::SeqCst);
        *lock(&self.progress) = None;
        // Files added right after a cancel wait for a worker: hand over under the queue's lock, so none is forgotten.
        let more = {
            let pending = lock(&self.pending);
            self.running.store(false, Ordering::SeqCst);
            current && !pending.is_empty()
        };
        if current {
            sink(FramesEvent::Import {
                done: 0,
                total: 0,
                running: false,
            });
            sink(FramesEvent::ImportFinished {
                message: rejected_message(&rejected),
            });
        }
        if more {
            self.spawn_worker(Arc::clone(sink));
        }
    }

    // MARK: Locate

    /// Looks for the missing frames below `folder` and links the ones it finds again.
    pub fn locate(&self, folder: &Path) -> WorkspaceResult<FramesSnapshot> {
        let missing = self
            .with_store(|inner| Ok(inner.store.as_ref().expect("a project is open").missing()))?;
        if missing.is_empty() {
            return Ok(self.snapshot());
        }
        let generation = self.generation.load(Ordering::SeqCst);
        let found = FrameRelink::find(
            &missing,
            folder,
            &ImageFormatRegistry::raw_sensor(),
            &|| false,
        );
        let mut inner = lock(&self.inner);
        // The project was replaced while the folder was searched.
        if generation != self.generation.load(Ordering::SeqCst) {
            return Ok(self.snapshot_of(&inner));
        }
        let store = inner.store.as_mut().ok_or_else(no_project)?;
        store.link_found(&found, folder, missing.len())?;
        Ok(self.snapshot_of(&inner))
    }

    // MARK: Sessions and Calibration

    /// The window "Sessions and Calibration" and the changes its cells offer. `library` is the master library's folder.
    pub fn matrix(&self, library: &Path) -> WorkspaceResult<MatrixDto> {
        self.with_store(|inner| {
            let store = inner.store.as_ref().expect("a project is open");
            let project = store.project();
            let masters = masters::candidates(Some(store.folder()), library);
            let warnings: Vec<StackingWarning> =
                project.warnings_with(project.stack_settings.bayer_override, true);
            let matrix = project.calibration_matrix(&masters, &warnings, &built_master_slots);
            let (dto, actions) = views::matrix_of(&matrix);
            inner.matrix_actions = actions;
            Ok(dto)
        })
    }

    /// The window "Manage Sessions"; `wanted` is the session it shows (the first one when it is not in the list).
    pub fn sessions(&self, library: &Path, wanted: Option<&str>) -> WorkspaceResult<SessionsDto> {
        self.with_store(|inner| {
            let inputs = Self::table_inputs(inner);
            let store = inner.store.as_ref().expect("a project is open");
            let project = store.project();
            let masters = masters::candidates(Some(store.folder()), library);
            let warnings: Vec<StackingWarning> =
                project.warnings_with(project.stack_settings.bayer_override, true);
            let matrix = project.calibration_matrix(&masters, &warnings, &built_master_slots);
            let manager = project.session_manager(&matrix, &inputs);
            let mut actions = ActionList::default();
            let dto = views::sessions_of(
                &manager,
                wanted,
                project.time_zone.identifier(),
                &mut actions,
            );
            inner.session_actions = actions;
            Ok(dto)
        })
    }

    /// A change of the "Manage Sessions" window that is a matrix change (the flat of a filter).
    pub fn edit_session_action(&self, index: usize) -> WorkspaceResult<Edited> {
        let mut inner = lock(&self.inner);
        let action = inner.session_actions.get(index).cloned().ok_or_else(|| {
            WorkspaceError(tr("The sessions changed meanwhile. Look at them again."))
        })?;
        inner.matrix_actions = {
            let mut list = ActionList::default();
            list.add(&action);
            list
        };
        let created = Self::apply(&mut inner, &EditAction::Matrix { action: 0 })?;
        Ok(Edited {
            snapshot: self.snapshot_of(&inner),
            created,
        })
    }

    /// The session a cell of the matrix belongs to is the one "Manage Sessions" opens on.
    pub fn first_session_of_cells(&self, cells: &[(String, String)]) -> Option<String> {
        cells.first().map(|(session, _)| session.clone())
    }

    // MARK: Masters

    pub fn library_folder(&self, chosen: Option<&str>) -> PathBuf {
        masters::library_folder(chosen, &self.default_library)
    }

    /// The master library as its page shows it.
    pub fn library(&self, chosen: Option<&str>) -> WorkspaceResult<LibraryDto> {
        let folder = self.library_folder(chosen);
        let inner = lock(&self.inner);
        masters::library_view(
            &folder,
            &self.default_library,
            inner.store.as_ref().map(ProjectStore::project),
            &self.default_zone,
        )
    }

    /// The project's own masters, with the ones the library holds a copy of tagged.
    pub fn project_masters(&self, chosen: Option<&str>) -> WorkspaceResult<MastersDto> {
        let library = masters::library_masters(&self.library_folder(chosen));
        self.with_store(|inner| {
            let store = inner.store.as_ref().expect("a project is open");
            Ok(masters::project_masters_view(
                store.folder(),
                store.project(),
                &library,
            ))
        })
    }

    pub fn rename_library_master(
        &self,
        chosen: Option<&str>,
        id: &str,
        name: &str,
    ) -> WorkspaceResult<()> {
        masters::rename(&self.library_folder(chosen), id, name)
    }

    pub fn set_library_validity(
        &self,
        chosen: Option<&str>,
        id: &str,
        validity: Option<&ValidityDto>,
    ) -> WorkspaceResult<()> {
        masters::set_library_validity(&self.library_folder(chosen), id, validity)
    }

    pub fn set_project_validity(
        &self,
        id: &str,
        validity: Option<&ValidityDto>,
    ) -> WorkspaceResult<()> {
        self.with_store(|inner| {
            let store = inner.store.as_ref().expect("a project is open");
            masters::set_project_validity(store.folder(), id, validity)
        })
    }

    pub fn import_masters(&self, chosen: Option<&str>, files: &[PathBuf]) -> Vec<String> {
        masters::import(&self.library_folder(chosen), files)
    }

    pub fn remove_library_master(
        &self,
        chosen: Option<&str>,
        id: &str,
    ) -> WorkspaceResult<FramesSnapshot> {
        let mut inner = lock(&self.inner);
        masters::remove_library_master(&self.library_folder(chosen), id, inner.store.as_mut())?;
        Ok(self.snapshot_of(&inner))
    }

    /// Deletes every master of the library; the window asks first.
    pub fn remove_library(&self, chosen: Option<&str>) -> WorkspaceResult<(usize, FramesSnapshot)> {
        let mut inner = lock(&self.inner);
        let removed = masters::remove_library(&self.library_folder(chosen), inner.store.as_mut())?;
        Ok((removed, self.snapshot_of(&inner)))
    }

    pub fn remove_project_master(&self, id: &str) -> WorkspaceResult<FramesSnapshot> {
        let mut inner = lock(&self.inner);
        let store = inner.store.as_mut().ok_or_else(no_project)?;
        masters::remove_project_master(store, id)?;
        Ok(self.snapshot_of(&inner))
    }

    pub fn copy_master_to_library(&self, chosen: Option<&str>, id: &str) -> WorkspaceResult<()> {
        let library = self.library_folder(chosen);
        self.with_store(|inner| {
            let store = inner.store.as_ref().expect("a project is open");
            masters::copy_to_library(&library, store.folder(), id).map(|_| ())
        })
    }

    pub fn move_master_to_library(
        &self,
        chosen: Option<&str>,
        id: &str,
    ) -> WorkspaceResult<FramesSnapshot> {
        let library = self.library_folder(chosen);
        let mut inner = lock(&self.inner);
        let store = inner.store.as_mut().ok_or_else(no_project)?;
        masters::move_to_library(&library, store, id)?;
        Ok(self.snapshot_of(&inner))
    }

    /// Moves the masters of the library to another folder, or copies them, before the settings point at it.
    pub fn change_library_folder(
        &self,
        chosen: Option<&str>,
        new: Option<&str>,
        transfer: Transfer,
    ) -> WorkspaceResult<()> {
        let old = self.library_folder(chosen);
        let new = self.library_folder(new);
        masters::change_folder(&old, &new, transfer)
    }
}

/// One line per file ("Not added: name. Reason"), the first few only.
pub fn rejected_message(rejected: &[(PathBuf, String)]) -> Option<String> {
    if rejected.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = rejected
        .iter()
        .take(8)
        .map(|(path, reason)| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            trf("Not added: %@. %@", &[&name, reason])
        })
        .collect();
    if rejected.len() > 8 {
        lines.push(trf("…and %lld more", &[&(rejected.len() - 8)]));
    }
    Some(lines.join("\n"))
}

/// A picture of a frame or its loupe, as the commands send it.
pub fn picture_bytes(picture: Picture) -> Vec<u8> {
    picture.into_bytes()
}

/// Reads a loupe request: kept here so the commands hold no logic.
pub fn loupe(state: &FramesState, request: &LoupeRequest) -> WorkspaceResult<Picture> {
    state.previews().loupe(request)
}
