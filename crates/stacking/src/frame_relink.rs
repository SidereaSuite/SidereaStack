//! Finds the frames of a project again after their folder moved (Swift: `FrameRelink.swift`, SIDEREA-131): the user points at the
//! new place and every missing frame whose file name (and as much of its folder path as possible) is found there is linked to it.
//! Pure matching plus header reads; the folder panel is the app's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use stack_io::ImageFormatRegistry;

use crate::frame_project::{FrameProject, MissingFrame};
use crate::stacking_session::{SessionFrame, StackingSession, normalize};

/// A missing frame and the file that replaces it (Swift: `FrameRelink.Match`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkMatch {
    pub missing: PathBuf,
    pub found: PathBuf,
}

/// A missing frame found again, with the header of its new file (Swift: `FrameRelink.Found`).
#[derive(Debug, Clone, PartialEq)]
pub struct RelinkFound {
    pub missing: MissingFrame,
    pub frame: SessionFrame,
}

/// Swift: the caseless enum `FrameRelink`.
pub struct FrameRelink;

/// The components of a standardized path, as Swift's `pathComponents` has them (the root first).
fn components_of(path: &Path) -> Vec<String> {
    normalize(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect()
}

impl FrameRelink {
    /// Pairs each missing file with one of the candidates: the one whose path ends in the most of the missing file's path components
    /// (the file name alone is the least; the folders it sat in make it surer). A frame two candidates fit equally well stays
    /// unmatched, and a candidate serves one frame only (the better fit; a tie leaves both unmatched).
    pub fn matches(missing: &[PathBuf], candidates: &[PathBuf]) -> Vec<RelinkMatch> {
        let candidate_parts: Vec<Vec<String>> =
            candidates.iter().map(|path| components_of(path)).collect();
        let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (index, parts) in candidate_parts.iter().enumerate() {
            by_name
                .entry(parts.last().map_or("", String::as_str))
                .or_default()
                .push(index);
        }

        // The best candidate of each missing frame, with the number of shared trailing components.
        struct Claim<'a> {
            missing: &'a PathBuf,
            candidate: usize,
            shared: usize,
        }
        let mut best: Vec<Claim> = Vec::new();
        for url in missing {
            let parts = components_of(url);
            let Some(name) = parts.last() else { continue };
            let Some(same_name) = by_name.get(name.as_str()) else {
                continue;
            };
            let scored: Vec<(usize, usize)> = same_name
                .iter()
                .map(|&index| (index, shared_suffix(&parts, &candidate_parts[index])))
                .collect();
            let top = scored.iter().map(|(_, shared)| *shared).max().unwrap_or(0);
            let winners: Vec<&(usize, usize)> =
                scored.iter().filter(|(_, shared)| *shared == top).collect();
            if winners.len() == 1 {
                best.push(Claim {
                    missing: url,
                    candidate: winners[0].0,
                    shared: top,
                });
            }
        }
        // A file that two missing frames claim goes to the closer one.
        best.iter()
            .filter(|claim| {
                best.iter()
                    .filter(|rival| {
                        rival.candidate == claim.candidate && rival.missing != claim.missing
                    })
                    .all(|rival| rival.shared < claim.shared)
            })
            .map(|claim| RelinkMatch {
                missing: claim.missing.clone(),
                found: candidates[claim.candidate].clone(),
            })
            .collect()
    }

    /// Looks below `folder` for the missing frames and reads the headers of what it finds. A file whose header cannot be read leaves
    /// its frame missing; so does one that is a loaded frame of the project already (`FrameProject::relink` checks that).
    /// `is_cancelled` is asked before every file and keeps what was found until then (Swift: `Task.isCancelled`).
    pub fn find(
        missing: &[MissingFrame],
        folder: &Path,
        formats: &ImageFormatRegistry,
        is_cancelled: &dyn Fn() -> bool,
    ) -> Vec<RelinkFound> {
        if missing.is_empty() {
            return Vec::new();
        }
        let files = StackingSession::stackable_files(
            folder,
            &StackingSession::stackable_extensions(formats),
        );
        let mut by_url: BTreeMap<&Path, &MissingFrame> = BTreeMap::new();
        for frame in missing {
            by_url.entry(frame.url.as_path()).or_insert(frame);
        }
        let urls: Vec<PathBuf> = missing.iter().map(|frame| frame.url.clone()).collect();
        let mut found = Vec::new();
        for matched in FrameRelink::matches(&urls, &files) {
            if is_cancelled() {
                break;
            }
            let Some(frame) = by_url.get(matched.missing.as_path()) else {
                continue;
            };
            let Ok(info) = StackingSession::read_info(&matched.found, formats) else {
                continue;
            };
            found.push(RelinkFound {
                missing: (*frame).clone(),
                frame: SessionFrame::new(matched.found, info),
            });
        }
        found
    }
}

/// How many components two paths share at their ends.
fn shared_suffix(a: &[String], b: &[String]) -> usize {
    a.iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(left, right)| left == right)
        .count()
}

impl FrameProject {
    /// Makes the found frames loaded frames again, in the group they had. Everything the project knew about the old file (excluded,
    /// kept, the session and the tile it was assigned to, a tile's last reference) moves to the new one. A file that is a loaded
    /// frame already is skipped. Returns how many were relinked (Swift: `relink(_:)`).
    pub fn relink(&mut self, found: &[RelinkFound]) -> usize {
        let mut known: BTreeSet<PathBuf> = self
            .session
            .all_frames()
            .map(|frame| StackingSession::duplicate_key(&frame.url))
            .collect();
        let mut count = 0;
        for item in found {
            let old = &item.missing.url;
            let new = &item.frame.url;
            let Some(index) = self.missing.iter().position(|frame| &frame.url == old) else {
                continue;
            };
            if !known.insert(StackingSession::duplicate_key(new)) {
                continue;
            }
            let gone = self.missing.remove(index);
            self.session.restore(item.frame.clone(), gone.group);
            if self.excluded.remove(old) {
                self.excluded.insert(new.clone());
            }
            if self.kept.remove(old) {
                self.kept.insert(new.clone());
            }
            if let Some(scope) = self.capture_scopes.remove(old) {
                self.capture_scopes.insert(new.clone(), scope);
            }
            if let Some(tile) = self.tile_overrides.remove(old) {
                self.tile_overrides.insert(new.clone(), tile);
            }
            for tile in &mut self.tiles {
                if tile.last_reference.as_ref() == Some(old) {
                    tile.last_reference = Some(new.clone());
                }
            }
            count += 1;
        }
        count
    }
}
