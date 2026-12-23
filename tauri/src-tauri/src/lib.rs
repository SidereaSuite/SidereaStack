//! Siderea Stack: the Tauri app of the Rust rewrite (SIDEREA-238, 239).
//!
//! The window never holds an image: `open_path` reads a file into memory here, `render_view` answers with the visible part in device
//! pixels (see `view.rs`) and `pixel_at` reads one pixel. Everything the window shows comes from stack-core and stack-io.

pub mod analyze;
mod app_commands;
pub mod app_state;
pub mod catalogs;
pub mod documents;
pub mod export_step;
pub mod frames;
pub mod graxpert;
pub mod help;
pub mod identifier_migration;
pub mod l10n;
mod mask_overlay;
pub mod menu;
pub mod monitor;
pub mod open_inbox;
pub mod quit_gate;
mod sampled_statistics;
pub mod settings;
pub mod snapshot;
pub mod stack;
pub mod stretch_window;
pub mod swift_import;
mod view;
pub mod viewer_handoff;
pub mod window_fit;
pub mod workspace;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use stack_core::{ParameterValue, ParameterValues, StepMask};
use stack_session::SessionSnapshot;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, RunEvent, State, WebviewWindow};

use documents::{
    BlinkDto, Documents, DropItemDto, FollowDto, GroupDto, LinkedViewDto, OpenedDto, RestoredDto,
    SavedViewDto, id_text, parse_id,
};
use l10n::tr;
use open_inbox::OpenInbox;
use stack_session::{ComparisonLayout, ComparisonSplit, WindowDisposal};
use workspace::{
    BrushDto, CopyableStepDto, ExportKind, HeaderDto, HistogramDto, ReadoutDto, RenderRequestDto,
    UsageDto, Workspace, WorkspaceError, WorkspaceResult,
};

type Shared<'a> = State<'a, Arc<Documents>>;

/// The window the tools work on.
fn active(documents: &Shared<'_>) -> CommandResult<Arc<Workspace>> {
    Ok(documents.active()?)
}

/// A message for the window: a command that fails rejects with this text.
#[derive(Debug)]
pub(crate) struct CommandError(pub(crate) String);

impl serde::Serialize for CommandError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl From<WorkspaceError> for CommandError {
    fn from(error: WorkspaceError) -> Self {
        CommandError(error.0)
    }
}

impl From<tauri::Error> for CommandError {
    fn from(error: tauri::Error) -> Self {
        CommandError(error.to_string())
    }
}

pub(crate) type CommandResult<T> = Result<T, CommandError>;

/// Runs `work` on a thread of its own: reading, rendering, applying and writing never block the window.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> WorkspaceResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError(error.to_string()))?
        .map_err(CommandError::from)
}

/// Reads the file into an image window of its own, which becomes the active one.
#[tauri::command]
async fn open_path(path: String, state: Shared<'_>) -> CommandResult<OpenedDto> {
    let documents = Arc::clone(state.inner());
    blocking(move || documents.open(&PathBuf::from(path))).await
}

/// Reads a camera RAW file as the undeveloped Bayer mosaic into an image window of its own (Open Raw Sensor Data).
#[tauri::command]
async fn open_raw_sensor_path(path: String, state: Shared<'_>) -> CommandResult<OpenedDto> {
    let documents = Arc::clone(state.inner());
    blocking(move || documents.open_raw_sensor(&PathBuf::from(path))).await
}

/// The visible part of the image of a window as raw RGBA bytes (`outW * outH * 4`, top row first), no header and no JSON.
#[tauri::command]
async fn render_view(
    id: String,
    request: RenderRequestDto,
    state: Shared<'_>,
) -> CommandResult<Response> {
    let workspace = state.workspace(parse_id(&id)?)?;
    let rgba = blocking(move || workspace.render(&request)).await?;
    Ok(Response::new(rgba))
}

/// The same part without the live preview (the left half of the split view), as raw RGBA like `render_view`.
#[tauri::command]
async fn render_view_before(
    id: String,
    request: RenderRequestDto,
    state: Shared<'_>,
) -> CommandResult<Response> {
    let workspace = state.workspace(parse_id(&id)?)?;
    let rgba = blocking(move || workspace.render_before(&request)).await?;
    Ok(Response::new(rgba))
}

/// The values of the image pixel of a window at an image position, or `null` outside the image.
#[tauri::command]
fn pixel_at(id: String, x: f64, y: f64, state: Shared<'_>) -> Option<ReadoutDto> {
    state.workspace(parse_id(&id).ok()?).ok()?.pixel_at(x, y)
}

