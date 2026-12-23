//! The open image of the window and everything done to it (SIDEREA-239): a [`stack_session::Session`] holds the history, the
//! undo and the live preview, this module adds what the window needs around it: the file it came from, the picture the view shows
//! (the current image, or the shrunk live preview while one is on), and the export. It has no Tauri types, so the tests run it
//! without a window; `lib.rs` is the thin layer of commands on top.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use stack_core::{
    CompanionImage, DisplayStretch, FrameType, Histogram, ImageBuffer, ImageError, ImageMetadata,
    ImageMetadataField, ImageReference, ImportedSpectralCurve, ModuleRegistry, PaintBrush,
    PaintMode, PaintedMask, ParameterValue, ParameterValues, PixelReadout, SpectralCurve, StepMask,
    StretchChannel,
};
use stack_io::export::{
    ExportFormat, ExportPreset, ExportSettings, ExportSize, ExportStretch, ExportWriter, prepared,
};
use stack_io::{FileHeader, ImageFormatRegistry, ImageReader, LibRawReader};
use stack_session::{
    AppliedStep, ApplyOutcome, ImageLookup, PreviewRequest, Session, SessionOptions,
    SessionSnapshot,
};

use crate::l10n::{tr, tr_key};
use crate::mask_overlay::{MaskTintDto, composite_mask};
use crate::sampled_statistics::sampled_channel_statistics;
use crate::view::{Pyramid, ViewRequest, render_rgba};

/// The longer side of the picture a live preview runs on until the setting "Preview size" says otherwise (Swift: 2048; the choices
/// are 1024, 2048 and 4096).
pub const DEFAULT_PREVIEW_MAX_DIMENSION: usize = 2048;
/// How long a live preview waits for a newer request: a slider sends one value per frame (16 ms), and a run that a newer value
/// replaces is dropped by the session. 8 ms keeps a drag from starting a run per value on a busy machine and costs a single value
/// little (the Swift app waits 120 ms; SIDEREA-263 shortened 25 ms to 8 ms, see `PERFORMANCE.md`).
pub const PREVIEW_DEBOUNCE_MS: u64 = 8;

/// A message for the window: a command that fails rejects with this text.
#[derive(Debug)]
pub struct WorkspaceError(pub String);

impl std::fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<E: std::error::Error> From<E> for WorkspaceError {
    fn from(error: E) -> Self {
        WorkspaceError(error.to_string())
    }
}

pub type WorkspaceResult<T> = Result<T, WorkspaceError>;

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// The extensions of the camera RAW files Open Raw Sensor Data takes, lowercase without the dot.
pub fn raw_sensor_extensions() -> &'static [&'static str] {
    LibRawReader.file_extensions()
}

/// What the window learns about an opened image, and how long each step took (the numbers of `PERFORMANCE.md`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDto {
    pub generation: u64,
    pub name: String,
    pub path: String,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub read_ms: f64,
    pub stretch_ms: f64,
    pub pyramid_ms: f64,
    /// How the window displays the image (the "Auto" pill and the Linked Channels switch show these).
    pub auto_stretch: bool,
    pub linked_channels: bool,
    /// What the header says about the capture (exposure, gain, filter, ...): the rows of the Image section.
    pub fields: Vec<FieldDto>,
}

/// How a window displays its image (Swift: `ImageDocument.autoStretch` and `linkedChannels`). Display only: it never touches the pixels,
/// the history or the files an export writes with "as stored".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplaySettings {
    /// Stretch the picture on screen by the automatic curve; off shows the linear values as they are.
    pub auto_stretch: bool,
    /// One shared curve for all channels, which keeps the color balance of the data; separate curves neutralize each background.
    pub linked_channels: bool,
}

impl Default for DisplaySettings {
    /// What the Swift app starts with: no stretch, channels linked (`SettingsStore.defaultAutoStretchOnOpen`, `defaultLinkChannelsOnOpen`).
    fn default() -> Self {
        DisplaySettings {
            auto_stretch: false,
            linked_channels: true,
        }
    }
}

/// One row of the facts about an image: a label and a value, both ready to show.
#[derive(Debug, Serialize, PartialEq)]
pub struct FieldDto {
    pub label: &'static str,
    pub value: String,
}

/// A number with up to `decimals` decimals and no trailing zeros ("0.25", "120", "0").
fn short_number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    };
    if text == "-0" { "0".to_owned() } else { text }
}

