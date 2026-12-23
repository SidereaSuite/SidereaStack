//! Swift: `ImageSpool`. Parks images on disk as FITS so they need no memory while nothing looks at them (the undo history).
//! FITS stores 32-bit floats unclamped, so `load` returns the buffer that went into `store`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use stack_core::ImageBuffer;

use crate::error::ImageFileError;
use crate::fits::{FitsReader, FitsWriter};
use crate::format::{ImageReader, ImageWriter};

/// Names one spooled image. Becomes invalid after `discard` or `remove_all`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpoolTicket {
    path: PathBuf,
}

#[derive(Debug)]
pub struct ImageSpool {
    directory: PathBuf,
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

impl ImageSpool {
    /// `directory` is created on the first `store` and owned by the spool: `remove_all` deletes all of it.
    pub fn new(directory: impl Into<PathBuf>) -> ImageSpool {
        ImageSpool {
            directory: directory.into(),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn store(&self, image: &ImageBuffer) -> Result<SpoolTicket, ImageFileError> {
        std::fs::create_dir_all(&self.directory)
            .map_err(|error| ImageFileError::writing(&self.directory, &error))?;
        // The name only has to be unique among the spool's files: the process, a counter and the clock together are.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let name = format!(
            "{:x}-{:x}-{:x}.fits",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed),
            nanos
        );
        let path = self.directory.join(name);
        FitsWriter.write(image, &path)?;
        Ok(SpoolTicket { path })
    }

    pub fn load(&self, ticket: &SpoolTicket) -> Result<ImageBuffer, ImageFileError> {
        FitsReader.read(&ticket.path)
    }

    pub fn discard(&self, ticket: &SpoolTicket) {
        let _ = std::fs::remove_file(&ticket.path);
    }

    pub fn remove_all(&self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}
