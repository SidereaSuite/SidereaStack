//! Calibration per capture session (Swift: `SessionCalibration.swift`, SIDEREA-97/105): the `SessionMap` a stack reads and how it
//! is made from a project (`FrameProject::session_map_for`), the master slots of a stack, and the session overview of the Stack step.

use crate::l10n::{tr, trf};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::calibration_matrix::{CalibrationMatrix, CellId, Origin};
use crate::calibration_sets::{CalibrationCellState, FrameSet, FrameSets, MasterSlot};
use crate::frame_project::FrameProject;
use crate::master_library::MasterKind;
use crate::session_editing::FlatOverrideKey;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};

/// Which capture session each light, and which sessions each assigned calibration frame belong to, with the sessions' order and
/// titles. A session that is built without this knowledge (tests, a bare `StackingSession`) has an empty map and counts as one
/// session; so does a project whose lights are from one night and whose calibration frames are not assigned to sessions
/// (`FrameProject::stacked_session`), which is why a single night never shows in step names, master names or file names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionMap {
    /// The scope of every light and of every calibration frame that is assigned to sessions; a frame without an entry is in All
    /// Sessions.
    pub scopes: BTreeMap<PathBuf, CaptureScope>,
    /// The sessions the lights are in, in display order (`FrameProject::session_list`).
    pub order: Vec<String>,
    /// The title of each session in `order` and of the others the frames are assigned to.
    pub titles: BTreeMap<String, String>,
    /// The label of each of these sessions for the names of master files and library entries (`CaptureSession::file_label`): the
    /// same in every language, unlike the `titles`.
    pub labels: BTreeMap<String, String>,
    /// The lights that run without a flat (`FrameProject::flat_overrides`) in sessions the stack's lights are in. It also holds
    /// the choices for the one session of a stack that counts as one session, where the map is otherwise `is_empty`.
    pub without_flat: BTreeSet<FlatOverrideKey>,
    /// The nights (`CaptureSession::id`) whose flats nobody assigned, which the stack keeps apart by night (SIDEREA-222).
    pub auto_flat_nights: BTreeSet<String>,
}

impl SessionMap {
    /// Between a master's title and its session: "Flat CL · 20 Apr 2026".
    pub const SEPARATOR: &'static str = " · ";
    /// Between the titles of the sessions of a set: "20 Apr 2026, 21 Apr 2026".
    pub const LIST_SEPARATOR: &'static str = ", ";
    /// Between the labels of the sessions of a set in file names: "2026-04-20+2026-04-21".
    pub const LABEL_SEPARATOR: &'static str = CaptureScope::KEY_SEPARATOR;

    /// Whether the frames are told apart by session at all. A choice to run without a flat does not tell them apart.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.scopes.is_empty()
    }

    /// The title of a session or a set of sessions as a slot, a step or a set carries it (`CaptureScope::key`): the titles of its
    /// sessions in the order of the sessions, joined by ", ". `None` if a session has no title.
    pub fn title_of_key(&self, key: &str) -> Option<String> {
        let ids = self.sorted(&CaptureScope::ids_of_key(key));
        let found: Vec<&str> = ids
            .iter()
            .filter_map(|id| self.titles.get(id).map(String::as_str))
            .collect();
        (found.len() == ids.len() && !ids.is_empty()).then(|| found.join(Self::LIST_SEPARATOR))
    }

    /// The label of a session or a set of sessions for file names: the labels of its sessions sorted as text and joined by "+",
    /// so the same set is always named the same ("2026-04-20+2026-04-21"). `None` if a session has no label.
    pub fn label_of_key(&self, key: &str) -> Option<String> {
        let ids = CaptureScope::ids_of_key(key);
        let mut found: Vec<&str> = ids
            .iter()
            .filter_map(|id| self.labels.get(id).map(String::as_str))
            .collect();
        if found.len() != ids.len() || ids.is_empty() {
            return None;
        }
        found.sort_unstable();
        Some(found.join(Self::LABEL_SEPARATOR))
    }

    /// Sessions in the order of `order`; those the lights are not in come last, by id.
    pub fn sorted(&self, ids: &[String]) -> Vec<String> {
        let mut result = ids.to_vec();
        result.sort_by(|left, right| {
            let position = |id: &String| self.order.iter().position(|candidate| candidate == id);
            match (position(left), position(right)) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => left.cmp(right),
            }
        });
        result
    }
}

