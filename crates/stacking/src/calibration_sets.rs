//! Calibration sets and master slots (Swift: `CalibrationSets.swift`): the labels the sets compare by, the exposure sets, the
//! master slot, `FrameSets` with every lookup, and the state of a calibration cell (`CalibrationLookup`, `CalibrationCellState`).

use crate::l10n::trf;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::calibration_matrix::Origin;
use crate::master_library::MasterKind;
use crate::session_calibration::SessionMap;
use crate::session_editing::FlatOverrideKey;
use crate::sessions::{CaptureScope, CaptureSession};
use crate::stacking_session::{FrameGroup, SessionFrame, StackingSession};
use crate::text_order::localized_standard_compare;

// MARK: - Labels

impl StackingSession {
    /// The filter as the sets compare it: without surrounding blanks, `None` when empty. Two filters are the same filter if their
    /// labels are equal ignoring case (`same_filter`).
    pub fn filter_label(filter: Option<&str>) -> Option<String> {
        let trimmed = filter?.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    }

    pub fn same_filter(left: Option<&str>, right: Option<&str>) -> bool {
        Self::filter_label(left).map(|label| label.to_lowercase())
            == Self::filter_label(right).map(|label| label.to_lowercase())
    }

    /// What the frames that name no filter are called in lists and step names (English here, whatever the language: keys, folders and caches hold it; `StepLabel::display_set` translates it for the screen).
    pub const NO_FILTER_NAME: &'static str = "No filter";

    /// What the frames that name no exposure time are called in lists and step names.
    pub const NO_EXPOSURE_NAME: &'static str = "No exposure";

    /// An exposure time as a stable text with three significant digits and no trailing zeros: "180", "0.05", "60.4", "0.0046".
    /// It is the name of a set, not its membership. Significant digits (not fixed decimals) keep the resolution relative; from
    /// 1000 s on the integer digits are never rounded away, only the fraction goes. `None` without an exposure (and for NaN and
    /// infinity). The label is part of cache keys, step ids and master file names (`MasterSlot`), so changing how it is made
    /// invalidates old caches (SIDEREA-119).
    pub fn exposure_label(exposure: Option<f64>) -> Option<String> {
        let exposure = exposure.filter(|value| value.is_finite())?;
        if exposure == 0.0 {
            return Some("0".to_string());
        }
        // Decimals that leave three significant digits: 2 for 1...9.99, 1 for 10...99.9, 0 from 100 on.
        let decimals = (2 - exposure.abs().log10().floor() as i64).max(0) as usize;
        let mut text = format!("{exposure:.decimals$}");
        if text.contains('.') {
            while text.ends_with('0') {
                text.pop();
            }
            if text.ends_with('.') {
                text.pop();
            }
        }
        Some(if text == "-0" { "0".to_string() } else { text })
    }

    /// The median of the exposure times, ignoring `None` and non-finite values; the mean of the two middle values for an even
    /// count. `None` without a time. A set takes it as its exposure so that the order of the files does not matter.
    pub fn median_exposure(exposures: &[Option<f64>]) -> Option<f64> {
        let mut values: Vec<f64> = exposures
            .iter()
            .flatten()
            .copied()
            .filter(|value| value.is_finite())
            .collect();
        values.sort_by(f64::total_cmp);
        if values.is_empty() {
            return None;
        }
        let middle = values.len() / 2;
        Some(if values.len().is_multiple_of(2) {
            (values[middle - 1] + values[middle]) / 2.0
        } else {
            values[middle]
        })
    }

    // MARK: Display

    // The numbers a screen, a message or a report shows. English only: the decimal separator is always a point (Swift passes the
    // project's locale; localization is SIDEREA-252).

    /// `exposure_label` of an exposure time for the screen, without the unit: "0.05"; a dash for a value that is no finite number.
    pub fn exposure_number(exposure: f64) -> String {
        Self::exposure_label(Some(exposure)).unwrap_or_else(|| "—".to_string())
    }

    /// An `exposure_label` for the screen, without the unit (Swift: `exposureNumber(label:locale:)`).
    pub fn exposure_number_of_label(label: &str) -> String {
        label.to_string()
    }

    /// An exposure time for the screen with its unit: "0.05 s", "180 s"; a dash for a value that is no finite number.
    pub fn exposure_text(exposure: f64) -> String {
        Self::exposure_label(Some(exposure)).map_or_else(
            || "—".to_string(),
            |label| Self::exposure_text_of_label(&label),
        )
    }

    /// An `exposure_label` for the screen with its unit (Swift: `exposureText(label:locale:)`).
    pub fn exposure_text_of_label(label: &str) -> String {
        trf("%lld s", &[&label])
    }

    /// A gain or ISO with up to three decimals, so a conversion gain like 0.25 and 0.3 do not both read "0.3": "0.25", "120".
    pub fn gain_text(gain: f64) -> String {
        if !gain.is_finite() {
            return "—".to_string();
        }
        let mut text = format!("{gain:.3}");
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        if text == "-0" { "0".to_string() } else { text }
    }
}

// MARK: - Master slot

/// One master a project needs, or has decided about: a kind plus what tells the masters of that kind apart. A flat is made for a
/// filter, a dark for an exposure time and a bias for nothing — the `label` is that filter or exposure (see
/// `StackingSession::exposure_label`), `None` for a bias and for lights that name neither. Filters compare ignoring case.
///
/// `Ord` is Swift's `Comparable` (`precedes` with no session order) and agrees with `Eq`, so `BTreeMap<MasterSlot, _>` behaves
/// like the Swift dictionary.
#[derive(Debug, Clone)]
pub struct MasterSlot {
    pub kind: MasterKind,
    pub label: Option<String>,
    /// The session this master is made for as `CaptureScope::key` has it: the `CaptureSession::id`, or the ids of several sessions
    /// sorted and joined with "+". `None` for a master that serves all sessions.
    pub session: Option<String>,
}

impl MasterSlot {
    /// A slot of a kind. A bias has no label.
    pub fn new(kind: MasterKind, label: Option<&str>, session: Option<&str>) -> MasterSlot {
        MasterSlot {
            kind,
            label: if kind == MasterKind::Bias {
                None
            } else {
                label.map(str::to_string)
            },
            session: session.map(str::to_string),
        }
    }

    /// The same set without its session: what a master chosen before sessions existed is stored under, and what serves every
    /// session of the set.
    pub fn without_session(&self) -> MasterSlot {
        MasterSlot {
            kind: self.kind,
            label: self.label.clone(),
            session: None,
        }
    }

    /// What the comparison goes by: filters ignore case.
    fn key(&self) -> Option<String> {
        if self.kind == MasterKind::Flat {
            self.label.as_ref().map(|label| label.to_lowercase())
        } else {
            self.label.clone()
        }
    }

    /// `<`, except that the slots of one set are told apart by where their sessions stand in `session_order`
    /// (`SessionMap::order`: the nights by date, then the sessions made by hand in the order they were made, then "No Date"),
    /// not by the text of their ids. Sessions that are not in `session_order` go by their ids.
    pub fn precedes(&self, other: &MasterSlot, session_order: &[String]) -> bool {
        if self.kind != other.kind {
            return self.kind < other.kind;
        }
        match (self.key(), other.key()) {
            (None, None) => {}
            (None, Some(_)) => return true,
            (Some(_), None) => return false,
            (Some(left), Some(right)) => {
                if let (Ok(a), Ok(b)) = (left.parse::<f64>(), right.parse::<f64>())
                    && a != b
                {
                    return a < b;
                }
                let order = localized_standard_compare(&left, &right);
                if order != Ordering::Equal {
                    return order == Ordering::Less;
                }
            }
        }
        // The same set: the slot for all sessions first, then the sessions in their order; a set of sessions stands where its
        // first session does, after the slot of that session alone.
        match (&self.session, &other.session) {
            (None, Some(_)) => true,
            (Some(left), Some(right)) => {
                if let (Some(a), Some(b)) = (
                    positions(left, session_order),
                    positions(right, session_order),
                ) && a != b
                {
                    return a < b;
                }
                left < right
            }
            _ => false,
        }
    }
}

/// The places of the sessions of a key in `order`, sorted; `None` if one of them is not in it.
fn positions(key: &str, order: &[String]) -> Option<Vec<usize>> {
    let ids = CaptureScope::ids_of_key(key);
    let mut found: Vec<usize> = ids
        .iter()
        .filter_map(|id| order.iter().position(|candidate| candidate == id))
        .collect();
    if found.len() != ids.len() {
        return None;
    }
    found.sort_unstable();
    Some(found)
}

impl PartialEq for MasterSlot {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.key() == other.key() && self.session == other.session
    }
}

impl Eq for MasterSlot {}

impl std::hash::Hash for MasterSlot {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.kind.hash(state);
        self.key().hash(state);
        self.session.hash(state);
    }
}

