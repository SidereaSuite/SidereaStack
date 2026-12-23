//! The commands of the Analyze step (SIDEREA-259). Thin on purpose: each follows the app's open project into the Frames step's store
//! (the one place that holds the project), calls `AnalyzeState` and returns what the window draws. Work that reads files runs off the
//! window's thread (`blocking`); the pictures come as raw bytes like the Frames step's.

use std::path::PathBuf;
use std::sync::Arc;

use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State};

use super::chart::{ChartDto, ChartRequest};
use super::field::FieldDto;
use super::state::{AnalyzeEvent, AnalyzeState, Edited, MenuDto, Sink, StarsDto, StatusDto};
use super::table::{AnalyzeRequest, RowDto, TableDto};
use crate::app_state::AppState;
use crate::frames::FramesState;
use crate::frames::preview::LoupeRequest;
use crate::{CommandResult, blocking};

type App<'a> = State<'a, Arc<AppState>>;
type Analyze<'a> = State<'a, Arc<AnalyzeState>>;
type Frames<'a> = State<'a, Arc<FramesState>>;

/// The name of the event the analysis tells the window its progress with.
pub const EVENT: &str = "analyze-event";

fn sink_of(app: &AppHandle) -> Sink {
    let app = app.clone();
    Arc::new(move |event: AnalyzeEvent| {
        let _ = app.emit(EVENT, event);
    })
}

/// Makes the state follow the app's project, then runs `work`.
macro_rules! with_state {
    ($app:ident, $frames:ident, $analyze:ident, |$state:ident| $body:expr) => {{
        let $state = Arc::clone($analyze.inner());
        let app_state = Arc::clone($app.inner());
        let frames_state = Arc::clone($frames.inner());
        blocking(move || {
            frames_state.follow(app_state.project_folder().as_deref())?;
            $body
        })
        .await
    }};
}