/// The capture information an image has a value for, in the order of the Swift app's Image section (`ImageSection.rows`).
pub fn capture_fields(metadata: &ImageMetadata) -> Vec<FieldDto> {
    metadata
        .present_fields()
        .into_iter()
        .map(|field| match field {
            ImageMetadataField::BayerPattern(pattern) => FieldDto {
                label: tr_key("Bayer pattern"),
                value: pattern.as_str().to_uppercase(),
            },
            ImageMetadataField::ExposureTime(seconds) => FieldDto {
                label: tr_key("Exposure"),
                value: format!("{} s", short_number(seconds, 3)),
            },
            ImageMetadataField::Gain(gain) => FieldDto {
                label: tr_key("Gain"),
                value: short_number(gain, 3),
            },
            ImageMetadataField::SensorTemperature(celsius) => FieldDto {
                label: tr_key("Temperature"),
                value: format!("{celsius:.1} \u{b0}C").replace('-', "\u{2212}"),
            },
            ImageMetadataField::Filter(filter) => FieldDto {
                label: tr_key("Filter"),
                value: filter,
            },
            ImageMetadataField::DateObs(date) => FieldDto {
                label: tr_key("Observed"),
                value: date,
            },
            ImageMetadataField::FrameType(kind) => FieldDto {
                label: tr_key("Frame type"),
                value: match kind {
                    FrameType::Light => tr_key("Light"),
                    FrameType::Dark => tr_key("Dark"),
                    FrameType::Flat => tr_key("Flat"),
                    FrameType::Bias => tr_key("Bias"),
                    FrameType::DarkFlat => tr_key("Dark Flat"),
                }
                .to_owned(),
            },
        })
        .collect()
}

/// The visible part, as the window asks for it (`logic/viewport.ts`, `renderRequest`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequestDto {
    pub generation: u64,
    pub x0: f64,
    pub y0: f64,
    pub scale: f64,
    pub out_w: u32,
    pub out_h: u32,
    /// Lay the painted mask over the tile (SIDEREA-249): the tint, and whether the step works outside the painted part.
    #[serde(default)]
    pub overlay: Option<MaskTintDto>,
}

#[derive(Serialize)]
pub struct ChannelDto {
    pub label: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct ReadoutDto {
    pub x: usize,
    pub y: usize,
    pub channels: Vec<ChannelDto>,
}

impl From<PixelReadout> for ReadoutDto {
    fn from(readout: PixelReadout) -> Self {
        ReadoutDto {
            x: readout.x,
            y: readout.y,
            channels: readout
                .channels
                .into_iter()
                .map(|channel| ChannelDto {
                    label: channel.label,
                    value: channel.value,
                })
                .collect(),
        }
    }
}

/// The export formats of this stage (the others follow with the Export step).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportKind {
    Tiff16,
    Png16,
}

impl ExportKind {
    fn settings(self) -> ExportSettings {
        let format = match self {
            ExportKind::Tiff16 => ExportFormat::Tiff16,
            ExportKind::Png16 => ExportFormat::Png16,
        };
        ExportSettings::new(
            format,
            Some(ExportStretch::AsDisplayed),
            ExportSize::Original,
            90,
        )
    }
}

/// The image as an export of the displayed kind (TIFF 16 bit, PNG 16 bit) holds it before the sample quantization: the display stretch
/// of the window baked in (`Workspace::display_stretch`; none while its auto-stretch is off, then the linear values are clamped).
pub fn export_pixels(
    image: &ImageBuffer,
    kind: ExportKind,
    display_stretch: Option<&DisplayStretch>,
) -> Result<ImageBuffer, ImageError> {
    prepared(image, &kind.settings(), display_stretch)
}

/// A stretch that shows linear 0...1 as it is (midtones 0.5 is the identity of the transfer curve): the picture of a window with
/// auto-stretch off goes through the same rendering as a stretched one.
fn identity_stretch(channels: usize) -> DisplayStretch {
    DisplayStretch {
        channels: vec![
            StretchChannel {
                shadows: 0.0,
                midtones: 0.5,
                highlights: 1.0,
            };
            channels
        ],
    }
}

/// What the view shows: the current image, or the shrunk picture of the live preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShownKey {
    image_token: u64,
    /// The revision of the preview picture shown instead of the image, if any.
    preview_revision: Option<u64>,
    /// The before/after toggle: with a preview picture on, the picture shown is the image as it is instead of the processed one.
    shows_before: bool,
    /// The stretch of the window: the picture is built again when it changes.
    display: DisplaySettings,
}

impl ShownKey {
    fn of(snapshot: &SessionSnapshot, display: DisplaySettings) -> Option<ShownKey> {
        Some(ShownKey {
            image_token: snapshot.image_token?,
            preview_revision: snapshot
                .preview
                .has_picture
                .then_some(snapshot.preview.revision),
            shows_before: snapshot.shows_before,
            display,
        })
    }
}

/// The picture on screen with everything derived from it once.
struct Shown {
    generation: u64,
    key: ShownKey,
    pyramid: Pyramid,
    stretch: DisplayStretch,
    /// Width of the shown picture over the width of the image: below 1 for the shrunk live preview.
    ratio: f64,
}

/// The steps that Copy Steps put on the clipboard: one clipboard is shared by every image window.
pub type Clipboard = Arc<Mutex<Vec<AppliedStep>>>;

