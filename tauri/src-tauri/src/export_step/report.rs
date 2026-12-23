//! The frame report of the Export step (SIDEREA-112, SIDEREA-259): which stack result it is about, and the PDF and CSV written next to
//! the exported pictures. The Swift app writes an HTML page as well; the Rust report has none, so there are two files here.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use stack_io::export::file_name;
use stack_stacking::report::{FrameReport, ReportLevel};
use stack_stacking::{ProjectResults, ResultFile};

use crate::workspace::{WorkspaceError, WorkspaceResult};

fn failed(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LevelDto {
    Overview,
    Detailed,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResultDto {
    pub path: String,
    pub name: String,
    pub has_report: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReportOverview {
    pub results: Vec<ResultDto>,
    /// The stack the report is about: the one asked for, else the one of the active image, else the newest with a report.
    pub chosen: Option<String>,
}

/// The stacks of the project and which of them has a report.
pub fn overview(
    project_folder: &Path,
    asked_for: Option<&Path>,
    active_file: Option<&Path>,
) -> ReportOverview {
    let results = ProjectResults::new(project_folder.join("results"));
    let files = results.files();
    let with_report: BTreeSet<PathBuf> = files
        .iter()
        .filter(|file| results.has_report(file))
        .map(|file| file.path.clone())
        .collect();
    let chosen = asked_for
        .and_then(|asked| files.iter().find(|file| file.path == asked).cloned())
        .or_else(|| ProjectResults::report_candidate(&files, &with_report, active_file))
        .or_else(|| files.first().cloned());
    ReportOverview {
        results: files
            .iter()
            .map(|file| ResultDto {
                path: file.path.to_string_lossy().into_owned(),
                name: file.name(),
                has_report: with_report.contains(&file.path),
            })
            .collect(),
        chosen: chosen.map(|file| file.path.to_string_lossy().into_owned()),
    }
}

/// What a written report is.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WrittenReport {
    pub pdf: String,
    pub csv: String,
}

/// Writes the PDF and the CSV of `result`'s report into `folder`, named "<result> – Frames" and numbered together when a file of that
/// name exists: an earlier report is never replaced. `Ok(None)` when the stack has no report.
pub fn write(
    project_folder: &Path,
    result: &Path,
    level: LevelDto,
    folder: &Path,
) -> WorkspaceResult<Option<WrittenReport>> {
    let results = ProjectResults::new(project_folder.join("results"));
    let file: ResultFile = results.file_at(result);
    let Some(record) = results.report(&file).map_err(failed)? else {
        return Ok(None);
    };
    let level = match level {
        LevelDto::Overview => ReportLevel::Overview,
        LevelDto::Detailed => ReportLevel::Detailed,
    };
    let pdf = FrameReport::new(&record, level)
        .pdf(record.created_at)
        .map_err(failed)?;
    let csv = stack_stacking::report::csv::csv_data(&record);
    std::fs::create_dir_all(folder).map_err(failed)?;
    let existing = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let base = format!("{} – Frames", file.name());
    let names = file_name::resolve_together(&base, &["pdf", "csv"], &existing);
    let (pdf_name, csv_name) = (&names[0], &names[1]);
    let pdf_path = folder.join(pdf_name);
    let csv_path = folder.join(csv_name);
    std::fs::write(&pdf_path, pdf).map_err(failed)?;
    std::fs::write(&csv_path, csv).map_err(failed)?;
    Ok(Some(WrittenReport {
        pdf: pdf_path.to_string_lossy().into_owned(),
        csv: csv_path.to_string_lossy().into_owned(),
    }))
}
