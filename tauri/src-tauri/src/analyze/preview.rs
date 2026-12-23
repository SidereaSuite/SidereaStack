//! The pictures of the Analyze step (SIDEREA-259; Swift: `AnalyzeModel` loading, `Loupe`): the thumbnails of the table, the preview of the
//! shown frame and the loupe. A frame is read like the stacking steps read it and shrunk to what the eye needs (`FrameReview`).
//!
//! The preview is stretched in one of two ways: with the stretch of the first light of its kind (filter, exposure time, gain:
//! `PreviewStretchGroups`), so clouds and haze stay visible without a frame of another filter being blown out by the background of a
//! different one, or with its own stretch like an opened image. The window gets a small header of 32-bit numbers and the RGBA bytes, no
//! JSON. Reading a full frame holds about as much memory as the frame, so at most `READERS` are read at once.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use stack_core::{DisplayStretch, ImageBuffer};
use stack_io::ImageFormatRegistry;
use stack_stacking::{FrameReview, Loupe, LoupeMode};

use crate::frames::preview::{LoupeRequest, Picture};
use crate::workspace::{WorkspaceError, WorkspaceResult};

/// The longest side of a preview picture.
pub const PREVIEW_SIZE: usize = 1600;
/// The longest side of a thumbnail in the table.
pub const THUMBNAIL_SIZE: usize = 96;
/// How many shrunk frames the cache keeps, least recently used out first.
pub const CACHE_LIMIT: usize = 12;
/// How many frames are read at the same time; each holds one full frame in memory while it is read.
pub const READERS: usize = 3;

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

struct Held {
    stamp: Stamp,
    preview: Arc<ImageBuffer>,
    /// The frame's own stretch, as its preview was stretched.
    stretch: DisplayStretch,
    width: usize,
    height: usize,
}

/// Limits how many frames are read at once.
struct Readers {
    free: Mutex<usize>,
    available: Condvar,
}

struct Seat<'a>(&'a Readers);

impl Readers {
    fn take(&self) -> Seat<'_> {
        let mut free = lock(&self.free);
        while *free == 0 {
            free = self
                .available
                .wait(free)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
        Seat(self)
    }
}