/// The file extensions the open dialog offers.
#[tauri::command]
fn readable_extensions(state: Shared<'_>) -> Vec<&'static str> {
    state.readable_extensions()
}

/// The file extensions the Open Raw Sensor Data dialog offers: the camera RAW files.
#[tauri::command]
fn raw_sensor_extensions(state: Shared<'_>) -> Vec<&'static str> {
    state.raw_sensor_extensions()
}

/// Every module with its parameter descriptors.
#[tauri::command]
fn modules() -> CommandResult<Value> {
    Ok(Workspace::new()?.modules()?)
}

/// The state of the session of a window as the window shows it (history, undo, preview); the same snapshot arrives as the
/// `session-changed` event. Without an id: the active window; `null` when no image is open.
#[tauri::command]
fn session_state(id: Option<String>, state: Shared<'_>) -> CommandResult<Option<SessionSnapshot>> {
    let workspace = match id {
        Some(id) => state.workspace(parse_id(&id)?),
        None => state.active(),
    };
    Ok(workspace.ok().map(|workspace| workspace.snapshot()))
}

/// Starts the live preview of a module; `mask` is the step mask the preview shows the result through. `images` names, per image
/// parameter, the window whose image it points at (SIDEREA-266).
#[tauri::command]
fn start_preview(
    module_id: String,
    parameters: ParameterValues,
    mask: Option<StepMask>,
    images: Option<BTreeMap<String, String>>,
    state: Shared<'_>,
) -> CommandResult<()> {
    let id = state
        .active_id()
        .ok_or_else(|| CommandError(tr("No image open.")))?;
    Ok(state.start_preview(
        id,
        &module_id,
        parameters,
        mask.unwrap_or_else(StepMask::none),
        &images.unwrap_or_default(),
    )?)
}

#[tauri::command]
fn cancel_preview(state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.cancel_preview();
    }
}

/// Applies the module to the current image; answers when the step is in the history. The answer is the window of the second image
/// the step made (the stars of Remove Stars), if there is one; `images` names the windows of the image parameters (SIDEREA-266).
#[tauri::command]
async fn apply_module(
    module_id: String,
    parameters: ParameterValues,
    mask: Option<StepMask>,
    images: Option<BTreeMap<String, String>>,
    state: Shared<'_>,
) -> CommandResult<Option<OpenedDto>> {
    let id = state
        .active_id()
        .ok_or_else(|| CommandError(tr("No image open.")))?;
    let documents = Arc::clone(state.inner());
    blocking(move || {
        documents.apply(
            id,
            &module_id,
            parameters,
            mask.unwrap_or_else(StepMask::none),
            &images.unwrap_or_default(),
        )
    })
    .await
}

#[tauri::command]
fn undo(state: Shared<'_>) -> CommandResult<()> {
    Ok(active(&state)?.undo()?)
}

#[tauri::command]
fn redo(state: Shared<'_>) -> CommandResult<()> {
    Ok(active(&state)?.redo()?)
}

/// Makes the history entry at `position` (0 is the original) the current state.
#[tauri::command]
fn jump_to(position: usize, state: Shared<'_>) -> CommandResult<()> {
    Ok(active(&state)?.jump_to(position)?)
}

/// The before/after toggle: the preview shows the image as it is instead of the processed one.
#[tauri::command]
fn set_shows_before(shows_before: bool, state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.set_shows_before(shows_before);
    }
}

/// Switches the automatic stretch of the window `id` (the "Auto" pill, ⇧⌘A). Answers the windows that were switched: the windows of a
/// linked compare group follow (SIDEREA-268).
#[tauri::command]
fn set_auto_stretch(
    id: String,
    auto_stretch: bool,
    state: Shared<'_>,
) -> CommandResult<Vec<String>> {
    Ok(state.set_auto_stretch(&id, auto_stretch)?)
}

/// Links the channels of the window `id` to one shared stretch curve, or gives each channel its own.
#[tauri::command]
fn set_linked_channels(id: String, linked_channels: bool, state: Shared<'_>) -> CommandResult<()> {
    Ok(state.set_linked_channels(&id, linked_channels)?)
}

/// The histogram of the current image in `columns` columns, `null` without an image.
#[tauri::command]
fn histogram(columns: usize, log: bool, state: Shared<'_>) -> Option<HistogramDto> {
    state.active().ok()?.histogram(columns, log)
}

// The Stretch panel and the crop rectangle (SIDEREA-272): the measurements and plots of the open image.
/// The size of the image the steps have made so far (the crop rectangle is drawn on it), `null` without an image.
#[tauri::command]
fn current_image_size(state: Shared<'_>) -> Option<stretch_window::ImageSizeDto> {
    state.active().ok()?.current_image_size()
}

/// Minimum and maximum of every channel of the current image (for Autozero), `null` without an image.
#[tauri::command]
fn stretch_extremes(state: Shared<'_>) -> Option<Vec<stretch_window::ExtremesDto>> {
    state.active().ok()?.stretch_extremes()
}

/// How many values of every channel the levels clip.
#[tauri::command]
fn stretch_clipping(
    levels: Vec<stretch_window::ClipLevelDto>,
    state: Shared<'_>,
) -> Vec<stretch_window::ClippingDto> {
    state
        .active()
        .map(|workspace| workspace.stretch_clipping(&levels))
        .unwrap_or_default()
}

/// The columns of one plot of the Stretch panel, `null` while its histogram does not exist.
#[tauri::command]
fn stretch_histogram(
    request: stretch_window::StretchHistogramRequest,
    state: Shared<'_>,
) -> Option<HistogramDto> {
    state.active().ok()?.stretch_histogram(&request)
}

/// The transfer curve of a stretch module with the values the panel shows, `null` for a module without one.
#[tauri::command]
fn stretch_curve(
    module_id: String,
    parameters: ParameterValues,
    channel: usize,
    points: usize,
    start: f64,
    end: f64,
    state: Shared<'_>,
) -> Option<Vec<f32>> {
    state
        .active()
        .ok()?
        .stretch_curve(&module_id, &parameters, channel, points, start, end)
}

// The painted mask: the strokes come from the pointer of the image view, in image pixels.
#[tauri::command]
fn begin_stroke(brush: BrushDto, x: f64, y: f64, state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.begin_stroke(brush, x, y);
    }
}