pub struct Workspace {
    formats: ImageFormatRegistry,
    registry: Arc<ModuleRegistry>,
    session: Session,
    shown: Mutex<Option<Arc<Shown>>>,
    /// The picture of the split view's left half: the image without the live preview, kept next to `shown` so drawing both halves does
    /// not build one over and over.
    shown_before: Mutex<Option<Arc<Shown>>>,
    /// Counts the opened images; a request made for an older one is refused.
    generation: Mutex<u64>,
    /// The file of the open image, for its header.
    path: Mutex<Option<PathBuf>>,
    /// The open image is a camera RAW file read as undeveloped sensor data (Swift: `opensRawAsSensorData`); an edit project keeps it.
    raw_sensor_data: Mutex<bool>,
    /// How the open image is named in the app (what the window shows, and what an image parameter of another window points at).
    title: Mutex<String>,
    /// The steps that Copy Steps put on the clipboard, for Paste Steps (SIDEREA-223 in the Swift app).
    clipboard: Clipboard,
    /// The CPU time and the moment of the last `usage` call.
    last_usage: Mutex<Option<(f64, Instant)>>,
    /// How the window displays its image: auto-stretch and linked channels, per window (SIDEREA-268).
    display: Mutex<DisplaySettings>,
    /// The longer side of the picture the live preview runs on (the setting "Preview size").
    preview_max_dimension: Mutex<usize>,
}

impl Workspace {
    pub fn new() -> WorkspaceResult<Workspace> {
        Workspace::with_clipboard(Clipboard::default())
    }

    /// A workspace that copies steps to and pastes them from `clipboard`, which the other windows share.
    pub fn with_clipboard(clipboard: Clipboard) -> WorkspaceResult<Workspace> {
        let registry = Arc::new(stack_modules::builtin_registry()?);
        let options = SessionOptions {
            preview_debounce: std::time::Duration::from_millis(PREVIEW_DEBOUNCE_MS),
        };
        Ok(Workspace {
            formats: ImageFormatRegistry::app(),
            session: Session::with_options(registry.clone(), options),
            registry,
            shown: Mutex::new(None),
            shown_before: Mutex::new(None),
            generation: Mutex::new(0),
            path: Mutex::new(None),
            raw_sensor_data: Mutex::new(false),
            title: Mutex::new(String::new()),
            clipboard,
            last_usage: Mutex::new(None),
            display: Mutex::new(DisplaySettings::default()),
            preview_max_dimension: Mutex::new(DEFAULT_PREVIEW_MAX_DIMENSION),
        })
    }

    /// How the window displays its image now.
    pub fn display(&self) -> DisplaySettings {
        *lock(&self.display)
    }

    /// Switches the automatic stretch of this window; the picture on screen is built again with the next request.
    pub fn set_auto_stretch(&self, auto_stretch: bool) {
        lock(&self.display).auto_stretch = auto_stretch;
    }

    /// Switches between one shared stretch curve for all channels and one curve per channel.
    pub fn set_linked_channels(&self, linked_channels: bool) {
        lock(&self.display).linked_channels = linked_channels;
    }

    /// Starts the window with the display state the settings ask for (a new window; an open one keeps its own).
    pub fn set_display(&self, display: DisplaySettings) {
        *lock(&self.display) = display;
    }

    /// The longer side of the picture the live preview runs on.
    pub fn preview_max_dimension(&self) -> usize {
        *lock(&self.preview_max_dimension)
    }

    /// Sets the size of the live preview picture; the next preview run uses it.
    pub fn set_preview_max_dimension(&self, max_dimension: usize) {
        *lock(&self.preview_max_dimension) = max_dimension;
    }

    /// The stretch the picture of this window gets: the automatic curve of the current image, or none while auto-stretch is off (also
    /// `None` without an image). This is what an export "as displayed" bakes into the pixels (Swift: `exportDisplayStretch`).
    pub fn display_stretch(&self) -> Option<DisplayStretch> {
        let image = self.session.current_image()?;
        self.display_stretch_of(&image, self.display())
    }

    /// The automatic stretch of `image`, the current image of the session, for `display`; `None` with auto-stretch off. The statistics
    /// come from the analysis of the session when it has them, so they are measured once.
    fn display_stretch_of(
        &self,
        image: &ImageBuffer,
        display: DisplaySettings,
    ) -> Option<DisplayStretch> {
        if !display.auto_stretch {
            return None;
        }
        let statistics = match self.session.current_analysis() {
            Some(analysis) => analysis.statistics.clone(),
            None => image.channel_statistics(),
        };
        Some(DisplayStretch::auto(&statistics, display.linked_channels))
    }

    /// `listener` hears of every change of the session with its new snapshot, on the thread that made it.
    pub fn set_listener(&self, listener: impl Fn(&SessionSnapshot) + Send + Sync + 'static) {
        self.session.set_listener(listener);
    }

    /// The file of the open image.
    pub fn path(&self) -> Option<PathBuf> {
        lock(&self.path).clone()
    }

    /// How the open image is named: the name of its file, or the title of an image without one.
    pub fn title(&self) -> String {
        lock(&self.title).clone()
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn readable_extensions(&self) -> Vec<&'static str> {
        self.formats.readable_extensions()
    }

    /// Every module with its parameter descriptors: the inspector draws its controls from this and from nothing else.
    pub fn modules(&self) -> WorkspaceResult<Value> {
        Ok(serde_json::to_value(
            self.registry
                .infos_translated(&stack_modules::l10n::translate),
        )?)
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        self.session.snapshot()
    }

    /// Reads the file, makes it the open image (a new history) and builds the picture the view shows. Camera RAW is developed to RGB.
    pub fn open(&self, path: &Path) -> WorkspaceResult<DocumentDto> {
        self.open_file(path, false)
    }