impl PartialOrd for MasterSlot {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MasterSlot {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.precedes(other, &[]) {
            Ordering::Less
        } else if other.precedes(self, &[]) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
}

// MARK: - Exposure sets

/// One set of exposure times (Swift: the tuple `(label:exposure:indices:)` of `exposureGroups`). `indices` are positions in the
/// list of exposure times, ascending.
#[derive(Debug, Clone, PartialEq)]
pub struct ExposureGroup {
    pub label: Option<String>,
    pub exposure: Option<f64>,
    pub indices: Vec<usize>,
}

/// The label and exposure of a set a time can join (Swift: the tuple `(label:exposure:)` of `exposureGroups(of:joining:)`).
pub type ExposureSetKey = (Option<String>, Option<f64>);

impl StackingSession {
    /// Splits exposure times into sets of times within `EXPOSURE_TOLERANCE` (1 %) of each other, the way the lights and the darks of
    /// a stack are grouped (SIDEREA-119): 60 s and 60.4 s are one set, 60 s and 61 s two. The rule is deterministic and does not
    /// depend on the order of the frames: the times are sorted ascending (equal times by position) and a set is closed as soon as a
    /// time is further than the tolerance from the set's *first* (shortest) time, so a chain 60, 60.5, 61 cannot drift into one set.
    /// A set's `exposure` is the median of its times and its `label` the `exposure_label` of that median. Two sets whose labels
    /// would read the same are merged, because a label is a set's identity in step ids and master names. Times that are `None` or
    /// not finite form the last set, label and exposure `None`.
    pub fn exposure_groups(exposures: &[Option<f64>]) -> Vec<ExposureGroup> {
        let value = |index: usize| exposures[index].unwrap_or(f64::NAN);
        let mut known: Vec<usize> = (0..exposures.len())
            .filter(|&index| exposures[index].is_some_and(f64::is_finite))
            .collect();
        known.sort_by(|&a, &b| value(a).total_cmp(&value(b)).then(a.cmp(&b)));
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for index in known {
            match runs.last_mut() {
                Some(run) if !Self::exceeds_exposure_tolerance(value(index), value(run[0])) => {
                    run.push(index);
                }
                _ => runs.push(vec![index]),
            }
        }
        let median_of = |indices: &[usize]| {
            let times: Vec<Option<f64>> = indices.iter().map(|&index| exposures[index]).collect();
            Self::median_exposure(&times)
        };
        let mut result: Vec<ExposureGroup> = Vec::new();
        for run in runs {
            let label = Self::exposure_label(median_of(&run));
            if let Some(same) = result.iter_mut().find(|group| group.label == label) {
                same.indices.extend(run);
                same.indices.sort_unstable();
                same.exposure = median_of(&same.indices);
            } else {
                let mut indices = run;
                indices.sort_unstable();
                result.push(ExposureGroup {
                    label,
                    exposure: median_of(&indices),
                    indices,
                });
            }
        }
        let unknown: Vec<usize> = (0..exposures.len())
            .filter(|&index| !exposures[index].is_some_and(f64::is_finite))
            .collect();
        if !unknown.is_empty() {
            result.push(ExposureGroup {
                label: None,
                exposure: None,
                indices: unknown,
            });
        }
        result
    }

    /// The label of the exposure set each frame falls into (`exposure_groups` over these frames); frames without an exposure time
    /// have none. For the places that must name the set of a single frame the way the pipeline does.
    pub fn exposure_labels_of(frames: &[SessionFrame]) -> BTreeMap<PathBuf, String> {
        let times: Vec<Option<f64>> = frames
            .iter()
            .map(|frame| frame.info.metadata.exposure_time)
            .collect();
        let mut result = BTreeMap::new();
        for group in Self::exposure_groups(&times) {
            let Some(label) = group.label else { continue };
            for index in group.indices {
                result.insert(frames[index].url.clone(), label.clone());
            }
        }
        result
    }

    /// `exposure_groups` for times that are not part of the sets a run builds (frames of an excluded session or an excluded frame):
    /// each time that falls into one of the run's `sets` within the tolerance joins the nearest of them and takes its label and
    /// exposure, a time that is `None` joins the set without a time, and the rest forms sets among themselves. So such a frame is
    /// named the way the run names the set it would belong to, and adds no set the run does not know. Shortest first, the set
    /// without a time last; `indices` are positions in `exposures`, ascending.
    pub fn exposure_groups_joining(
        exposures: &[Option<f64>],
        sets: &[ExposureSetKey],
    ) -> Vec<ExposureGroup> {
        let mut result: Vec<ExposureGroup> = Vec::new();
        let mut rest: Vec<usize> = Vec::new();
        for (index, exposure) in exposures.iter().enumerate() {
            let set: Option<&ExposureSetKey> = match exposure.filter(|value| value.is_finite()) {
                Some(exposure) => sets
                    .iter()
                    .filter(|set| {
                        set.1
                            .is_some_and(|time| !Self::exceeds_exposure_tolerance(time, exposure))
                    })
                    .min_by(|a, b| {
                        let gap = |set: &&ExposureSetKey| (set.1.unwrap_or(0.0) - exposure).abs();
                        gap(a).total_cmp(&gap(b))
                    }),
                None => sets.iter().find(|set| set.1.is_none()),
            };
            let Some(set) = set else {
                rest.push(index);
                continue;
            };
            if let Some(same) = result.iter_mut().find(|group| group.label == set.0) {
                same.indices.push(index);
            } else {
                result.push(ExposureGroup {
                    label: set.0.clone(),
                    exposure: set.1,
                    indices: vec![index],
                });
            }
        }
        let rest_times: Vec<Option<f64>> = rest.iter().map(|&index| exposures[index]).collect();
        for group in Self::exposure_groups(&rest_times) {
            let indices: Vec<usize> = group.indices.iter().map(|&index| rest[index]).collect();
            if let Some(same) = result.iter_mut().find(|found| found.label == group.label) {
                same.indices.extend(indices);
            } else {
                result.push(ExposureGroup {
                    label: group.label,
                    exposure: group.exposure,
                    indices,
                });
            }
        }
        for group in &mut result {
            group.indices.sort_unstable();
        }
        result.sort_by(|a, b| {
            a.exposure
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.exposure.unwrap_or(f64::INFINITY))
        });
        result
    }

    /// `exposure_labels_of` for `frames` of which only `stacked` count: a stacked frame has the label of its set in the run, any
    /// other frame the label of the set it would fall into (`exposure_groups_joining`), or of a set of its own.
    pub fn exposure_labels_of_stacked(
        frames: &[SessionFrame],
        stacked: &[SessionFrame],
    ) -> BTreeMap<PathBuf, String> {
        let mut result = Self::exposure_labels_of(stacked);
        let others: Vec<&SessionFrame> = frames
            .iter()
            .filter(|frame| !result.contains_key(&frame.url))
            .collect();
        let stacked_times: Vec<Option<f64>> = stacked
            .iter()
            .map(|frame| frame.info.metadata.exposure_time)
            .collect();
        let sets: Vec<ExposureSetKey> = Self::exposure_groups(&stacked_times)
            .into_iter()
            .map(|group| (group.label, group.exposure))
            .collect();
        let other_times: Vec<Option<f64>> = others
            .iter()
            .map(|frame| frame.info.metadata.exposure_time)
            .collect();
        for group in Self::exposure_groups_joining(&other_times, &sets) {
            let Some(label) = group.label else { continue };
            for index in group.indices {
                result.insert(others[index].url.clone(), label.clone());
            }
        }
        result
    }
}

impl MasterSlot {
    /// What tells the master apart as a key and on the screen: "CL" for a flat, "180 s" for a dark; `None` when there is nothing
    /// to say (Swift: `detail` and `detail(locale:)`, one text in English).
    pub fn detail(&self) -> Option<String> {
        let label = self.label.as_deref()?;
        Some(if self.kind == MasterKind::Dark {
            StackingSession::exposure_text_of_label(label)
        } else {
            label.to_string()
        })
    }

    /// The kind and its detail for the screen: "Flat CL", "Dark 180 s", "Bias" (Swift: `title(locale:language:)`).
    pub fn title(&self) -> String {
        let name = self.kind.name();
        self.detail()
            .map_or_else(|| name.to_string(), |detail| format!("{name} {detail}"))
    }

    /// `title` followed by the session the master is made for: "Flat CL · 20 Apr 2026". Without a session, or without a title for
    /// it, just `title` (Swift: `title(sessionTitle:locale:language:)`).
    pub fn title_with_session(&self, session_title: Option<&str>) -> String {
        match (&self.session, session_title) {
            (Some(_), Some(session_title)) => {
                format!("{}{}{session_title}", self.title(), SessionMap::SEPARATOR)
            }
            _ => self.title(),
        }
    }
}

// MARK: - Sets

/// Frames that share the one value which decides their master: the flats of a filter, the darks of an exposure time
/// (Swift: `FrameSet`).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSet {
    /// The filter or the exposure label; `None` for frames that name none.
    pub label: Option<String>,
    /// Seconds; `None` for frames without one (and for flats and lights sets grouped by filter, unless they are an exposure group).
    pub exposure: Option<f64>,
    pub frames: Vec<SessionFrame>,
    /// The sessions (`CaptureSession::id`) the frames are for, in the sessions' order; empty for the frames of All Sessions and in a
    /// project that effectively has one session. The lights of a set are in one session, calibration frames in as many as the user
    /// assigned them to (SIDEREA-105).
    pub sessions: Vec<String>,
}

impl FrameSet {
    fn new(label: Option<String>, exposure: Option<f64>, frames: Vec<SessionFrame>) -> FrameSet {
        FrameSet {
            label,
            exposure,
            frames,
            sessions: Vec::new(),
        }
    }

    /// `sessions` as one text for slots, step ids and titles (`CaptureScope::key`); `None` for All Sessions. A single session is
    /// its id.
    pub fn session(&self) -> Option<String> {
        (!self.sessions.is_empty())
            .then(|| CaptureScope::new(self.sessions.iter().cloned().collect()).key())
    }
}

/// The lights of one filter, split by exposure time. A filter set becomes one result, an exposure group is calibrated with one
/// dark (Swift: `LightSet`).
#[derive(Debug, Clone, PartialEq)]
pub struct LightSet {
    pub filter: Option<String>,
    /// By exposure time, ascending, frames without one last.
    pub groups: Vec<FrameSet>,
}

impl LightSet {
    pub fn frames(&self) -> Vec<SessionFrame> {
        self.groups
            .iter()
            .flat_map(|group| group.frames.iter().cloned())
            .collect()
    }
}

