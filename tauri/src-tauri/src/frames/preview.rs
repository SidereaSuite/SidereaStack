//! The preview of one frame and its loupe in the Frames step (SIDEREA-257; Swift: `FramePreviewModel`, `Loupe`). A frame is read like the
//! stacking steps read it, shrunk to what the eye needs and shown with the preview's own automatic stretch; the loupe cuts the full
//! resolution frame at the spot the person clicked. What the pictures are made of is `stack-stacking` (`FrameReview`, `Loupe`) and
//! `stack-core` (`DisplayStretch`); this holds the frames that were read last, so a click through the table does not read a file twice.
//!
//! The window gets a small header of 32-bit numbers and the RGBA bytes of the picture, no JSON: a preview is at most 1,600 pixels
//! wide, a loupe crop a few hundred.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use serde::Deserialize;
use stack_core::{DisplayStretch, ImageBuffer};
use stack_io::ImageFormatRegistry;
use stack_stacking::{FrameReview, Loupe, LoupeMode};

use crate::workspace::{WorkspaceError, WorkspaceResult};

/// The longest side of a preview picture (Swift: `FramePreviewModel.previewSize`).
pub const PREVIEW_SIZE: usize = 1600;
/// How many frames the cache keeps, least recently used out first (Swift: `cacheLimit`).
pub const CACHE_LIMIT: usize = 8;

/// A frame as the file was when it was read: another size or time is another frame.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    path: PathBuf,
    modified: Option<SystemTime>,
    length: u64,
}

impl Stamp {
    fn of(path: &Path) -> Stamp {
        let metadata = std::fs::metadata(path).ok();
        Stamp {
            path: path.to_path_buf(),
            modified: metadata
                .as_ref()
                .and_then(|metadata| metadata.modified().ok()),
            length: metadata.map_or(0, |metadata| metadata.len()),
        }
    }
}

/// What a frame of the cache holds: the shrunk picture, and the size the file really has (the loupe marker needs it).
struct Held {
    stamp: Stamp,
    preview: Arc<ImageBuffer>,
    width: usize,
    height: usize,
}

/// The picture of a frame: header (width, height, the frame's own width and height) and RGBA.
pub struct Picture {
    pub header: Vec<u32>,
    pub rgba: Vec<u8>,
}

impl Picture {
    /// The bytes the window reads: the header as 32-bit little-endian numbers, then the RGBA.
    pub fn into_bytes(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.header.len() * 4 + self.rgba.len());
        for value in &self.header {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&self.rgba);
        bytes
    }
}

/// How the loupe is asked for: where, how strongly magnified and what the crop looks like.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoupeRequest {
    pub url: String,
    /// The position across and down the frame, 0...1.
    pub x: f64,
    pub y: f64,
    pub zoom: usize,
    /// The side of the panel's picture in points.
    pub panel: usize,
    /// "stars" or "preview".
    pub mode: String,
    pub auto_stretch: bool,
}

#[derive(Default)]
pub struct Previews {
    held: Mutex<Vec<Held>>,
    /// The full resolution frame the loupe cuts from; one only, dropped when the loupe closes or the frame changes.
    full: Mutex<Option<(Stamp, Arc<ImageBuffer>)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

fn read(path: &Path) -> WorkspaceResult<ImageBuffer> {
    FrameReview::read(path, &ImageFormatRegistry::raw_sensor()).map_err(failed)
}

fn stretch_of(image: &ImageBuffer) -> DisplayStretch {
    DisplayStretch::auto(&image.channel_statistics(), true)
}

fn dimension(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

impl Previews {
    /// The shrunk picture of a frame, from the cache or read now.
    fn held(&self, path: &Path) -> WorkspaceResult<(Arc<ImageBuffer>, usize, usize)> {
        let stamp = Stamp::of(path);
        {
            let mut held = lock(&self.held);
            if let Some(index) = held.iter().position(|entry| entry.stamp == stamp) {
                let entry = held.remove(index);
                let answer = (Arc::clone(&entry.preview), entry.width, entry.height);
                held.push(entry);
                return Ok(answer);
            }
        }
        let image = read(path)?;
        let (width, height) = (image.width(), image.height());
        let preview = Arc::new(FrameReview::make_preview(&image, PREVIEW_SIZE).map_err(failed)?);
        let mut held = lock(&self.held);
        held.retain(|entry| entry.stamp != stamp);
        held.push(Held {
            stamp,
            preview: Arc::clone(&preview),
            width,
            height,
        });
        if held.len() > CACHE_LIMIT {
            held.remove(0);
        }
        Ok((preview, width, height))
    }

    /// Reads frames ahead so the next click finds them in the cache; a frame that cannot be read is left for the click to report.
    pub fn prefetch(&self, paths: &[PathBuf]) {
        for path in paths {
            let _ = self.held(path);
        }
    }

    /// The preview of a frame, stretched automatically or linear.
    pub fn preview(&self, path: &Path, auto_stretch: bool) -> WorkspaceResult<Picture> {
        let (preview, width, height) = self.held(path)?;
        let stretch = auto_stretch.then(|| stretch_of(&preview));
        let rgba = preview.display_rgba8(stretch.as_ref()).map_err(failed)?;
        Ok(Picture {
            header: vec![
                dimension(preview.width()),
                dimension(preview.height()),
                dimension(width),
                dimension(height),
            ],
            rgba,
        })
    }

    /// The crop of the full resolution frame around the spot, magnified by the window; the header says which pixels of the frame it is.
    pub fn loupe(&self, request: &LoupeRequest) -> WorkspaceResult<Picture> {
        let path = PathBuf::from(&request.url);
        let stamp = Stamp::of(&path);
        let cached = lock(&self.full)
            .as_ref()
            .filter(|(held, _)| *held == stamp)
            .map(|(_, image)| Arc::clone(image));
        let frame = match cached {
            Some(frame) => frame,
            None => {
                let frame = Arc::new(read(&path)?);
                *lock(&self.full) = Some((stamp, Arc::clone(&frame)));
                frame
            }
        };
        let region = Loupe::region(
            frame.width(),
            frame.height(),
            request.x,
            request.y,
            request.zoom,
            request.panel,
        );
        let mode = if request.mode == "preview" {
            LoupeMode::Preview
        } else {
            LoupeMode::Stars
        };
        let crop = match mode {
            LoupeMode::Stars => {
                let stars = Loupe::stars_crop(&frame, region).map_err(failed)?;
                Loupe::star_contrast(&stars, 0.5).map_err(failed)?
            }
            LoupeMode::Preview => Loupe::crop(&frame, region).map_err(failed)?,
        };
        // The preview mode wears the stretch of the frame's preview picture, so the loupe and the picture agree.
        let stretch = if mode == LoupeMode::Preview && request.auto_stretch {
            let (preview, _, _) = self.held(&path)?;
            Some(stretch_of(&preview))
        } else {
            None
        };
        let rgba = crop.display_rgba8(stretch.as_ref()).map_err(failed)?;
        Ok(Picture {
            header: vec![
                dimension(crop.width()),
                dimension(crop.height()),
                dimension(region.x),
                dimension(region.y),
                dimension(region.width),
                dimension(region.height),
                dimension(frame.width()),
                dimension(frame.height()),
            ],
            rgba,
        })
    }

    /// Drops the full resolution frame of the loupe.
    pub fn close_loupe(&self) {
        *lock(&self.full) = None;
    }

    /// Forgets every frame: another project, or the files changed under us.
    pub fn clear(&self) {
        lock(&self.held).clear();
        *lock(&self.full) = None;
    }
}