    /// [`Workspace::open`] for a camera RAW file as the undeveloped Bayer mosaic (Open Raw Sensor Data), which the Debayer module develops.
    pub fn open_raw_sensor(&self, path: &Path) -> WorkspaceResult<DocumentDto> {
        self.open_file(path, true)
    }

    fn open_file(&self, path: &Path, raw_sensor_data: bool) -> WorkspaceResult<DocumentDto> {
        let started = Instant::now();
        let image = self.read_file_as(path, raw_sensor_data)?;
        let read_ms = milliseconds(started);
        let (document, _) = self.open_image(image, Some(path), None, read_ms, &[], None)?;
        self.set_raw_sensor_data(raw_sensor_data);
        Ok(document)
    }

    /// Reads an image file the way `open` does, without making it the open image (a companion image).
    pub fn read_file(&self, path: &Path) -> WorkspaceResult<ImageBuffer> {
        self.read_file_as(path, false)
    }

    /// [`Workspace::read_file`], with a camera RAW file as sensor data when `raw_sensor_data` is set (the original of an edit project).
    pub fn read_file_as(&self, path: &Path, raw_sensor_data: bool) -> WorkspaceResult<ImageBuffer> {
        let reader: &dyn ImageReader = if raw_sensor_data {
            let raw = path
                .extension()
                .map(|extension| extension.to_string_lossy().to_lowercase())
                .is_some_and(|extension| raw_sensor_extensions().contains(&extension.as_str()));
            if !raw {
                return Err(WorkspaceError(tr("This file is not a camera RAW file.")));
            }
            &LibRawReader
        } else {
            self.formats
                .reader_for(path)
                .ok_or_else(|| WorkspaceError(tr("This file format cannot be opened.")))?
        };
        Ok(reader.read(path)?)
    }

    /// Whether the open image is a camera RAW file read as sensor data: what an edit project records of its original.
    pub fn raw_sensor_data(&self) -> bool {
        *lock(&self.raw_sensor_data)
    }

    /// Says how the open image was read; [`Workspace::open_image_with`] resets it, so the caller that read RAW as sensor data sets it after.
    pub fn set_raw_sensor_data(&self, raw_sensor_data: bool) {
        *lock(&self.raw_sensor_data) = raw_sensor_data;
    }

    /// Makes `image` the open image: the original of a new history, then `steps` replayed over it and `painted` put back as the mask
    /// of the image (an edit project, SIDEREA-250). `path` is the file the image comes from (none for a finished stack or a result of
    /// another program), `name` the title of an image without one. A replay that stops halfway keeps the steps before it and returns
    /// the reason next to the document: the window still opens.
    pub fn open_image(
        &self,
        image: ImageBuffer,
        path: Option<&Path>,
        name: Option<&str>,
        read_ms: f64,
        steps: &[AppliedStep],
        painted: Option<PaintedMask>,
    ) -> WorkspaceResult<(DocumentDto, Option<String>)> {
        self.open_image_with(image, path, name, read_ms, steps, painted, &|_| {
            ImageLookup::Missing
        })
    }

    /// [`Workspace::open_image`] for an app with several windows: `images` finds the open image a step of `steps` points at (an edit
    /// project that combines its image with another one, SIDEREA-266).
    #[allow(clippy::too_many_arguments)]
    pub fn open_image_with(
        &self,
        image: ImageBuffer,
        path: Option<&Path>,
        name: Option<&str>,
        read_ms: f64,
        steps: &[AppliedStep],
        painted: Option<PaintedMask>,
        images: &dyn Fn(&ImageReference) -> ImageLookup,
    ) -> WorkspaceResult<(DocumentDto, Option<String>)> {
        let fields = capture_fields(&image.metadata);
        self.session.start(image);
        *lock(&self.path) = path.map(Path::to_path_buf);
        self.set_raw_sensor_data(false);
        let failure = if steps.is_empty() {
            None
        } else {
            self.session
                .replay_with(steps, images)
                .err()
                .map(|failure| failure.to_string())
        };
        if painted.is_some() {
            self.session.restore_painted_mask(painted);
        }
        let current = self
            .session
            .current_image()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let (width, height, channels) =
            (current.width(), current.height(), current.channel_count());
        drop(current);

        let generation = {
            let mut generation = lock(&self.generation);
            *generation += 1;
            *generation
        };
        let (shown, stretch_ms, pyramid_ms) = self.build_shown(generation, false)?;
        *lock(&self.shown) = Some(Arc::new(shown));
        *lock(&self.shown_before) = None;
        let display = self.display();
        let title = path
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .or_else(|| name.map(str::to_owned))
            .unwrap_or_default();
        *lock(&self.title) = title.clone();
        Ok((
            DocumentDto {
                generation,
                name: title,
                path: path
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                width,
                height,
                channels,
                read_ms,
                stretch_ms,
                pyramid_ms,
                auto_stretch: display.auto_stretch,
                linked_channels: display.linked_channels,
                fields,
            },
            failure,
        ))
    }