#[tauri::command]
fn extend_stroke(x: f64, y: f64, state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.extend_stroke(x, y);
    }
}

#[tauri::command]
fn end_stroke(state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.end_stroke();
    }
}

#[tauri::command]
fn fill_mask(state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.fill_mask();
    }
}

#[tauri::command]
fn clear_mask(state: Shared<'_>) {
    if let Ok(workspace) = state.active() {
        workspace.clear_mask();
    }
}

#[tauri::command]
fn undo_paint(state: Shared<'_>) -> bool {
    state.active().is_ok_and(|workspace| workspace.undo_paint())
}

#[tauri::command]
fn redo_paint(state: Shared<'_>) -> bool {
    state.active().is_ok_and(|workspace| workspace.redo_paint())
}

/// The applied steps for the Copy Steps dialog.
#[tauri::command]
fn copyable_steps(state: Shared<'_>) -> Vec<CopyableStepDto> {
    state
        .active()
        .map(|workspace| workspace.copyable_steps())
        .unwrap_or_default()
}

/// Puts the steps at `positions` on the clipboard; answers how many.
#[tauri::command]
fn copy_steps(positions: Vec<usize>, state: Shared<'_>) -> usize {
    state
        .active()
        .map_or(0, |workspace| workspace.copy_steps(&positions))
}

#[tauri::command]
fn clipboard_len(state: Shared<'_>) -> usize {
    state
        .all()
        .first()
        .map_or(0, |(_, workspace)| workspace.clipboard_len())
}

/// What Paste Steps did: how many steps were applied, and the windows of the second images they made.
#[derive(serde::Serialize)]
struct PastedDto {
    count: usize,
    opened: Vec<OpenedDto>,
}

/// Applies the copied steps to the current image; answers how many and which windows opened for their second images.
#[tauri::command]
async fn paste_steps(state: Shared<'_>) -> CommandResult<PastedDto> {
    let id = state
        .active_id()
        .ok_or_else(|| CommandError(tr("No image open.")))?;
    let documents = Arc::clone(state.inner());
    blocking(move || {
        documents
            .paste_steps(id)
            .map(|(count, opened)| PastedDto { count, opened })
    })
    .await
}

/// The header cards of the file of the open image.
#[tauri::command]
fn file_header(state: Shared<'_>) -> CommandResult<HeaderDto> {
    Ok(active(&state)?.header()?)
}

/// Reads a spectral curve from a CSV file as the value of a spectral curve parameter.
#[tauri::command]
fn import_spectral_curve(path: String, state: Shared<'_>) -> CommandResult<ParameterValue> {
    Ok(active(&state)?.import_spectral_curve(&PathBuf::from(path))?)
}

/// The input level an S-curve turns around for the open image, `null` without one.
#[tauri::command]
fn auto_curve_pivot(state: Shared<'_>) -> Option<f64> {
    state.active().ok()?.auto_curve_pivot()
}

/// CPU load and memory of the app for the status bar.
#[tauri::command]
async fn usage(state: Shared<'_>) -> CommandResult<UsageDto> {
    let documents = Arc::clone(state.inner());
    blocking(move || Ok(documents.usage())).await
}

/// Writes the current state of the image as TIFF (16 bit) or PNG (16 bit).
#[tauri::command]
async fn export_image(path: String, kind: ExportKind, state: Shared<'_>) -> CommandResult<()> {
    let workspace = active(&state)?;
    blocking(move || workspace.export(&PathBuf::from(path), kind)).await
}

/// Development builds only: the file that `SIDEREA_NEXT_BENCH` names. The window then opens it, runs the scripted zoom and pan steps
/// of `devBench.ts` and quits (`PERFORMANCE.md`).
#[tauri::command]
fn bench_file() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("SIDEREA_NEXT_BENCH")
            .ok()
            .filter(|path| !path.is_empty())
    } else {
        None
    }
}

/// Development builds only: the folder that `SIDEREA_NEXT_BENCH_OUT` names, where the measurement writes its export files.
#[tauri::command]
fn bench_out() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("SIDEREA_NEXT_BENCH_OUT")
            .ok()
            .filter(|path| !path.is_empty())
    } else {
        None
    }
}

/// Development builds only: a line of the measurement, printed next to the ones of Rust.
#[tauri::command]
fn bench_log(line: String) {
    if cfg!(debug_assertions) {
        eprintln!("[bench] {line}");
    }
}

/// Development builds only: waits `ms` milliseconds on the Rust side. A window that lies behind other windows is not drawn, and the web
/// view then stops its timers; the measurement waits through this command instead, which is answered all the same.
#[tauri::command]
async fn bench_sleep(ms: u64) {
    if cfg!(debug_assertions) {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms.min(10_000)));
        })
        .await;
    }
}

/// Development builds only: ends the app when the measurement is done, unless `SIDEREA_NEXT_BENCH_HOLD` is set (to look at the image
/// the measurement ended on).
#[tauri::command]
fn bench_exit(app: AppHandle) {
    if cfg!(debug_assertions) && std::env::var_os("SIDEREA_NEXT_BENCH_HOLD").is_none() {
        app.exit(0);
    }
}

// MARK: Image windows (SIDEREA-248)

fn disposal_of(to: Option<usize>) -> WindowDisposal {
    to.map_or(WindowDisposal::Discard, WindowDisposal::Move)
}