/// The dark set a light group takes and whether its exposure time is the lights' within the tolerance of the fit checks (otherwise
/// the dark is scaled or subtracted as it is). Swift: the tuple `(index:matches:)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DarkMatch {
    pub index: usize,
    pub matches: bool,
}

/// How the frames of a stack fall into the sets a run works on: lights per filter (and exposure), one master flat per filter, one
/// master dark per exposure time and one master bias (Swift: `FrameSets`). Pure and header-only; the checks, the matching of
/// masters and the pipeline all read it, so they agree on which frame belongs where.
///
/// With several sessions (`SessionMap`) the calibration sets are told apart by session as well: a set holds the frames of one
/// filter or exposure time *for one session or a set of sessions* (`FrameSet::sessions`), or for All Sessions (empty). A session
/// takes all frames assigned to it, so sessions whose frames are the same share one set and one master. The lights of a filter
/// stay one `LightSet`; its exposure groups are split by session, because each is calibrated with the masters of its own session.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSets {
    /// By filter, frames without one first.
    pub lights: Vec<LightSet>,
    /// By exposure time, ascending, frames without one last; one set per session within an exposure time.
    pub darks: Vec<FrameSet>,
    /// By filter, flats without one first; one set per session within a filter.
    pub flats: Vec<FrameSet>,
    /// All bias frames, whatever their session.
    pub bias: Vec<SessionFrame>,
    /// The bias frames by session: All Sessions first, then the sessions in order. One set without a session in a plain project.
    pub bias_sets: Vec<FrameSet>,
    /// The lights the user lets run without a flat (`SessionMap::without_flat`).
    without_flat: BTreeSet<FlatOverrideKey>,
    /// The frames count as one session (`SessionMap::is_empty`): the lights carry no session, and `without_flat` holds the choices
    /// of the one session they are in.
    is_plain: bool,
    /// The nights whose flats the stack keeps apart by itself (`SessionMap::auto_flat_nights`).
    auto_flat_nights: BTreeSet<String>,
}

impl FrameSets {
    pub fn new(
        lights: &[SessionFrame],
        darks: &[SessionFrame],
        flats: &[SessionFrame],
        bias: &[SessionFrame],
        sessions: &SessionMap,
    ) -> FrameSets {
        FrameSets {
            lights: Self::by_filter(lights)
                .into_iter()
                .map(|set| LightSet {
                    filter: set.label,
                    groups: Self::split_by_session(Self::by_exposure(&set.frames), sessions),
                })
                .collect(),
            darks: Self::split_by_session(Self::by_exposure(darks), sessions),
            flats: Self::split_by_session(Self::by_filter(flats), sessions),
            bias: bias.to_vec(),
            bias_sets: Self::split_by_session(
                if bias.is_empty() {
                    Vec::new()
                } else {
                    vec![FrameSet::new(None, None, bias.to_vec())]
                },
                sessions,
            ),
            without_flat: sessions.without_flat.clone(),
            is_plain: sessions.is_empty(),
            auto_flat_nights: sessions.auto_flat_nights.clone(),
        }
    }

    /// Frames that count as one session (Swift: `FrameSets(...)` with the default empty `SessionMap`).
    pub fn plain(
        lights: &[SessionFrame],
        darks: &[SessionFrame],
        flats: &[SessionFrame],
        bias: &[SessionFrame],
    ) -> FrameSets {
        Self::new(lights, darks, flats, bias, &SessionMap::default())
    }

    /// Each set cut into the frames of All Sessions and the frames of the sessions, in that order, keeping its label and the order
    /// of its frames. A session takes every frame assigned to it, so a frame assigned to two sessions is in the set of each, and
    /// sessions that end up with the same frames share one set. Without sessions the sets stay as they are.
    fn split_by_session(sets: Vec<FrameSet>, sessions: &SessionMap) -> Vec<FrameSet> {
        if sessions.is_empty() {
            return sets;
        }
        let mut result = Vec::new();
        for set in sets {
            let mut shared: Vec<SessionFrame> = Vec::new();
            let mut positions: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            for (position, frame) in set.frames.iter().enumerate() {
                match sessions
                    .scopes
                    .get(&frame.url)
                    .filter(|scope| !scope.is_all())
                {
                    None => shared.push(frame.clone()),
                    Some(scope) => {
                        for id in &scope.session_ids {
                            positions.entry(id.as_str()).or_default().push(position);
                        }
                    }
                }
            }
            // Sessions the map does not list (it lists those with lights) come last, by id.
            let mut ids: Vec<&str> = sessions
                .order
                .iter()
                .map(String::as_str)
                .filter(|id| positions.contains_key(id))
                .collect();
            ids.extend(
                positions
                    .keys()
                    .copied()
                    .filter(|id| !sessions.order.iter().any(|ordered| ordered == id)),
            );
            if !shared.is_empty() {
                result.push(FrameSet::new(set.label.clone(), set.exposure, shared));
            }
            let mut served: BTreeMap<Vec<usize>, Vec<String>> = BTreeMap::new();
            let mut order: Vec<Vec<usize>> = Vec::new();
            for id in ids {
                let frames = positions.get(id).cloned().unwrap_or_default();
                if !served.contains_key(&frames) {
                    order.push(frames.clone());
                }
                served.entry(frames).or_default().push(id.to_string());
            }
            for frames in order {
                result.push(FrameSet {
                    label: set.label.clone(),
                    exposure: set.exposure,
                    frames: frames.iter().map(|&at| set.frames[at].clone()).collect(),
                    sessions: served.remove(&frames).unwrap_or_default(),
                });
            }
        }
        result
    }

