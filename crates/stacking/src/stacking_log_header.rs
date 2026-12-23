//! Swift: `StackingLogHeader`. What a stacking log says about the run before anything happens: the run settings and the frame
//! groups it works on. Derived from the session's headers and the settings alone, so it is cheap and needs no pixels.
//!
//! The trail removal decision per filter is computed here from the light sets (Swift:
//! `StackingPipeline.trailRemoval(for:settings:)`, which reads the same sets of the pipeline's plan); a mosaic asks the pipeline's
//! plan itself, which has the tiles (SIDEREA-255).

use std::collections::BTreeSet;

use stack_core::Interpolation;

use crate::alignment::AlignmentStep;
use crate::calibration_sets::{FrameSet, FrameSets, MasterSlot};
use crate::master_library::{MasterKind, is_master};
use crate::master_naming::MasterNaming;
use crate::session_calibration::SessionMap;
use crate::sessions::CaptureSession;
use crate::stack_variant::VariantChoice;
use crate::stacking_pipeline::StackingPipeline;
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::stacking_settings::{StackingSettings, TrailRemoval};
use crate::trail_removal_step::TrailRemovalStep;

/// A labelled line, "Rejection : Sigma clipping, ...".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    pub value: String,
}

impl Entry {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Entry {
        Entry {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// One frame group as the log lists it, like WBPP's "Group of 25 Flat frames".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub title: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackingLogHeader {
    pub app_version: Option<String>,
    pub project_name: Option<String>,
    pub run_type: String,
    pub settings: Vec<Entry>,
    pub groups: Vec<Group>,
}

/// Whether the trail removal runs for the lights of one filter (Swift: `TrailRemovalDecision`).
struct TrailRemovalDecision {
    /// The filter the line names; `None` while the lights have one filter or none.
    filter: Option<String>,
    lights: usize,
    runs: bool,
    /// The title of the mosaic tile the lights are of; `None` for a plain stack.
    tile: Option<String>,
}

impl StackingLogHeader {
    /// `session` is what the run stacks (without excluded frames); `settings` are the ones the run starts with, premade masters
    /// included.
    pub fn new(
        session: &StackingSession,
        settings: &StackingSettings,
        project_name: Option<&str>,
        app_version: Option<&str>,
    ) -> StackingLogHeader {
        let run_type = if session.builds_masters_only() {
            "Build masters (no lights)"
        } else {
            "Stack"
        };
        // A group that falls into several sets (filters, exposure times, sessions) is listed set by set, like the run works on it.
        let sets = session.frame_sets();
        let map = &session.session_map;
        // The set's label, followed by the file label of its session(s) (the night, in no language in particular: the header is the
        // log's fixed English part).
        let tagged = |label: Option<String>, session_id: Option<String>| -> Option<String> {
            let Some(title) = session_id.and_then(|id| map.label_of_key(&id)) else {
                return label;
            };
            Some(
                [label, Some(title)]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        };
        let mut groups: Vec<Group> = Vec::new();
        let mut add = |group: FrameGroup, listed: Vec<(Option<String>, Vec<SessionFrame>)>| {
            let several = listed.len() > 1;
            for (label, frames) in &listed {
                if frames.is_empty() {
                    continue;
                }
                let set = several.then(|| label.clone().unwrap_or_else(|| "-".to_string()));
                groups.push(Self::group(group, frames, set.as_deref()));
            }
        };
        add(
            FrameGroup::Lights,
            sets.lights
                .iter()
                .flat_map(|light| {
                    let mut sessions: Vec<Option<String>> = Vec::new();
                    for group in &light.groups {
                        let id = group.session();
                        if !sessions.contains(&id) {
                            sessions.push(id);
                        }
                    }
                    sessions
                        .into_iter()
                        .map(|id| {
                            let frames: Vec<SessionFrame> = light
                                .groups
                                .iter()
                                .filter(|group| group.session() == id)
                                .flat_map(|group| group.frames.iter().cloned())
                                .collect();
                            (tagged(light.filter.clone(), id), frames)
                        })
                        .collect::<Vec<_>>()
                })
                .collect(),
        );
        add(
            FrameGroup::Darks,
            sets.darks
                .iter()
                .map(|set| {
                    (
                        tagged(
                            set.label.as_ref().map(|label| format!("{label} s")),
                            set.session(),
                        ),
                        set.frames.clone(),
                    )
                })
                .collect(),
        );
        add(
            FrameGroup::Flats,
            sets.flats
                .iter()
                .map(|set| (tagged(set.label.clone(), set.session()), set.frames.clone()))
                .collect(),
        );
        add(
            FrameGroup::Bias,
            if sets.bias_sets.is_empty() {
                vec![(None, Vec::new())]
            } else {
                sets.bias_sets
                    .iter()
                    .map(|set| (tagged(None, set.session()), set.frames.clone()))
                    .collect()
            },
        );
        StackingLogHeader {
            app_version: app_version.map(str::to_string),
            project_name: project_name.map(str::to_string),
            run_type: run_type.to_string(),
            settings: Self::setting_entries(session, settings),
            groups,
        }
    }

    // MARK: Settings

    fn setting_entries(session: &StackingSession, settings: &StackingSettings) -> Vec<Entry> {
        let clipping = &settings.clipping;
        let mut entries = vec![
            Entry::new(
                "Rejection",
                format!(
                    "Sigma clipping, low {}σ, high {}σ, at most {} rounds",
                    Self::number(f64::from(clipping.low_sigma), 2),
                    Self::number(f64::from(clipping.high_sigma), 2),
                    clipping.max_iterations
                ),
            ),
            Entry::new("Normalization", on_off(settings.normalizes)),
            Entry::new("Rejection map", on_off(settings.makes_rejection_map)),
            Entry::new("Cosmetic correction", on_off(settings.corrects_cosmetics)),
            Entry::new(
                "Interpolation",
                if AlignmentStep::default().interpolation == Interpolation::Bilinear {
                    "bilinear"
                } else {
                    "Lanczos3"
                },
            ),
            Entry::new(
                "Bayer pattern",
                settings.bayer_override.map_or_else(
                    || "from the file headers".to_string(),
                    |pattern| format!("{} (chosen)", pattern.as_str().to_uppercase()),
                ),
            ),
            Entry::new(
                "Reference frame",
                settings.reference.as_ref().map_or_else(
                    || {
                        if settings.analysis.is_none() {
                            "chosen automatically".to_string()
                        } else {
                            "chosen by the frame analysis (falls back to the alignment's own choice when no light could be assessed)".to_string()
                        }
                    },
                    |reference| file_name(reference),
                ),
            ),
            Entry::new(
                "Cache",
                if settings.cache_directory.is_none() {
                    "off (temporary working folder, removed after the run)"
                } else {
                    "project cache"
                },
            ),
        ];
        // After the cosmetic correction.
        let trail_entries = Self::trail_removal_entries(session, settings);
        entries.splice(4..4, trail_entries);
        entries.splice(0..0, Self::mosaic_entries(session, settings));
        entries.splice(0..0, Self::variant_entries(session, settings));

        // Without lights nothing is calibrated, so premade masters play no part.
        let premade = if session[FrameGroup::Lights].is_empty() {
            Default::default()
        } else {
            settings.premade_masters.clone()
        };
        let sets = session.frame_sets();
        let map = &session.session_map;
        // A line per master slot: the sets of frames, and the slots a finished master serves that no frames are there for.
        let mut master_entries =
            |kind: MasterKind, name: &str, listed: Vec<(MasterSlot, Vec<SessionFrame>)>| {
                let mut slots = listed;
                for slot in premade.files.keys() {
                    if slot.kind == kind && !slots.iter().any(|(listed, _)| listed == slot) {
                        slots.push((slot.clone(), Vec::new()));
                    }
                }
                if slots.is_empty() {
                    entries.push(Entry::new(name, "none"));
                }
                let several = slots.len() > 1;
                for (slot, frames) in &slots {
                    let mut label = if several {
                        format!(
                            "{name} {}",
                            slot.detail().unwrap_or_else(|| "-".to_string())
                        )
                    } else {
                        name.to_string()
                    };
                    if let Some(title) = slot.session.as_ref().and_then(|id| map.label_of_key(id)) {
                        label.push_str(&format!(" · {title}"));
                    }
                    entries.push(Entry::new(
                        label,
                        Self::master_source(
                            premade.file_for(slot, true).map(|file| file_name(file)),
                            frames,
                        ),
                    ));
                }
            };
        master_entries(
            MasterKind::Bias,
            "Master bias",
            sets.bias_sets
                .iter()
                .map(|set| {
                    (
                        MasterSlot::new(MasterKind::Bias, None, set.session().as_deref()),
                        set.frames.clone(),
                    )
                })
                .collect(),
        );
        master_entries(
            MasterKind::Dark,
            "Master dark",
            Self::slots_of(&sets.darks, MasterKind::Dark),
        );
        master_entries(
            MasterKind::Flat,
            "Master flat",
            Self::slots_of(&sets.flats, MasterKind::Flat),
        );
        let mut kept: Vec<String> = Vec::new();
        if let Some(folder) = &settings.project_masters {
            kept.push(format!("saved to {}", file_name(&folder.url)));
        }
        if settings.add_built_masters_to.is_some() {
            kept.push("added to the master library".to_string());
        }
        entries.push(Entry::new(
            "Built masters",
            if kept.is_empty() {
                "not kept".to_string()
            } else {
                kept.join(", ")
            },
        ));
        for (slot, typed) in &settings.built_master_names {
            let name = MasterNaming::sanitized_default(typed);
            if !name.is_empty() {
                let session_title = slot.session.as_ref().and_then(|id| map.label_of_key(id));
                entries.push(Entry::new(
                    format!(
                        "Master name {}",
                        slot.title_with_session(session_title.as_deref())
                    ),
                    name,
                ));
            }
        }
        entries
    }

    /// The mode of a mosaic run and its tiles (SIDEREA-156): "Mode : mosaic (3 tiles, reference tile Tile 2)", then a line per tile with
    /// its lights and, where the headers already tell, its reference frame. What a mosaic made of the tiles is told by notes of the run.
    fn mosaic_entries(session: &StackingSession, settings: &StackingSettings) -> Vec<Entry> {
        let Some(summary) = StackingPipeline::mosaic_log_summary(session, settings) else {
            return Vec::new();
        };
        let count = summary.tiles.len();
        let mut mode = format!(
            "mosaic ({count} {}",
            if count == 1 { "tile" } else { "tiles" }
        );
        if let Some(reference) = &summary.reference_tile {
            mode.push_str(&format!(", reference tile {reference}"));
        }
        mode.push(')');
        std::iter::once(Entry::new("Mode", mode))
            .chain(summary.tiles.iter().map(|tile| {
                Entry::new(
                    tile.label.clone(),
                    format!(
                        "{} {}, reference {}",
                        tile.lights,
                        if tile.lights == 1 { "light" } else { "lights" },
                        tile.reference
                    ),
                )
            }))
            .collect()
    }

    /// A line per stack variant (SIDEREA-159) with what it takes instead of the project's calibration: "Variant Old flats : Flat CL ·
    /// 2026-04-20 → frames of 2026-04-21; Dark 60 → none", and "lights of 2026-04-20" first where it chooses its sessions. What it
    /// actually changes is told by the steps of the run.
    fn variant_entries(session: &StackingSession, settings: &StackingSettings) -> Vec<Entry> {
        let map = &session.session_map;
        let session_label = |key: Option<&str>| -> String {
            key.and_then(|key| map.label_of_key(key))
                .unwrap_or_else(|| "All Sessions".to_string())
        };
        settings
            .variants
            .iter()
            .map(|run| {
                let cells: Vec<String> = run
                    .variant
                    .choices()
                    .keys()
                    .map(|slot| {
                        let title = slot.master_slot().title_with_session(
                            slot.session
                                .as_deref()
                                .and_then(|key| map.label_of_key(key))
                                .as_deref(),
                        );
                        match run.variant.choice(slot) {
                            VariantChoice::Frames { session, label } => format!(
                                "{title} → frames of {}{}",
                                session_label(session.as_deref()),
                                label.map(|label| format!(" ({label})")).unwrap_or_default()
                            ),
                            VariantChoice::Master(id) => format!("{title} → master {id}"),
                            VariantChoice::None => format!("{title} → none"),
                            VariantChoice::Project => title,
                        }
                    })
                    .collect();
                // The sessions it stacks (SIDEREA-225), named by their file labels as the variant's own frames know them.
                let mut parts: Vec<String> = Vec::new();
                if let Some(chosen) = run.variant.light_sessions() {
                    let own = run
                        .session
                        .as_ref()
                        .map_or(map, |session| &session.session_map);
                    let labels: Vec<String> = chosen
                        .iter()
                        .map(|id| {
                            own.labels
                                .get(id)
                                .or_else(|| map.labels.get(id))
                                .cloned()
                                .or_else(|| CaptureSession::night_of_id(id))
                                .unwrap_or_else(|| id.clone())
                        })
                        .collect();
                    parts.push(if labels.is_empty() {
                        "no lights".to_string()
                    } else {
                        format!("lights of {}", labels.join(", "))
                    });
                }
                parts.extend(cells);
                Entry::new(
                    format!("Variant {}", run.variant.name),
                    if parts.is_empty() {
                        "same as the project".to_string()
                    } else {
                        parts.join("; ")
                    },
                )
            })
            .collect()
    }

    fn slots_of(sets: &[FrameSet], kind: MasterKind) -> Vec<(MasterSlot, Vec<SessionFrame>)> {
        sets.iter()
            .map(|set| {
                (
                    MasterSlot::new(kind, set.label.as_deref(), set.session().as_deref()),
                    set.frames.clone(),
                )
            })
            .collect()
    }

    /// Whether the trails of satellites and aircraft are removed, per filter where the lights have several: the automatic setting
    /// decides by the number of lights of the filter, which the line names, and says why a filter is left out: too few lights to
    /// tell a trail from a fixed line, or enough for the sigma clipping.
    fn trail_removal_entries(session: &StackingSession, settings: &StackingSettings) -> Vec<Entry> {
        let (lower, upper) = (
            TrailRemovalStep::AUTOMATIC_FROM_LIGHTS,
            TrailRemovalStep::AUTOMATIC_BELOW_LIGHTS,
        );
        Self::trail_removal_decisions(session, settings)
            .into_iter()
            .map(|decision| {
                let lights = decision.lights;
                let value = match settings.trail_removal {
                    TrailRemoval::Off => "off".to_string(),
                    TrailRemoval::Automatic if decision.runs => {
                        format!("on ({lights} lights, fewer than {upper})")
                    }
                    TrailRemoval::Automatic if lights < lower => {
                        format!("off ({lights} lights, too few to tell a trail from a fixed line)")
                    }
                    TrailRemoval::Automatic => {
                        format!("off ({lights} lights, from {upper} on the sigma clipping rejects trails)")
                    }
                };
                // "Trail removal CL · Tile 3": the filter follows the name, the tile the filter (SIDEREA-156).
                let label = format!(
                    "Trail removal{}{}",
                    decision
                        .filter
                        .map_or_else(String::new, |filter| format!(" {filter}")),
                    decision
                        .tile
                        .map_or_else(String::new, |tile| format!("{}{tile}", SessionMap::SEPARATOR))
                );
                Entry::new(label, value)
            })
            .collect()
    }

    /// What the trail removal does in a run of this session, per filter of the lights (one entry while there is one filter or
    /// none): how many lights it has and whether the step runs for them. Empty without lights. The plan of the pipeline works on the
    /// frames that fit the size of the first light, the biggest filter first.
    fn trail_removal_decisions(
        session: &StackingSession,
        settings: &StackingSettings,
    ) -> Vec<TrailRemovalDecision> {
        // A mosaic has a unit per tile of a filter, which only the pipeline's plan knows.
        if settings.mosaic.is_some() {
            return StackingPipeline::trail_removal(session, settings)
                .into_iter()
                .map(|decision| TrailRemovalDecision {
                    filter: decision.filter,
                    lights: decision.lights,
                    runs: decision.runs,
                    tile: decision.tile,
                })
                .collect();
        }
        let all_lights = &session[FrameGroup::Lights];
        let Some(first) = all_lights.first() else {
            return Vec::new();
        };
        let usable: Vec<SessionFrame> = all_lights
            .iter()
            .filter(|frame| StackingSession::matches(frame, first))
            .cloned()
            .collect();
        let fitting = |group: FrameGroup| -> Vec<SessionFrame> {
            session[group]
                .iter()
                .filter(|frame| StackingSession::matches(frame, first))
                .cloned()
                .collect()
        };
        let sets = FrameSets::new(
            &usable,
            &fitting(FrameGroup::Darks),
            &fitting(FrameGroup::Flats),
            &fitting(FrameGroup::Bias),
            &session.session_map,
        );
        // The biggest first (the order is stable for sets of the same size).
        let mut light_sets: Vec<_> = sets.lights.iter().collect();
        light_sets.sort_by_key(|set| std::cmp::Reverse(set.frames().len()));
        let multiple_filters = light_sets.len() > 1;
        light_sets
            .into_iter()
            .map(|set| {
                let lights = set.frames().len();
                TrailRemovalDecision {
                    filter: multiple_filters.then(|| {
                        set.filter
                            .clone()
                            .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string())
                    }),
                    lights,
                    runs: settings.trail_removal == TrailRemoval::Automatic
                        && TrailRemovalStep::runs_automatically(lights),
                    tile: None,
                }
            })
            .collect()
    }

