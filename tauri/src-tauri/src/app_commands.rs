//! The commands of SIDEREA-250 that the window script calls: settings, the start dialog (recent projects, new and open project), edit
//! projects, snapshots, GraXpert, the hand-over to Siderea Viewer and "What's new". The work is in the modules next to this one
//! (`app_state`, `settings`, `graxpert`, `snapshot`, `viewer_handoff`) and in `stack-session`; this only joins them to Tauri.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use stack_session::{CancelToken, ExternalToolHandoff, whats_new};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::app_state::{AppState, ProjectInfo, RecentEntryDto, SavedWorkspace};
use crate::documents::{Documents, OpenedDto, RestoredDto, SavedViewDto, id_text, parse_id};
use crate::l10n::{tr, trf};
use crate::settings::Settings;
use crate::snapshot::SnapshotPlan;
use crate::workspace::{WorkspaceError, WorkspaceResult};
use crate::{CommandError, CommandResult, blocking, graxpert, viewer_handoff};

type App<'a> = State<'a, Arc<AppState>>;
type Docs<'a> = State<'a, Arc<Documents>>;

/// The label of the settings window.
pub const SETTINGS_WINDOW: &str = "settings";

/// The exchanges with GraXpert that wait for a result, by the window whose image was sent.
#[derive(Default)]
pub struct Exchanges(Mutex<HashMap<String, Arc<CancelToken>>>);

fn home() -> PathBuf {
    graxpert::Environment::from_process().home
}

/// The cores of this machine: the largest number the "Compute threads" setting offers.
#[tauri::command]
pub fn compute_cores() -> usize {
    stack_core::threads::available()
}

/// The credits of the sky catalogs the app ships, one source per line, for the About window (SIDEREA-271). The attribution is part of the
/// licence of several catalogs (OpenNGC: CC BY-SA 4.0). German for `de`, English for every other language.
#[tauri::command]
pub fn about_credits(language: &str) -> &'static str {
    stack_astrometry::credits(language)
}

/// The home folder, so the window can write `~` in the paths of the start dialog.
#[tauri::command]
pub fn home_folder() -> String {
    home().to_string_lossy().into_owned()
}

/// The windows whose image has edits that no export, edit project or session holds. The window asks before it discards them.
#[tauri::command]
pub fn unsaved_windows(documents: Docs<'_>) -> Vec<String> {
    documents
        .unsaved_windows()
        .into_iter()
        .map(id_text)
        .collect()
}

// MARK: Settings

#[tauri::command]
pub fn settings_get(state: App<'_>) -> Settings {
    state.settings()
}

/// Saves the settings, hands the ones the image windows read to them, and tells every window (the main window applies them at once).
/// The language of the core and the title of the settings window follow before the event goes out.
#[tauri::command]
pub fn settings_set(
    value: Value,
    app: AppHandle,
    state: App<'_>,
    documents: Docs<'_>,
) -> CommandResult<Settings> {
    let settings = state.set_settings(&value)?;
    // The image windows read how a new image starts and the size of the live preview from the settings (SIDEREA-268).
    documents.apply_settings(&settings);
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.set_title(&tr("Settings"));
    }
    crate::help::window::update_title(&app);
    let _ = app.emit("settings-changed", &settings);
    Ok(settings)
}

/// The window tells the language of the system (`navigator.languages`, `pickLanguage`); the core follows it when the setting is
/// "System". Answers the language the interface is in now, `en` or `de`.
#[tauri::command]
pub fn set_system_language(code: String, app: AppHandle, state: App<'_>) -> &'static str {
    let language = state.set_system_language(&code);
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.set_title(&tr("Settings"));
    }
    crate::help::window::update_title(&app);
    language.code()
}

/// Opens the settings window, or brings the open one forward. A development run in the background mode keeps it from taking the focus.
#[tauri::command]
pub fn settings_open(app: AppHandle) -> CommandResult<()> {
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        if !crate::background_mode() {
            window.set_focus()?;
        }
        return Ok(());
    }
    let mut builder = WebviewWindowBuilder::new(
        &app,
        SETTINGS_WINDOW,
        WebviewUrl::App("index.html#/settings".into()),
    )
    .title(tr("Settings"))
    .inner_size(640.0, 620.0)
    .min_inner_size(520.0, 420.0)
    .browser_accelerator_keys(cfg!(debug_assertions));
    if crate::background_mode() {
        builder = builder.focused(false).always_on_bottom(true);
    }
    builder.build()?;
    Ok(())
}

