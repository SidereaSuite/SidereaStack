//! The settings of the app (SIDEREA-250): what the Swift app keeps in `UserDefaults`, kept as one JSON file in the app's config folder.
//! A missing or broken file means the defaults, a single wrong value falls back on its own default and leaves the others alone.
//! No Tauri types: the window script reads and writes through `lib.rs`, the tests run the store on a temp folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The appearance choices of the Swift app (`AppearanceSetting`); the raw values are the ones it stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    System,
    Light,
    Dark,
    RedLight,
}

impl Appearance {
    pub fn parse(text: &str) -> Option<Appearance> {
        match text {
            "system" => Some(Appearance::System),
            "light" => Some(Appearance::Light),
            "dark" => Some(Appearance::Dark),
            "redlight" => Some(Appearance::RedLight),
            _ => None,
        }
    }
}

/// The language of the interface: the system's, or one the app is translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    System,
    En,
    De,
}

/// Text sizes the Text Size setting offers, in percent.
pub const TEXT_SIZES: [u32; 4] = [100, 115, 130, 150];
/// Largest image the live preview works on, per side.
pub const PREVIEW_DIMENSIONS: [u32; 3] = [1024, 2048, 4096];
/// Memory the mosaic may use, in GB (the choices of the Swift pop-up).
pub const MOSAIC_MEMORY_GB: [f64; 8] = [2.4, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub appearance: Appearance,
    pub text_size_percent: u32,
    pub language: Language,
    pub auto_stretch_on_open: bool,
    pub link_channels_on_open: bool,
    pub live_preview: bool,
    pub live_preview_max_dimension: u32,
    pub histogram_log_scale: bool,
    pub show_resource_usage: bool,
    pub mirror_results: bool,
    #[serde(rename = "mosaicMemoryGB")]
    pub mosaic_memory_gb: f64,
    pub graxpert_path: Option<String>,
    pub graxpert_exchange_folder: Option<String>,
    pub master_library_folder: Option<String>,
    /// How many threads the app may compute on (SIDEREA-256); `None` means all cores. Applied through `stack_core::threads`.
    pub compute_threads: Option<usize>,
    /// The Export step's options used last, as the Swift app keeps them (JSON of `ExportSettings`); `None` means Share.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub export_settings: Option<Value>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            appearance: Appearance::System,
            text_size_percent: 100,
            language: Language::System,
            auto_stretch_on_open: false,
            link_channels_on_open: true,
            live_preview: true,
            live_preview_max_dimension: 2048,
            histogram_log_scale: true,
            show_resource_usage: true,
            mirror_results: true,
            mosaic_memory_gb: 2.4,
            graxpert_path: None,
            graxpert_exchange_folder: None,
            master_library_folder: None,
            compute_threads: None,
            export_settings: None,
        }
    }
}

impl Settings {
    /// Reads settings from JSON the way a file or the window script gives them: a key that is missing or of the wrong kind, a text size
    /// the app does not offer and the like take the default of that one setting.
    pub fn from_json(value: &Value) -> Settings {
        let defaults = Settings::default();
        let Some(object) = value.as_object() else {
            return defaults;
        };
        let flag =
            |key: &str, default: bool| object.get(key).and_then(Value::as_bool).unwrap_or(default);
        let choice = |key: &str, allowed: &[u32], default: u32| {
            object
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|number| u32::try_from(number).ok())
                .filter(|number| allowed.contains(number))
                .unwrap_or(default)
        };
        let path = |key: &str| {
            object
                .get(key)
                .and_then(Value::as_str)
                .filter(|text| !text.trim().is_empty())
                .map(str::to_owned)
        };
        Settings {
            appearance: object
                .get("appearance")
                .and_then(Value::as_str)
                .and_then(Appearance::parse)
                .unwrap_or(defaults.appearance),
            text_size_percent: choice("textSizePercent", &TEXT_SIZES, defaults.text_size_percent),
            language: match object.get("language").and_then(Value::as_str) {
                Some("en") => Language::En,
                Some("de") => Language::De,
                _ => Language::System,
            },
            auto_stretch_on_open: flag("autoStretchOnOpen", defaults.auto_stretch_on_open),
            link_channels_on_open: flag("linkChannelsOnOpen", defaults.link_channels_on_open),
            live_preview: flag("livePreview", defaults.live_preview),
            live_preview_max_dimension: choice(
                "livePreviewMaxDimension",
                &PREVIEW_DIMENSIONS,
                defaults.live_preview_max_dimension,
            ),
            histogram_log_scale: flag("histogramLogScale", defaults.histogram_log_scale),
            show_resource_usage: flag("showResourceUsage", defaults.show_resource_usage),
            mirror_results: flag("mirrorResults", defaults.mirror_results),
            mosaic_memory_gb: object
                .get("mosaicMemoryGB")
                .and_then(Value::as_f64)
                .and_then(|gb| {
                    MOSAIC_MEMORY_GB
                        .iter()
                        .copied()
                        .find(|allowed| (allowed - gb).abs() < 1e-9)
                })
                .unwrap_or(defaults.mosaic_memory_gb),
            graxpert_path: path("graxpertPath"),
            graxpert_exchange_folder: path("graxpertExchangeFolder"),
            master_library_folder: path("masterLibraryFolder"),
            // Zero, a negative number or anything that is not a whole number is no thread count: automatic.
            compute_threads: object
                .get("computeThreads")
                .and_then(Value::as_u64)
                .and_then(|count| usize::try_from(count).ok())
                .filter(|count| *count >= 1),
            export_settings: object
                .get("exportSettings")
                .filter(|stored| stored.is_object())
                .cloned(),
        }
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }
}

/// The settings file in the app's config folder.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub const FILE_NAME: &'static str = "settings.json";

    pub fn new(config_folder: &Path) -> SettingsStore {
        SettingsStore {
            path: config_folder.join(Self::FILE_NAME),
        }
    }

    pub fn exists(&self) -> bool {
        self.path.is_file()
    }

    /// The saved settings; the defaults when there is no file or it is not JSON.
    pub fn load(&self) -> Settings {
        fs::read(&self.path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
            .map_or_else(Settings::default, |value| Settings::from_json(&value))
    }

    /// Writes the settings, replacing the file at once so a crash never leaves half of it.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&settings.to_json())?)?;
        fs::rename(&temporary, &self.path)
    }
}