/// The arrangement of the windows: `{desktops: [{windows, activeId}], activeIndex, names}`.
#[tauri::command]
fn canvas_state(state: Shared<'_>) -> Value {
    state.canvas()
}

/// The surface got another size: every window is pulled back onto it.
#[tauri::command]
fn set_canvas_size(width: f64, height: f64, state: Shared<'_>) -> Value {
    state.set_canvas_size(width, height)
}

#[tauri::command]
fn activate_window(id: String, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, _| desktops.update_active(|layout| layout.activate(id))))
}

#[tauri::command]
fn close_window(id: String, state: Shared<'_>) -> CommandResult<Value> {
    Ok(state.close(parse_id(&id)?))
}

#[tauri::command]
fn move_window(id: String, x: f64, y: f64, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, canvas| {
        desktops.update_active(|layout| layout.move_to(id, x, y, canvas));
    }))
}

/// Sets the frame of a window as a drag of its edges makes it: the size first (never below the minimum), then the corner.
#[tauri::command]
fn set_window_frame(
    id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    state: Shared<'_>,
) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, canvas| {
        desktops.update_active(|layout| {
            layout.resize_to(id, width, height);
            layout.move_to(id, x, y, canvas);
        });
    }))
}

/// The arrow keys on a focused window: moves it, or with `resize` makes it larger or smaller.
#[tauri::command]
fn nudge_window(
    id: String,
    dx: f64,
    dy: f64,
    resize: bool,
    state: Shared<'_>,
) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, canvas| {
        desktops.update_active(|layout| {
            if resize {
                layout.resize_by(id, dx, dy, canvas);
            } else {
                layout.nudge(id, dx, dy, canvas);
            }
        });
    }))
}

#[tauri::command]
fn toggle_roll_up(id: String, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, _| desktops.update_active(|layout| layout.toggle_roll_up(id))))
}

#[tauri::command]
fn toggle_maximize(id: String, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, _| desktops.update_active(|layout| layout.toggle_maximize(id))))
}

#[tauri::command]
fn minimize_window(id: String, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, _| desktops.update_active(|layout| layout.minimize(id))))
}

#[tauri::command]
fn restore_window(id: String, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, _| desktops.update_active(|layout| layout.restore(id))))
}

#[tauri::command]
fn tile_windows(state: Shared<'_>) -> Value {
    state.edit(|desktops, canvas| desktops.update_active(|layout| layout.tile(canvas)))
}

#[tauri::command]
fn cascade_windows(state: Shared<'_>) -> Value {
    state.edit(|desktops, canvas| desktops.update_active(|layout| layout.cascade(canvas)))
}

/// Brings the next (or previous) window of the shown desktop to the front.
#[tauri::command]
fn activate_neighbour(forward: bool, state: Shared<'_>) -> Value {
    state.edit(|desktops, _| {
        desktops.update_active(|layout| {
            if forward {
                layout.activate_next();
            } else {
                layout.activate_previous();
            }
        });
    })
}

#[tauri::command]
fn add_desktop(state: Shared<'_>) -> Value {
    state.edit(|desktops, _| {
        desktops.add(true);
    })
}

#[tauri::command]
fn select_desktop(index: usize, state: Shared<'_>) -> Value {
    state.edit(|desktops, _| desktops.select(index))
}

/// Removes a desktop; its windows move to the desktop `to`, or are closed when there is none.
#[tauri::command]
fn remove_desktop(index: usize, to: Option<usize>, state: Shared<'_>) -> Value {
    state.remove_desktop(index, disposal_of(to))
}

#[tauri::command]
fn rename_desktop(index: usize, name: String, state: Shared<'_>) -> Value {
    state.edit(|desktops, _| desktops.rename(index, &name))
}

#[tauri::command]
fn move_window_to_desktop(id: String, index: usize, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, canvas| desktops.move_window(id, index, canvas)))
}

#[tauri::command]
fn move_window_to_new_desktop(id: String, state: Shared<'_>) -> CommandResult<Value> {
    let id = parse_id(&id)?;
    Ok(state.edit(|desktops, canvas| {
        desktops.move_window_to_new_desktop(id, canvas);
    }))
}

/// What dropped paths are (`image`, `editProject`, `session`); anything else is left out.
#[tauri::command]
fn classify_drop(paths: Vec<String>, state: Shared<'_>) -> Vec<DropItemDto> {
    state.classify_drop(&paths)
}

/// Saves every window of every desktop as a session folder; `views` are the zoom and visible part of each window.
#[tauri::command]
async fn save_session(
    path: String,
    views: Vec<SavedViewDto>,
    state: Shared<'_>,
) -> CommandResult<()> {
    let documents = Arc::clone(state.inner());
    blocking(move || documents.save_session(&PathBuf::from(path), &views, None, None)).await
}

/// Replaces everything that is open by the windows of a saved session.
#[tauri::command]
async fn open_session(path: String, state: Shared<'_>) -> CommandResult<RestoredDto> {
    let documents = Arc::clone(state.inner());
    blocking(move || documents.restore_session(&PathBuf::from(path), None)).await
}

// Comparing windows: the compare groups, the blink and the divider are rules of `stack-session`.

#[tauri::command]
fn compare_form(
    ids: Vec<String>,
    lead: LinkedViewDto,
    state: Shared<'_>,
) -> CommandResult<Vec<FollowDto>> {
    Ok(state.compare_form(&ids, lead)?)
}