// MARK: Start dialog and projects

#[tauri::command]
pub fn recent_projects(state: App<'_>) -> Vec<RecentEntryDto> {
    state.recent_projects()
}

#[tauri::command]
pub fn forget_recent_project(path: String, state: App<'_>) {
    state.forget_recent(&path);
}

#[tauri::command]
pub fn project_current(state: App<'_>) -> Option<ProjectInfo> {
    state.project()
}

#[tauri::command]
pub fn project_new(folder: String, name: String, state: App<'_>) -> CommandResult<ProjectInfo> {
    Ok(state.new_project(&PathBuf::from(folder), &name)?)
}

#[tauri::command]
pub fn project_open(
    folder: String,
    state: App<'_>,
    stack: State<'_, Arc<crate::stack::state::StackState>>,
) -> CommandResult<ProjectInfo> {
    let folder = PathBuf::from(folder);
    // The queue changes the project's files while it stacks it (SIDEREA-259).
    if let Some(reason) = stack.queue().refusal_for_opening(&folder) {
        return Err(crate::CommandError(reason));
    }
    Ok(state.open_project(&folder)?)
}

/// Save Project As… (SIDEREA-273): copies the open project into the new folder and makes the copy the open one. The windows are saved
/// beforehand, so the copy brings them back. The copy can hold gigabytes, so it does not run on the command thread.
#[tauri::command]
pub async fn project_save_as(folder: String, state: App<'_>) -> CommandResult<ProjectInfo> {
    let state = Arc::clone(state.inner());
    blocking(move || state.save_project_as(&PathBuf::from(folder))).await
}

#[tauri::command]
pub fn project_close(state: App<'_>) {
    state.close_project();
}

/// Opens the windows the project had when it was last saved; `null` when it saved none.
#[tauri::command]
pub async fn project_restore(
    state: App<'_>,
    documents: Docs<'_>,
) -> CommandResult<Option<RestoredDto>> {
    let (state, documents) = (Arc::clone(state.inner()), Arc::clone(documents.inner()));
    blocking(move || state.restore_workspace(&documents)).await
}

/// Saves the windows of the open project; `automatic` is the save a moment after a change.
#[tauri::command]
pub async fn project_save(
    automatic: bool,
    views: Vec<SavedViewDto>,
    active_step: String,
    state: App<'_>,
    documents: Docs<'_>,
) -> CommandResult<SavedWorkspace> {
    let (state, documents) = (Arc::clone(state.inner()), Arc::clone(documents.inner()));
    blocking(move || state.save_workspace(&documents, automatic, &views, &active_step)).await
}

// MARK: Edit projects and snapshots

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditOpenedDto {
    pub opened: OpenedDto,
    /// Why not every step replayed; the window opened with the steps before it.
    pub failure: Option<String>,
}

#[tauri::command]
pub async fn edit_project_open(
    path: String,
    state: App<'_>,
    documents: Docs<'_>,
) -> CommandResult<EditOpenedDto> {
    let folder = state.project_folder();
    let documents = Arc::clone(documents.inner());
    blocking(move || {
        let (opened, failure) =
            documents.open_edit_project(&PathBuf::from(path), folder.as_deref())?;
        Ok(EditOpenedDto { opened, failure })
    })
    .await
}

#[tauri::command]
pub async fn edit_project_save(
    id: String,
    path: String,
    state: App<'_>,
    documents: Docs<'_>,
) -> CommandResult<()> {
    let folder = state.project_folder();
    let documents = Arc::clone(documents.inner());
    blocking(move || {
        documents.save_edit_project(parse_id(&id)?, &PathBuf::from(path), folder.as_deref())
    })
    .await
}

#[tauri::command]
pub fn snapshot_plan(
    id: String,
    state: App<'_>,
    documents: Docs<'_>,
) -> CommandResult<SnapshotPlan> {
    let fallback = home().join("Documents");
    Ok(documents.snapshot_plan(parse_id(&id)?, state.project_folder().as_deref(), &fallback)?)
}

