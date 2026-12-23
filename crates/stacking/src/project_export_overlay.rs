//! Swift: `ProjectExportOverlay` (SIDEREA-175, SIDEREA-176, SIDEREA-254). The Export step's overlay as the project keeps it: the switch,
//! the overlay itself and the preset it was started from. The overlay is a copy: changing or deleting the preset later does not touch
//! the project. The default is off, empty, no preset; a project that never used it stores nothing.
//!
//! The manifest holds it as the `exportOverlay` JSON value (`FrameProject::export_overlay`, `Null` for the default), which this module
//! reads and writes with the tolerance the Swift app has: a value that cannot be read is the default instead of failing the project.

use serde_json::{Map, Value, json};
use stack_core::ImageMetadata;
use stack_io::export::overlay::{
    Overlay, OverlayContext, OverlayDay, OverlayPreset, OverlayPresets,
};
use uuid::Uuid;

use crate::frame_project::FrameProject;
use crate::stacking_session::FrameGroup;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectExportOverlay {
    pub is_enabled: bool,
    pub overlay: Overlay,
    /// The preset the overlay was last taken from, so the Export step can show whether it was changed since.
    pub preset_id: Option<Uuid>,
}

impl ProjectExportOverlay {
    /// What the manifest's `exportOverlay` value says. Absent (`Null`), not an object, or without a readable overlay: the default.
    /// A switch that is not a boolean reads as off, a preset that is no UUID as none.
    pub fn from_manifest(value: &Value) -> ProjectExportOverlay {
        let Some(entry) = value.as_object() else {
            return ProjectExportOverlay::default();
        };
        let Some(overlay) = entry
            .get("overlay")
            .and_then(|overlay| serde_json::from_value::<Overlay>(overlay.clone()).ok())
        else {
            return ProjectExportOverlay::default();
        };
        ProjectExportOverlay {
            is_enabled: entry
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            overlay,
            preset_id: entry
                .get("preset")
                .and_then(Value::as_str)
                .and_then(parse_uuid),
        }
    }

    /// The value the manifest stores: `Null` for the default, so a project that never used the overlay writes nothing and older
    /// versions still read the file.
    pub fn to_manifest(&self) -> Value {
        if *self == ProjectExportOverlay::default() {
            return Value::Null;
        }
        let mut entry = Map::new();
        entry.insert("enabled".to_string(), json!(self.is_enabled));
        entry.insert(
            "overlay".to_string(),
            serde_json::to_value(&self.overlay).unwrap_or(Value::Null),
        );
        if let Some(id) = self.preset_id {
            entry.insert(
                "preset".to_string(),
                json!(id.hyphenated().to_string().to_uppercase()),
            );
        }
        Value::Object(entry)
    }

    /// The preset the overlay started from, found in `presets` (bundled and the user's). `None` when none was chosen or it has been
    /// deleted since: a deleted preset counts as none.
    pub fn selected_preset<'a>(&self, presets: &'a [OverlayPreset]) -> Option<&'a OverlayPreset> {
        let id = self.preset_id?;
        presets.iter().find(|preset| preset.id == id)
    }

    /// Whether the overlay differs from `preset` (a block moved, a text edited…). False without a preset. A bundled preset does not
    /// count as changed because the app's language differs from the one the project was set up in (`OverlayPresets::is_unchanged`).
    pub fn is_modified(&self, preset: Option<&OverlayPreset>) -> bool {
        preset.is_some_and(|preset| !OverlayPresets::is_unchanged(&self.overlay, preset))
    }
}

/// What `UUID(uuidString:)` accepts: `8-4-4-4-12` hexadecimal digits (the `uuid` crate would take other spellings too).
fn parse_uuid(text: &str) -> Option<Uuid> {
    if text.len() != 36 {
        return None;
    }
    Uuid::parse_str(text).ok()
}

impl FrameProject {
    /// The Export step's overlay of the project.
    pub fn export_overlay_setting(&self) -> ProjectExportOverlay {
        ProjectExportOverlay::from_manifest(&self.export_overlay)
    }

    pub fn set_export_overlay_setting(&mut self, setting: &ProjectExportOverlay) {
        self.export_overlay = setting.to_manifest();
    }

    /// What the placeholders of the overlay are filled from, for the Export step: the project's stacked lights say the observation
    /// span, the total exposure, the camera, the telescope and the filters; the active image's own header says the object and the focal
    /// length. Without lights the image's header alone fills it (an image opened on its own).
    pub fn overlay_context(&self, active_metadata: Option<&ImageMetadata>) -> OverlayContext {
        let own =
            active_metadata.map_or_else(OverlayContext::default, OverlayContext::from_metadata);
        let session = self.stacked_session();
        let lights = session.frames_of(FrameGroup::Lights);
        let Some(first) = lights.first() else {
            return own;
        };

        // The header of one light, read the way the image's own is (FITS quotes and padding removed).
        let first_context = OverlayContext::from_metadata(&first.info.metadata);
        let days: Vec<OverlayDay> = lights
            .iter()
            .filter_map(|light| light.info.metadata.date_obs.as_deref())
            .filter_map(OverlayDay::from_iso)
            .collect();
        let exposures: Vec<f64> = lights
            .iter()
            .filter_map(|light| light.info.metadata.exposure_time)
            .collect();
        let mut filters: Vec<String> = Vec::new();
        for light in lights {
            let Some(filter) = OverlayContext::from_metadata(&light.info.metadata).filter else {
                continue;
            };
            if !filters
                .iter()
                .any(|known| known.to_lowercase() == filter.to_lowercase())
            {
                filters.push(filter);
            }
        }
        OverlayContext {
            object_name: own.object_name.or(first_context.object_name),
            first_day: days.iter().min().copied(),
            last_day: days.iter().max().copied(),
            total_exposure: (!exposures.is_empty()).then(|| exposures.iter().sum()),
            camera: first_context.camera.or(own.camera),
            telescope: first_context.telescope.or(own.telescope),
            filter: if filters.is_empty() {
                own.filter
            } else {
                Some(filters.join(", "))
            },
            focal_length: own.focal_length.or(first_context.focal_length),
        }
    }
}