// MARK: - The sessions of the frames a stack is built from

impl FrameProject {
    /// The sessions of the frames a stack is built from, or an empty map while they count as one session. That is the case when the
    /// lights are in one session at most and no flat, dark or bias is assigned away from it: it then behaves exactly as before
    /// sessions existed (SIDEREA-105: one assigned to this very session is the same as one assigned to all, and a flat of another
    /// night is All Sessions, not a session). That last part holds only where the stack does not keep flats apart by night
    /// (SIDEREA-222): flats of one filter from several nights that nobody assigned are sessions of their own, unless the filter
    /// has flats assigned by hand or any lights outside a night session. As soon as the lights are in two sessions, or a
    /// calibration frame is assigned to sessions that leave out the lights' one, each light only takes the calibration frames
    /// assigned to its session or those of All Sessions. `always_told` (the stack variant of a project that tells its sessions
    /// apart, SIDEREA-225) tells them apart with fewer than two sessions of lights as well.
    pub fn session_map_for(&self, session: &StackingSession, always_told: bool) -> SessionMap {
        let scopes = self.capture_scope_map();
        let mut map = SessionMap::default();
        let mut light_sessions: BTreeSet<String> = BTreeSet::new();
        for frame in &session[FrameGroup::Lights] {
            let Some(scope) = scopes.get(&frame.url) else {
                continue;
            };
            let Some(id) = scope.single_session() else {
                continue;
            };
            map.scopes.insert(frame.url.clone(), scope.clone());
            light_sessions.insert(id.to_string());
        }
        let mut assigned: BTreeSet<String> = BTreeSet::new();
        let mut assigned_scopes: Vec<CaptureScope> = Vec::new();
        for group in [FrameGroup::Darks, FrameGroup::Flats, FrameGroup::Bias] {
            for frame in &session[group] {
                let Some(scope) = scopes.get(&frame.url).filter(|scope| !scope.is_all()) else {
                    continue;
                };
                map.scopes.insert(frame.url.clone(), scope.clone());
                assigned.extend(scope.session_ids.iter().cloned());
                assigned_scopes.push(scope.clone());
            }
        }
        // Flats nobody assigned that one filter has from several nights are kept apart by night (SIDEREA-222): two evenings of flats
        // give two masters, never one mixed master. A filter whose flats are from one night, flats whose header names no date and a
        // filter the person has started to assign by hand stay as they were: All Sessions, and what was assigned wins. So does a
        // filter with any lights outside a night session (no DATE-OBS, or a session made or merged by hand): such lights have no
        // night to take a flat of, so all lights of the filter keep the merged flat of All Sessions; that counts lights of a filter
        // that the flats are paired with when they name none.
        let filter_key = |frame: &SessionFrame| {
            StackingSession::filter_label(frame.info.metadata.filter.as_deref())
                .map(|label| label.to_lowercase())
        };
        let is_all =
            |frame: &SessionFrame| scopes.get(&frame.url).is_none_or(|scope| scope.is_all());
        // The flats pair with lights the way `FrameSets::flat_set_in_session` pairs them: the same filter, or where the flats name
        // one filter only (or none) and the lights of a session name one filter only, a flat without a filter and a filter pair
        // whatever its name.
        let flat_filters: BTreeSet<Option<String>> =
            session[FrameGroup::Flats].iter().map(filter_key).collect();
        let mut light_filters_of_session: BTreeMap<String, BTreeSet<Option<String>>> =
            BTreeMap::new();
        for frame in &session[FrameGroup::Lights] {
            if let Some(id) = scopes
                .get(&frame.url)
                .and_then(CaptureScope::single_session)
            {
                light_filters_of_session
                    .entry(id.to_string())
                    .or_default()
                    .insert(filter_key(frame));
            }
        }
        let pairs = |flat_key: &Option<String>, light_key: &Option<String>, id: &str| {
            flat_key == light_key
                || (flat_filters.len() == 1
                    && light_filters_of_session
                        .get(id)
                        .is_some_and(|filters| filters.len() == 1)
                    && (flat_key.is_none() || light_key.is_none()))
        };
        let has_lights_outside_a_night = |flat_key: &Option<String>| {
            session[FrameGroup::Lights].iter().any(|frame| {
                let Some(id) = scopes
                    .get(&frame.url)
                    .and_then(CaptureScope::single_session)
                else {
                    return false;
                };
                CaptureSession::night_of_id(id).is_none() && pairs(flat_key, &filter_key(frame), id)
            })
        };
        let all_flats: Vec<SessionFrame> = session[FrameGroup::Flats]
            .iter()
            .filter(|frame| is_all(frame))
            .cloned()
            .collect();
        let nights = self.capture_nights_of(&all_flats);
        let assigned_by_hand: BTreeSet<Option<String>> = session[FrameGroup::Flats]
            .iter()
            .filter(|frame| !is_all(frame))
            .map(filter_key)
            .collect();
        let mut nights_of_filter: BTreeMap<Option<String>, BTreeSet<String>> = BTreeMap::new();
        for frame in &session[FrameGroup::Flats] {
            if let Some(night) = nights.get(&frame.url) {
                nights_of_filter
                    .entry(filter_key(frame))
                    .or_default()
                    .insert(night.clone());
            }
        }
        let mut auto_flat_nights: BTreeSet<String> = BTreeSet::new();
        for frame in &session[FrameGroup::Flats] {
            let Some(night) = nights.get(&frame.url) else {
                continue;
            };
            let key = filter_key(frame);
            if assigned_by_hand.contains(&key)
                || has_lights_outside_a_night(&key)
                || nights_of_filter.get(&key).map_or(0, BTreeSet::len) <= 1
            {
                continue;
            }
            let id = CaptureSession::night_id(night);
            map.scopes
                .insert(frame.url.clone(), CaptureScope::session(id.clone()));
            assigned.insert(id.clone());
            assigned_scopes.push(CaptureScope::session(id.clone()));
            auto_flat_nights.insert(id);
        }
        // The map is needed when the lights are told apart, or when some assignment makes a difference: without lights every set
        // is built on its own, with one session of lights an assignment that leaves it out takes the frames away from it.
        let needed = match light_sessions.len() {
            0 => !assigned_scopes.is_empty(),
            1 => assigned_scopes.iter().any(|scope| {
                !light_sessions
                    .iter()
                    .all(|id| scope.session_ids.contains(id))
            }),
            _ => true,
        };
        // A choice to run without a flat only counts for a session the stack's lights are in, also where those count as one session.
        let without_flat: BTreeSet<FlatOverrideKey> = self
            .flat_overrides
            .iter()
            .filter(|key| light_sessions.contains(&key.session))
            .cloned()
            .collect();
        if !(needed || always_told) {
            return SessionMap {
                without_flat,
                ..SessionMap::default()
            };
        }

        map.order = self
            .session_list_with(&scopes)
            .into_iter()
            .map(|session| session.id)
            .filter(|id| light_sessions.contains(id))
            .collect();
        let rest: Vec<String> = assigned
            .iter()
            .filter(|id| !map.order.contains(id))
            .cloned()
            .collect();
        for id in map.order.clone().into_iter().chain(rest) {
            map.titles.insert(
                id.clone(),
                self.title_of(&CaptureScope::session(id.clone())),
            );
            map.labels
                .insert(id.clone(), self.capture_session_with_id(&id).file_label());
        }
        map.without_flat = without_flat;
        map.auto_flat_nights = auto_flat_nights;
        map
    }

