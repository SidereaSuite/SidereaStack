//! The commands of the Stack step (SIDEREA-259). Thin on purpose: each one builds the run's configuration from the settings, calls
//! `StackState` and returns what the window draws. Work that reads files runs off the window's thread (`blocking`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use stack_core::ImageBuffer;
use stack_io::ImageWriter;
use stack_stacking::mosaic::settings::MosaicLimits;
use stack_stacking::project_stack_run::Configuration;
use tauri::{AppHandle, Emitter, Manager, State};

use super::activity::Activity;
use super::attention::{Dock, RunAttention};
use super::host::ProjectHost;
use super::mirror::MirrorRoot;
use super::mosaic::MosaicDto;
use super::overview::{OverviewDto, SettingsEdit};
use super::queue::QueueDto;
use super::run::{Emit, NotesSink, ResultOpener, RunDetails, RunState};
use super::state::{MosaicEdit, Options, StackSnapshot, StackState};
use super::variants::{VariantEdit, VariantsDto};
use crate::app_state::AppState;
use crate::documents::{Documents, OpenedDto};
use crate::frames::{masters, zone};
use crate::monitor::Reading;
use crate::workspace::WorkspaceError;
use crate::{CommandResult, blocking, viewer_handoff};

type App<'a> = State<'a, Arc<AppState>>;
type Stack<'a> = State<'a, Arc<StackState>>;
type Docs<'a> = State<'a, Arc<Documents>>;

fn failed(text: String) -> WorkspaceError {
    WorkspaceError(text)
}

/// What the settings of the app say that a run needs: the library, the mosaic memory, the catalogs, the zone.
fn options_of(app: &AppHandle, state: &AppState) -> Options {
    let settings = state.settings();
    let data = app
        .path()
        .app_data_dir()
        .unwrap_or_default()
        .join("Masters");
    let library = masters::library_folder(settings.master_library_folder.as_deref(), &data);
    // The limit is in decimal gigabytes (Swift: `Int64((gigabytes * 1000).rounded()) * 1_000_000`).
    let bytes = (settings.mosaic_memory_gb * 1000.0).round() as i64 * 1_000_000;
    Options {
        configuration: Configuration {
            master_library_folder: Some(library),
            mosaic_limits: MosaicLimits::with_result_bytes(bytes),
            catalog_directory: crate::catalogs::catalog_directory(app),
            time_zone: zone::system_zone(),
            app_label: "Siderea Stack".to_string(),
        },
    }
}

/// The dock of the platform: the badge on the Dock icon (the taskbar button has none where the system lacks it) and the request for
/// attention (a bounce, or a flash of the taskbar button).
struct TauriDock {
    app: AppHandle,
}

impl TauriDock {
    fn window(&self) -> Option<tauri::WebviewWindow> {
        self.app.get_webview_window("main")
    }
}

impl Dock for TauriDock {
    fn is_app_active(&self) -> bool {
        self.app
            .webview_windows()
            .values()
            .any(|window| window.is_focused().unwrap_or(false))
    }