    /// The picture for the session as it is now, with the milliseconds the stretch and the pyramid took.
    fn build_shown(&self, generation: u64, before: bool) -> WorkspaceResult<(Shown, f64, f64)> {
        let mut snapshot = self.session.snapshot();
        snapshot.shows_before |= before;
        let display = self.display();
        let key =
            ShownKey::of(&snapshot, display).ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let full_width = snapshot.width.unwrap_or(1).max(1);
        let preview = if key.preview_revision.is_some() {
            if before {
                self.session.preview_before_image()
            } else {
                self.session.displayed_preview_image()
            }
        } else {
            None
        };
        let preview_picture = preview.is_some();
        let started = Instant::now();
        let (image, stretch) = match preview {
            // The live preview picture is thrown away with the next slider value: its stretch comes from a fixed sample of its pixels
            // (SIDEREA-263). The image itself keeps the exact statistics, below and in the export.
            Some(picture) => {
                let stretch = if display.auto_stretch {
                    DisplayStretch::auto(
                        &sampled_channel_statistics(&picture),
                        display.linked_channels,
                    )
                } else {
                    identity_stretch(picture.channel_count())
                };
                (picture, stretch)
            }
            None => {
                let image = self
                    .session
                    .current_image()
                    .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
                let stretch = self
                    .display_stretch_of(&image, display)
                    .unwrap_or_else(|| identity_stretch(image.channel_count()));
                (image, stretch)
            }
        };
        let stretch_ms = milliseconds(started);
        let started = Instant::now();
        let ratio = image.width() as f64 / full_width as f64;
        // The preview picture is drawn at Fit from its own pixels; its coarser levels only exist if somebody zooms out on it.
        let pyramid = if preview_picture {
            Pyramid::lazy(image)
        } else {
            Pyramid::new(image)
        };
        let pyramid_ms = milliseconds(started);
        Ok((
            Shown {
                generation,
                key,
                pyramid,
                stretch,
                ratio,
            },
            stretch_ms,
            pyramid_ms,
        ))
    }

    /// The picture the session shows now; built again when the image or the live preview picture changed since the last call.
    fn shown(&self, generation: u64, before: bool) -> WorkspaceResult<Arc<Shown>> {
        if *lock(&self.generation) != generation {
            return Err(WorkspaceError(tr("The image changed.")));
        }
        let mut snapshot = self.session.snapshot();
        snapshot.shows_before |= before;
        let slot = if before {
            &self.shown_before
        } else {
            &self.shown
        };
        let key = ShownKey::of(&snapshot, self.display())
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        if let Some(shown) = lock(slot).as_ref()
            && shown.generation == generation
            && shown.key == key
        {
            return Ok(shown.clone());
        }
        let started = Instant::now();
        let (shown, stretch_ms, pyramid_ms) = self.build_shown(generation, before)?;
        if cfg!(debug_assertions) {
            eprintln!(
                "[bench] picture rebuilt: stretch {stretch_ms:.1} ms, pyramid {pyramid_ms:.1} ms, total {:.1} ms (preview {})",
                milliseconds(started),
                key.preview_revision.is_some()
            );
        }
        let shown = Arc::new(shown);
        *lock(slot) = Some(shown.clone());
        Ok(shown)
    }

    /// The visible part as raw RGBA (`out_w * out_h * 4` bytes, top row first). `x0`, `y0` and `scale` are in pixels of the full
    /// image, also while the shrunk preview picture is what is drawn.
    pub fn render(&self, request: &RenderRequestDto) -> WorkspaceResult<Vec<u8>> {
        self.render_picture(request, false)
    }

    fn render_picture(&self, request: &RenderRequestDto, before: bool) -> WorkspaceResult<Vec<u8>> {
        let shown = self.shown(request.generation, before)?;
        let view = ViewRequest {
            x0: request.x0 * shown.ratio,
            y0: request.y0 * shown.ratio,
            scale: request.scale / shown.ratio,
            out_w: request.out_w,
            out_h: request.out_h,
        };
        let mut rgba = render_rgba(&shown.pyramid, &shown.stretch, &view)?;
        if let Some(tint) = request.overlay
            && let Some(mask) = self.session.current_painted_mask()
        {
            composite_mask(
                &mut rgba,
                request.out_w,
                request.out_h,
                (request.x0, request.y0, request.scale),
                &mask,
                tint,
            );
        }
        Ok(rgba)
    }

    /// The visible part of the picture as it is without the live preview (the "before" of the split view), asked as `render`;
    /// without a preview picture it is the picture `render` draws. The before/after toggle of the session stays as it is.
    pub fn render_before(&self, request: &RenderRequestDto) -> WorkspaceResult<Vec<u8>> {
        self.render_picture(request, true)
    }

    /// The input level an S-curve turns around for the current image (just above its background), `None` without an image.
    pub fn auto_curve_pivot(&self) -> Option<f64> {
        Some(self.session.current_image()?.auto_curve_pivot())
    }