    /// "Flat CL · 20 Apr 2026": the slot's title with the session it is made for (Swift: `title(of: MasterSlot)`).
    pub fn title_of_slot(&self, slot: &MasterSlot) -> String {
        self.stacked_session().title_of_slot(slot)
    }
}

impl StackingSession {
    /// The title of a master slot with its session: "Flat CL · 20 Apr 2026" for a session's master, "Dark 180 s" for one of All
    /// Sessions (Swift: `title(of: MasterSlot)`).
    pub fn title_of_slot(&self, slot: &MasterSlot) -> String {
        slot.title_with_session(
            slot.session
                .as_deref()
                .and_then(|key| self.session_map.title_of_key(key))
                .as_deref(),
        )
    }

    /// The frames of a group that are for this session or set of sessions (`CaptureScope::key`), those assigned to at least one of
    /// them; all of them for `None`.
    pub fn frames_in(&self, group: FrameGroup, session: Option<&str>) -> Vec<SessionFrame> {
        let Some(session) = session else {
            return self[group].to_vec();
        };
        let ids = CaptureScope::ids_of_key(session);
        self[group]
            .iter()
            .filter(|frame| {
                self.session_map
                    .scopes
                    .get(&frame.url)
                    .is_some_and(|scope| ids.iter().any(|id| scope.session_ids.contains(id)))
            })
            .cloned()
            .collect()
    }

