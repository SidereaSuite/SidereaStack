//! What the Export step asks of the app, without Tauri types: the tests call it on temp folders with synthetic images.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use stack_core::l10n::{Language, language};
use stack_core::{DisplayStretch, ImageBuffer};
use stack_io::export::overlay::{
    BundledFontRasterizer, Overlay, OverlayAnchor, OverlayBlock, OverlayContent, OverlayContext,
    OverlayLanguage, OverlayLayout, OverlayLogo, OverlayPlaceholder, OverlayPlacement,
    OverlayPreset, OverlayPresetLibrary, OverlayPresets, OverlayTextRasterizer, RasterLogoDecoder,
    apply, estimate_with_overlay,
};
use stack_io::export::{
    ExportFormat, ExportPreset, ExportSettings, ExportSize, ExportStretch, ExportWriter, file_name,
    prepared,
};
use stack_stacking::project_export_overlay::ProjectExportOverlay;
use uuid::Uuid;

use crate::analyze::access::{ProjectAccess, change, read};
use crate::frames::preview::Picture;
use crate::l10n::tr;
use crate::workspace::{DisplaySettings, WorkspaceError, WorkspaceResult};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(error: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError(error.to_string())
}

/// The longest side a preview is made at: the file's look, not its pixels.
const PREVIEW_LONG_EDGE: usize = 2048;

/// The longest side a custom size takes.
pub const CUSTOM_EDGE_RANGE: std::ops::RangeInclusive<usize> = 16..=100_000;

// MARK: Where the picture comes from

/// The image the Export step writes: the active image window's current state.
pub struct Source {
    pub image: Arc<ImageBuffer>,
    /// The title of the image (its file name, without the folder).
    pub title: Option<String>,
    /// How the window displays the image: "As displayed" bakes this stretch into the file (SIDEREA-268).
    pub display: DisplaySettings,
}

impl Source {
    /// The stretch of the window for this image: the automatic curve (linked or not), or none while the window's auto-stretch is off.
    pub fn display_stretch(&self) -> Option<DisplayStretch> {
        self.display.auto_stretch.then(|| {
            DisplayStretch::auto(
                &self.image.channel_statistics(),
                self.display.linked_channels,
            )
        })
    }
}

pub trait ImageSource: Send + Sync {
    fn current(&self) -> Option<Source>;
}

// MARK: Options

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormatDto {
    Fits32,
    Xisf32,
    Tiff32,
    Tiff16,
    Png16,
    Jpeg8,
}

impl FormatDto {
    fn format(self) -> ExportFormat {
        match self {
            FormatDto::Fits32 => ExportFormat::Fits32,
            FormatDto::Xisf32 => ExportFormat::Xisf32,
            FormatDto::Tiff32 => ExportFormat::Tiff32,
            FormatDto::Tiff16 => ExportFormat::Tiff16,
            FormatDto::Png16 => ExportFormat::Png16,
            FormatDto::Jpeg8 => ExportFormat::Jpeg8,
        }
    }
}

/// What the person set on the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionsDto {
    pub format: FormatDto,
    /// `true`: the display stretch is baked in; `false`: the linear data.
    pub as_displayed: bool,
    /// The longer side in pixels; none keeps the size.
    pub long_edge: Option<usize>,
    pub jpeg_quality: i32,
}

impl OptionsDto {
    /// The options the step starts with: the Share preset.
    pub fn share() -> OptionsDto {
        OptionsDto::of(&ExportPreset::Share.settings())
    }

    pub fn of(settings: &ExportSettings) -> OptionsDto {
        OptionsDto {
            format: match settings.format {
                ExportFormat::Fits32 => FormatDto::Fits32,
                ExportFormat::Xisf32 => FormatDto::Xisf32,
                ExportFormat::Tiff32 => FormatDto::Tiff32,
                ExportFormat::Tiff16 => FormatDto::Tiff16,
                ExportFormat::Png16 => FormatDto::Png16,
                ExportFormat::Jpeg8 => FormatDto::Jpeg8,
            },
            as_displayed: settings.stretch == ExportStretch::AsDisplayed,
            long_edge: match settings.size {
                ExportSize::Original => None,
                ExportSize::LongEdge(edge) => Some(edge),
            },
            jpeg_quality: settings.jpeg_quality(),
        }
    }