    /// The values of the pixel of the current image at an image position, or `None` outside the image.
    pub fn pixel_at(&self, x: f64, y: f64) -> Option<ReadoutDto> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let image = self.session.current_image()?;
        PixelReadout::of(&image, x.floor() as i64, y.floor() as i64).map(ReadoutDto::from)
    }

    /// Starts (or replaces) the live preview of a module on the shrunk image. Returns at once; the snapshot says when it is done.
    pub fn start_preview(
        &self,
        module_id: &str,
        parameters: ParameterValues,
        mask: StepMask,
    ) -> WorkspaceResult<()> {
        let request = PreviewRequest::new(module_id, parameters, self.preview_max_dimension())
            .with_mask(mask);
        Ok(self.session.start_live_preview(request)?)
    }

    pub fn cancel_preview(&self) {
        self.session.cancel_live_preview();
    }

    /// Applies the module to the current image and waits until the step is in the history. The result is the module's companion
    /// image (the stars of Remove Stars), which the caller opens as an image of its own.
    pub fn apply(
        &self,
        module_id: &str,
        parameters: ParameterValues,
        mask: StepMask,
    ) -> WorkspaceResult<Option<CompanionImage>> {
        let job = self.session.apply_masked(module_id, parameters, mask)?;
        match job.wait() {
            ApplyOutcome::Applied => Ok(job.companion()),
            ApplyOutcome::Failed(error) => Err(WorkspaceError(error.to_string())),
            ApplyOutcome::Cancelled => Err(WorkspaceError(tr("The step was cancelled."))),
        }
    }

    pub fn undo(&self) -> WorkspaceResult<()> {
        Ok(self.session.undo()?)
    }

    pub fn redo(&self) -> WorkspaceResult<()> {
        Ok(self.session.redo()?)
    }

    pub fn jump_to(&self, position: usize) -> WorkspaceResult<()> {
        Ok(self.session.jump_to(position)?)
    }

    /// Writes the current state of the image (the history up to the active entry, without a live preview) to `path`.
    /// The current image as the JPEG of the Share preset (the long edge 2048, as displayed): what Siderea Viewer shows of an open
    /// image (SIDEREA-250).
    pub fn share_jpeg(&self) -> WorkspaceResult<Vec<u8>> {
        let image = self
            .session
            .current_image()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let settings = ExportPreset::Share.settings();
        let stretch = self.display_stretch_of(&image, self.display());
        let pixels = prepared(&image, &settings, stretch.as_ref())?;
        Ok(ExportWriter.encode(&pixels, &settings)?)
    }

    /// The current state of the image (the history up to the active entry, without a live preview), for the Export step (SIDEREA-259).
    pub fn current_image(&self) -> Option<Arc<ImageBuffer>> {
        self.session.current_image()
    }

    pub fn export(&self, path: &Path, kind: ExportKind) -> WorkspaceResult<()> {
        let image = self
            .session
            .current_image()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let stretch = self.display_stretch_of(&image, self.display());
        let pixels = export_pixels(&image, kind, stretch.as_ref())?;
        ExportWriter.write(&pixels, &kind.settings(), path)?;
        // An image file holds the state now (Swift marks it saved and exported).
        self.session.mark_saved();
        Ok(())
    }
}

// MARK: Frame around the image (SIDEREA-249)

/// The brush of the painted mask as the window sends it (the hardness of the window is `1 - softness`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrushDto {
    /// `paint` raises the mask, `erase` lowers it.
    pub mode: BrushMode,
    pub size: f64,
    pub softness: f64,
    pub opacity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BrushMode {
    Paint,
    Erase,
}

impl BrushDto {
    fn brush(self) -> PaintBrush {
        let mode = match self.mode {
            BrushMode::Paint => PaintMode::Paint,
            BrushMode::Erase => PaintMode::Erase,
        };
        PaintBrush::new(mode, self.size, self.softness, self.opacity)
    }
}

/// The histogram of the current image in columns, for the plot of the inspector: one list per channel, the heights are the counts
/// (`ln(1 + count)` for a logarithmic axis).
#[derive(Debug, Serialize, PartialEq)]
pub struct HistogramDto {
    pub channels: Vec<Vec<f64>>,
}

/// One entry of the history as the Copy Steps dialog lists it.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopyableStepDto {
    /// 1 is the first applied step.
    pub position: usize,
    pub module_name: String,
    pub note: Option<String>,
    /// A step that points at another image cannot be copied: the window has no other image to resolve it against.
    pub copyable: bool,
}

/// What a header window lists: the file, and every card in file order.
#[derive(Debug, Serialize, PartialEq)]
pub struct HeaderDto {
    pub name: String,
    pub format: String,
    pub cards: Vec<HeaderCardDto>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct HeaderCardDto {
    pub keyword: String,
    pub value: String,
    pub comment: String,
}

/// CPU load and memory of this process, for the status bar. `None` where the system gave no reading.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageDto {
    pub cpu_percent: Option<f64>,
    pub memory_bytes: Option<u64>,
    pub cores: usize,
}

/// The values `ps -o cputime=,rss=` prints for one process: the CPU time used so far in seconds and the resident memory in bytes.
pub fn parse_ps_usage(output: &str) -> Option<(f64, u64)> {
    let mut fields = output.split_whitespace();
    let cpu_seconds = parse_cpu_time(fields.next()?)?;
    let kibibytes = fields.next()?.parse::<u64>().ok()?;
    Some((cpu_seconds, kibibytes.saturating_mul(1024)))
}