    /// The masters the lights need, in the order the windows list them: the bias, a dark for every exposure time of the lights, a
    /// flat for every filter of the lights — each for the session or the sessions whose frames it is made from, so two sessions
    /// with a flat assigned to each have a slot each, a flat assigned to both is one slot for both, and a dark of All Sessions is
    /// one slot for all. A light that finds no flat gets the slot of its own session, where a finished flat can be chosen. Without
    /// lights (a masters-only run) the three kinds, unlabeled.
    pub fn master_slots(&self) -> Vec<MasterSlot> {
        let sets = self.frame_sets();
        if sets.lights.is_empty() {
            return MasterKind::ALL
                .into_iter()
                .map(|kind| MasterSlot::new(kind, None, None))
                .collect();
        }
        let (mut biases, mut darks, mut flats) = (Vec::new(), Vec::new(), Vec::new());
        for light in &sets.lights {
            for group in &light.groups {
                let found = sets.calibration(
                    light.filter.as_deref(),
                    group.exposure,
                    group.label.as_deref(),
                    group.session().as_deref(),
                );
                biases.push(found.bias_slot);
                darks.push(found.dark_slot);
                flats.push(found.flat_slot);
            }
        }
        let order = &self.session_map.order;
        let sorted = |mut slots: Vec<MasterSlot>| {
            slots.sort_by(|a, b| {
                if a.precedes(b, order) {
                    Ordering::Less
                } else if b.precedes(a, order) {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            });
            slots
        };
        let mut seen: BTreeSet<MasterSlot> = BTreeSet::new();
        sorted(biases)
            .into_iter()
            .chain(sorted(darks))
            .chain(sorted(flats))
            .filter(|slot| seen.insert(slot.clone()))
            .collect()
    }
}

// MARK: - Overview

/// What the menu of a flat cell acts on (SIDEREA-98, SIDEREA-105): the flats of the lights' filter, which it puts into sessions
/// like the menu of the frame table does, and the choice to run the lights without a flat (Swift: `SessionOverview.FlatPick`).
#[derive(Debug, Clone, PartialEq)]
pub struct FlatPick {
    /// The session whose lights the cell is about.
    pub session: String,
    /// The filter as `FlatOverrideKey` keeps it, and as the lights spell it.
    pub filter: Option<String>,
    pub filter_name: String,
    /// The flats the menu assigns: those the lights use, else every flat of the filter. Empty when there are none.
    pub flats: BTreeSet<PathBuf>,
    /// The lights run without a flat, as the user chose.
    pub runs_without_flat: bool,
}

/// One cell of the overview (Swift: `SessionOverview.Cell`).
#[derive(Debug, Clone, PartialEq)]
pub struct OverviewCell {
    pub text: String,
    /// The same origins the calibration matrix has; the overview never makes a `NotNeeded` cell.
    pub origin: Origin,
    /// Something is off: no master at all, or a dark that is not for this exposure time.
    pub warns: bool,
    /// A flat cell of a session, whose menu assigns the flats and lets the lights run without one.
    pub pick: Option<FlatPick>,
    /// The cell of the calibration matrix this one stands for, which a click opens the window on; `None` for the lights and for
    /// sets the session's lights do not use.
    pub matrix_cell: Option<CellId>,
}

/// One row of the overview (Swift: `SessionOverview.Row`).
#[derive(Debug, Clone, PartialEq)]
pub struct OverviewRow {
    pub id: CaptureScope,
    pub title: String,
    /// "CL · 12 × 180 s" per filter and exposure time.
    pub lights: Vec<String>,
    /// A flat per filter of the lights, then the flats assigned to the session that the lights do not use.
    pub flats: Vec<OverviewCell>,
    /// A dark per exposure time of the lights, then the darks assigned to the session that the lights do not use.
    pub darks: Vec<OverviewCell>,
    pub bias: Option<OverviewCell>,
}

/// What each session has, for the stacking window: its lights, and where its flat, dark and bias come from — assigned to it alone,
/// to it and other sessions, All Sessions, or nowhere. One row per session of lights plus All Sessions, only while the frames are
/// told apart by session at all (Swift: `SessionOverview`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SessionOverview {
    pub rows: Vec<OverviewRow>,
}