impl Drop for Seat<'_> {
    fn drop(&mut self) {
        *lock(&self.0.free) += 1;
        self.0.available.notify_one();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

fn dimension(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn read(path: &Path) -> WorkspaceResult<ImageBuffer> {
    FrameReview::read(path, &ImageFormatRegistry::raw_sensor()).map_err(failed)
}

fn own_stretch(preview: &ImageBuffer) -> DisplayStretch {
    DisplayStretch::auto(&preview.channel_statistics(), true)
}

/// How a preview is stretched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StretchChoice {
    /// The frame's own stretch.
    Own,
    /// The stretch of this frame, the first light of the kind of the one shown.
    Shared(PathBuf),
}

pub struct AnalyzePreviews {
    held: Mutex<Vec<Held>>,
    /// The full resolution frame the loupe cuts from; one only, dropped when the loupe closes or the frame changes.
    full: Mutex<Option<(Stamp, Arc<ImageBuffer>)>>,
    thumbnails: Mutex<Vec<(Stamp, Arc<Picture>)>>,
    readers: Readers,
}

impl Default for AnalyzePreviews {
    fn default() -> AnalyzePreviews {
        AnalyzePreviews {
            held: Mutex::new(Vec::new()),
            full: Mutex::new(None),
            thumbnails: Mutex::new(Vec::new()),
            readers: Readers {
                free: Mutex::new(READERS),
                available: Condvar::new(),
            },
        }
    }
}

impl AnalyzePreviews {
    /// The shrunk frame, from the cache or read now (the read waits for a free place).
    fn held(
        &self,
        path: &Path,
        keep: bool,
    ) -> WorkspaceResult<(Arc<ImageBuffer>, DisplayStretch, usize, usize)> {
        let stamp = Stamp::of(path);
        {
            let mut held = lock(&self.held);
            if let Some(index) = held.iter().position(|entry| entry.stamp == stamp) {
                let entry = held.remove(index);
                let answer = (
                    Arc::clone(&entry.preview),
                    entry.stretch.clone(),
                    entry.width,
                    entry.height,
                );
                held.push(entry);
                return Ok(answer);
            }
        }
        let (preview, width, height) = {
            let _seat = self.readers.take();
            let image = read(path)?;
            let (width, height) = (image.width(), image.height());
            let preview =
                Arc::new(FrameReview::make_preview(&image, PREVIEW_SIZE).map_err(failed)?);
            (preview, width, height)
        };
        let stretch = own_stretch(&preview);
        if keep {
            let mut held = lock(&self.held);
            held.retain(|entry| entry.stamp != stamp);
            held.push(Held {
                stamp,
                preview: Arc::clone(&preview),
                stretch: stretch.clone(),
                width,
                height,
            });
            if held.len() > CACHE_LIMIT {
                held.remove(0);
            }
        }
        Ok((preview, stretch, width, height))
    }

    /// The stretch to draw `own` with: the shared one when it fits the picture, else (another number of channels, a frame that cannot
    /// be read) the frame's own.
    fn stretch_for(
        &self,
        choice: &StretchChoice,
        own: &DisplayStretch,
        preview: &ImageBuffer,
    ) -> DisplayStretch {
        let StretchChoice::Shared(reference) = choice else {
            return own.clone();
        };
        match self.held(reference, true) {
            Ok((reference_preview, stretch, _, _))
                if reference_preview.channel_count() == preview.channel_count() =>
            {
                stretch
            }
            _ => own.clone(),
        }
    }

    /// The preview picture: size of the picture and of the frame, then RGBA.
    pub fn preview(&self, path: &Path, choice: &StretchChoice) -> WorkspaceResult<Picture> {
        let (preview, own, width, height) = self.held(path, true)?;
        let stretch = self.stretch_for(choice, &own, &preview);
        let rgba = preview.display_rgba8(Some(&stretch)).map_err(failed)?;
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

    /// The small picture of a frame for the table, stretched by itself.
    pub fn thumbnail(&self, path: &Path) -> WorkspaceResult<Arc<Picture>> {
        let stamp = Stamp::of(path);
        if let Some((_, picture)) = lock(&self.thumbnails)
            .iter()
            .find(|(held, _)| *held == stamp)
        {
            return Ok(Arc::clone(picture));
        }
        // A thumbnail is made from the cached preview when it is there, else from a read that is not kept: one look at a table of
        // thousands of frames must not push the frame being studied out of the cache.
        let (preview, own, width, height) = self.held(path, false)?;
        let small = preview.downsampled(THUMBNAIL_SIZE).map_err(failed)?;
        let rgba = small.display_rgba8(Some(&own)).map_err(failed)?;
        let picture = Arc::new(Picture {
            header: vec![
                dimension(small.width()),
                dimension(small.height()),
                dimension(width),
                dimension(height),
            ],
            rgba,
        });
        let mut thumbnails = lock(&self.thumbnails);
        thumbnails.retain(|(held, _)| *held != stamp);
        thumbnails.push((stamp, Arc::clone(&picture)));
        if thumbnails.len() > 2000 {
            thumbnails.remove(0);
        }
        Ok(picture)
    }

    /// Reads frames ahead so stepping and playback find them in the cache; a frame that cannot be read is left for its turn to report.
    pub fn prefetch(&self, paths: &[PathBuf]) {
        for path in paths {
            let _ = self.held(path, true);
        }
    }

    /// The crop of the full resolution frame around the spot; the header says which pixels of the frame it is.
    pub fn loupe(
        &self,
        request: &LoupeRequest,
        choice: &StretchChoice,
    ) -> WorkspaceResult<Picture> {
        let path = PathBuf::from(&request.url);
        let stamp = Stamp::of(&path);
        let cached = lock(&self.full)
            .as_ref()
            .filter(|(held, _)| *held == stamp)
            .map(|(_, image)| Arc::clone(image));
        let frame = match cached {
            Some(frame) => frame,
            None => {
                let _seat = self.readers.take();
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
        // The preview mode wears the stretch of the picture the preview shows, so the loupe and the picture agree.
        let stretch = if mode == LoupeMode::Preview {
            let (preview, own, _, _) = self.held(&path, true)?;
            Some(if request.auto_stretch {
                self.stretch_for(choice, &own, &preview)
            } else {
                own
            })
        } else {
            None
        };
        // A stretch of another number of channels than the crop is not applied.
        let stretch = stretch.filter(|stretch| stretch.channels.len() == crop.channel_count());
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

    pub fn close_loupe(&self) {
        *lock(&self.full) = None;
    }

    /// Forgets every frame: another project, or the files changed under us.
    pub fn clear(&self) {
        lock(&self.held).clear();
        lock(&self.thumbnails).clear();
        *lock(&self.full) = None;
    }

    /// Forgets the cached previews but keeps the thumbnails: the stretch groups changed, so the shared stretches are other ones.
    pub fn forget_previews(&self) {
        lock(&self.held).clear();
    }
}