/// `[[days-]hours:]minutes:seconds[.fraction]` as `ps` prints a CPU time, in seconds.
fn parse_cpu_time(text: &str) -> Option<f64> {
    let (days, clock) = match text.split_once('-') {
        Some((days, clock)) => (days.parse::<f64>().ok()?, clock),
        None => (0.0, text),
    };
    let mut seconds = 0.0;
    for part in clock.split(':') {
        let value = part.replace(',', ".").parse::<f64>().ok()?;
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        seconds = seconds * 60.0 + value;
    }
    Some(days * 86_400.0 + seconds)
}

/// CPU load between two readings in percent of one core (100 is one core fully busy); `None` when the readings are not in order.
pub fn cpu_percent_between(earlier: (f64, Instant), later: (f64, Instant)) -> Option<f64> {
    let elapsed = later.1.checked_duration_since(earlier.1)?.as_secs_f64();
    let used = later.0 - earlier.0;
    (elapsed > 0.0 && used >= 0.0).then(|| used / elapsed * 100.0)
}

/// Whether a step of the history can be copied: it names no other image.
fn is_copyable(parameters: &ParameterValues) -> bool {
    !parameters
        .entries()
        .values()
        .any(|value| matches!(value, ParameterValue::Image(Some(_))))
}

impl Workspace {
    /// The before/after toggle of the live preview.
    pub fn set_shows_before(&self, shows_before: bool) {
        self.session.set_shows_before(shows_before);
    }

    /// The histogram of the current image in `columns` columns.
    pub fn histogram(&self, columns: usize, log: bool) -> Option<HistogramDto> {
        let columns = columns.clamp(1, Histogram::BIN_COUNT);
        let analysis = self.session.current_analysis()?;
        Some(HistogramDto {
            channels: analysis.histogram.columns(columns, log),
        })
    }

    // The painted mask: the strokes, fill, clear and their undo are the session's; the window only sends points.

    pub fn begin_stroke(&self, brush: BrushDto, x: f64, y: f64) {
        self.session.begin_stroke(brush.brush(), x, y);
    }

    pub fn extend_stroke(&self, x: f64, y: f64) {
        self.session.extend_stroke(x, y);
    }

    pub fn end_stroke(&self) {
        self.session.end_stroke();
    }

    pub fn fill_mask(&self) {
        self.session.fill_painted_mask();
    }

    pub fn clear_mask(&self) {
        self.session.clear_painted_mask();
    }

    pub fn undo_paint(&self) -> bool {
        self.session.undo_paint()
    }

    pub fn redo_paint(&self) -> bool {
        self.session.redo_paint()
    }

    /// The applied steps with the flag that says whether each can be copied.
    pub fn copyable_steps(&self) -> Vec<CopyableStepDto> {
        let active = self.session.snapshot().active;
        self.session
            .history()
            .iter()
            .take(active)
            .enumerate()
            .map(|(index, entry)| CopyableStepDto {
                position: index + 1,
                module_name: entry.module_name.clone(),
                note: entry.note.clone(),
                copyable: is_copyable(&entry.parameters),
            })
            .collect()
    }

    /// Puts the applied steps at `positions` (1-based) on the clipboard, in history order. Returns how many were copied; steps that
    /// cannot be copied and positions that are no applied step are skipped.
    pub fn copy_steps(&self, positions: &[usize]) -> usize {
        let steps = self.session.applied_steps();
        let history = self.session.history();
        let copied: Vec<AppliedStep> = steps
            .into_iter()
            .zip(history.iter())
            .enumerate()
            .filter(|(index, (_, entry))| {
                positions.contains(&(index + 1)) && is_copyable(&entry.parameters)
            })
            .map(|(_, (step, _))| step)
            .collect();
        let count = copied.len();
        *lock(&self.clipboard) = copied;
        count
    }

    /// How many steps Paste Steps would apply.
    pub fn clipboard_len(&self) -> usize {
        lock(&self.clipboard).len()
    }

    /// Applies the copied steps to the current image, each as a history entry of its own with the same values. All or nothing:
    /// when one fails, the steps before it are taken back (they stay in the history to be redone) and the error names the step.
    /// Returns how many steps were applied, and the companion images they made (the stars of a pasted Remove Stars), which the
    /// caller opens as images of their own, as after applying the step by hand.
    pub fn paste_steps(&self) -> WorkspaceResult<(usize, Vec<CompanionImage>)> {
        // The steps of one paste share a group, so one undo takes back the whole paste; the copied ones keep none of their own.
        let group = uuid::Uuid::new_v4();
        let steps: Vec<AppliedStep> = lock(&self.clipboard)
            .iter()
            .cloned()
            .map(|step| AppliedStep {
                group: Some(group),
                ..step
            })
            .collect();
        if steps.is_empty() {
            return Err(WorkspaceError(tr("No steps are copied.")));
        }
        let before = self.session.snapshot().active;
        // A step that names another image is never copied, so no step of the clipboard needs a lookup.
        match self.session.replay_with(&steps, &|_| ImageLookup::Missing) {
            Ok(companions) => Ok((steps.len(), companions)),
            Err(failure) => {
                // A replay that did not start (no image, busy) applied nothing; one that failed halfway left its first steps behind.
                if self.session.snapshot().active > before {
                    self.session.jump_to(before)?;
                }
                Err(WorkspaceError(failure.to_string()))
            }
        }
    }