#[tauri::command]
fn compare_set(
    from: String,
    view: LinkedViewDto,
    current: Vec<(String, LinkedViewDto)>,
    state: Shared<'_>,
) -> CommandResult<Vec<FollowDto>> {
    Ok(state.compare_set(&from, view, &current)?)
}

#[tauri::command]
fn compare_link(
    id: String,
    view: LinkedViewDto,
    current: Vec<(String, LinkedViewDto)>,
    state: Shared<'_>,
) -> CommandResult<Vec<FollowDto>> {
    Ok(state.compare_link(&id, view, &current)?)
}

#[tauri::command]
fn compare_unlink(id: String, state: Shared<'_>) -> CommandResult<()> {
    Ok(state.compare_unlink(&id)?)
}

#[tauri::command]
fn compare_leave(id: String, state: Shared<'_>) -> CommandResult<()> {
    Ok(state.compare_leave(&id)?)
}

#[tauri::command]
fn compare_groups(state: Shared<'_>) -> Vec<GroupDto> {
    state.compare_groups()
}

#[tauri::command]
fn blink_start(id: String, interval: f64, state: Shared<'_>) -> CommandResult<Option<BlinkDto>> {
    Ok(state.blink_start(&id, interval)?)
}

#[tauri::command]
fn blink_tick(state: Shared<'_>) -> Option<BlinkDto> {
    state.blink_tick()
}

#[tauri::command]
fn blink_toggle(state: Shared<'_>) -> Option<BlinkDto> {
    state.blink_toggle()
}

#[tauri::command]
fn blink_set_interval(seconds: f64, state: Shared<'_>) -> Option<BlinkDto> {
    state.blink_set_interval(seconds)
}

#[tauri::command]
fn blink_step(forward: bool, state: Shared<'_>) -> Option<BlinkDto> {
    state.blink_step(forward)
}

#[tauri::command]
fn blink_stop(state: Shared<'_>) {
    state.blink_stop();
}

/// Where the divider of a before/after split stands in the viewport and what the badges get (`ComparisonLayout`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn split_layout(
    viewport_width: f64,
    viewport_height: f64,
    image_width: f64,
    image_height: f64,
    magnification: f64,
    center_x: f64,
    center_y: f64,
    fraction: f64,
) -> ComparisonLayout {
    ComparisonLayout::new(
        viewport_width,
        viewport_height,
        image_width,
        image_height,
        magnification,
        center_x,
        center_y,
        ComparisonSplit::kept(fraction),
    )
}

/// The divider after the pointer moved by `distance` points on screen, from where it stood when the drag began.
#[tauri::command]
fn split_dragged(fraction: f64, distance: f64, scaled_image_width: f64) -> f64 {
    ComparisonSplit::kept(fraction)
        .dragged(distance, scaled_image_width)
        .fraction()
}

/// The divider after a key press (a fraction of the image width, negative to the left).
#[tauri::command]
fn split_moved(fraction: f64, delta: f64) -> f64 {
    ComparisonSplit::kept(fraction).moved(delta).fraction()
}

/// The divider moved to the nearest place inside the window when the zoom took it out of view.
#[tauri::command]
fn split_keep_visible(
    fraction: f64,
    viewport_width: f64,
    image_width: f64,
    magnification: f64,
    center_x: f64,
    inset: f64,
) -> f64 {
    ComparisonSplit::kept(fraction)
        .keeping_visible(viewport_width, image_width, magnification, center_x, inset)
        .fraction()
}

/// A divider at the middle of the image, or where `fraction` says, kept between 10 % and 90 %.
#[tauri::command]
fn split_start(fraction: Option<f64>) -> f64 {
    fraction
        .map_or_else(ComparisonSplit::default, ComparisonSplit::new)
        .fraction()
}

// The system menu, the files the system opens and the size of the window (SIDEREA-251).

/// Puts the menu of the window script (`buildMenuBar`) into the system menu bar. Only the Mac has one; Windows and Linux draw the menu in
/// the window.
#[tauri::command]
async fn set_menu(app: AppHandle, menus: Vec<menu::MenuDto>) -> CommandResult<()> {
    let bar = menu::build(&app, &menus)?;
    app.set_menu(bar)?;
    Ok(())
}

/// The files the system asked the app to open while the window was loading; from now on they arrive as the event `open-paths`.
#[tauri::command]
fn take_opened_paths(inbox: State<'_, Arc<OpenInbox>>) -> Vec<String> {
    inbox.take_pending()
}

/// Ends the app. The window calls it after it asked (`Quit Without Saving?`) and got the answer; until then a request to end the app is
/// held back and sent to the window as `quit-requested` (`QuitGate`).
#[tauri::command]
fn quit_app(app: AppHandle, gate: State<'_, Arc<quit_gate::QuitGate>>) {
    gate.allow();
    app.exit(0);
}

/// The usable part of a monitor (without menu bar and Dock or taskbar) in logical points.
fn work_area_of(monitor: &tauri::Monitor) -> window_fit::Size {
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    (
        f64::from(area.size.width) / scale,
        f64::from(area.size.height) / scale,
    )
}

/// The least window size for a text size (`1.0` is 100 %), cut to the screen the window is on.
#[tauri::command]
fn set_minimum_size(window: WebviewWindow, scale: f64) -> CommandResult<()> {
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let (width, height) = window_fit::minimum_size(scale, work_area_of(&monitor));
    window.set_min_size(Some(LogicalSize::new(width, height)))?;
    Ok(())
}

