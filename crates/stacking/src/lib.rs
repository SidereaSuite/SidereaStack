//! Multi-frame stacking pipeline of Siderea Stack: calibration, alignment, integration (Swift: SidereaStacking). Depends on stack-core and stack-io (stack-astrometry is not needed yet: the plate-solving reference is a later ticket).

pub mod alignment;
pub mod alignment_report;
pub mod analysis_presumption;
pub mod analysis_settings;
pub mod calibration_math;
pub mod calibration_matrix;
pub mod calibration_sets;
pub mod calibration_step;
pub mod cancellation;
pub mod capture_clock;
pub mod debayer_step;
pub mod error;
pub mod folder_size;
pub mod frame_analysis;
pub mod frame_analysis_store;
pub mod frame_analyzer;
pub mod frame_assessment;
pub mod frame_import;
pub mod frame_listing;
pub mod frame_project;
pub mod frame_project_file;
pub mod frame_relink;
pub mod frame_review;
pub mod frame_table;
pub mod image_content;
pub mod integration_step;
pub mod l10n;
pub mod log_text;
pub mod loupe;
pub mod master_frame_step;
pub mod master_library;
pub mod master_listing;
pub mod master_matching;
pub mod master_naming;
pub mod master_validity;
pub mod mosaic;
pub mod mosaic_tile;
pub mod night_chart;
pub mod parked_frame_notes;
pub mod pipeline_analysis;
pub mod pipeline_masters;
pub mod pipeline_plan;
pub mod pipeline_variants;
pub mod plan_variant;
pub mod plate_solve_store;
pub mod preview_stretch_groups;
pub mod project_cache;
pub mod project_copy;
pub mod project_export_overlay;
pub mod project_folder;
pub mod project_logs;
pub mod project_masters;
pub mod project_results;
pub mod project_stack_run;
pub mod project_stack_settings;
pub mod raw_conversion_step;
pub mod recent_projects;
pub mod reference_solver;
pub mod reference_world;
pub mod report;
pub mod run_progress;
pub mod session_calibration;
pub mod session_editing;
pub mod session_manager;
pub mod session_migration;
pub mod sessions;
pub mod sigma_clipping;
pub mod stack_basis;
pub mod stack_queue;
pub mod stack_queue_estimate;
pub mod stack_queue_file;
pub mod stack_queue_runner;
pub mod stack_reference;
pub mod stack_start_blocker;
pub mod stack_summary;
pub mod stack_variant;
pub mod stack_variant_adoption;
pub mod stack_variant_cells;
pub mod stacking_checks;
pub mod stacking_log;
pub mod stacking_log_header;
pub mod stacking_log_writer;
pub mod stacking_pipeline;
pub mod stacking_session;
pub mod stacking_settings;
pub mod stacking_space;
pub mod step;
pub mod step_cache;
pub mod swift_json;
pub mod text_order;
pub mod tile_stack_step;
pub mod time;
pub mod trail_detection;
pub mod trail_removal_step;
pub mod undo_history;
pub mod untrusted_path;