    /// The header of the file the image was opened from, every card in file order.
    pub fn header(&self) -> WorkspaceResult<HeaderDto> {
        let path = lock(&self.path)
            .clone()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let header = FileHeader::read(&path)?;
        Ok(HeaderDto {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            format: header.format.to_owned(),
            cards: header
                .cards
                .into_iter()
                .map(|card| HeaderCardDto {
                    keyword: card.keyword,
                    value: card.value,
                    comment: card.comment,
                })
                .collect(),
        })
    }

    /// Reads a spectral curve from a CSV file (`wavelength,value` lines) as the value of a spectral curve parameter.
    pub fn import_spectral_curve(&self, path: &Path) -> WorkspaceResult<ParameterValue> {
        let text = std::fs::read_to_string(path)?;
        let curve =
            SpectralCurve::from_csv(&text).map_err(|error| WorkspaceError(error.to_string()))?;
        let name = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(ParameterValue::SpectralCurve(Some(
            ImportedSpectralCurve::with_curve(name, curve),
        )))
    }

    /// CPU load and memory of this process, see [`process_usage`].
    pub fn usage(&self) -> UsageDto {
        process_usage(&self.last_usage)
    }
}

/// CPU load and memory of this process. The system tool `ps` answers (`unsafe` code is forbidden here, and a system-information
/// crate would be a dependency for two numbers); another system than a Unix one gives no reading yet. The load is the CPU time
/// used since the last call over the time since then, so the first call has none. `last` remembers that call.
pub fn process_usage(last: &Mutex<Option<(f64, Instant)>>) -> UsageDto {
    let reading = std::process::Command::new("ps")
        .args(["-o", "cputime=,rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|output| parse_ps_usage(&String::from_utf8_lossy(&output.stdout)));
    let now = Instant::now();
    let cpu_percent = reading.and_then(|(seconds, _)| {
        let earlier = lock(last).replace((seconds, now))?;
        cpu_percent_between(earlier, (seconds, now))
    });
    UsageDto {
        cpu_percent,
        memory_bytes: reading.map(|(_, bytes)| bytes),
        cores: std::thread::available_parallelism().map_or(1, usize::from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stack_core::ImageReference;

    #[test]
    fn reads_what_ps_prints() {
        assert_eq!(
            parse_ps_usage("0:12.50 204800\n"),
            Some((12.5, 204_800 * 1024))
        );
        assert_eq!(
            parse_ps_usage("1:02:03.00 1024"),
            Some((3723.0, 1024 * 1024))
        );
        assert_eq!(parse_ps_usage("2-01:00:00 1"), Some((176_400.0, 1024)));
        assert_eq!(parse_ps_usage(""), None);
        assert_eq!(parse_ps_usage("abc 12"), None);
        assert_eq!(parse_ps_usage("0:01.00 many"), None);
    }

    #[test]
    fn the_cpu_load_is_the_cpu_time_over_the_time_between_two_readings() {
        let start = Instant::now();
        let later = start + std::time::Duration::from_secs(2);
        assert_eq!(
            cpu_percent_between((10.0, start), (13.0, later)),
            Some(150.0)
        );
        assert_eq!(cpu_percent_between((10.0, start), (9.0, later)), None);
        assert_eq!(cpu_percent_between((10.0, start), (10.0, start)), None);
        assert_eq!(cpu_percent_between((10.0, later), (12.0, start)), None);
    }

    #[test]
    fn the_capture_fields_read_like_the_image_section_of_the_swift_app() {
        let metadata = ImageMetadata {
            exposure_time: Some(180.0),
            gain: Some(0.25),
            sensor_temperature: Some(-10.06),
            filter: Some("Ha".to_owned()),
            frame_type: Some(FrameType::DarkFlat),
            ..ImageMetadata::default()
        };
        let rows: Vec<(&str, String)> = capture_fields(&metadata)
            .into_iter()
            .map(|field| (field.label, field.value))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("Exposure", "180 s".to_owned()),
                ("Gain", "0.25".to_owned()),
                ("Temperature", "\u{2212}10.1 \u{b0}C".to_owned()),
                ("Filter", "Ha".to_owned()),
                ("Frame type", "Dark Flat".to_owned()),
            ]
        );
        assert!(capture_fields(&ImageMetadata::default()).is_empty());
    }

    #[test]
    fn a_step_that_names_another_image_cannot_be_copied() {
        let mut values = ParameterValues::new();
        values.set("amount", ParameterValue::Number(1.0));
        assert!(is_copyable(&values));
        values.set("image", ParameterValue::Image(None));
        assert!(
            is_copyable(&values),
            "no image chosen is nothing to resolve"
        );
        values.set(
            "image",
            ParameterValue::Image(Some(ImageReference {
                title: "Other".to_owned(),
                path: None,
            })),
        );
        assert!(!is_copyable(&values));
    }
}
