//! Swift: `ImageReader`, `ImageWriter` and `ImageFormatRegistry`. Picks the reader or writer of a file by its extension.

use std::io::Write;
use std::path::{Path, PathBuf};

use stack_core::ImageBuffer;

use crate::error::ImageFileError;
use crate::fits::{FitsReader, FitsWriter};
use crate::raster::{RasterReader, RasterWriter};
use crate::raw::{DevelopedRawReader, LibRawReader};
use crate::xisf::{XisfReader, XisfWriter};

pub trait ImageReader: Send + Sync {
    /// Lowercase file extensions without the dot.
    fn file_extensions(&self) -> &'static [&'static str];
    fn read(&self, path: &Path) -> Result<ImageBuffer, ImageFileError>;
}

pub trait ImageWriter: Send + Sync {
    /// Lowercase file extensions without the dot.
    fn file_extensions(&self) -> &'static [&'static str];
    fn write(&self, image: &ImageBuffer, path: &Path) -> Result<(), ImageFileError>;
}

/// The readers and writers of a platform. [`ImageFormatRegistry::portable`] holds the formats implemented in plain
/// Rust, available everywhere; a new portable format goes there.
pub struct ImageFormatRegistry {
    readers: Vec<Box<dyn ImageReader>>,
    writers: Vec<Box<dyn ImageWriter>>,
}

impl ImageFormatRegistry {
    pub fn new(
        readers: Vec<Box<dyn ImageReader>>,
        writers: Vec<Box<dyn ImageWriter>>,
    ) -> ImageFormatRegistry {
        ImageFormatRegistry { readers, writers }
    }

    /// FITS and XISF: the formats of astronomy software (Swift: `ImageFormatRegistry.portable`).
    pub fn portable() -> ImageFormatRegistry {
        ImageFormatRegistry::new(
            vec![Box::new(FitsReader), Box::new(XisfReader)],
            vec![Box::new(FitsWriter), Box::new(XisfWriter)],
        )
    }

    /// Everything the app opens and exports except camera RAW (Swift: `ImageFormatRegistry.apple` without RAW): the
    /// portable formats plus TIFF, PNG and JPEG for reading and TIFF and PNG for writing. JPEG is written by the export
    /// only (`ExportWriter`), as in Swift.
    pub fn standard() -> ImageFormatRegistry {
        ImageFormatRegistry::new(
            vec![
                Box::new(FitsReader),
                Box::new(XisfReader),
                Box::new(RasterReader),
            ],
            vec![
                Box::new(FitsWriter),
                Box::new(XisfWriter),
                Box::new(RasterWriter),
            ],
        )
    }

    /// What the image windows open (Swift: `ImageFormatRegistry.apple`): [`standard`](Self::standard) plus camera RAW developed to RGB
    /// ([`DevelopedRawReader`]). The sensor data of a RAW file is read with [`LibRawReader`] on request, see
    /// [`raw_sensor`](Self::raw_sensor).
    pub fn app() -> ImageFormatRegistry {
        ImageFormatRegistry::new(
            vec![
                Box::new(FitsReader),
                Box::new(XisfReader),
                Box::new(RasterReader),
                Box::new(DevelopedRawReader),
            ],
            vec![
                Box::new(FitsWriter),
                Box::new(XisfWriter),
                Box::new(RasterWriter),
            ],
        )
    }

    /// What the stacking window reads (Swift: `ImageFormatRegistry.rawSensor`): FITS and XISF plus camera RAW as undeveloped
    /// sensor data ([`LibRawReader`]). The app's main window reads RAW through [`LibRawReader::read_developed`] instead.
    pub fn raw_sensor() -> ImageFormatRegistry {
        ImageFormatRegistry::new(
            vec![
                Box::new(FitsReader),
                Box::new(XisfReader),
                Box::new(LibRawReader),
            ],
            vec![Box::new(FitsWriter), Box::new(XisfWriter)],
        )
    }

    pub fn reader_for(&self, path: &Path) -> Option<&dyn ImageReader> {
        let extension = lowercase_extension(path)?;
        self.readers
            .iter()
            .find(|reader| reader.file_extensions().contains(&extension.as_str()))
            .map(|reader| reader.as_ref())
    }

    pub fn writer_for(&self, path: &Path) -> Option<&dyn ImageWriter> {
        let extension = lowercase_extension(path)?;
        self.writers
            .iter()
            .find(|writer| writer.file_extensions().contains(&extension.as_str()))
            .map(|writer| writer.as_ref())
    }

    /// Every extension a reader takes, sorted.
    pub fn readable_extensions(&self) -> Vec<&'static str> {
        let mut extensions: Vec<&'static str> = self
            .readers
            .iter()
            .flat_map(|reader| reader.file_extensions().iter().copied())
            .collect();
        extensions.sort_unstable();
        extensions
    }

    /// Every extension a writer takes, sorted.
    pub fn writable_extensions(&self) -> Vec<&'static str> {
        let mut extensions: Vec<&'static str> = self
            .writers
            .iter()
            .flat_map(|writer| writer.file_extensions().iter().copied())
            .collect();
        extensions.sort_unstable();
        extensions
    }
}

fn lowercase_extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_string_lossy().to_lowercase())
}

/// Writes `bytes` to a file next to `path` and renames it, so a failed write never leaves a half-written file under the
/// target's name.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), ImageFileError> {
    write_atomically_with(path, |file| file.write_all(bytes))
}

/// [`write_atomically`] for a file that `write` produces piece by piece, so it never has to exist in memory as a whole.
pub(crate) fn write_atomically_with(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<(), ImageFileError> {
    let mut temporary: PathBuf = path.to_path_buf();
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    temporary.set_file_name(name);
    let result = std::fs::File::create(&temporary)
        .and_then(|mut file| write(&mut file))
        .and_then(|()| std::fs::rename(&temporary, path));
    if let Err(error) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(ImageFileError::writing(path, &error));
    }
    Ok(())
}