    /// The frames of each filter, filters in name order with the frames that name none first. A filter keeps the spelling of its
    /// first frame.
    fn by_filter(frames: &[SessionFrame]) -> Vec<FrameSet> {
        let mut order: Vec<Option<String>> = Vec::new();
        let mut grouped: BTreeMap<Option<String>, Vec<SessionFrame>> = BTreeMap::new();
        let mut spelling: BTreeMap<Option<String>, Option<String>> = BTreeMap::new();
        for frame in frames {
            let label = StackingSession::filter_label(frame.info.metadata.filter.as_deref());
            let key = label.as_ref().map(|label| label.to_lowercase());
            if !grouped.contains_key(&key) {
                order.push(key.clone());
                spelling.insert(key.clone(), label);
            }
            grouped.entry(key).or_default().push(frame.clone());
        }
        order.sort_by(|left, right| match (left, right) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(a), Some(b)) => localized_standard_compare(a, b),
        });
        order
            .into_iter()
            .map(|key| {
                FrameSet::new(
                    spelling.remove(&key).flatten(),
                    None,
                    grouped.remove(&key).unwrap_or_default(),
                )
            })
            .collect()
    }

    /// The frames of each exposure set (`StackingSession::exposure_groups`: times within the tolerance of each other), shortest
    /// first, frames without one last. A set's `exposure` is the median of its frames' times and its label that median's, not the
    /// first frame's.
    fn by_exposure(frames: &[SessionFrame]) -> Vec<FrameSet> {
        let times: Vec<Option<f64>> = frames
            .iter()
            .map(|frame| frame.info.metadata.exposure_time)
            .collect();
        StackingSession::exposure_groups(&times)
            .into_iter()
            .map(|group| {
                FrameSet::new(
                    group.label,
                    group.exposure,
                    group
                        .indices
                        .iter()
                        .map(|&index| frames[index].clone())
                        .collect(),
                )
            })
            .collect()
    }

    /// The dark set a light of this exposure time is calibrated with: the one with the nearest exposure time, and whether that is
    /// the same time within the tolerance of the fit checks (otherwise it is scaled or subtracted as it is). `None` without dark
    /// sets, and for lights without an exposure time when the darks do not single one out.
    pub fn dark_set(&self, exposure: Option<f64>) -> Option<DarkMatch> {
        let all: Vec<usize> = (0..self.darks.len()).collect();
        self.nearest_dark(exposure, &all)
    }

    /// The dark set for lights of this exposure time in a session: the dark assigned to that session if it has one for the
    /// exposure, else the dark of All Sessions; when neither has the exposure, the nearest of both (the session's own on a tie).
    /// Lights of All Sessions (`session` `None`) only see the darks of All Sessions.
    pub fn dark_set_in_session(
        &self,
        exposure: Option<f64>,
        session: Option<&str>,
    ) -> Option<DarkMatch> {
        let shared: Vec<usize> = (0..self.darks.len())
            .filter(|&index| self.darks[index].sessions.is_empty())
            .collect();
        let Some(session) = session else {
            return self.nearest_dark(exposure, &shared);
        };
        let own_candidates: Vec<usize> = (0..self.darks.len())
            .filter(|&index| self.darks[index].sessions.iter().any(|id| id == session))
            .collect();
        let own = self.nearest_dark(exposure, &own_candidates);
        let common = self.nearest_dark(exposure, &shared);
        if let Some(own) = own.filter(|found| found.matches) {
            return Some(own);
        }
        if let Some(common) = common.filter(|found| found.matches) {
            return Some(common);
        }
        let (Some(own), Some(common), Some(exposure)) = (own, common, exposure) else {
            return own.or(common);
        };
        let gap = |index: usize| {
            self.darks[index]
                .exposure
                .map_or(f64::INFINITY, |time| (time - exposure).abs())
        };
        Some(if gap(common.index) < gap(own.index) {
            common
        } else {
            own
        })
    }

    /// The dark set nearest to this exposure time among the sets assigned to exactly this session (`None`: to All Sessions), or to a
    /// set of sessions that has it: what a stack variant takes when it names the darks of another session without naming their
    /// exposure time.
    pub fn dark_set_only_in(&self, exposure: Option<f64>, session: Option<&str>) -> Option<usize> {
        let exact: Vec<usize> = (0..self.darks.len())
            .filter(|&index| self.darks[index].session().as_deref() == session)
            .collect();
        let candidates = if exact.is_empty() && session.is_some() {
            let id = session.unwrap_or_default();
            (0..self.darks.len())
                .filter(|&index| self.darks[index].sessions.iter().any(|other| other == id))
                .collect()
        } else {
            exact
        };
        self.nearest_dark(exposure, &candidates)
            .map(|found| found.index)
    }

    fn nearest_dark(&self, exposure: Option<f64>, candidates: &[usize]) -> Option<DarkMatch> {
        if candidates.is_empty() {
            return None;
        }
        let Some(exposure) = exposure else {
            if let Some(&unknown) = candidates
                .iter()
                .find(|&&index| self.darks[index].exposure.is_none())
            {
                return Some(DarkMatch {
                    index: unknown,
                    matches: true,
                });
            }
            return (candidates.len() == 1).then(|| DarkMatch {
                index: candidates[0],
                matches: true,
            });
        };
        let known: Vec<(usize, f64)> = candidates
            .iter()
            .filter_map(|&index| self.darks[index].exposure.map(|time| (index, time)))
            .collect();
        // The nearest time; halfway between two the longer one, which is scaled down. The first of equals wins.
        let mut nearest: Option<(usize, f64)> = None;
        for &(index, time) in &known {
            let better = match nearest {
                None => true,
                Some((_, best)) => {
                    let (a, b) = ((time - exposure).abs(), (best - exposure).abs());
                    if a != b { a < b } else { time > best }
                }
            };
            if better {
                nearest = Some((index, time));
            }
        }
        let Some((index, time)) = nearest else {
            return Some(DarkMatch {
                index: candidates[0],
                matches: false,
            });
        };
        Some(DarkMatch {
            index,
            matches: !StackingSession::exceeds_exposure_tolerance(time, exposure),
        })
    }

    /// The flat set for lights of this filter: the one of the same filter. A project with one light set and one flat set pairs
    /// them even if only one names a filter, as capture programs often write `FILTER` into one kind of frame only.
    pub fn flat_set(&self, filter: Option<&str>) -> Option<usize> {
        let all: Vec<usize> = (0..self.flats.len()).collect();
        self.flat_set_among(filter, &all, self.lights.len(), &[])
    }

    /// The flat set for lights of this filter in a session: the flat assigned to the session for the filter, else the one of All
    /// Sessions, and none when the user lets these lights run without a flat. The filter is never mixed: a flat of another filter
    /// is not taken, however it is assigned. Only a lone unnamed flat and a lone filter are paired, as capture programs often
    /// write `FILTER` into one kind of frame only; that counts the filters of this session's lights and the flats it can see.
    pub fn flat_set_in_session(
        &self,
        filter: Option<&str>,
        session: Option<&str>,
    ) -> Option<usize> {
        if self.runs_without_flat(filter, session) {
            return None;
        }
        let own: Vec<usize> = session
            .map(|id| {
                (0..self.flats.len())
                    .filter(|&index| self.flats[index].sessions.iter().any(|other| other == id))
                    .collect()
            })
            .unwrap_or_default();
        let shared: Vec<usize> = (0..self.flats.len())
            .filter(|&index| self.flats[index].sessions.is_empty())
            .collect();
        let session_lights = self.light_sets_in(session);
        self.flat_set_among(filter, &own, session_lights, &shared)
            .or_else(|| self.nearest_night_flat_set(filter, session))
    }

    /// The number of light sets with a group in this session.
    fn light_sets_in(&self, session: Option<&str>) -> usize {
        self.lights
            .iter()
            .filter(|set| {
                set.groups
                    .iter()
                    .any(|group| group.session().as_deref() == session)
            })
            .count()
    }

    /// The flat set of the night nearest to this session's, among the nights whose flats the stack keeps apart by itself
    /// (SIDEREA-222), for lights of a night that has no flat of its own: the latest night before theirs, else the earliest after.
    /// `None` for a session that is not a night (a hand-made one) and for flats somebody assigned: those are only taken where they
    /// were assigned.
    fn nearest_night_flat_set(&self, filter: Option<&str>, session: Option<&str>) -> Option<usize> {
        let session = session?;
        let night = CaptureSession::night_of_id(session)?;
        // The pairing of `flat_set_among`: where all flats name one filter only (or none) and the lights of this session are one
        // filter, a flat without a filter and a filter pair whatever its name.
        let session_lights = self.light_sets_in(Some(session));
        let flat_filters: BTreeSet<Option<String>> = self
            .flats
            .iter()
            .map(|set| {
                StackingSession::filter_label(set.label.as_deref()).map(|l| l.to_lowercase())
            })
            .collect();
        let lone_filter = session_lights == 1 && flat_filters.len() == 1;
        let mut candidates: Vec<(usize, String)> = Vec::new();
        for (index, set) in self.flats.iter().enumerate() {
            let pairs = StackingSession::same_filter(set.label.as_deref(), filter)
                || (lone_filter
                    && (StackingSession::filter_label(filter).is_none()
                        || StackingSession::filter_label(set.label.as_deref()).is_none()));
            if !pairs || set.sessions.len() != 1 {
                continue;
            }
            let id = &set.sessions[0];
            if !self.auto_flat_nights.contains(id) {
                continue;
            }
            let Some(flat_night) = CaptureSession::night_of_id(id) else {
                continue;
            };
            candidates.push((index, flat_night));
        }
        // The latest night up to theirs (the first of equal nights), else the earliest after theirs.
        let mut before: Option<&(usize, String)> = None;
        for candidate in candidates.iter().filter(|c| c.1 <= night) {
            if before.is_none_or(|best| best.1 < candidate.1) {
                before = Some(candidate);
            }
        }
        if let Some(found) = before {
            return Some(found.0);
        }
        let mut after: Option<&(usize, String)> = None;
        for candidate in candidates.iter().filter(|c| c.1 > night) {
            if after.is_none_or(|best| candidate.1 < best.1) {
                after = Some(candidate);
            }
        }
        after.map(|found| found.0)
    }

    fn flat_set_among(
        &self,
        filter: Option<&str>,
        own: &[usize],
        light_sets: usize,
        shared: &[usize],
    ) -> Option<usize> {
        let candidates: Vec<usize> = own.iter().chain(shared).copied().collect();
        if let Some(&same) = candidates.iter().find(|&&index| {
            StackingSession::same_filter(self.flats[index].label.as_deref(), filter)
        }) {
            return Some(same);
        }
        let unnamed = StackingSession::filter_label(filter).is_none()
            || candidates
                .first()
                .is_some_and(|&index| self.flats[index].label.is_none());
        (light_sets == 1 && candidates.len() == 1 && unnamed).then(|| candidates[0])
    }

    /// Whether the user lets the lights of this filter in a session run without a flat. The lights of a stack that counts as one
    /// session have no session (`None`); the choices it holds are those of the one session they are in.
    pub fn runs_without_flat(&self, filter: Option<&str>, session: Option<&str>) -> bool {
        let Some(session) = session else {
            let filter = StackingSession::filter_label(filter).map(|label| label.to_lowercase());
            return self.is_plain && self.without_flat.iter().any(|key| key.filter == filter);
        };
        self.without_flat
            .contains(&FlatOverrideKey::new(session, filter))
    }

    /// The bias set of a session: its own, else the one of All Sessions.
    pub fn bias_set(&self, session: Option<&str>) -> Option<usize> {
        if let Some(session) = session
            && let Some(own) = self
                .bias_sets
                .iter()
                .position(|set| set.sessions.iter().any(|id| id == session))
        {
            return Some(own);
        }
        self.bias_sets
            .iter()
            .position(|set| set.sessions.is_empty())
    }

    /// The bias set a master of a set of sessions is corrected with: one that serves all of them, else the one of the first session
    /// that has its own, else the one of All Sessions (Swift: `biasSet(forSessions:)`).
    pub fn bias_set_for_sessions(&self, sessions: &[String]) -> Option<usize> {
        if !sessions.is_empty()
            && let Some(all) = self
                .bias_sets
                .iter()
                .position(|set| sessions.iter().all(|id| set.sessions.contains(id)))
        {
            return Some(all);
        }
        for session in sessions {
            if let Some(own) = self
                .bias_sets
                .iter()
                .position(|set| set.sessions.contains(session))
            {
                return Some(own);
            }
        }
        self.bias_sets
            .iter()
            .position(|set| set.sessions.is_empty())
    }
}

// MARK: - What a light group gets

/// What the lights of one filter and exposure time in one session are calibrated with, and the slots of those masters
/// (SIDEREA-107). The pipeline's plan, `StackingSession::master_slots` and the calibration matrix all ask exactly this, so they
/// cannot disagree (Swift: `CalibrationLookup`).
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationLookup {
    /// Index into `FrameSets::flats`; `None` when the lights run without a flat or none fits.
    pub flat: Option<usize>,
    pub dark: Option<DarkMatch>,
    /// Index into `FrameSets::bias_sets`.
    pub bias: Option<usize>,
    /// The slots a finished master is chosen for. A flat that is found nowhere is a slot of the lights' own session, where a
    /// finished flat can still be chosen.
    pub flat_slot: MasterSlot,
    pub dark_slot: MasterSlot,
    pub bias_slot: MasterSlot,
}