#[tauri::command]
pub(crate) async fn analyze_status(
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<StatusDto> {
    with_state!(app, frames, analyze, |state| Ok(state.status()))
}

#[tauri::command]
pub(crate) async fn analyze_table(
    request: AnalyzeRequest,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<TableDto> {
    with_state!(app, frames, analyze, |state| state.table(&request))
}

#[tauri::command]
pub(crate) async fn analyze_rows(
    request: AnalyzeRequest,
    start: usize,
    end: usize,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Vec<RowDto>> {
    with_state!(app, frames, analyze, |state| state
        .rows(&request, start, end))
}

#[tauri::command]
pub(crate) async fn analyze_urls(
    request: AnalyzeRequest,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Vec<String>> {
    with_state!(app, frames, analyze, |state| state.urls(&request))
}

#[tauri::command]
pub(crate) async fn analyze_menu(
    urls: Vec<String>,
    request: AnalyzeRequest,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<MenuDto> {
    with_state!(app, frames, analyze, |state| state.menu(&urls, &request))
}

#[tauri::command]
pub(crate) async fn analyze_chart(
    request: AnalyzeRequest,
    chart: ChartRequest,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<ChartDto> {
    with_state!(app, frames, analyze, |state| state.chart(&request, &chart))
}

/// The frames beyond the limit line that are still in the stack.
#[tauri::command]
pub(crate) async fn analyze_beyond(
    request: AnalyzeRequest,
    metric: String,
    limit: f64,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Vec<String>> {
    with_state!(app, frames, analyze, |state| state
        .beyond_limit(&request, &metric, limit))
}

/// The limit after one step of the handle's keys.
#[tauri::command]
pub(crate) async fn analyze_limit_step(
    request: AnalyzeRequest,
    metric: String,
    current: Option<f64>,
    increase: bool,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Option<f64>> {
    with_state!(app, frames, analyze, |state| state
        .stepped_limit(&request, &metric, current, increase))
}

/// The limit a drag of the handle sets: `value` under the pointer, its distance from the plot's worse edge in points.
#[tauri::command]
pub(crate) fn analyze_limit_drag(
    metric: String,
    value: Option<f64>,
    distance: f64,
) -> CommandResult<Option<f64>> {
    let metric = super::chart::metric_of(&metric)
        .ok_or_else(|| crate::CommandError(format!("Unknown metric: {metric}")))?;
    Ok(super::chart::dragged(metric, value, distance))
}

// MARK: Edits

#[tauri::command]
pub(crate) async fn analyze_exclude(
    urls: Vec<String>,
    excluded: bool,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Edited> {
    with_state!(app, frames, analyze, |state| state
        .set_excluded(&urls, excluded))
}

#[tauri::command]
pub(crate) async fn analyze_keep(
    urls: Vec<String>,
    kept: bool,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Edited> {
    with_state!(app, frames, analyze, |state| state.set_kept(&urls, kept))
}

#[tauri::command]
pub(crate) async fn analyze_exclude_marked(
    request: AnalyzeRequest,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Edited> {
    with_state!(app, frames, analyze, |state| state.exclude_marked(&request))
}

/// Leaves the frames beyond the limit line out of the stack; the window takes the line away.
#[tauri::command]
pub(crate) async fn analyze_exclude_beyond(
    request: AnalyzeRequest,
    metric: String,
    limit: f64,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<Edited> {
    with_state!(app, frames, analyze, |state| {
        let urls = state.beyond_limit(&request, &metric, limit)?;
        state.set_excluded(&urls, true)
    })
}

#[tauri::command]
pub(crate) async fn analyze_set_reference(
    url: Option<String>,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<()> {
    with_state!(app, frames, analyze, |state| state
        .set_reference(url.as_deref()))
}

// MARK: The analysis

/// Measures the lights that have no stored measurement (the step calls it when it opens and when lights come in).
#[tauri::command]
pub(crate) async fn analyze_start(
    app_handle: AppHandle,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<()> {
    let sink = sink_of(&app_handle);
    with_state!(app, frames, analyze, |state| {
        state.analyze_missing(&sink);
        Ok(())
    })
}

#[tauri::command]
pub(crate) fn analyze_stop(app_handle: AppHandle, analyze: Analyze<'_>) {
    analyze.stop(&sink_of(&app_handle));
}

#[tauri::command]
pub(crate) async fn analyze_resume(
    app_handle: AppHandle,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<()> {
    let sink = sink_of(&app_handle);
    with_state!(app, frames, analyze, |state| {
        state.resume(&sink);
        Ok(())
    })
}

// MARK: Pictures

fn bytes_of(picture: crate::frames::preview::Picture) -> Response {
    Response::new(picture.into_bytes())
}

/// The preview picture of a frame: four 32-bit numbers (size of the picture, size of the frame), then RGBA.
#[tauri::command]
pub(crate) async fn analyze_preview(
    url: String,
    shared_stretch: bool,
    analyze: Analyze<'_>,
) -> CommandResult<Response> {
    let state = Arc::clone(analyze.inner());
    let picture = blocking(move || state.preview(&url, shared_stretch)).await?;
    Ok(bytes_of(picture))
}

/// The thumbnail of a frame for the table; the same header and RGBA.
#[tauri::command]
pub(crate) async fn analyze_thumbnail(
    url: String,
    analyze: Analyze<'_>,
) -> CommandResult<Response> {
    let state = Arc::clone(analyze.inner());
    let picture = blocking(move || state.thumbnail(&url)).await?;
    Ok(Response::new(
        picture
            .header
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .chain(picture.rgba.iter().copied())
            .collect::<Vec<u8>>(),
    ))
}

/// Reads frames ahead so stepping and playback find them.
#[tauri::command]
pub(crate) async fn analyze_prefetch(urls: Vec<String>, analyze: Analyze<'_>) -> CommandResult<()> {
    let state = Arc::clone(analyze.inner());
    let paths: Vec<PathBuf> = urls.into_iter().map(PathBuf::from).collect();
    blocking(move || {
        state.previews().prefetch(&paths);
        Ok(())
    })
    .await
}

/// The loupe crop: eight 32-bit numbers (crop size, origin and size of the region, size of the frame), then RGBA.
#[tauri::command]
pub(crate) async fn analyze_loupe(
    request: LoupeRequest,
    shared_stretch: bool,
    analyze: Analyze<'_>,
) -> CommandResult<Response> {
    let state = Arc::clone(analyze.inner());
    let picture = blocking(move || state.loupe(&request, shared_stretch)).await?;
    Ok(bytes_of(picture))
}

#[tauri::command]
pub(crate) fn analyze_close_loupe(analyze: Analyze<'_>) {
    analyze.previews().close_loupe();
}

/// The step is left: the big previews and the loupe go, the thumbnails stay and the analysis goes on.
#[tauri::command]
pub(crate) fn analyze_leave(analyze: Analyze<'_>) {
    analyze.previews().close_loupe();
    analyze.previews().forget_previews();
}

#[tauri::command]
pub(crate) async fn analyze_stars(
    url: String,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<StarsDto> {
    with_state!(app, frames, analyze, |state| state.stars(&url))
}

// MARK: The reference frame's field

#[tauri::command]
pub(crate) async fn analyze_field_refresh(
    app_handle: AppHandle,
    app: App<'_>,
    frames: Frames<'_>,
    analyze: Analyze<'_>,
) -> CommandResult<FieldDto> {
    let sink = sink_of(&app_handle);
    with_state!(app, frames, analyze, |state| {
        state.refresh_field(&sink);
        Ok(state.field())
    })
}

#[tauri::command]
pub(crate) fn analyze_field(analyze: Analyze<'_>) -> FieldDto {
    analyze.field()
}

#[tauri::command]
pub(crate) fn analyze_field_retry(
    focal_length: Option<f64>,
    pixel_size: Option<f64>,
    app_handle: AppHandle,
    analyze: Analyze<'_>,
) {
    analyze.retry_field(focal_length, pixel_size, &sink_of(&app_handle));
}

#[tauri::command]
pub(crate) fn analyze_field_cancel(analyze: Analyze<'_>) {
    analyze.cancel_field();
}

/// Where the labels of the objects go for the size the preview has now.
#[tauri::command]
pub(crate) fn analyze_labels(
    scale: f64,
    width: f64,
    height: f64,
    highlighted: Option<String>,
    analyze: Analyze<'_>,
) -> Vec<super::field::PlacedDto> {
    analyze.labels(scale, width, height, highlighted.as_deref())
}

/// Where a marker of the image content is, as a fraction across and down the reference frame.
#[tauri::command]
pub(crate) fn analyze_marker(id: String, analyze: Analyze<'_>) -> Option<(f64, f64)> {
    analyze.marker_position(&id)
}

/// What the state needs from the app to start: the folder of the catalogs.
pub fn make_state(
    app: &AppHandle,
    access: Arc<dyn super::access::ProjectAccess>,
    activity: crate::stack::activity::Activity,
) -> AnalyzeState {
    AnalyzeState::new(access, activity, crate::catalogs::catalog_directory(app))
}
