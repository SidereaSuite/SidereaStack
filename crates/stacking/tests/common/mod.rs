//! Helpers shared by the integration tests of `stack-stacking`. Append only: several tickets add their helpers here.
#![allow(dead_code)]

pub mod project_view;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;
use stack_core::{BayerPattern, FrameType, ImageBuffer, ImageMetadata};
use stack_io::{FitsWriter, ImageFormatRegistry, ImageWriter};
use stack_stacking::{FileBookmarking, FrameGroup, StackingSession};

/// A folder of its own under the system's temporary folder, removed when dropped (Swift: `makeTestDirectory`).
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "siderea-stacking-tests-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("a temporary folder");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// `<root>/<name>` (nothing is created).
    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `folder` resolved through links (macOS keeps temporary folders below the link `/var`), in the form a manifest can name it. On
/// Windows `canonicalize` answers a verbatim path (`\\?\C:\…`), where `/` is no separator, so a path of a manifest that mixes both
/// cannot be opened; the prefix is taken off again.
pub fn canonical_folder(folder: &Path) -> PathBuf {
    let resolved = folder.canonicalize().expect("a temporary folder");
    without_verbatim_prefix(&resolved)
}

/// A drive path without the `\\?\` of a verbatim one (`\\?\C:\a` becomes `C:\a`); every other path stays as it is.
pub fn without_verbatim_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// `folder` as the text that replaces `@CASE@` in a manifest: with `/` as the separator, which JSON takes as it is (a `\` would
/// have to be escaped) and Windows accepts like its own.
pub fn manifest_text(folder: &Path) -> String {
    folder.to_string_lossy().replace('\\', "/")
}

/// What a test frame says in its FITS header and how big it is. Start from `FrameSpec::light()` and friends and chain the fields
/// a test cares about; everything else stays at: 4 x 3 pixels, one channel, value 0.1, no other header field.
#[derive(Debug, Clone)]
pub struct FrameSpec {
    /// `IMAGETYP`; `None` writes none (the folder name or the lights default then decides).
    pub frame_type: Option<FrameType>,
    pub exposure: Option<f64>,
    pub filter: Option<String>,
    pub date_obs: Option<String>,
    pub gain: Option<f64>,
    pub temperature: Option<f64>,
    pub bayer: Option<BayerPattern>,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub value: f32,
}

impl FrameSpec {
    pub fn new(frame_type: Option<FrameType>) -> FrameSpec {
        FrameSpec {
            frame_type,
            exposure: None,
            filter: None,
            date_obs: None,
            gain: None,
            temperature: None,
            bayer: None,
            width: 4,
            height: 3,
            channels: 1,
            value: 0.1,
        }
    }

    pub fn light() -> FrameSpec {
        FrameSpec::new(Some(FrameType::Light))
    }

    pub fn dark() -> FrameSpec {
        FrameSpec::new(Some(FrameType::Dark))
    }

    pub fn flat() -> FrameSpec {
        FrameSpec::new(Some(FrameType::Flat))
    }

    pub fn bias() -> FrameSpec {
        FrameSpec::new(Some(FrameType::Bias))
    }

    /// No `IMAGETYP` at all.
    pub fn untyped() -> FrameSpec {
        FrameSpec::new(None)
    }

    pub fn exposure(mut self, seconds: f64) -> FrameSpec {
        self.exposure = Some(seconds);
        self
    }

    pub fn filter(mut self, filter: &str) -> FrameSpec {
        self.filter = Some(filter.to_string());
        self
    }

    pub fn date_obs(mut self, date_obs: &str) -> FrameSpec {
        self.date_obs = Some(date_obs.to_string());
        self
    }

    pub fn gain(mut self, gain: f64) -> FrameSpec {
        self.gain = Some(gain);
        self
    }

    pub fn temperature(mut self, celsius: f64) -> FrameSpec {
        self.temperature = Some(celsius);
        self
    }

    pub fn bayer(mut self, pattern: BayerPattern) -> FrameSpec {
        self.bayer = Some(pattern);
        self
    }

    pub fn size(mut self, width: usize, height: usize) -> FrameSpec {
        self.width = width;
        self.height = height;
        self
    }

    pub fn channels(mut self, channels: usize) -> FrameSpec {
        self.channels = channels;
        self
    }

    pub fn value(mut self, value: f32) -> FrameSpec {
        self.value = value;
        self
    }

    pub fn metadata(&self) -> ImageMetadata {
        ImageMetadata {
            bayer_pattern: self.bayer,
            exposure_time: self.exposure,
            frame_type: self.frame_type,
            gain: self.gain,
            sensor_temperature: self.temperature,
            filter: self.filter.clone(),
            date_obs: self.date_obs.clone(),
            ..ImageMetadata::default()
        }
    }
}

/// Writes a tiny FITS frame `<directory>/<name>` (the directory is created) and returns its path.
pub fn write_frame(directory: &Path, name: &str, spec: &FrameSpec) -> PathBuf {
    std::fs::create_dir_all(directory).expect("a frame folder");
    let path = directory.join(name);
    let image = ImageBuffer::filled(spec.width, spec.height, spec.channels, spec.value)
        .expect("a valid test image")
        .with_metadata(spec.metadata());
    FitsWriter.write(&image, &path).expect("a FITS frame");
    path
}

/// A light/dark/flat/bias frame with an exposure of 30 s, the frame the manifest tests use (Swift: `writeFrame(_:in:type:)`).
pub fn write_typed_frame(directory: &Path, name: &str, frame_type: FrameType) -> PathBuf {
    write_frame(
        directory,
        name,
        &FrameSpec::new(Some(frame_type)).exposure(30.0),
    )
}

/// Adds files and, recursively, the stackable files inside folders to a session (`StackingSession::add` with the portable formats):
/// sorted by `IMAGETYP`, else by the folder names, else as lights; dark flats and unreadable files are returned with a reason; files
/// already in the session are ignored.
pub fn add_frames(session: &mut StackingSession, paths: &[PathBuf]) -> Vec<(PathBuf, String)> {
    session.add(paths, &ImageFormatRegistry::portable())
}

/// Stand-in for the app's security-scoped bookmarks: the bookmark of a file is its path, and `moved` says where a bookmarked path
/// lives now.
#[derive(Default)]
pub struct FakeBookmarks {
    pub moved: BTreeMap<String, PathBuf>,
}

impl FileBookmarking for FakeBookmarks {
    fn bookmark(&self, path: &Path) -> Option<Vec<u8>> {
        Some(path.to_string_lossy().as_bytes().to_vec())
    }

    fn resolve(&self, bookmark: &[u8]) -> Option<PathBuf> {
        let path = String::from_utf8_lossy(bookmark).into_owned();
        self.moved
            .get(&path)
            .cloned()
            .or_else(|| Path::new(&path).exists().then(|| PathBuf::from(&path)))
    }
}

/// A set of paths from a list, for the `&BTreeSet<PathBuf>` parameters of the project.
pub fn paths<P: AsRef<Path>>(list: &[P]) -> BTreeSet<PathBuf> {
    list.iter()
        .map(|path| path.as_ref().to_path_buf())
        .collect()
}

/// The parsed JSON file (Swift: `JSONSerialization.jsonObject`).
pub fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).expect("a JSON file")).expect("valid JSON")
}

/// The URLs of the frames of a group, in order.
pub fn urls_of(session: &StackingSession, group: FrameGroup) -> Vec<PathBuf> {
    session[group]
        .iter()
        .map(|frame| frame.url.clone())
        .collect()
}