/// The session of a stack that counts as one session, with its title (Swift: the tuple `(id:title:)`).
pub type SoleSession = (String, String);

impl SessionOverview {
    pub fn new(session: &StackingSession) -> SessionOverview {
        Self::with_sole_session(session, None)
    }

    /// `sole_session` is the session of a stack that counts as one session (`StackingSession::session_map` is empty), with its
    /// title: that stack gets a row for it only where a flat cell has something to decide (lights without a flat of their filter
    /// although flats exist, or lights the user runs without one), so the choice can be made and taken back. Its sets carry no
    /// session, so every frame is its own and the menu has no sessions to assign the flats to.
    pub fn with_sole_session(
        session: &StackingSession,
        sole_session: Option<SoleSession>,
    ) -> SessionOverview {
        let map = &session.session_map;
        let plain = map.is_empty();
        if plain && sole_session.is_none() {
            return SessionOverview::default();
        }
        let builder = OverviewBuilder {
            map,
            plain,
            sets: session.frame_sets(),
            all_title: tr("All Sessions"),
            sole_session: sole_session.as_ref(),
        };
        let Some(sole) = &sole_session else {
            let scopes = std::iter::once(CaptureScope::all())
                .chain(map.order.iter().map(|id| CaptureScope::session(id.clone())));
            return SessionOverview {
                rows: scopes.filter_map(|scope| builder.row(&scope)).collect(),
            };
        };
        let rows: Vec<OverviewRow> = builder
            .row(&CaptureScope::session(sole.0.clone()))
            .into_iter()
            .collect();
        let decides = rows.first().is_some_and(|row| {
            row.flats
                .iter()
                .any(|cell| matches!(cell.origin, Origin::Missing | Origin::WithoutFlat))
        });
        SessionOverview {
            rows: if decides { rows } else { Vec::new() },
        }
    }
}

struct OverviewBuilder<'a> {
    map: &'a SessionMap,
    plain: bool,
    sets: FrameSets,
    all_title: String,
    sole_session: Option<&'a SoleSession>,
}