    fn master_source(premade: Option<String>, frames: &[SessionFrame]) -> String {
        if let Some(file) = premade {
            return format!("{file} (premade)");
        }
        if frames.is_empty() {
            return "none".to_string();
        }
        if frames.len() == 1 && is_master(&frames[0].info.metadata) {
            return format!(
                "{} (single master file, used as it is)",
                file_name(&frames[0].url)
            );
        }
        "built from the project's frames".to_string()
    }

    // MARK: Groups

    fn group(group: FrameGroup, frames: &[SessionFrame], set: Option<&str>) -> Group {
        let metadata: Vec<_> = frames.iter().map(|frame| &frame.info.metadata).collect();
        let mut entries: Vec<Entry> = Vec::new();
        let sizes = distinct(
            frames
                .iter()
                .map(|frame| format!("{}x{}", frame.info.width, frame.info.height))
                .collect(),
        );
        entries.push(Entry::new("SIZE", list(&sizes)));
        entries.push(Entry::new("Color", Self::color(frames)));
        let mut exposure_times: Vec<f64> =
            metadata.iter().filter_map(|m| m.exposure_time).collect();
        exposure_times.sort_by(f64::total_cmp);
        let exposures = distinct(
            exposure_times
                .iter()
                .map(|exposure| format!("{}s", Self::number(*exposure, 3)))
                .collect(),
        );
        if !exposures.is_empty() {
            entries.push(Entry::new("Exposure", list(&exposures)));
        }
        let mut gain_values: Vec<f64> = metadata.iter().filter_map(|m| m.gain).collect();
        gain_values.sort_by(f64::total_cmp);
        let gains = distinct(
            gain_values
                .iter()
                .map(|gain| Self::number(*gain, 3))
                .collect(),
        );
        if !gains.is_empty() {
            entries.push(Entry::new("Gain", list(&gains)));
        }
        let temperatures: Vec<f64> = metadata
            .iter()
            .filter_map(|m| m.sensor_temperature)
            .collect();
        if let (Some(low), Some(high)) = (
            temperatures.iter().copied().min_by(f64::total_cmp),
            temperatures.iter().copied().max_by(f64::total_cmp),
        ) {
            // Sensor temperature wobbles around its setpoint, so a range says more than a list of readings.
            entries.push(Entry::new(
                "Temperature",
                if low == high {
                    format!("{} °C", Self::number(low, 1))
                } else {
                    format!("{} … {} °C", Self::number(low, 1), Self::number(high, 1))
                },
            ));
        }
        let filters = distinct(
            metadata
                .iter()
                .filter_map(|m| m.filter.clone())
                .filter(|filter| !filter.is_empty())
                .collect(),
        );
        if !filters.is_empty() {
            entries.push(Entry::new("Filter", list(&filters)));
        }
        let suffix = set.map_or_else(String::new, |set| format!(" ({set})"));
        Group {
            title: format!("Group of {} {} frames{suffix}", frames.len(), group.name()),
            entries,
        }
    }

