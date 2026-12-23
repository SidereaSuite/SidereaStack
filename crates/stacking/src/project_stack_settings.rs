//! The choices of the Stack step that belong to the project (Swift: `ProjectStackSettings.swift`, SIDEREA-131): they are saved in
//! the manifest and come back when the project opens, so a Bayer override of one project never leaks into another. Run state
//! (progress, log, master names typed for one run) is not part of it, and neither is anything the project folder decides.
//!
use std::path::PathBuf;

use stack_core::BayerPattern;

use crate::stacking_settings::StackingSettings;

/// What the Stack step stores with the project.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectStackSettings {
    pub bayer_override: Option<BayerPattern>,
    /// The light every other light is aligned onto; `None` picks one automatically.
    pub reference: Option<PathBuf>,
    pub low_sigma: f32,
    pub high_sigma: f32,
    pub normalizes: bool,
    pub makes_rejection_map: bool,
    pub corrects_cosmetics: bool,
    /// Whether the masters a run builds are also kept in the master library.
    pub adds_masters_to_library: bool,
    /// Whether the results of this project are mirrored for the viewer app (SIDEREA-138).
    pub mirrors_results: bool,
    /// Whether the Stack step builds a mosaic of tiles instead of one stack (SIDEREA-156). Off by default.
    pub mosaic: bool,
    /// Whether a run deletes each step's frames as the next step has made its own. Off by default.
    pub saves_disk_space: bool,
}

impl Default for ProjectStackSettings {
    /// The defaults of the Swift initializer: sigma clipping 4 / 3 (`SigmaClipping()`), normalize and correct cosmetics on, no
    /// rejection map, no masters into the library, results mirrored, no mosaic, no disk saving.
    fn default() -> ProjectStackSettings {
        ProjectStackSettings {
            bayer_override: None,
            reference: None,
            low_sigma: 4.0,
            high_sigma: 3.0,
            normalizes: true,
            makes_rejection_map: false,
            corrects_cosmetics: true,
            adds_masters_to_library: false,
            mirrors_results: true,
            mosaic: false,
            saves_disk_space: false,
        }
    }
}

impl ProjectStackSettings {
    /// The project part of a run's settings (Swift: `init(_ settings:addsMastersToLibrary:mirrorsResults:mosaic:)`).
    pub fn from_run_settings(
        settings: &StackingSettings,
        adds_masters_to_library: bool,
        mirrors_results: bool,
        mosaic: bool,
    ) -> ProjectStackSettings {
        ProjectStackSettings {
            bayer_override: settings.bayer_override,
            reference: settings.reference.clone(),
            low_sigma: settings.clipping.low_sigma,
            high_sigma: settings.clipping.high_sigma,
            normalizes: settings.normalizes,
            makes_rejection_map: settings.makes_rejection_map,
            corrects_cosmetics: settings.corrects_cosmetics,
            adds_masters_to_library,
            mirrors_results,
            mosaic,
            saves_disk_space: settings.saves_disk_space,
        }
    }

    /// `settings` with the project's choices put in; everything else (cache, masters, premade masters) stays as it was
    /// (Swift: `applied(to:)`).
    pub fn applied_to(&self, settings: &StackingSettings) -> StackingSettings {
        let mut result = settings.clone();
        result.bayer_override = self.bayer_override;
        result.reference = self.reference.clone();
        result.clipping.low_sigma = self.low_sigma;
        result.clipping.high_sigma = self.high_sigma;
        result.normalizes = self.normalizes;
        result.makes_rejection_map = self.makes_rejection_map;
        result.corrects_cosmetics = self.corrects_cosmetics;
        result.saves_disk_space = self.saves_disk_space;
        result
    }

    /// These settings with another reference frame, everything else unchanged; `None` is "Automatic" (Swift: `choosing(reference:)`).
    pub fn choosing_reference(&self, reference: Option<PathBuf>) -> ProjectStackSettings {
        ProjectStackSettings {
            reference,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_ones_of_a_new_project() {
        let defaults = ProjectStackSettings::default();
        assert_eq!((defaults.low_sigma, defaults.high_sigma), (4.0, 3.0));
        assert!(defaults.normalizes && defaults.corrects_cosmetics && defaults.mirrors_results);
        assert!(
            !defaults.makes_rejection_map
                && !defaults.adds_masters_to_library
                && !defaults.mosaic
                && !defaults.saves_disk_space
        );
        assert_eq!((defaults.bayer_override, defaults.reference), (None, None));
    }

    #[test]
    fn choosing_a_reference_changes_nothing_else() {
        let settings = ProjectStackSettings {
            low_sigma: 2.5,
            mosaic: true,
            ..ProjectStackSettings::default()
        };
        let chosen = settings.choosing_reference(Some(PathBuf::from("/data/light-001.fits")));
        assert_eq!(
            chosen.reference,
            Some(PathBuf::from("/data/light-001.fits"))
        );
        assert_eq!(
            ProjectStackSettings {
                reference: None,
                ..chosen.clone()
            },
            settings
        );
        assert_eq!(chosen.choosing_reference(None), settings);
    }

    fn chosen() -> ProjectStackSettings {
        ProjectStackSettings {
            bayer_override: Some(BayerPattern::Gbrg),
            reference: Some(PathBuf::from("/data/M31/light-007.fits")),
            low_sigma: 2.5,
            high_sigma: 3.5,
            normalizes: false,
            makes_rejection_map: true,
            corrects_cosmetics: false,
            adds_masters_to_library: true,
            ..ProjectStackSettings::default()
        }
    }

    #[test]
    fn the_disk_space_switch_reaches_the_run_settings() {
        let settings = ProjectStackSettings {
            saves_disk_space: true,
            ..ProjectStackSettings::default()
        };
        assert!(
            settings
                .applied_to(&StackingSettings::default())
                .saves_disk_space
        );
        // Off by default.
        assert!(
            !ProjectStackSettings::default()
                .applied_to(&StackingSettings::default())
                .saves_disk_space
        );
    }

    #[test]
    fn changing_the_stack_settings_keeps_the_mirror_switch() {
        let run = ProjectStackSettings {
            mirrors_results: false,
            ..ProjectStackSettings::default()
        }
        .applied_to(&StackingSettings::default());
        assert!(
            !ProjectStackSettings::from_run_settings(&run, false, false, false).mirrors_results
        );
    }

    #[test]
    fn settings_of_a_run_keep_everything_the_project_does_not_decide() {
        let run = StackingSettings {
            cache_directory: Some(PathBuf::from("/cache")),
            trail_removal: crate::stacking_settings::TrailRemoval::Off,
            ..StackingSettings::default()
        };
        let applied = chosen().applied_to(&run);
        assert_eq!(applied.bayer_override, Some(BayerPattern::Gbrg));
        assert_eq!(applied.reference, chosen().reference);
        assert_eq!(
            (applied.clipping.low_sigma, applied.clipping.high_sigma),
            (2.5, 3.5)
        );
        assert!(!applied.normalizes && applied.makes_rejection_map && !applied.corrects_cosmetics);
        assert_eq!(applied.cache_directory, Some(PathBuf::from("/cache")));
        assert_eq!(
            applied.trail_removal,
            crate::stacking_settings::TrailRemoval::Off
        );
    }

    #[test]
    fn the_project_part_is_read_back_from_a_runs_settings() {
        let run = chosen().applied_to(&StackingSettings::default());
        assert_eq!(
            ProjectStackSettings::from_run_settings(&run, true, true, false),
            chosen()
        );
    }
}
