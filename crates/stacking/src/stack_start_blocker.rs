//! Why the Stack step's Start button is disabled (Swift: `StackStartBlocker.swift`, SIDEREA-131): a disabled button that says
//! nothing leaves the user guessing. `None` from `reason` means the run can start. Pure, so the sentence and its order of
//! precedence are tested.
use crate::l10n::tr;

/// Why a run cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StackStartBlocker {
    /// A run is going; the button is Cancel then, so the app shows no reason for it.
    Running,
    /// The headers of added frames are still being read.
    Importing,
    /// The mosaic mode has an error (SIDEREA-156): the sentence is the first error of `MosaicChecks`.
    Mosaic(String),
    /// The project has no frame to stack: none added, or all excluded.
    NothingToStack,
    /// There are frames, but none of them gives the run work (for example only darks that a finished master already replaces).
    NothingToDo,
}

impl StackStartBlocker {
    /// `mosaic_error` is the first error of the mosaic checks (`MosaicChecks.blockingMessage`), `None` outside the mosaic mode and
    /// when there is none.
    pub fn reason(
        is_running: bool,
        is_importing: bool,
        stacked_frame_count: usize,
        has_work: bool,
        mosaic_error: Option<&str>,
    ) -> Option<StackStartBlocker> {
        if is_running {
            return Some(StackStartBlocker::Running);
        }
        if is_importing {
            return Some(StackStartBlocker::Importing);
        }
        if let Some(message) = mosaic_error {
            return Some(StackStartBlocker::Mosaic(message.to_string()));
        }
        if stacked_frame_count == 0 {
            return Some(StackStartBlocker::NothingToStack);
        }
        (!has_work).then_some(StackStartBlocker::NothingToDo)
    }

    /// The sentence the tooltip, the hint line and VoiceOver use.
    pub fn message(&self) -> String {
        match self {
            StackStartBlocker::Running => tr("A stack is running. Cancel it first."),
            StackStartBlocker::Importing => {
                tr("Frames are still being added. Wait until they are read, or cancel adding them.")
            }
            StackStartBlocker::Mosaic(message) => message.clone(),
            StackStartBlocker::NothingToStack => tr(
                "There is nothing to stack. Add frames, or put excluded ones back, in the Frames step.",
            ),
            StackStartBlocker::NothingToDo => tr(
                "The frames give the run nothing to do. Add light frames, or calibration frames that still need a master, in the Frames step.",
            ),
        }
    }

    /// The name of the reason in the reference view ("running", "importing", "mosaic", "nothingToStack", "nothingToDo").
    pub fn raw_value(&self) -> &'static str {
        match self {
            StackStartBlocker::Running => "running",
            StackStartBlocker::Importing => "importing",
            StackStartBlocker::Mosaic(_) => "mosaic",
            StackStartBlocker::NothingToStack => "nothingToStack",
            StackStartBlocker::NothingToDo => "nothingToDo",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn reason(
        running: bool,
        importing: bool,
        count: usize,
        work: bool,
    ) -> Option<StackStartBlocker> {
        StackStartBlocker::reason(running, importing, count, work, None)
    }

    #[test]
    fn nothing_blocks_a_run_that_has_frames_and_work() {
        assert_eq!(reason(false, false, 12, true), None);
    }

    #[test]
    fn a_run_in_progress_comes_first() {
        assert_eq!(
            reason(true, true, 0, false),
            Some(StackStartBlocker::Running)
        );
    }

    #[test]
    fn frames_being_added_block_before_anything_about_the_frames_is_known() {
        assert_eq!(
            reason(false, true, 0, false),
            Some(StackStartBlocker::Importing)
        );
    }

    #[test]
    fn no_frames_means_nothing_to_stack() {
        assert_eq!(
            reason(false, false, 0, false),
            Some(StackStartBlocker::NothingToStack)
        );
    }

    #[test]
    fn frames_without_work_mean_nothing_to_do() {
        assert_eq!(
            reason(false, false, 5, false),
            Some(StackStartBlocker::NothingToDo)
        );
    }

    #[test]
    fn a_mosaic_error_blocks_after_importing_and_before_the_frame_checks() {
        let error = Some("Tile 2 is not solved.");
        let mosaic = |running, importing, count, work| {
            StackStartBlocker::reason(running, importing, count, work, error)
        };
        let blocked = Some(StackStartBlocker::Mosaic("Tile 2 is not solved.".into()));
        assert_eq!(mosaic(false, false, 12, true), blocked);
        assert_eq!(
            mosaic(true, false, 12, true),
            Some(StackStartBlocker::Running)
        );
        assert_eq!(
            mosaic(false, true, 12, true),
            Some(StackStartBlocker::Importing)
        );
        assert_eq!(mosaic(false, false, 0, false), blocked);
        assert_eq!(
            StackStartBlocker::Mosaic("Tile 2 is not solved.".into()).message(),
            "Tile 2 is not solved."
        );
        assert_eq!(reason(false, false, 12, true), None);
    }

    #[test]
    fn every_reason_says_what_to_do_next() {
        let all = [
            StackStartBlocker::Running,
            StackStartBlocker::Importing,
            StackStartBlocker::Mosaic("A mosaic needs at least two tiles.".into()),
            StackStartBlocker::NothingToStack,
            StackStartBlocker::NothingToDo,
        ];
        for blocker in &all {
            assert!(!blocker.message().is_empty());
        }
        let distinct: BTreeSet<String> = all.iter().map(StackStartBlocker::message).collect();
        assert_eq!(distinct.len(), all.len());
    }
}