    /// "Mono", "RGB" or, for undebayered colour sensors, "CFA (RGGB)".
    fn color(frames: &[SessionFrame]) -> String {
        let kinds = distinct(
            frames
                .iter()
                .map(|frame| {
                    if frame.info.channel_count != 1 {
                        "RGB".to_string()
                    } else {
                        frame.info.metadata.bayer_pattern.map_or_else(
                            || "Mono".to_string(),
                            |pattern| format!("CFA ({})", pattern.as_str().to_uppercase()),
                        )
                    }
                })
                .collect(),
        );
        list(&kinds)
    }

    /// Up to `decimals` digits, without trailing zeros: 180, 1.56, -10.5.
    pub fn number(value: f64, decimals: usize) -> String {
        let mut text = format!("{value:.decimals$}");
        if text.contains('.') {
            while text.ends_with('0') {
                text.pop();
            }
            if text.ends_with('.') {
                text.pop();
            }
        }
        if text == "-0" { "0".to_string() } else { text }
    }
}

// MARK: Formatting

/// The values in first-seen order, each once.
fn distinct(values: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

/// One value as it is, several in brackets like WBPP's "[1.50s, 1.56s]".
fn list(values: &[String]) -> String {
    if values.len() == 1 {
        values[0].clone()
    } else {
        format!("[{}]", values.join(", "))
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

/// The last component of a path (Swift: `lastPathComponent`).
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}