/// Development runs only: `SIDEREA_NEXT_BACKGROUND=1` keeps the window from taking the focus and from coming to the front: the app
/// does not activate (no Dock icon, no menu bar) and the window opens behind the windows of every other app. It is for runs that
/// measure or look at the window through the system's screenshot tool while somebody else works.
pub(crate) fn background_mode() -> bool {
    cfg!(debug_assertions)
        && std::env::var("SIDEREA_NEXT_BACKGROUND")
            .is_ok_and(|value| !value.is_empty() && value != "0")
}

pub fn run() {
    let documents = Arc::new(Documents::new().expect("the built-in modules have unique ids"));
    let inbox = Arc::new(OpenInbox::default());
    // Windows and Linux hand the files of "Open With" over on the command line (the Mac sends `RunEvent::Opened` below).
    inbox.push(open_inbox::paths_of_args(std::env::args()));
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // The help window shows the bundled docs through this scheme (SIDEREA-258).
        .register_uri_scheme_protocol(help::window::SCHEME, |context, request| {
            help::window::handle_request(context.app_handle(), &request)
        })
        // A chosen item of the system menu is a command of the window script.
        .on_menu_event(|app, event| {
            let _ = app.emit("menu-command", event.id().0.as_str());
        })
        .setup({
            let documents = Arc::clone(&documents);
            move |app| {
                // The folders of the former identifier first (SIDEREA-260): settings, recent projects and the rest are read from the new ones.
                identifier_migration::take_over_app_folders(app.handle());
                // The window learns of every change of every session (history, preview, running job) from this event.
                let handle = app.handle().clone();
                documents.set_sink(move |id, snapshot| {
                    let _ = handle.emit(
                        "session-changed",
                        serde_json::json!({"id": id_text(id), "snapshot": snapshot}),
                    );
                });
                // The config folder of the platform holds the settings and the recent projects; the Swift app's are taken over once.
                let state =
                    Arc::new(app_commands::make_state(app.handle()).map_err(|error| error.0)?);
                // The core speaks the language of the settings from the first request on ("System" is English until the window
                // reports the system's language).
                state.apply_language();
                // The compute-thread limit before any parallel work, so rayon's global pool is built at the size of the setting.
                state.apply_compute_threads();
                // How a new image starts and the size of the live preview come from the settings (SIDEREA-268).
                documents.apply_settings(&state.settings());
                app.manage(state);
                let frames_state =
                    Arc::new(frames::commands::make_state(app.handle()).map_err(|error| error.0)?);
                app.manage(Arc::clone(&frames_state));
                // The Frames step's store is the one project store: the Analyze, Export and Stack steps reach it through one adapter, and
                // the one `Activity` keeps an analysis and a stack run from working on the project together (SIDEREA-259).
                let access: Arc<dyn analyze::access::ProjectAccess> =
                    Arc::new(analyze::frames_access::FramesAccess(frames_state));
                let activity = stack::activity::Activity::new();
                app.manage(activity.clone());
                app.manage(Arc::new(analyze::commands::make_state(
                    app.handle(),
                    Arc::clone(&access),
                    activity,
                )));
                // The Stack step: the same project store through the same adapter, the same gate (SIDEREA-259).
                let frames_for_stack = Arc::clone(app.state::<Arc<frames::FramesState>>().inner());
                let host: Arc<dyn stack::host::ProjectHost> =
                    Arc::new(stack::host::AccessHost::new(
                        Arc::clone(&access),
                        Arc::new(move || frames_for_stack.is_importing()),
                    ));
                // What a run leaves in the tables (skipped frames, stars per frame) reaches both: the Frames table is told, the Analyze
                // table reads it from here.
                let run_notes = Arc::new(std::sync::Mutex::new(analyze::RunNotes::default()));
                let notes_for_analyze = Arc::clone(&run_notes);
                let analyze_state = Arc::clone(app.state::<Arc<analyze::AnalyzeState>>().inner());
                analyze_state.set_notes_source(Arc::new(move || {
                    notes_for_analyze
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone()
                }));
                let frames_for_notes = Arc::clone(app.state::<Arc<frames::FramesState>>().inner());
                let notes_sink: stack::run::NotesSink = Arc::new(move |notes| {
                    *run_notes
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = notes.clone();
                    analyze_state.notes_changed();
                    frames_for_notes.set_run_notes(notes);
                });
                let stack_state = stack::commands::make_state(
                    app.handle(),
                    host,
                    app.state::<stack::activity::Activity>().inner().clone(),
                    app.state::<Arc<app_state::AppState>>().inner(),
                    notes_sink,
                )
                .map_err(|error| error.0)?;
                app.manage(Arc::new(stack_state));
                let memory: Arc<dyn export_step::state::OptionsMemory> =
                    app.state::<Arc<app_state::AppState>>().inner().clone();
                let documents = Arc::clone(app.state::<Arc<Documents>>().inner());
                let data = app.path().data_dir().map_err(|error| error.to_string())?;
                app.manage(Arc::new(
                    export_step::state::ExportState::new(
                        Arc::new(export_step::state::ActiveImage(documents)),
                        Some(access),
                        stack_io::export::overlay::OverlayPresetLibrary::default_folder(&data),
                    )
                    .with_memory(memory),
                ));
                let background = background_mode();
                #[cfg(target_os = "macos")]
                if background {
                    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                }
                // The window of the config is made here, so a development run can keep it from taking the focus.
                for config in &app.config().app.windows {
                    let mut window =
                        tauri::WebviewWindowBuilder::from_config(app.handle(), config)?;
                    // The window fits the screen it opens on: the default size cut to the usable area, centered.
                    if let Some(monitor) = app.primary_monitor()? {
                        let work = work_area_of(&monitor);
                        let (width, height) = window_fit::initial_size(work, 1.0);
                        let (min_width, min_height) = window_fit::minimum_size(1.0, work);
                        window = window
                            .inner_size(width, height)
                            .min_inner_size(min_width, min_height)
                            .center();
                    }
                    // The release build is an app, not a web page: no reload, find, print or developer tools from the keyboard (Windows; the
                    // other web views have none of these keys). The window script blocks the rest (`isBrowserKey`).
                    window = window.browser_accelerator_keys(cfg!(debug_assertions));
                    if background {
                        window = window.focused(false).always_on_bottom(true);
                    }
                    window.build()?;
                }
                // Development runs only: `SIDEREA_NEXT_HELP_PAGE=guide/window` opens the help window on that page at start, to look at the
                // bundled docs without clicking through the app.
                #[cfg(debug_assertions)]
                if let Ok(page) = std::env::var("SIDEREA_NEXT_HELP_PAGE") {
                    help::window::show_page(app.handle(), &page).map_err(|error| error.0)?;
                }
                Ok(())
            }
        })
        .manage(documents)
        .manage(Arc::clone(&inbox))
        .manage(Arc::new(app_commands::Exchanges::default()))
        .manage(Arc::new(quit_gate::QuitGate::default()))
        .manage(Arc::new(help::bridge::HelpWindowState::default()))
        .on_window_event(|window, event| {
            help::window::on_window_event(window, event);
            // The close button of the main window asks like Quit does; the settings window just closes.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && window.state::<Arc<quit_gate::QuitGate>>().holds_back()
            {
                api.prevent_close();
                let _ = window.emit("quit-requested", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            frames::commands::frames_snapshot,
            frames::commands::frames_table,
            frames::commands::frames_rows,
            frames::commands::frames_urls,
            frames::commands::frames_menu,
            frames::commands::frames_session_menu,
            frames::commands::frames_edit,
            frames::commands::frames_undo,
            frames::commands::frames_redo,
            frames::commands::frames_save,
            frames::commands::frames_add,
            frames::commands::frames_cancel_import,
            frames::commands::frames_locate,
            frames::commands::frames_matrix,
            frames::commands::frames_sessions,
            frames::commands::frames_session_action,
            frames::commands::frames_library,
            frames::commands::frames_project_masters,
            frames::commands::frames_rename_master,
            frames::commands::frames_master_validity,
            frames::commands::frames_import_masters,
            frames::commands::frames_remove_master,
            frames::commands::frames_remove_library,
            frames::commands::frames_master_to_library,
            frames::commands::frames_change_library_folder,
            frames::commands::frames_folder_holds_library,
            frames::commands::frames_reveal,
            frames::commands::frames_clear_summary,
            frames::commands::frames_clear_project,
            frames::commands::frames_show_logs,
            frames::commands::frames_header,
            frames::commands::frames_preview,
            frames::commands::frames_prefetch,
            frames::commands::frames_loupe,
            frames::commands::frames_close_loupe,
            analyze::commands::analyze_status,
            analyze::commands::analyze_table,
            analyze::commands::analyze_rows,
            analyze::commands::analyze_urls,
            analyze::commands::analyze_menu,
            analyze::commands::analyze_chart,
            analyze::commands::analyze_beyond,
            analyze::commands::analyze_limit_step,
            analyze::commands::analyze_limit_drag,
            analyze::commands::analyze_exclude,
            analyze::commands::analyze_keep,
            analyze::commands::analyze_exclude_marked,
            analyze::commands::analyze_exclude_beyond,
            analyze::commands::analyze_set_reference,
            analyze::commands::analyze_start,
            analyze::commands::analyze_stop,
            analyze::commands::analyze_resume,
            analyze::commands::analyze_preview,
            analyze::commands::analyze_thumbnail,
            analyze::commands::analyze_prefetch,
            analyze::commands::analyze_loupe,
            analyze::commands::analyze_close_loupe,
            analyze::commands::analyze_leave,
            analyze::commands::analyze_stars,
            analyze::commands::analyze_field_refresh,
            analyze::commands::analyze_field,
            analyze::commands::analyze_field_retry,
            analyze::commands::analyze_field_cancel,
            analyze::commands::analyze_labels,
            analyze::commands::analyze_marker,
            stack::commands::stack_snapshot,
            stack::commands::stack_overview,
            stack::commands::stack_mosaic,
            stack::commands::stack_edit,
            stack::commands::stack_edit_mosaic,
            stack::commands::stack_solve_tile,
            stack::commands::stack_start,
            stack::commands::stack_cancel,
            stack::commands::stack_run_state,
            stack::commands::stack_run_details,
            stack::commands::stack_save_rejection_map,
            stack::commands::stack_clear_cache,
            stack::commands::stack_variants,
            stack::commands::stack_variants_edit,
            stack::commands::stack_try_variant,
            stack::commands::stack_attention_clear,
            stack::commands::stack_variant_tag,
            stack::commands::stack_use_variant,
            stack::commands::stack_discard_other_variants,
            stack::commands::stack_results_run,
            stack::commands::stack_results_delete,
            stack::commands::stack_monitor_sample,
            stack::commands::stack_guard,
            stack::commands::stack_stop_for_quit,
            stack::commands::queue_state,
            stack::commands::queue_add,
            stack::commands::queue_add_open_project,
            stack::commands::queue_remove,
            stack::commands::queue_clear_finished,
            stack::commands::queue_start,
            stack::commands::queue_stop_after_current,
            stack::commands::queue_cancel_all,
            stack::commands::queue_cancel,
            export_step::commands::export_options,
            export_step::commands::export_set_options,
            export_step::commands::export_preset_options,
            export_step::commands::export_change_format,
            export_step::commands::export_overview,
            export_step::commands::export_plan,
            export_step::commands::export_write,
            export_step::commands::export_preview,
            export_step::commands::export_overlay_layout,
            export_step::commands::export_overlay,
            export_step::commands::export_overlay_enabled,
            export_step::commands::export_overlay_set,
            export_step::commands::export_logo_block,
            export_step::commands::export_preset,
            export_step::commands::export_report_overview,
            export_step::commands::export_report_write,
            app_commands::home_folder,
            app_commands::compute_cores,
            app_commands::about_credits,
            app_commands::unsaved_windows,
            app_commands::set_system_language,
            app_commands::settings_get,
            app_commands::settings_set,
            app_commands::settings_open,
            help::window::help_open,
            help::window::help_action,
            help::window::help_window_state,
            app_commands::recent_projects,
            app_commands::forget_recent_project,
            app_commands::project_current,
            app_commands::project_new,
            app_commands::project_open,
            app_commands::project_save_as,
            app_commands::project_close,
            app_commands::project_restore,
            app_commands::project_save,
            app_commands::edit_project_open,
            app_commands::edit_project_save,
            app_commands::snapshot_plan,
            app_commands::snapshot_exists,
            app_commands::snapshot_save,
            app_commands::graxpert_status,
            app_commands::graxpert_send,
            app_commands::graxpert_cancel,
            app_commands::viewer_available,
            app_commands::viewer_send,
            app_commands::whats_new_release,
            set_menu,
            take_opened_paths,
            quit_app,
            set_minimum_size,
            open_path,
            open_raw_sensor_path,
            render_view,
            render_view_before,
            pixel_at,
            readable_extensions,
            raw_sensor_extensions,
            modules,
            session_state,
            start_preview,
            cancel_preview,
            apply_module,
            undo,
            redo,
            jump_to,
            set_shows_before,
            set_auto_stretch,
            set_linked_channels,
            histogram,
            current_image_size,
            stretch_extremes,
            stretch_clipping,
            stretch_histogram,
            stretch_curve,
            begin_stroke,
            extend_stroke,
            end_stroke,
            fill_mask,
            clear_mask,
            undo_paint,
            redo_paint,
            copyable_steps,
            copy_steps,
            clipboard_len,
            paste_steps,
            file_header,
            import_spectral_curve,
            auto_curve_pivot,
            usage,
            export_image,
            canvas_state,
            set_canvas_size,
            activate_window,
            close_window,
            move_window,
            set_window_frame,
            nudge_window,
            toggle_roll_up,
            toggle_maximize,
            minimize_window,
            restore_window,
            tile_windows,
            cascade_windows,
            activate_neighbour,
            add_desktop,
            select_desktop,
            remove_desktop,
            rename_desktop,
            move_window_to_desktop,
            move_window_to_new_desktop,
            classify_drop,
            save_session,
            open_session,
            compare_form,
            compare_set,
            compare_link,
            compare_unlink,
            compare_leave,
            compare_groups,
            blink_start,
            blink_tick,
            blink_toggle,
            blink_set_interval,
            blink_step,
            blink_stop,
            split_layout,
            split_dragged,
            split_moved,
            split_keep_visible,
            split_start,
            bench_file,
            bench_out,
            bench_log,
            bench_sleep,
            bench_exit
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Tauri application");
    app.run(move |handle, event| on_run_event(handle, &event, &inbox));
}

/// A double click or "Open With" in the Finder: a file that arrives while the window is loading waits in the inbox, one that arrives later
/// goes straight to the window as the event `open-paths`.
fn on_run_event(handle: &AppHandle, event: &RunEvent, inbox: &OpenInbox) {
    #[cfg(target_os = "macos")]
    if let RunEvent::Opened { urls } = event {
        let ready = inbox.push(open_inbox::paths_of_urls(urls));
        if !ready.is_empty() {
            let _ = handle.emit("open-paths", ready);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (handle, inbox);
    // The last window is gone or the system asks to end the app (`code` is `None`); the window decides first. On the Mac, Quit in the Dock and
    // logging out do not come through here: they end the app at once, because tao has no `applicationShouldTerminate`.
    if let RunEvent::ExitRequested {
        api, code: None, ..
    } = event
        && handle.state::<Arc<quit_gate::QuitGate>>().holds_back()
    {
        api.prevent_exit();
        let _ = handle.emit("quit-requested", ());
    }
    // The app ends; Quit in the Dock and logging out get here without the window's question, so the frame changes are saved unasked.
    if let RunEvent::Exit = event {
        quit_gate::save_frames_on_unasked_exit(
            &handle.state::<Arc<quit_gate::QuitGate>>(),
            &handle.state::<Arc<frames::FramesState>>(),
        );
    }
}
