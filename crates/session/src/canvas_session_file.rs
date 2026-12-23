//! The session package of the image windows (Swift: `CanvasSessionFile.swift`): a folder `<name>.sidereasession` with
//! `session.json` (layout, views, titles) and one edit project package per window under `windows/`.
//!
//! The format of `session.json` is the one of the Swift app, so a session written by either app reads in the other. What the edit
//! project packages of the windows hold is not part of this crate yet (SIDEREA-250): [`CanvasSessionFile::write`] names each window's
//! folder and lets the caller fill it, [`CanvasSessionFile::read`] hands the folders back without opening them.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::canvas_desktops::CanvasDesktops;
use crate::canvas_drop::EDIT_PROJECT_EXTENSION;
use crate::canvas_layout::{CanvasLayout, CanvasRect, CanvasWindow, uuid_upper_option};
use crate::l10n::{tr, trf};

/// How a window shows its image: zoom as points per image pixel, and the middle of the visible part relative to the image size
/// (0...1), so the same state fits images of different sizes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewState {
    pub magnification: f64,
    pub is_fit: bool,
    pub center_x: f64,
    pub center_y: f64,
}

impl ViewState {
    /// The state of a view that shows the part of an image whose middle is at (`visible_mid_x`, `visible_mid_y`), in image pixels.
    /// The middle is made relative to the image size and clamped to 0...1; an image without a size has its middle at 0.5.
    pub fn of_visible_part(
        visible_mid_x: f64,
        visible_mid_y: f64,
        image_width: f64,
        image_height: f64,
        magnification: f64,
        is_fit: bool,
    ) -> ViewState {
        ViewState {
            magnification,
            is_fit,
            center_x: if image_width > 0.0 {
                (visible_mid_x / image_width).clamp(0.0, 1.0)
            } else {
                0.5
            },
            center_y: if image_height > 0.0 {
                (visible_mid_y / image_height).clamp(0.0, 1.0)
            } else {
                0.5
            },
        }
    }

    /// The middle of the shown part as a point in an image of the given size, in image pixels.
    pub fn center_point(&self, image_width: f64, image_height: f64) -> (f64, f64) {
        (self.center_x * image_width, self.center_y * image_height)
    }
}

/// One window to write into a session: its place on the canvas, its view and its desktop. What rebuilds its image (the edit project)
/// is written by the caller of [`CanvasSessionFile::write`].
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasSessionWindow {
    pub window: CanvasWindow,
    pub view: ViewState,
    /// Name of an image that has no file, e.g. a stack.
    pub title: Option<String>,
    /// Index of the desktop the window is on.
    pub desktop: i64,
}

/// One window of a session that was read: where it goes and where its edit project package is. Nothing of the edit project is
/// opened, so one window that cannot be restored does not stop the others.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasSessionPlacement {
    pub window: CanvasWindow,
    pub view: ViewState,
    pub title: Option<String>,
    pub edit_project_path: PathBuf,
    /// Index of the desktop the window goes to, inside the session's `desktop_count`.
    pub desktop: usize,
}

/// What [`CanvasSessionFile::read`] returns.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasSessionContents {
    pub placements: Vec<CanvasSessionPlacement>,
    pub active_id: Option<Uuid>,
    pub desktop_count: usize,
    pub active_desktop: usize,
    /// One name per desktop, empty for one without a name.
    pub desktop_names: Vec<String>,
    /// The workflow step a project's workspace was saved in (SIDEREA-214); kept as the text of the file.
    pub active_step: Option<String>,
}

#[derive(Debug)]
pub enum CanvasSessionFileError {
    /// Not a session folder, or damaged.
    NotASession,
    /// The session was written by a newer version of the app.
    UnsupportedVersion(i64),
    /// A file could not be written.
    Io(io::Error),
}

impl fmt::Display for CanvasSessionFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanvasSessionFileError::NotASession => f.write_str(&tr(
                "This is not a Siderea Stack session, or it is damaged. Choose another folder, or restore it from a backup.",
            )),
            CanvasSessionFileError::UnsupportedVersion(version) => f.write_str(&trf(
                "This session was saved by a newer version of Siderea Stack (file format %lld). Update Siderea Stack to open it.",
                &[version],
            )),
            CanvasSessionFileError::Io(error) => {
                f.write_str(&trf("The session could not be saved: %@", &[error]))
            }
        }
    }
}

impl std::error::Error for CanvasSessionFileError {}

