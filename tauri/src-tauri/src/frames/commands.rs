//! The commands of the Frames step (SIDEREA-257). Thin on purpose: each follows the app's open project into `FramesState`, calls it and
//! returns what the window draws. Work that reads files runs off the window's thread (`blocking`).

use std::path::PathBuf;
use std::sync::Arc;

use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State};

use super::clear::ClearSummaryDto;
use super::masters::{LibraryDto, MastersDto, Transfer, ValidityDto};
use super::preview::LoupeRequest;
use super::state::{EditAction, Edited, FramesEvent, FramesSnapshot, FramesState};
use super::table::{RowDto, TableDto, TableRequest};
use super::views::{MatrixDto, MenuDto, SessionNodeMenuDto, SessionsDto};
use crate::app_state::AppState;
use crate::workspace::{HeaderDto, WorkspaceResult};
use crate::{CommandResult, blocking};

type App<'a> = State<'a, Arc<AppState>>;
type Frames<'a> = State<'a, Arc<FramesState>>;

/// The name of the event the import and the project's changes tell the window with.
pub const EVENT: &str = "frames-event";

/// The state with the Frames step: the master library lives in the app's data folder until the settings name another.
pub fn make_state(app: &AppHandle) -> WorkspaceResult<FramesState> {
    let data = app
        .path()
        .app_data_dir()
        .map_err(|error| crate::workspace::WorkspaceError(error.to_string()))?;
    Ok(FramesState::new(
        data.join("Masters"),
        super::zone::system_zone(),
    ))
}

/// What the settings say about the library's folder.
fn chosen(app: &App<'_>) -> Option<String> {
    app.settings().master_library_folder
}

/// Makes the state follow the app's project, then runs `work` with them.
fn followed(app: &AppState, frames: &FramesState) -> WorkspaceResult<()> {
    frames.follow(app.project_folder().as_deref())
}

macro_rules! with_state {
    ($app:ident, $frames:ident, |$state:ident, $chosen:ident| $body:expr) => {{
        let $state = Arc::clone($frames.inner());
        let app_state = Arc::clone($app.inner());
        let $chosen = chosen(&$app);
        blocking(move || {
            followed(&app_state, &$state)?;
            $body
        })
        .await
    }};
}

#[tauri::command]
pub(crate) async fn frames_snapshot(
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, _chosen| Ok(state.snapshot()))
}

#[tauri::command]
pub(crate) async fn frames_table(
    request: TableRequest,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<TableDto> {
    with_state!(app, frames, |state, _chosen| state.table(&request))
}

#[tauri::command]
pub(crate) async fn frames_rows(
    request: TableRequest,
    start: usize,
    end: usize,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<Vec<RowDto>> {
    with_state!(app, frames, |state, _chosen| state
        .rows(&request, start, end))
}

#[tauri::command]
pub(crate) async fn frames_urls(
    request: TableRequest,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<Vec<String>> {
    with_state!(app, frames, |state, _chosen| state.urls(&request))
}

#[tauri::command]
pub(crate) async fn frames_menu(
    urls: Vec<String>,
    request: TableRequest,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<MenuDto> {
    with_state!(app, frames, |state, _chosen| state.menu(&urls, &request))
}

#[tauri::command]
pub(crate) async fn frames_session_menu(
    key: String,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<Option<SessionNodeMenuDto>> {
    with_state!(app, frames, |state, _chosen| state.session_menu(&key))
}

#[tauri::command]
pub(crate) async fn frames_edit(
    action: EditAction,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<Edited> {
    with_state!(app, frames, |state, _chosen| state.edit(&action))
}

#[tauri::command]
pub(crate) async fn frames_undo(app: App<'_>, frames: Frames<'_>) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, _chosen| Ok(state.undo()))
}

#[tauri::command]
pub(crate) async fn frames_redo(app: App<'_>, frames: Frames<'_>) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, _chosen| Ok(state.redo()))
}

#[tauri::command]
pub(crate) async fn frames_save(app: App<'_>, frames: Frames<'_>) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, _chosen| state.save())
}

// MARK: Adding frames