impl OverviewBuilder<'_> {
    fn frames_text(name: &str, count: usize) -> String {
        trf(
            "%1$@ · %2$@",
            &[&name, &CalibrationMatrix::frame_count(count)],
        )
    }

    /// The text of a set of calibration frames in a session's row: those of All Sessions are labelled as such, those assigned to
    /// other sessions as well name them. Origin and warning are the state's — for a cell the lights use, the one the calibration
    /// matrix has (`FrameSets::flat_state` and the like); a set they do not use gets only its origin.
    fn cell(
        &self,
        set: &FrameSet,
        state: Option<CalibrationCellState>,
        name: Option<&str>,
        set_session: Option<&str>,
        pick: Option<FlatPick>,
        matrix_cell: Option<CellId>,
    ) -> OverviewCell {
        let text = name.map_or_else(
            || CalibrationMatrix::frame_count(set.frames.len()),
            |name| Self::frames_text(name, set.frames.len()),
        );
        let state = state.unwrap_or_else(|| {
            let (origin, others) = self.sets.origin(set, set_session);
            CalibrationCellState::new(None, Some(set.clone()), origin, others)
        });
        match state.origin {
            Origin::AllSessions => OverviewCell {
                text: format!("{text} ({})", self.all_title),
                origin: Origin::AllSessions,
                warns: state.warns,
                pick,
                matrix_cell,
            },
            Origin::Shared => {
                let titles = self
                    .map
                    .sorted(&state.others)
                    .iter()
                    .map(|id| {
                        self.map
                            .titles
                            .get(id)
                            .cloned()
                            .unwrap_or_else(|| id.clone())
                    })
                    .collect::<Vec<_>>()
                    .join(SessionMap::LIST_SEPARATOR);
                OverviewCell {
                    text: trf("%1$@ (shared with %2$@)", &[&text, &titles]),
                    origin: Origin::Shared,
                    warns: state.warns,
                    pick,
                    matrix_cell,
                }
            }
            _ => OverviewCell {
                text,
                origin: Origin::Own,
                warns: state.warns,
                pick,
                matrix_cell,
            },
        }
    }

    fn row(&self, scope: &CaptureScope) -> Option<OverviewRow> {
        let sets = &self.sets;
        let id = scope.single_session().map(str::to_string);
        // The session the sets know the lights by: none in a stack that counts as one session.
        let set_session: Option<String> = if self.plain { None } else { id.clone() };
        let set_session = set_session.as_deref();
        // Whether the row lists this set: the frames of All Sessions in its own row, those assigned to the session in its row.
        let serves = |set: &FrameSet| {
            self.plain
                || match &id {
                    Some(id) => set.sessions.contains(id),
                    None => set.sessions.is_empty(),
                }
        };
        let dark_label_text = |set: &FrameSet| {
            set.label.as_deref().map_or_else(
                || StackingSession::NO_EXPOSURE_NAME.to_string(),
                StackingSession::exposure_text_of_label,
            )
        };

        let mut lights: Vec<String> = Vec::new();
        let mut flats: Vec<OverviewCell> = Vec::new();
        let mut darks: Vec<OverviewCell> = Vec::new();
        let mut shown_flats: BTreeSet<usize> = BTreeSet::new();
        let mut shown_darks: BTreeSet<usize> = BTreeSet::new();
        let mut shown_exposures: BTreeSet<Option<String>> = BTreeSet::new();
        for light in &sets.lights {
            let filter = light
                .filter
                .clone()
                .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
            let groups: Vec<&FrameSet> = light
                .groups
                .iter()
                .filter(|group| group.session().as_deref() == set_session)
                .collect();
            if groups.is_empty() {
                continue;
            }
            for group in groups {
                lights.push(match &group.label {
                    Some(label) => trf(
                        "%1$@ · %2$lld × %3$@ s",
                        &[
                            &filter,
                            &group.frames.len(),
                            &StackingSession::exposure_number_of_label(label),
                        ],
                    ),
                    None => Self::frames_text(&filter, group.frames.len()),
                });
                let found = sets.calibration(
                    light.filter.as_deref(),
                    group.exposure,
                    group.label.as_deref(),
                    set_session,
                );
                if !shown_exposures.insert(group.label.clone()) || found.dark.is_none() {
                    continue;
                }
                let state = sets.dark_state(&found, set_session, false);
                let (Some(index), Some(set)) = (state.index, state.set.clone()) else {
                    continue;
                };
                shown_darks.insert(index);
                let mut dark = self.cell(
                    &set,
                    Some(state.clone()),
                    Some(&dark_label_text(&set)),
                    set_session,
                    None,
                    id.as_ref().map(|id| CellId {
                        session: id.clone(),
                        column: CalibrationMatrix::dark_column_id(group.label.as_deref()),
                    }),
                );
                if state.misfits_exposure
                    && let Some(label) = &group.label
                {
                    dark = OverviewCell {
                        text: trf(
                            "%1$@, lights %2$@ s",
                            &[
                                &dark.text,
                                &StackingSession::exposure_number_of_label(label),
                            ],
                        ),
                        origin: dark.origin,
                        warns: dark.warns,
                        pick: None,
                        matrix_cell: dark.matrix_cell,
                    };
                }
                darks.push(dark);
            }
            // The menu of a flat cell of a session: the flats it assigns, and whether the lights run without one.
            let pick = |frames: &[SessionFrame]| -> Option<FlatPick> {
                let id = id.as_ref()?;
                Some(FlatPick {
                    session: id.clone(),
                    filter: FlatOverrideKey::new(id.clone(), light.filter.as_deref()).filter,
                    filter_name: filter.clone(),
                    flats: if self.plain {
                        BTreeSet::new()
                    } else {
                        frames.iter().map(|frame| frame.url.clone()).collect()
                    },
                    runs_without_flat: sets.runs_without_flat(light.filter.as_deref(), set_session),
                })
            };
            let of_filter: Vec<SessionFrame> = sets
                .flats
                .iter()
                .filter(|set| {
                    StackingSession::same_filter(set.label.as_deref(), light.filter.as_deref())
                })
                .flat_map(|set| set.frames.iter().cloned())
                .collect();
            let flat_cell = id.as_ref().map(|id| CellId {
                session: id.clone(),
                column: CalibrationMatrix::flat_column_id(light.filter.as_deref()),
            });
            let found = sets.calibration(light.filter.as_deref(), None, None, set_session);
            let state = sets.flat_state(
                &found,
                set_session,
                sets.runs_without_flat(light.filter.as_deref(), set_session),
                false,
            );
            if let (Some(index), Some(set)) = (state.index, state.set.clone()) {
                shown_flats.insert(index);
                let name = set
                    .label
                    .clone()
                    .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
                flats.push(self.cell(
                    &set,
                    Some(state),
                    Some(&name),
                    set_session,
                    pick(&set.frames),
                    flat_cell,
                ));
            } else if !sets.flats.is_empty() {
                // Without any flat in the project there is nothing to decide, and no cell.
                let text = if state.origin == Origin::WithoutFlat {
                    trf("%@ · without flat (chosen)", &[&filter])
                } else {
                    trf("%@ · no flat", &[&filter])
                };
                flats.push(OverviewCell {
                    text,
                    origin: state.origin,
                    warns: state.warns,
                    pick: pick(&of_filter),
                    matrix_cell: flat_cell,
                });
            }
        }
        for (index, set) in sets.flats.iter().enumerate() {
            if serves(set) && !shown_flats.contains(&index) {
                let name = set
                    .label
                    .clone()
                    .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
                flats.push(self.cell(set, None, Some(&name), set_session, None, None));
            }
        }
        for (index, set) in sets.darks.iter().enumerate() {
            if serves(set) && !shown_darks.contains(&index) {
                darks.push(self.cell(
                    set,
                    None,
                    Some(&dark_label_text(set)),
                    set_session,
                    None,
                    None,
                ));
            }
        }
        let bias_state = sets.bias_state(
            &sets.calibration(None, None, None, set_session),
            set_session,
            false,
        );
        let bias = bias_state.set.clone().map(|set| {
            self.cell(
                &set,
                Some(bias_state.clone()),
                None,
                set_session,
                None,
                id.as_ref().map(|id| CellId {
                    session: id.clone(),
                    column: CalibrationMatrix::BIAS_COLUMN_ID.to_string(),
                }),
            )
        });
        if lights.is_empty()
            && flats.is_empty()
            && darks.is_empty()
            && bias.is_none()
            && id.is_none()
        {
            return None;
        }
        let title = match &id {
            Some(id) => self
                .sole_session
                .map(|sole| sole.1.clone())
                .or_else(|| self.map.titles.get(id).cloned())
                .unwrap_or_else(|| id.clone()),
            None => self.all_title.to_string(),
        };
        Some(OverviewRow {
            id: scope.clone(),
            title,
            lights,
            flats,
            darks,
            bias,
        })
    }
}