impl From<io::Error> for CanvasSessionFileError {
    fn from(error: io::Error) -> Self {
        CanvasSessionFileError::Io(error)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    window: CanvasWindow,
    view: ViewState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    folder: String,
    /// Absent in sessions from before desktops: desktop 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    desktop: Option<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contents {
    version: i64,
    #[serde(
        default,
        with = "uuid_upper_option",
        rename = "activeID",
        skip_serializing_if = "Option::is_none"
    )]
    active_id: Option<Uuid>,
    windows: Vec<Entry>,
    /// Absent in sessions from before desktops: one desktop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    desktop_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_desktop: Option<i64>,
    /// Absent in sessions from before desktop names, and when no desktop has a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    desktop_names: Option<Vec<String>>,
    /// The workflow step of a project's workspace (SIDEREA-214); absent in every other session. A string, so a newer version's step
    /// does not make the file unreadable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_step: Option<String>,
}

/// Reads and writes a session package. Written straight into the folder like an edit project, because a sandbox only allows what
/// is inside the folder the Save panel named.
pub struct CanvasSessionFile;

impl CanvasSessionFile {
    pub const FILE_EXTENSION: &'static str = "sidereasession";
    pub const CURRENT_VERSION: i64 = 1;
    const JSON_NAME: &'static str = "session.json";
    const WINDOWS_NAME: &'static str = "windows";
    /// The largest coordinate or size a window frame may have: far beyond any screen, small enough that sums of two never overflow.
    pub const LARGEST_FRAME_VALUE: f64 = 100_000.0;

