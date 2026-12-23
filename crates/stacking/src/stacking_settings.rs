//! Swift: `StackingSettings` and `TrailRemoval` (in `StackingPipeline.swift`). What the user can choose for a stacking run.
//!
//! `analysis` is the frame analysis the automatic reference comes from (the Analyze step of the run); without it a run picks its
//! reference by the stars the alignment finds. A mosaic takes the analysis from here when there is one, else from `MosaicSettings`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use stack_core::BayerPattern;

use crate::analysis_settings::AnalysisSettings;
use crate::calibration_sets::MasterSlot;
use crate::master_library::MasterLibrary;
use crate::master_matching::PremadeMasters;
use crate::mosaic::settings::MosaicSettings;
use crate::project_masters::ProjectMasters;
use crate::sigma_clipping::SigmaClipping;
use crate::stack_variant::StackVariantRun;

/// Whether a run removes satellite and aircraft trails from the aligned lights before it integrates them (`TrailRemovalStep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrailRemoval {
    /// Per filter: on from `TrailRemovalStep::AUTOMATIC_FROM_LIGHTS` lights (with fewer the step cannot tell a trail from a line
    /// that is in every frame) while the filter has fewer lights than `TrailRemovalStep::AUTOMATIC_BELOW_LIGHTS`, where the sigma
    /// clipping of the integration cannot reject a trail well; off below and from there on.
    #[default]
    Automatic,
    Off,
}

#[derive(Debug, Clone)]
pub struct StackingSettings {
    /// Takes precedence over the Bayer pattern in the headers of the lights.
    pub bayer_override: Option<BayerPattern>,
    /// A light that every other light is aligned onto, whatever its filter; `None` picks one automatically.
    pub reference: Option<PathBuf>,
    pub clipping: SigmaClipping,
    /// Match background and spread of every light to the first before combining.
    pub normalizes: bool,
    pub makes_rejection_map: bool,
    /// Replace hot and cold pixels while calibrating.
    pub corrects_cosmetics: bool,
    pub trail_removal: TrailRemoval,
    /// The project's `masters` folder, which receives the master frames built during the run; `None` keeps them only in the cache
    /// (or discards them with the temporary working directory).
    pub project_masters: Option<ProjectMasters>,
    /// Finished masters (from the project's `masters` folder or the library) that replace building that slot from the project's
    /// frames: the bias, the dark of an exposure time, the flat of a filter.
    pub premade_masters: PremadeMasters,
    /// Library that receives the masters this run builds, nothing else: premade masters and single master files used as they are
    /// are already kept. `None` adds none.
    pub add_built_masters_to: Option<MasterLibrary>,
    /// Starts the display name of every master added to the library, usually the project's name; the master's entry in
    /// `built_master_names` takes precedence. Empty or `None`: the name is just the kind and what tells it apart, like "Dark 180 s".
    pub built_master_name_prefix: Option<String>,
    /// The name of each master this run builds, by slot: the text the user typed or, resolved by the caller, the day the slot's
    /// frames were captured. It is the name of the file in `project_masters` ("<name> - Dark 180 s.fits") and replaces
    /// `built_master_name_prefix` in the library. A slot without a name (or a blank one) keeps the fixed file name
    /// `master-<kind>.fits`. The names are only used after a master is built, so they play no part in what the cache reuses.
    pub built_master_names: BTreeMap<MasterSlot, String>,
    /// Where the steps keep their files, normally the project's cache folder for stacking (`ProjectCache::stack_url`); a later run
    /// reuses a step whose frames and settings did not change. `None` works in a temporary folder that is removed after the run.
    pub cache_directory: Option<PathBuf>,
    /// Deletes the frames of a step as soon as the next step has made its own (calibrate, debayer, align, trail removal), so a
    /// stack never holds those steps on the disk at the same time. The price: a step that has to run again starts over from the
    /// frames of the user, while a change to the integration only integrates again.
    pub saves_disk_space: bool,
    /// The stack variants this run stacks along with the project's own assignment (SIDEREA-159), with the files of their finished
    /// masters found (`FrameProject::variant_runs` gives those that are switched on).
    pub variants: Vec<StackVariantRun>,
    /// What the automatic reference comes from: the frame analysis, which the run's Analyze step completes. `None` keeps the old way,
    /// the alignment's own choice by stars. A reference the user chose needs no analysis (a mosaic needs it nevertheless).
    pub analysis: Option<AnalysisSettings>,
    /// Builds a mosaic of tiles instead of one stack (SIDEREA-156, SIDEREA-255); `None` for a plain stack.
    pub mosaic: Option<MosaicSettings>,
}

impl Default for StackingSettings {
    fn default() -> StackingSettings {
        StackingSettings {
            bayer_override: None,
            reference: None,
            clipping: SigmaClipping::default(),
            normalizes: true,
            makes_rejection_map: false,
            corrects_cosmetics: true,
            trail_removal: TrailRemoval::Automatic,
            project_masters: None,
            premade_masters: PremadeMasters::default(),
            add_built_masters_to: None,
            built_master_name_prefix: None,
            built_master_names: BTreeMap::new(),
            cache_directory: None,
            saves_disk_space: false,
            variants: Vec::new(),
            analysis: None,
            mosaic: None,
        }
    }
}

impl StackingSettings {
    /// Whether the masters a run builds outlive it: they go to the project's `masters` folder or into the library. Without
    /// either, a masters-only run keeps nothing.
    pub fn keeps_built_masters(&self) -> bool {
        self.project_masters.is_some() || self.add_built_masters_to.is_some()
    }
}