    // The Dock badge is macOS only in Tauri; Windows and Linux show the end of a run by the attention request alone.
    #[cfg(target_os = "macos")]
    fn set_badge(&self, label: Option<&str>) {
        if let Some(window) = self.window() {
            let _ = window.set_badge_label(label.map(str::to_string));
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn set_badge(&self, _label: Option<&str>) {}

    fn request_attention(&self) {
        if let Some(window) = self.window() {
            let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
        }
    }
}

/// The emitter of the run and the queue: what they announce goes to the window, and the app in the background is told when a run ends.
fn emit_of(app: &AppHandle, attention: Arc<RunAttention>) -> Emit {
    let app = app.clone();
    Arc::new(move |name: &str, value: Value| {
        attention.observe(name, &value);
        let _ = app.emit(name, value);
    })
}

/// The folder in iCloud Drive the results are mirrored to, asked when a run ends: none while the app-wide switch is off, on a system
/// without Siderea Viewer, or without iCloud Drive.
fn mirror_root_of(app: &AppHandle) -> MirrorRoot {
    let app = app.clone();
    Arc::new(move || {
        let state = app.try_state::<Arc<AppState>>()?;
        if !state.settings().mirror_results || !viewer_handoff::is_available() {
            return None;
        }
        viewer_handoff::icloud_folder(&crate::graxpert::Environment::from_process().home)
    })
}

/// What the app needs to make the state: the project host (the Frames step's store) and the activity gate the Analyze step shares.
pub fn make_state(
    app: &AppHandle,
    host: Arc<dyn ProjectHost>,
    activity: Activity,
    app_state: &AppState,
    notes_sink: NotesSink,
) -> Result<StackState, WorkspaceError> {
    let attention = Arc::new(RunAttention::new(Arc::new(TauriDock { app: app.clone() })));
    app.manage(Arc::clone(&attention));
    let config = app
        .path()
        .app_config_dir()
        .map_err(|error| failed(error.to_string()))?;
    Ok(StackState::new(
        host,
        activity,
        config.join("stack-queue.json"),
        &options_of(app, app_state),
        emit_of(app, attention),
    )
    .with_notes_sink(notes_sink)
    .with_mirror(mirror_root_of(app)))
}

/// Opens a finished stack in a window of the canvas.
struct DocumentsOpener {
    documents: Arc<Documents>,
}

impl ResultOpener for DocumentsOpener {
    fn open(
        &self,
        image: ImageBuffer,
        file: Option<&std::path::Path>,
        title: &str,
    ) -> Option<Value> {
        let opened: Result<OpenedDto, _> = match file {
            Some(path) => self.documents.open_result(image, path, title),
            None => self.documents.open_image(image, title),
        };
        opened
            .ok()
            .and_then(|opened| serde_json::to_value(opened).ok())
    }
}

macro_rules! with_state {
    ($app:ident, $handle:ident, $stack:ident, |$state:ident, $options:ident| $body:expr) => {{
        let $state = Arc::clone($stack.inner());
        let $options = options_of(&$handle, $app.inner());
        blocking(move || $body).await
    }};
}

#[tauri::command]
pub(crate) async fn stack_snapshot(
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<StackSnapshot> {
    with_state!(app, handle, stack, |state, options| {
        state.follow_project();
        Ok(StackSnapshot {
            overview: state.overview(&options).map_err(failed)?,
            mosaic: state.mosaic(&options).map_err(failed)?,
            results: state.results(),
        })
    })
}

/// The overview alone: cheaper than the snapshot, for the checks while a setting changes.
#[tauri::command]
pub(crate) async fn stack_overview(
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<OverviewDto> {
    with_state!(app, handle, stack, |state, options| state
        .overview(&options)
        .map_err(failed))
}

#[tauri::command]
pub(crate) async fn stack_mosaic(
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<Option<MosaicDto>> {
    with_state!(app, handle, stack, |state, options| state
        .mosaic(&options)
        .map_err(failed))
}

#[tauri::command]
pub(crate) async fn stack_edit(
    edit: SettingsEdit,
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<()> {
    with_state!(app, handle, stack, |state, options| state
        .edit(&edit, &options)
        .map_err(failed))
}

#[tauri::command]
pub(crate) async fn stack_edit_mosaic(
    edit: MosaicEdit,
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<()> {
    with_state!(app, handle, stack, |state, _options| state
        .edit_mosaic(&edit)
        .map_err(failed))
}

/// "Solve Again" of one tile's reference.
#[tauri::command]
pub(crate) async fn stack_solve_tile(
    tile: String,
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<()> {
    with_state!(app, handle, stack, |state, options| state
        .solve_tile(&tile, &options)
        .map_err(failed))
}

/// Starts a run of the open project; the answer is the run's number.
#[tauri::command]
pub(crate) async fn stack_start(
    typed_names: BTreeMap<String, String>,
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
    documents: Docs<'_>,
) -> CommandResult<u64> {
    let opener = Arc::new(DocumentsOpener {
        documents: Arc::clone(documents.inner()),
    });
    with_state!(app, handle, stack, |state, options| state
        .start(typed_names, &options, opener)
        .map_err(failed))
}

#[tauri::command]
pub(crate) fn stack_cancel(stack: Stack<'_>) {
    stack.runner().cancel();
}

#[tauri::command]
pub(crate) fn stack_run_state(stack: Stack<'_>) -> RunState {
    stack.run_state()
}

/// The run's state with the log lines after `log_from`, the lists, and the windows it opened since the last call.
#[tauri::command]
pub(crate) fn stack_run_details(log_from: usize, stack: Stack<'_>) -> RunDetails {
    stack.run_details(log_from)
}

/// Writes the rejection map of the last run (as a FITS file).
#[tauri::command]
pub(crate) async fn stack_save_rejection_map(
    index: usize,
    path: String,
    stack: Stack<'_>,
) -> CommandResult<()> {
    let state = Arc::clone(stack.inner());
    blocking(move || {
        let (image, _) = state
            .runner()
            .rejection_map(index)
            .ok_or_else(|| failed(crate::l10n::tr("No rejection map to save.")))?;
        stack_io::FitsWriter
            .write(&image, &PathBuf::from(path))
            .map_err(|error| failed(error.to_string()))
    })
    .await
}

#[tauri::command]
pub(crate) async fn stack_clear_cache(stack: Stack<'_>) -> CommandResult<()> {
    let state = Arc::clone(stack.inner());
    blocking(move || state.clear_cache().map_err(failed)).await
}

#[tauri::command]
pub(crate) async fn stack_variants(
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<VariantsDto> {
    with_state!(app, handle, stack, |state, options| state
        .variants(&options)
        .map_err(failed))
}

#[tauri::command]
pub(crate) async fn stack_variants_edit(
    edit: VariantEdit,
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<()> {
    with_state!(app, handle, stack, |state, options| state
        .edit_variants(&edit, &options)
        .map_err(failed))
}

/// The variant a result window shows, `null` for the project's own stack.
#[tauri::command]
pub(crate) async fn stack_variant_tag(
    path: String,
    stack: Stack<'_>,
) -> CommandResult<Option<super::variants::VariantTagDto>> {
    let state = Arc::clone(stack.inner());
    blocking(move || Ok(state.variant_tag(&PathBuf::from(path)))).await
}

/// "Use This Variant" of a result window's strip.
#[tauri::command]
pub(crate) async fn stack_use_variant(
    id: String,
    stack: Stack<'_>,
) -> CommandResult<super::variants::AdoptionDto> {
    let state = Arc::clone(stack.inner());
    blocking(move || state.use_variant(&id).map_err(failed)).await
}

/// "Discard Other Variants": the results that went, so the window closes theirs.
#[tauri::command]
pub(crate) async fn stack_discard_other_variants(
    path: String,
    stack: Stack<'_>,
) -> CommandResult<Vec<String>> {
    let state = Arc::clone(stack.inner());
    blocking(move || {
        state
            .discard_other_variants(&PathBuf::from(path))
            .map_err(failed)
    })
    .await
}

/// "Try as Variant…" on a cell of the calibration matrix of the Frames step.
#[tauri::command]
pub(crate) async fn stack_try_variant(
    session: String,
    column: String,
    handle: AppHandle,
    app: App<'_>,
    stack: Stack<'_>,
) -> CommandResult<super::variants::TriedVariant> {
    with_state!(app, handle, stack, |state, options| state
        .try_variant(&session, &column, &options)
        .map_err(failed))
}

/// The result and the other results of its run for the same filter (the project's own first), to open side by side.
#[tauri::command]
pub(crate) async fn stack_results_run(
    path: String,
    stack: Stack<'_>,
) -> CommandResult<Vec<String>> {
    let state = Arc::clone(stack.inner());
    blocking(move || {
        Ok(state
            .results_of_run(&PathBuf::from(path))
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect())
    })
    .await
}

#[tauri::command]
pub(crate) async fn stack_results_delete(path: String, stack: Stack<'_>) -> CommandResult<()> {
    let state = Arc::clone(stack.inner());
    blocking(move || state.delete_result(&PathBuf::from(path)).map_err(failed)).await
}

/// The person is back in the window: the badge of a finished stack goes.
#[tauri::command]
pub(crate) fn stack_attention_clear(attention: State<'_, Arc<RunAttention>>) {
    attention.clear();
}

#[tauri::command]
pub(crate) fn stack_monitor_sample(stack: Stack<'_>) -> Reading {
    stack.reading()
}

/// What switching projects or quitting must ask about while something stacks.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardDto {
    pub switch_refusal: Option<String>,
    pub quit_lines: Vec<String>,
}

#[tauri::command]
pub(crate) fn stack_guard(stack: Stack<'_>) -> GuardDto {
    GuardDto {
        switch_refusal: stack.switch_refusal(),
        quit_lines: stack.quit_lines(),
    }
}

/// Quitting: cancels what runs and waits until it has stopped.
#[tauri::command]
pub(crate) async fn stack_stop_for_quit(stack: Stack<'_>) -> CommandResult<()> {
    let state = Arc::clone(stack.inner());
    blocking(move || {
        state.stop_for_quit();
        Ok(())
    })
    .await
}

// MARK: Queue

#[tauri::command]
pub(crate) fn queue_state(stack: Stack<'_>) -> QueueDto {
    stack.follow_project();
    stack.queue().state()
}

/// Adds project folders; the answer is what went wrong with them, one text each.
#[tauri::command]
pub(crate) async fn queue_add(
    folders: Vec<String>,
    stack: Stack<'_>,
) -> CommandResult<Vec<String>> {
    let state = Arc::clone(stack.inner());
    blocking(move || {
        let folders: Vec<(PathBuf, Option<String>)> = folders
            .into_iter()
            .map(|folder| (PathBuf::from(folder), None))
            .collect();
        Ok(state.queue().add(&folders))
    })
    .await
}

/// Adds the open project (its saved state: the window saves first when it has changes and the person agrees).
#[tauri::command]
pub(crate) async fn queue_add_open_project(stack: Stack<'_>) -> CommandResult<Vec<String>> {
    let state = Arc::clone(stack.inner());
    blocking(move || state.add_open_project_to_queue().map_err(failed)).await
}

#[tauri::command]
pub(crate) fn queue_remove(id: String, stack: Stack<'_>) {
    stack.queue().remove(&id);
}

#[tauri::command]
pub(crate) fn queue_clear_finished(stack: Stack<'_>) {
    stack.queue().clear_finished();
}

#[tauri::command]
pub(crate) fn queue_start(stack: Stack<'_>) {
    stack.queue().start();
}

#[tauri::command]
pub(crate) fn queue_stop_after_current(stack: Stack<'_>) {
    stack.queue().stop_after_current();
}

#[tauri::command]
pub(crate) fn queue_cancel_all(stack: Stack<'_>) {
    stack.queue().cancel_all();
}

#[tauri::command]
pub(crate) fn queue_cancel(id: String, stack: Stack<'_>) {
    stack.queue().cancel(&id);
}