/// Whether a copy with this name is in the folder already (the dialog warns).
#[tauri::command]
pub fn snapshot_exists(directory: String, name: String, file_extension: String) -> bool {
    crate::snapshot::target(Path::new(&directory), &name, &file_extension)
        .is_ok_and(|target| target.exists())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSavedDto {
    pub path: String,
    pub opened: Option<OpenedDto>,
}

#[tauri::command]
pub async fn snapshot_save(
    id: String,
    directory: String,
    name: String,
    open_after: bool,
    documents: Docs<'_>,
) -> CommandResult<SnapshotSavedDto> {
    let documents = Arc::clone(documents.inner());
    blocking(move || {
        let (path, opened) = documents.save_snapshot(
            parse_id(&id)?,
            &PathBuf::from(directory),
            &name,
            open_after,
        )?;
        Ok(SnapshotSavedDto {
            path: path.to_string_lossy().into_owned(),
            opened,
        })
    })
    .await
}

// MARK: GraXpert

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraxpertStatusDto {
    pub path: Option<String>,
    pub download_url: &'static str,
}

#[tauri::command]
pub fn graxpert_status(state: App<'_>) -> GraxpertStatusDto {
    let located = graxpert::locate(
        graxpert::Os::current(),
        state.settings().graxpert_path.as_deref(),
        &graxpert::Environment::from_process(),
        &graxpert::RealFiles,
    );
    GraxpertStatusDto {
        path: located.map(|found| found.0.to_string_lossy().into_owned()),
        download_url: graxpert::DOWNLOAD_URL,
    }
}

/// What the window learns when GraXpert has answered.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GraxpertResultDto {
    /// The window whose image was sent.
    id: String,
    /// The result in a window of its own; `null` when it could not be taken over.
    opened: Option<OpenedDto>,
    error: Option<String>,
}

/// Sends the image of a window to GraXpert: writes it into the exchange folder, starts the program with the file as its first argument
/// and waits in the background for the result, which opens in a window of its own (event `graxpert-result`). The image of the window
/// stays as it is.
#[tauri::command]
pub async fn graxpert_send(
    id: String,
    app: AppHandle,
    state: App<'_>,
    documents: Docs<'_>,
    exchanges: State<'_, Arc<Exchanges>>,
) -> CommandResult<()> {
    let window = parse_id(&id)?;
    let located = graxpert::locate(
        graxpert::Os::current(),
        state.settings().graxpert_path.as_deref(),
        &graxpert::Environment::from_process(),
        &graxpert::RealFiles,
    )
    .ok_or_else(|| CommandError(tr("GraXpert was not found.")))?;
    let folder = graxpert::exchange_folder(
        state.settings().graxpert_exchange_folder.as_deref(),
        state.project_folder().as_deref(),
        &std::env::temp_dir(),
    );
    let workspace = documents.workspace(window)?;
    let original = workspace
        .session()
        .current_image()
        .ok_or_else(|| CommandError(tr("No image open.")))?;
    let name = workspace
        .path()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "image".to_owned());
    let handoff = ExternalToolHandoff::graxpert(folder);
    let (sent, plan) = {
        let original = Arc::clone(&original);
        let located = located.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let sent = handoff.send(&original, &name).map_err(|error| {
                WorkspaceError(trf(
                    "The image could not be written for GraXpert: %@",
                    &[&error],
                ))
            })?;
            let plan = graxpert::launch_plan(graxpert::Os::current(), &located, &sent);
            Ok::<_, WorkspaceError>((sent, plan))
        })
        .await
        .map_err(|error| CommandError(error.to_string()))??
    };
    graxpert::Launcher::launch(&graxpert::ProcessLauncher, &plan)
        .map_err(|error| CommandError(trf("GraXpert could not be started: %@", &[&error])))?;

    // One wait per window: a second send replaces the first.
    let token = CancelToken::new();
    if let Some(older) = exchanges
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.clone(), Arc::clone(&token))
    {
        older.cancel();
    }
    let documents = Arc::clone(documents.inner());
    let folder = sent.parent().map(Path::to_path_buf).unwrap_or_default();
    std::thread::spawn(move || {
        let handoff = ExternalToolHandoff::graxpert(folder);
        let Some(result) = handoff.wait_for_result(&sent, Duration::from_secs(1), &token) else {
            return;
        };
        // GraXpert writes its result as FITS or TIFF (whatever the user set), so the windows' own registry reads it.
        let outcome = handoff
            .adopt(&result, &original, documents.formats())
            .map_err(|error| error.to_string())
            .and_then(|image| {
                let title = result
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "GraXpert".to_owned());
                documents.open_image(image, &title).map_err(|error| error.0)
            });
        let payload = match outcome {
            Ok(opened) => GraxpertResultDto {
                id: id_text(window),
                opened: Some(opened),
                error: None,
            },
            Err(error) => GraxpertResultDto {
                id: id_text(window),
                opened: None,
                error: Some(error),
            },
        };
        if let Ok(payload) = serde_json::to_value(&payload) {
            let _ = app.emit("graxpert-result", payload);
        }
    });
    Ok(())
}