    /// The settings these options are; a custom size outside `CUSTOM_EDGE_RANGE` is brought into it.
    pub fn settings(&self) -> ExportSettings {
        let size = match self.long_edge {
            Some(edge) => ExportSize::LongEdge(
                edge.clamp(*CUSTOM_EDGE_RANGE.start(), *CUSTOM_EDGE_RANGE.end()),
            ),
            None => ExportSize::Original,
        };
        let stretch = if self.as_displayed {
            ExportStretch::AsDisplayed
        } else {
            ExportStretch::Linear
        };
        ExportSettings::new(self.format.format(), Some(stretch), size, self.jpeg_quality)
    }

    /// The same options in another format: the stretch follows the new format's default only while it was the old one's.
    pub fn changing_format(&self, format: FormatDto) -> OptionsDto {
        OptionsDto::of(&self.settings().changing_format(format.format()))
    }

    /// The preset these options are, `None` for Custom.
    pub fn preset(&self) -> Option<&'static str> {
        match self.settings().preset()? {
            ExportPreset::Share => Some("share"),
            ExportPreset::Archive => Some("archive"),
            ExportPreset::Print => Some("print"),
        }
    }

    /// The options as the Swift app stores them (JSON of `ExportSettings`: `{"format":"jpeg8","stretch":"asDisplayed","size":{"longEdge":{"_0":2048}},"jpegQuality":90}`).
    pub fn to_stored(&self) -> Value {
        let size = match self.long_edge {
            Some(edge) => serde_json::json!({"longEdge": {"_0": edge}}),
            None => serde_json::json!({"original": {}}),
        };
        serde_json::json!({
            "format": self.format,
            "stretch": if self.as_displayed { "asDisplayed" } else { "linear" },
            "size": size,
            "jpegQuality": self.jpeg_quality,
        })
    }

    /// The options a stored value is; `None` for anything unreadable (the step then starts with Share, as in Swift).
    pub fn from_stored(stored: &Value) -> Option<OptionsDto> {
        let object = stored.as_object()?;
        let format = serde_json::from_value::<FormatDto>(object.get("format")?.clone()).ok()?;
        let as_displayed = match object.get("stretch")?.as_str()? {
            "asDisplayed" => true,
            "linear" => false,
            _ => return None,
        };
        let size = object.get("size")?.as_object()?;
        let long_edge = if size.contains_key("original") {
            None
        } else {
            let edge = size.get("longEdge")?.get("_0")?.as_u64()?;
            Some(usize::try_from(edge).ok()?)
        };
        let jpeg_quality = i32::try_from(object.get("jpegQuality")?.as_i64()?).ok()?;
        Some(
            OptionsDto {
                format,
                as_displayed,
                long_edge,
                jpeg_quality,
            }
            .settings_checked(),
        )
    }

    /// The same options with a size and a quality inside their ranges.
    fn settings_checked(&self) -> OptionsDto {
        OptionsDto::of(&self.settings())
    }

    pub fn of_preset(name: &str) -> Option<OptionsDto> {
        let preset = match name {
            "share" => ExportPreset::Share,
            "archive" => ExportPreset::Archive,
            "print" => ExportPreset::Print,
            _ => return None,
        };
        Some(OptionsDto::of(&preset.settings()))
    }
}

