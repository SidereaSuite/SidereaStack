//! The commands of the Export step (SIDEREA-259). Thin: they call `ExportState` and the report functions; the picture of the preview
//! comes as raw bytes like the other steps' pictures.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use tauri::State;
use tauri::ipc::Response;

use super::report::{self, LevelDto, ReportOverview, WrittenReport};
use super::state::{
    Conflict, ExportState, LayoutDto, OptionsDto, OverlayDto, OverviewDto, PlanDto, Written,
};
use crate::app_state::AppState;
use crate::{CommandResult, blocking};

type Export<'a> = State<'a, Arc<ExportState>>;
type App<'a> = State<'a, Arc<AppState>>;

#[tauri::command]
pub(crate) fn export_options(export: Export<'_>) -> OptionsDto {
    export.options()
}

#[tauri::command]
pub(crate) fn export_set_options(options: OptionsDto, export: Export<'_>) {
    export.set_options(options);
}

/// The options of a preset (`share`, `archive`, `print`).
#[tauri::command]
pub(crate) fn export_preset_options(name: String) -> Option<OptionsDto> {
    OptionsDto::of_preset(&name)
}

/// The options in another format (the stretch follows the new format's default only while it was the old one's).
#[tauri::command]
pub(crate) fn export_change_format(
    options: OptionsDto,
    format: super::state::FormatDto,
) -> OptionsDto {
    options.changing_format(format)
}

#[tauri::command]
pub(crate) async fn export_overview(
    options: OptionsDto,
    export: Export<'_>,
) -> CommandResult<OverviewDto> {
    let state = Arc::clone(export.inner());
    blocking(move || Ok(state.overview(&options))).await
}

#[tauri::command]
pub(crate) async fn export_plan(
    options: OptionsDto,
    name: String,
    folder: String,
    export: Export<'_>,
) -> CommandResult<PlanDto> {
    let state = Arc::clone(export.inner());
    blocking(move || Ok(state.plan(&options, &name, &PathBuf::from(folder), false))).await
}

/// Writes the file. `conflict` is the answer to the question before a file is replaced; without it an existing file is left alone and
/// the answer says `exists`.
#[tauri::command]
pub(crate) async fn export_write(
    options: OptionsDto,
    name: String,
    folder: String,
    conflict: Option<Conflict>,
    export: Export<'_>,
) -> CommandResult<Written> {
    let state = Arc::clone(export.inner());
    blocking(move || state.write(&options, &name, &PathBuf::from(folder), conflict)).await
}

/// The preview picture: two 32-bit numbers (width, height), then RGBA.
#[tauri::command]
pub(crate) async fn export_preview(
    options: OptionsDto,
    export: Export<'_>,
) -> CommandResult<Response> {
    let state = Arc::clone(export.inner());
    let picture = blocking(move || state.preview(&options)).await?;
    Ok(Response::new(picture.into_bytes()))
}

/// Where the blocks of the overlay lie on the picture the last preview drew (none without an overlay).
#[tauri::command]
pub(crate) fn export_overlay_layout(export: Export<'_>) -> Option<LayoutDto> {
    export.layout()
}

// MARK: Overlay

#[tauri::command]
pub(crate) async fn export_overlay(export: Export<'_>) -> CommandResult<OverlayDto> {
    let state = Arc::clone(export.inner());
    blocking(move || Ok(state.overlay())).await
}

#[tauri::command]
pub(crate) async fn export_overlay_enabled(
    enabled: bool,
    export: Export<'_>,
) -> CommandResult<OverlayDto> {
    let state = Arc::clone(export.inner());
    blocking(move || {
        state.set_overlay_enabled(enabled);
        Ok(state.overlay())
    })
    .await
}

#[tauri::command]
pub(crate) async fn export_overlay_set(
    overlay: Value,
    export: Export<'_>,
) -> CommandResult<OverlayDto> {
    let state = Arc::clone(export.inner());
    blocking(move || {
        state.set_overlay(overlay)?;
        Ok(state.overlay())
    })
    .await
}

/// A logo block from a picture file, to add to the window's copy of the overlay.
#[tauri::command]
pub(crate) async fn export_logo_block(path: String, export: Export<'_>) -> CommandResult<Value> {
    let state = Arc::clone(export.inner());
    blocking(move || state.logo_block(&PathBuf::from(path))).await
}

/// One action on the presets: `apply`, `detach`, `save` (name), `update`, `rename` (id, name), `delete` (id), `duplicate` (id),
/// `import` (path), `export` (id, path).
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(crate) enum PresetAction {
    Apply { id: String },
    Detach,
    Save { name: String },
    Update,
    Rename { id: String, name: String },
    Delete { id: String },
    Duplicate { id: String },
    Import { path: String },
    Export { id: String, path: String },
}

#[tauri::command]
pub(crate) async fn export_preset(
    action: PresetAction,
    export: Export<'_>,
) -> CommandResult<OverlayDto> {
    let state = Arc::clone(export.inner());
    blocking(move || {
        match action {
            PresetAction::Apply { id } => state.apply_preset(&id)?,
            PresetAction::Detach => state.detach_preset(),
            PresetAction::Save { name } => state.save_preset(&name)?,
            PresetAction::Update => state.update_preset()?,
            PresetAction::Rename { id, name } => state.rename_preset(&id, &name)?,
            PresetAction::Delete { id } => state.delete_preset(&id)?,
            PresetAction::Duplicate { id } => state.duplicate_preset(&id)?,
            PresetAction::Import { path } => state.import_preset(&PathBuf::from(path))?,
            PresetAction::Export { id, path } => state.export_preset(&id, &PathBuf::from(path))?,
        }
        Ok(state.overlay())
    })
    .await
}

// MARK: Frame report

#[tauri::command]
pub(crate) async fn export_report_overview(
    asked_for: Option<String>,
    app: App<'_>,
) -> CommandResult<Option<ReportOverview>> {
    let app_state = Arc::clone(app.inner());
    blocking(move || {
        Ok(app_state.project_folder().map(|folder| {
            report::overview(
                &folder,
                asked_for.as_deref().map(std::path::Path::new),
                None,
            )
        }))
    })
    .await
}

/// Writes the report of a stack as PDF and CSV; none when the stack has no report.
#[tauri::command]
pub(crate) async fn export_report_write(
    result: String,
    level: LevelDto,
    folder: String,
    app: App<'_>,
) -> CommandResult<Option<WrittenReport>> {
    let app_state = Arc::clone(app.inner());
    blocking(move || {
        let project = app_state.project_folder().ok_or_else(|| {
            crate::workspace::WorkspaceError(crate::l10n::tr("No project is open."))
        })?;
        report::write(
            &project,
            &PathBuf::from(result),
            level,
            &PathBuf::from(folder),
        )
    })
    .await
}