/// Stops waiting for the result of a window.
#[tauri::command]
pub fn graxpert_cancel(id: String, exchanges: State<'_, Arc<Exchanges>>) {
    if let Some(token) = exchanges
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&id)
    {
        token.cancel();
    }
}

// MARK: Siderea Viewer

/// Whether the hand-over to Siderea Viewer exists here (Mac only) and iCloud Drive can be found.
#[tauri::command]
pub fn viewer_available() -> bool {
    viewer_handoff::is_available() && viewer_handoff::icloud_folder(&home()).is_some()
}

/// Sends the image of a window to Siderea Viewer through iCloud Drive: it appears there as the current state of the project.
#[tauri::command]
pub async fn viewer_send(id: String, state: App<'_>, documents: Docs<'_>) -> CommandResult<()> {
    if !viewer_handoff::is_available() {
        return Err(CommandError(tr(
            "Siderea Viewer is only available on the Mac.",
        )));
    }
    let root = viewer_handoff::icloud_folder(&home())
        .ok_or_else(|| CommandError(tr("iCloud Drive was not found on this Mac.")))?;
    let workspace = documents.workspace(parse_id(&id)?)?;
    let project = state
        .project()
        .map_or_else(|| "Siderea".to_owned(), |project| project.name);
    let title = workspace
        .path()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| project.clone());
    blocking(move || {
        let jpeg = workspace.share_jpeg()?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0));
        viewer_handoff::update_current(
            &root,
            &viewer_handoff::Input {
                project_name: &project,
                title: &title,
            },
            &jpeg,
            now,
        )
        .map(drop)
        .map_err(|error| WorkspaceError(error.to_string()))
    })
    .await
}

// MARK: What's new

const WHATS_NEW_EN: &str = include_str!("../../../docs/whats-new.md");
const WHATS_NEW_DE: &str = include_str!("../../../docs/de/whats-new.md");
/// The entries the start dialog lists.
const WHATS_NEW_LIMIT: usize = 6;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhatsNewDto {
    pub version: String,
    pub date: String,
    pub entries: Vec<WhatsNewEntryDto>,
}

#[derive(Serialize)]
pub struct WhatsNewEntryDto {
    pub title: String,
    pub summary: String,
}

/// The highlights of this version for the start dialog, in the language of the settings (the system language when it says so).
#[tauri::command]
pub fn whats_new_release(language: Option<String>) -> Option<WhatsNewDto> {
    let markdown = if language.as_deref() == Some("de") {
        WHATS_NEW_DE
    } else {
        WHATS_NEW_EN
    };
    let release = whats_new::release(
        markdown,
        env!("CARGO_PKG_VERSION"),
        cfg!(windows),
        WHATS_NEW_LIMIT,
    )?;
    Some(WhatsNewDto {
        version: release.version,
        date: release.date,
        entries: release
            .entries
            .into_iter()
            .map(|entry| WhatsNewEntryDto {
                title: entry.title,
                summary: entry.summary,
            })
            .collect(),
    })
}

/// The state of the app: the config folder is the one the platform gives the app. On a Mac the Swift app's preferences are taken over on
/// the first start.
pub fn make_state(app: &AppHandle) -> WorkspaceResult<AppState> {
    let folder = app
        .path()
        .app_config_dir()
        .map_err(|error| WorkspaceError(error.to_string()))?;
    let swift = if cfg!(target_os = "macos") {
        crate::swift_import::candidate_paths(&home())
    } else {
        Vec::new()
    };
    Ok(AppState::new(&folder, &swift).with_time_zone(crate::frames::zone::system_zone()))
}

#[cfg(test)]
mod tests {
    use super::about_credits;

    #[test]
    fn about_credits_name_the_same_sources_in_both_languages() {
        let (en, de) = (about_credits("en"), about_credits("de"));
        assert_eq!(en.lines().count(), de.lines().count());
        for source in [
            "Tycho-2",
            "OpenNGC",
            "CC BY-SA 4.0",
            "IAU",
            "Delporte",
            "Casagrande",
        ] {
            assert!(en.contains(source), "English credits miss {source}");
            assert!(de.contains(source), "German credits miss {source}");
        }
        assert!(de.contains("Sternpositionen") && !en.contains("Sternpositionen"));
        // A language the app does not have gets the English text.
        assert_eq!(about_credits("fr"), en);
    }
}