impl FrameSets {
    /// The sets a light group of this filter, exposure and session takes, and the slots of its masters. `session` is `None` while
    /// the project counts as one session. The dark is told by the exposure time of the lights, though the set it comes from may be
    /// another.
    pub fn calibration(
        &self,
        filter: Option<&str>,
        exposure: Option<f64>,
        exposure_label: Option<&str>,
        session: Option<&str>,
    ) -> CalibrationLookup {
        let flat = self.flat_set_in_session(filter, session);
        let dark = self.dark_set_in_session(exposure, session);
        let bias = self.bias_set(session);
        let flat_session: Option<String> = match flat {
            Some(index) => self.flats[index].session(),
            None => session.map(str::to_string),
        };
        // The slot of the dark that is used carries that dark's own label (its median, which can differ from the lights' within
        // the tolerance, or by far when only a distant dark exists); only where no dark is found the lights' label names the empty
        // slot.
        let dark_label: Option<String> = match dark {
            Some(found) => self.darks[found.index].label.clone(),
            None => exposure_label.map(str::to_string),
        };
        CalibrationLookup {
            flat,
            dark,
            bias,
            flat_slot: MasterSlot::new(MasterKind::Flat, filter, flat_session.as_deref()),
            dark_slot: MasterSlot::new(
                MasterKind::Dark,
                dark_label.as_deref(),
                dark.and_then(|found| self.darks[found.index].session())
                    .as_deref(),
            ),
            bias_slot: MasterSlot::new(
                MasterKind::Bias,
                None,
                bias.and_then(|index| self.bias_sets[index].session())
                    .as_deref(),
            ),
        }
    }

    /// Where the frames of a set stand for the lights of a session: its own (assigned to it alone), shared with other sessions
    /// (those are returned too), or from All Sessions. Lights of a stack that counts as one session (`session` `None`) call every
    /// set their own.
    pub fn origin(&self, set: &FrameSet, session: Option<&str>) -> (Origin, Vec<String>) {
        let Some(session) = session else {
            return (Origin::Own, Vec::new());
        };
        if set.sessions.is_empty() {
            return (Origin::AllSessions, Vec::new());
        }
        let others: Vec<String> = set
            .sessions
            .iter()
            .filter(|id| id.as_str() != session)
            .cloned()
            .collect();
        if others.is_empty() {
            (Origin::Own, Vec::new())
        } else {
            (Origin::Shared, others)
        }
    }
}

/// What one calibration cell of a light group is — the set it takes, where it stands for the session and whether that is worth a
/// warning — decided once for `CalibrationMatrix` and `SessionOverview` (SIDEREA-107); each writes its own texts from it
/// (Swift: `CalibrationCellState`).
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationCellState {
    /// Index into `FrameSets::flats`, `darks` or `bias_sets`, and the set itself; `None` when nothing provides the master.
    pub index: Option<usize>,
    pub set: Option<FrameSet>,
    pub origin: Origin,
    /// The other sessions of a shared set.
    pub others: Vec<String>,
    /// Something is off: a missing master although frames of its kind exist, or a dark of another exposure time.
    pub warns: bool,
    /// A dark of another exposure time than the lights.
    pub misfits_exposure: bool,
}

impl CalibrationCellState {
    /// A state of a set that is found; `others` is empty and nothing warns (Swift: the memberwise initializer's defaults).
    pub fn new(
        index: Option<usize>,
        set: Option<FrameSet>,
        origin: Origin,
        others: Vec<String>,
    ) -> CalibrationCellState {
        CalibrationCellState {
            index,
            set,
            origin,
            others,
            warns: false,
            misfits_exposure: false,
        }
    }

    fn of_origin(origin: Origin, warns: bool) -> CalibrationCellState {
        CalibrationCellState {
            index: None,
            set: None,
            origin,
            others: Vec::new(),
            warns,
            misfits_exposure: false,
        }
    }
}

impl FrameSets {
    /// No frames of this kind in the whole project is not a mistake of the session (an OSC stack without bias is normal): that
    /// cell is `NoneInProject` and never warns. Frames of the kind that serve other sessions or filters only make a missing master
    /// `Missing` and a warning, except in an excluded session, whose cells never warn.
    fn missing_state(kind_exists: bool, is_excluded: bool) -> CalibrationCellState {
        if kind_exists {
            CalibrationCellState::of_origin(Origin::Missing, !is_excluded)
        } else {
            CalibrationCellState::of_origin(Origin::NoneInProject, false)
        }
    }

    fn state_of(
        &self,
        index: usize,
        sets: &[FrameSet],
        session: Option<&str>,
    ) -> CalibrationCellState {
        let (origin, others) = self.origin(&sets[index], session);
        CalibrationCellState::new(Some(index), Some(sets[index].clone()), origin, others)
    }

    /// `runs_without_flat` is the user's last word and beats a flat that would be found.
    pub fn flat_state(
        &self,
        found: &CalibrationLookup,
        session: Option<&str>,
        runs_without_flat: bool,
        is_excluded: bool,
    ) -> CalibrationCellState {
        if runs_without_flat {
            return CalibrationCellState::of_origin(Origin::WithoutFlat, false);
        }
        if let Some(index) = found.flat {
            return self.state_of(index, &self.flats, session);
        }
        Self::missing_state(!self.flats.is_empty(), is_excluded)
    }

    pub fn dark_state(
        &self,
        found: &CalibrationLookup,
        session: Option<&str>,
        is_excluded: bool,
    ) -> CalibrationCellState {
        let Some(dark) = found.dark else {
            return Self::missing_state(!self.darks.is_empty(), is_excluded);
        };
        let mut result = self.state_of(dark.index, &self.darks, session);
        result.misfits_exposure = !dark.matches;
        result.warns = !dark.matches && !is_excluded;
        result
    }

    pub fn bias_state(
        &self,
        found: &CalibrationLookup,
        session: Option<&str>,
        is_excluded: bool,
    ) -> CalibrationCellState {
        let Some(index) = found.bias else {
            return Self::missing_state(!self.bias_sets.is_empty(), is_excluded);
        };
        self.state_of(index, &self.bias_sets, session)
    }
}