pub use alignment::{AlignmentStep, StarMatcher};
pub use alignment_report::{
    AlignmentGeometry, AlignmentResults, AlignmentStatus, FrameAlignment, FrameNormalization,
    ReferenceChoice,
};
pub use analysis_presumption::AnalysisPresumption;
pub use analysis_settings::AnalysisSettings;
pub use calibration_math::{CalibrationMath, MINIMUM_FLAT_VALUE};
pub use calibration_matrix::{CalibrationMatrix, CellId, Origin};
pub use calibration_sets::{
    CalibrationCellState, CalibrationLookup, DarkMatch, ExposureGroup, FrameSet, FrameSets,
    LightSet, MasterSlot,
};
pub use calibration_step::CalibrationStep;
pub use cancellation::CancellationFlag;
pub use debayer_step::DebayerStep;
pub use error::StackingError;
pub use folder_size::{FileSize, FolderSize};
pub use frame_analysis::{
    FrameAnalysis, FrameAnalysisOutcome, FrameMeasurement, FrameMetrics, StarMark,
};
pub use frame_analysis_store::{AnalysisStamp, FrameAnalysisStore};
pub use frame_analyzer::FrameAnalyzer;
pub use frame_assessment::{AnalysisGroupKey, AnalysisMetric, AnalysisReason, FrameAssessment};
pub use frame_import::{FrameImport, UnrecognizedFrames};
pub use frame_listing::{FrameListing, FrameSelection};
pub use frame_project::{FrameEntry, FrameProject, MissingFrame};
pub use frame_project_file::{
    CURRENT_FILE_VERSION, FileBookmarking, FrameProjectFileError, NoBookmarks,
};
pub use frame_relink::{FrameRelink, RelinkFound, RelinkMatch};
pub use frame_review::FrameReview;
pub use frame_table::{FrameStatus, FrameTable, FrameTableFilter, FrameTableInputs, FrameTableRow};
pub use image_content::{ImageContent, ImageContentRow, SolvedField};
pub use integration_step::{IntegrationResult, IntegrationStep};
pub use log_text::LogText;
pub use loupe::{Loupe, LoupeMode, LoupeRegion};
pub use master_frame_step::{MasterFrameKind, MasterFrameStep};
pub use master_library::{MasterEntry, MasterKind, MasterLibrary, MasterLibraryError};
pub use master_listing::{MasterListRow, MasterListSection, MasterListing};
pub use master_matching::{
    MasterChoice, MasterFiles, MasterMatch, MasterMatchReason, MasterMatchReference, MasterMatcher,
    MasterSuggestion, MatchCriterion, MatchOutcome, PremadeMasters,
};
pub use master_naming::MasterNaming;
pub use master_validity::MasterValidity;
pub use mosaic::settings::{MosaicInfo, MosaicLimits, MosaicSettings};
pub use mosaic_tile::MosaicTile;
pub use night_chart::{AudioGraph, AxisLabel, LabelAlignment, LimitStep, NightChart, TimeLabel};
pub use parked_frame_notes::ParkedFrameNotes;
pub use pipeline_masters::{BuiltFile, Masters, RunFiles, prepare_masters, save_masters};
pub use pipeline_plan::{LightGroup, Plan};
pub use plate_solve_store::{
    PlateSolveOutcome, PlateSolveStore, SolveFailureRecord, SolveUserHints, SolvedPlate,
    StoredPlateSolve,
};
pub use preview_stretch_groups::{PreviewStretchGroups, PreviewStretchLight};
pub use project_cache::{CacheSizes, ProjectCache};
pub use project_folder::{ProjectFolder, SizeBreakdown, SizePart};
pub use project_logs::ProjectLogs;
pub use project_masters::{MasterOrigin, ProjectMasters};
pub use project_results::{ProjectResults, ResultFile, ResultName, VariantResult};
pub use project_stack_run::{ProjectRunError, ProjectStackRun};
pub use project_stack_settings::ProjectStackSettings;
pub use raw_conversion_step::RawConversionStep;
pub use recent_projects::{RecentProject, RecentProjects};
pub use reference_solver::{ReferenceSolver, SolveAnswer, SolveFunction, SolveRequest};
pub use reference_world::{ReferenceWorld, TilePlate};
pub use run_progress::RunProgress;
pub use session_calibration::{FlatPick, SessionMap, SessionOverview};
pub use session_editing::FlatOverrideKey;
pub use session_manager::{
    CalibrationLine, CalibrationPart, FrameSetLine, MergeTarget, SessionAction, SessionDetail,
    SessionKind, SessionManager, SessionRow, SessionTile, TileId, WithoutFlat,
};
pub use sessions::{CaptureScope, CaptureSession, SessionChoiceMode, SessionSortKey};
pub use sigma_clipping::{ClipResult, SigmaClipping};
pub use stack_basis::{BasisCalibration, BasisGroup, StackBasis, StackRunEvents};
pub use stack_reference::{ReferenceBlocker, StackReference};
pub use stack_start_blocker::StackStartBlocker;
pub use stack_summary::{FilterLine, GroupLine, LightColors, LightFormat, StackSummary};
pub use stack_variant::{
    StackVariant, StackVariantInfo, StackVariantRun, VariantChoice, VariantSlot,
};
pub use stack_variant_adoption::VariantAdoption;
pub use stacking_checks::{StackingWarning, WarningSeverity};
pub use stacking_log::{LogClock, Outcome, StackingLog};
pub use stacking_log_header::StackingLogHeader;
pub use stacking_log_writer::StackingLogWriter;
pub use stacking_pipeline::{BuiltMaster, StackedResult, StackingPipeline};
pub use stacking_session::{
    FrameGroup, FrameGroupSummary, FrameInfo, SessionFrame, StackingSession,
};
pub use stacking_settings::{StackingSettings, TrailRemoval};
pub use stacking_space::{
    CachedStep, FixedVolumeSpace, SpaceEstimate, SpacePlan, SpaceStep, StackingSpace, VolumeSpace,
    VolumeSpaceProviding,
};
pub use step::{
    EventSink, FrameRejection, StackingContext, StackingEvent, StackingRun, StackingStep,
    StepLabel, StepVariant,
};
pub use step_cache::StepRecord;
pub use tile_stack_step::TileStackStep;
pub use trail_detection::{Trail, TrailDetector, TrailSegment, masked_by_trails, masking_trails};
pub use trail_removal_step::TrailRemovalStep;
pub use undo_history::UndoHistory;

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {}
}
