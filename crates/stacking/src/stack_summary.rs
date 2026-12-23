//! What the Stack step lists of the frames a run would take (Swift: `StackSummary.swift`): the frames per group, the lights per filter
//! with their total exposure, and how many sessions the stack's frames are in. Pure and header-only; frames the user excluded (alone
//! or with their session) are not counted but reported next to the group they left. The step bar's counts, the checks and the run all
//! read `FrameProject::stacked_session`, so this agrees with them.

use stack_core::BayerPattern;

use crate::frame_listing::FrameListing;
use crate::frame_project::FrameProject;
use crate::session_manager::SessionManager;
use crate::stacking_session::{FrameGroup, StackingSession};

/// One of the four stackable groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupLine {
    pub group: FrameGroup,
    /// Frames a stack takes: loaded and not excluded.
    pub count: usize,
    /// Frames of the group left out of the stack, loaded or missing.
    pub excluded: usize,
}

/// The colors the Format row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightColors {
    /// A one-channel mosaic with its pattern, the stack's override if the settings name one.
    Bayer(BayerPattern),
    /// One channel without a pattern.
    Mono,
    Rgb,
}

/// What the Format row shows: the first light's colors and size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightFormat {
    pub colors: LightColors,
    pub width: usize,
    pub height: usize,
}

impl LightFormat {
    /// "6248×4176".
    pub fn size_text(&self) -> String {
        format!("{}\u{00D7}{}", self.width, self.height)
    }
}

/// The lights of one filter; `filter` is `None` for lights without one.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterLine {
    pub filter: Option<String>,
    pub lights: usize,
    /// Seconds, summed over the lights that name an exposure time.
    pub total_exposure: f64,
}

impl FilterLine {
    /// "2 h", "9 h 18 min" (`SessionManager::duration_text`, the text the Manage Sessions window uses); `None` while no light names
    /// an exposure time.
    pub fn exposure_text(&self) -> Option<String> {
        (self.total_exposure > 0.0).then(|| SessionManager::duration_text(self.total_exposure))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StackSummary {
    /// Lights, darks, flats and bias, in that order, also when a group is empty.
    pub groups: Vec<GroupLine>,
    /// By filter, lights without one first; empty without lights.
    pub filters: Vec<FilterLine>,
    /// The sessions the stack's lights are in; 0 while they count as one session (`SessionMap::is_empty`).
    pub sessions: usize,
    /// Colors and size of the first light; `None` without lights.
    pub format: Option<LightFormat>,
}

impl StackSummary {
    /// `bayer_override` is the pattern the stack settings force on mosaics, which the format shows instead of the header's. The
    /// listing writes English (Swift passes a locale).
    pub fn of(project: &FrameProject, bayer_override: Option<BayerPattern>) -> StackSummary {
        let listed = FrameListing::groups_of(project);
        let groups = FrameGroup::STACKABLE
            .into_iter()
            .map(|group| {
                let line = listed.iter().find(|line| line.group == group);
                GroupLine {
                    group,
                    count: line.map_or(0, |line| line.stacked_count()),
                    excluded: line.map_or(0, |line| line.excluded_count()),
                }
            })
            .collect();
        let session: StackingSession = project.stacked_session();
        let filters = session
            .frame_sets()
            .lights
            .iter()
            .map(|set| {
                let frames = set.frames();
                FilterLine {
                    filter: set.filter.clone(),
                    lights: frames.len(),
                    total_exposure: frames
                        .iter()
                        .filter_map(|frame| frame.info.metadata.exposure_time)
                        .sum(),
                }
            })
            .collect();
        let format = session[FrameGroup::Lights].first().map(|light| {
            let colors = if light.info.channel_count == 1 {
                bayer_override
                    .or(light.info.metadata.bayer_pattern)
                    .map_or(LightColors::Mono, LightColors::Bayer)
            } else {
                LightColors::Rgb
            };
            LightFormat {
                colors,
                width: light.info.width,
                height: light.info.height,
            }
        });
        StackSummary {
            groups,
            filters,
            sessions: if session.session_map.is_empty() {
                0
            } else {
                session.session_map.order.len()
            },
            format,
        }
    }

    /// Frames a stack takes, over all groups.
    pub fn stacked_count(&self) -> usize {
        self.groups.iter().map(|line| line.count).sum()
    }

    /// Frames left out, over all groups.
    pub fn excluded_count(&self) -> usize {
        self.groups.iter().map(|line| line.excluded).sum()
    }
}