impl StackingSession {
    /// The sets of the frames of this session (Swift: `frameSets`).
    pub fn frame_sets(&self) -> FrameSets {
        FrameSets::new(
            &self[FrameGroup::Lights],
            &self[FrameGroup::Darks],
            &self[FrameGroup::Flats],
            &self[FrameGroup::Bias],
            &self.session_map,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_labels_are_trimmed_and_blank_is_none() {
        assert_eq!(
            StackingSession::filter_label(Some("  Ha ")).as_deref(),
            Some("Ha")
        );
        assert_eq!(StackingSession::filter_label(Some("   ")), None);
        assert_eq!(StackingSession::filter_label(None), None);
        assert!(StackingSession::same_filter(Some("HA"), Some(" ha")));
        assert!(StackingSession::same_filter(None, Some(" ")));
        assert!(!StackingSession::same_filter(Some("L"), None));
    }

    #[test]
    fn exposure_labels_keep_three_significant_digits() {
        let label = |value: f64| StackingSession::exposure_label(Some(value)).unwrap();
        assert_eq!(label(180.0), "180");
        assert_eq!(label(0.05), "0.05");
        assert_eq!(label(60.4), "60.4");
        assert_eq!(label(0.0046), "0.0046");
        assert_eq!(label(59.99999), "60");
        assert_eq!(label(1234.5), "1234");
        assert_eq!(label(12345.7), "12346");
        assert_eq!(label(0.0), "0");
        assert_eq!(label(-0.0), "0");
        assert_eq!(StackingSession::exposure_label(None), None);
        assert_eq!(StackingSession::exposure_label(Some(f64::NAN)), None);
        assert_eq!(StackingSession::exposure_label(Some(f64::INFINITY)), None);
    }

    #[test]
    fn the_median_ignores_missing_and_non_finite_times() {
        let median = StackingSession::median_exposure;
        assert_eq!(
            median(&[Some(3.0), None, Some(1.0), Some(f64::NAN), Some(2.0)]),
            Some(2.0)
        );
        assert_eq!(
            median(&[Some(1.0), Some(2.0), Some(3.0), Some(4.0)]),
            Some(2.5)
        );
        assert_eq!(median(&[None]), None);
    }

    #[test]
    fn numbers_for_the_screen() {
        assert_eq!(StackingSession::exposure_text(180.0), "180 s");
        assert_eq!(StackingSession::exposure_text(0.05), "0.05 s");
        assert_eq!(StackingSession::exposure_text(f64::NAN), "—");
        assert_eq!(StackingSession::exposure_number(0.05), "0.05");
        assert_eq!(StackingSession::gain_text(0.25), "0.25");
        assert_eq!(StackingSession::gain_text(120.0), "120");
        assert_eq!(StackingSession::gain_text(0.3), "0.3");
        assert_eq!(StackingSession::gain_text(f64::INFINITY), "—");
    }

    #[test]
    fn a_bias_has_no_label_and_flat_labels_ignore_case() {
        assert_eq!(
            MasterSlot::new(MasterKind::Bias, Some("x"), None).label,
            None
        );
        assert_eq!(
            MasterSlot::new(MasterKind::Flat, Some("CL"), None),
            MasterSlot::new(MasterKind::Flat, Some("cl"), None)
        );
        assert_ne!(
            MasterSlot::new(MasterKind::Dark, Some("A"), None),
            MasterSlot::new(MasterKind::Dark, Some("a"), None)
        );
        assert_eq!(
            MasterSlot::new(MasterKind::Dark, Some("60"), Some("s1")).without_session(),
            MasterSlot::new(MasterKind::Dark, Some("60"), None)
        );
    }

    #[test]
    fn slots_sort_by_kind_then_label_numerically_then_session() {
        let mut slots = [
            MasterSlot::new(MasterKind::Flat, Some("L"), None),
            MasterSlot::new(MasterKind::Dark, Some("180"), None),
            MasterSlot::new(MasterKind::Dark, Some("60"), Some("b")),
            MasterSlot::new(MasterKind::Dark, Some("60"), None),
            MasterSlot::new(MasterKind::Dark, Some("60"), Some("a")),
            MasterSlot::new(MasterKind::Bias, None, None),
            MasterSlot::new(MasterKind::Dark, None, None),
            MasterSlot::new(MasterKind::Dark, Some("0.5"), None),
        ];
        slots.sort();
        let shown: Vec<_> = slots
            .iter()
            .map(|s| (s.kind.raw_value(), s.label.as_deref(), s.session.as_deref()))
            .collect();
        assert_eq!(
            shown,
            vec![
                ("bias", None, None),
                ("dark", None, None),
                ("dark", Some("0.5"), None),
                ("dark", Some("60"), None),
                ("dark", Some("60"), Some("a")),
                ("dark", Some("60"), Some("b")),
                ("dark", Some("180"), None),
                ("flat", Some("L"), None),
            ]
        );
    }

    #[test]
    fn the_session_order_decides_between_sessions_of_one_set() {
        let order = vec![
            "night-2026-04-21".to_string(),
            "night-2026-04-20".to_string(),
        ];
        let first = MasterSlot::new(MasterKind::Flat, Some("L"), Some("night-2026-04-21"));
        let second = MasterSlot::new(MasterKind::Flat, Some("L"), Some("night-2026-04-20"));
        assert!(first.precedes(&second, &order));
        assert!(!second.precedes(&first, &order));
        // Without an order the ids decide.
        assert!(second.precedes(&first, &[]));
        // A set of sessions stands where its first session does, after that session alone.
        let set = MasterSlot::new(
            MasterKind::Flat,
            Some("L"),
            Some("night-2026-04-21+night-2026-04-20"),
        );
        assert!(first.precedes(&set, &order));
    }

    // MARK: Ported from `CalibrationSetsTests` (the exposure labels and slot tests above are part of it)

    use crate::stacking_session::FrameInfo;
    use stack_core::ImageMetadata;

    /// A frame that exists only as header data; the sets never read pixels.
    fn frame(name: &str, filter: Option<&str>, exposure: Option<f64>) -> SessionFrame {
        SessionFrame::new(
            format!("/frames/{name}.fits"),
            FrameInfo {
                width: 8,
                height: 6,
                channel_count: 1,
                metadata: ImageMetadata {
                    exposure_time: exposure,
                    filter: filter.map(str::to_string),
                    ..ImageMetadata::default()
                },
            },
        )
    }

    fn dark_sets(darks: &[SessionFrame]) -> FrameSets {
        FrameSets::plain(&[], darks, &[], &[])
    }

    fn labels(sets: &[FrameSet]) -> Vec<Option<&str>> {
        sets.iter().map(|set| set.label.as_deref()).collect()
    }

    fn counts(sets: &[FrameSet]) -> Vec<usize> {
        sets.iter().map(|set| set.frames.len()).collect()
    }

    #[test]
    fn exposure_labels_keep_sub_second_times_and_drop_trailing_zeros() {
        let label = |value: f64| StackingSession::exposure_label(Some(value));
        assert_eq!(label(180.0).as_deref(), Some("180"));
        assert_eq!(label(0.05).as_deref(), Some("0.05"));
        assert_eq!(label(1.5).as_deref(), Some("1.5"));
        assert_eq!(StackingSession::exposure_label(None), None);
    }

    #[test]
    fn exposure_labels_keep_three_significant_digits_whatever_the_magnitude() {
        let label = |value: f64| StackingSession::exposure_label(Some(value));
        // 0.0046 and 0.0054 are 16 % apart: they must not both read "0.005" (SIDEREA-119).
        assert_eq!(label(0.0046).as_deref(), Some("0.0046"));
        assert_eq!(label(0.0054).as_deref(), Some("0.0054"));
        // A dark of 0.0004 s is not "0".
        assert_eq!(label(0.0004).as_deref(), Some("0.0004"));
        assert_eq!(label(0.000123456).as_deref(), Some("0.000123"));
        assert_eq!(label(0.0).as_deref(), Some("0"));
        assert_eq!(label(-0.0).as_deref(), Some("0"));
        assert_eq!(label(60.4).as_deref(), Some("60.4"));
        assert_eq!(label(12.3456).as_deref(), Some("12.3"));
        // Float noise lands on the label of the plain value, also when rounding carries into a new digit.
        assert_eq!(label(59.99999), label(60.0));
        assert_eq!(label(59.99999).as_deref(), Some("60"));
        assert_eq!(label(0.9999999).as_deref(), Some("1"));
        assert_eq!(label(180.00001).as_deref(), Some("180"));
        // From 1000 s the integer digits stay; only the fraction goes.
        assert_eq!(label(1234.5).as_deref(), Some("1234"));
        assert_eq!(label(1234.6).as_deref(), Some("1235"));
        assert_eq!(label(12345.7).as_deref(), Some("12346"));
        assert_eq!(label(f64::NAN), None);
        assert_eq!(label(f64::INFINITY), None);
    }

    #[test]
    fn darks_that_are_far_apart_at_sub_millisecond_scale_are_two_sets() {
        let sets = dark_sets(&[
            frame("a", None, Some(0.0046)),
            frame("b", None, Some(0.0054)),
            frame("c", None, Some(0.0004)),
            frame("d", None, Some(0.0004)),
        ]);
        assert_eq!(
            labels(&sets.darks),
            vec![Some("0.0004"), Some("0.0046"), Some("0.0054")]
        );
        assert_eq!(counts(&sets.darks), vec![2, 1, 1]);
        // A dark of 0.0004 s has its own slot, "Dark 0.0004 s", not "Dark 0 s".
        assert_eq!(
            MasterSlot::new(MasterKind::Dark, sets.darks[0].label.as_deref(), None).title(),
            "Dark 0.0004 s"
        );
    }

    #[test]
    fn a_sets_exposure_is_the_median_of_its_frames_whatever_the_file_order() {
        let times = [Some(59.99999), Some(60.0), Some(60.00001), None, Some(60.0)];
        let reversed: Vec<Option<f64>> = times.iter().rev().copied().collect();
        let shuffled = vec![times[2], times[4], times[0], times[3], times[1]];
        for order in [times.to_vec(), reversed, shuffled] {
            let darks: Vec<SessionFrame> = order
                .iter()
                .enumerate()
                .map(|(index, time)| frame(&format!("d{index}"), None, *time))
                .collect();
            let sets = dark_sets(&darks);
            // The frame without an exposure is its own set; the other four share the label "60".
            assert_eq!(labels(&sets.darks), vec![Some("60"), None]);
            assert_eq!(sets.darks[0].exposure, Some(60.0));
        }
        // An even count takes the mean of the two middle values, the same in both orders.
        let pair = [frame("a", None, Some(60.02)), frame("b", None, Some(59.98))];
        let backward = [pair[1].clone(), pair[0].clone()];
        let (forward_sets, backward_sets) = (dark_sets(&pair), dark_sets(&backward));
        assert_eq!(labels(&forward_sets.darks), vec![Some("60")]);
        assert!((forward_sets.darks[0].exposure.unwrap_or(0.0) - 60.0).abs() < 1e-9);
        assert_eq!(
            forward_sets.darks[0].exposure,
            backward_sets.darks[0].exposure
        );
    }

    #[test]
    fn exposure_times_within_one_percent_are_one_set_with_the_median_label() {
        // 60 s and 60.4 s (0.7 %) are one set of lights and one set of darks; the label is the median's (SIDEREA-119).
        let times = [60.4, 60.0, 60.4, 60.0];
        let make = |prefix: &str| -> Vec<SessionFrame> {
            times
                .iter()
                .enumerate()
                .map(|(index, time)| frame(&format!("{prefix}{index}"), None, Some(*time)))
                .collect()
        };
        let sets = FrameSets::plain(&make("l"), &make("d"), &[], &[]);
        let groups: Vec<&FrameSet> = sets.lights.iter().flat_map(|set| &set.groups).collect();
        assert_eq!(
            groups
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("60.2")]
        );
        assert_eq!(
            groups.iter().map(|g| g.frames.len()).collect::<Vec<_>>(),
            vec![4]
        );
        assert_eq!(labels(&sets.darks), vec![Some("60.2")]);
        assert_eq!(sets.darks[0].exposure, Some(60.2));

        // 180 s and 181 s (0.6 %) too.
        let long = dark_sets(&[frame("a", None, Some(180.0)), frame("b", None, Some(181.0))]);
        assert_eq!(counts(&long.darks), vec![2]);
        // The median 180.5 reads 180 (three digits).
        assert_eq!(labels(&long.darks), vec![Some("180")]);
        assert_eq!(long.darks[0].exposure, Some(180.5));
    }

    #[test]
    fn exposure_times_just_outside_the_tolerance_are_two_sets() {
        let sets = dark_sets(&[
            frame("a", None, Some(60.0)),
            frame("b", None, Some(60.7)),
            frame("c", None, Some(60.6)),
        ]);
        // 60.6 is exactly on the limit (1 % of 60) and still the first set's, 60.7 is not.
        assert_eq!(counts(&sets.darks), vec![2, 1]);
        assert_eq!(labels(&sets.darks), vec![Some("60.3"), Some("60.7")]);
        let longer = dark_sets(&[frame("a", None, Some(180.0)), frame("b", None, Some(182.0))]);
        assert_eq!(labels(&longer.darks), vec![Some("180"), Some("182")]);
    }

    #[test]
    fn the_tolerance_sets_do_not_depend_on_the_file_order_and_do_not_chain() {
        // 60, 60.5, 61: the 61 is 1.7 % from the first, so it does not join by chaining through 60.5.
        let times = [60.5, 61.0, 60.0];
        let orders: [Vec<f64>; 3] = [
            times.to_vec(),
            times.iter().rev().copied().collect(),
            vec![times[1], times[2], times[0]],
        ];
        for order in orders {
            let darks: Vec<SessionFrame> = order
                .iter()
                .enumerate()
                .map(|(index, time)| frame(&format!("d{index}"), None, Some(*time)))
                .collect();
            let sets = dark_sets(&darks);
            assert_eq!(counts(&sets.darks), vec![2, 1], "{order:?}");
            // The median 60.25 reads 60.2.
            assert_eq!(
                labels(&sets.darks),
                vec![Some("60.2"), Some("61")],
                "{order:?}"
            );
        }
    }

    #[test]
    fn a_dark_slot_carries_the_label_of_the_dark_it_found() {
        let darks = [frame("d1", None, Some(60.4)), frame("d2", None, Some(60.0))];
        let near = FrameSets::plain(&[frame("l", None, Some(60.1))], &darks, &[], &[]);
        let lookup = near.calibration(None, Some(60.1), Some("60.1"), None);
        assert_eq!(lookup.dark.map(|found| found.matches), Some(true));
        assert_eq!(lookup.dark_slot.label.as_deref(), Some("60.2"));

        // A dark that is far off is still the one used, and the slot names it, not the lights.
        let far = FrameSets::plain(
            &[frame("l", None, Some(180.0))],
            &[frame("d", None, Some(120.0))],
            &[],
            &[],
        );
        let far_lookup = far.calibration(None, Some(180.0), Some("180"), None);
        assert_eq!(far_lookup.dark.map(|found| found.matches), Some(false));
        assert_eq!(far_lookup.dark_slot.label.as_deref(), Some("120"));

        // Without any dark the lights' label names the empty slot, where a finished master can still be chosen.
        let none = FrameSets::plain(&[frame("l", None, Some(180.0))], &[], &[], &[]);
        assert_eq!(
            none.calibration(None, Some(180.0), Some("180"), None)
                .dark_slot
                .label
                .as_deref(),
            Some("180")
        );
    }

    #[test]
    fn flats_are_one_set_per_filter_whatever_their_exposure_times() {
        let sets = FrameSets::plain(
            &[],
            &[],
            &[
                frame("cl1", Some("CL"), Some(0.05)),
                frame("cl2", Some("cl "), Some(0.05)),
                frame("db1", Some("DB"), Some(1.5)),
                frame("db2", Some("DB"), Some(1.64)),
                frame("none", None, Some(2.0)),
            ],
            &[],
        );
        // No filter first, then by name; a filter compares ignoring case and blanks.
        assert_eq!(labels(&sets.flats), vec![None, Some("CL"), Some("DB")]);
        assert_eq!(counts(&sets.flats), vec![1, 2, 2]);
        assert_eq!(
            sets.flats[2]
                .frames
                .iter()
                .map(|frame| frame.info.metadata.exposure_time)
                .collect::<Vec<_>>(),
            vec![Some(1.5), Some(1.64)]
        );
    }

    #[test]
    fn darks_are_one_set_per_exposure_time_ascending_with_unknown_last() {
        let sets = dark_sets(&[
            frame("d180a", None, Some(180.0)),
            frame("d60", None, Some(60.0)),
            frame("d180b", None, Some(180.0)),
            frame("dx", None, None),
        ]);
        assert_eq!(labels(&sets.darks), vec![Some("60"), Some("180"), None]);
        assert_eq!(counts(&sets.darks), vec![1, 2, 1]);
        assert_eq!(
            sets.darks
                .iter()
                .map(|set| set.exposure)
                .collect::<Vec<_>>(),
            vec![Some(60.0), Some(180.0), None]
        );
    }

    #[test]
    fn lights_are_split_by_filter_and_then_by_exposure_time() {
        let sets = FrameSets::plain(
            &[
                frame("a", Some("DB"), Some(180.0)),
                frame("b", Some("CL"), Some(60.0)),
                frame("c", Some("CL"), Some(180.0)),
                frame("d", Some("CL"), Some(60.0)),
                frame("e", None, Some(30.0)),
            ],
            &[],
            &[],
            &[],
        );
        assert_eq!(
            sets.lights
                .iter()
                .map(|set| set.filter.as_deref())
                .collect::<Vec<_>>(),
            vec![None, Some("CL"), Some("DB")]
        );
        let clear = &sets.lights[1];
        assert_eq!(labels(&clear.groups), vec![Some("60"), Some("180")]);
        assert_eq!(counts(&clear.groups), vec![2, 1]);
        assert_eq!(clear.frames().len(), 3);
    }

    #[test]
    fn a_light_gets_the_dark_of_its_exposure_time_and_otherwise_the_nearest() {
        let sets = dark_sets(&[
            frame("d60", None, Some(60.0)),
            frame("d180", None, Some(180.0)),
        ]);
        let exact = sets.dark_set(Some(180.0));
        assert_eq!(
            exact,
            Some(DarkMatch {
                index: 1,
                matches: true
            })
        );
        // Within the 1 % tolerance of the fit checks counts as the same time.
        let near = sets.dark_set(Some(181.0));
        assert_eq!(
            near,
            Some(DarkMatch {
                index: 1,
                matches: true
            })
        );
        // 100 s is nearer to 60 s than to 180 s: that dark would have to be scaled.
        let other = sets.dark_set(Some(100.0));
        assert_eq!(
            other,
            Some(DarkMatch {
                index: 0,
                matches: false
            })
        );
        // Halfway: the longer dark, which is scaled down.
        assert_eq!(sets.dark_set(Some(120.0)).map(|found| found.index), Some(1));
    }

    #[test]
    fn lights_without_exposure_time_use_the_unknown_dark_or_the_only_one() {
        let only = dark_sets(&[frame("d", None, Some(60.0))]);
        assert_eq!(only.dark_set(None).map(|found| found.index), Some(0));

        let several = dark_sets(&[frame("a", None, Some(60.0)), frame("b", None, Some(180.0))]);
        assert_eq!(several.dark_set(None), None);

        let unknown = dark_sets(&[frame("a", None, Some(60.0)), frame("b", None, None)]);
        assert_eq!(unknown.dark_set(None).map(|found| found.index), Some(1));
        assert_eq!(
            FrameSets::plain(&[], &[], &[], &[]).dark_set(Some(60.0)),
            None
        );
    }

    #[test]
    fn a_light_gets_the_flat_of_its_filter() {
        let sets = FrameSets::plain(
            &[
                frame("l1", Some("CL"), None),
                frame("l2", Some("DB"), None),
                frame("l3", Some("Ha"), None),
            ],
            &[],
            &[frame("f1", Some("cl"), None), frame("f2", Some("DB"), None)],
            &[],
        );
        assert_eq!(sets.flat_set(Some("CL")), Some(0));
        assert_eq!(sets.flat_set(Some("DB")), Some(1));
        assert_eq!(sets.flat_set(Some("Ha")), None);
        assert_eq!(sets.flat_set(None), None);
    }

    #[test]
    fn one_light_set_and_one_flat_set_pair_even_if_only_one_names_a_filter() {
        let named_flat = FrameSets::plain(
            &[frame("l", None, None)],
            &[],
            &[frame("f", Some("L"), None)],
            &[],
        );
        assert_eq!(named_flat.flat_set(None), Some(0));

        let named_light = FrameSets::plain(
            &[frame("l", Some("L"), None)],
            &[],
            &[frame("f", None, None)],
            &[],
        );
        assert_eq!(named_light.flat_set(Some("L")), Some(0));

        // Two different filters are not paired.
        let apart = FrameSets::plain(
            &[frame("l", Some("L"), None)],
            &[],
            &[frame("f", Some("R"), None)],
            &[],
        );
        assert_eq!(apart.flat_set(Some("L")), None);

        // With several light sets, a missing filter means no flat.
        let several = FrameSets::plain(
            &[frame("a", Some("L"), None), frame("b", Some("R"), None)],
            &[],
            &[frame("f", None, None)],
            &[],
        );
        assert_eq!(several.flat_set(Some("L")), None);
    }

    #[test]
    fn slots_of_the_same_kind_and_label_are_equal_ignoring_the_case_of_a_filter() {
        let slot = |kind, label: Option<&str>| MasterSlot::new(kind, label, None);
        assert_eq!(
            slot(MasterKind::Flat, Some("CL")),
            slot(MasterKind::Flat, Some("cl"))
        );
        assert_ne!(
            slot(MasterKind::Dark, Some("180")),
            slot(MasterKind::Dark, Some("60"))
        );
        assert_ne!(
            slot(MasterKind::Flat, Some("CL")),
            slot(MasterKind::Dark, Some("CL"))
        );
        // A bias has no label to tell it apart.
        assert_eq!(
            slot(MasterKind::Bias, Some("x")),
            slot(MasterKind::Bias, None)
        );
        let mut sorted = vec![
            slot(MasterKind::Flat, Some("B")),
            slot(MasterKind::Dark, Some("180")),
            slot(MasterKind::Bias, None),
            slot(MasterKind::Dark, Some("60")),
        ];
        sorted.sort();
        assert_eq!(
            sorted,
            vec![
                slot(MasterKind::Bias, None),
                slot(MasterKind::Dark, Some("60")),
                slot(MasterKind::Dark, Some("180")),
                slot(MasterKind::Flat, Some("B")),
            ]
        );
    }

    #[test]
    fn slot_titles_name_the_kind_and_what_tells_it_apart() {
        let title = |kind, label: Option<&str>| MasterSlot::new(kind, label, None).title();
        assert_eq!(title(MasterKind::Flat, Some("CL")), "Flat CL");
        assert_eq!(title(MasterKind::Dark, Some("180")), "Dark 180 s");
        assert_eq!(title(MasterKind::Dark, None), "Dark");
        assert_eq!(title(MasterKind::Bias, None), "Bias");
    }

    // MARK: exposure_groups

    #[test]
    fn no_exposure_times_make_no_groups() {
        assert!(StackingSession::exposure_groups(&[]).is_empty());
    }

    #[test]
    fn times_that_are_none_or_not_finite_form_the_last_group_with_no_label_and_no_exposure() {
        let groups = StackingSession::exposure_groups(&[
            None,
            Some(f64::NAN),
            Some(60.0),
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
        ]);
        // The 60 s set first, then everything without a usable time in one set, in the order of the input.
        assert_eq!(
            groups
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("60"), None]
        );
        assert_eq!(
            groups.iter().map(|g| g.exposure).collect::<Vec<_>>(),
            vec![Some(60.0), None]
        );
        assert_eq!(
            groups.iter().map(|g| g.indices.clone()).collect::<Vec<_>>(),
            vec![vec![2], vec![0, 1, 3, 4]]
        );
        // Only unknown times: one group, nothing else.
        let unknown = StackingSession::exposure_groups(&[None, Some(f64::NAN)]);
        assert_eq!(unknown.len(), 1);
        assert_eq!(unknown[0].label, None);
        assert_eq!(unknown[0].exposure, None);
        assert_eq!(unknown[0].indices, vec![0, 1]);
    }