    /// Writes the session. `write_window` is called for each window (its index and the folder `windows/<generation>-<index>.sidereaedit`
    /// inside the session, not yet created) and writes the edit project package there; if it fails, a new session folder is removed
    /// again and an existing one stays complete.
    ///
    /// `desktop_count` and `active_desktop` keep empty desktops and the shown one; `active_id` is the active window of the shown
    /// desktop. `desktop_names` holds one name per desktop, empty for one without a name. `active_step` is the shown workflow step of
    /// a project's workspace (SIDEREA-214), read back in [`CanvasSessionContents::active_step`].
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        windows: &[CanvasSessionWindow],
        active_id: Option<Uuid>,
        desktop_count: i64,
        active_desktop: i64,
        desktop_names: &[String],
        active_step: Option<&str>,
        to: &Path,
        mut write_window: impl FnMut(usize, &CanvasSessionWindow, &Path) -> io::Result<()>,
    ) -> Result<(), CanvasSessionFileError> {
        let is_new = !to.exists();
        let windows_path = to.join(Self::WINDOWS_NAME);
        // The new windows get names of their own, so an existing session stays complete until `session.json` switches.
        let generation = Uuid::new_v4().hyphenated().to_string().to_uppercase();
        let mut written: Vec<PathBuf> = Vec::new();
        let result = (|| -> Result<(), CanvasSessionFileError> {
            fs::create_dir_all(&windows_path)?;
            let mut entries = Vec::new();
            for (index, entry) in windows.iter().enumerate() {
                let name = format!("{generation}-{index}.{EDIT_PROJECT_EXTENSION}");
                let folder_path = windows_path.join(&name);
                written.push(folder_path.clone());
                write_window(index, entry, &folder_path)?;
                entries.push(Entry {
                    window: entry.window,
                    view: entry.view,
                    title: entry.title.clone(),
                    folder: format!("{}/{name}", Self::WINDOWS_NAME),
                    desktop: Some(entry.desktop),
                });
            }
            let contents = Contents {
                version: Self::CURRENT_VERSION,
                active_id,
                windows: entries,
                desktop_count: Some(desktop_count),
                active_desktop: Some(active_desktop),
                desktop_names: desktop_names
                    .iter()
                    .any(|name| !name.is_empty())
                    .then(|| desktop_names.to_vec()),
                active_step: active_step.map(str::to_owned),
            };
            // Through `Value`, whose objects are sorted by key: the file reads the same on every run.
            let json = serde_json::to_vec_pretty(
                &serde_json::to_value(&contents).map_err(io::Error::other)?,
            )
            .map_err(io::Error::other)?;
            let target = to.join(Self::JSON_NAME);
            let temporary = to.join(format!("{}.{generation}.tmp", Self::JSON_NAME));
            fs::write(&temporary, json)?;
            fs::rename(&temporary, &target)?;
            Ok(())
        })();
        if let Err(error) = result {
            if is_new {
                let _ = fs::remove_dir_all(to);
            } else {
                for path in &written {
                    let _ = fs::remove_dir_all(path);
                }
                let _ = fs::remove_file(to.join(format!("{}.{generation}.tmp", Self::JSON_NAME)));
            }
            return Err(error);
        }
        // The new session is in place; the windows of the old one are no longer referenced.
        let kept: Vec<_> = written
            .iter()
            .filter_map(|path| path.file_name().map(ToOwned::to_owned))
            .collect();
        if let Ok(existing) = fs::read_dir(&windows_path) {
            for item in existing.flatten() {
                if !kept.contains(&item.file_name()) {
                    let path = item.path();
                    let _ = if path.is_dir() {
                        fs::remove_dir_all(path)
                    } else {
                        fs::remove_file(path)
                    };
                }
            }
        }
        Ok(())
    }

    /// Reads the session. Old sessions without desktops read as one desktop holding every window. Desktop numbers are clamped into
    /// 1...[`CanvasDesktops::MAXIMUM_COUNT`] desktops, and the count is at least what the windows need. `desktop_names` has one
    /// entry per desktop: missing names are empty, extra ones are dropped.
    pub fn read(from: &Path) -> Result<CanvasSessionContents, CanvasSessionFileError> {
        let data = fs::read(from.join(Self::JSON_NAME))
            .map_err(|_| CanvasSessionFileError::NotASession)?;
        let value: Value =
            serde_json::from_slice(&data).map_err(|_| CanvasSessionFileError::NotASession)?;
        // The version first: a newer file may have another shape that this version cannot decode.
        let version = value
            .get("version")
            .and_then(Value::as_i64)
            .ok_or(CanvasSessionFileError::NotASession)?;
        if version > Self::CURRENT_VERSION {
            return Err(CanvasSessionFileError::UnsupportedVersion(version));
        }
        let contents: Contents =
            serde_json::from_value(value).map_err(|_| CanvasSessionFileError::NotASession)?;
        let last_desktop = CanvasDesktops::MAXIMUM_COUNT as i64 - 1;
        // `folder` joins the session folder: a name with a separator or `..` would open an edit project anywhere.
        let placements: Vec<CanvasSessionPlacement> = contents
            .windows
            .iter()
            .filter(|entry| is_plain_relative_path(&entry.folder))
            .map(|entry| CanvasSessionPlacement {
                window: Self::sane_window(entry.window),
                view: Self::sane_view(entry.view),
                title: entry.title.clone(),
                edit_project_path: from.join(&entry.folder),
                desktop: entry.desktop.unwrap_or(0).clamp(0, last_desktop) as usize,
            })
            .collect();
        let needed = placements.iter().map(|p| p.desktop).max().unwrap_or(0) + 1;
        let desktop_count = (contents
            .desktop_count
            .unwrap_or(1)
            .clamp(1, CanvasDesktops::MAXIMUM_COUNT as i64) as usize)
            .max(needed);
        let active_desktop = contents
            .active_desktop
            .unwrap_or(0)
            .clamp(0, desktop_count as i64 - 1) as usize;
        let names = contents.desktop_names.unwrap_or_default();
        let desktop_names = (0..desktop_count)
            .map(|index| names.get(index).cloned().unwrap_or_default())
            .collect();
        Ok(CanvasSessionContents {
            placements,
            active_id: contents.active_id,
            desktop_count,
            active_desktop,
            desktop_names,
            active_step: contents.active_step,
        })
    }

    /// A session file is read from disk and may come from anywhere: a frame with absurd values would poison the layout arithmetic
    /// (`keep_inside`, tiling) of everything that follows, so such numbers are brought into a usable range.
    pub fn sane_window(window: CanvasWindow) -> CanvasWindow {
        fn limited(value: f64, fallback: f64, lowest: f64) -> f64 {
            if value.is_finite() {
                value
                    .max(lowest)
                    .min(CanvasSessionFile::LARGEST_FRAME_VALUE)
            } else {
                fallback
            }
        }
        let mut window = window;
        window.frame = CanvasRect::new(
            limited(window.frame.x, 0.0, -Self::LARGEST_FRAME_VALUE),
            limited(window.frame.y, 0.0, -Self::LARGEST_FRAME_VALUE),
            limited(
                window.frame.width,
                CanvasLayout::MINIMUM_WIDTH,
                CanvasLayout::MINIMUM_WIDTH,
            ),
            limited(
                window.frame.height,
                CanvasLayout::MINIMUM_HEIGHT,
                CanvasLayout::MINIMUM_HEIGHT,
            ),
        );
        window
    }

    /// The magnification must be a positive finite number and the center a position inside the image (0...1).
    pub fn sane_view(view: ViewState) -> ViewState {
        let mut view = view;
        if !view.magnification.is_finite() || view.magnification <= 0.0 {
            view.magnification = 1.0;
            view.is_fit = true;
        }
        view.magnification = view.magnification.min(1_000.0);
        view.center_x = if view.center_x.is_finite() {
            view.center_x.clamp(0.0, 1.0)
        } else {
            0.5
        };
        view.center_y = if view.center_y.is_finite() {
            view.center_y.clamp(0.0, 1.0)
        } else {
            0.5
        };
        view
    }
}

/// Whether `path` stays below the folder it is joined to: names separated by `/`, none of them empty, `.` or `..`, no drive or
/// backslash (Swift: `UntrustedPath.isPlainRelativePath`).
fn is_plain_relative_path(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|name| {
            !name.is_empty() && name != "." && name != ".." && !name.contains(['\\', ':', '\0'])
        })
}
