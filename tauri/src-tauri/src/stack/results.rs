//! The results of a project (SIDEREA-259; Swift: `ResultsSection`): the FITS files in its `results` folder with the variant each is of,
//! opening one (or the whole run it belongs to, to compare) and deleting one. The folder and the files are the core's (`ProjectResults`).

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;
use stack_stacking::{ProjectFolder, ProjectResults};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultDto {
    pub path: String,
    pub name: String,
    /// Unix seconds.
    pub modified: i64,
    pub size: u64,
    pub variant: Option<String>,
    pub has_report: bool,
    /// Another result of its run, for the same filter, is there to compare with.
    pub has_comparison: bool,
}

/// The results of the project, newest first (`ProjectResults::files`).
pub fn list(folder: &ProjectFolder) -> Vec<ResultDto> {
    let results = ProjectResults::new(folder.results_url());
    let compared = results.compared_files();
    results
        .files()
        .into_iter()
        .map(|file| ResultDto {
            path: file.path.to_string_lossy().into_owned(),
            name: file.name(),
            modified: file
                .modified
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0)),
            size: file.size,
            variant: results.variant_of(&file).map(|variant| variant.name),
            has_report: results.has_report(&file),
            has_comparison: compared.contains(&file.path),
        })
        .collect()
}

/// The files to open for "Open with Its Variants": the result and the other results of its run (the project's own first).
pub fn run_of(folder: &ProjectFolder, path: &Path) -> Vec<PathBuf> {
    let results = ProjectResults::new(folder.results_url());
    let file = results.file_at(path);
    results
        .comparison_of(&file)
        .into_iter()
        .map(|result| result.file.path)
        .collect()
}

/// The variant a result is of (its id and name), `None` for the project's own stack and for a result without a report.
pub fn variant_of(folder: &ProjectFolder, path: &Path) -> Option<(String, String)> {
    let results = ProjectResults::new(folder.results_url());
    let file = results.file_at(path);
    results
        .variant_of(&file)
        .map(|variant| (variant.id.as_str().to_string(), variant.name))
}

/// The results "Discard Other Variants" deletes for the result at `path`: the other variants' results of its run.
pub fn other_variants(folder: &ProjectFolder, path: &Path) -> Vec<PathBuf> {
    let results = ProjectResults::new(folder.results_url());
    let file = results.file_at(path);
    results
        .other_variant_results(&file)
        .into_iter()
        .map(|other| other.path)
        .collect()
}

/// Deletes the other variants' results of the run that made `path`; returns the files that went. Stops at the first that cannot be
/// deleted and says why.
pub fn delete_other_variants(folder: &ProjectFolder, path: &Path) -> Result<Vec<PathBuf>, String> {
    let results = ProjectResults::new(folder.results_url());
    let file = results.file_at(path);
    let mut gone = Vec::new();
    for other in results.other_variant_results(&file) {
        results.delete(&other).map_err(|error| error.to_string())?;
        gone.push(other.path);
    }
    Ok(gone)
}

/// Deletes one result with its report. Only a file of the project's `results` folder is touched (`ProjectResults::delete`); a path
/// outside it changes nothing.
pub fn delete(folder: &ProjectFolder, path: &Path) -> std::io::Result<()> {
    let results = ProjectResults::new(folder.results_url());
    let file = results.file_at(path);
    results.delete(&file)
}