    #[test]
    fn zero_and_a_fraction_of_a_millisecond_are_two_groups() {
        // The tolerance is relative to the shortest time; for 0 s it is nothing, so 0.0004 s cannot join it.
        let groups = StackingSession::exposure_groups(&[Some(0.0004), Some(0.0)]);
        assert_eq!(
            groups
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("0"), Some("0.0004")]
        );
        assert_eq!(
            groups.iter().map(|g| g.indices.clone()).collect::<Vec<_>>(),
            vec![vec![1], vec![0]]
        );
    }

    #[test]
    fn two_groups_whose_labels_would_read_the_same_are_merged() {
        // 101.2 is 1.2 % from the first time (100), so it opens a second run; both runs have the median label "101" (three digits),
        // and a label is a set's identity in step ids and master names, so they are one set with the median of all six times.
        let times = [
            Some(101.3),
            Some(100.0),
            Some(101.0),
            Some(101.2),
            Some(101.0),
            Some(101.0),
        ];
        let groups = StackingSession::exposure_groups(&times);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].label.as_deref(), Some("101"));
        assert_eq!(groups[0].exposure, Some(101.0));
        assert_eq!(groups[0].indices, vec![0, 1, 2, 3, 4, 5]);
    }

    // MARK: exposure_groups_joining

    fn key(label: Option<&str>, exposure: Option<f64>) -> ExposureSetKey {
        (label.map(str::to_string), exposure)
    }

    #[test]
    fn a_time_between_two_stacked_sets_joins_the_nearer_one() {
        // 59.6 and 60.5 are 0.9 s apart, more than 1 %, so two sets. 60 is within the tolerance (0.6 s) of both, 0.4 s from the first and
        // 0.5 s from the second.
        let sets = [key(Some("59.6"), Some(59.6)), key(Some("60.5"), Some(60.5))];
        let groups = StackingSession::exposure_groups_joining(&[Some(60.0)], &sets);
        assert_eq!(
            groups
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("59.6")]
        );
        // The frame takes the set's exposure, not its own.
        assert_eq!(
            groups.iter().map(|g| g.exposure).collect::<Vec<_>>(),
            vec![Some(59.6)]
        );
        assert_eq!(
            groups.iter().map(|g| g.indices.clone()).collect::<Vec<_>>(),
            vec![vec![0]]
        );

        // 59.9 is 0.6 s from 60.5, just outside 1 % of 59.9 (0.599 s): only the first set is in reach. The nearer one wins from the
        // other side too.
        let label_of = |time: f64| {
            StackingSession::exposure_groups_joining(&[Some(time)], &sets)
                .iter()
                .map(|g| g.label.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(label_of(59.9), vec![Some("59.6".to_string())]);
        assert_eq!(label_of(60.2), vec![Some("60.5".to_string())]);
    }

    #[test]
    fn a_time_exactly_between_two_stacked_sets_joins_the_first_of_them_in_the_order_given() {
        // 60 is 0.5 s from both and within 1 % of both: a tie, which the order of `sets` decides.
        let low = key(Some("59.5"), Some(59.5));
        let high = key(Some("60.5"), Some(60.5));
        let first = |sets: &[ExposureSetKey]| {
            StackingSession::exposure_groups_joining(&[Some(60.0)], sets)[0]
                .label
                .clone()
        };
        assert_eq!(first(&[low.clone(), high.clone()]).as_deref(), Some("59.5"));
        assert_eq!(first(&[high, low]).as_deref(), Some("60.5"));
    }

    #[test]
    fn a_time_without_exposure_joins_only_a_stacked_set_without_exposure() {
        // No stacked set without a time: the nil time forms a set of its own next to the 60 s set.
        let with_time = StackingSession::exposure_groups_joining(
            &[None, Some(60.0)],
            &[key(Some("60"), Some(60.0))],
        );
        assert_eq!(
            with_time
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("60"), None]
        );
        assert_eq!(
            with_time.iter().map(|g| g.exposure).collect::<Vec<_>>(),
            vec![Some(60.0), None]
        );
        assert_eq!(
            with_time
                .iter()
                .map(|g| g.indices.clone())
                .collect::<Vec<_>>(),
            vec![vec![1], vec![0]]
        );

        // A stacked set without a time: the nil time joins it, and a 60 s frame does not (a set without a time takes no time).
        let without_time =
            StackingSession::exposure_groups_joining(&[None, Some(60.0)], &[key(None, None)]);
        assert_eq!(
            without_time
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("60"), None]
        );
        assert_eq!(
            without_time.iter().map(|g| g.exposure).collect::<Vec<_>>(),
            vec![Some(60.0), None]
        );
        assert_eq!(
            without_time
                .iter()
                .map(|g| g.indices.clone())
                .collect::<Vec<_>>(),
            vec![vec![1], vec![0]]
        );
    }

    #[test]
    fn times_outside_every_stacked_set_form_sets_among_themselves() {
        // 120 and 120.5 are far from the 60 s set and within 1 % of each other: one set of their own (median 120.25, label "120"),
        // indices counted in the full input, the joined frame in between.
        let groups = StackingSession::exposure_groups_joining(
            &[Some(120.0), Some(60.0), Some(120.5)],
            &[key(Some("60"), Some(60.0))],
        );
        assert_eq!(
            groups
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("60"), Some("120")]
        );
        assert_eq!(
            groups.iter().map(|g| g.exposure).collect::<Vec<_>>(),
            vec![Some(60.0), Some(120.25)]
        );
        assert_eq!(
            groups.iter().map(|g| g.indices.clone()).collect::<Vec<_>>(),
            vec![vec![1], vec![0, 2]]
        );
    }

    #[test]
    fn no_stacked_sets_and_no_times_leave_the_grouping_unchanged() {
        assert!(
            StackingSession::exposure_groups_joining(&[], &[key(Some("60"), Some(60.0))])
                .is_empty()
        );
        assert!(StackingSession::exposure_groups_joining(&[], &[]).is_empty());

        let times = [Some(180.0), None, Some(60.0), Some(60.2)];
        let joined = StackingSession::exposure_groups_joining(&times, &[]);
        let plain = StackingSession::exposure_groups(&times);
        assert_eq!(
            joined.iter().map(|g| g.label.clone()).collect::<Vec<_>>(),
            plain.iter().map(|g| g.label.clone()).collect::<Vec<_>>()
        );
        assert_eq!(
            joined.iter().map(|g| g.exposure).collect::<Vec<_>>(),
            plain.iter().map(|g| g.exposure).collect::<Vec<_>>()
        );
        assert_eq!(
            joined.iter().map(|g| g.indices.clone()).collect::<Vec<_>>(),
            plain.iter().map(|g| g.indices.clone()).collect::<Vec<_>>()
        );
        assert_eq!(
            joined
                .iter()
                .map(|g| g.label.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("60.1"), Some("180"), None]
        );
    }

    // MARK: exposure_labels_of_stacked

    #[test]
    fn frames_outside_the_run_take_the_label_of_the_stacked_set_they_fall_into() {
        let stacked_frame = frame("stacked", None, Some(60.0));
        let stacked_unknown = frame("stackedUnknown", None, None);
        let near = frame("near", None, Some(59.9));
        let far = frame("far", None, Some(200.0));
        let unknown = frame("unknown", None, None);
        let labels = StackingSession::exposure_labels_of_stacked(
            &[
                stacked_frame.clone(),
                stacked_unknown.clone(),
                near.clone(),
                far.clone(),
                unknown.clone(),
            ],
            &[stacked_frame.clone(), stacked_unknown.clone()],
        );
        assert_eq!(
            labels.get(&stacked_frame.url).map(String::as_str),
            Some("60")
        );
        assert_eq!(labels.get(&near.url).map(String::as_str), Some("60"));
        // Not part of any stacked set: a set of its own.
        assert_eq!(labels.get(&far.url).map(String::as_str), Some("200"));
        // A stacked frame without a time has no label, and neither has a frame without one that joins its set.
        assert_eq!(labels.get(&stacked_unknown.url), None);
        assert_eq!(labels.get(&unknown.url), None);
        assert_eq!(labels.len(), 3);
    }
}