// MARK: Answers

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDto {
    pub has_image: bool,
    pub default_name: String,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    /// The size of the file: pixels after resizing and the border, and bytes.
    pub out_width: usize,
    pub out_height: usize,
    pub bytes: usize,
    /// Known to the byte (FITS, XISF); the window says "about" for the rest.
    pub is_exact: bool,
    /// The format takes the overlay; the data formats never do.
    pub supports_overlay: bool,
    /// The settings are exactly this preset (`share`, `archive`, `print`), none for Custom.
    pub preset: Option<&'static str>,
    pub is_lossy: bool,
    /// A Bayer mosaic is never resized.
    pub is_mosaic: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanDto {
    /// The file the export writes (a numbered name while `keep_both`).
    pub path: String,
    pub file_name: String,
    /// The file is there already: the window asks before replacing it.
    pub exists: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Conflict {
    /// Write under a name that is free ("name 2.jpg").
    KeepBoth,
    Replace,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Written {
    Done {
        path: String,
    },
    /// The file exists and no answer came: nothing was written.
    Exists {
        path: String,
    },
}

// MARK: The overlay

/// The overlay as the window shows it: the JSON of the model with the pictures of the logos left out (the window cannot edit them and
/// would send them with every change), the switch and the preset it started from.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayDto {
    pub enabled: bool,
    pub overlay: Value,
    pub preset_id: Option<String>,
    pub is_modified: bool,
    pub presets: Vec<PresetDto>,
    /// Preset files that could not be read.
    pub skipped: Vec<String>,
    pub placeholders: Vec<PlaceholderDto>,
    /// The font the overlay draws with: the bundled one only.
    pub font: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PresetDto {
    pub id: String,
    pub name: String,
    pub is_bundled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaceholderDto {
    /// What is typed into a text: `{Objekt}`.
    pub token: String,
    /// What it becomes for this image.
    pub value: String,
    pub name: &'static str,
}

/// The overlay and the preset it started from, wherever they are kept.
#[derive(Debug, Clone, Default)]
struct Held {
    setting: ProjectExportOverlay,
}

/// Where the blocks of the overlay lie on the last preview picture: what the window outlines, picks up and moves. Pixels of the preview
/// picture (the file's picture with the border), the picture itself inside `image` (Swift `OverlayLayout`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDto {
    pub canvas_width: usize,
    pub canvas_height: usize,
    pub image: RectDto,
    pub frames: Vec<FrameDto>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct RectDto {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FrameDto {
    pub id: String,
    #[serde(flatten)]
    pub rect: RectDto,
}

impl LayoutDto {
    fn of(layout: &OverlayLayout) -> LayoutDto {
        let rect = |r: &stack_io::export::overlay::OverlayRect| RectDto {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
        };
        LayoutDto {
            canvas_width: layout.canvas_width,
            canvas_height: layout.canvas_height,
            image: rect(&layout.image_rect),
            frames: layout
                .frames
                .iter()
                .map(|frame| FrameDto {
                    id: frame.id.to_string(),
                    rect: rect(&frame.rect),
                })
                .collect(),
        }
    }
}

/// Where the options used last are kept between runs (the app's settings; the tests use a variable).
pub trait OptionsMemory: Send + Sync {
    fn load(&self) -> Option<Value>;
    fn save(&self, stored: Value);
}

pub struct ExportState {
    /// The layout of the overlay on the picture of the last preview, none without an overlay.
    layout: Mutex<Option<LayoutDto>>,
    memory: Option<Arc<dyn OptionsMemory>>,
    source: Arc<dyn ImageSource>,
    access: Option<Arc<dyn ProjectAccess>>,
    library: OverlayPresetLibrary,
    options: Mutex<OptionsDto>,
    /// The overlay while no project is open.
    standalone: Mutex<Held>,
}

fn overlay_language() -> OverlayLanguage {
    match language() {
        Language::English => OverlayLanguage::English,
        Language::German => OverlayLanguage::German,
    }
}

impl ExportState {
    pub fn new(
        source: Arc<dyn ImageSource>,
        access: Option<Arc<dyn ProjectAccess>>,
        presets_folder: PathBuf,
    ) -> ExportState {
        ExportState {
            layout: Mutex::new(None),
            memory: None,
            source,
            access,
            library: OverlayPresetLibrary::new(presets_folder),
            options: Mutex::new(OptionsDto::share()),
            standalone: Mutex::new(Held::default()),
        }
    }

    /// The step starts with the options it was left with; Share when there are none or they are unreadable.
    #[must_use]
    pub fn with_memory(mut self, memory: Arc<dyn OptionsMemory>) -> ExportState {
        if let Some(options) = memory.load().as_ref().and_then(OptionsDto::from_stored) {
            self.options = Mutex::new(options);
        }
        self.memory = Some(memory);
        self
    }

    /// Where the blocks lie on the picture of the last preview.
    pub fn layout(&self) -> Option<LayoutDto> {
        lock(&self.layout).clone()
    }

    pub fn options(&self) -> OptionsDto {
        *lock(&self.options)
    }

    pub fn set_options(&self, options: OptionsDto) {
        *lock(&self.options) = options;
        if let Some(memory) = &self.memory {
            memory.save(options.to_stored());
        }
    }

    // MARK: Overlay storage

    /// The overlay setting: the open project's, else the standalone one.
    fn held(&self) -> ProjectExportOverlay {
        if let Some(access) = &self.access
            && let Some(setting) = read(&**access, |store| store.project().export_overlay_setting())
        {
            return setting;
        }
        lock(&self.standalone).setting.clone()
    }

    fn store_setting(&self, setting: ProjectExportOverlay) {
        if let Some(access) = &self.access {
            let stored = setting.clone();
            if change(&**access, |store| {
                store.update_without_undo(|project| project.set_export_overlay_setting(&stored));
            })
            .is_some()
            {
                return;
            }
        }
        lock(&self.standalone).setting = setting;
    }

    fn presets(&self) -> (Vec<OverlayPreset>, Vec<String>) {
        let mut presets = OverlayPresets::bundled(overlay_language());
        let (user, skipped) = match self.library.listing() {
            Ok(listing) => (listing.presets, listing.skipped),
            Err(_) => (Vec::new(), Vec::new()),
        };
        presets.extend(user);
        (presets, skipped)
    }

    fn context(&self, metadata: Option<&stack_core::ImageMetadata>) -> OverlayContext {
        if let Some(access) = &self.access
            && let Some(context) =
                read(&**access, |store| store.project().overlay_context(metadata))
        {
            return context;
        }
        metadata.map_or_else(OverlayContext::default, OverlayContext::from_metadata)
    }

    pub fn overlay(&self) -> OverlayDto {
        let held = self.held();
        let (presets, skipped) = self.presets();
        let selected = held.selected_preset(&presets);
        let source = self.source.current();
        let context = self.context(source.as_ref().map(|source| &source.image.metadata));
        let language = overlay_language();
        OverlayDto {
            enabled: held.is_enabled,
            overlay: window_json(&held.overlay),
            preset_id: held
                .preset_id
                .map(|id| id.hyphenated().to_string().to_uppercase()),
            is_modified: held.is_modified(selected),
            presets: presets
                .iter()
                .map(|preset| PresetDto {
                    id: preset.id.hyphenated().to_string().to_uppercase(),
                    name: preset.name.clone(),
                    is_bundled: preset.is_bundled,
                })
                .collect(),
            skipped,
            placeholders: OverlayPlaceholder::ALL
                .iter()
                .map(|placeholder| PlaceholderDto {
                    token: format!("{{{}}}", placeholder.raw_value()),
                    value: placeholder.value(&context, language),
                    name: placeholder.raw_value(),
                })
                .collect(),
            font: stack_io::export::overlay::BUNDLED_FONT_FAMILY,
        }
    }

    /// Switches the overlay on or off; the overlay itself stays.
    pub fn set_overlay_enabled(&self, enabled: bool) {
        let mut held = self.held();
        held.is_enabled = enabled;
        self.store_setting(held);
    }

    /// Takes the overlay the window edited. A logo comes without its picture: it keeps the one the block of the same id has now; a
    /// block that is new and has no picture is refused.
    pub fn set_overlay(&self, edited: Value) -> WorkspaceResult<()> {
        let mut held = self.held();
        let mut value = edited;
        restore_logo_data(&mut value, &held.overlay);
        let overlay: Overlay = serde_json::from_value(value).map_err(failed)?;
        held.overlay = overlay;
        self.store_setting(held);
        Ok(())
    }

    /// Makes the overlay a copy of a preset and remembers where it came from; the switch goes on.
    pub fn apply_preset(&self, id: &str) -> WorkspaceResult<()> {
        let id = parse_id(id)?;
        let (presets, _) = self.presets();
        let preset = presets
            .iter()
            .find(|preset| preset.id == id)
            .ok_or_else(|| WorkspaceError(tr("The preset is gone.")))?;
        let mut held = self.held();
        held.overlay = preset.overlay.clone();
        held.preset_id = Some(preset.id);
        held.is_enabled = true;
        self.store_setting(held);
        Ok(())
    }

    /// The overlay stays, the link to its preset goes.
    pub fn detach_preset(&self) {
        let mut held = self.held();
        held.preset_id = None;
        self.store_setting(held);
    }

    /// Saves the overlay as a preset of the user and links the overlay to it.
    pub fn save_preset(&self, name: &str) -> WorkspaceResult<()> {
        let mut held = self.held();
        let preset = OverlayPreset::new(name, held.overlay.clone());
        self.library.save(&preset).map_err(failed)?;
        held.preset_id = Some(preset.id);
        self.store_setting(held);
        Ok(())
    }

    /// Writes the overlay into the preset it started from (a user preset).
    pub fn update_preset(&self) -> WorkspaceResult<()> {
        let held = self.held();
        let id = held
            .preset_id
            .ok_or_else(|| WorkspaceError(tr("The overlay does not come from a preset.")))?;
        let listing = self.library.listing().map_err(failed)?;
        let mut preset = listing
            .presets
            .into_iter()
            .find(|preset| preset.id == id)
            .ok_or_else(|| WorkspaceError(tr("The preset is gone.")))?;
        preset.overlay = held.overlay;
        self.library.save(&preset).map_err(failed)
    }

    pub fn rename_preset(&self, id: &str, name: &str) -> WorkspaceResult<()> {
        self.library.rename(parse_id(id)?, name).map_err(failed)
    }

    pub fn delete_preset(&self, id: &str) -> WorkspaceResult<()> {
        self.library.delete(parse_id(id)?).map_err(failed)
    }

    /// A copy of a preset (bundled or the user's) that the user can change; the overlay is linked to it.
    pub fn duplicate_preset(&self, id: &str) -> WorkspaceResult<()> {
        let copy = self
            .library
            .duplicate(parse_id(id)?, overlay_language())
            .map_err(failed)?;
        let mut held = self.held();
        held.overlay = copy.overlay;
        held.preset_id = Some(copy.id);
        held.is_enabled = true;
        self.store_setting(held);
        Ok(())
    }

    /// Imports a preset file and makes the overlay a copy of it.
    pub fn import_preset(&self, path: &Path) -> WorkspaceResult<()> {
        let data = std::fs::read(path).map_err(failed)?;
        let import =
            stack_io::export::overlay::OverlayPresetFile::decoded(&data).map_err(failed)?;
        let names: Vec<String> = self
            .presets()
            .0
            .into_iter()
            .map(|preset| preset.name)
            .collect();
        let name = OverlayPresetLibrary::unique_name(&import.preset.name, &names);
        let preset = OverlayPreset::new(name, import.preset.overlay);
        self.library.save(&preset).map_err(failed)?;
        let mut held = self.held();
        held.overlay = preset.overlay.clone();
        held.preset_id = Some(preset.id);
        held.is_enabled = true;
        self.store_setting(held);
        Ok(())
    }

    /// Writes a preset to a file the person chose.
    pub fn export_preset(&self, id: &str, path: &Path) -> WorkspaceResult<()> {
        let id = parse_id(id)?;
        let (presets, _) = self.presets();
        let preset = presets
            .iter()
            .find(|preset| preset.id == id)
            .ok_or_else(|| WorkspaceError(tr("The preset is gone.")))?;
        let data = stack_io::export::overlay::OverlayPresetFile::encoded(preset).map_err(failed)?;
        std::fs::write(path, data).map_err(failed)
    }

    /// A logo block from a picture file, ready to be added to the overlay: the window adds it to its copy and sends the overlay back.
    /// The picture stays here, by the id of the block, until the overlay with this block comes in (`set_overlay`).
    pub fn logo_block(&self, path: &Path) -> WorkspaceResult<Value> {
        let data = std::fs::read(path).map_err(failed)?;
        let logo = OverlayLogo::from_file(data, &RasterLogoDecoder, 1.0, None)
            .map_err(|error| WorkspaceError(error.to_string()))?;
        let placement = OverlayPlacement {
            anchor: OverlayAnchor::BottomTrailing,
            size: 8.0,
            ..OverlayPlacement::default()
        };
        let block = OverlayBlock::new(placement, OverlayContent::Logo(logo));
        let mut shown = serde_json::to_value(&block).map_err(failed)?;
        strip_block(&mut shown);
        PARKED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(block.id, block);
        Ok(shown)
    }
}

/// Logos that were picked but are not in the overlay yet, by block id.
static PARKED: std::sync::LazyLock<Mutex<std::collections::HashMap<Uuid, OverlayBlock>>> =
    std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));

fn parse_id(text: &str) -> WorkspaceResult<Uuid> {
    Uuid::parse_str(text).map_err(failed)
}

/// The JSON of an overlay for the window: the pictures of the logos are replaced by their size.
fn window_json(overlay: &Overlay) -> Value {
    let mut value = serde_json::to_value(overlay).unwrap_or(Value::Null);
    strip_logo_data(&mut value);
    value
}

fn logo_of(block: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    block
        .get_mut("content")?
        .get_mut("logo")?
        .get_mut("_0")?
        .as_object_mut()
}

fn strip_block(block: &mut Value) {
    if let Some(logo) = logo_of(block)
        && let Some(data) = logo.remove("imageData")
    {
        let bytes = data.as_str().map_or(0, str::len) * 3 / 4;
        logo.insert("imageBytes".to_string(), Value::from(bytes));
    }
}

fn strip_logo_data(value: &mut Value) {
    if let Some(blocks) = value.get_mut("blocks").and_then(Value::as_array_mut) {
        blocks.iter_mut().for_each(strip_block);
    }
}

/// Puts the pictures back that `strip_logo_data` took out, by the id of the block: from the overlay held now, else from a logo that
/// was picked and is not in the overlay yet.
fn restore_logo_data(value: &mut Value, held: &Overlay) {
    let Some(blocks) = value.get_mut("blocks").and_then(Value::as_array_mut) else {
        return;
    };
    for block in blocks {
        let id = block
            .get("id")
            .and_then(Value::as_str)
            .and_then(|id| Uuid::parse_str(id).ok());
        let Some(id) = id else { continue };
        let known = held
            .blocks
            .iter()
            .find(|candidate| candidate.id == id)
            .cloned()
            .or_else(|| {
                PARKED
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(&id)
                    .cloned()
            });
        let Some(OverlayBlock {
            content: OverlayContent::Logo(logo),
            ..
        }) = known
        else {
            continue;
        };
        if let Some(target) = logo_of(block) {
            target.remove("imageBytes");
            if !target.contains_key("imageData")
                && let Ok(Value::Object(full)) = serde_json::to_value(&logo)
                && let Some(data) = full.get("imageData")
            {
                target.insert("imageData".to_string(), data.clone());
            }
        }
    }
}

// MARK: Overview, plan, write, preview

impl ExportState {
    fn overlay_in_use(&self, settings: &ExportSettings) -> Option<Overlay> {
        let held = self.held();
        (held.is_enabled && settings.format.supports_overlay()).then_some(held.overlay)
    }

    pub fn overview(&self, options: &OptionsDto) -> OverviewDto {
        let settings = options.settings();
        let Some(source) = self.source.current() else {
            return OverviewDto {
                has_image: false,
                default_name: file_name::default_name(None),
                width: 0,
                height: 0,
                channels: 0,
                out_width: 0,
                out_height: 0,
                bytes: 0,
                is_exact: false,
                supports_overlay: settings.format.supports_overlay(),
                preset: options.preset(),
                is_lossy: settings.format.is_lossy(),
                is_mosaic: false,
            };
        };
        let image = &source.image;
        let overlay = self.overlay_in_use(&settings);
        let estimate = estimate_with_overlay(
            &settings,
            image.width(),
            image.height(),
            image.channel_count(),
            &image.metadata,
            overlay.as_ref(),
        );
        let (out_width, out_height) = settings.output_dimensions_with_overlay(
            image.width(),
            image.height(),
            image.channel_count(),
            &image.metadata,
            overlay.as_ref(),
        );
        OverviewDto {
            has_image: true,
            default_name: file_name::default_name(source.title.as_deref()),
            width: image.width(),
            height: image.height(),
            channels: image.channel_count(),
            out_width,
            out_height,
            bytes: estimate.bytes,
            is_exact: estimate.is_exact,
            supports_overlay: settings.format.supports_overlay(),
            preset: options.preset(),
            is_lossy: settings.format.is_lossy(),
            is_mosaic: image.metadata.bayer_pattern.is_some() && image.channel_count() == 1,
        }
    }

    /// The file `name` becomes in `folder`, and whether it exists. With `keep_both` a taken name is numbered instead.
    pub fn plan(
        &self,
        options: &OptionsDto,
        name: &str,
        folder: &Path,
        keep_both: bool,
    ) -> PlanDto {
        let format = options.settings().format;
        let wanted = file_name::file_name(&file_name::sanitized(name), format);
        let existing = existing_names(folder);
        let exists = existing.contains(&wanted.to_lowercase());
        let chosen = if keep_both && exists {
            file_name::resolve(&[name], format, &existing_set(folder))
                .into_iter()
                .next()
                .unwrap_or(wanted)
        } else {
            wanted
        };
        PlanDto {
            path: folder.join(&chosen).to_string_lossy().into_owned(),
            file_name: chosen,
            exists: exists && !keep_both,
        }
    }

    /// Writes the file. A file that is there is never replaced without the answer: without `conflict` nothing is written and the
    /// answer says so.
    pub fn write(
        &self,
        options: &OptionsDto,
        name: &str,
        folder: &Path,
        conflict: Option<Conflict>,
    ) -> WorkspaceResult<Written> {
        let source = self
            .source
            .current()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let plan = self.plan(options, name, folder, conflict == Some(Conflict::KeepBoth));
        if plan.exists && conflict.is_none() {
            return Ok(Written::Exists { path: plan.path });
        }
        std::fs::create_dir_all(folder).map_err(failed)?;
        let settings = options.settings();
        let stretch = source.display_stretch();
        let pixels = prepared(&source.image, &settings, stretch.as_ref()).map_err(failed)?;
        let overlay = self.overlay_in_use(&settings);
        let context = self.context(Some(&source.image.metadata));
        ExportWriter
            .write_with_overlay(
                &pixels,
                &settings,
                overlay.as_ref(),
                &context,
                overlay_language(),
                Path::new(&plan.path),
            )
            .map_err(failed)?;
        Ok(Written::Done { path: plan.path })
    }

    /// What the file will look like: the picture at most `PREVIEW_LONG_EDGE` pixels on its long side, the display stretch baked in and
    /// the overlay drawn on it. The header is the size of the picture.
    pub fn preview(&self, options: &OptionsDto) -> WorkspaceResult<Picture> {
        let source = self
            .source
            .current()
            .ok_or_else(|| WorkspaceError(tr("No image open.")))?;
        let mut settings = options.settings();
        settings = ExportSettings::new(
            settings.format,
            Some(ExportStretch::AsDisplayed),
            ExportSize::LongEdge(
                PREVIEW_LONG_EDGE.min(source.image.width().max(source.image.height())),
            ),
            settings.jpeg_quality(),
        );
        let stretch = source.display_stretch();
        let mut pixels = prepared(&source.image, &settings, stretch.as_ref()).map_err(failed)?;
        let overlay = self.overlay_in_use(&options.settings());
        *lock(&self.layout) = None;
        if let Some(overlay) = overlay {
            let context = self.context(Some(&source.image.metadata));
            let rasterizer = BundledFontRasterizer::new();
            let layout = OverlayLayout::new(
                &overlay,
                pixels.width(),
                pixels.height(),
                &context,
                overlay_language(),
                &|line, text, size| rasterizer.width_of(line, text, size),
            );
            *lock(&self.layout) = Some(LayoutDto::of(&layout));
            pixels = apply(
                &overlay,
                &context,
                overlay_language(),
                &rasterizer,
                Some(&RasterLogoDecoder),
                &pixels,
            );
        }
        let rgba = pixels.display_rgba8(None).map_err(failed)?;
        Ok(Picture {
            header: vec![
                u32::try_from(pixels.width()).unwrap_or(u32::MAX),
                u32::try_from(pixels.height()).unwrap_or(u32::MAX),
            ],
            rgba,
        })
    }
}

fn existing_set(folder: &Path) -> HashSet<String> {
    std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn existing_names(folder: &Path) -> HashSet<String> {
    existing_set(folder)
        .into_iter()
        .map(|name| name.to_lowercase())
        .collect()
}

/// The active image window of the app as the source of the Export step.
pub struct ActiveImage(pub Arc<crate::documents::Documents>);

impl ImageSource for ActiveImage {
    fn current(&self) -> Option<Source> {
        let workspace = self.0.active().ok()?;
        let image = workspace.current_image()?;
        let title = workspace.path().and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        Some(Source {
            image,
            title,
            display: workspace.display(),
        })
    }
}