/// Adds files and folders; the answer comes through `frames-event` as the import goes on.
#[tauri::command]
pub(crate) async fn frames_add(
    paths: Vec<String>,
    handle: AppHandle,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<()> {
    let urls: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    let sink: super::state::Sink = Arc::new(move |event: FramesEvent| {
        let _ = handle.emit(EVENT, event);
    });
    with_state!(app, frames, |state, _chosen| state.add_frames(urls, sink))
}

#[tauri::command]
pub(crate) fn frames_cancel_import(frames: Frames<'_>) {
    frames.cancel_import();
}

#[tauri::command]
pub(crate) async fn frames_locate(
    folder: String,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, _chosen| state
        .locate(&PathBuf::from(folder)))
}

// MARK: Sessions and Calibration

#[tauri::command]
pub(crate) async fn frames_matrix(app: App<'_>, frames: Frames<'_>) -> CommandResult<MatrixDto> {
    with_state!(app, frames, |state, chosen| state
        .matrix(&state.library_folder(chosen.as_deref())))
}

#[tauri::command]
pub(crate) async fn frames_sessions(
    wanted: Option<String>,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<SessionsDto> {
    with_state!(app, frames, |state, chosen| state.sessions(
        &state.library_folder(chosen.as_deref()),
        wanted.as_deref()
    ))
}

/// A change the "Manage Sessions" window got from the session's calibration lines.
#[tauri::command]
pub(crate) async fn frames_session_action(
    index: usize,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<Edited> {
    with_state!(app, frames, |state, _chosen| state
        .edit_session_action(index))
}

// MARK: Masters

#[tauri::command]
pub(crate) async fn frames_library(app: App<'_>, frames: Frames<'_>) -> CommandResult<LibraryDto> {
    with_state!(app, frames, |state, chosen| state
        .library(chosen.as_deref()))
}

#[tauri::command]
pub(crate) async fn frames_project_masters(
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<MastersDto> {
    with_state!(app, frames, |state, chosen| state
        .project_masters(chosen.as_deref()))
}

#[tauri::command]
pub(crate) async fn frames_rename_master(
    id: String,
    name: String,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<()> {
    with_state!(app, frames, |state, chosen| state.rename_library_master(
        chosen.as_deref(),
        &id,
        &name
    ))
}

/// `project` says which list the master is in: the project's or the library's.
#[tauri::command]
pub(crate) async fn frames_master_validity(
    id: String,
    project: bool,
    validity: Option<ValidityDto>,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<()> {
    with_state!(app, frames, |state, chosen| if project {
        state.set_project_validity(&id, validity.as_ref())
    } else {
        state.set_library_validity(chosen.as_deref(), &id, validity.as_ref())
    })
}

/// Copies finished masters into the library; the answer names the files that were no masters.
#[tauri::command]
pub(crate) async fn frames_import_masters(
    paths: Vec<String>,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<Vec<String>> {
    let files: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    with_state!(app, frames, |state, chosen| Ok(
        state.import_masters(chosen.as_deref(), &files)
    ))
}

/// Deletes one master; the window asked first and named it.
#[tauri::command]
pub(crate) async fn frames_remove_master(
    id: String,
    project: bool,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, chosen| if project {
        state.remove_project_master(&id)
    } else {
        state.remove_library_master(chosen.as_deref(), &id)
    })
}

/// Deletes every master of the library; the window asked first and named the count and the folder. The answer is how many were removed.
#[tauri::command]
pub(crate) async fn frames_remove_library(
    app: App<'_>,
    frames: Frames<'_>,
    activity: State<'_, crate::stack::activity::Activity>,
) -> CommandResult<usize> {
    // A run reads the library's masters (SIDEREA-259; the Swift settings refuse it as well).
    if activity.is_stack_running() || activity.is_queue_working() {
        return Err(crate::workspace::WorkspaceError(crate::l10n::tr(
            "Not while a stack or the stack queue is running.",
        ))
        .into());
    }
    with_state!(app, frames, |state, chosen| state
        .remove_library(chosen.as_deref())
        .map(|(removed, _)| removed))
}

/// Puts a master of the project into the library, as a copy or (with `moving`) as a move.
#[tauri::command]
pub(crate) async fn frames_master_to_library(
    id: String,
    moving: bool,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<FramesSnapshot> {
    with_state!(app, frames, |state, chosen| if moving {
        state.move_master_to_library(chosen.as_deref(), &id)
    } else {
        state
            .copy_master_to_library(chosen.as_deref(), &id)
            .map(|()| state.snapshot())
    })
}

/// Shows the files that exist in the platform's file manager (Finder, Explorer, Files).
#[tauri::command]
pub(crate) fn frames_reveal(paths: Vec<String>) -> CommandResult<()> {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    Ok(super::reveal::reveal(&paths)?)
}

/// What Clear Project will take out, for the question the window asks first.
#[tauri::command]
pub(crate) async fn frames_clear_summary(
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<ClearSummaryDto> {
    with_state!(app, frames, |state, _chosen| state.clear_summary())
}

/// Clear Project (SIDEREA-274): refused while a stack or the queue runs, as its results and log go into the project's folder.
#[tauri::command]
pub(crate) async fn frames_clear_project(
    app: App<'_>,
    frames: Frames<'_>,
    activity: State<'_, crate::stack::activity::Activity>,
) -> CommandResult<FramesSnapshot> {
    if activity.is_stack_running() || activity.is_queue_working() {
        return Err(crate::workspace::WorkspaceError(crate::l10n::tr(
            "Not while a stack or the stack queue is running.",
        ))
        .into());
    }
    with_state!(app, frames, |state, _chosen| state.clear_project())
}

/// Opens the open project's `logs` folder in the platform's file manager.
#[tauri::command]
pub(crate) fn frames_show_logs(app: App<'_>) -> CommandResult<()> {
    let folder = app
        .project_folder()
        .ok_or_else(|| crate::workspace::WorkspaceError(crate::l10n::tr("No project is open.")))?;
    Ok(super::reveal::show_logs(
        &stack_stacking::ProjectFolder::new(folder).logs_url(),
    )?)
}

/// The header cards of one frame's file, for the header window.
#[tauri::command]
pub(crate) async fn frames_header(path: String) -> CommandResult<HeaderDto> {
    blocking(move || super::reveal::header_of(&PathBuf::from(path))).await
}

/// Whether a folder already holds a master library (it is taken over as it is when the library moves there).
#[tauri::command]
pub(crate) fn frames_folder_holds_library(folder: String) -> bool {
    super::masters::holds_library(&PathBuf::from(folder))
}

/// Moves or copies the masters of the library to `folder` before the settings point at it (the window saves the setting after).
#[tauri::command]
pub(crate) async fn frames_change_library_folder(
    folder: Option<String>,
    transfer: Transfer,
    app: App<'_>,
    frames: Frames<'_>,
) -> CommandResult<()> {
    with_state!(app, frames, |state, chosen| state.change_library_folder(
        chosen.as_deref(),
        folder.as_deref(),
        transfer
    ))
}

// MARK: Preview

/// The preview picture of a frame: four 32-bit numbers (size of the picture, size of the frame), then RGBA.
#[tauri::command]
pub(crate) async fn frames_preview(
    url: String,
    auto_stretch: bool,
    frames: Frames<'_>,
) -> CommandResult<Response> {
    let state = Arc::clone(frames.inner());
    let picture =
        blocking(move || state.previews().preview(&PathBuf::from(url), auto_stretch)).await?;
    Ok(Response::new(picture.into_bytes()))
}

/// Reads frames ahead so the next click is quick.
#[tauri::command]
pub(crate) async fn frames_prefetch(urls: Vec<String>, frames: Frames<'_>) -> CommandResult<()> {
    let state = Arc::clone(frames.inner());
    let paths: Vec<PathBuf> = urls.into_iter().map(PathBuf::from).collect();
    blocking(move || {
        state.previews().prefetch(&paths);
        Ok(())
    })
    .await
}

/// The loupe crop: eight 32-bit numbers (crop size, origin and size of the region, size of the frame), then RGBA.
#[tauri::command]
pub(crate) async fn frames_loupe(
    request: LoupeRequest,
    frames: Frames<'_>,
) -> CommandResult<Response> {
    let state = Arc::clone(frames.inner());
    let picture = blocking(move || state.previews().loupe(&request)).await?;
    Ok(Response::new(picture.into_bytes()))
}

#[tauri::command]
pub(crate) fn frames_close_loupe(frames: Frames<'_>) {
    frames.previews().close_loupe();
}