impl FrameProject {
    /// What each session has and where its masters come from. Empty while the frames count as one session, unless that session's
    /// flat has something to decide (`SessionOverview::with_sole_session`).
    pub fn session_overview(&self) -> SessionOverview {
        let stacked = self.stacked_session();
        if !stacked.session_map.is_empty() {
            return SessionOverview::new(&stacked);
        }
        let scopes = self.capture_scope_map();
        let ids: BTreeSet<&str> = stacked[FrameGroup::Lights]
            .iter()
            .filter_map(|frame| {
                scopes
                    .get(&frame.url)
                    .and_then(CaptureScope::single_session)
            })
            .collect();
        let mut ids = ids.into_iter();
        let (Some(id), None) = (ids.next(), ids.next()) else {
            return SessionOverview::default();
        };
        let title = self.title_of(&CaptureScope::session(id));
        SessionOverview::with_sole_session(&stacked, Some((id.to_string(), title)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> SessionMap {
        SessionMap {
            order: vec!["night-2026-04-20".into(), "night-2026-04-21".into()],
            titles: BTreeMap::from([
                ("night-2026-04-20".to_string(), "20 Apr 2026".to_string()),
                ("night-2026-04-21".to_string(), "21 Apr 2026".to_string()),
            ]),
            labels: BTreeMap::from([
                ("night-2026-04-20".to_string(), "2026-04-20".to_string()),
                ("night-2026-04-21".to_string(), "2026-04-21".to_string()),
            ]),
            ..SessionMap::default()
        }
    }

    #[test]
    fn a_map_without_sessions_or_scopes_is_empty_even_with_a_flat_choice() {
        assert!(SessionMap::default().is_empty());
        let mut with_choice = SessionMap::default();
        with_choice
            .without_flat
            .insert(FlatOverrideKey::new("s", None));
        assert!(with_choice.is_empty());
        assert!(!map().is_empty());
    }

    #[test]
    fn titles_follow_the_order_of_the_sessions() {
        assert_eq!(
            map()
                .title_of_key("night-2026-04-21+night-2026-04-20")
                .as_deref(),
            Some("20 Apr 2026, 21 Apr 2026")
        );
        assert_eq!(
            map().title_of_key("night-2026-04-21").as_deref(),
            Some("21 Apr 2026")
        );
        assert_eq!(map().title_of_key("night-2026-04-21+other"), None);
        assert_eq!(map().title_of_key(""), None);
    }

    #[test]
    fn labels_are_sorted_as_text_and_joined_by_plus() {
        assert_eq!(
            map()
                .label_of_key("night-2026-04-21+night-2026-04-20")
                .as_deref(),
            Some("2026-04-20+2026-04-21")
        );
        assert_eq!(map().label_of_key("unknown"), None);
    }

    #[test]
    fn sessions_the_lights_are_not_in_come_last_by_id() {
        let sorted = map().sorted(&[
            "z".into(),
            "night-2026-04-21".into(),
            "a".into(),
            "night-2026-04-20".into(),
        ]);
        assert_eq!(
            sorted,
            vec!["night-2026-04-20", "night-2026-04-21", "a", "z"]
        );
    }
}
